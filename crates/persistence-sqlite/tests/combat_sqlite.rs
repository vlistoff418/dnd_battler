//! Integration coverage for the durable combat store: connection discipline,
//! schema versioning, port validation, and save/reopen equivalence with the
//! in-memory repository (S2-003).

use encounter_forge_application::combat::{
    CombatCommandPort, CombatGateway, CombatReadPort, CombatRepository, EncounterRecord,
    StaticControllerPolicy,
};
use encounter_forge_combat_engine::{CombatCommand, CommandOutcome, RejectionCode};
use encounter_forge_domain::{EncounterId, GridPosition};
use encounter_forge_persistence_sqlite::{
    COMBAT_BUSY_TIMEOUT_MS, COMBAT_SCHEMA_VERSION, CombatSqliteError, CombatSqliteRepository,
};
use encounter_forge_test_support::{SequentialEventIds, basic_map, command, ruling, setup_state};
use tempfile::TempDir;

const ENCOUNTER: &str = "encounter-1";

type SqliteGateway =
    CombatGateway<CombatSqliteRepository, StaticControllerPolicy, SequentialEventIds>;
type MemoryGateway = CombatGateway<
    encounter_forge_application::combat::InMemoryCombatRepository,
    StaticControllerPolicy,
    SequentialEventIds,
>;

fn test_policy() -> StaticControllerPolicy {
    StaticControllerPolicy::single_test(
        encounter_forge_domain::ControllerId::new("test-controller").expect("valid controller ID"),
    )
}

fn temp_db(temp: &TempDir) -> std::path::PathBuf {
    temp.path().join("combat.db")
}

fn open_sqlite(path: &std::path::Path) -> Result<SqliteGateway, CombatSqliteError> {
    let repository = CombatSqliteRepository::open(path)?;
    Ok(CombatGateway::new(
        repository,
        test_policy(),
        SequentialEventIds,
    ))
}

fn memory_gateway() -> MemoryGateway {
    let record = EncounterRecord::new(setup_state());
    let repository = encounter_forge_application::combat::InMemoryCombatRepository::new([record])
        .expect("valid in-memory record");
    CombatGateway::new(repository, test_policy(), SequentialEventIds)
}

fn create_sqlite(path: &std::path::Path) -> SqliteGateway {
    let mut repository = CombatSqliteRepository::open(path).expect("open combat store");
    repository
        .create(EncounterRecord::new(setup_state()))
        .expect("create encounter record");
    CombatGateway::new(repository, test_policy(), SequentialEventIds)
}

fn expect_accepted(outcome: CommandOutcome) -> (u32, usize) {
    match outcome {
        CommandOutcome::Accepted {
            revision, events, ..
        } => (revision.get(), events.len()),
        CommandOutcome::Rejected { code, details, .. } => {
            panic!("expected acceptance, got {code:?}: {details}")
        }
    }
}

fn scenario_commands() -> Vec<encounter_forge_combat_engine::CommandEnvelope> {
    vec![
        command(
            "cmd-01-set-map",
            0,
            CombatCommand::SetMap {
                map: Box::new(basic_map()),
            },
        ),
        command(
            "cmd-02-place",
            1,
            CombatCommand::PlaceParticipant {
                participant: encounter_forge_domain::ParticipantId::new("goblin-1")
                    .expect("valid participant ID"),
                position: GridPosition { x: 3, y: 3 },
            },
        ),
        command("cmd-03-ruling", 2, ruling("goblin-1", 5)),
    ]
}

#[test]
fn open_configures_durable_connection() {
    let temp = TempDir::new().expect("temp directory");
    let repository = CombatSqliteRepository::open(temp_db(&temp)).expect("open combat store");
    let diagnostics = repository.diagnostics().expect("diagnostics");
    assert!(diagnostics.foreign_keys);
    assert_eq!(diagnostics.journal_mode.to_ascii_lowercase(), "wal");
    assert_eq!(diagnostics.synchronous, 2);
    assert_eq!(diagnostics.busy_timeout_ms, COMBAT_BUSY_TIMEOUT_MS);
}

