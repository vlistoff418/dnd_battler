use encounter_forge_application::combat::*;
use encounter_forge_combat_engine::*;
use encounter_forge_domain::*;
use encounter_forge_test_support as fixture;

fn gateway(
    state: EncounterState,
) -> CombatGateway<InMemoryCombatRepository, StaticControllerPolicy, fixture::SequentialEventIds> {
    CombatGateway::new(
        InMemoryCombatRepository::new([EncounterRecord::new(state)]).expect("repository"),
        StaticControllerPolicy::single_test(fixture::id("test-controller")),
        fixture::SequentialEventIds,
    )
}

fn rejection_code(outcome: CommandOutcome) -> RejectionCode {
    match outcome {
        CommandOutcome::Rejected { code, .. } => code,
        CommandOutcome::Accepted { .. } => panic!("command unexpectedly accepted"),
    }
}

#[test]
fn setup_commands_validate_participants_and_lifecycle() {
    let mut gateway = gateway(fixture::setup_state());
    let duplicate = gateway
        .submit(fixture::command(
            "duplicate-participant",
            0,
            CombatCommand::AddParticipant {
                participant: Box::new(fixture::participant("goblin-1")),
            },
        ))
        .expect("duplicate outcome");
    assert_eq!(
        rejection_code(duplicate),
        RejectionCode::DuplicateParticipant
    );

    let added = gateway
        .submit(fixture::command(
            "add-second",
            0,
            CombatCommand::AddParticipant {
                participant: Box::new(fixture::participant("goblin-2")),
            },
        ))
        .expect("add participant");
    assert!(matches!(added, CommandOutcome::Accepted { .. }));
    let started = gateway
        .submit(fixture::command(
            "initiative-setup",
            1,
            CombatCommand::BeginInitiativeSetup {},
        ))
        .expect("begin initiative setup");
    assert!(matches!(started, CommandOutcome::Accepted { .. }));
    let invalid = gateway
        .submit(fixture::command(
            "add-after-setup",
            2,
            CombatCommand::AddParticipant {
                participant: Box::new(fixture::participant("goblin-3")),
            },
        ))
        .expect("invalid phase outcome");
    assert_eq!(rejection_code(invalid), RejectionCode::InvalidPhase);
}

#[test]
fn unknown_definition_revision_and_actor_are_rejected() {
    let mut gateway = gateway(fixture::setup_state());
    let mut participant = fixture::participant("goblin-2");
    participant.definition.revision = DefinitionRevision::new(2).expect("valid revision");
    let outcome = gateway
        .submit(fixture::command(
            "unknown-definition",
            0,
            CombatCommand::AddParticipant {
                participant: Box::new(participant),
            },
        ))
        .expect("unknown definition outcome");
    assert_eq!(rejection_code(outcome), RejectionCode::UnknownDefinition);

    let mut command = fixture::command("unknown-actor", 0, CombatCommand::BeginInitiativeSetup {});
    command.actor = Some(fixture::id("missing"));
    let outcome = gateway.submit(command).expect("unknown actor outcome");
    assert_eq!(rejection_code(outcome), RejectionCode::UnknownActor);
}

#[test]
fn immutable_definition_revisions_cannot_be_replaced() {
    let definition = fixture::definition();
    let state = EncounterState::new(
        fixture::id("encounter-1"),
        ruleset_5e_2014().expect("ruleset"),
    )
    .with_definition(definition.clone())
    .expect("initial definition")
    .with_participant(fixture::participant("goblin-1"))
    .expect("participant");
    let mut changed = definition.clone();
    changed.name = LocalizedText::bilingual("Changed", "Изменён");
    assert!(state.clone().with_definition(changed.clone()).is_err());

    changed.revision = DefinitionRevision::new(2).expect("new revision");
    let versioned = state
        .with_definition(changed)
        .expect("a new revision is allowed")
        .read_model()
        .expect("snapshot");
    assert_eq!(versioned.definitions.len(), 2);
    assert_eq!(versioned.participants[0].definition.revision.get(), 1);
}

#[test]
fn reducer_rejects_duplicate_or_out_of_sequence_events_without_mutation() {
    let mut gateway = gateway(fixture::encounter_state());
    let outcome = gateway
        .submit(fixture::command("pause", 0, CombatCommand::Pause {}))
        .expect("pause outcome");
    let CommandOutcome::Accepted { events, .. } = outcome else {
        panic!("pause must be accepted");
    };
    let event = events[0].clone();
    let initial = fixture::encounter_state();
    let mut replayed = initial.clone();
    reduce(&mut replayed, event.clone()).expect("valid event");
    let before_invalid = replayed.clone();
    assert!(reduce(&mut replayed, event.clone()).is_err());
    assert_eq!(replayed, before_invalid);

    let mut wrong_sequence = event;
    wrong_sequence.metadata.sequence = EventSequence::new(9);
    let mut separate = initial;
    assert!(reduce(&mut separate, wrong_sequence).is_err());
    assert_eq!(separate, fixture::encounter_state());
}

#[test]
fn pending_continuation_roundtrips_and_enforces_depth_limit() {
    let pending = fixture::pending(&fixture::id("goblin-1"));
    let encoded = serde_json::to_string(&pending).expect("pending serialization");
    let decoded: PendingResolution = serde_json::from_str(&encoded).expect("pending restore");
    assert_eq!(decoded, pending);

    let mut excessive = pending.clone();
    excessive.stack = vec![
        ContinuationFrame {
            handler: pending.handler.clone(),
            phase: pending.phase.clone(),
            operands: Vec::new(),
        };
        MAX_CONTINUATION_DEPTH + 1
    ];
    assert!(excessive.validate().is_err());
    assert!(fixture::encounter_state().with_pending(excessive).is_err());
}

#[test]
fn repository_rejects_duplicate_event_ids_within_one_batch() {
    let mut gateway = gateway(fixture::encounter_state());
    let outcome = gateway
        .submit(fixture::command("pause", 0, CombatCommand::Pause {}))
        .expect("pause outcome");
    let CommandOutcome::Accepted { events, .. } = outcome else {
        panic!("pause must be accepted");
    };
    let committed_state = gateway
        .repository()
        .record(&fixture::id("encounter-1"))
        .expect("record")
        .state
        .clone();
    let first = events[0].clone();
    let mut duplicate = first.clone();
    duplicate.metadata.sequence = EventSequence::new(2);
    let receipt = CommandReceipt {
        command_id: first.metadata.command_id.clone(),
        payload_hash: "duplicate-event-fixture".to_owned(),
        revision: Revision::new(1),
        events: vec![first, duplicate],
        pending: committed_state.pending().to_vec(),
    };
    let mut repository =
        InMemoryCombatRepository::new([EncounterRecord::new(fixture::encounter_state())])
            .expect("repository");
    let error = repository
        .commit(CommitBatch {
            expected_revision: Revision::ZERO,
            state: committed_state,
            events: receipt.events.clone(),
            receipt,
        })
        .expect_err("duplicate event IDs must be rejected");
    assert_eq!(error, "invalid or duplicate event in commit batch");
}
