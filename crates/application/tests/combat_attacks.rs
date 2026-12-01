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

fn actor_command(id: &str, revision: u32, actor: &str, payload: CombatCommand) -> CommandEnvelope {
    let mut command = fixture::command(id, revision, payload);
    command.actor = Some(fixture::id(actor));
    command
}

fn pending_roll(events: &[CombatEvent]) -> RollRequest {
    events
        .iter()
        .find_map(|event| match &event.payload {
            EventPayload::RollRequested { pending } => pending.roll_request.clone(),
            _ => None,
        })
        .expect("roll request event")
}

fn submit_faces(
    id: &str,
    revision: u32,
    actor: &str,
    request: &RollRequest,
    faces: Vec<Vec<u16>>,
) -> CommandEnvelope {
    actor_command(
        id,
        revision,
        actor,
        CombatCommand::SubmitRoll {
            submission: RollSubmission::ManualFaces {
                request: request.id.clone(),
                faces,
                policy_override: false,
            },
        },
    )
}

fn attack_command(
    id: &str,
    revision: u32,
    attack: &str,
    target: &str,
    advantage_sources: Vec<String>,
    disadvantage_sources: Vec<String>,
) -> CommandEnvelope {
    actor_command(
        id,
        revision,
        "goblin-1",
        CombatCommand::Attack {
            attack: fixture::id(attack),
            target: fixture::id(target),
            ability_choice: None,
            two_handed: false,
            thrown: false,
            advantage_sources,
            disadvantage_sources,
        },
    )
}

/// Goblin-1 acts first, goblin-2 adjacent at 5 ft, empty 12x12 map.
fn started_battle() -> (
    CombatGateway<InMemoryCombatRepository, StaticControllerPolicy, fixture::SequentialEventIds>,
    u32,
) {
    started_battle_at(1)
}

fn started_battle_at(
    target_x: i32,
) -> (
    CombatGateway<InMemoryCombatRepository, StaticControllerPolicy, fixture::SequentialEventIds>,
    u32,
) {
    let mut gateway = gateway(fixture::setup_state());
    let (revision, _) = accepted(
        gateway
            .submit(fixture::command(
                "add-second",
                0,
                CombatCommand::AddParticipant {
                    participant: Box::new(fixture::participant_at("goblin-2", target_x, 0)),
                },
            ))
            .expect("add second"),
    );
    let mut revision = revision.get();
    let mut map = fixture::basic_map();
    map.grid.width_cells = map.grid.width_cells.max(target_x as u32 + 1);
    for (id, payload) in [
        ("set-map", CombatCommand::SetMap { map: Box::new(map) }),
        ("begin-initiative", CombatCommand::BeginInitiativeSetup {}),
    ] {
        revision = accepted(
            gateway
                .submit(fixture::command(id, revision, payload))
                .expect("step"),
        )
        .0
        .get();
    }
    for (name, faces) in [("goblin-1", vec![18]), ("goblin-2", vec![10])] {
        let (_, events) = accepted(
            gateway
                .submit(fixture::command(
                    &format!("roll-{name}"),
                    revision,
                    CombatCommand::RequestInitiativeRoll {
                        participants: vec![fixture::id(name)],
                    },
                ))
                .expect("initiative request"),
        );
        revision += 1;
        let request = pending_roll(&events);
        revision = accepted(
            gateway
                .submit(submit_faces(
                    &format!("submit-{name}"),
                    revision,
                    name,
                    &request,
                    vec![faces],
                ))
                .expect("initiative submit"),
        )
        .0
        .get();
    }
    revision = accepted(
        gateway
            .submit(fixture::command(
                "start",
                revision,
                CombatCommand::StartEncounter {},
            ))
            .expect("start encounter"),
    )
    .0
    .get();
    (gateway, revision)
}

fn submit_attack_roll(
    gateway: &mut CombatGateway<
        InMemoryCombatRepository,
        StaticControllerPolicy,
        fixture::SequentialEventIds,
    >,
    id: &str,
    revision: u32,
    submission: RollSubmission,
) -> (u32, Vec<CombatEvent>) {
    let (revision, events) = accepted(
        gateway
            .submit(actor_command(
                id,
                revision,
                "goblin-1",
                CombatCommand::SubmitRoll { submission },
            ))
            .expect("attack roll"),
    );
    (revision.get(), events)
}

