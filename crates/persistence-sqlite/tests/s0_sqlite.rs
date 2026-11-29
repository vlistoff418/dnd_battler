use std::path::Path;

use encounter_forge_application::s0::{
    MAX_ECHO_TEXT_CHARS, MAX_RAW_REQUEST_JSON_BYTES, S0_CONTRACT_VERSION, S0ErrorCode, S0Payload,
    S0Repository, S0Request, S0Service,
};
use encounter_forge_persistence_sqlite::{
    S0_BUSY_TIMEOUT_MS, S0_SCHEMA_VERSION, S0ConnectionDiagnostics, S0SqliteError,
    S0SqliteRepository,
};
use rusqlite::Connection;
use tempfile::tempdir;

fn request(request_id: &str, text: &str) -> S0Request {
    S0Request {
        contract_version: S0_CONTRACT_VERSION,
        request_id: request_id.to_owned(),
        payload: S0Payload::Echo {
            text: text.to_owned(),
            safe_integer: 2_000_000_000,
        },
    }
}

fn open_service(path: &Path) -> S0Service<S0SqliteRepository> {
    S0Service::new(S0SqliteRepository::open(path).expect("SQLite repository must open"))
}

fn assert_verified_settings(diagnostics: &S0ConnectionDiagnostics) {
    assert!(diagnostics.foreign_keys);
    assert_eq!(diagnostics.journal_mode.to_ascii_lowercase(), "wal");
    assert_eq!(diagnostics.synchronous, 2);
    assert_eq!(diagnostics.busy_timeout_ms, S0_BUSY_TIMEOUT_MS);
}

fn close(connection: Connection) {
    connection.close().expect("SQLite connection must close");
}

fn assert_database(path: &Path, expected_rows: i64) {
    let connection = Connection::open(path).expect("saved SQLite file must reopen");
    for table in ["s0_requests", "s0_payloads"] {
        let sql = format!("SELECT COUNT(*) FROM {table}");
        let count = connection
            .query_row(&sql, [], |row| row.get::<_, i64>(0))
            .expect("row count must be readable");
        assert_eq!(count, expected_rows, "unexpected row count in {table}");
    }
    let integrity: String = connection
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .expect("integrity_check must execute");
    assert_eq!(integrity, "ok");
    let foreign_key_violations = connection
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
            row.get::<_, i64>(0)
        })
        .expect("foreign_key_check must execute");
    assert_eq!(foreign_key_violations, 0);
    let journal_mode: String = connection
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .expect("journal mode must be readable");
    assert_eq!(journal_mode.to_ascii_lowercase(), "wal");
    close(connection);
}

fn initialize_schema(path: &Path) {
    drop(S0SqliteRepository::open(path).expect("schema must initialize"));
}

#[test]
fn unicode_commit_closes_and_reopens_through_application_read_port() {
    let temporary = tempdir().expect("temporary directory must exist");
    let path = temporary.path().join("unicode.sqlite");
    let expected = request("unicode-request-🦀", "Пламя 🔥 / 日本語 / ελληνικά");

    {
        let mut service = open_service(&path);
        let response = service
            .handle(expected.clone())
            .expect("request must commit");
        assert!(response.committed);
        assert_eq!(response.payload, expected.payload);
        let diagnostics = service
            .into_inner()
            .diagnostics()
            .expect("diagnostics must be readable");
        assert_verified_settings(&diagnostics);
        println!("bundled sqlite_version={}", diagnostics.sqlite_version);
        println!(
            "commit connection: foreign_keys={} journal_mode={} synchronous={} busy_timeout_ms={}",
            diagnostics.foreign_keys as u8,
            diagnostics.journal_mode,
            diagnostics.synchronous,
            diagnostics.busy_timeout_ms
        );
    }

    assert_database(&path, 1);

    {
        let mut service = open_service(&path);
        let reopened = service
            .load(&expected.request_id)
            .expect("application read port must load the saved request");
        assert_eq!(reopened, expected);
        let diagnostics = service
            .into_inner()
            .diagnostics()
            .expect("reopened diagnostics must be readable");
        assert_verified_settings(&diagnostics);
        println!(
            "reopened connection: foreign_keys={} journal_mode={} synchronous={} busy_timeout_ms={}",
            diagnostics.foreign_keys as u8,
            diagnostics.journal_mode,
            diagnostics.synchronous,
            diagnostics.busy_timeout_ms
        );
    }

    assert_database(&path, 1);
}

