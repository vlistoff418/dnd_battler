use encounter_forge_application::combat::*;
use encounter_forge_combat_engine::{
    CombatCommand, CombatEvent, CombatSnapshot, CommandOutcome, CommandSource, DecisionChoice,
    EncounterState, PendingResolution, RejectionCode, ResolutionState, ScenePhase, reduce,
};
use encounter_forge_domain::{ActionId, EncounterId, Revision};
use encounter_forge_test_support as fixture;

fn gateway(
    state: EncounterState,
) -> CombatGateway<InMemoryCombatRepository, StaticControllerPolicy, fixture::SequentialEventIds> {
    CombatGateway::new(
        InMemoryCombatRepository::new([EncounterRecord::new(state)]).expect("unique fixture"),
        StaticControllerPolicy::single_test(fixture::id("test-controller")),
        fixture::SequentialEventIds,
    )
}

fn accepted(outcome: CommandOutcome) -> (Revision, Vec<CombatEvent>, Vec<PendingResolution>) {
    match outcome {
        CommandOutcome::Accepted {
            revision,
            events,
            pending,
        } => (revision, events, pending),
        CommandOutcome::Rejected { code, details, .. } => {
            panic!("command unexpectedly rejected: {code:?}: {details}")
        }
    }
}

fn rejected(outcome: CommandOutcome, code: RejectionCode) -> Revision {
    match outcome {
        CommandOutcome::Rejected {
            code: actual,
            current_revision,
            ..
        } => {
            assert_eq!(actual, code);
            current_revision
        }
        CommandOutcome::Accepted { .. } => panic!("command unexpectedly accepted"),
    }
}

#[test]
fn participant_rulings_do_not_mutate_sibling_or_versioned_template() {
    let mut gateway = gateway(fixture::encounter_state());
    let encounter = fixture::id::<EncounterId>("encounter-1");
    let original = gateway.snapshot(&encounter).expect("initial snapshot");

    accepted(
        gateway
            .submit(fixture::command(
                "hp-ruling",
                0,
                fixture::ruling("goblin-1", 3),
            ))
            .expect("valid ruling"),
    );
    let mut resource_command = fixture::command(
        "resource-ruling",
        1,
        CombatCommand::ApplyRuling {
            ruling: encounter_forge_combat_engine::Ruling {
                reason: "Consume one fixture charge manually".to_owned(),
                source: None,
                operation: encounter_forge_combat_engine::RulingOperation::SetResourceCharges {
                    participant: fixture::id("goblin-1"),
                    resource: fixture::id("recharge"),
                    value: 0,
                },
            },
        },
    );
    resource_command.actor = Some(fixture::id("goblin-1"));
    accepted(
        gateway
            .submit(resource_command)
            .expect("valid resource ruling"),
    );

    let after = gateway.snapshot(&encounter).expect("updated snapshot");
    let first = after
        .participants
        .iter()
        .find(|participant| participant.id.as_str() == "goblin-1")
        .expect("first goblin");
    let second = after
        .participants
        .iter()
        .find(|participant| participant.id.as_str() == "goblin-2")
        .expect("second goblin");
    assert_eq!(first.hp.current(), 3);
    assert_eq!(second.hp.current(), 7);
    assert_eq!(first.resources[&fixture::id("recharge")].current(), 0);
    assert_eq!(second.resources[&fixture::id("recharge")].current(), 1);
    assert_eq!(after.definitions, original.definitions);
    assert_eq!(after.definitions[0].combat_stats.hit_points.base_maximum, 7);
}

#[test]
fn duplicate_command_is_idempotent_and_changed_payload_conflicts() {
    let mut gateway = gateway(fixture::encounter_state());
    let command = fixture::command("pause-1", 0, CombatCommand::Pause {});
    let first = gateway.submit(command.clone()).expect("first submission");
    let (revision, events, _) = accepted(first.clone());
    assert_eq!(revision, Revision::new(1));
    assert_eq!(events.len(), 1);

    let mut retry = command.clone();
    retry.expected_revision = Revision::new(999);
    let duplicate = gateway.submit(retry).expect("duplicate submission");
    assert_eq!(duplicate, first);
    let record = gateway
        .repository()
        .record(&fixture::id("encounter-1"))
        .expect("record");
    assert_eq!(record.events.len(), 1);
    assert_eq!(record.receipts.len(), 1);
    assert_eq!(record.state.revision(), Revision::new(1));

    let conflict = gateway
        .submit(fixture::command("pause-1", 1, CombatCommand::Resume {}))
        .expect("conflict is a command outcome");
    assert_eq!(
        rejected(conflict, RejectionCode::CommandIdConflict),
        Revision::new(1)
    );
    assert_eq!(
        gateway
            .repository()
            .record(&fixture::id("encounter-1"))
            .expect("record")
            .events
            .len(),
        1
    );
}

