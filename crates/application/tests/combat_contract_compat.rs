use std::convert::Infallible;

use encounter_forge_application::combat::{
    CombatCommandPort, CombatGateway, CombatReadPort, EncounterRecord, InMemoryCombatRepository,
    StaticControllerPolicy,
};
use encounter_forge_combat_engine::{
    CombatCommand, CombatSnapshot, CommandEnvelope, CommandOutcome, EventIdFactory, RejectionCode,
};
use encounter_forge_domain::{EncounterId, EventId, EventSequence};
use serde_json::{Value, json};

const COMMAND: &str = include_str!("../../../packages/contracts/combat/v1/fixtures/command.json");
const ACCEPTED: &str = include_str!("../../../packages/contracts/combat/v1/fixtures/accepted.json");
const REJECTED: &str = include_str!("../../../packages/contracts/combat/v1/fixtures/rejected.json");
const SNAPSHOT: &str = include_str!("../../../packages/contracts/combat/v1/fixtures/snapshot.json");

struct ContractEventIds;

impl EventIdFactory for ContractEventIds {
    type Error = Infallible;

    fn next_event_id(
        &mut self,
        _encounter: &EncounterId,
        sequence: EventSequence,
    ) -> Result<EventId, Self::Error> {
        match EventId::new(format!("fixture-event-{}", sequence.get())) {
            Ok(id) => Ok(id),
            Err(_) => unreachable!("static fixture ID is valid"),
        }
    }
}

fn contract_gateway()
-> CombatGateway<InMemoryCombatRepository, StaticControllerPolicy, ContractEventIds> {
    let state = encounter_forge_combat_engine::EncounterState::new(
        EncounterId::new("fixture-encounter").expect("valid ID"),
        encounter_forge_domain::ruleset_5e_2014().expect("valid ruleset"),
    );
    CombatGateway::new(
        InMemoryCombatRepository::new([EncounterRecord::new(state)]).expect("repository"),
        StaticControllerPolicy::single_test(
            encounter_forge_domain::ControllerId::new("fixture-controller").expect("valid ID"),
        ),
        ContractEventIds,
    )
}

#[test]
fn generated_v1_fixtures_match_real_gateway_and_read_port() {
    let command: CommandEnvelope = serde_json::from_str(COMMAND).expect("command fixture");
    let expected_accepted: CommandOutcome =
        serde_json::from_str(ACCEPTED).expect("accepted fixture");
    let expected_rejected: CommandOutcome =
        serde_json::from_str(REJECTED).expect("rejected fixture");
    let expected_snapshot: CombatSnapshot =
        serde_json::from_str(SNAPSHOT).expect("snapshot fixture");
    let mut gateway = contract_gateway();

    let accepted = gateway.submit(command.clone()).expect("accepted command");
    assert_eq!(accepted, expected_accepted);
    let rejected = gateway
        .submit(CommandEnvelope {
            payload: CombatCommand::Pause {},
            expected_revision: encounter_forge_domain::Revision::new(1),
            ..command
        })
        .expect("rejected command");
    assert_eq!(rejected, expected_rejected);
    assert_eq!(
        gateway
            .snapshot(&EncounterId::new("fixture-encounter").expect("valid ID"))
            .expect("snapshot"),
        expected_snapshot
    );
}

#[test]
fn malformed_unknown_fields_and_invalid_ids_are_rejected_at_deserialization() {
    let mut root: Value = serde_json::from_str(COMMAND).expect("command JSON");
    root["unexpected"] = json!(true);
    assert!(serde_json::from_value::<CommandEnvelope>(root).is_err());

    let mut invalid_id: Value = serde_json::from_str(COMMAND).expect("command JSON");
    invalid_id["commandId"] = json!("");
    assert!(serde_json::from_value::<CommandEnvelope>(invalid_id).is_err());

    let mut unknown_payload_field: Value = serde_json::from_str(COMMAND).expect("command JSON");
    unknown_payload_field["payload"]["unexpected"] = json!(true);
    assert!(serde_json::from_value::<CommandEnvelope>(unknown_payload_field).is_err());
}

#[test]
fn unsupported_contract_version_is_rejected_without_a_fact_or_receipt() {
    let mut gateway = contract_gateway();
    let mut command: CommandEnvelope = serde_json::from_str(COMMAND).expect("command fixture");
    command.contract_version += 1;
    let outcome = gateway.submit(command).expect("structured rejection");
    assert!(matches!(
        outcome,
        CommandOutcome::Rejected {
            code: RejectionCode::UnsupportedContractVersion,
            ..
        }
    ));
    let record = gateway
        .repository()
        .record(&EncounterId::new("fixture-encounter").expect("valid ID"))
        .expect("record");
    assert!(record.events.is_empty());
    assert!(record.receipts.is_empty());
}

#[test]
fn every_generated_schema_and_manifest_is_valid_json_with_the_expected_version() {
    let manifest: Value = serde_json::from_str(include_str!(
        "../../../packages/contracts/combat/v1/manifest.json"
    ))
    .expect("manifest JSON");
    assert_eq!(manifest["contractVersion"], 1);
    assert_eq!(manifest["encounterSchemaVersion"], 1);
    assert_eq!(manifest["eventSchemaVersion"], 1);
    for name in [
        "CommandEnvelope",
        "CommandOutcome",
        "CombatSnapshot",
        "DecisionContext",
        "RollRequest",
        "RecordedRoll",
        "ActionOptions",
        "MovementOptions",
        "MovementPreview",
        "CoverEstimate",
        "TargetOptions",
        "TransportError",
        "QueryError",
    ] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/contracts/combat/v1")
            .join(format!("{name}.schema.json"));
        let text = std::fs::read_to_string(path).expect("generated schema must exist");
        let schema: Value = serde_json::from_str(&text).expect("schema must be valid JSON");
        assert!(
            schema.get("$schema").is_some(),
            "{name} has no JSON Schema dialect"
        );
    }
}