#[test]
fn later_statement_failure_rolls_back_parent_and_child_rows() {
    let temporary = tempdir().expect("temporary directory must exist");
    let path = temporary.path().join("statement-rollback.sqlite");
    initialize_schema(&path);

    let connection = Connection::open(&path).expect("fixture connection must open");
    connection
        .execute(
            "CREATE TRIGGER s0_test_statement_failure \
             AFTER INSERT ON s0_payloads BEGIN \
                 SELECT RAISE(ABORT, 'forced later statement failure'); \
             END",
            [],
        )
        .expect("statement-failure trigger must be created");
    close(connection);

    {
        let mut service = open_service(&path);
        let error = service
            .handle(request("statement-rollback", "must roll back"))
            .expect_err("later statement must fail");
        assert_eq!(error.code, S0ErrorCode::CommitFailed);
        let serialized = serde_json::to_string(&error).expect("error must serialize");
        assert!(!serialized.contains("committed"));
        assert!(!serialized.contains("forced later statement failure"));
    }

    assert_database(&path, 0);
    println!("later-statement rollback verified after close/reopen: 0 parent rows, 0 child rows");
}

#[test]
fn genuine_deferred_foreign_key_commit_failure_returns_no_success_ack() {
    let temporary = tempdir().expect("temporary directory must exist");
    let path = temporary.path().join("commit-rollback.sqlite");
    initialize_schema(&path);

    let connection = Connection::open(&path).expect("fixture connection must open");
    connection
        .execute(
            "CREATE TRIGGER s0_test_deferred_commit_failure \
             AFTER INSERT ON s0_payloads BEGIN \
                 INSERT INTO s0_payloads (request_id, kind, echo_text, safe_integer) \
                 VALUES ('orphan-at-commit', 'echo', 'deferred FK failure', 0); \
             END",
            [],
        )
        .expect("deferred-commit-failure trigger must be created");
    close(connection);

    let request = request("commit-rollback", "commit must fail");
    let mut repository = S0SqliteRepository::open(&path).expect("repository must open");
    let storage_error = repository
        .commit(&request)
        .expect_err("the deferred FK must fail at COMMIT");
    match &storage_error {
        S0SqliteError::Commit(rusqlite::Error::SqliteFailure(code, _)) => {
            assert_eq!(
                code.extended_code,
                rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY
            );
            println!(
                "genuine COMMIT failure: SQLITE_CONSTRAINT_FOREIGNKEY extended_code={}",
                code.extended_code
            );
        }
        other => panic!("expected a real COMMIT-time FK error, got {other:?}"),
    }

    {
        let mut service = S0Service::new(repository);
        let application_error = service
            .handle(request)
            .expect_err("application service must not acknowledge a failed COMMIT");
        assert_eq!(application_error.code, S0ErrorCode::CommitFailed);
        assert_eq!(
            application_error.message,
            "The repository could not commit the request."
        );
        let serialized =
            serde_json::to_string(&application_error).expect("application error must serialize");
        assert!(!serialized.contains("committed"));
        assert!(!serialized.contains("SQLITE"));
    }

    assert_database(&path, 0);
    println!("deferred-FK COMMIT rollback verified after close/reopen; no committed:true response");
}

#[test]
fn invalid_malformed_and_oversized_inputs_create_no_rows() {
    let temporary = tempdir().expect("temporary directory must exist");
    let path = temporary.path().join("invalid-input.sqlite");
    let mut service = open_service(&path);

    let unsupported = S0Request {
        contract_version: S0_CONTRACT_VERSION + 1,
        ..request("unsupported", "no write")
    };
    assert_eq!(
        service
            .handle(unsupported)
            .expect_err("unsupported version")
            .code,
        S0ErrorCode::UnsupportedContractVersion
    );
    assert_eq!(
        service.handle_json("{").expect_err("malformed JSON").code,
        S0ErrorCode::MalformedRequest
    );

    let oversized_payload = request("oversized-payload", &"🦀".repeat(MAX_ECHO_TEXT_CHARS + 1));
    assert_eq!(
        service
            .handle(oversized_payload)
            .expect_err("oversized payload")
            .code,
        S0ErrorCode::PayloadTooLarge
    );

    let mut oversized_raw = serde_json::to_string(&request("oversized-raw", "no write"))
        .expect("request must serialize");
    oversized_raw.push_str(&" ".repeat(MAX_RAW_REQUEST_JSON_BYTES + 1 - oversized_raw.len()));
    assert_eq!(
        service
            .handle_json(&oversized_raw)
            .expect_err("oversized raw JSON")
            .code,
        S0ErrorCode::RequestTooLarge
    );
    drop(service);

    assert_database(&path, 0);
}

