use encounter_forge_application::combat::*;
use encounter_forge_combat_engine::*;
use encounter_forge_domain::*;
use encounter_forge_test_support as fixture;

fn build_gateway(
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

fn path(steps: &[(i32, i32)]) -> Vec<GridPosition> {
    steps
        .iter()
        .map(|(x, y)| GridPosition { x: *x, y: *y })
        .collect()
}

fn set_map(
    gateway: &mut CombatGateway<
        InMemoryCombatRepository,
        StaticControllerPolicy,
        fixture::SequentialEventIds,
    >,
    revision: u32,
    map: MapDefinition,
) -> u32 {
    accepted(
        gateway
            .submit(fixture::command(
                &format!("set-map-{revision}"),
                revision,
                CombatCommand::SetMap { map: Box::new(map) },
            ))
            .expect("set map"),
    );
    revision + 1
}

/// Drives a Setup scene into Active with distinct manual initiative rolls so
/// no tie decision opens. Returns the next expected revision.
fn drive_to_active(
    gateway: &mut CombatGateway<
        InMemoryCombatRepository,
        StaticControllerPolicy,
        fixture::SequentialEventIds,
    >,
    mut revision: u32,
    rolls: &[(&str, u16)],
) -> u32 {
    accepted(
        gateway
            .submit(fixture::command(
                &format!("begin-{revision}"),
                revision,
                CombatCommand::BeginInitiativeSetup {},
            ))
            .expect("begin initiative"),
    );
    revision += 1;
    for (actor, face) in rolls {
        let (_, events) = accepted(
            gateway
                .submit(fixture::command(
                    &format!("roll-{actor}-{revision}"),
                    revision,
                    CombatCommand::RequestInitiativeRoll {
                        participants: vec![fixture::id(actor)],
                    },
                ))
                .expect("initiative request"),
        );
        revision += 1;
        let request = pending_roll_id(&events);
        accepted(
            gateway
                .submit(actor_command(
                    &format!("submit-{actor}-{revision}"),
                    revision,
                    actor,
                    CombatCommand::SubmitRoll {
                        submission: RollSubmission::ManualFaces {
                            request,
                            faces: vec![vec![*face]],
                            policy_override: false,
                        },
                    },
                ))
                .expect("initiative submit"),
        );
        revision += 1;
    }
    accepted(
        gateway
            .submit(fixture::command(
                &format!("start-{revision}"),
                revision,
                CombatCommand::StartEncounter {},
            ))
            .expect("start encounter"),
    );
    revision + 1
}

fn large_definition() -> CreatureDefinition {
    let mut definition = fixture::definition();
    definition.id = fixture::id("fixture-ogre");
    definition.size = SizeCategory::Large;
    definition
}

#[test]
fn setup_placement_and_map_validation_follow_footprints() {
    let mut gateway = build_gateway(fixture::setup_state());
    let encounter = fixture::id::<EncounterId>("encounter-1");
    let revision = set_map(&mut gateway, 0, fixture::basic_map());

    accepted(
        gateway
            .submit(fixture::command(
                "place-1",
                revision,
                CombatCommand::PlaceParticipant {
                    participant: fixture::id("goblin-1"),
                    position: GridPosition { x: 3, y: 3 },
                },
            ))
            .expect("legal placement"),
    );
    let snapshot = gateway.snapshot(&encounter).expect("snapshot");
    assert_eq!(
        snapshot.participants[0].position,
        Some(GridPosition { x: 3, y: 3 })
    );
    assert!(snapshot.map.is_some());

    let overlap = gateway
        .submit(fixture::command(
            "add-overlap",
            revision + 1,
            CombatCommand::AddParticipant {
                participant: Box::new(fixture::participant_at("goblin-2", 3, 3)),
            },
        ))
        .expect("overlap outcome");
    rejected(overlap, RejectionCode::InvalidParticipant);
    accepted(
        gateway
            .submit(fixture::command(
                "add-2",
                revision + 1,
                CombatCommand::AddParticipant {
                    participant: Box::new(fixture::participant_at("goblin-2", 4, 4)),
                },
            ))
            .expect("add second"),
    );

    let outside = gateway
        .submit(fixture::command(
            "place-outside",
            revision + 2,
            CombatCommand::PlaceParticipant {
                participant: fixture::id("goblin-2"),
                position: GridPosition { x: 20, y: 20 },
            },
        ))
        .expect("outside outcome");
    rejected(outside, RejectionCode::InvalidParticipant);

    let mut blocked_map = fixture::basic_map();
    blocked_map
        .blocked_cells
        .insert(GridPosition { x: 5, y: 5 });
    let revision = set_map(&mut gateway, revision + 2, blocked_map);
    let blocked = gateway
        .submit(fixture::command(
            "place-blocked",
            revision,
            CombatCommand::PlaceParticipant {
                participant: fixture::id("goblin-2"),
                position: GridPosition { x: 5, y: 5 },
            },
        ))
        .expect("blocked outcome");
    rejected(blocked, RejectionCode::InvalidParticipant);

    // AT-01 headless part: a 2x2 token snaps to whole cells and its footprint
    // is validated against the map bounds regardless of any display zoom.
    let mut large = fixture::participant_at("large-1", 10, 10);
    large.footprint = Footprint {
        width_cells: 2,
        height_cells: 2,
    };
    accepted(
        gateway
            .submit(fixture::command(
                "add-large",
                revision,
                CombatCommand::AddParticipant {
                    participant: Box::new(large),
                },
            ))
            .expect("2x2 token in the corner"),
    );
    let clipped = gateway
        .submit(fixture::command(
            "place-clipped",
            revision + 1,
            CombatCommand::PlaceParticipant {
                participant: fixture::id("large-1"),
                position: GridPosition { x: 11, y: 11 },
            },
        ))
        .expect("clipped outcome");
    rejected(clipped, RejectionCode::InvalidParticipant);
}

#[test]
fn movement_costs_difficult_terrain_budget_and_dash_follow_the_profile() {
    let mut test_map = fixture::basic_map();
    for y in 0..12 {
        test_map.difficult_cells.insert(GridPosition { x: 3, y });
    }
    let mut gateway = build_gateway(fixture::setup_state());
    let encounter = fixture::id::<EncounterId>("encounter-1");
    let revision = set_map(&mut gateway, 0, test_map);
    let revision = drive_to_active(&mut gateway, revision, &[("goblin-1", 18)]);

    // 5 + 5 + 10 (difficult) + 5 = 25 ft of the 30 ft budget.
    let (_, events) = accepted(
        gateway
            .submit(actor_command(
                "move-1",
                revision,
                "goblin-1",
                CombatCommand::Move {
                    path: path(&[(1, 0), (2, 0), (3, 0), (4, 0)]),
                    mode: MovementMode::Walk,
                },
            ))
            .expect("first move"),
    );
    let completed = events
        .iter()
        .find_map(|event| match &event.payload {
            EventPayload::MovementCompleted {
                from, feet_spent, ..
            } => Some((*from, *feet_spent)),
            _ => None,
        })
        .expect("movement event");
    assert_eq!(completed, (GridPosition { x: 0, y: 0 }, 25));
    let snapshot = gateway.snapshot(&encounter).expect("snapshot");
    let goblin = &snapshot.participants[0];
    assert_eq!(goblin.position, Some(GridPosition { x: 4, y: 0 }));
    assert_eq!(goblin.economy.movement_feet_remaining, 5);

    // The remaining 5 ft cannot buy a 10 ft step.
    let over = gateway
        .submit(actor_command(
            "move-over",
            revision + 1,
            "goblin-1",
            CombatCommand::Move {
                path: path(&[(5, 0), (6, 0)]),
                mode: MovementMode::Walk,
            },
        ))
        .expect("over budget outcome");
    rejected(over, RejectionCode::InsufficientMovement);
    let snapshot = gateway.snapshot(&encounter).expect("snapshot");
    assert_eq!(
        snapshot.participants[0].position,
        Some(GridPosition { x: 4, y: 0 })
    );
    assert_eq!(snapshot.participants[0].economy.movement_feet_remaining, 5);

    // A diagonal step costs 5 ft under the default profile.
    accepted(
        gateway
            .submit(actor_command(
                "move-diag",
                revision + 1,
                "goblin-1",
                CombatCommand::Move {
                    path: path(&[(5, 1)]),
                    mode: MovementMode::Walk,
                },
            ))
            .expect("diagonal step"),
    );
    let exhausted = gateway
        .submit(actor_command(
            "move-empty",
            revision + 2,
            "goblin-1",
            CombatCommand::Move {
                path: path(&[(6, 1)]),
                mode: MovementMode::Walk,
            },
        ))
        .expect("empty budget outcome");
    rejected(exhausted, RejectionCode::InsufficientMovement);

    // Dash spends the action and adds the 30 ft walk speed.
    accepted(
        gateway
            .submit(actor_command(
                "dash",
                revision + 2,
                "goblin-1",
                CombatCommand::Dash {},
            ))
            .expect("dash"),
    );
    let snapshot = gateway.snapshot(&encounter).expect("snapshot");
    assert_eq!(snapshot.participants[0].economy.actions_remaining, 0);
    assert_eq!(snapshot.participants[0].economy.movement_feet_remaining, 30);

    accepted(
        gateway
            .submit(actor_command(
                "move-after-dash",
                revision + 3,
                "goblin-1",
                CombatCommand::Move {
                    path: path(&[(6, 2), (7, 3), (8, 4), (9, 5), (10, 6), (11, 7)]),
                    mode: MovementMode::Walk,
                },
            ))
            .expect("dash movement"),
    );
    let snapshot = gateway.snapshot(&encounter).expect("snapshot");
    assert_eq!(
        snapshot.participants[0].position,
        Some(GridPosition { x: 11, y: 7 })
    );
    assert_eq!(snapshot.participants[0].economy.movement_feet_remaining, 0);

    let second_dash = gateway
        .submit(actor_command(
            "dash-again",
            revision + 4,
            "goblin-1",
            CombatCommand::Dash {},
        ))
        .expect("second dash outcome");
    rejected(second_dash, RejectionCode::InsufficientResource);
}

#[test]
fn walls_blocked_cells_and_corner_cutting_reject_moves() {
    let mut test_map = fixture::basic_map();
    test_map.blocked_edges.insert(
        GridEdge::between(GridPosition { x: 2, y: 0 }, GridPosition { x: 3, y: 0 }).expect("edge"),
    );
    test_map.blocked_cells.insert(GridPosition { x: 5, y: 4 });
    let mut gateway = build_gateway(fixture::setup_state());
    let revision = set_map(&mut gateway, 0, test_map);
    let revision = drive_to_active(&mut gateway, revision, &[("goblin-1", 18)]);

    for (id, steps) in [
        ("wall", vec![(1, 0), (2, 0), (3, 0)]),
        ("blocked", vec![(1, 4), (2, 4), (3, 4), (4, 4), (5, 4)]),
        ("corner", vec![(4, 3), (5, 3), (6, 4), (6, 5)]),
    ] {
        let outcome = gateway
            .submit(actor_command(
                &format!("move-{id}"),
                revision,
                "goblin-1",
                CombatCommand::Move {
                    path: path(&steps),
                    mode: MovementMode::Walk,
                },
            ))
            .expect("rejection outcome");
        rejected(outcome, RejectionCode::MovementBlocked);
    }
    // The "corner" path above is rejected because the diagonal step
    // (5,3)->(6,4) clips the blocked corner cell (5,4).
    let encounter = fixture::id::<EncounterId>("encounter-1");
    let snapshot = gateway.snapshot(&encounter).expect("snapshot");
    assert_eq!(
        snapshot.participants[0].position,
        Some(GridPosition { x: 0, y: 0 }),
        "rejected moves never mutate the position"
    );
    assert_eq!(snapshot.participants[0].economy.movement_feet_remaining, 30);
}

#[test]
fn large_creature_swept_footprint_is_checked_against_terrain() {
    let state = EncounterState::new(
        fixture::id("encounter-1"),
        ruleset_5e_2014().expect("ruleset"),
    )
    .with_definition(fixture::definition())
    .expect("goblin definition")
    .with_definition(large_definition())
    .expect("ogre definition")
    .with_participant(fixture::participant_at("goblin-1", 6, 6))
    .expect("goblin");
    let mut ogre = fixture::participant_at("ogre-1", 0, 2);
    ogre.definition = large_definition().versioned_ref();
    ogre.footprint = Footprint {
        width_cells: 2,
        height_cells: 2,
    };
    let state = state.with_participant(ogre).expect("ogre");

    let mut test_map = fixture::basic_map();
    test_map.blocked_cells.insert(GridPosition { x: 2, y: 2 });
    let mut gateway = build_gateway(state);
    let revision = set_map(&mut gateway, 0, test_map);
    let revision = drive_to_active(&mut gateway, revision, &[("ogre-1", 18), ("goblin-1", 10)]);

    let swept = gateway
        .submit(actor_command(
            "ogre-swept",
            revision,
            "ogre-1",
            CombatCommand::Move {
                path: path(&[(1, 2)]),
                mode: MovementMode::Walk,
            },
        ))
        .expect("swept outcome");
    rejected(swept, RejectionCode::MovementBlocked);

    accepted(
        gateway
            .submit(actor_command(
                "ogre-clear",
                revision,
                "ogre-1",
                CombatCommand::Move {
                    path: path(&[(0, 3), (0, 4)]),
                    mode: MovementMode::Walk,
                },
            ))
            .expect("clear move"),
    );
    let encounter = fixture::id::<EncounterId>("encounter-1");
    let snapshot = gateway.snapshot(&encounter).expect("snapshot");
    let ogre = snapshot
        .participants
        .iter()
        .find(|participant| participant.id.as_str() == "ogre-1")
        .expect("ogre");
    assert_eq!(ogre.position, Some(GridPosition { x: 0, y: 4 }));
}

#[test]
fn creature_spaces_follow_pass_through_and_ending_rules() {
    // Pass through a non-hostile creature: difficult terrain, no ending there.
    let state = EncounterState::new(
        fixture::id("encounter-1"),
        ruleset_5e_2014().expect("ruleset"),
    )
    .with_definition(fixture::definition())
    .expect("definition")
    .with_participant(fixture::participant_at("goblin-1", 0, 0))
    .expect("first")
    .with_participant(fixture::participant_at("goblin-2", 2, 0))
    .expect("second");
    let mut gateway = build_gateway(state);
    let revision = set_map(&mut gateway, 0, fixture::basic_map());
    let revision = drive_to_active(
        &mut gateway,
        revision,
        &[("goblin-1", 18), ("goblin-2", 10)],
    );

    let ending = gateway
        .submit(actor_command(
            "end-on-ally",
            revision,
            "goblin-1",
            CombatCommand::Move {
                path: path(&[(1, 0), (2, 0)]),
                mode: MovementMode::Walk,
            },
        ))
        .expect("ending outcome");
    rejected(ending, RejectionCode::MovementBlocked);

    let (_, events) = accepted(
        gateway
            .submit(actor_command(
                "through-ally",
                revision,
                "goblin-1",
                CombatCommand::Move {
                    path: path(&[(1, 0), (2, 0), (3, 0)]),
                    mode: MovementMode::Walk,
                },
            ))
            .expect("pass through ally"),
    );
    let feet = events
        .iter()
        .find_map(|event| match &event.payload {
            EventPayload::MovementCompleted { feet_spent, .. } => Some(*feet_spent),
            _ => None,
        })
        .expect("movement event");
    assert_eq!(feet, 20, "the ally space costs one extra step");

    // A same-size hostile creature cannot be passed through.
    let enemy_state = EncounterState::new(
        fixture::id("encounter-1"),
        ruleset_5e_2014().expect("ruleset"),
    )
    .with_definition(fixture::definition())
    .expect("definition")
    .with_participant(fixture::participant_at("goblin-1", 0, 0))
    .expect("first");
    let mut enemy = fixture::participant_at("goblin-3", 2, 0);
    enemy.faction = fixture::id("heroes");
    let enemy_state = enemy_state.with_participant(enemy).expect("enemy");
    let mut gateway = build_gateway(enemy_state);
    let revision = set_map(&mut gateway, 0, fixture::basic_map());
    let revision = drive_to_active(
        &mut gateway,
        revision,
        &[("goblin-1", 18), ("goblin-3", 10)],
    );
    let hostile = gateway
        .submit(actor_command(
            "through-enemy",
            revision,
            "goblin-1",
            CombatCommand::Move {
                path: path(&[(1, 0), (2, 0), (3, 0)]),
                mode: MovementMode::Walk,
            },
        ))
        .expect("hostile outcome");
    rejected(hostile, RejectionCode::MovementBlocked);

    // A large creature may pass through a small hostile (two size categories).
    let ogre_state = EncounterState::new(
        fixture::id("encounter-1"),
        ruleset_5e_2014().expect("ruleset"),
    )
    .with_definition(large_definition())
    .expect("ogre definition")
    .with_definition(fixture::definition())
    .expect("goblin definition");
    let mut ogre = fixture::participant_at("ogre-1", 4, 0);
    ogre.definition = large_definition().versioned_ref();
    let ogre_state = ogre_state.with_participant(ogre).expect("ogre");
    let mut small_enemy = fixture::participant_at("goblin-3", 5, 0);
    small_enemy.faction = fixture::id("heroes");
    let ogre_state = ogre_state.with_participant(small_enemy).expect("enemy");
    let mut gateway = build_gateway(ogre_state);
    let revision = set_map(&mut gateway, 0, fixture::basic_map());
    let revision = drive_to_active(&mut gateway, revision, &[("ogre-1", 18), ("goblin-3", 10)]);
    accepted(
        gateway
            .submit(actor_command(
                "ogre-through",
                revision,
                "ogre-1",
                CombatCommand::Move {
                    path: path(&[(5, 0), (6, 0)]),
                    mode: MovementMode::Walk,
                },
            ))
            .expect("large through small hostile"),
    );
}

#[test]
fn preview_and_reachable_queries_are_pure_and_detailed() {
    let mut gateway = build_gateway(fixture::setup_state());
    let encounter = fixture::id::<EncounterId>("encounter-1");
    let revision = set_map(&mut gateway, 0, fixture::basic_map());
    let revision = drive_to_active(&mut gateway, revision, &[("goblin-1", 18)]);

    let before = gateway.snapshot(&encounter).expect("snapshot");
    let preview = gateway
        .preview_move(&MovementPreviewQuery {
            encounter_id: encounter.clone(),
            expected_revision: Revision::new(revision),
            actor: fixture::id("goblin-1"),
            path: path(&[(1, 0), (2, 1)]),
            mode: MovementMode::Walk,
        })
        .expect("preview");
    assert_eq!(preview.status, ActionAvailability::Available);
    assert_eq!(preview.total_cost_feet, 10);
    assert_eq!(preview.budget_feet, 30);
    assert_eq!(preview.steps.len(), 2);
    assert!(!preview.steps[0].difficult);

    let illegal = gateway
        .preview_move(&MovementPreviewQuery {
            encounter_id: encounter.clone(),
            expected_revision: Revision::new(revision),
            actor: fixture::id("goblin-1"),
            path: path(&[(1, 0), (5, 5)]),
            mode: MovementMode::Walk,
        })
        .expect("illegal preview");
    assert_eq!(illegal.status, ActionAvailability::Unavailable);
    assert_eq!(illegal.reason_codes, vec![QueryReasonCode::MovementBlocked]);

    let over_budget = gateway
        .preview_move(&MovementPreviewQuery {
            encounter_id: encounter.clone(),
            expected_revision: Revision::new(revision),
            actor: fixture::id("goblin-1"),
            path: path(&[(1, 0), (2, 0), (3, 0), (4, 0), (5, 0), (6, 0), (7, 0)]),
            mode: MovementMode::Walk,
        })
        .expect("over budget preview");
    assert_eq!(over_budget.status, ActionAvailability::Unavailable);
    assert_eq!(
        over_budget.reason_codes,
        vec![QueryReasonCode::InsufficientMovement]
    );

    let flying = gateway
        .preview_move(&MovementPreviewQuery {
            encounter_id: encounter.clone(),
            expected_revision: Revision::new(revision),
            actor: fixture::id("goblin-1"),
            path: path(&[(1, 0)]),
            mode: MovementMode::Fly,
        })
        .expect("fly preview");
    assert_eq!(flying.status, ActionAvailability::RequiresRuling);
    assert_eq!(flying.reason_codes, vec![QueryReasonCode::UnsupportedRule]);

    let after = gateway.snapshot(&encounter).expect("snapshot");
    assert_eq!(before, after, "preview never mutates state");

    let reachable = gateway
        .reachable_cells(&MovementQuery {
            encounter_id: encounter.clone(),
            expected_revision: Revision::new(revision),
            actor: fixture::id("goblin-1"),
        })
        .expect("reachable");
    assert_eq!(reachable.status, ActionAvailability::Available);
    // 30 ft budget = 6 steps of 5 ft from (0,0): a 7x7 Chebyshev square.
    assert_eq!(reachable.cells.len(), 49, "six steps from the corner");
    assert!(reachable.cells.contains(&ReachableCell {
        position: GridPosition { x: 0, y: 0 },
        cost_feet: 0,
    }));
    assert!(reachable.cells.contains(&ReachableCell {
        position: GridPosition { x: 2, y: 0 },
        cost_feet: 10,
    }));
    assert!(reachable.cells.contains(&ReachableCell {
        position: GridPosition { x: 6, y: 6 },
        cost_feet: 30,
    }));

    let not_active = gateway
        .reachable_cells(&MovementQuery {
            encounter_id: encounter.clone(),
            expected_revision: Revision::new(revision),
            actor: fixture::id("goblin-2"),
        })
        .expect_err("unknown actor is a query error");
    assert_eq!(not_active, QueryError::UnknownActor);

    // A second participant who is not the active turn owner gets an explicit
    // unavailability instead of fabricated cells.
    let two = EncounterState::new(
        fixture::id("encounter-1"),
        ruleset_5e_2014().expect("ruleset"),
    )
    .with_definition(fixture::definition())
    .expect("definition")
    .with_participant(fixture::participant_at("goblin-1", 0, 0))
    .expect("first")
    .with_participant(fixture::participant_at("goblin-2", 3, 3))
    .expect("second");
    let mut gateway = build_gateway(two);
    let revision = set_map(&mut gateway, 0, fixture::basic_map());
    let revision = drive_to_active(
        &mut gateway,
        revision,
        &[("goblin-1", 18), ("goblin-2", 10)],
    );
    let waiting = gateway
        .reachable_cells(&MovementQuery {
            encounter_id: encounter,
            expected_revision: Revision::new(revision),
            actor: fixture::id("goblin-2"),
        })
        .expect("waiting actor");
    assert_eq!(waiting.status, ActionAvailability::Unavailable);
    assert_eq!(
        waiting.reason_codes,
        vec![QueryReasonCode::NotActiveParticipant]
    );
}

#[test]
fn cover_estimate_is_conservative_and_never_fabricates() {
    let encounter = fixture::id::<EncounterId>("encounter-1");

    // No map: unknown with an explicit reason.
    let gateway = build_gateway(fixture::encounter_state());
    let estimate = gateway
        .estimate_cover(&CoverQuery {
            encounter_id: encounter.clone(),
            expected_revision: Revision::ZERO,
            attacker: fixture::id("goblin-1"),
            target: fixture::id("goblin-2"),
        })
        .expect("estimate");
    assert_eq!(estimate.status, CoverStatus::Unknown);
    assert_eq!(estimate.reason_codes, vec![CoverReason::NoMapData]);
    assert_eq!(estimate.degree, None);

    // A wall on the ray: unknown with the obstruction reason (AT-39).
    let mut test_map = fixture::basic_map();
    test_map.blocked_edges.insert(
        GridEdge::between(GridPosition { x: 2, y: 2 }, GridPosition { x: 3, y: 2 }).expect("edge"),
    );
    let state = EncounterState::new(
        fixture::id("encounter-1"),
        ruleset_5e_2014().expect("ruleset"),
    )
    .with_definition(fixture::definition())
    .expect("definition")
    .with_participant(fixture::participant_at("goblin-1", 1, 2))
    .expect("attacker")
    .with_participant(fixture::participant_at("goblin-2", 4, 2))
    .expect("target");
    let mut gateway = build_gateway(state);
    let revision = set_map(&mut gateway, 0, test_map);
    let estimate = gateway
        .estimate_cover(&CoverQuery {
            encounter_id: encounter.clone(),
            expected_revision: Revision::new(revision),
            attacker: fixture::id("goblin-1"),
            target: fixture::id("goblin-2"),
        })
        .expect("estimate");
    assert_eq!(estimate.status, CoverStatus::Unknown);
    assert_eq!(
        estimate.reason_codes,
        vec![CoverReason::RayCrossesObstruction]
    );
    assert_eq!(estimate.degree, None, "P0 never derives a degree");

    // A clear ray reports only "no obstruction detected".
    accepted(
        gateway
            .submit(fixture::command(
                "place-a",
                revision,
                CombatCommand::PlaceParticipant {
                    participant: fixture::id("goblin-1"),
                    position: GridPosition { x: 1, y: 4 },
                },
            ))
            .expect("move attacker"),
    );
    accepted(
        gateway
            .submit(fixture::command(
                "place-t",
                revision + 1,
                CombatCommand::PlaceParticipant {
                    participant: fixture::id("goblin-2"),
                    position: GridPosition { x: 4, y: 4 },
                },
            ))
            .expect("move target"),
    );
    let estimate = gateway
        .estimate_cover(&CoverQuery {
            encounter_id: encounter,
            expected_revision: Revision::new(revision + 2),
            attacker: fixture::id("goblin-1"),
            target: fixture::id("goblin-2"),
        })
        .expect("estimate");
    assert_eq!(estimate.status, CoverStatus::NoObstructionDetected);
    assert!(estimate.reason_codes.is_empty());
    assert_eq!(estimate.degree, None);
}

#[test]
fn mapped_scenes_require_legal_positions_before_initiative() {
    // Setting a map over an illegal existing position is rejected.
    let mut blocked_map = fixture::basic_map();
    blocked_map
        .blocked_cells
        .insert(GridPosition { x: 0, y: 0 });
    let mut gateway = build_gateway(fixture::setup_state());
    let outcome = gateway
        .submit(fixture::command(
            "set-blocked",
            0,
            CombatCommand::SetMap {
                map: Box::new(blocked_map),
            },
        ))
        .expect("blocked map outcome");
    rejected(outcome, RejectionCode::InvalidParticipant);

    // Overlapping tokens cannot survive the map gate either.
    let state = EncounterState::new(
        fixture::id("encounter-1"),
        ruleset_5e_2014().expect("ruleset"),
    )
    .with_definition(fixture::definition())
    .expect("definition")
    .with_participant(fixture::participant_at("goblin-1", 0, 0))
    .expect("first")
    .with_participant(fixture::participant_at("goblin-2", 0, 0))
    .expect("second");
    let mut gateway = build_gateway(state);
    let outcome = gateway
        .submit(fixture::command(
            "set-overlap",
            0,
            CombatCommand::SetMap {
                map: Box::new(fixture::basic_map()),
            },
        ))
        .expect("overlap map outcome");
    rejected(outcome, RejectionCode::InvalidParticipant);
    // Place one token elsewhere first, then the map is accepted.
    accepted(
        gateway
            .submit(fixture::command(
                "place-away",
                0,
                CombatCommand::PlaceParticipant {
                    participant: fixture::id("goblin-2"),
                    position: GridPosition { x: 2, y: 0 },
                },
            ))
            .expect("free placement without a map"),
    );
    set_map(&mut gateway, 1, fixture::basic_map());

    // A participant without any position blocks initiative setup.
    let mut positionless = fixture::participant_at("goblin-3", 0, 0);
    positionless.position = None;
    let state = EncounterState::new(
        fixture::id("encounter-1"),
        ruleset_5e_2014().expect("ruleset"),
    )
    .with_definition(fixture::definition())
    .expect("definition")
    .with_participant(positionless)
    .expect("participant");
    let mut gateway = build_gateway(state);
    let revision = set_map(&mut gateway, 0, fixture::basic_map());
    let outcome = gateway
        .submit(fixture::command(
            "begin-positionless",
            revision,
            CombatCommand::BeginInitiativeSetup {},
        ))
        .expect("begin outcome");
    rejected(outcome, RejectionCode::InvalidParticipant);
}

#[test]
fn movement_events_replay_to_the_same_state_and_hash() {
    let mut test_map = fixture::basic_map();
    for y in 0..12 {
        test_map.difficult_cells.insert(GridPosition { x: 3, y });
    }
    let mut gateway = build_gateway(fixture::setup_state());
    let encounter = fixture::id::<EncounterId>("encounter-1");
    let revision = set_map(&mut gateway, 0, test_map);
    let revision = drive_to_active(&mut gateway, revision, &[("goblin-1", 18)]);
    accepted(
        gateway
            .submit(actor_command(
                "move",
                revision,
                "goblin-1",
                CombatCommand::Move {
                    path: path(&[(1, 0), (2, 0), (3, 0), (4, 0)]),
                    mode: MovementMode::Walk,
                },
            ))
            .expect("move"),
    );
    accepted(
        gateway
            .submit(actor_command(
                "dash",
                revision + 1,
                "goblin-1",
                CombatCommand::Dash {},
            ))
            .expect("dash"),
    );
    accepted(
        gateway
            .submit(actor_command(
                "move-2",
                revision + 2,
                "goblin-1",
                CombatCommand::Move {
                    path: path(&[(4, 1), (4, 2)]),
                    mode: MovementMode::Walk,
                },
            ))
            .expect("second move"),
    );

    let committed = gateway
        .repository()
        .record(&encounter)
        .expect("record")
        .clone();
    let mut replayed = fixture::setup_state();
    for event in committed.events.iter().cloned() {
        reduce(&mut replayed, event).expect("replay");
    }
    assert_eq!(replayed, committed.state);
    assert_eq!(
        replayed.canonical_hash().expect("replay hash"),
        committed.state.canonical_hash().expect("committed hash")
    );
}
