use std::{error::Error, fmt, path::Path, time::Duration};

use encounter_forge_application::s0::{S0Payload, S0ReadRepository, S0Repository, S0Request};
use rusqlite::{Connection, OptionalExtension, params};

pub const S0_SCHEMA_VERSION: i64 = 1;
pub const S0_BUSY_TIMEOUT_MS: i64 = 5_000;

const SYNCHRONOUS_FULL: i64 = 2;

#[derive(Debug)]
pub enum S0SqliteError {
    Database(rusqlite::Error),
    Statement(rusqlite::Error),
    Commit(rusqlite::Error),
    Encode(serde_json::Error),
    Decode(serde_json::Error),
    UnsupportedSchemaVersion(i64),
    InvalidSchema,
    InvalidConnectionSetting(&'static str),
    JournalModeNotWal,
}

impl fmt::Display for S0SqliteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(_) => formatter.write_str("The S0 SQLite operation failed."),
            Self::Statement(_) => formatter.write_str("The S0 SQLite statement failed."),
            Self::Commit(_) => formatter.write_str("The S0 SQLite transaction commit failed."),
            Self::Encode(_) | Self::Decode(_) => {
                formatter.write_str("The stored S0 request encoding is invalid.")
            }
            Self::UnsupportedSchemaVersion(version) => {
                write!(formatter, "S0 schema version {version} is not supported.")
            }
            Self::InvalidSchema => formatter.write_str("The S0 schema is invalid."),
            Self::InvalidConnectionSetting(_) => {
                formatter.write_str("The S0 SQLite connection configuration is invalid.")
            }
            Self::JournalModeNotWal => {
                formatter.write_str("The S0 SQLite connection did not enter WAL mode.")
            }
        }
    }
}

impl Error for S0SqliteError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Database(error) | Self::Statement(error) | Self::Commit(error) => Some(error),
            Self::Encode(error) | Self::Decode(error) => Some(error),
            Self::UnsupportedSchemaVersion(_)
            | Self::InvalidSchema
            | Self::InvalidConnectionSetting(_)
            | Self::JournalModeNotWal => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S0ConnectionDiagnostics {
    pub sqlite_version: String,
    pub foreign_keys: bool,
    pub journal_mode: String,
    pub synchronous: i64,
    pub busy_timeout_ms: i64,
}

/// A non-cloneable, synchronous adapter. `&mut self` commits serialize its sole writer.
pub struct S0SqliteRepository {
    connection: Connection,
}

impl S0SqliteRepository {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, S0SqliteError> {
        let mut connection = Connection::open(path).map_err(S0SqliteError::Database)?;
        configure_connection(&connection)?;
        initialize_schema(&mut connection)?;
        Ok(Self { connection })
    }

    pub fn diagnostics(&self) -> Result<S0ConnectionDiagnostics, S0SqliteError> {
        let sqlite_version = self
            .connection
            .query_row("SELECT sqlite_version()", [], |row| row.get(0))
            .map_err(S0SqliteError::Database)?;
        let foreign_keys = query_i64(&self.connection, "PRAGMA foreign_keys")? != 0;
        let journal_mode = self
            .connection
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .map_err(S0SqliteError::Database)?;
        let synchronous = query_i64(&self.connection, "PRAGMA synchronous")?;
        let busy_timeout_ms = query_i64(&self.connection, "PRAGMA busy_timeout")?;

        Ok(S0ConnectionDiagnostics {
            sqlite_version,
            foreign_keys,
            journal_mode,
            synchronous,
            busy_timeout_ms,
        })
    }

    fn commit_request(&mut self, request: &S0Request) -> Result<(), S0SqliteError> {
        let request_json = serde_json::to_string(request).map_err(S0SqliteError::Encode)?;
        let transaction = self
            .connection
            .transaction()
            .map_err(S0SqliteError::Database)?;

        let writes = (|| {
            let mut insert_request = transaction.prepare(
                "INSERT INTO s0_requests (request_id, contract_version, request_json) \
                 VALUES (?1, ?2, ?3)",
            )?;
            insert_request.execute(params![
                request.request_id,
                i64::from(request.contract_version),
                request_json
            ])?;
            drop(insert_request);

            let S0Payload::Echo { text, safe_integer } = &request.payload;
            let mut insert_payload = transaction.prepare(
                "INSERT INTO s0_payloads (request_id, kind, echo_text, safe_integer) \
                 VALUES (?1, 'echo', ?2, ?3)",
            )?;
            insert_payload.execute(params![request.request_id, text, safe_integer])?;
            drop(insert_payload);
            Ok::<(), rusqlite::Error>(())
        })();

        if let Err(error) = writes {
            transaction.rollback().map_err(S0SqliteError::Database)?;
            return Err(S0SqliteError::Statement(error));
        }

        transaction.commit().map_err(S0SqliteError::Commit)
    }

