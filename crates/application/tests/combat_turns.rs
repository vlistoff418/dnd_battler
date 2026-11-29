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

fn accepted(outcome: CommandOutcome) -> (Revision, Vec<CombatEvent>) {
    match outcome {
        CommandOutcome::Accepted {
            revision, events, ..
        } => (revision, events),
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

fn pending_roll_id(events: &[CombatEvent]) -> RollRequestId {
    events
        .iter()
        .find_map(|event| match &event.payload {
            EventPayload::RollRequested { pending } => match &pending.id {
                PendingResolutionId::Roll { request } => Some(request.clone()),
                _ => None,
            },
            _ => None,
        })
        .expect("roll request event")
}

fn actor_command(id: &str, revision: u32, actor: &str, payload: CombatCommand) -> CommandEnvelope {
    let mut command = fixture::command(id, revision, payload);
    command.actor = Some(fixture::id(actor));
    command
}

#[test]
fn scripted_auto_and_manual_initiative_run_a_deterministic_two_turn_battle() {
    let mut gateway = gateway(fixture::setup_state())
        .with_dice_provider(fixture::ScriptedDiceProvider::new(vec![vec![vec![18]]]));
    let encounter = fixture::id::<EncounterId>("encounter-1");
    accepted(
        gateway
            .submit(fixture::command(
                "add-second",
                0,
                CombatCommand::AddParticipant {
                    participant: Box::new(fixture::participant("goblin-2")),
                },
            ))
            .expect("add second"),
    );
    accepted(
        gateway
            .submit(fixture::command(
                "begin-initiative",
                1,
                CombatCommand::BeginInitiativeSetup {},
            ))
            .expect("begin initiative"),
    );
    let (_, events) = accepted(
        gateway
            .submit(fixture::command(
                "roll-first",
                2,
                CombatCommand::RequestInitiativeRoll {
                    participants: vec![fixture::id("goblin-1")],
                },
            ))
            .expect("first initiative request"),
    );
    let first_request = pending_roll_id(&events);
    accepted(
        gateway
            .submit(actor_command(
                "submit-first",
                3,
                "goblin-1",
                CombatCommand::SubmitRoll {
                    submission: RollSubmission::Auto {
                        request: first_request,
                    },
                },
            ))
            .expect("auto initiative"),
    );
    let (_, events) = accepted(
        gateway
            .submit(fixture::command(
                "roll-second",
                4,
                CombatCommand::RequestInitiativeRoll {
                    participants: vec![fixture::id("goblin-2")],
                },
            ))
            .expect("second initiative request"),
    );
    let second_request = pending_roll_id(&events);
    accepted(
        gateway
            .submit(actor_command(
                "submit-second",
                5,
                "goblin-2",
                CombatCommand::SubmitRoll {
                    submission: RollSubmission::ManualFaces {
                        request: second_request,
                        faces: vec![vec![10]],
                        policy_override: false,
                    },
                },
            ))
            .expect("manual initiative"),
    );
    let (_, events) = accepted(
        gateway
            .submit(fixture::command(
                "start",
                6,
                CombatCommand::StartEncounter {},
            ))
            .expect("start encounter"),
    );
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event.payload, EventPayload::InitiativeRecorded { .. }))
            .count(),
        2
    );
    let snapshot = gateway.snapshot(&encounter).expect("started snapshot");
    assert_eq!(snapshot.game_time.round, 1);
    let turn = snapshot.active_turn.expect("active turn");
    assert_eq!(turn.participant.as_str(), "goblin-1");
    let first = snapshot
        .participants
        .iter()
        .find(|participant| participant.id.as_str() == "goblin-1")
        .expect("first goblin");
    assert_eq!(first.economy.actions_remaining, 1);
    assert_eq!(first.economy.movement_feet_remaining, 30);

    accepted(
        gateway
            .submit(actor_command(
                "spend-other-reaction",
                7,
                "goblin-2",
                CombatCommand::SpendReaction {
                    participant: fixture::id("goblin-2"),
                },
            ))
            .expect("reaction on another turn"),
    );
    accepted(
        gateway
            .submit(actor_command(
                "end-first",
                8,
                "goblin-1",
                CombatCommand::EndTurn {},
            ))
            .expect("end first turn"),
    );
    let snapshot = gateway.snapshot(&encounter).expect("second turn snapshot");
    let turn = snapshot.active_turn.expect("second active turn");
    assert_eq!(turn.participant.as_str(), "goblin-2");
    assert_eq!(turn.round, 1);
    let second = snapshot
        .participants
        .iter()
        .find(|participant| participant.id.as_str() == "goblin-2")
        .expect("second goblin");
    assert!(
        second.economy.reaction_available,
        "reaction refreshes on own turn"
    );
    assert_eq!(second.economy.actions_remaining, 1);
    accepted(
        gateway
            .submit(actor_command(
                "end-second",
                9,
                "goblin-2",
                CombatCommand::EndTurn {},
            ))
            .expect("end second turn"),
    );
    let final_snapshot = gateway.snapshot(&encounter).expect("final snapshot");
    let turn = final_snapshot.active_turn.expect("round two turn");
    assert_eq!(turn.participant.as_str(), "goblin-1");
    assert_eq!(turn.round, 2);

    let committed = gateway
        .repository()
        .record(&encounter)
        .expect("record")
        .clone();
    let round_two_turn = committed
        .events
        .iter()
        .find(|event| {
            matches!(
                &event.payload,
                EventPayload::TurnStarted { turn, .. } if turn.round == 2
            )
        })
        .expect("round two turn event");
    assert_eq!(round_two_turn.metadata.game_time.round, 2);
    let mut replayed = fixture::setup_state();
    for event in committed.events.iter().cloned() {
        reduce(&mut replayed, event).expect("battle replay");
    }
    assert_eq!(replayed, committed.state);
    assert_eq!(
        replayed.canonical_hash().expect("replay hash"),
        committed.state.canonical_hash().expect("committed hash")
    );
}