#[test]
fn create_and_load_roundtrip_preserves_record() {
    let temp = TempDir::new().expect("temp directory");
    let path = temp_db(&temp);
    let record = EncounterRecord::new(setup_state());
    let encounter = record.state.id().clone();
    let mut repository = CombatSqliteRepository::open(&path).expect("open combat store");
    repository.create(record.clone()).expect("create");
    let loaded = repository
        .load(&encounter)
        .expect("load")
        .expect("record exists");
    assert_eq!(loaded, record);

    let summaries = repository.list_encounters().expect("list encounters");
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].encounter_id, encounter);
    assert_eq!(summaries[0].revision.get(), 0);

    // A second create with the same ID must not overwrite the record.
    let error = repository
        .create(EncounterRecord::new(setup_state()))
        .expect_err("duplicate create must fail");
    assert!(matches!(error, CombatSqliteError::InvalidData(_)));
    let loaded = repository
        .load(&encounter)
        .expect("load")
        .expect("record exists");
    assert_eq!(loaded, record);
}

#[test]
fn sqlite_and_memory_gateways_commit_identical_facts() {
    let temp = TempDir::new().expect("temp directory");
    let path = temp_db(&temp);
    let mut sqlite = create_sqlite(&path);
    let mut memory = memory_gateway();

    for envelope in scenario_commands() {
        let sqlite_outcome = sqlite.submit(envelope.clone()).expect("sqlite submit");
        let memory_outcome = memory.submit(envelope).expect("memory submit");
        assert_eq!(sqlite_outcome, memory_outcome);
        expect_accepted(sqlite_outcome);
    }

    let encounter = EncounterId::new(ENCOUNTER).expect("valid encounter ID");
    let sqlite_record = sqlite
        .repository()
        .load(&encounter)
        .expect("sqlite load")
        .expect("record exists");
    let memory_record = memory
        .repository()
        .load(&encounter)
        .expect("memory load")
        .expect("record exists");
    assert_eq!(sqlite_record, memory_record);
    assert_eq!(sqlite_record.state.revision().get(), 3);
    assert_eq!(sqlite_record.receipts.len(), 3);
    let sqlite_snapshot = sqlite.snapshot(&encounter).expect("sqlite snapshot");
    let memory_snapshot = memory.snapshot(&encounter).expect("memory snapshot");
    assert_eq!(sqlite_snapshot, memory_snapshot);
}

#[test]
fn reopen_preserves_state_events_and_idempotent_receipts() {
    let temp = TempDir::new().expect("temp directory");
    let path = temp_db(&temp);
    let encounter = EncounterId::new(ENCOUNTER).expect("valid encounter ID");
    let commands = scenario_commands();

    let before_restart;
    let last_outcome;
    {
        let mut gateway = create_sqlite(&path);
        let mut outcome = None;
        for envelope in &commands {
            outcome = Some(gateway.submit(envelope.clone()).expect("submit"));
        }
        last_outcome = outcome.expect("submitted commands");
        before_restart = gateway
            .repository()
            .load(&encounter)
            .expect("load")
            .expect("record exists");
    }

    // Reopen: the projection, journal, and receipts survive the restart.
    let mut gateway = open_sqlite(&path).expect("reopen combat store");
    let after_restart = gateway
        .repository()
        .load(&encounter)
        .expect("load")
        .expect("record exists");
    assert_eq!(before_restart, after_restart);

    // Resubmitting an already committed command replays the stored receipt
    // instead of mutating gameplay state.
    let replayed = gateway
        .submit(commands.last().expect("commands").clone())
        .expect("idempotent resubmit");
    assert_eq!(replayed, last_outcome);
    let after_replay = gateway
        .repository()
        .load(&encounter)
        .expect("load")
        .expect("record exists");
    assert_eq!(after_restart, after_replay);
}

#[test]
fn stale_revision_is_rejected_without_persistence() {
    let temp = TempDir::new().expect("temp directory");
    let path = temp_db(&temp);
    let encounter = EncounterId::new(ENCOUNTER).expect("valid encounter ID");
    let mut gateway = create_sqlite(&path);
    let commands = scenario_commands();
    let accepted = gateway.submit(commands[0].clone()).expect("submit");
    expect_accepted(accepted);
    let before = gateway
        .repository()
        .load(&encounter)
        .expect("load")
        .expect("record exists");

    let stale = command(
        "cmd-04-stale",
        0,
        CombatCommand::SetMap {
            map: Box::new(basic_map()),
        },
    );
    let rejected = gateway.submit(stale).expect("submit stale");
    match rejected {
        CommandOutcome::Rejected {
            code,
            current_revision,
            ..
        } => {
            assert_eq!(code, RejectionCode::RevisionConflict);
            assert_eq!(current_revision.get(), 1);
        }
        CommandOutcome::Accepted { .. } => panic!("stale revision must be rejected"),
    }
    let after = gateway
        .repository()
        .load(&encounter)
        .expect("load")
        .expect("record exists");
    assert_eq!(before, after);
}