#[test]
fn stale_revision_and_illegal_phase_do_not_mutate_facts_or_state() {
    let mut gateway = gateway(fixture::encounter_state());
    let before = gateway
        .snapshot(&fixture::id("encounter-1"))
        .expect("snapshot");
    let stale = gateway
        .submit(fixture::command("stale", 8, CombatCommand::Pause {}))
        .expect("stale outcome");
    assert_eq!(
        rejected(stale, RejectionCode::RevisionConflict),
        Revision::new(0)
    );

    accepted(
        gateway
            .submit(fixture::command("finish", 0, CombatCommand::Finish {}))
            .expect("finish"),
    );
    let finished = gateway
        .snapshot(&fixture::id("encounter-1"))
        .expect("finished snapshot");
    let illegal = gateway
        .submit(fixture::command(
            "pause-finished",
            1,
            CombatCommand::Pause {},
        ))
        .expect("illegal outcome");
    assert_eq!(
        rejected(illegal, RejectionCode::InvalidPhase),
        Revision::new(1)
    );
    let after = gateway
        .snapshot(&fixture::id("encounter-1"))
        .expect("unchanged snapshot");
    assert_eq!(after, finished);
    assert_ne!(before.canonical_hash, after.canonical_hash);
    let record = gateway
        .repository()
        .record(&fixture::id("encounter-1"))
        .expect("record");
    assert_eq!(
        record.events.len(),
        1,
        "rejected commands never enter the fact journal"
    );
    assert_eq!(record.receipts.len(), 1);
}

#[test]
fn authorization_is_explicit_and_separate_from_participant_actor() {
    let rights = ControllerRights {
        manage_encounter: true,
        control_all_participants: true,
        apply_rulings: false,
    };
    let policy = StaticControllerPolicy::default().with_controller(
        ControllerKind::Test,
        fixture::id("test-controller"),
        rights,
    );
    let mut gateway = CombatGateway::new(
        InMemoryCombatRepository::new([EncounterRecord::new(fixture::encounter_state())])
            .expect("repository"),
        policy,
        fixture::SequentialEventIds,
    );
    let denied = gateway
        .submit(fixture::command(
            "denied",
            0,
            fixture::ruling("goblin-1", 1),
        ))
        .expect("denial outcome");
    assert_eq!(
        rejected(denied, RejectionCode::Unauthorized),
        Revision::new(0)
    );

    let unknown_source = fixture::command_from(
        "unknown-controller",
        0,
        CombatCommand::Pause {},
        CommandSource::Test {
            controller_id: fixture::id("other-controller"),
        },
    );
    let denied = gateway.submit(unknown_source).expect("denial outcome");
    assert_eq!(
        rejected(denied, RejectionCode::Unauthorized),
        Revision::new(0)
    );
    assert!(
        gateway
            .repository()
            .record(&fixture::id("encounter-1"))
            .expect("record")
            .events
            .is_empty()
    );
}

#[test]
fn human_and_test_adapters_use_identical_engine_semantics() {
    let mut human = CombatGateway::new(
        InMemoryCombatRepository::new([EncounterRecord::new(fixture::encounter_state())])
            .expect("repository"),
        StaticControllerPolicy::single_human(fixture::id("human-controller")),
        fixture::SequentialEventIds,
    );
    let mut test = gateway(fixture::encounter_state());
    let human_result = human
        .submit(fixture::human_command(
            "same-command",
            0,
            CombatCommand::Pause {},
        ))
        .expect("human result");
    let test_result = test
        .submit(fixture::command("same-command", 0, CombatCommand::Pause {}))
        .expect("test result");
    assert_eq!(human_result, test_result);
    assert_eq!(
        human
            .snapshot(&fixture::id("encounter-1"))
            .expect("human snapshot")
            .canonical_hash,
        test.snapshot(&fixture::id("encounter-1"))
            .expect("test snapshot")
            .canonical_hash
    );
}