#[test]
fn grouped_initiative_ties_and_surprise_follow_the_2014_turn_flow() {
    let mut gateway = gateway(fixture::setup_state());
    let encounter = fixture::id::<EncounterId>("encounter-1");
    accepted(
        gateway
            .submit(fixture::command(
                "add-second",
                0,
                CombatCommand::AddParticipant {
                    participant: Box::new(fixture::participant("goblin-2")),
                },
            ))
            .expect("second"),
    );
    accepted(
        gateway
            .submit(fixture::command(
                "add-third",
                1,
                CombatCommand::AddParticipant {
                    participant: Box::new(fixture::participant("goblin-3")),
                },
            ))
            .expect("third"),
    );
    accepted(
        gateway
            .submit(fixture::command(
                "surprise-first",
                2,
                CombatCommand::SetSurprised {
                    participant: fixture::id("goblin-1"),
                    surprised: true,
                },
            ))
            .expect("surprise"),
    );
    accepted(
        gateway
            .submit(fixture::command(
                "begin",
                3,
                CombatCommand::BeginInitiativeSetup {},
            ))
            .expect("begin"),
    );
    let (_, events) = accepted(
        gateway
            .submit(fixture::command(
                "group-roll",
                4,
                CombatCommand::RequestInitiativeRoll {
                    participants: vec![fixture::id("goblin-1"), fixture::id("goblin-2")],
                },
            ))
            .expect("group request"),
    );
    let group_request = pending_roll_id(&events);
    accepted(
        gateway
            .submit(actor_command(
                "group-submit",
                5,
                "goblin-1",
                CombatCommand::SubmitRoll {
                    submission: RollSubmission::ManualFaces {
                        request: group_request,
                        faces: vec![vec![10]],
                        policy_override: false,
                    },
                },
            ))
            .expect("group roll"),
    );
    let (_, events) = accepted(
        gateway
            .submit(fixture::command(
                "third-roll",
                6,
                CombatCommand::RequestInitiativeRoll {
                    participants: vec![fixture::id("goblin-3")],
                },
            ))
            .expect("third request"),
    );
    let third_request = pending_roll_id(&events);
    accepted(
        gateway
            .submit(actor_command(
                "third-submit",
                7,
                "goblin-3",
                CombatCommand::SubmitRoll {
                    submission: RollSubmission::ManualFaces {
                        request: third_request,
                        faces: vec![vec![15]],
                        policy_override: false,
                    },
                },
            ))
            .expect("third roll"),
    );
    let (_, events) = accepted(
        gateway
            .submit(fixture::command(
                "start-with-tie",
                8,
                CombatCommand::StartEncounter {},
            ))
            .expect("tie decision opens"),
    );
    let decision = events
        .iter()
        .find_map(|event| match &event.payload {
            EventPayload::DecisionOpened { pending } => pending.decision_id().cloned(),
            _ => None,
        })
        .expect("tie decision");
    accepted(
        gateway
            .submit(fixture::command(
                "resolve-tie",
                9,
                CombatCommand::ResolveDecision {
                    decision,
                    choice: DecisionChoice::InitiativeOrder {
                        order: vec![fixture::id("goblin-2"), fixture::id("goblin-1")],
                    },
                },
            ))
            .expect("tie resolution"),
    );
    let (_, events) = accepted(
        gateway
            .submit(fixture::command(
                "start-after-tie",
                10,
                CombatCommand::StartEncounter {},
            ))
            .expect("start after tie"),
    );
    assert!(events.iter().any(|event| matches!(
        event.payload,
        EventPayload::EncounterStarted { round: 1, .. }
    )));
    let snapshot = gateway.snapshot(&encounter).expect("started snapshot");
    let order = snapshot
        .initiative
        .iter()
        .map(|entry| entry.participant.as_str())
        .collect::<Vec<_>>();
    assert_eq!(order.len(), 3);
    assert!(
        snapshot
            .initiative
            .iter()
            .filter(|entry| entry.grouped)
            .count()
            >= 2
    );
    let turn = snapshot.active_turn.expect("first turn");
    assert_eq!(turn.participant.as_str(), "goblin-3");
    accepted(
        gateway
            .submit(actor_command(
                "end-3",
                11,
                "goblin-3",
                CombatCommand::EndTurn {},
            ))
            .expect("end goblin 3"),
    );
    accepted(
        gateway
            .submit(actor_command(
                "end-2",
                12,
                "goblin-2",
                CombatCommand::EndTurn {},
            ))
            .expect("end goblin 2"),
    );
    let snapshot = gateway.snapshot(&encounter).expect("surprised turn");
    let turn = snapshot.active_turn.expect("surprised participant turn");
    assert_eq!(turn.participant.as_str(), "goblin-1");
    let surprised = snapshot
        .participants
        .iter()
        .find(|participant| participant.id.as_str() == "goblin-1")
        .expect("surprised goblin");
    assert_eq!(surprised.economy.actions_remaining, 0);
    assert!(!surprised.economy.reaction_available);
    assert_eq!(surprised.economy.movement_feet_remaining, 0);
    accepted(
        gateway
            .submit(actor_command(
                "end-1",
                13,
                "goblin-1",
                CombatCommand::EndTurn {},
            ))
            .expect("end surprised turn"),
    );
    let snapshot = gateway.snapshot(&encounter).expect("next round");
    assert_eq!(snapshot.game_time.round, 2);
    let goblin = snapshot
        .participants
        .iter()
        .find(|participant| participant.id.as_str() == "goblin-1")
        .expect("former surprised goblin");
    assert!(!goblin.surprised, "surprise expires after the first turn");
    assert!(
        goblin.economy.reaction_available,
        "reaction becomes available again when the surprised first turn ends"
    );
}