#[test]
fn unsupported_schema_version_is_rejected() {
    let temp = TempDir::new().expect("temp directory");
    let path = temp_db(&temp);
    {
        let repository = CombatSqliteRepository::open(&path).expect("open combat store");
        drop(repository);
    }
    {
        let connection = rusqlite::Connection::open(&path).expect("raw connection");
        connection
            .execute(
                &format!("PRAGMA user_version = {}", COMBAT_SCHEMA_VERSION + 1),
                [],
            )
            .expect("bump schema version");
    }
    match CombatSqliteRepository::open(&path) {
        Err(CombatSqliteError::UnsupportedSchemaVersion(version)) => {
            assert_eq!(version, COMBAT_SCHEMA_VERSION + 1);
        }
        Err(_) => panic!("expected an unsupported schema version error"),
        Ok(_) => panic!("unsupported schema version must be rejected"),
    }
}

#[test]
fn incremental_reads_match_complete_journal_after_reopen() {
    use encounter_forge_domain::EventSequence;

    let temp = TempDir::new().expect("temp directory");
    let path = temp_db(&temp);
    let encounter = EncounterId::new(ENCOUNTER).expect("valid encounter ID");
    let commands = scenario_commands();
    let mut gateway = create_sqlite(&path);
    for envelope in &commands {
        expect_accepted(gateway.submit(envelope.clone()).expect("submit"));
    }
    let journal = gateway.events(&encounter).expect("complete journal");
    let snapshot = gateway.snapshot(&encounter).expect("projection");
    drop(gateway);

    let gateway = open_sqlite(&path).expect("reopen");
    for cursor in 0..=snapshot.last_sequence.get() {
        assert_eq!(
            gateway
                .events_after(&encounter, EventSequence::new(cursor))
                .expect("event tail"),
            journal[cursor as usize..],
        );
    }
    let context = gateway
        .repository()
        .load_command_context(&encounter, &commands[0].command_id)
        .expect("command context")
        .expect("encounter");
    assert_eq!(context.state.read_model().expect("projection"), snapshot);
    assert!(context.receipt.is_some());
}

#[test]
fn corrupted_journal_is_rejected_even_after_validation_cache_is_warm() {
    // Each mutation is committed by a separate connection, as it would be
    // after an out-of-band edit or corruption of a stored save.
    for mutation in [
        "DELETE FROM combat_events WHERE sequence = 1",
        "DELETE FROM combat_events WHERE sequence = 2",
        "DELETE FROM combat_events WHERE sequence = (SELECT MAX(sequence) FROM combat_events)",
        "DELETE FROM combat_events",
        "UPDATE combat_events SET event_json = json_set(event_json, '$.metadata.sequence', 99) WHERE sequence = 1",
        "UPDATE combat_events SET event_json = json_set(event_json, '$.metadata.encounterId', 'wrong-encounter') WHERE sequence = 1",
        "UPDATE combat_events SET event_json = json_set(event_json, '$.metadata.revision', 99) WHERE sequence = 1",
        "UPDATE combat_events SET event_json = json_set(event_json, '$.metadata.eventId', (SELECT json_extract(event_json, '$.metadata.eventId') FROM combat_events WHERE sequence = 1)) WHERE sequence = 2",
        "UPDATE combat_events SET sequence = 0 WHERE sequence = 1",
        "DELETE FROM combat_receipts WHERE revision = 1",
        "UPDATE combat_receipts SET revision = 99 WHERE revision = 1",
    ] {
        let temp = TempDir::new().expect("temp directory");
        let path = temp_db(&temp);
        let encounter = EncounterId::new(ENCOUNTER).expect("valid encounter ID");
        let mut gateway = create_sqlite(&path);
        for envelope in scenario_commands() {
            expect_accepted(gateway.submit(envelope).expect("submit"));
        }
        assert!(
            gateway.snapshot(&encounter).is_ok(),
            "warm the verified history"
        );
        let writer = rusqlite::Connection::open(&path).expect("external connection");
        writer.execute(mutation, []).expect("inject corruption");
        drop(writer);
        assert!(
            gateway.snapshot(&encounter).is_err(),
            "cached read accepted: {mutation}"
        );
        assert!(
            gateway.repository().load(&encounter).is_err(),
            "full read accepted: {mutation}"
        );
        drop(gateway);
        let reopened = open_sqlite(&path).expect("reopen");
        assert!(
            reopened.snapshot(&encounter).is_err(),
            "reopen accepted: {mutation}"
        );
    }
}
