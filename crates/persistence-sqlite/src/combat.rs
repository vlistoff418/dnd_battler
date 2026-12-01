//! Durable combat store (S2-003): one SQLite database holding the state
//! projection, the committed event journal, and command receipts. The same
//! `CombatRepository` port validation runs before every transaction, and a
//! success ACK is only issued after COMMIT, mirroring the S0 discipline.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
    path::Path,
    time::Duration,
};

use encounter_forge_application::combat::{
    CombatRepository, CommandContext, CommandReceipt, CommitBatch, EncounterRecord,
    EncounterSummary, validate_commit_facts,
};
use encounter_forge_combat_engine::{
    CombatEvent, ENCOUNTER_SCHEMA_VERSION, EVENT_SCHEMA_VERSION, EncounterState,
};
use encounter_forge_domain::{CommandId, EncounterId, EventId, EventSequence, Revision};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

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
    verified: RefCell<VerifiedHistory>,
}

// The journal is immutable through this adapter. Verify it once per encounter
// and keep only its unique event IDs. PRAGMA data_version invalidates the cache
// when another SQLite connection writes (including externally damaged saves).
#[derive(Default)]
struct VerifiedHistory {
    data_version: Option<i64>,
    encounters: BTreeMap<EncounterId, VerifiedEncounter>,
}

struct VerifiedEncounter {
    revision: Revision,
    sequence: EventSequence,
    event_ids: BTreeSet<EventId>,
}

impl VerifiedHistory {
    fn observe(&mut self, data_version: i64) {
        if self.data_version != Some(data_version) {
            self.encounters.clear();
            self.data_version = Some(data_version);
        }
    }
}

impl CombatSqliteRepository {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, CombatSqliteError> {
        let mut connection = Connection::open(path).map_err(CombatSqliteError::Database)?;
        configure_connection(&connection)?;
        initialize_schema(&mut connection)?;
        Ok(Self {
            connection,
            verified: RefCell::new(VerifiedHistory::default()),
        })
    }

    /// One SQLite read snapshot for the projection and any selected facts.
    fn read<T>(
        &self,
        operation: impl FnOnce(&Connection, i64) -> Result<T, CombatSqliteError>,
    ) -> Result<T, CombatSqliteError> {
        let before = query_i64(&self.connection, "PRAGMA data_version")?;
        let transaction = self
            .connection
            .unchecked_transaction()
            .map_err(CombatSqliteError::Database)?;
        let result = operation(&transaction, before);
        transaction.commit().map_err(CombatSqliteError::Commit)?;
        let after = query_i64(&self.connection, "PRAGMA data_version")?;
        if before != after || result.is_err() {
            // Never cache validation against a snapshot that straddled a write.
            self.verified.borrow_mut().encounters.clear();
        }
        result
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
        if record.state.revision() != Revision::ZERO
            || record.state.last_sequence() != EventSequence::ZERO
            || !record.events.is_empty()
            || !record.receipts.is_empty()
        {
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
                    i64::from(ENCOUNTER_SCHEMA_VERSION),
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
        self.read(|connection, version| {
            let Some(state) = load_state_row(connection, encounter)? else {
                return Ok(None);
            };
            // Explicit full loads always audit the complete journal and receipts.
            let events = read_events_after(connection, &state, EventSequence::ZERO)?;
            let receipts = read_receipts(connection, encounter)?;
            let event_ids = validate_history(&state, &events, &receipts)?;
            remember_verified(&self.verified, version, &state, event_ids);
            Ok(Some(EncounterRecord {
                state,
                events,
                receipts,
            }))
        })
    }

    fn load_state(&self, encounter: &EncounterId) -> Result<Option<EncounterState>, Self::Error> {
        self.read(|connection, version| {
            let Some(state) = load_state_row(connection, encounter)? else {
                return Ok(None);
            };
            ensure_verified(connection, &self.verified, version, &state)?;
            Ok(Some(state))
        })
    }

    fn load_command_context(
        &self,
        encounter: &EncounterId,
        command: &CommandId,
    ) -> Result<Option<CommandContext>, Self::Error> {
        self.read(|connection, version| {
            let Some(state) = load_state_row(connection, encounter)? else {
                return Ok(None);
            };
            ensure_verified(connection, &self.verified, version, &state)?;
            let receipt = read_receipt(connection, encounter, command)?;
            Ok(Some(CommandContext { state, receipt }))
        })
    }

    fn load_events_after(
        &self,
        encounter: &EncounterId,
        after: EventSequence,
    ) -> Result<Option<Vec<CombatEvent>>, Self::Error> {
        self.read(|connection, version| {
            let Some(state) = load_state_row(connection, encounter)? else {
                return Ok(None);
            };
            ensure_verified(connection, &self.verified, version, &state)?;
            Ok(Some(read_events_after(connection, &state, after)?))
        })
    }

    fn commit(&mut self, batch: CommitBatch) -> Result<(), Self::Error> {
        let encounter = batch.state.id().clone();
        // Lock out competing writers before checking the projection and keys.
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(CombatSqliteError::Database)?;
        let version = query_i64(&transaction, "PRAGMA data_version")?;
        let current = load_state_row(&transaction, &encounter)?
            .ok_or(CombatSqliteError::InvalidData("encounter does not exist"))?;
        ensure_verified(&transaction, &self.verified, version, &current)?;
        validate_commit_facts(&current, &batch).map_err(CombatSqliteError::InvalidData)?;
        if read_receipt(&transaction, &encounter, &batch.receipt.command_id)?.is_some() {
            return Err(CombatSqliteError::InvalidData("duplicate command receipt"));
        }
        {
            let verified = self.verified.borrow();
            let history = verified
                .encounters
                .get(&encounter)
                .ok_or(CombatSqliteError::InvalidData("unverified event journal"))?;
            if batch
                .events
                .iter()
                .any(|event| history.event_ids.contains(&event.metadata.event_id))
            {
                return Err(CombatSqliteError::InvalidData(
                    "duplicate historical event ID",
                ));
            }
        }

        let state_json = serde_json::to_string(&batch.state).map_err(CombatSqliteError::Encode)?;
        let receipt_json =
            serde_json::to_string(&batch.receipt).map_err(CombatSqliteError::Encode)?;
        let event_json = batch
            .events
            .iter()
            .map(serde_json::to_string)
            .collect::<Result<Vec<_>, _>>()
            .map_err(CombatSqliteError::Encode)?;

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
        transaction.commit().map_err(CombatSqliteError::Commit)?;
        // Update the cache only after the atomic write succeeded. An external
        // write racing this commit is detected by the next data_version check.
        if let Some(history) = self.verified.get_mut().encounters.get_mut(&encounter) {
            history.revision = batch.state.revision();
            history.sequence = batch.state.last_sequence();
            history.event_ids.extend(
                batch
                    .events
                    .into_iter()
                    .map(|event| event.metadata.event_id),
            );
        }
        Ok(())
    }
}

fn load_state_row(
    connection: &Connection,
    encounter: &EncounterId,
) -> Result<Option<EncounterState>, CombatSqliteError> {
    let Some((schema, revision, state_json)) = connection.query_row(
        "SELECT schema_version, revision, state_json FROM combat_encounters WHERE encounter_id = ?1",
        params![encounter.as_str()],
        |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?, row.get::<_, String>(2)?)),
    ).optional().map_err(CombatSqliteError::Database)? else {
        return Ok(None);
    };
    let state: EncounterState =
        serde_json::from_str(&state_json).map_err(CombatSqliteError::Decode)?;
    if state.id() != encounter
        || i64::from(state.revision().get()) != revision
        || schema != i64::from(ENCOUNTER_SCHEMA_VERSION)
        || state.schema_version() != ENCOUNTER_SCHEMA_VERSION
    {
        return Err(CombatSqliteError::InvalidData(
            "stored projection key, revision or schema mismatch",
        ));
    }
    Ok(Some(state))
}