#[test]
fn weapon_attack_hit_spends_action_and_applies_typed_damage_with_replay() {
    let initial = fixture::setup_state();
    let (mut gateway, mut revision) = started_battle();
    let encounter = fixture::id::<EncounterId>("encounter-1");

    let (_, events) = accepted(
        gateway
            .submit(attack_command(
                "attack-1",
                revision,
                "scimitar",
                "goblin-2",
                Vec::new(),
                Vec::new(),
            ))
            .expect("attack declaration"),
    );
    revision += 1;
    let declared = events
        .iter()
        .find_map(|event| match &event.payload {
            EventPayload::AttackDeclared {
                mode,
                bonus,
                target_ac,
                ammunition,
                ..
            } => Some((*mode, *bonus, *target_ac, ammunition.clone())),
            _ => None,
        })
        .expect("attack declared event");
    assert_eq!(declared, (AdvantageMode::Normal, 4, 15, None));
    let attack_roll = pending_roll(&events);
    assert_eq!(attack_roll.kind, RollKind::Attack);
    assert_eq!(attack_roll.groups.len(), 1);
    assert_eq!(attack_roll.groups[0].count, 1);
    assert_eq!(attack_roll.target_number, Some(15));

    let (next, events) = submit_attack_roll(
        &mut gateway,
        "attack-roll-1",
        revision,
        RollSubmission::ManualFaces {
            request: attack_roll.id.clone(),
            faces: vec![vec![12]],
            policy_override: false,
        },
    );
    revision = next;
    assert!(events.iter().any(|event| matches!(
        &event.payload,
        EventPayload::AttackHit {
            critical: false,
            ..
        }
    )));
    let damage_roll = pending_roll(&events);
    assert_eq!(damage_roll.kind, RollKind::Damage);
    assert_eq!(damage_roll.groups[0].count, 1);

    let (next, events) = submit_attack_roll(
        &mut gateway,
        "damage-roll-1",
        revision,
        RollSubmission::ManualFaces {
            request: damage_roll.id.clone(),
            faces: vec![vec![4]],
            policy_override: false,
        },
    );
    revision = next;
    let applied = events
        .iter()
        .find(|event| matches!(&event.payload, EventPayload::DamageApplied { .. }))
        .expect("damage applied event");
    let EventPayload::DamageApplied {
        components,
        temporary_absorbed,
        hit_points_lost,
        resulting_current,
        life_state,
        ..
    } = &applied.payload
    else {
        unreachable!()
    };
    assert_eq!(
        components,
        &vec![AppliedDamage {
            damage_type: DamageType::Slashing,
            raw_amount: 6,
            defense: AppliedDefense::None,
            final_amount: 6,
        }]
    );
    assert_eq!(*temporary_absorbed, 0);
    assert_eq!(*hit_points_lost, 6);
    assert_eq!(*resulting_current, 1);
    assert_eq!(*life_state, LifeState::Alive);
    assert!(events.iter().any(|event| matches!(
        &event.payload,
        EventPayload::AttackResolved {
            outcome: AttackOutcome::Hit,
            ..
        }
    )));

    let snapshot = gateway.snapshot(&encounter).expect("snapshot");
    let second = snapshot
        .participants
        .iter()
        .find(|participant| participant.id.as_str() == "goblin-2")
        .expect("second goblin");
    assert_eq!(second.hp.current(), 1);
    assert_eq!(second.life_state, LifeState::Alive);
    let first = snapshot
        .participants
        .iter()
        .find(|participant| participant.id.as_str() == "goblin-1")
        .expect("first goblin");
    assert_eq!(first.economy.actions_remaining, 0);
    assert!(
        snapshot.pending.is_empty(),
        "attack resolution leaves no pending window"
    );

    // The spent action cannot be spent twice; rejection does not mutate.
    let current = rejected(
        gateway
            .submit(attack_command(
                "attack-again",
                revision,
                "scimitar",
                "goblin-2",
                Vec::new(),
                Vec::new(),
            ))
            .expect("second attack"),
        RejectionCode::InsufficientResource,
    );
    assert_eq!(current.get(), revision);
    let after = gateway
        .snapshot(&encounter)
        .expect("snapshot after rejection");
    assert_eq!(after.canonical_hash, snapshot.canonical_hash);

    // Replay of the recorded event batch reproduces the exact state hash.
    let record = gateway
        .repository()
        .record(&encounter)
        .expect("encounter record");
    let mut replayed = initial;
    for event in &record.events {
        encounter_forge_combat_engine::reduce(&mut replayed, event.clone()).expect("replay");
    }
    assert_eq!(
        replayed.canonical_hash().expect("replayed hash"),
        snapshot.canonical_hash
    );
}

