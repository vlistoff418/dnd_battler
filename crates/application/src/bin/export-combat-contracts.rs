use std::{
    convert::Infallible,
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use encounter_forge_application::combat::{
    ActionOptions, CombatCommandPort, CombatGateway, CombatReadPort, CoverEstimate,
    EncounterRecord, EncounterSummary, InMemoryCombatRepository, MovementOptions, MovementPreview,
    QueryError, StaticControllerPolicy, TargetOptions, TransportError,
};
use encounter_forge_application::demo;
use encounter_forge_combat_engine::{
    COMBAT_CONTRACT_VERSION, CombatCommand, CombatEvent, CombatSnapshot, CommandEnvelope,
    CommandOutcome, CommandSource, DecisionContext, ENCOUNTER_SCHEMA_VERSION, EVENT_SCHEMA_VERSION,
    EncounterState, EventIdFactory, RecordedRoll, RollRequest, RollSubmission,
};
use encounter_forge_domain::{
    CommandId, ControllerId, CorrelationId, EncounterId, EventId, EventSequence, GridPosition,
    ParticipantId, Revision, ruleset_5e_2014,
};
use schemars::{JsonSchema, schema_for};
use serde::Serialize;
use serde_json::json;
use ts_rs::{Config, TS};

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

/// One entry per exported combat DTO; the same list drives the TypeScript
/// artifacts and the manifest, so the drift gate covers every file.
macro_rules! exported_types {
    ($($name:ident),* $(,)?) => {
        vec![$(typescript::<$name>(concat!(
            "apps/desktop/src/generated/combat/",
            stringify!($name),
            ".ts"
        ))?),*]
    };
}

fn typescript_artifacts() -> Result<Vec<Artifact>, String> {
    use encounter_forge_application::combat::{
        ActionAvailability, ActionCommandKind, ActionOption, ActionQuery, CoverQuery, CoverReason,
        CoverStatus, MovementPreviewQuery, MovementPreviewStep, MovementQuery, QueryReasonCode,
        ReachableCell, SelectionRequirements, TargetQuery, TransportErrorCode,
    };
    use encounter_forge_combat_engine::{
        ActiveTurn, AdvantageMode, AppliedDamage, AppliedDefense, AttackOutcome, ChoiceDescriptor,
        CombatEvent, ConfirmedOutcome, ContinuationFrame, ContinuationOperand, DecisionChoice,
        DecisionKind, DiceGroup, EventMetadata, EventPayload, GameTime, InitiativeEntry,
        MovementMode, PendingResolution, PendingResolutionId, RejectionCode, ResolutionState,
        ResourceCost, RollKind, RollMethod, RollModifier, RollOutcome, RollRequestInput,
        RollSubmission, Ruling, RulingOperation, ScenePhase,
    };
    // The exporter intentionally covers the entire public domain contract
    // surface, so the full namespace stays in scope for the macro list.
    use encounter_forge_domain::*;
    Ok(exported_types![
        // domain identifiers and versioned values
        ActionId,
        ChoiceId,
        CausationId,
        ClassId,
        CommandId,
        ConditionId,
        ContentPackId,
        ControllerId,
        CorrelationId,
        DecisionId,
        DefinitionId,
        EffectId,
        EncounterId,
        EventId,
        FactionId,
        FeatureId,
        HandlerId,
        HandlerPhaseId,
        InitiativeEntryId,
        ItemId,
        LanguageId,
        MapId,
        ParticipantId,
        ResourceId,
        RollContextId,
        RollRequestId,
        RuleId,
        RulesetId,
        SourceId,
        SpellId,
        SubclassId,
        TurnId,
        Revision,
        EventSequence,
        DefinitionRevision,
        HandlerVersion,
        RulesetVersion,
        SchemaVersion,
        VersionedDefinitionRef,
        RulesetRef,
        Language,
        // domain maps
        WorldPoint,
        GridEdge,
        MapGrid,
        GridCalibration,
        MapAssetRef,
        MapDefinition,
        CoverDegree,
        // domain attacks
        DamageDice,
        DamageComponent,
        AttackKind,
        AttackBonusModel,
        WeaponProperty,
        AttackProfile,
        // domain creatures
        LocalizedText,
        SupportStatus,
        ContentProvenance,
        CreatureKind,
        SizeCategory,
        CreatureType,
        Ability,
        AbilityScores,
        ProficiencyLevel,
        ProficiencySet,
        ProficiencyBonusSource,
        CheckModifierModel,
        ArmorClassBase,
        ConditionalModifier,
        ArmorClassProfile,
        HitDicePool,
        HitPointDefinition,
        CombatStats,
        MovementSpeeds,
        Sense,
        DamageType,
        DefenseCondition,
        DamageDefense,
        DefenseProfile,
        RuleHandlerRef,
        ActionRef,
        FeatureRef,
        ActionDefinition,
        FeatureDefinition,
        SpellcastingKind,
        SpellcastingProfile,
        ResourceReset,
        ResourceDefinition,
        ClassLevelEntry,
        CharacterProfile,
        Rational,
        MonsterStatBlock,
        CustomCreatureDetails,
        CreatureDetails,
        CreatureDefinition,
        GridPosition,
        Footprint,
        DeathSaveCounters,
        HitPointState,
        ResourceState,
        LifeState,
        ActionGrant,
        ActionEconomyState,
        TokenAppearance,
        ConcentrationLink,
        EncounterParticipant,
        EffectTarget,
        EffectDuration,
        EffectInstance,
        RuleSourceRef,
        // engine dice
        RollKind,
        AdvantageMode,
        DiceGroup,
        RollModifier,
        RollRequest,
        RollRequestInput,
        ConfirmedOutcome,
        RollSubmission,
        RollMethod,
        RollOutcome,
        RecordedRoll,
        // engine contract
        CommandEnvelope,
        CommandSource,
        CombatCommand,
        DecisionChoice,
        Ruling,
        RulingOperation,
        MovementMode,
        GameTime,
        InitiativeEntry,
        ActiveTurn,
        EventMetadata,
        CombatEvent,
        EventPayload,
        ResolutionState,
        ScenePhase,
        AppliedDefense,
        AppliedDamage,
        AttackOutcome,
        ResourceCost,
        ChoiceDescriptor,
        DecisionKind,
        PendingResolutionId,
        ContinuationOperand,
        ContinuationFrame,
        PendingResolution,
        DecisionContext,
        CommandOutcome,
        RejectionCode,
        CombatSnapshot,
        // application queries and errors
        ActionQuery,
        ActionCommandKind,
        ActionAvailability,
        QueryReasonCode,
        SelectionRequirements,
        ActionOption,
        ActionOptions,
        MovementQuery,
        ReachableCell,
        MovementOptions,
        MovementPreviewQuery,
        MovementPreviewStep,
        MovementPreview,
        CoverQuery,
        CoverStatus,
        CoverReason,
        CoverEstimate,
        TargetQuery,
        TargetOptions,
        TransportError,
        TransportErrorCode,
        QueryError,
        EncounterSummary,
    ])
}

fn generated_artifacts() -> Result<Vec<Artifact>, String> {
    let typescript = typescript_artifacts()?;
    let typescript_paths: Vec<String> = typescript
        .iter()
        .map(|artifact| artifact.path.to_owned())
        .collect();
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
    artifacts.extend(ui_round_artifacts()?);
    artifacts.extend(typescript);
    artifacts.push(json_artifact(
        "packages/contracts/combat/v1/manifest.json",
        &json!({
            "contract": "combat",
            "contractVersion": COMBAT_CONTRACT_VERSION,
            "encounterSchemaVersion": ENCOUNTER_SCHEMA_VERSION,
            "eventSchemaVersion": EVENT_SCHEMA_VERSION,
            "generators": {
                "typescript": "ts-rs",
                "jsonSchema": "schemars"
            },
            "policies": {
                "unknownFields": "reject where supported by Serde; runtime validation remains authoritative",
                "revision": "unsigned 32-bit JSON integer",
                "canonicalCollections": "BTreeMap/BTreeSet or explicitly ordered Vec",
                "typescript": "generated by ts-rs since S2-003; not a runtime validator"
            },
            "artifacts": {
                "typescript": typescript_paths,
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
                    "packages/contracts/combat/v1/fixtures/snapshot.json",
                    "packages/contracts/combat/v1/fixtures/ui-round-commands.json",
                    "packages/contracts/combat/v1/fixtures/ui-round-events.json",
                    "packages/contracts/combat/v1/fixtures/ui-round-snapshot.json"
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

fn typescript<T: TS + 'static>(path: &'static str) -> Result<Artifact, String> {
    let mut output = T::export_to_string(&Config::new())
        .map_err(|_| format!("could not generate TypeScript artifact: {path}"))?;
    if !output.ends_with('\n') {
        output.push('\n');
    }
    Ok(Artifact {
        path,
        bytes: output.into_bytes(),
    })
}

struct UiRoundEventIds;

impl EventIdFactory for UiRoundEventIds {
    type Error = Infallible;

    fn next_event_id(
        &mut self,
        _encounter: &EncounterId,
        sequence: EventSequence,
    ) -> Result<EventId, Self::Error> {
        EventId::new(format!("ui-round-event-{}", sequence.get()))
            .map_err(|_| unreachable!("static fixture event ID is valid"))
    }
}

type UiRoundGateway =
    CombatGateway<InMemoryCombatRepository, StaticControllerPolicy, UiRoundEventIds>;

/// Submit one deterministic UI-path command, recording the envelope and the
/// committed facts; returns the accepted batch for roll request extraction.
fn submit_ui_command(
    gateway: &mut UiRoundGateway,
    commands: &mut Vec<CommandEnvelope>,
    journal: &mut Vec<CombatEvent>,
    id: &str,
    revision: u32,
    actor: Option<&str>,
    payload: CombatCommand,
) -> Result<Vec<CombatEvent>, String> {
    let command = CommandEnvelope {
        contract_version: COMBAT_CONTRACT_VERSION,
        command_id: CommandId::new(id).map_err(|error| error.to_string())?,
        encounter_id: EncounterId::new("ui-round-encounter").map_err(|error| error.to_string())?,
        expected_revision: Revision::new(revision),
        actor: actor
            .map(ParticipantId::new)
            .transpose()
            .map_err(|error| error.to_string())?,
        source: CommandSource::Human {
            controller_id: ControllerId::new("local-operator")
                .map_err(|error| error.to_string())?,
        },
        correlation_id: CorrelationId::new("ui-round").map_err(|error| error.to_string())?,
        payload,
    };
    commands.push(command.clone());
    match gateway.submit(command).map_err(|error| error.message)? {
        CommandOutcome::Accepted {
            revision: next,
            events,
            ..
        } if next.get() == revision + 1 => {
            journal.extend(events.iter().cloned());
            Ok(events)
        }
        CommandOutcome::Accepted { .. } => Err(format!(
            "ui-round command {id} moved an unexpected revision"
        )),
        CommandOutcome::Rejected { code, details, .. } => Err(format!(
            "ui-round command {id} rejected: {code:?}: {details}"
        )),
    }
}

fn pending_roll_request(
    events: &[CombatEvent],
) -> Result<encounter_forge_domain::RollRequestId, String> {
    events
        .iter()
        .find_map(|event| match &event.payload {
            encounter_forge_combat_engine::EventPayload::RollRequested { pending } => pending
                .roll_request
                .as_ref()
                .map(|request| request.id.clone()),
            _ => None,
        })
        .ok_or_else(|| "ui-round command produced no roll request".to_owned())
}

fn manual_faces(request: &encounter_forge_domain::RollRequestId, faces: Vec<u16>) -> CombatCommand {
    CombatCommand::SubmitRoll {
        submission: RollSubmission::ManualFaces {
            request: request.clone(),
            faces: vec![faces],
            policy_override: false,
        },
    }
}

/// Deterministic one-round scenario driven exactly the way the desktop UI
/// drives it: same envelopes, same facts, same canonical hash on every path.
/// The vitest suite rebuilds these envelopes with the UI command builder and
/// the integration tests replay them through both repository adapters.
fn ui_round_artifacts() -> Result<Vec<Artifact>, String> {
    let hero = demo::demo_hero();
    let goblin = demo::demo_goblin();
    let state = EncounterState::new(
        EncounterId::new("ui-round-encounter").map_err(|error| error.to_string())?,
        ruleset_5e_2014().map_err(|error| error.to_string())?,
    )
    .with_definition(hero.clone())
    .map_err(|error| format!("{error:?}"))?
    .with_definition(goblin.clone())
    .map_err(|error| format!("{error:?}"))?;
    let repository = InMemoryCombatRepository::new([EncounterRecord::new(state)])
        .map_err(|error| error.to_owned())?;
    let policy = StaticControllerPolicy::single_human(
        ControllerId::new("local-operator").map_err(|error| error.to_string())?,
    );
    let mut gateway = CombatGateway::new(repository, policy, UiRoundEventIds);
    let mut commands = Vec::new();
    let mut journal = Vec::new();
    let mut revision = 0_u32;
    let mut step = |id: &str,
                    actor: Option<&str>,
                    payload: CombatCommand|
     -> Result<Vec<CombatEvent>, String> {
        let events = submit_ui_command(
            &mut gateway,
            &mut commands,
            &mut journal,
            id,
            revision,
            actor,
            payload,
        )?;
        revision += 1;
        Ok(events)
    };

    step(
        "ui-round-01-add-hero",
        None,
        CombatCommand::AddParticipant {
            participant: Box::new(demo::demo_participant("hero-1", &hero, "party")),
        },
    )?;
    step(
        "ui-round-02-add-goblin",
        None,
        CombatCommand::AddParticipant {
            participant: Box::new(demo::demo_participant("goblin-1", &goblin, "monsters")),
        },
    )?;
    step(
        "ui-round-03-set-map",
        None,
        CombatCommand::SetMap {
            map: Box::new(demo::demo_map()),
        },
    )?;
    step(
        "ui-round-04-place-hero",
        None,
        CombatCommand::PlaceParticipant {
            participant: ParticipantId::new("hero-1").map_err(|error| error.to_string())?,
            position: GridPosition { x: 2, y: 2 },
        },
    )?;
    step(
        "ui-round-05-place-goblin",
        None,
        CombatCommand::PlaceParticipant {
            participant: ParticipantId::new("goblin-1").map_err(|error| error.to_string())?,
            position: GridPosition { x: 6, y: 2 },
        },
    )?;
    step(
        "ui-round-06-begin-initiative",
        None,
        CombatCommand::BeginInitiativeSetup {},
    )?;
    let events = step(
        "ui-round-07-request-initiative-hero",
        None,
        CombatCommand::RequestInitiativeRoll {
            participants: vec![ParticipantId::new("hero-1").map_err(|error| error.to_string())?],
        },
    )?;
    let hero_initiative = pending_roll_request(&events)?;
    step(
        "ui-round-08-submit-initiative-hero",
        Some("hero-1"),
        manual_faces(&hero_initiative, vec![15]),
    )?;
    let events = step(
        "ui-round-09-request-initiative-goblin",
        None,
        CombatCommand::RequestInitiativeRoll {
            participants: vec![ParticipantId::new("goblin-1").map_err(|error| error.to_string())?],
        },
    )?;
    let goblin_initiative = pending_roll_request(&events)?;
    step(
        "ui-round-10-submit-initiative-goblin",
        Some("goblin-1"),
        manual_faces(&goblin_initiative, vec![10]),
    )?;
    step(
        "ui-round-11-start-encounter",
        None,
        CombatCommand::StartEncounter {},
    )?;
    step(
        "ui-round-12-move-hero",
        Some("hero-1"),
        CombatCommand::Move {
            path: vec![
                GridPosition { x: 3, y: 2 },
                GridPosition { x: 4, y: 2 },
                GridPosition { x: 5, y: 2 },
            ],
            mode: encounter_forge_combat_engine::MovementMode::Walk,
        },
    )?;
    let events = step(
        "ui-round-13-attack",
        Some("hero-1"),
        CombatCommand::Attack {
            attack: encounter_forge_domain::ActionId::new("longsword")
                .map_err(|error| error.to_string())?,
            target: ParticipantId::new("goblin-1").map_err(|error| error.to_string())?,
            ability_choice: None,
            two_handed: false,
            thrown: false,
            advantage_sources: Vec::new(),
            disadvantage_sources: Vec::new(),
        },
    )?;
    let attack_roll = pending_roll_request(&events)?;
    let events = step(
        "ui-round-14-attack-roll",
        Some("hero-1"),
        manual_faces(&attack_roll, vec![18]),
    )?;
    let damage_roll = pending_roll_request(&events)?;
    step(
        "ui-round-15-damage-roll",
        Some("hero-1"),
        manual_faces(&damage_roll, vec![4]),
    )?;
    step(
        "ui-round-16-end-turn-hero",
        Some("hero-1"),
        CombatCommand::EndTurn {},
    )?;
    let events = step(
        "ui-round-17-goblin-attack",
        Some("goblin-1"),
        CombatCommand::Attack {
            attack: encounter_forge_domain::ActionId::new("scimitar")
                .map_err(|error| error.to_string())?,
            target: ParticipantId::new("hero-1").map_err(|error| error.to_string())?,
            ability_choice: None,
            two_handed: false,
            thrown: false,
            advantage_sources: Vec::new(),
            disadvantage_sources: Vec::new(),
        },
    )?;
    let goblin_attack_roll = pending_roll_request(&events)?;
    step(
        "ui-round-18-goblin-attack-roll",
        Some("goblin-1"),
        manual_faces(&goblin_attack_roll, vec![10]),
    )?;
    step(
        "ui-round-19-end-turn-goblin",
        Some("goblin-1"),
        CombatCommand::EndTurn {},
    )?;

    let snapshot = gateway
        .snapshot(&EncounterId::new("ui-round-encounter").map_err(|error| error.to_string())?)
        .map_err(|error| format!("{error:?}"))?;
    Ok(vec![
        json_artifact(
            "packages/contracts/combat/v1/fixtures/ui-round-commands.json",
            &commands,
        )?,
        json_artifact(
            "packages/contracts/combat/v1/fixtures/ui-round-events.json",
            &journal,
        )?,
        json_artifact(
            "packages/contracts/combat/v1/fixtures/ui-round-snapshot.json",
            &snapshot,
        )?,
    ])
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