fn read_events_after(
    connection: &Connection,
    state: &EncounterState,
    after: EventSequence,
) -> Result<Vec<CombatEvent>, CombatSqliteError> {
    if after == EventSequence::ZERO {
        let invalid_keys: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM combat_events WHERE encounter_id = ?1 AND sequence <= 0)",
            params![state.id().as_str()], |row| row.get(0),
        ).map_err(CombatSqliteError::Database)?;
        if invalid_keys {
            return Err(CombatSqliteError::InvalidData(
                "event journal contains nonpositive sequence",
            ));
        }
    }
    if after > state.last_sequence() {
        return Err(CombatSqliteError::InvalidData(
            "event cursor is ahead of the projection",
        ));
    }
    let mut statement = connection.prepare(
        "SELECT sequence, event_json FROM combat_events WHERE encounter_id = ?1 AND sequence > ?2 ORDER BY sequence",
    ).map_err(CombatSqliteError::Database)?;
    let rows = statement
        .query_map(
            params![state.id().as_str(), i64::from(after.get())],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
        )
        .map_err(CombatSqliteError::Database)?;
    let mut events = Vec::new();
    let mut sequence = after;
    for row in rows {
        let (stored_sequence, json) = row.map_err(CombatSqliteError::Database)?;
        let event: CombatEvent = serde_json::from_str(&json).map_err(CombatSqliteError::Decode)?;
        sequence = sequence
            .checked_next()
            .map_err(|_| CombatSqliteError::InvalidData("event sequence overflow"))?;
        if stored_sequence != i64::from(sequence.get())
            || event.metadata.sequence != sequence
            || &event.metadata.encounter_id != state.id()
            || event.metadata.schema_version != EVENT_SCHEMA_VERSION
            || event.metadata.revision > state.revision()
        {
            return Err(CombatSqliteError::InvalidData(
                "event journal metadata mismatch or discontinuity",
            ));
        }
        events.push(event);
    }
    if sequence != state.last_sequence() {
        return Err(CombatSqliteError::InvalidData(
            "event journal does not reach the projection",
        ));
    }
    Ok(events)
}