#[test]
fn two_instances_from_one_template_are_independent() {
    let (mut gateway, mut revision) = started_battle();
    let encounter = fixture::id::<EncounterId>("encounter-1");
    let (_, events) = accepted(
        gateway
            .submit(attack_command(
                "attack-1",
                revision,
                "scimitar",
                "goblin-2",
                Vec::new(),
                Vec::new(),
            ))
            .expect("attack"),
    );
    revision += 1;
    let attack_roll = pending_roll(&events);
    let (next, events) = submit_attack_roll(
        &mut gateway,
        "attack-roll",
        revision,
        RollSubmission::ManualFaces {
            request: attack_roll.id,
            faces: vec![vec![15]],
            policy_override: false,
        },
    );
    revision = next;
    let damage_roll = pending_roll(&events);
    accepted(
        gateway
            .submit(submit_faces(
                "damage-roll",
                revision,
                "goblin-1",
                &damage_roll,
                vec![vec![6]],
            ))
            .expect("damage"),
    );

    let snapshot = gateway.snapshot(&encounter).expect("snapshot");
    let first = snapshot
        .participants
        .iter()
        .find(|participant| participant.id.as_str() == "goblin-1")
        .expect("first goblin");
    let second = snapshot
        .participants
        .iter()
        .find(|participant| participant.id.as_str() == "goblin-2")
        .expect("second goblin");
    assert_eq!(second.hp.current(), 0, "damage applies to the target only");
    assert_eq!(second.life_state, LifeState::Dying);
    assert_eq!(first.hp.current(), 7, "the other instance keeps its HP");
    assert_eq!(
        first.resources.get(&fixture::id::<ResourceId>("recharge")),
        second.resources.get(&fixture::id::<ResourceId>("recharge")),
        "the other instance keeps its resources"
    );
    assert_eq!(
        snapshot.definitions,
        vec![fixture::definition()],
        "the shared template is not mutated by instance damage"
    );
}

#[test]
fn advantage_and_disadvantage_sources_cancel_and_naturals_apply_only_to_attacks() {
    let (mut gateway, mut revision) = started_battle();

    // One advantage source and two disadvantage sources cancel: a single d20.
    let (_, events) = accepted(
        gateway
            .submit(attack_command(
                "attack-adv",
                revision,
                "scimitar",
                "goblin-2",
                vec!["bless".to_owned()],
                vec!["prone".to_owned(), "poisoned".to_owned()],
            ))
            .expect("attack with canceling sources"),
    );
    revision += 1;
    let roll = pending_roll(&events);
    assert_eq!(roll.advantage, AdvantageMode::Normal);
    assert_eq!(roll.groups[0].count, 1, "no 3d20 stacking");

    // Manual total with a natural 1 is an automatic miss even above the AC.
    let (next, events) = submit_attack_roll(
        &mut gateway,
        "submit-nat-1",
        revision,
        RollSubmission::ManualTotal {
            request: roll.id.clone(),
            total: 30,
            natural_face: Some(1),
            confirmed_outcome: None,
            policy_override: false,
        },
    );
    revision = next;
    assert!(events.iter().any(|event| matches!(
        &event.payload,
        EventPayload::AttackResolved {
            outcome: AttackOutcome::Miss,
            ..
        }
    )));
    assert!(
        !events
            .iter()
            .any(|event| matches!(&event.payload, EventPayload::AttackHit { .. })),
        "natural 1 never hits"
    );

    // Fresh turn for two more attacks.
    for (id, actor) in [("end-1", "goblin-1"), ("end-2", "goblin-2")] {
        revision = accepted(
            gateway
                .submit(actor_command(
                    id,
                    revision,
                    actor,
                    CombatCommand::EndTurn {},
                ))
                .expect("end turn"),
        )
        .0
        .get();
    }

    // Two disadvantage sources produce 2d20 keep-lowest; the miss spends the
    // attack without requesting damage.
    let (_, events) = accepted(
        gateway
            .submit(attack_command(
                "attack-dis",
                revision,
                "scimitar",
                "goblin-2",
                Vec::new(),
                vec!["a".to_owned(), "b".to_owned()],
            ))
            .expect("disadvantaged attack"),
    );
    revision += 1;
    let roll = pending_roll(&events);
    assert_eq!(roll.advantage, AdvantageMode::Disadvantage);
    assert_eq!(roll.groups[0].count, 2);
    let (next, events) = submit_attack_roll(
        &mut gateway,
        "submit-dis",
        revision,
        RollSubmission::ManualFaces {
            request: roll.id.clone(),
            faces: vec![vec![18, 4]],
            policy_override: false,
        },
    );
    revision = next;
    assert!(events.iter().any(|event| matches!(
        &event.payload,
        EventPayload::AttackResolved {
            outcome: AttackOutcome::Miss,
            ..
        }
    )));
    assert!(
        events
            .iter()
            .all(|event| !matches!(&event.payload, EventPayload::RollRequested { .. }))
    );

    for (id, actor) in [("end-3", "goblin-1"), ("end-4", "goblin-2")] {
        revision = accepted(
            gateway
                .submit(actor_command(
                    id,
                    revision,
                    actor,
                    CombatCommand::EndTurn {},
                ))
                .expect("end turn"),
        )
        .0
        .get();
    }

    // Natural 20 is a critical hit even below the AC; a save natural 1 is not
    // an automatic failure (spec §7.2).
    let (_, events) = accepted(
        gateway
            .submit(attack_command(
                "attack-crit",
                revision,
                "scimitar",
                "goblin-2",
                Vec::new(),
                Vec::new(),
            ))
            .expect("critical attack"),
    );
    revision += 1;
    let roll = pending_roll(&events);
    let (next, events) = submit_attack_roll(
        &mut gateway,
        "submit-crit",
        revision,
        RollSubmission::ManualTotal {
            request: roll.id.clone(),
            total: 5,
            natural_face: Some(20),
            confirmed_outcome: None,
            policy_override: false,
        },
    );
    revision = next;
    assert!(events.iter().any(|event| matches!(
        &event.payload,
        EventPayload::AttackHit { critical: true, .. }
    )));
    let damage_roll = pending_roll(&events);
    assert_eq!(
        damage_roll.groups[0].count, 2,
        "critical hit doubles the damage dice"
    );
    revision = accepted(
        gateway
            .submit(submit_faces(
                "submit-crit-damage",
                revision,
                "goblin-1",
                &damage_roll,
                vec![vec![1, 1]],
            ))
            .expect("critical damage"),
    )
    .0
    .get();

    let (_, events) = accepted(
        gateway
            .submit(actor_command(
                "save-request",
                revision,
                "goblin-1",
                CombatCommand::RequestRoll {
                    roll: RollRequestInput {
                        participant_id: fixture::id("goblin-1"),
                        kind: RollKind::Save,
                        groups: vec![DiceGroup {
                            sides: 20,
                            count: 1,
                            label: None,
                        }],
                        modifiers: vec![RollModifier {
                            value: 10,
                            source: None,
                            label: "fixture".to_owned(),
                        }],
                        advantage: AdvantageMode::Normal,
                        requires_natural_face: false,
                        target_number: Some(10),
                    },
                },
            ))
            .expect("save request"),
    );
    revision += 1;
    let save_roll = pending_roll(&events);
    let (_, events) = accepted(
        gateway
            .submit(submit_faces(
                "save-submit",
                revision,
                "goblin-1",
                &save_roll,
                vec![vec![1]],
            ))
            .expect("save submit"),
    );
    let recorded = events
        .iter()
        .find_map(|event| match &event.payload {
            EventPayload::RollResolved { roll } => Some(roll),
            _ => None,
        })
        .expect("save roll resolved");
    assert_eq!(recorded.outcome.success, Some(true));
    assert!(
        !recorded.outcome.critical,
        "saves have no natural-20 critical"
    );
}