#[test]
fn wal_configuration_failure_is_rejected_without_fallback() {
    let temporary = tempdir().expect("temporary directory must exist");
    let path = temporary.path().join("readonly-wal.sqlite");
    initialize_schema(&path);

    let connection = Connection::open(&path).expect("fixture connection must open");
    let journal_mode: String = connection
        .query_row("PRAGMA journal_mode = DELETE", [], |row| row.get(0))
        .expect("fixture must leave WAL mode");
    assert_eq!(journal_mode.to_ascii_lowercase(), "delete");
    close(connection);

    let uri = format!("file:{}?mode=ro", path.to_string_lossy().replace('\\', "/"));
    let probe = Connection::open(&uri).expect("read-only SQLite URI must open");
    assert!(
        probe
            .execute("CREATE TABLE s0_must_not_be_created (id INTEGER)", [])
            .is_err(),
        "fixture URI must actually be read-only"
    );
    close(probe);

    match S0SqliteRepository::open(&uri) {
        Err(S0SqliteError::JournalModeNotWal) => {
            println!("WAL request returned a non-WAL mode and was rejected")
        }
        Err(S0SqliteError::Database(_)) => {
            println!("WAL request on a read-only file failed and was rejected")
        }
        Err(other) => panic!("unexpected WAL fixture error: {other:?}"),
        Ok(_) => panic!("read-only non-WAL database unexpectedly opened"),
    }

    let connection = Connection::open(&path).expect("database must reopen after rejection");
    let journal_mode: String = connection
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .expect("journal mode must be readable");
    assert_eq!(journal_mode.to_ascii_lowercase(), "delete");
    close(connection);
}

#[test]
fn unknown_newer_schema_is_rejected_without_destructive_changes() {
    let temporary = tempdir().expect("temporary directory must exist");
    let path = temporary.path().join("newer-schema.sqlite");
    let newer_version = S0_SCHEMA_VERSION + 1;

    let connection = Connection::open(&path).expect("fixture connection must open");
    connection
        .execute("CREATE TABLE sentinel (value TEXT NOT NULL)", [])
        .expect("sentinel table must be created");
    connection
        .execute("INSERT INTO sentinel (value) VALUES ('preserve me')", [])
        .expect("sentinel row must be inserted");
    connection
        .execute("PRAGMA user_version = 2", [])
        .expect("newer schema version must be set");
    close(connection);

    match S0SqliteRepository::open(&path) {
        Err(S0SqliteError::UnsupportedSchemaVersion(version)) => {
            assert_eq!(version, newer_version)
        }
        Err(other) => panic!("unexpected newer-schema error: {other:?}"),
        Ok(_) => panic!("newer schema unexpectedly opened"),
    }

    let connection = Connection::open(&path).expect("newer database must remain readable");
    let version = connection
        .query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
        .expect("schema version must remain readable");
    assert_eq!(version, newer_version);
    let sentinel: String = connection
        .query_row("SELECT value FROM sentinel", [], |row| row.get(0))
        .expect("sentinel row must remain");
    assert_eq!(sentinel, "preserve me");
    let s0_tables = connection
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master \
             WHERE type = 'table' AND name IN ('s0_requests', 's0_payloads')",
            [],
            |row| row.get::<_, i64>(0),
        )
        .expect("schema objects must be countable");
    assert_eq!(s0_tables, 0);
    close(connection);
    println!("newer schema rejected; user_version and sentinel data preserved");
}

#[test]
fn application_read_errors_are_typed_and_hide_storage_details() {
    let temporary = tempdir().expect("temporary directory must exist");
    let path = temporary.path().join("read-errors.sqlite");
    let expected = request("read-errors", "valid before fixture corruption");

    {
        let mut service = open_service(&path);
        let error = service.load("missing").expect_err("missing ID must fail");
        assert_eq!(error.code, S0ErrorCode::RequestNotFound);
        service
            .handle(expected.clone())
            .expect("request must commit");
    }

    let connection = Connection::open(&path).expect("fixture connection must open");
    connection
        .execute(
            "UPDATE s0_requests SET request_json = '{invalid' WHERE request_id = ?1",
            [expected.request_id.as_str()],
        )
        .expect("stored JSON fixture must be corrupted deliberately");
    close(connection);

    let mut service = open_service(&path);
    let error = service
        .load(&expected.request_id)
        .expect_err("invalid stored JSON must produce a read error");
    assert_eq!(error.code, S0ErrorCode::ReadFailed);
    assert_eq!(error.message, "The repository could not read the request.");
    let serialized = serde_json::to_string(&error).expect("error must serialize");
    assert!(!serialized.contains("invalid"));
    assert!(!serialized.contains("sqlite"));
    assert!(!serialized.contains("SELECT"));
}
