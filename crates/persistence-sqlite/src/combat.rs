//! Durable combat store (S2-003): one SQLite database holding the state
//! projection, the committed event journal, and command receipts. The same
//! `CombatRepository` port validation runs before every transaction, and a
//! success ACK is only issued after COMMIT, mirroring the S0 discipline.

use std::{error::Error, fmt, path::Path, time::Duration};

use encounter_forge_application::combat::{
    CombatRepository, CommitBatch, EncounterRecord, EncounterSummary, validate_commit,
};
use encounter_forge_combat_engine::CombatEvent;
use encounter_forge_domain::{CommandId, EncounterId, Revision};
use rusqlite::{Connection, OptionalExtension, params};

pub const COMBAT_SCHEMA_VERSION: i64 = 1;
pub const COMBAT_BUSY_TIMEOUT_MS: i64 = 5_000;

const SYNCHRONOUS_FULL: i64 = 2;

#[derive(Debug)]
pub enum CombatSqliteError {
    Database(rusqlite::Error),
    Statement(rusqlite::Error),
    Commit(rusqlite::Error),
    Encode(serde_json::Error),
    Decode(serde_json::Error),
    UnsupportedSchemaVersion(i64),
    InvalidSchema,
    InvalidConnectionSetting(&'static str),
    JournalModeNotWal,
    /// A stored or incoming record violates port invariants; carries no SQL,
    /// paths, or payload details.
    InvalidData(&'static str),
}

impl fmt::Display for CombatSqliteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(_) => formatter.write_str("The combat SQLite operation failed."),
            Self::Statement(_) => formatter.write_str("The combat SQLite statement failed."),
            Self::Commit(_) => formatter.write_str("The combat SQLite transaction commit failed."),
            Self::Encode(_) | Self::Decode(_) => {
                formatter.write_str("The stored combat record encoding is invalid.")
            }
            Self::UnsupportedSchemaVersion(version) => {
                write!(
                    formatter,
                    "Combat schema version {version} is not supported."
                )
            }
            Self::InvalidSchema => formatter.write_str("The combat schema is invalid."),
            Self::InvalidConnectionSetting(_) => {
                formatter.write_str("The combat SQLite connection configuration is invalid.")
            }
            Self::JournalModeNotWal => {
                formatter.write_str("The combat SQLite connection did not enter WAL mode.")
            }
            Self::InvalidData(_) => {
                formatter.write_str("The combat record violates repository invariants.")
            }
        }
    }
}