#[test]
fn typed_damage_applies_resistance_and_temporary_hit_points_first() {
    let pyro_definition = {
        let mut definition = fixture::definition();
        definition.id = fixture::id("fixture-pyro");
        definition.attacks = vec![AttackProfile {
            id: fixture::id("flame-tongue"),
            name: LocalizedText::bilingual("Flame tongue", "Огненный клинок"),
            kind: AttackKind::MeleeWeapon,
            reach_feet: 5,
            normal_range_feet: None,
            long_range_feet: None,
            bonus: AttackBonusModel::Fixed { value: 4 },
            damage: vec![
                DamageComponent {
                    dice: vec![DamageDice { sides: 6, count: 1 }],
                    flat_bonus: 2,
                    damage_type: DamageType::Slashing,
                    magical: false,
                },
                DamageComponent {
                    dice: vec![DamageDice { sides: 6, count: 1 }],
                    flat_bonus: 0,
                    damage_type: DamageType::Fire,
                    magical: false,
                },
            ],
            properties: std::collections::BTreeSet::new(),
            versatile_damage: None,
            ammunition_resource: None,
            support: SupportStatus::Automated,
        }];
        definition
    };
    let elemental_definition = {
        let mut definition = fixture::definition();
        definition.id = fixture::id("fixture-elemental");
        definition.combat_stats.hit_points.base_maximum = 20;
        definition.defenses.resistances = vec![DamageDefense {
            damage_type: DamageType::Fire,
            conditions: Vec::new(),
        }];
        definition
    };
    let pyro = {
        let mut participant = fixture::participant_at("pyro", 0, 0);
        participant.definition = pyro_definition.versioned_ref();
        participant.hp = HitPointState::new(20);
        participant
    };
    let elemental = {
        let mut participant = fixture::participant_at("elemental", 1, 0);
        participant.definition = elemental_definition.versioned_ref();
        participant.hp = HitPointState::new(20);
        participant.hp.set_temporary(6);
        participant
    };
    let state = EncounterState::new(
        fixture::id("encounter-1"),
        ruleset_5e_2014().expect("ruleset"),
    )
    .with_definition(pyro_definition)
    .expect("pyro definition")
    .with_definition(elemental_definition)
    .expect("elemental definition")
    .with_participant(pyro)
    .expect("pyro")
    .with_participant(elemental)
    .expect("elemental");
    let mut gateway = gateway(state);
    let encounter = fixture::id::<EncounterId>("encounter-1");

    let mut revision = 0;
    for (id, payload) in [
        (
            "set-map",
            CombatCommand::SetMap {
                map: Box::new(fixture::basic_map()),
            },
        ),
        ("begin-initiative", CombatCommand::BeginInitiativeSetup {}),
    ] {
        revision = accepted(
            gateway
                .submit(fixture::command(id, revision, payload))
                .expect("step"),
        )
        .0
        .get();
    }
    for (name, faces) in [("pyro", vec![18]), ("elemental", vec![10])] {
        let (_, events) = accepted(
            gateway
                .submit(fixture::command(
                    &format!("roll-{name}"),
                    revision,
                    CombatCommand::RequestInitiativeRoll {
                        participants: vec![fixture::id(name)],
                    },
                ))
                .expect("initiative request"),
        );
        revision += 1;
        let request = pending_roll(&events);
        revision = accepted(
            gateway
                .submit(submit_faces(
                    &format!("submit-{name}"),
                    revision,
                    name,
                    &request,
                    vec![faces],
                ))
                .expect("initiative submit"),
        )
        .0
        .get();
    }
    revision = accepted(
        gateway
            .submit(fixture::command(
                "start",
                revision,
                CombatCommand::StartEncounter {},
            ))
            .expect("start"),
    )
    .0
    .get();

    let (_, events) = accepted(
        gateway
            .submit(actor_command(
                "attack-1",
                revision,
                "pyro",
                CombatCommand::Attack {
                    attack: fixture::id("flame-tongue"),
                    target: fixture::id("elemental"),
                    ability_choice: None,
                    two_handed: false,
                    thrown: false,
                    advantage_sources: Vec::new(),
                    disadvantage_sources: Vec::new(),
                },
            ))
            .expect("attack"),
    );
    revision += 1;
    let attack_roll = pending_roll(&events);
    let (next, events) = accepted(
        gateway
            .submit(actor_command(
                "attack-roll",
                revision,
                "pyro",
                CombatCommand::SubmitRoll {
                    submission: RollSubmission::ManualFaces {
                        request: attack_roll.id,
                        faces: vec![vec![12]],
                        policy_override: false,
                    },
                },
            ))
            .expect("attack roll"),
    );
    revision = next.get();
    let damage_roll = pending_roll(&events);
    assert_eq!(damage_roll.groups.len(), 2, "one group per damage type");
    let (_, events) = accepted(
        gateway
            .submit(submit_faces(
                "damage-roll",
                revision,
                "pyro",
                &damage_roll,
                vec![vec![3], vec![5]],
            ))
            .expect("damage roll"),
    );
    let applied = events
        .iter()
        .find(|event| matches!(&event.payload, EventPayload::DamageApplied { .. }))
        .expect("damage applied");
    let EventPayload::DamageApplied {
        components,
        temporary_absorbed,
        hit_points_lost,
        resulting_temporary,
        resulting_current,
        life_state,
        ..
    } = &applied.payload
    else {
        unreachable!()
    };
    assert_eq!(
        components,
        &vec![
            AppliedDamage {
                damage_type: DamageType::Slashing,
                raw_amount: 5,
                defense: AppliedDefense::None,
                final_amount: 5,
            },
            AppliedDamage {
                damage_type: DamageType::Fire,
                raw_amount: 5,
                defense: AppliedDefense::Resistance,
                final_amount: 2,
            },
        ],
        "resistance halves only the fire component, rounding down"
    );
    assert_eq!(*temporary_absorbed, 6, "temporary HP absorb first");
    assert_eq!(*hit_points_lost, 1);
    assert_eq!(*resulting_temporary, 0);
    assert_eq!(*resulting_current, 19);
    assert_eq!(*life_state, LifeState::Alive);
    let snapshot = gateway.snapshot(&encounter).expect("snapshot");
    let elemental = snapshot
        .participants
        .iter()
        .find(|participant| participant.id.as_str() == "elemental")
        .expect("elemental");
    assert_eq!(elemental.hp.current(), 19);
    assert_eq!(elemental.hp.temporary(), 0);
}