    fn load_request(&mut self, request_id: &str) -> Result<Option<S0Request>, S0SqliteError> {
        let mut statement = self
            .connection
            .prepare("SELECT request_json FROM s0_requests WHERE request_id = ?1")
            .map_err(S0SqliteError::Database)?;
        let request_json = statement
            .query_row([request_id], |row| row.get::<_, String>(0))
            .optional()
            .map_err(S0SqliteError::Database)?;
        drop(statement);

        request_json
            .map(|json| serde_json::from_str(&json).map_err(S0SqliteError::Decode))
            .transpose()
    }
}

impl S0Repository for S0SqliteRepository {
    type Error = S0SqliteError;

    fn commit(&mut self, request: &S0Request) -> Result<(), Self::Error> {
        self.commit_request(request)
    }
}

impl S0ReadRepository for S0SqliteRepository {
    type Error = S0SqliteError;

    fn load(&mut self, request_id: &str) -> Result<Option<S0Request>, Self::Error> {
        self.load_request(request_id)
    }
}

fn configure_connection(connection: &Connection) -> Result<(), S0SqliteError> {
    connection
        .busy_timeout(Duration::from_millis(S0_BUSY_TIMEOUT_MS as u64))
        .map_err(S0SqliteError::Database)?;

    connection
        .execute("PRAGMA foreign_keys = ON", [])
        .map_err(S0SqliteError::Database)?;
    if query_i64(connection, "PRAGMA foreign_keys")? != 1 {
        return Err(S0SqliteError::InvalidConnectionSetting("foreign_keys"));
    }

    let journal_mode: String = connection
        .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
        .map_err(S0SqliteError::Database)?;
    if !journal_mode.eq_ignore_ascii_case("wal") {
        return Err(S0SqliteError::JournalModeNotWal);
    }

    connection
        .execute("PRAGMA synchronous = FULL", [])
        .map_err(S0SqliteError::Database)?;
    if query_i64(connection, "PRAGMA synchronous")? != SYNCHRONOUS_FULL {
        return Err(S0SqliteError::InvalidConnectionSetting("synchronous"));
    }
    if query_i64(connection, "PRAGMA busy_timeout")? != S0_BUSY_TIMEOUT_MS {
        return Err(S0SqliteError::InvalidConnectionSetting("busy_timeout"));
    }
    Ok(())
}

fn initialize_schema(connection: &mut Connection) -> Result<(), S0SqliteError> {
    let version = query_i64(connection, "PRAGMA user_version")?;
    match version {
        0 => create_schema_v1(connection),
        S0_SCHEMA_VERSION => verify_schema_v1(connection),
        newer => Err(S0SqliteError::UnsupportedSchemaVersion(newer)),
    }
}

fn create_schema_v1(connection: &mut Connection) -> Result<(), S0SqliteError> {
    let transaction = connection.transaction().map_err(S0SqliteError::Database)?;
    transaction
        .execute(
            "CREATE TABLE IF NOT EXISTS s0_requests (\
                 request_id TEXT PRIMARY KEY, \
                 contract_version INTEGER NOT NULL, \
                 request_json TEXT NOT NULL\
             )",
            [],
        )
        .map_err(S0SqliteError::Statement)?;
    transaction
        .execute(
            "CREATE TABLE IF NOT EXISTS s0_payloads (\
                 request_id TEXT PRIMARY KEY, \
                 kind TEXT NOT NULL CHECK (kind = 'echo'), \
                 echo_text TEXT NOT NULL, \
                 safe_integer INTEGER NOT NULL, \
                 FOREIGN KEY (request_id) REFERENCES s0_requests(request_id) \
                     ON DELETE CASCADE DEFERRABLE INITIALLY DEFERRED\
             )",
            [],
        )
        .map_err(S0SqliteError::Statement)?;
    transaction
        .execute("PRAGMA user_version = 1", [])
        .map_err(S0SqliteError::Statement)?;
    transaction.commit().map_err(S0SqliteError::Commit)
}

fn verify_schema_v1(connection: &Connection) -> Result<(), S0SqliteError> {
    let table_count = connection
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master \
             WHERE type = 'table' AND name IN ('s0_requests', 's0_payloads')",
            [],
            |row| row.get::<_, i64>(0),
        )
        .map_err(S0SqliteError::Database)?;
    if table_count != 2 {
        return Err(S0SqliteError::InvalidSchema);
    }
    Ok(())
}

fn query_i64(connection: &Connection, sql: &str) -> Result<i64, S0SqliteError> {
    connection
        .query_row(sql, [], |row| row.get(0))
        .map_err(S0SqliteError::Database)
}