#[test]
fn roll_policy_advantage_manual_total_and_natural_face_rules_are_explicit() {
    let mut gateway = gateway(fixture::encounter_state()).with_roll_policy(RollPolicy {
        default_mode: RollMode::Manual,
        ..RollPolicy::default()
    });
    let encounter = fixture::id::<EncounterId>("encounter-1");
    let (_, events) = accepted(
        gateway
            .submit(actor_command(
                "attack-roll",
                0,
                "goblin-1",
                CombatCommand::RequestRoll {
                    roll: RollRequestInput {
                        participant_id: fixture::id("goblin-1"),
                        kind: RollKind::Attack,
                        groups: vec![DiceGroup {
                            sides: 20,
                            count: 2,
                            label: Some("advantage".to_owned()),
                        }],
                        modifiers: vec![RollModifier {
                            value: 5,
                            source: None,
                            label: "attack bonus".to_owned(),
                        }],
                        advantage: AdvantageMode::Advantage,
                        requires_natural_face: true,
                        target_number: Some(15),
                    },
                },
            ))
            .expect("attack roll request"),
    );
    let request = pending_roll_id(&events);
    let denied = gateway
        .submit(actor_command(
            "auto-denied",
            1,
            "goblin-1",
            CombatCommand::SubmitRoll {
                submission: RollSubmission::Auto {
                    request: request.clone(),
                },
            },
        ))
        .expect("policy denial");
    assert_eq!(
        rejected(denied, RejectionCode::RollPolicyDenied),
        Revision::new(1)
    );
    let accepted_roll = accepted(
        gateway
            .submit(actor_command(
                "manual-advantage",
                1,
                "goblin-1",
                CombatCommand::SubmitRoll {
                    submission: RollSubmission::ManualFaces {
                        request: request.clone(),
                        faces: vec![vec![20, 3]],
                        policy_override: false,
                    },
                },
            ))
            .expect("manual advantage"),
    );
    let roll = accepted_roll
        .1
        .iter()
        .find_map(|event| match &event.payload {
            EventPayload::RollResolved { roll } => Some(roll),
            _ => None,
        })
        .expect("recorded roll");
    assert_eq!(roll.total, 25);
    assert_eq!(roll.natural_face, Some(20));
    assert_eq!(roll.outcome.success, Some(true));
    assert!(roll.outcome.critical);
    let stale = gateway
        .submit(actor_command(
            "stale-roll",
            2,
            "goblin-1",
            CombatCommand::SubmitRoll {
                submission: RollSubmission::ManualFaces {
                    request,
                    faces: vec![vec![1, 1]],
                    policy_override: false,
                },
            },
        ))
        .expect("stale roll outcome");
    assert_eq!(
        rejected(stale, RejectionCode::RollNotPending),
        Revision::new(2)
    );

    let (_, events) = accepted(
        gateway
            .submit(actor_command(
                "check-roll",
                2,
                "goblin-1",
                CombatCommand::RequestRoll {
                    roll: RollRequestInput {
                        participant_id: fixture::id("goblin-1"),
                        kind: RollKind::Check,
                        groups: vec![DiceGroup {
                            sides: 20,
                            count: 1,
                            label: None,
                        }],
                        modifiers: vec![RollModifier {
                            value: 5,
                            source: None,
                            label: "modifier already included in manual total".to_owned(),
                        }],
                        advantage: AdvantageMode::Normal,
                        requires_natural_face: true,
                        target_number: Some(15),
                    },
                },
            ))
            .expect("check request"),
    );
    let check = pending_roll_id(&events);
    let incomplete = gateway
        .submit(actor_command(
            "incomplete-total",
            3,
            "goblin-1",
            CombatCommand::SubmitRoll {
                submission: RollSubmission::ManualTotal {
                    request: check.clone(),
                    total: 17,
                    natural_face: None,
                    confirmed_outcome: None,
                    policy_override: false,
                },
            },
        ))
        .expect("incomplete manual total");
    assert_eq!(
        rejected(incomplete, RejectionCode::RollInputIncomplete),
        Revision::new(3)
    );
    accepted(
        gateway
            .submit(actor_command(
                "manual-total",
                3,
                "goblin-1",
                CombatCommand::SubmitRoll {
                    submission: RollSubmission::ManualTotal {
                        request: check,
                        total: 17,
                        natural_face: None,
                        confirmed_outcome: Some(ConfirmedOutcome::Success),
                        policy_override: false,
                    },
                },
            ))
            .expect("manual total with confirmed outcome"),
    );
    let (_, events) = accepted(
        gateway
            .submit(actor_command(
                "natural-one-attack",
                4,
                "goblin-1",
                CombatCommand::RequestRoll {
                    roll: RollRequestInput {
                        participant_id: fixture::id("goblin-1"),
                        kind: RollKind::Attack,
                        groups: vec![DiceGroup {
                            sides: 20,
                            count: 1,
                            label: None,
                        }],
                        modifiers: vec![RollModifier {
                            value: 5,
                            source: None,
                            label: "attack bonus".to_owned(),
                        }],
                        advantage: AdvantageMode::Normal,
                        requires_natural_face: false,
                        target_number: Some(2),
                    },
                },
            ))
            .expect("natural one request"),
    );
    let natural_one = pending_roll_id(&events);
    accepted(
        gateway
            .submit(actor_command(
                "natural-one-submit",
                5,
                "goblin-1",
                CombatCommand::SubmitRoll {
                    submission: RollSubmission::ManualFaces {
                        request: natural_one,
                        faces: vec![vec![1]],
                        policy_override: false,
                    },
                },
            ))
            .expect("natural one attack"),
    );
    let snapshot = gateway.snapshot(&encounter).expect("snapshot");
    let manual_total = snapshot
        .roll_results
        .iter()
        .find(|roll| roll.method == RollMethod::ManualTotal)
        .expect("manual total roll");
    assert_eq!(
        manual_total.total, 17,
        "ManualTotal must not add modifiers twice"
    );
    assert_eq!(manual_total.outcome.success, Some(true));
    let natural_one = snapshot
        .roll_results
        .iter()
        .find(|roll| roll.request.kind == RollKind::Attack && roll.natural_face == Some(1))
        .expect("natural one roll");
    assert_eq!(natural_one.natural_face, Some(1));
    assert_eq!(natural_one.outcome.success, Some(false));
    assert!(!natural_one.outcome.critical);
}