#[test]
fn attack_rejections_do_not_mutate_state() {
    let (mut gateway, revision) = started_battle();
    let encounter = fixture::id::<EncounterId>("encounter-1");
    let before = gateway.snapshot(&encounter).expect("snapshot");

    // Wrong actor, self target, unknown attack and an invalid finesse choice
    // are all rejected without mutating the state.
    let current = rejected(
        gateway
            .submit(actor_command(
                "wrong-turn",
                revision,
                "goblin-2",
                CombatCommand::Attack {
                    attack: fixture::id("scimitar"),
                    target: fixture::id("goblin-1"),
                    ability_choice: None,
                    two_handed: false,
                    thrown: false,
                    advantage_sources: Vec::new(),
                    disadvantage_sources: Vec::new(),
                },
            ))
            .expect("wrong turn attack"),
        RejectionCode::NotYourTurn,
    );
    assert_eq!(current.get(), revision);

    let current = rejected(
        gateway
            .submit(attack_command(
                "self-target",
                revision,
                "scimitar",
                "goblin-1",
                Vec::new(),
                Vec::new(),
            ))
            .expect("self attack"),
        RejectionCode::InvalidTarget,
    );
    assert_eq!(current.get(), revision);

    let current = rejected(
        gateway
            .submit(attack_command(
                "unknown-attack",
                revision,
                "halberd",
                "goblin-2",
                Vec::new(),
                Vec::new(),
            ))
            .expect("unknown attack"),
        RejectionCode::InvalidAttack,
    );
    assert_eq!(current.get(), revision);

    let mut finesse_attack = attack_command(
        "finesse-invalid",
        revision,
        "shortbow",
        "goblin-2",
        Vec::new(),
        Vec::new(),
    );
    if let CombatCommand::Attack { ability_choice, .. } = &mut finesse_attack.payload {
        *ability_choice = Some(Ability::Strength);
    }
    let current = rejected(
        gateway
            .submit(finesse_attack)
            .expect("invalid ability choice"),
        RejectionCode::InvalidAttack,
    );
    assert_eq!(current.get(), revision);

    let after = gateway
        .snapshot(&encounter)
        .expect("snapshot after rejections");
    assert_eq!(after.canonical_hash, before.canonical_hash);
}