impl Error for CombatSqliteError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Database(error) | Self::Statement(error) | Self::Commit(error) => Some(error),
            Self::Encode(error) | Self::Decode(error) => Some(error),
            Self::UnsupportedSchemaVersion(_)
            | Self::InvalidSchema
            | Self::InvalidConnectionSetting(_)
            | Self::JournalModeNotWal
            | Self::InvalidData(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombatConnectionDiagnostics {
    pub sqlite_version: String,
    pub foreign_keys: bool,
    pub journal_mode: String,
    pub synchronous: i64,
    pub busy_timeout_ms: i64,
}

/// A non-cloneable, synchronous adapter. `&mut self` commits serialize its
/// sole writer; the Tauri side additionally holds it behind a mutex.
pub struct CombatSqliteRepository {
    connection: Connection,
}

impl CombatSqliteRepository {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, CombatSqliteError> {
        let mut connection = Connection::open(path).map_err(CombatSqliteError::Database)?;
        configure_connection(&connection)?;
        initialize_schema(&mut connection)?;
        Ok(Self { connection })
    }

    pub fn diagnostics(&self) -> Result<CombatConnectionDiagnostics, CombatSqliteError> {
        let sqlite_version = self
            .connection
            .query_row("SELECT sqlite_version()", [], |row| row.get(0))
            .map_err(CombatSqliteError::Database)?;
        let foreign_keys = query_i64(&self.connection, "PRAGMA foreign_keys")? != 0;
        let journal_mode = self
            .connection
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .map_err(CombatSqliteError::Database)?;
        let synchronous = query_i64(&self.connection, "PRAGMA synchronous")?;
        let busy_timeout_ms = query_i64(&self.connection, "PRAGMA busy_timeout")?;

        Ok(CombatConnectionDiagnostics {
            sqlite_version,
            foreign_keys,
            journal_mode,
            synchronous,
            busy_timeout_ms,
        })
    }

    /// IDs and revisions of every stored encounter for the reopen list.
    pub fn list_encounters(&self) -> Result<Vec<EncounterSummary>, CombatSqliteError> {
        let mut statement = self
            .connection
            .prepare("SELECT encounter_id, revision FROM combat_encounters ORDER BY encounter_id")
            .map_err(CombatSqliteError::Database)?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(CombatSqliteError::Database)?;
        let mut summaries = Vec::new();
        for row in rows {
            let (encounter_id, revision) = row.map_err(CombatSqliteError::Database)?;
            let encounter_id =
                EncounterId::new(encounter_id).map_err(|_| CombatSqliteError::InvalidData("id"))?;
            let revision =
                u32::try_from(revision).map_err(|_| CombatSqliteError::InvalidData("revision"))?;
            summaries.push(EncounterSummary {
                encounter_id,
                revision: Revision::new(revision),
            });
        }
        Ok(summaries)
    }
}

impl CombatRepository for CombatSqliteRepository {
    type Error = CombatSqliteError;

    fn create(&mut self, record: EncounterRecord) -> Result<(), Self::Error> {
        if !record.events.is_empty() || !record.receipts.is_empty() {
            return Err(CombatSqliteError::InvalidData(
                "a new encounter must not carry facts",
            ));
        }
        let state_json = serde_json::to_string(&record.state).map_err(CombatSqliteError::Encode)?;
        self.connection
            .execute(
                "INSERT INTO combat_encounters (encounter_id, schema_version, revision, state_json) \
                 VALUES (?1, ?2, 0, ?3)",
                params![
                    record.state.id().as_str(),
                    i64::from(encounter_forge_combat_engine::ENCOUNTER_SCHEMA_VERSION),
                    state_json
                ],
            )
            .map(|_| ())
            .map_err(|error| match error {
                rusqlite::Error::SqliteFailure(_, Some(_)) => {
                    CombatSqliteError::InvalidData("encounter already exists")
                }
                other => CombatSqliteError::Statement(other),
            })
    }

    fn load(&self, encounter: &EncounterId) -> Result<Option<EncounterRecord>, Self::Error> {
        let Some((revision, state_json)) = self
            .connection
            .query_row(
                "SELECT revision, state_json FROM combat_encounters WHERE encounter_id = ?1",
                params![encounter.as_str()],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(CombatSqliteError::Database)?
        else {
            return Ok(None);
        };
        let state: encounter_forge_combat_engine::EncounterState =
            serde_json::from_str(&state_json).map_err(CombatSqliteError::Decode)?;
        if state.revision().get() as i64 != revision {
            return Err(CombatSqliteError::InvalidData(
                "stored revision does not match the state projection",
            ));
        }

        let mut event_statement = self
            .connection
            .prepare(
                "SELECT sequence, event_json FROM combat_events \
                 WHERE encounter_id = ?1 ORDER BY sequence",
            )
            .map_err(CombatSqliteError::Database)?;
        let event_rows = event_statement
            .query_map(params![encounter.as_str()], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(CombatSqliteError::Database)?;
        let first_sequence =
            state.last_sequence().get() as i64 - event_row_count(&self.connection, encounter)? + 1;
        let mut events = Vec::new();
        for (expected_sequence, row) in (first_sequence..).zip(event_rows) {
            let (sequence, event_json) = row.map_err(CombatSqliteError::Database)?;
            if sequence != expected_sequence {
                return Err(CombatSqliteError::InvalidData(
                    "event journal sequence is not continuous",
                ));
            }
            events.push(
                serde_json::from_str::<CombatEvent>(&event_json)
                    .map_err(CombatSqliteError::Decode)?,
            );
        }
        drop(event_statement);

        let mut receipt_statement = self
            .connection
            .prepare(
                "SELECT command_id, receipt_json FROM combat_receipts \
                 WHERE encounter_id = ?1 ORDER BY command_id",
            )
            .map_err(CombatSqliteError::Database)?;
        let receipt_rows = receipt_statement
            .query_map(params![encounter.as_str()], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(CombatSqliteError::Database)?;
        let mut receipts = std::collections::BTreeMap::new();
        for row in receipt_rows {
            let (command_id, receipt_json) = row.map_err(CombatSqliteError::Database)?;
            let command_id = CommandId::new(command_id)
                .map_err(|_| CombatSqliteError::InvalidData("command id"))?;
            let receipt: encounter_forge_application::combat::CommandReceipt =
                serde_json::from_str(&receipt_json).map_err(CombatSqliteError::Decode)?;
            if receipt.command_id != command_id {
                return Err(CombatSqliteError::InvalidData(
                    "receipt does not match its command key",
                ));
            }
            receipts.insert(command_id, receipt);
        }
        drop(receipt_statement);

        Ok(Some(EncounterRecord {
            state,
            events,
            receipts,
        }))
    }

    fn commit(&mut self, batch: CommitBatch) -> Result<(), Self::Error> {
        let encounter = batch.state.id().clone();
        let current = self
            .load(&encounter)?
            .ok_or(CombatSqliteError::InvalidData("encounter does not exist"))?;
        validate_commit(&current, &batch).map_err(CombatSqliteError::InvalidData)?;

        let state_json = serde_json::to_string(&batch.state).map_err(CombatSqliteError::Encode)?;
        let receipt_json =
            serde_json::to_string(&batch.receipt).map_err(CombatSqliteError::Encode)?;
        let event_json = batch
            .events
            .iter()
            .map(serde_json::to_string)
            .collect::<Result<Vec<_>, _>>()
            .map_err(CombatSqliteError::Encode)?;

        let transaction = self
            .connection
            .transaction()
            .map_err(CombatSqliteError::Database)?;
        let writes = (|| {
            let updated = transaction
                .execute(
                    "UPDATE combat_encounters SET revision = ?1, state_json = ?2 \
                     WHERE encounter_id = ?3 AND revision = ?4",
                    params![
                        i64::from(batch.state.revision().get()),
                        state_json,
                        encounter.as_str(),
                        i64::from(batch.expected_revision.get()),
                    ],
                )
                .map_err(CombatSqliteError::Statement)?;
            if updated != 1 {
                return Err(CombatSqliteError::InvalidData(
                    "the stored revision changed concurrently",
                ));
            }
            let mut insert_event = transaction
                .prepare(
                    "INSERT INTO combat_events (encounter_id, sequence, event_json) \
                     VALUES (?1, ?2, ?3)",
                )
                .map_err(CombatSqliteError::Statement)?;
            for (event, json) in batch.events.iter().zip(&event_json) {
                insert_event
                    .execute(params![
                        encounter.as_str(),
                        i64::from(event.metadata.sequence.get()),
                        json,
                    ])
                    .map_err(CombatSqliteError::Statement)?;
            }
            drop(insert_event);
            transaction
                .execute(
                    "INSERT INTO combat_receipts \
                     (encounter_id, command_id, payload_hash, revision, receipt_json) \
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        encounter.as_str(),
                        batch.receipt.command_id.as_str(),
                        batch.receipt.payload_hash,
                        i64::from(batch.receipt.revision.get()),
                        receipt_json,
                    ],
                )
                .map_err(CombatSqliteError::Statement)?;
            Ok::<(), CombatSqliteError>(())
        })();
        if let Err(error) = writes {
            transaction
                .rollback()
                .map_err(CombatSqliteError::Database)?;
            return Err(error);
        }
        transaction.commit().map_err(CombatSqliteError::Commit)
    }
}

fn event_row_count(
    connection: &Connection,
    encounter: &EncounterId,
) -> Result<i64, CombatSqliteError> {
    connection
        .query_row(
            "SELECT COUNT(*) FROM combat_events WHERE encounter_id = ?1",
            params![encounter.as_str()],
            |row| row.get(0),
        )
        .map_err(CombatSqliteError::Database)
}

fn configure_connection(connection: &Connection) -> Result<(), CombatSqliteError> {
    connection
        .busy_timeout(Duration::from_millis(COMBAT_BUSY_TIMEOUT_MS as u64))
        .map_err(CombatSqliteError::Database)?;

    connection
        .execute("PRAGMA foreign_keys = ON", [])
        .map_err(CombatSqliteError::Database)?;
    if query_i64(connection, "PRAGMA foreign_keys")? != 1 {
        return Err(CombatSqliteError::InvalidConnectionSetting("foreign_keys"));
    }

    let journal_mode: String = connection
        .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
        .map_err(CombatSqliteError::Database)?;
    if !journal_mode.eq_ignore_ascii_case("wal") {
        return Err(CombatSqliteError::JournalModeNotWal);
    }

    connection
        .execute("PRAGMA synchronous = FULL", [])
        .map_err(CombatSqliteError::Database)?;
    if query_i64(connection, "PRAGMA synchronous")? != SYNCHRONOUS_FULL {
        return Err(CombatSqliteError::InvalidConnectionSetting("synchronous"));
    }
    if query_i64(connection, "PRAGMA busy_timeout")? != COMBAT_BUSY_TIMEOUT_MS {
        return Err(CombatSqliteError::InvalidConnectionSetting("busy_timeout"));
    }
    Ok(())
}

fn initialize_schema(connection: &mut Connection) -> Result<(), CombatSqliteError> {
    let version = query_i64(connection, "PRAGMA user_version")?;
    match version {
        0 => create_schema_v1(connection),
        COMBAT_SCHEMA_VERSION => verify_schema_v1(connection),
        newer => Err(CombatSqliteError::UnsupportedSchemaVersion(newer)),
    }
}

fn create_schema_v1(connection: &mut Connection) -> Result<(), CombatSqliteError> {
    let transaction = connection
        .transaction()
        .map_err(CombatSqliteError::Database)?;
    for statement in [
        "CREATE TABLE IF NOT EXISTS combat_encounters (\
             encounter_id TEXT PRIMARY KEY, \
             schema_version INTEGER NOT NULL, \
             revision INTEGER NOT NULL, \
             state_json TEXT NOT NULL\
         )",
        "CREATE TABLE IF NOT EXISTS combat_events (\
             encounter_id TEXT NOT NULL, \
             sequence INTEGER NOT NULL, \
             event_json TEXT NOT NULL, \
             PRIMARY KEY (encounter_id, sequence), \
             FOREIGN KEY (encounter_id) REFERENCES combat_encounters(encounter_id) \
                 ON DELETE CASCADE DEFERRABLE INITIALLY DEFERRED\
         )",
        "CREATE TABLE IF NOT EXISTS combat_receipts (\
             encounter_id TEXT NOT NULL, \
             command_id TEXT NOT NULL, \
             payload_hash TEXT NOT NULL, \
             revision INTEGER NOT NULL, \
             receipt_json TEXT NOT NULL, \
             PRIMARY KEY (encounter_id, command_id), \
             FOREIGN KEY (encounter_id) REFERENCES combat_encounters(encounter_id) \
                 ON DELETE CASCADE DEFERRABLE INITIALLY DEFERRED\
         )",
    ] {
        transaction
            .execute(statement, [])
            .map_err(CombatSqliteError::Statement)?;
    }
    transaction
        .execute("PRAGMA user_version = 1", [])
        .map_err(CombatSqliteError::Statement)?;
    transaction.commit().map_err(CombatSqliteError::Commit)
}

fn verify_schema_v1(connection: &Connection) -> Result<(), CombatSqliteError> {
    let table_count = connection
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master \
             WHERE type = 'table' \
             AND name IN ('combat_encounters', 'combat_events', 'combat_receipts')",
            [],
            |row| row.get::<_, i64>(0),
        )
        .map_err(CombatSqliteError::Database)?;
    if table_count != 3 {
        return Err(CombatSqliteError::InvalidSchema);
    }
    Ok(())
}

fn query_i64(connection: &Connection, sql: &str) -> Result<i64, CombatSqliteError> {
    connection
        .query_row(sql, [], |row| row.get(0))
        .map_err(CombatSqliteError::Database)
}