#[test]
fn invalid_faces_pending_end_turn_and_reaction_spend_are_rejected_without_mutation() {
    let mut gateway = gateway(fixture::encounter_state());
    let encounter = fixture::id::<EncounterId>("encounter-1");
    let (_, events) = accepted(
        gateway
            .submit(actor_command(
                "roll",
                0,
                "goblin-1",
                CombatCommand::RequestRoll {
                    roll: RollRequestInput {
                        participant_id: fixture::id("goblin-1"),
                        kind: RollKind::Check,
                        groups: vec![DiceGroup {
                            sides: 20,
                            count: 1,
                            label: None,
                        }],
                        modifiers: Vec::new(),
                        advantage: AdvantageMode::Normal,
                        requires_natural_face: false,
                        target_number: None,
                    },
                },
            ))
            .expect("roll request"),
    );
    let request = pending_roll_id(&events);
    let nested = gateway
        .submit(actor_command(
            "nested-roll",
            1,
            "goblin-1",
            CombatCommand::RequestRoll {
                roll: RollRequestInput {
                    participant_id: fixture::id("goblin-1"),
                    kind: RollKind::Check,
                    groups: vec![DiceGroup {
                        sides: 20,
                        count: 1,
                        label: None,
                    }],
                    modifiers: Vec::new(),
                    advantage: AdvantageMode::Normal,
                    requires_natural_face: false,
                    target_number: None,
                },
            },
        ))
        .expect("nested roll outcome");
    assert_eq!(
        rejected(nested, RejectionCode::InvalidPhase),
        Revision::new(1)
    );
    let before = gateway.snapshot(&encounter).expect("before invalid");
    let invalid = gateway
        .submit(actor_command(
            "invalid-faces",
            1,
            "goblin-1",
            CombatCommand::SubmitRoll {
                submission: RollSubmission::ManualFaces {
                    request: request.clone(),
                    faces: vec![vec![21]],
                    policy_override: false,
                },
            },
        ))
        .expect("invalid faces outcome");
    assert_eq!(
        rejected(invalid, RejectionCode::InvalidRoll),
        Revision::new(1)
    );
    assert_eq!(gateway.snapshot(&encounter).expect("after invalid"), before);
    let end = gateway
        .submit(actor_command(
            "end-pending",
            1,
            "goblin-1",
            CombatCommand::EndTurn {},
        ))
        .expect("end pending outcome");
    assert_eq!(
        rejected(end, RejectionCode::NoPendingResolution),
        Revision::new(1)
    );
    accepted(
        gateway
            .submit(actor_command(
                "valid-roll",
                1,
                "goblin-1",
                CombatCommand::SubmitRoll {
                    submission: RollSubmission::ManualFaces {
                        request,
                        faces: vec![vec![8]],
                        policy_override: false,
                    },
                },
            ))
            .expect("valid roll"),
    );
    accepted(
        gateway
            .submit(actor_command(
                "spend-reaction",
                2,
                "goblin-1",
                CombatCommand::SpendReaction {
                    participant: fixture::id("goblin-1"),
                },
            ))
            .expect("spend reaction"),
    );
    let denied = gateway
        .submit(actor_command(
            "spend-reaction-again",
            3,
            "goblin-1",
            CombatCommand::SpendReaction {
                participant: fixture::id("goblin-1"),
            },
        ))
        .expect("second reaction outcome");
    assert_eq!(
        rejected(denied, RejectionCode::InsufficientResource),
        Revision::new(3)
    );
}