#[test]
fn ranged_critical_spends_ammunition_and_drops_target_to_dying() {
    let (mut gateway, mut revision) = started_battle();
    let encounter = fixture::id::<EncounterId>("encounter-1");
    let (_, events) = accepted(
        gateway
            .submit(attack_command(
                "attack-bow",
                revision,
                "shortbow",
                "goblin-2",
                Vec::new(),
                Vec::new(),
            ))
            .expect("bow attack"),
    );
    revision += 1;
    let declared = events
        .iter()
        .find_map(|event| match &event.payload {
            EventPayload::AttackDeclared { ammunition, .. } => Some(ammunition.clone()),
            _ => None,
        })
        .expect("attack declared");
    assert_eq!(declared, Some(fixture::id::<ResourceId>("arrows")));
    let roll = pending_roll(&events);
    let (next, events) = submit_attack_roll(
        &mut gateway,
        "attack-roll",
        revision,
        RollSubmission::ManualTotal {
            request: roll.id.clone(),
            total: 8,
            natural_face: Some(20),
            confirmed_outcome: None,
            policy_override: false,
        },
    );
    revision = next;
    let damage_roll = pending_roll(&events);
    assert_eq!(damage_roll.groups[0].count, 2, "critical doubles the d6");
    let (_, events) = accepted(
        gateway
            .submit(submit_faces(
                "damage-roll",
                revision,
                "goblin-1",
                &damage_roll,
                vec![vec![3, 3]],
            ))
            .expect("damage roll"),
    );
    assert!(events.iter().any(|event| matches!(
        &event.payload,
        EventPayload::DamageApplied {
            resulting_current: 0,
            life_state: LifeState::Dying,
            ..
        }
    )));
    assert!(events.iter().any(|event| matches!(
        &event.payload,
        EventPayload::AttackResolved {
            outcome: AttackOutcome::CriticalHit,
            ..
        }
    )));
    let snapshot = gateway.snapshot(&encounter).expect("snapshot");
    let first = snapshot
        .participants
        .iter()
        .find(|participant| participant.id.as_str() == "goblin-1")
        .expect("first goblin");
    assert_eq!(
        first
            .resources
            .get(&fixture::id::<ResourceId>("arrows"))
            .expect("arrows")
            .current(),
        19,
        "one piece of ammunition is spent per ranged attack"
    );
    let second = snapshot
        .participants
        .iter()
        .find(|participant| participant.id.as_str() == "goblin-2")
        .expect("second goblin");
    assert_eq!(second.life_state, LifeState::Dying);
}

#[test]
fn target_and_action_queries_expose_weapon_attacks() {
    let (gateway, revision) = started_battle();
    let encounter = fixture::id::<EncounterId>("encounter-1");
    let targets = gateway
        .valid_targets(&TargetQuery {
            encounter_id: encounter.clone(),
            expected_revision: Revision::new(revision),
            actor: fixture::id("goblin-1"),
            action: fixture::id("scimitar"),
        })
        .expect("targets");
    assert_eq!(targets.status, ActionAvailability::Available);
    assert_eq!(
        targets.targets,
        vec![fixture::id::<ParticipantId>("goblin-2")]
    );

    let ruling = gateway
        .valid_targets(&TargetQuery {
            encounter_id: encounter.clone(),
            expected_revision: Revision::new(revision),
            actor: fixture::id("goblin-1"),
            action: fixture::id("fireball"),
        })
        .expect("unknown action targets");
    assert_eq!(ruling.status, ActionAvailability::RequiresRuling);

    let actions = gateway
        .legal_actions(&ActionQuery {
            encounter_id: encounter,
            expected_revision: Revision::new(revision),
            actor: Some(fixture::id("goblin-1")),
            source: CommandSource::Test {
                controller_id: fixture::id("test-controller"),
            },
        })
        .expect("legal actions");
    let attack = actions
        .actions
        .iter()
        .find(|option| option.command == ActionCommandKind::Attack)
        .expect("attack option");
    assert_eq!(attack.status, ActionAvailability::RequiresSelection);
}

