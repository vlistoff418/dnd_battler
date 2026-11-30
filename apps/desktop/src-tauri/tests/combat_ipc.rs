//! Desktop session integration: the canonical UI-round fixture is replayed
//! through the same gateway the Tauri commands use, proving that the IPC
//! composition root (SQLite store, OS dice, random event IDs, local-operator
//! policy) commits identical facts and serves an identical snapshot.

use std::path::PathBuf;

use encounter_forge_combat_engine::{CombatEvent, CombatSnapshot, CommandEnvelope, CommandOutcome};
use encounter_forge_desktop::combat_ipc::CombatState;

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../packages/contracts/combat/v1/fixtures")
        .join(name)
}

fn fixture_commands(name: &str) -> Vec<CommandEnvelope> {
    let bytes = std::fs::read(fixture_path(name)).expect("fixture file exists");
    serde_json::from_slice(&bytes).expect("fixture parses")
}

fn fixture_events(name: &str) -> Vec<CombatEvent> {
    let bytes = std::fs::read(fixture_path(name)).expect("fixture file exists");
    serde_json::from_slice(&bytes).expect("fixture parses")
}

fn fixture_snapshot(name: &str) -> CombatSnapshot {
    let bytes = std::fs::read(fixture_path(name)).expect("fixture file exists");
    serde_json::from_slice(&bytes).expect("fixture parses")
}

#[test]
fn ui_round_fixture_replays_through_desktop_session() {
    let temp = tempfile::tempdir().expect("temp directory");
    let state = CombatState::new(temp.path().to_path_buf());
    state
        .create_encounter("ui-round-encounter")
        .expect("create encounter");

    let commands = fixture_commands("ui-round-commands.json");
    let expected_events = fixture_events("ui-round-events.json");
    let expected_snapshot = fixture_snapshot("ui-round-snapshot.json");
    assert_eq!(commands.len(), 19);

    for envelope in &commands {
        let outcome = state.submit(envelope.clone()).expect("submit succeeds");
        match outcome {
            CommandOutcome::Accepted { .. } => {}
            CommandOutcome::Rejected { code, details, .. } => {
                panic!(
                    "command {} rejected: {code:?}: {details}",
                    envelope.command_id
                )
            }
        }
    }

    let encounter =
        encounter_forge_domain::EncounterId::new("ui-round-encounter").expect("valid encounter ID");
    let snapshot = state.snapshot(&encounter).expect("snapshot");
    assert_eq!(snapshot, expected_snapshot);

    // Event IDs are random in the desktop session, so the journal is compared
    // on committed facts: payloads, sequence, revision, and command linkage.
    let events = state.events(&encounter).expect("events");
    assert_eq!(events.len(), expected_events.len());
    for (actual, expected) in events.iter().zip(&expected_events) {
        assert_eq!(actual.payload, expected.payload);
        assert_eq!(actual.metadata.sequence, expected.metadata.sequence);
        assert_eq!(actual.metadata.revision, expected.metadata.revision);
        assert_eq!(actual.metadata.command_id, expected.metadata.command_id);
    }

    // Reopen: a fresh session over the same database serves the same snapshot
    // and journal, and the encounter appears in the reopen list.
    let reopened = CombatState::new(temp.path().to_path_buf());
    let snapshot_after_reopen = reopened
        .snapshot(&encounter)
        .expect("snapshot after reopen");
    assert_eq!(snapshot_after_reopen, expected_snapshot);
    let events_after_reopen = reopened.events(&encounter).expect("events after reopen");
    assert_eq!(events_after_reopen, events);
    let summaries = reopened.list_encounters().expect("list encounters");
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].encounter_id, encounter);
    assert_eq!(summaries[0].revision.get(), 19);

    // Idempotent retry after the restart replays the stored receipt.
    let replayed = reopened
        .submit(commands.last().expect("commands").clone())
        .expect("idempotent resubmit");
    match replayed {
        CommandOutcome::Accepted { revision, .. } => assert_eq!(revision.get(), 19),
        CommandOutcome::Rejected { .. } => panic!("a committed command must replay its receipt"),
    }
    let snapshot_after_replay = reopened
        .snapshot(&encounter)
        .expect("snapshot after replay");
    assert_eq!(snapshot_after_replay, expected_snapshot);
}

#[test]
fn dice_test_encounter_pins_the_extra_profile_without_changing_normal_encounters() {
    let temp = tempfile::tempdir().expect("temp directory");
    let state = CombatState::new(temp.path().to_path_buf());
    let normal = state.create_encounter("normal").expect("normal encounter");
    let test = state
        .create_encounter_with_dice_test("dice-test", true)
        .expect("dice test encounter");
    let normal = state
        .snapshot(&normal.encounter_id)
        .expect("normal snapshot");
    let test = state.snapshot(&test.encounter_id).expect("test snapshot");
    assert_eq!(normal.definitions.len(), 2);
    assert_eq!(test.definitions.len(), 3);
    assert!(
        test.definitions
            .iter()
            .any(|definition| definition.id.as_str() == "demo-multi-dice-hero")
    );
}
