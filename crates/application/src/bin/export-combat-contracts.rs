use std::{
    convert::Infallible,
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use encounter_forge_application::combat::{
    ActionOptions, CombatCommandPort, CombatGateway, CombatReadPort, CoverEstimate,
    EncounterRecord, InMemoryCombatRepository, MovementOptions, MovementPreview, QueryError,
    StaticControllerPolicy, TargetOptions, TransportError,
};
use encounter_forge_combat_engine::{
    COMBAT_CONTRACT_VERSION, CombatCommand, CombatSnapshot, CommandEnvelope, CommandOutcome,
    CommandSource, DecisionContext, ENCOUNTER_SCHEMA_VERSION, EVENT_SCHEMA_VERSION, EncounterState,
    EventIdFactory, RecordedRoll, RollRequest,
};
use encounter_forge_domain::{
    CommandId, ControllerId, CorrelationId, EncounterId, EventId, EventSequence, Revision,
    ruleset_5e_2014,
};
use schemars::{JsonSchema, schema_for};
use serde::Serialize;
use serde_json::json;

struct Artifact {
    path: &'static str,
    bytes: Vec<u8>,
}

struct FixtureEventIds;

impl EventIdFactory for FixtureEventIds {
    type Error = Infallible;

    fn next_event_id(
        &mut self,
        _encounter: &EncounterId,
        sequence: EventSequence,
    ) -> Result<EventId, Self::Error> {
        EventId::new(format!("fixture-event-{}", sequence.get()))
            .map_err(|_| unreachable!("static fixture event ID is valid"))
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let check = match (args.next().as_deref(), args.next()) {
        (None, None) => false,
        (Some("--check"), None) => true,
        _ => {
            return Err("usage: cargo run -p encounter-forge-application --bin export-combat-contracts -- [--check]".to_owned());
        }
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let artifacts = generated_artifacts()?;
    if check {
        check_artifacts(&root, &artifacts)?;
        println!(
            "Combat contract drift check passed ({} files).",
            artifacts.len()
        );
    } else {
        write_artifacts(&root, &artifacts)?;
        println!("Generated combat contracts ({} files).", artifacts.len());
    }
    Ok(())
}

fn generated_artifacts() -> Result<Vec<Artifact>, String> {
    let mut artifacts = vec![
        schema::<CommandEnvelope>("packages/contracts/combat/v1/CommandEnvelope.schema.json")?,
        schema::<CommandOutcome>("packages/contracts/combat/v1/CommandOutcome.schema.json")?,
        schema::<CombatSnapshot>("packages/contracts/combat/v1/CombatSnapshot.schema.json")?,
        schema::<DecisionContext>("packages/contracts/combat/v1/DecisionContext.schema.json")?,
        schema::<RollRequest>("packages/contracts/combat/v1/RollRequest.schema.json")?,
        schema::<RecordedRoll>("packages/contracts/combat/v1/RecordedRoll.schema.json")?,
        schema::<ActionOptions>("packages/contracts/combat/v1/ActionOptions.schema.json")?,
        schema::<MovementOptions>("packages/contracts/combat/v1/MovementOptions.schema.json")?,
        schema::<MovementPreview>("packages/contracts/combat/v1/MovementPreview.schema.json")?,
        schema::<CoverEstimate>("packages/contracts/combat/v1/CoverEstimate.schema.json")?,
        schema::<TargetOptions>("packages/contracts/combat/v1/TargetOptions.schema.json")?,
        schema::<TransportError>("packages/contracts/combat/v1/TransportError.schema.json")?,
        schema::<QueryError>("packages/contracts/combat/v1/QueryError.schema.json")?,
    ];
    artifacts.extend(fixture_artifacts()?);
    artifacts.push(json_artifact(
        "packages/contracts/combat/v1/manifest.json",
        &json!({
            "contract": "combat",
            "contractVersion": COMBAT_CONTRACT_VERSION,
            "encounterSchemaVersion": ENCOUNTER_SCHEMA_VERSION,
            "eventSchemaVersion": EVENT_SCHEMA_VERSION,
            "generators": { "jsonSchema": "schemars" },
            "policies": {
                "unknownFields": "reject where supported by Serde; runtime validation remains authoritative",
                "revision": "unsigned 32-bit JSON integer",
                "canonicalCollections": "BTreeMap/BTreeSet or explicitly ordered Vec",
                "typescript": "not generated until the UI consumes combat DTOs"
            },
            "artifacts": {
                "jsonSchemas": [
                    "packages/contracts/combat/v1/CommandEnvelope.schema.json",
                    "packages/contracts/combat/v1/CommandOutcome.schema.json",
                    "packages/contracts/combat/v1/CombatSnapshot.schema.json",
                    "packages/contracts/combat/v1/DecisionContext.schema.json",
                    "packages/contracts/combat/v1/RollRequest.schema.json",
                    "packages/contracts/combat/v1/RecordedRoll.schema.json",
                    "packages/contracts/combat/v1/ActionOptions.schema.json",
                    "packages/contracts/combat/v1/MovementOptions.schema.json",
                    "packages/contracts/combat/v1/MovementPreview.schema.json",
                    "packages/contracts/combat/v1/CoverEstimate.schema.json",
                    "packages/contracts/combat/v1/TargetOptions.schema.json",
                    "packages/contracts/combat/v1/TransportError.schema.json",
                    "packages/contracts/combat/v1/QueryError.schema.json"
                ],
                "fixtures": [
                    "packages/contracts/combat/v1/fixtures/command.json",
                    "packages/contracts/combat/v1/fixtures/accepted.json",
                    "packages/contracts/combat/v1/fixtures/rejected.json",
                    "packages/contracts/combat/v1/fixtures/snapshot.json"
                ]
            }
        }),
    )?);
    Ok(artifacts)
}

fn fixture_artifacts() -> Result<Vec<Artifact>, String> {
    let encounter = EncounterId::new("fixture-encounter").map_err(|error| error.to_string())?;
    let state = EncounterState::new(
        encounter.clone(),
        ruleset_5e_2014().map_err(|error| error.to_string())?,
    );
    let repository = InMemoryCombatRepository::new([EncounterRecord::new(state)])
        .map_err(|error| error.to_owned())?;
    let policy = StaticControllerPolicy::single_test(
        ControllerId::new("fixture-controller").map_err(|error| error.to_string())?,
    );
    let mut gateway = CombatGateway::new(repository, policy, FixtureEventIds);
    let command = CommandEnvelope {
        contract_version: COMBAT_CONTRACT_VERSION,
        command_id: CommandId::new("fixture-command").map_err(|error| error.to_string())?,
        encounter_id: encounter.clone(),
        expected_revision: Revision::ZERO,
        actor: None,
        source: CommandSource::Test {
            controller_id: ControllerId::new("fixture-controller")
                .map_err(|error| error.to_string())?,
        },
        correlation_id: CorrelationId::new("fixture-correlation")
            .map_err(|error| error.to_string())?,
        payload: CombatCommand::BeginInitiativeSetup {},
    };
    let accepted = gateway
        .submit(command.clone())
        .map_err(|error| error.message)?;
    let rejected = gateway
        .submit(CommandEnvelope {
            payload: CombatCommand::Pause {},
            expected_revision: Revision::new(1),
            ..command.clone()
        })
        .map_err(|error| error.message)?;
    let snapshot = gateway
        .snapshot(&encounter)
        .map_err(|error| format!("{error:?}"))?;
    if !matches!(accepted, CommandOutcome::Accepted { .. })
        || !matches!(rejected, CommandOutcome::Rejected { .. })
    {
        return Err("unexpected fixture gateway outcome".to_owned());
    }
    Ok(vec![
        json_artifact(
            "packages/contracts/combat/v1/fixtures/command.json",
            &command,
        )?,
        json_artifact(
            "packages/contracts/combat/v1/fixtures/accepted.json",
            &accepted,
        )?,
        json_artifact(
            "packages/contracts/combat/v1/fixtures/rejected.json",
            &rejected,
        )?,
        json_artifact(
            "packages/contracts/combat/v1/fixtures/snapshot.json",
            &snapshot,
        )?,
    ])
}

fn schema<T: JsonSchema>(path: &'static str) -> Result<Artifact, String> {
    json_artifact(path, &schema_for!(T))
}

fn json_artifact<T: Serialize>(path: &'static str, value: &T) -> Result<Artifact, String> {
    let mut output = serde_json::to_string_pretty(value)
        .map_err(|_| format!("could not serialize JSON artifact: {path}"))?;
    output.push('\n');
    Ok(Artifact {
        path,
        bytes: output.into_bytes(),
    })
}

fn write_artifacts(root: &Path, artifacts: &[Artifact]) -> Result<(), String> {
    for artifact in artifacts {
        let path = root.join(artifact.path);
        let parent = path
            .parent()
            .ok_or_else(|| format!("invalid generated artifact path: {}", artifact.path))?;
        fs::create_dir_all(parent)
            .map_err(|_| format!("could not create parent for: {}", artifact.path))?;
        fs::write(&path, &artifact.bytes)
            .map_err(|_| format!("could not write generated artifact: {}", artifact.path))?;
    }
    Ok(())
}

fn check_artifacts(root: &Path, artifacts: &[Artifact]) -> Result<(), String> {
    for artifact in artifacts {
        let actual = fs::read(root.join(artifact.path)).map_err(|_| {
            format!(
                "missing or unreadable generated artifact: {}",
                artifact.path
            )
        })?;
        if actual != artifact.bytes {
            return Err(format!(
                "generated artifact drift: {}; regenerate combat contracts",
                artifact.path
            ));
        }
    }
    Ok(())
}