#[test]
fn long_range_disadvantage_composes_with_all_declared_sources() {
    for (target_x, advantages, disadvantages, expected) in [
        (16, 0, 0, AdvantageMode::Normal),
        (16, 1, 0, AdvantageMode::Advantage),
        (16, 1, 1, AdvantageMode::Normal),
        (17, 0, 0, AdvantageMode::Disadvantage),
        (17, 0, 2, AdvantageMode::Disadvantage),
        (17, 1, 0, AdvantageMode::Normal),
        (17, 1, 1, AdvantageMode::Normal),
        (17, 2, 2, AdvantageMode::Normal),
        (64, 1, 1, AdvantageMode::Normal),
    ] {
        let (mut gateway, revision) = started_battle_at(target_x);
        let (_, events) = accepted(
            gateway
                .submit(attack_command(
                    "range-attack",
                    revision,
                    "shortbow",
                    "goblin-2",
                    (0..advantages).map(|i| format!("advantage-{i}")).collect(),
                    (0..disadvantages)
                        .map(|i| format!("disadvantage-{i}"))
                        .collect(),
                ))
                .expect("range attack"),
        );
        let roll = pending_roll(&events);
        assert_eq!(roll.advantage, expected);
        assert_eq!(
            roll.groups[0].count,
            if expected == AdvantageMode::Normal {
                1
            } else {
                2
            }
        );
        assert!(events.iter().any(|event| matches!(
            &event.payload,
            EventPayload::AttackDeclared { mode, .. } if *mode == expected
        )));
    }
    let (mut gateway, revision) = started_battle_at(65);
    assert_eq!(
        rejected(
            gateway
                .submit(attack_command(
                    "out-of-range",
                    revision,
                    "shortbow",
                    "goblin-2",
                    vec!["advantage".to_owned()],
                    Vec::new(),
                ))
                .expect("out-of-range attack"),
            RejectionCode::OutOfRange,
        )
        .get(),
        revision
    );
}

#[test]
fn finesse_rejects_non_weapon_ability_choices_without_mutation() {
    let (mut gateway, revision) = started_battle();
    let encounter = fixture::id::<EncounterId>("encounter-1");
    let before = gateway.snapshot(&encounter).expect("snapshot");
    for (index, ability) in [
        Ability::Constitution,
        Ability::Intelligence,
        Ability::Wisdom,
        Ability::Charisma,
    ]
    .into_iter()
    .enumerate()
    {
        let mut command = attack_command(
            &format!("invalid-finesse-{index}"),
            revision,
            "scimitar",
            "goblin-2",
            Vec::new(),
            Vec::new(),
        );
        if let CombatCommand::Attack { ability_choice, .. } = &mut command.payload {
            *ability_choice = Some(ability);
        }
        assert_eq!(
            rejected(
                gateway.submit(command).expect("invalid finesse choice"),
                RejectionCode::InvalidAttack,
            )
            .get(),
            revision
        );
        assert_eq!(
            gateway
                .snapshot(&encounter)
                .expect("snapshot")
                .canonical_hash,
            before.canonical_hash
        );
    }
}

#[test]
fn finesse_choices_preserve_fixed_and_explicit_derived_attack_models() {
    use encounter_forge_combat_engine::attack::{AttackInput, check_attack};

    let mut definition = fixture::definition();
    definition.abilities.intelligence = 18;
    let mut derived = definition.attacks[0].clone();
    derived.id = fixture::id("derived-finesse");
    derived.bonus = AttackBonusModel::Derived {
        ability: Some(Ability::Intelligence),
        proficient: true,
        additional_bonus: 1,
    };
    let mut non_finesse = derived.clone();
    non_finesse.id = fixture::id("derived-non-finesse");
    non_finesse.properties.remove(&WeaponProperty::Finesse);
    definition.attacks.extend([derived, non_finesse]);
    let mut attacker = fixture::participant_at("goblin-1", 0, 0);
    attacker.economy.actions_remaining = 1;
    let state = EncounterState::new(fixture::id("encounter-1"), definition.ruleset.clone())
        .with_definition(definition)
        .expect("definition")
        .with_participant(attacker)
        .expect("attacker")
        .with_participant(fixture::participant_at("goblin-2", 1, 0))
        .expect("target");
    for (attack, ability_choice, expected_bonus) in [
        ("scimitar", None, 4),
        ("scimitar", Some(Ability::Strength), 4),
        ("scimitar", Some(Ability::Dexterity), 4),
        ("derived-finesse", None, 7),
        ("derived-non-finesse", None, 7),
        ("derived-finesse", Some(Ability::Strength), 2),
        ("derived-finesse", Some(Ability::Dexterity), 5),
    ] {
        let legality = check_attack(
            &state,
            &fixture::id("goblin-1"),
            &AttackInput {
                attack: fixture::id(attack),
                target: fixture::id("goblin-2"),
                ability_choice,
                two_handed: false,
                thrown: false,
                advantage_sources: Vec::new(),
                disadvantage_sources: Vec::new(),
            },
        )
        .expect("legal attack");
        assert_eq!(legality.bonus, expected_bonus);
    }
}