fn decode_receipt(
    command: &CommandId,
    hash: &str,
    revision: i64,
    json: &str,
) -> Result<CommandReceipt, CombatSqliteError> {
    let receipt: CommandReceipt = serde_json::from_str(json).map_err(CombatSqliteError::Decode)?;
    if &receipt.command_id != command
        || receipt.payload_hash != hash
        || i64::from(receipt.revision.get()) != revision
    {
        return Err(CombatSqliteError::InvalidData(
            "receipt metadata does not match its stored key",
        ));
    }
    Ok(receipt)
}

fn read_receipt(
    connection: &Connection,
    encounter: &EncounterId,
    command: &CommandId,
) -> Result<Option<CommandReceipt>, CombatSqliteError> {
    let row = connection.query_row(
        "SELECT payload_hash, revision, receipt_json FROM combat_receipts WHERE encounter_id = ?1 AND command_id = ?2",
        params![encounter.as_str(), command.as_str()],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?, row.get::<_, String>(2)?)),
    ).optional().map_err(CombatSqliteError::Database)?;
    row.map(|(hash, revision, json)| decode_receipt(command, &hash, revision, &json))
        .transpose()
}

fn read_receipts(
    connection: &Connection,
    encounter: &EncounterId,
) -> Result<BTreeMap<CommandId, CommandReceipt>, CombatSqliteError> {
    let mut statement = connection.prepare(
        "SELECT command_id, payload_hash, revision, receipt_json FROM combat_receipts WHERE encounter_id = ?1 ORDER BY command_id",
    ).map_err(CombatSqliteError::Database)?;
    let rows = statement
        .query_map(params![encounter.as_str()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(CombatSqliteError::Database)?;
    let mut receipts = BTreeMap::new();
    for row in rows {
        let (command, hash, revision, json) = row.map_err(CombatSqliteError::Database)?;
        let command =
            CommandId::new(command).map_err(|_| CombatSqliteError::InvalidData("command id"))?;
        let receipt = decode_receipt(&command, &hash, revision, &json)?;
        receipts.insert(command, receipt);
    }
    Ok(receipts)
}

fn validate_history(
    state: &EncounterState,
    events: &[CombatEvent],
    receipts: &BTreeMap<CommandId, CommandReceipt>,
) -> Result<BTreeSet<EventId>, CombatSqliteError> {
    let mut revision = Revision::ZERO;
    let mut event_ids = BTreeSet::new();
    let mut commands = BTreeSet::new();
    for batch in
        events.chunk_by(|left, right| left.metadata.command_id == right.metadata.command_id)
    {
        let command = &batch[0].metadata.command_id;
        revision = revision
            .checked_next()
            .map_err(|_| CombatSqliteError::InvalidData("revision overflow"))?;
        let receipt = receipts.get(command).ok_or(CombatSqliteError::InvalidData(
            "journal command has no receipt",
        ))?;
        if !commands.insert(command)
            || receipt.revision != revision
            || receipt.events.as_slice() != batch
            || batch.iter().any(|event| {
                event.metadata.revision != revision
                    || !event_ids.insert(event.metadata.event_id.clone())
            })
        {
            return Err(CombatSqliteError::InvalidData(
                "journal revision, receipt or event ID mismatch",
            ));
        }
    }
    if revision != state.revision()
        || commands.len() != receipts.len()
        || events.last().map(|event| &event.metadata.command_id) != state.last_command_id()
        || events.last().is_some_and(|event| {
            receipts[&event.metadata.command_id].pending.as_slice() != state.pending()
        })
    {
        return Err(CombatSqliteError::InvalidData(
            "journal and receipts do not match the projection",
        ));
    }
    Ok(event_ids)
}

fn remember_verified(
    cache: &RefCell<VerifiedHistory>,
    version: i64,
    state: &EncounterState,
    event_ids: BTreeSet<EventId>,
) {
    let mut cache = cache.borrow_mut();
    cache.observe(version);
    cache.encounters.insert(
        state.id().clone(),
        VerifiedEncounter {
            revision: state.revision(),
            sequence: state.last_sequence(),
            event_ids,
        },
    );
}

fn ensure_verified(
    connection: &Connection,
    cache: &RefCell<VerifiedHistory>,
    before: i64,
    state: &EncounterState,
) -> Result<(), CombatSqliteError> {
    // The state read established this transaction's SQLite snapshot. If a
    // different connection committed during the read, do not trust cached IDs.
    let version = query_i64(connection, "PRAGMA data_version")?;
    {
        let mut cache = cache.borrow_mut();
        cache.observe(version);
        if before == version
            && cache.encounters.get(state.id()).is_some_and(|entry| {
                entry.revision == state.revision() && entry.sequence == state.last_sequence()
            })
        {
            return Ok(());
        }
    }
    let events = read_events_after(connection, state, EventSequence::ZERO)?;
    let receipts = read_receipts(connection, state.id())?;
    let ids = validate_history(state, &events, &receipts)?;
    remember_verified(cache, version, state, ids);
    Ok(())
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