#[test]
fn pending_decision_is_actor_bound_available_choice_checked_and_one_shot() {
    let actor = fixture::id("goblin-1");
    let state = fixture::encounter_state()
        .with_pending(fixture::pending(&actor))
        .expect("valid pending fixture");
    let decision = fixture::id("reaction-1");
    let mut gateway = gateway(state);
    let context = gateway
        .decision_context(&fixture::id("encounter-1"), &decision)
        .expect("decision context");
    assert_eq!(context.actor, actor);
    assert_eq!(context.choices.len(), 2);

    let mut wrong_actor = fixture::command(
        "wrong-actor",
        0,
        CombatCommand::ResolveDecision {
            decision: decision.clone(),
            choice: DecisionChoice::Decline {},
        },
    );
    wrong_actor.actor = Some(fixture::id("goblin-2"));
    let outcome = gateway.submit(wrong_actor).expect("wrong actor outcome");
    assert_eq!(
        rejected(outcome, RejectionCode::DecisionActorMismatch),
        Revision::new(0)
    );

    let mut unavailable = fixture::command(
        "unavailable-choice",
        0,
        CombatCommand::ResolveDecision {
            decision: decision.clone(),
            choice: DecisionChoice::Selected {
                choice: fixture::id("unavailable"),
            },
        },
    );
    unavailable.actor = Some(actor.clone());
    let outcome = gateway.submit(unavailable).expect("unavailable outcome");
    assert_eq!(
        rejected(outcome, RejectionCode::InvalidChoice),
        Revision::new(0)
    );

    let mut resolve = fixture::command(
        "resolve",
        0,
        CombatCommand::ResolveDecision {
            decision: decision.clone(),
            choice: DecisionChoice::Selected {
                choice: fixture::id("use-reaction"),
            },
        },
    );
    resolve.actor = Some(actor.clone());
    let first = gateway.submit(resolve.clone()).expect("resolve outcome");
    assert!(accepted(first.clone()).2.is_empty());
    assert_eq!(gateway.submit(resolve).expect("idempotent retry"), first);

    let mut closed = fixture::command(
        "closed-decision",
        1,
        CombatCommand::ResolveDecision {
            decision,
            choice: DecisionChoice::Decline {},
        },
    );
    closed.actor = Some(actor);
    let outcome = gateway.submit(closed).expect("closed outcome");
    assert_eq!(
        rejected(outcome, RejectionCode::DecisionNotPending),
        Revision::new(1)
    );
}

#[test]
fn pause_resume_preserves_pending_and_replay_reproduces_state_and_hash() {
    let actor = fixture::id("goblin-1");
    let state = fixture::encounter_state()
        .with_pending(fixture::pending(&actor))
        .expect("pending state");
    let mut gateway = gateway(state);
    accepted(
        gateway
            .submit(fixture::command("pause", 0, CombatCommand::Pause {}))
            .expect("pause"),
    );
    let paused = gateway
        .snapshot(&fixture::id("encounter-1"))
        .expect("paused snapshot");
    assert!(matches!(
        paused.phase,
        ScenePhase::Paused {
            resolution: ResolutionState::AwaitReaction { .. }
        }
    ));
    assert_eq!(paused.pending.len(), 1);
    accepted(
        gateway
            .submit(fixture::command("resume", 1, CombatCommand::Resume {}))
            .expect("resume"),
    );
    accepted(
        gateway
            .submit(fixture::command("hp", 2, fixture::ruling("goblin-1", 4)))
            .expect("ruling"),
    );

    let encounter = fixture::id("encounter-1");
    let committed = gateway
        .repository()
        .record(&encounter)
        .expect("record")
        .clone();
    let mut replayed = fixture::encounter_state()
        .with_pending(fixture::pending(&actor))
        .expect("initial replay state");
    for event in committed.events.iter().cloned() {
        reduce(&mut replayed, event).expect("recorded fact must replay");
    }
    assert_eq!(replayed, committed.state);
    assert_eq!(
        replayed.canonical_hash().expect("replay hash"),
        committed.state.canonical_hash().expect("committed hash")
    );
    let serialized = serde_json::to_string(&replayed).expect("serialize replay");
    let restored: EncounterState = serde_json::from_str(&serialized).expect("restore replay");
    assert_eq!(restored, replayed);
}