#[test]
fn attack_preview_is_read_only_and_matches_the_committed_request() {
    let (mut gateway, revision) = started_battle();
    let encounter = fixture::id::<EncounterId>("encounter-1");
    let command = attack_command(
        "preview-attack",
        revision,
        "shortbow",
        "goblin-2",
        vec!["test-advantage".to_owned()],
        Vec::new(),
    );
    let before = gateway.snapshot(&encounter).expect("snapshot");
    let journal = gateway.events(&encounter).expect("events");
    let preview = gateway.preview_attack(&command).expect("preview");
    assert_eq!(
        preview.roll_request.as_ref().expect("attack roll").groups[0].count,
        2
    );
    assert_eq!(
        gateway.preview_attack(&command).expect("repeat preview"),
        preview
    );
    assert_eq!(gateway.snapshot(&encounter).expect("snapshot"), before);
    assert_eq!(gateway.events(&encounter).expect("events"), journal);
    let context = gateway
        .repository()
        .load_command_context(&encounter, &command.command_id)
        .expect("context")
        .expect("encounter");
    assert!(context.receipt.is_none());

    let mut stale = command.clone();
    stale.expected_revision = Revision::ZERO;
    assert_eq!(
        gateway.preview_attack(&stale),
        Err(QueryError::RevisionConflict {
            current_revision: Revision::new(revision),
        })
    );
    let mut unauthorized = command.clone();
    unauthorized.source = CommandSource::Human {
        controller_id: fixture::id("unknown-controller"),
    };
    assert_eq!(
        gateway.preview_attack(&unauthorized),
        Err(QueryError::Unauthorized)
    );
    let mut non_attack = command.clone();
    non_attack.payload = CombatCommand::EndTurn {};
    assert_eq!(
        gateway.preview_attack(&non_attack),
        Err(QueryError::InvalidState)
    );
    assert_eq!(gateway.snapshot(&encounter).expect("snapshot"), before);
    assert_eq!(gateway.events(&encounter).expect("events"), journal);

    let (_, events) = accepted(gateway.submit(command).expect("submit attack"));
    assert_eq!(
        pending_roll(&events),
        preview.roll_request.expect("preview roll")
    );
    let after = gateway.snapshot(&encounter).expect("snapshot");
    let before_actor = before
        .participants
        .iter()
        .find(|p| p.id.as_str() == "goblin-1")
        .unwrap();
    let after_actor = after
        .participants
        .iter()
        .find(|p| p.id.as_str() == "goblin-1")
        .unwrap();
    assert_eq!(
        after_actor.economy.actions_remaining + 1,
        before_actor.economy.actions_remaining
    );
    assert_eq!(
        after_actor.resources[&fixture::id::<ResourceId>("arrows")].current() + 1,
        before_actor.resources[&fixture::id::<ResourceId>("arrows")].current()
    );
}

#[test]
fn dice_test_profile_uses_existing_multi_group_and_critical_rules() {
    let definition = encounter_forge_application::demo::demo_multi_dice_hero();
    definition.validate().expect("valid demo definition");
    let profile = &definition.attacks[0];
    let (groups, modifiers) = attack::damage_groups(profile, false, false).expect("normal damage");
    assert_eq!(
        groups
            .iter()
            .map(|g| (g.sides, g.count))
            .collect::<Vec<_>>(),
        vec![(6, 2), (4, 1)]
    );
    let (critical, critical_modifiers) =
        attack::damage_groups(profile, false, true).expect("critical damage");
    assert_eq!(
        critical
            .iter()
            .map(|g| (g.sides, g.count))
            .collect::<Vec<_>>(),
        vec![(6, 4), (4, 2)]
    );
    assert_eq!(
        modifiers.iter().map(|m| m.value).collect::<Vec<_>>(),
        vec![2, 0]
    );
    assert_eq!(critical_modifiers, modifiers);
}