#[test]
fn read_ports_return_cloned_models_and_explicitly_unsupported_queries() {
    let gateway = gateway(fixture::encounter_state());
    let encounter = fixture::id("encounter-1");
    let snapshot = gateway.snapshot(&encounter).expect("snapshot");
    assert_eq!(snapshot.revision, Revision::ZERO);
    assert_eq!(snapshot.participants.len(), 2);
    assert_eq!(snapshot.canonical_hash.len(), 64);

    let actions = gateway
        .legal_actions(&ActionQuery {
            encounter_id: encounter.clone(),
            expected_revision: Revision::ZERO,
            actor: Some(fixture::id("goblin-1")),
            source: CommandSource::Test {
                controller_id: fixture::id("test-controller"),
            },
        })
        .expect("legal actions");
    assert!(
        actions
            .actions
            .iter()
            .any(|action| action.command == ActionCommandKind::Pause)
    );
    assert!(
        !actions
            .actions
            .iter()
            .any(|action| action.command == ActionCommandKind::ResolveDecision)
    );

    let movement = gateway
        .reachable_cells(&MovementQuery {
            encounter_id: encounter.clone(),
            expected_revision: Revision::ZERO,
            actor: fixture::id("goblin-1"),
        })
        .expect("movement response");
    assert_eq!(movement.status, ActionAvailability::Unavailable);
    assert_eq!(movement.reason_codes, vec![QueryReasonCode::MapNotSet]);
    assert!(movement.cells.is_empty());
    let targets = gateway
        .valid_targets(&TargetQuery {
            encounter_id: encounter.clone(),
            expected_revision: Revision::ZERO,
            actor: fixture::id("goblin-1"),
            action: ActionId::new("fixture-action").expect("action ID"),
        })
        .expect("target response");
    assert_eq!(targets.status, ActionAvailability::RequiresRuling);
    assert!(targets.targets.is_empty());

    let stale = gateway.legal_actions(&ActionQuery {
        encounter_id: encounter,
        expected_revision: Revision::new(2),
        actor: None,
        source: CommandSource::Test {
            controller_id: fixture::id("test-controller"),
        },
    });
    assert_eq!(
        stale,
        Err(QueryError::RevisionConflict {
            current_revision: Revision::ZERO,
        })
    );
}

#[derive(Debug)]
struct FailingRepository {
    inner: InMemoryCombatRepository,
    attempts: usize,
}

impl CombatRepository for FailingRepository {
    type Error = &'static str;

    fn create(&mut self, record: EncounterRecord) -> Result<(), Self::Error> {
        self.inner.create(record)
    }

    fn load(&self, encounter: &EncounterId) -> Result<Option<EncounterRecord>, Self::Error> {
        self.inner.load(encounter)
    }

    fn commit(&mut self, _batch: CommitBatch) -> Result<(), Self::Error> {
        self.attempts += 1;
        Err("simulated disk failure with private path")
    }
}

#[test]
fn no_success_ack_is_returned_when_atomic_commit_fails() {
    let repository = FailingRepository {
        inner: InMemoryCombatRepository::new([EncounterRecord::new(fixture::encounter_state())])
            .expect("repository"),
        attempts: 0,
    };
    let mut gateway = CombatGateway::new(
        repository,
        StaticControllerPolicy::single_test(fixture::id("test-controller")),
        fixture::SequentialEventIds,
    );
    let error = gateway
        .submit(fixture::command("must-not-ack", 0, CombatCommand::Pause {}))
        .expect_err("commit failure must not ACK");
    assert_eq!(error.code, TransportErrorCode::Storage);
    assert!(!error.message.contains("private"));
    let repository = gateway.into_repository();
    assert_eq!(repository.attempts, 1);
    let record = repository
        .inner
        .record(&fixture::id("encounter-1"))
        .expect("record");
    assert_eq!(record.state.revision(), Revision::ZERO);
    assert!(record.events.is_empty());
    assert!(record.receipts.is_empty());
}

#[test]
fn invalid_ruling_is_rejected_without_mutation() {
    let mut gateway = gateway(fixture::encounter_state());
    let outcome = gateway
        .submit(fixture::command(
            "too-much-hp",
            0,
            fixture::ruling("goblin-1", 8),
        ))
        .expect("invalid ruling outcome");
    assert_eq!(
        rejected(outcome, RejectionCode::InvalidRuling),
        Revision::ZERO
    );
    let snapshot: CombatSnapshot = gateway
        .snapshot(&fixture::id("encounter-1"))
        .expect("snapshot");
    assert_eq!(snapshot.participants[0].hp.current(), 7);
}

#[test]
fn duplicate_memory_create_preserves_committed_record() {
    let original = EncounterRecord::new(fixture::setup_state());
    let encounter = original.state.id().clone();
    let repository = InMemoryCombatRepository::new([original.clone()]).expect("repository");
    let mut gateway = CombatGateway::new(
        repository,
        StaticControllerPolicy::single_test(fixture::id("test-controller")),
        fixture::SequentialEventIds,
    );
    let command = fixture::command(
        "duplicate-create-setup",
        0,
        CombatCommand::SetMap {
            map: Box::new(fixture::basic_map()),
        },
    );
    assert!(matches!(
        gateway.submit(command).expect("submit"),
        CommandOutcome::Accepted { .. }
    ));
    let before = gateway
        .repository()
        .load(&encounter)
        .expect("load")
        .expect("encounter");
    assert!(gateway.repository_mut().create(original).is_err());
    assert_eq!(
        gateway.repository().load(&encounter).expect("load"),
        Some(before)
    );
}
