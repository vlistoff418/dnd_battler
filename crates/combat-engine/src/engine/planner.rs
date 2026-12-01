use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use encounter_forge_domain::{
    ActionId, CheckModifierModel, DomainError, GridPosition, HandlerVersion, LocalizedText,
    ProficiencyLevel, RuleId,
};

use super::*;

pub(super) fn plan(
    current: &EncounterState,
    command: &CommandEnvelope,
    dice: &mut dyn DiceProvider,
) -> Result<Vec<EventPayload>, CommandRejection> {
    match &command.payload {
        CombatCommand::AddParticipant { participant } => add_participant(current, participant),
        CombatCommand::SetMap { map } => set_map(current, map),
        CombatCommand::PlaceParticipant {
            participant,
            position,
        } => place_participant(current, participant, *position),
        CombatCommand::BeginInitiativeSetup {} => begin_initiative_setup(current),
        CombatCommand::SetSurprised {
            participant,
            surprised,
        } => set_surprised(current, participant, *surprised),
        CombatCommand::RequestInitiativeRoll { participants } => {
            request_initiative_roll(current, command, participants)
        }
        CombatCommand::StartEncounter {} => start_encounter(current, command),
        CombatCommand::RequestRoll { roll } => request_roll(current, command, roll),
        CombatCommand::SubmitRoll { submission } => submit_roll(current, command, submission, dice),
        CombatCommand::Move { path, mode } => move_participant(current, command, path, *mode),
        CombatCommand::Dash {} => dash(current, command),
        CombatCommand::Attack {
            attack,
            target,
            ability_choice,
            two_handed,
            thrown,
            advantage_sources,
            disadvantage_sources,
        } => attack_command(
            current,
            command,
            attack::AttackInput {
                attack: attack.clone(),
                target: target.clone(),
                ability_choice: *ability_choice,
                two_handed: *two_handed,
                thrown: *thrown,
                advantage_sources: advantage_sources.clone(),
                disadvantage_sources: disadvantage_sources.clone(),
            },
        ),
        CombatCommand::EndTurn {} => end_turn(current, command),
        CombatCommand::SpendReaction { participant } => {
            spend_reaction(current, command, participant)
        }
        CombatCommand::Pause {} => pause(current),
        CombatCommand::Resume {} => resume(current),
        CombatCommand::Finish {} => finish(current),
        CombatCommand::ResolveDecision { decision, choice } => {
            resolve_decision(current, command, decision, choice)
        }
        CombatCommand::ApplyRuling { ruling } => apply_ruling(current, ruling),
    }
}

fn add_participant(
    current: &EncounterState,
    participant: &EncounterParticipant,
) -> Result<Vec<EventPayload>, CommandRejection> {
    if current.phase != ScenePhase::Setup {
        return Err(rej(
            RejectionCode::InvalidPhase,
            "participants can only be added during Setup",
        ));
    }
    if current.participants.contains_key(&participant.id) {
        return Err(rej(
            RejectionCode::DuplicateParticipant,
            "participant ID already exists",
        ));
    }
    participant
        .validate()
        .map_err(|_| rej(RejectionCode::InvalidParticipant, "invalid participant"))?;
    let definition = current
        .definitions
        .get(&participant.definition.id)
        .and_then(|versions| versions.get(&participant.definition.revision))
        .ok_or_else(|| {
            rej(
                RejectionCode::UnknownDefinition,
                "participant definition revision is not pinned",
            )
        })?;
    if participant.definition != definition.versioned_ref() {
        return Err(rej(
            RejectionCode::UnknownDefinition,
            "participant definition reference does not match",
        ));
    }
    if let (Some(map), Some(position)) = (current.map(), participant.position) {
        movement::validate_placement(
            map,
            &current.participants,
            &participant.id,
            position,
            participant.footprint,
        )
        .map_err(placement_rejection)?;
    }
    Ok(vec![EventPayload::ParticipantAdded {
        participant: Box::new(participant.clone()),
    }])
}

fn set_map(
    current: &EncounterState,
    map: &encounter_forge_domain::MapDefinition,
) -> Result<Vec<EventPayload>, CommandRejection> {
    if current.phase != ScenePhase::Setup {
        return Err(rej(
            RejectionCode::InvalidPhase,
            "the map can only be set during Setup",
        ));
    }
    map.validate()
        .map_err(|_| rej(RejectionCode::InvalidMap, "invalid map definition"))?;
    movement::validate_placed_positions(map, &current.participants).map_err(placement_rejection)?;
    Ok(vec![EventPayload::MapSet {
        map: Box::new(map.clone()),
    }])
}

fn place_participant(
    current: &EncounterState,
    participant: &ParticipantId,
    position: GridPosition,
) -> Result<Vec<EventPayload>, CommandRejection> {
    if current.phase != ScenePhase::Setup {
        return Err(rej(
            RejectionCode::InvalidPhase,
            "tokens can only be placed during Setup",
        ));
    }
    let target = current
        .participants
        .get(participant)
        .ok_or_else(|| rej(RejectionCode::UnknownActor, "unknown participant"))?;
    if let Some(map) = current.map() {
        movement::validate_placement(
            map,
            &current.participants,
            participant,
            position,
            target.footprint,
        )
        .map_err(placement_rejection)?;
    }
    Ok(vec![EventPayload::ParticipantPlaced {
        participant: participant.clone(),
        position,
    }])
}

fn move_participant(
    current: &EncounterState,
    command: &CommandEnvelope,
    path: &[GridPosition],
    mode: MovementMode,
) -> Result<Vec<EventPayload>, CommandRejection> {
    if !matches!(
        current.phase,
        ScenePhase::Active {
            resolution: ResolutionState::AwaitCommand
        }
    ) {
        return Err(rej(
            RejectionCode::InvalidPhase,
            "movement requires an active turn without pending windows",
        ));
    }
    let turn = current
        .active_turn
        .clone()
        .ok_or_else(|| rej(RejectionCode::InvalidPhase, "no active turn"))?;
    let actor = command
        .actor
        .as_ref()
        .ok_or_else(|| rej(RejectionCode::UnknownActor, "movement requires an actor"))?;
    if *actor != turn.participant {
        return Err(rej(
            RejectionCode::NotYourTurn,
            "only the active participant can move voluntarily",
        ));
    }
    let legality = movement::check_move(current, actor, mode, path).map_err(move_rejection)?;
    Ok(vec![EventPayload::MovementCompleted {
        participant: actor.clone(),
        mode,
        from: legality.start,
        path: path.to_vec(),
        feet_spent: legality.path.total_ft,
    }])
}

fn dash(
    current: &EncounterState,
    command: &CommandEnvelope,
) -> Result<Vec<EventPayload>, CommandRejection> {
    if !matches!(
        current.phase,
        ScenePhase::Active {
            resolution: ResolutionState::AwaitCommand
        }
    ) {
        return Err(rej(
            RejectionCode::InvalidPhase,
            "dash requires an active turn without pending windows",
        ));
    }
    let turn = current
        .active_turn
        .clone()
        .ok_or_else(|| rej(RejectionCode::InvalidPhase, "no active turn"))?;
    let actor = command
        .actor
        .as_ref()
        .ok_or_else(|| rej(RejectionCode::UnknownActor, "dash requires an actor"))?;
    if *actor != turn.participant {
        return Err(rej(
            RejectionCode::NotYourTurn,
            "only the active participant can dash",
        ));
    }
    let participant = current
        .participants
        .get(actor)
        .ok_or_else(|| rej(RejectionCode::UnknownActor, "unknown participant"))?;
    if participant.economy.actions_remaining == 0 {
        return Err(rej(
            RejectionCode::InsufficientResource,
            "dash requires an available action",
        ));
    }
    let added_feet = movement::dash_speed(current, actor).ok_or_else(|| {
        rej(
            RejectionCode::UnknownDefinition,
            "missing participant definition",
        )
    })?;
    Ok(vec![EventPayload::Dashed {
        participant: actor.clone(),
        added_feet,
    }])
}

fn attack_command(
    current: &EncounterState,
    command: &CommandEnvelope,
    input: attack::AttackInput,
) -> Result<Vec<EventPayload>, CommandRejection> {
    if !matches!(
        current.phase,
        ScenePhase::Active {
            resolution: ResolutionState::AwaitCommand
        }
    ) {
        return Err(rej(
            RejectionCode::InvalidPhase,
            "attacks require an active turn without pending windows",
        ));
    }
    let turn = current
        .active_turn
        .clone()
        .ok_or_else(|| rej(RejectionCode::InvalidPhase, "no active turn"))?;
    let actor = command
        .actor
        .as_ref()
        .ok_or_else(|| rej(RejectionCode::UnknownActor, "attack requires an actor"))?;
    if *actor != turn.participant {
        return Err(rej(
            RejectionCode::NotYourTurn,
            "only the active participant can attack",
        ));
    }
    for sources in [&input.advantage_sources, &input.disadvantage_sources] {
        if sources.len() > attack::MAX_ADVANTAGE_SOURCES
            || sources.iter().any(|source| {
                source.is_empty() || source.chars().count() > attack::MAX_SOURCE_LABEL_LEN
            })
        {
            return Err(rej(
                RejectionCode::InvalidAttack,
                "advantage sources must be 1 to 64 characters, at most 8 per side",
            ));
        }
    }
    let legality = attack::check_attack(current, actor, &input).map_err(attack_rejection)?;
    // Damage computability is checked at declaration so a hit can never
    // wedge the pending window on an unresolvable damage request.
    for critical in [false, true] {
        let (groups, _) = attack::damage_groups(&legality.profile, input.two_handed, critical)
            .map_err(attack_rejection)?;
        if groups.iter().any(|group| group.count > 64) {
            return Err(rej(
                RejectionCode::RequiresRuling,
                "damage dice pools above 64 need a ruling",
            ));
        }
    }
    let d20_count = if legality.mode == crate::AdvantageMode::Normal {
        1
    } else {
        2
    };
    let request = RollRequest {
        id: stable_id("roll", command, current.last_sequence)?,
        context_id: stable_context_id(command, current.last_sequence)?,
        participant_id: actor.clone(),
        subjects: vec![actor.clone()],
        kind: RollKind::Attack,
        groups: vec![DiceGroup {
            sides: 20,
            count: d20_count,
            label: Some("attack".to_owned()),
        }],
        modifiers: vec![RollModifier {
            value: legality.bonus,
            source: Some(rule_id("atk-01-weapon-attacks")?),
            label: "Attack bonus".to_owned(),
        }],
        advantage: legality.mode,
        requires_natural_face: true,
        target_number: Some(legality.target_ac),
    };
    request
        .validate()
        .map_err(|_| rej(RejectionCode::InvalidRoll, "invalid attack roll request"))?;
    let pending = attack_roll_pending(
        current,
        request,
        "await-attack-roll",
        vec![
            crate::ContinuationOperand::Action {
                action: input.attack.clone(),
            },
            crate::ContinuationOperand::Participant {
                participant: input.target.clone(),
            },
            crate::ContinuationOperand::Integer {
                value: i32::from(input.thrown),
            },
            crate::ContinuationOperand::Integer {
                value: i32::from(input.two_handed),
            },
        ],
        LocalizedText::bilingual("Roll the attack", "Бросьте атаку"),
    )?;
    Ok(vec![
        EventPayload::AttackDeclared {
            attacker: actor.clone(),
            attack: input.attack,
            target: input.target,
            mode: legality.mode,
            advantage_sources: input.advantage_sources,
            disadvantage_sources: input.disadvantage_sources,
            ability_choice: input.ability_choice,
            two_handed: input.two_handed,
            thrown: input.thrown,
            bonus: legality.bonus,
            target_ac: legality.target_ac,
            ammunition: legality.ammunition,
        },
        EventPayload::RollRequested { pending },
    ])
}

fn attack_roll_pending(
    current: &EncounterState,
    request: RollRequest,
    phase: &str,
    operands: Vec<crate::ContinuationOperand>,
    prompt: LocalizedText,
) -> Result<PendingResolution, CommandRejection> {
    Ok(PendingResolution {
        id: PendingResolutionId::Roll {
            request: request.id.clone(),
        },
        actor: request.participant_id.clone(),
        active_turn: current.game_time.turn.clone(),
        handler: encounter_forge_domain::RuleHandlerRef {
            id: handler_id("weapon-attack")?,
            version: HandlerVersion::ONE,
        },
        phase: handler_phase(phase)?,
        operands,
        stack: Vec::new(),
        roll_request: Some(request),
        decision_kind: None,
        allow_decline: false,
        choices: Vec::new(),
        prompt,
    })
}

fn operand_action(pending: &PendingResolution, index: usize) -> Result<ActionId, CommandRejection> {
    match pending.operands.get(index) {
        Some(crate::ContinuationOperand::Action { action }) => Ok(action.clone()),
        _ => Err(rej(
            RejectionCode::InvalidAttack,
            "attack continuation is missing its attack",
        )),
    }
}

fn operand_participant(
    pending: &PendingResolution,
    index: usize,
) -> Result<ParticipantId, CommandRejection> {
    match pending.operands.get(index) {
        Some(crate::ContinuationOperand::Participant { participant }) => Ok(participant.clone()),
        _ => Err(rej(
            RejectionCode::InvalidAttack,
            "attack continuation is missing its target",
        )),
    }
}

fn operand_flag(pending: &PendingResolution, index: usize) -> Result<bool, CommandRejection> {
    match pending.operands.get(index) {
        Some(crate::ContinuationOperand::Integer { value: 0 }) => Ok(false),
        Some(crate::ContinuationOperand::Integer { value: 1 }) => Ok(true),
        _ => Err(rej(
            RejectionCode::InvalidAttack,
            "attack continuation flag is invalid",
        )),
    }
}

fn attack_roll_resolved(
    current: &EncounterState,
    command: &CommandEnvelope,
    pending: &PendingResolution,
    roll: RecordedRoll,
) -> Result<Vec<EventPayload>, CommandRejection> {
    let attack_id = operand_action(pending, 0)?;
    let target = operand_participant(pending, 1)?;
    let two_handed = operand_flag(pending, 3)?;
    let attacker = roll.request.participant_id.clone();
    let attack_roll = roll.request.id.clone();
    if roll.outcome.success != Some(true) {
        return Ok(vec![
            EventPayload::RollResolved { roll },
            EventPayload::AttackResolved {
                attacker,
                attack: attack_id,
                target,
                attack_roll,
                outcome: crate::AttackOutcome::Miss,
            },
        ]);
    }
    let critical = roll.outcome.critical;
    let profile = current
        .participants
        .get(&attacker)
        .and_then(|participant| current.definition(participant))
        .and_then(|definition| {
            definition
                .attacks
                .iter()
                .find(|attack| attack.id == attack_id)
        })
        .ok_or_else(|| {
            rej(
                RejectionCode::UnknownDefinition,
                "attack is not defined for the attacker",
            )
        })?;
    let (groups, modifiers) =
        attack::damage_groups(profile, two_handed, critical).map_err(attack_rejection)?;
    let request = RollRequest {
        id: stable_id("roll", command, current.last_sequence)?,
        context_id: stable_context_id(command, current.last_sequence)?,
        participant_id: attacker.clone(),
        subjects: vec![attacker.clone()],
        kind: RollKind::Damage,
        groups,
        modifiers,
        advantage: crate::AdvantageMode::Normal,
        requires_natural_face: false,
        target_number: None,
    };
    request
        .validate()
        .map_err(|_| rej(RejectionCode::InvalidRoll, "invalid damage roll request"))?;
    let pending = attack_roll_pending(
        current,
        request,
        "await-damage-roll",
        vec![
            crate::ContinuationOperand::Action {
                action: attack_id.clone(),
            },
            crate::ContinuationOperand::Participant {
                participant: target.clone(),
            },
            crate::ContinuationOperand::Integer {
                value: i32::from(two_handed),
            },
            crate::ContinuationOperand::Integer {
                value: i32::from(critical),
            },
            crate::ContinuationOperand::Roll {
                request: attack_roll.clone(),
            },
        ],
        LocalizedText::bilingual("Roll damage", "Бросьте урон"),
    )?;
    Ok(vec![
        EventPayload::RollResolved { roll },
        EventPayload::AttackHit {
            attacker,
            attack: attack_id,
            target,
            critical,
            attack_roll,
        },
        EventPayload::RollRequested { pending },
    ])
}

fn damage_roll_resolved(
    current: &EncounterState,
    pending: &PendingResolution,
    roll: RecordedRoll,
) -> Result<Vec<EventPayload>, CommandRejection> {
    let attack_id = operand_action(pending, 0)?;
    let target = operand_participant(pending, 1)?;
    let two_handed = operand_flag(pending, 2)?;
    let critical = operand_flag(pending, 3)?;
    let attack_roll = match pending.operands.get(4) {
        Some(crate::ContinuationOperand::Roll { request }) => request.clone(),
        _ => {
            return Err(rej(
                RejectionCode::InvalidAttack,
                "damage continuation is missing its attack roll",
            ));
        }
    };
    let attacker = roll.request.participant_id.clone();
    let profile = current
        .participants
        .get(&attacker)
        .and_then(|participant| current.definition(participant))
        .and_then(|definition| {
            definition
                .attacks
                .iter()
                .find(|attack| attack.id == attack_id)
        })
        .ok_or_else(|| {
            rej(
                RejectionCode::UnknownDefinition,
                "attack is not defined for the attacker",
            )
        })?;
    let target_definition = current
        .participants
        .get(&target)
        .and_then(|participant| current.definition(participant))
        .ok_or_else(|| {
            rej(
                RejectionCode::UnknownDefinition,
                "target definition is missing",
            )
        })?;
    let (components, total) =
        attack::compute_application(profile, target_definition, &roll, two_handed, critical)
            .map_err(|_| {
                rej(
                    RejectionCode::InvalidRoll,
                    "typed damage requires rolled faces matching the attack",
                )
            })?;
    let target_state = current
        .participants
        .get(&target)
        .ok_or_else(|| rej(RejectionCode::InvalidTarget, "damage target missing"))?;
    let (temporary_absorbed, hit_points_lost, resulting_temporary, resulting_current, life_state) =
        attack::apply_to_hit_points(target_state, total);
    let outcome = if critical {
        crate::AttackOutcome::CriticalHit
    } else {
        crate::AttackOutcome::Hit
    };
    let damage_roll = roll.request.id.clone();
    Ok(vec![
        EventPayload::RollResolved { roll },
        EventPayload::DamageApplied {
            target: target.clone(),
            attack: attack_id.clone(),
            attack_roll: attack_roll.clone(),
            damage_roll,
            critical,
            two_handed,
            components,
            temporary_absorbed,
            hit_points_lost,
            resulting_temporary,
            resulting_current,
            life_state,
        },
        EventPayload::AttackResolved {
            attacker,
            attack: attack_id,
            target,
            attack_roll,
            outcome,
        },
    ])
}

fn attack_rejection(error: attack::AttackError) -> CommandRejection {
    match error {
        attack::AttackError::UnknownParticipant => {
            rej(RejectionCode::UnknownActor, "unknown attack participant")
        }
        attack::AttackError::UnknownAttack => rej(
            RejectionCode::InvalidAttack,
            "attack is not defined for the attacker",
        ),
        attack::AttackError::MissingDefinition => rej(
            RejectionCode::UnknownDefinition,
            "missing attack definition",
        ),
        attack::AttackError::MissingPosition => rej(
            RejectionCode::RequiresRuling,
            "attack range cannot be verified without positions",
        ),
        attack::AttackError::AttackerDown => rej(
            RejectionCode::InvalidTarget,
            "the attacker is not conscious",
        ),
        attack::AttackError::TargetDown => rej(
            RejectionCode::InvalidTarget,
            "the target is not a valid living target",
        ),
        attack::AttackError::SelfTarget => rej(
            RejectionCode::InvalidTarget,
            "an attack cannot target its attacker",
        ),
        attack::AttackError::OutOfRange => rej(
            RejectionCode::OutOfRange,
            "the target is outside the attack range",
        ),
        attack::AttackError::NoAction => rej(
            RejectionCode::InsufficientResource,
            "attack requires an available action",
        ),
        attack::AttackError::NoAmmunition => {
            rej(RejectionCode::InsufficientResource, "no ammunition remains")
        }
        attack::AttackError::ConditionalDefense => rej(
            RejectionCode::RequiresRuling,
            "conditional defenses or armor class modifiers need a ruling",
        ),
        attack::AttackError::UnsupportedArmorClass => rej(
            RejectionCode::RequiresRuling,
            "this armor class formula needs a ruling",
        ),
        attack::AttackError::ProficiencyRequiresRuling => rej(
            RejectionCode::RequiresRuling,
            "challenge-rating proficiency bonus requires a ruling",
        ),
        attack::AttackError::InvalidOption => rej(
            RejectionCode::InvalidAttack,
            "attack option requires a matching weapon property and a valid ability choice",
        ),
        attack::AttackError::MixedDiceComponent => rej(
            RejectionCode::RequiresRuling,
            "damage components with mixed dice need a ruling",
        ),
        attack::AttackError::Overflow => {
            rej(RejectionCode::StateOverflow, "attack arithmetic overflow")
        }
    }
}

fn placement_rejection(error: movement::PlacementError) -> CommandRejection {
    match error {
        movement::PlacementError::OutsideMap => rej(
            RejectionCode::InvalidParticipant,
            "position is outside the map",
        ),
        movement::PlacementError::BlockedTerrain => rej(
            RejectionCode::InvalidParticipant,
            "position overlaps blocking terrain",
        ),
        movement::PlacementError::Overlap { .. } => rej(
            RejectionCode::InvalidParticipant,
            "position overlaps another participant",
        ),
        movement::PlacementError::MissingPosition { .. } => rej(
            RejectionCode::InvalidParticipant,
            "every participant needs a position on the map",
        ),
    }
}

fn move_rejection(error: movement::MoveLegalityError) -> CommandRejection {
    match error {
        movement::MoveLegalityError::MapNotSet => {
            rej(RejectionCode::MapNotSet, "the scene has no map")
        }
        movement::MoveLegalityError::UnknownParticipant => {
            rej(RejectionCode::UnknownActor, "unknown moving participant")
        }
        movement::MoveLegalityError::MissingPosition => rej(
            RejectionCode::MovementBlocked,
            "the participant has no position on the map",
        ),
        movement::MoveLegalityError::UnsupportedMode => rej(
            RejectionCode::RequiresRuling,
            "only walk movement is automated in P0",
        ),
        movement::MoveLegalityError::PathTooLong => {
            rej(RejectionCode::MovementBlocked, "the path is too long")
        }
        movement::MoveLegalityError::InvalidMover => rej(
            RejectionCode::MovementBlocked,
            "unsupported mover footprint",
        ),
        movement::MoveLegalityError::Path(rejection) => match rejection {
            encounter_forge_spatial::PathRejection::EmptyPath => {
                rej(RejectionCode::MovementBlocked, "the path is empty")
            }
            encounter_forge_spatial::PathRejection::StepNotAdjacent { .. } => rej(
                RejectionCode::MovementBlocked,
                "each path step must move to an adjacent cell",
            ),
            encounter_forge_spatial::PathRejection::StepOutOfBounds { .. } => {
                rej(RejectionCode::MovementBlocked, "the path leaves the map")
            }
            encounter_forge_spatial::PathRejection::StepBlocked { .. } => rej(
                RejectionCode::MovementBlocked,
                "the path crosses blocking terrain",
            ),
            encounter_forge_spatial::PathRejection::StepWall { .. } => {
                rej(RejectionCode::MovementBlocked, "the path crosses a wall")
            }
            encounter_forge_spatial::PathRejection::StepHostileCreature { .. } => rej(
                RejectionCode::MovementBlocked,
                "the path crosses a hostile creature",
            ),
            encounter_forge_spatial::PathRejection::StartOccupied => rej(
                RejectionCode::MovementBlocked,
                "cannot start movement in an occupied space",
            ),
            encounter_forge_spatial::PathRejection::EndOccupied => rej(
                RejectionCode::MovementBlocked,
                "cannot end movement in an occupied space",
            ),
            encounter_forge_spatial::PathRejection::ArithmeticOverflow => {
                rej(RejectionCode::StateOverflow, "movement cost overflow")
            }
        },
        movement::MoveLegalityError::ExceedsBudget { .. } => rej(
            RejectionCode::InsufficientMovement,
            "the path exceeds the remaining movement budget",
        ),
    }
}

fn begin_initiative_setup(current: &EncounterState) -> Result<Vec<EventPayload>, CommandRejection> {
    if current.phase != ScenePhase::Setup {
        return Err(rej(
            RejectionCode::InvalidPhase,
            "initiative setup requires Setup",
        ));
    }
    if let Some(map) = current.map() {
        movement::validate_all_positions(map, &current.participants)
            .map_err(placement_rejection)?;
    }
    Ok(vec![EventPayload::ScenePhaseChanged {
        from: ScenePhase::Setup,
        to: ScenePhase::InitiativeSetup {
            resolution: ResolutionState::AwaitCommand,
        },
    }])
}

fn set_surprised(
    current: &EncounterState,
    participant: &ParticipantId,
    surprised: bool,
) -> Result<Vec<EventPayload>, CommandRejection> {
    match current.phase {
        ScenePhase::Setup | ScenePhase::InitiativeSetup { .. } => {}
        _ => {
            return Err(rej(
                RejectionCode::InvalidPhase,
                "surprise can only be assigned before the encounter starts",
            ));
        }
    }
    if !current.participants.contains_key(participant) {
        return Err(rej(RejectionCode::UnknownActor, "unknown participant"));
    }
    if current.current_pending().is_some() {
        return Err(rej(
            RejectionCode::InvalidPhase,
            "cannot change surprise while a roll or decision is pending",
        ));
    }
    Ok(vec![EventPayload::ParticipantSurpriseSet {
        participant: participant.clone(),
        surprised,
    }])
}

fn request_initiative_roll(
    current: &EncounterState,
    command: &CommandEnvelope,
    participants: &[ParticipantId],
) -> Result<Vec<EventPayload>, CommandRejection> {
    let ScenePhase::InitiativeSetup {
        resolution: ResolutionState::AwaitCommand,
    } = current.phase
    else {
        return Err(rej(
            RejectionCode::InvalidPhase,
            "initiative rolls require InitiativeSetup without a pending window",
        ));
    };
    if participants.is_empty() || participants.len() > 64 {
        return Err(rej(
            RejectionCode::InvalidInitiative,
            "initiative roll requires 1 to 64 participants",
        ));
    }
    let mut unique = BTreeSet::new();
    if !participants.iter().all(|id| unique.insert(id.clone())) {
        return Err(rej(
            RejectionCode::InvalidInitiative,
            "initiative participants must be unique",
        ));
    }
    let first = participants[0].clone();
    let first_participant = current.participants.get(&first).ok_or_else(|| {
        rej(
            RejectionCode::UnknownActor,
            "unknown initiative participant",
        )
    })?;
    let first_definition = current.definition(first_participant).ok_or_else(|| {
        rej(
            RejectionCode::UnknownDefinition,
            "missing participant definition",
        )
    })?;
    for participant_id in participants {
        let participant = current.participants.get(participant_id).ok_or_else(|| {
            rej(
                RejectionCode::UnknownActor,
                "unknown initiative participant",
            )
        })?;
        if participant.initiative.is_some()
            || current
                .roll_results
                .values()
                .any(|roll| roll.request.subjects.contains(participant_id))
        {
            return Err(rej(
                RejectionCode::InvalidInitiative,
                "participant already has an initiative roll",
            ));
        }
        if participants.len() > 1 {
            let definition = current.definition(participant).ok_or_else(|| {
                rej(
                    RejectionCode::UnknownDefinition,
                    "missing participant definition",
                )
            })?;
            if definition.versioned_ref() != first_definition.versioned_ref() {
                return Err(rej(
                    RejectionCode::InvalidInitiative,
                    "only identical definitions can share one initiative roll",
                ));
            }
        }
    }
    let request = RollRequest {
        id: stable_id("roll", command, current.last_sequence)?,
        context_id: stable_context_id(command, current.last_sequence)?,
        participant_id: first.clone(),
        subjects: participants.to_vec(),
        kind: RollKind::Initiative,
        groups: vec![DiceGroup {
            sides: 20,
            count: 1,
            label: Some("initiative".to_owned()),
        }],
        modifiers: vec![RollModifier {
            value: initiative_modifier(current, first_participant)?,
            source: Some(rule_id("com-02-initiative")?),
            label: "Initiative (DEX)".to_owned(),
        }],
        advantage: crate::AdvantageMode::Normal,
        requires_natural_face: false,
        target_number: None,
    };
    request.validate().map_err(|_| {
        rej(
            RejectionCode::InvalidRoll,
            "invalid initiative roll request",
        )
    })?;
    let pending = roll_pending(command, current, request, participants.to_vec())?;
    Ok(vec![EventPayload::RollRequested { pending }])
}

fn request_roll(
    current: &EncounterState,
    command: &CommandEnvelope,
    input: &crate::RollRequestInput,
) -> Result<Vec<EventPayload>, CommandRejection> {
    if !matches!(
        current.phase,
        ScenePhase::Active {
            resolution: ResolutionState::AwaitCommand
        }
    ) {
        return Err(rej(
            RejectionCode::InvalidPhase,
            "generic rolls require an active encounter without a pending window",
        ));
    }
    if command.actor.as_ref() != Some(&input.participant_id) {
        return Err(rej(
            RejectionCode::DecisionActorMismatch,
            "roll actor does not match the request",
        ));
    }
    let request = RollRequest {
        id: stable_id("roll", command, current.last_sequence)?,
        context_id: stable_context_id(command, current.last_sequence)?,
        participant_id: input.participant_id.clone(),
        subjects: vec![input.participant_id.clone()],
        kind: input.kind,
        groups: input.groups.clone(),
        modifiers: input.modifiers.clone(),
        advantage: input.advantage,
        requires_natural_face: input.requires_natural_face,
        target_number: input.target_number,
    };
    request
        .validate()
        .map_err(|_| rej(RejectionCode::InvalidRoll, "invalid roll request"))?;
    let pending = roll_pending(
        command,
        current,
        request,
        vec![input.participant_id.clone()],
    )?;
    Ok(vec![EventPayload::RollRequested { pending }])
}

fn submit_roll(
    current: &EncounterState,
    command: &CommandEnvelope,
    submission: &crate::RollSubmission,
    dice: &mut dyn DiceProvider,
) -> Result<Vec<EventPayload>, CommandRejection> {
    if !matches!(
        current.phase,
        ScenePhase::Active { .. } | ScenePhase::InitiativeSetup { .. }
    ) {
        return Err(rej(
            RejectionCode::InvalidPhase,
            "rolls can only be submitted in an active or initiative scene",
        ));
    }
    let pending = current.current_pending().ok_or_else(|| {
        rej(
            RejectionCode::RollNotPending,
            "no roll is currently pending",
        )
    })?;
    let PendingResolutionId::Roll { request } = &pending.id else {
        return Err(rej(
            RejectionCode::RollNotPending,
            "the current pending window is not a roll",
        ));
    };
    if command.actor.as_ref() != Some(&pending.actor) {
        return Err(rej(
            RejectionCode::DecisionActorMismatch,
            "roll actor does not own the pending request",
        ));
    }
    if submission.request_id() != request {
        return Err(rej(
            RejectionCode::RollNotPending,
            "submission does not match the pending roll",
        ));
    }
    let roll_request = pending.roll_request.as_ref().ok_or_else(|| {
        rej(
            RejectionCode::InvalidRoll,
            "pending roll request is missing",
        )
    })?;
    let roll = resolve_roll(roll_request, submission, dice).map_err(roll_error)?;
    let pending = pending.clone();
    match (pending.handler.id.as_str(), pending.phase.as_str()) {
        ("weapon-attack", "await-attack-roll") => {
            attack_roll_resolved(current, command, &pending, roll)
        }
        ("weapon-attack", "await-damage-roll") => damage_roll_resolved(current, &pending, roll),
        _ => Ok(vec![EventPayload::RollResolved { roll }]),
    }
}

fn start_encounter(
    current: &EncounterState,
    command: &CommandEnvelope,
) -> Result<Vec<EventPayload>, CommandRejection> {
    let ScenePhase::InitiativeSetup {
        resolution: ResolutionState::AwaitCommand,
    } = current.phase
    else {
        return Err(rej(
            RejectionCode::InvalidPhase,
            "encounter can only start from InitiativeSetup without a pending window",
        ));
    };
    if current.participants.is_empty() {
        return Err(rej(
            RejectionCode::InvalidInitiative,
            "cannot start an encounter without participants",
        ));
    }
    let mut entries = Vec::with_capacity(current.participants.len());
    for participant in current.participants.values() {
        let roll = current
            .roll_results
            .values()
            .find(|roll| roll.request.subjects.contains(&participant.id))
            .ok_or_else(|| {
                rej(
                    RejectionCode::InvalidInitiative,
                    "every participant requires an initiative roll",
                )
            })?;
        entries.push(InitiativeEntry {
            id: initiative_entry_id(&participant.id)?,
            participant: participant.id.clone(),
            total: roll.total,
            natural_face: roll.natural_face,
            roll_request: roll.request.id.clone(),
            grouped: roll.request.subjects.len() > 1,
        });
    }
    let tied = tied_participants(&entries);
    if !tied.is_empty() && !tie_order_matches(&current.initiative_tie_order, &tied) {
        if !current.initiative_tie_order.is_empty() {
            return Err(rej(
                RejectionCode::InvalidInitiative,
                "recorded initiative tie order does not match current ties",
            ));
        }
        let pending = tie_decision_pending(command, current, tied)?;
        return Ok(vec![EventPayload::DecisionOpened { pending }]);
    }
    entries.sort_by(|left, right| compare_entries(left, right, &current.initiative_tie_order));
    let order = entries
        .iter()
        .map(|entry| entry.id.clone())
        .collect::<Vec<_>>();
    let first = entries
        .first()
        .ok_or_else(|| rej(RejectionCode::InvalidInitiative, "empty initiative order"))?;
    let first_participant = current
        .participants
        .get(&first.participant)
        .ok_or_else(|| rej(RejectionCode::UnknownActor, "first participant missing"))?;
    let mut events = entries
        .into_iter()
        .map(|entry| EventPayload::InitiativeRecorded { entry })
        .collect::<Vec<_>>();
    events.push(EventPayload::EncounterStarted { round: 1, order });
    events.push(turn_started(
        first_participant,
        current,
        1,
        first_participant.surprised,
    )?);
    Ok(events)
}

fn end_turn(
    current: &EncounterState,
    command: &CommandEnvelope,
) -> Result<Vec<EventPayload>, CommandRejection> {
    if !matches!(current.phase, ScenePhase::Active { .. }) {
        return Err(rej(
            RejectionCode::InvalidPhase,
            "end turn requires an active encounter",
        ));
    }
    if !current.pending.is_empty() {
        return Err(rej(
            RejectionCode::NoPendingResolution,
            "cannot end a turn while a roll or decision is pending",
        ));
    }
    let turn = current
        .active_turn
        .clone()
        .ok_or_else(|| rej(RejectionCode::InvalidPhase, "no active turn"))?;
    if command.actor.as_ref() != Some(&turn.participant) {
        return Err(rej(
            RejectionCode::NotYourTurn,
            "only the active participant can end this turn",
        ));
    }
    if current.turn_order.is_empty() {
        return Err(rej(
            RejectionCode::InvalidInitiative,
            "initiative order is empty",
        ));
    }
    let index = current
        .turn_order
        .iter()
        .position(|entry| entry == &turn.initiative_entry)
        .ok_or_else(|| {
            rej(
                RejectionCode::InvalidInitiative,
                "active initiative entry missing",
            )
        })?;
    let next_index = (index + 1) % current.turn_order.len();
    let next_round = if next_index == 0 {
        turn.round
            .checked_add(1)
            .ok_or_else(|| rej(RejectionCode::StateOverflow, "round overflow"))?
    } else {
        turn.round
    };
    let next_entry = current
        .initiative
        .get(&current.turn_order[next_index])
        .ok_or_else(|| {
            rej(
                RejectionCode::InvalidInitiative,
                "next initiative entry missing",
            )
        })?;
    let next_participant = current
        .participants
        .get(&next_entry.participant)
        .ok_or_else(|| rej(RejectionCode::UnknownActor, "next participant missing"))?;
    let next_surprised = next_participant.surprised && next_participant.id != turn.participant;
    Ok(vec![
        EventPayload::TurnEnded { turn: turn.clone() },
        turn_started(next_participant, current, next_round, next_surprised)?,
    ])
}

fn spend_reaction(
    current: &EncounterState,
    command: &CommandEnvelope,
    participant: &ParticipantId,
) -> Result<Vec<EventPayload>, CommandRejection> {
    if !matches!(current.phase, ScenePhase::Active { .. }) {
        return Err(rej(
            RejectionCode::InvalidPhase,
            "reactions require an active encounter",
        ));
    }
    if command.actor.as_ref() != Some(participant) {
        return Err(rej(
            RejectionCode::DecisionActorMismatch,
            "reaction actor mismatch",
        ));
    }
    let participant_state = current
        .participants
        .get(participant)
        .ok_or_else(|| rej(RejectionCode::UnknownActor, "unknown reaction participant"))?;
    if !participant_state.economy.reaction_available {
        return Err(rej(
            RejectionCode::InsufficientResource,
            "reaction is not available",
        ));
    }
    Ok(vec![EventPayload::ReactionSpent {
        participant: participant.clone(),
    }])
}

fn pause(current: &EncounterState) -> Result<Vec<EventPayload>, CommandRejection> {
    match current.phase() {
        ScenePhase::Active { resolution } => Ok(vec![EventPayload::ScenePhaseChanged {
            from: current.phase.clone(),
            to: ScenePhase::Paused {
                resolution: resolution.clone(),
            },
        }]),
        _ => Err(rej(
            RejectionCode::InvalidPhase,
            "pause requires an active encounter",
        )),
    }
}

fn resume(current: &EncounterState) -> Result<Vec<EventPayload>, CommandRejection> {
    match current.phase() {
        ScenePhase::Paused { resolution } => Ok(vec![EventPayload::ScenePhaseChanged {
            from: current.phase.clone(),
            to: ScenePhase::Active {
                resolution: resolution.clone(),
            },
        }]),
        _ => Err(rej(
            RejectionCode::InvalidPhase,
            "resume requires a paused encounter",
        )),
    }
}

fn finish(current: &EncounterState) -> Result<Vec<EventPayload>, CommandRejection> {
    if !current.pending.is_empty() {
        return Err(rej(
            RejectionCode::NoPendingResolution,
            "cannot finish while a roll or decision is pending",
        ));
    }
    match current.phase() {
        ScenePhase::Active { .. } | ScenePhase::Paused { .. } => {
            Ok(vec![EventPayload::ScenePhaseChanged {
                from: current.phase.clone(),
                to: ScenePhase::Finished,
            }])
        }
        _ => Err(rej(
            RejectionCode::InvalidPhase,
            "finish requires an active or paused encounter",
        )),
    }
}

fn resolve_decision(
    current: &EncounterState,
    command: &CommandEnvelope,
    decision: &DecisionId,
    choice: &DecisionChoice,
) -> Result<Vec<EventPayload>, CommandRejection> {
    if !matches!(
        current.phase,
        ScenePhase::Active { .. } | ScenePhase::InitiativeSetup { .. }
    ) {
        return Err(rej(
            RejectionCode::InvalidPhase,
            "decisions require an active or initiative scene",
        ));
    }
    let pending = current
        .current_pending()
        .ok_or_else(|| rej(RejectionCode::DecisionNotPending, "no pending decision"))?;
    if pending.decision_id() != Some(decision) {
        return Err(rej(
            RejectionCode::DecisionNotPending,
            "decision is closed, stale, or not at the top of the continuation stack",
        ));
    }
    if pending.phase.as_str() != "order-tied-initiative"
        && command.actor.as_ref() != Some(&pending.actor)
    {
        return Err(rej(
            RejectionCode::DecisionActorMismatch,
            "decision actor does not own this pending decision",
        ));
    }
    match choice {
        DecisionChoice::Selected { choice } => {
            let descriptor = pending
                .choices
                .iter()
                .find(|candidate| &candidate.id == choice)
                .ok_or_else(|| rej(RejectionCode::InvalidChoice, "unknown choice ID"))?;
            if !descriptor.available {
                return Err(rej(RejectionCode::InvalidChoice, "choice is unavailable"));
            }
        }
        DecisionChoice::Decline {} if !pending.allow_decline => {
            return Err(rej(
                RejectionCode::InvalidChoice,
                "this decision cannot be declined",
            ));
        }
        DecisionChoice::Decline {} => {}
        DecisionChoice::InitiativeOrder { order } => {
            if pending.phase.as_str() != "order-tied-initiative" {
                return Err(rej(
                    RejectionCode::InvalidChoice,
                    "initiative order is not valid for this decision",
                ));
            }
            let tied = pending
                .operands
                .iter()
                .filter_map(|operand| match operand {
                    crate::ContinuationOperand::Participant { participant } => {
                        Some(participant.clone())
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            if !tie_order_matches(order, &tied) {
                return Err(rej(
                    RejectionCode::InvalidChoice,
                    "initiative order must contain each tied participant exactly once",
                ));
            }
        }
    }
    Ok(vec![EventPayload::DecisionResolved {
        decision: decision.clone(),
        choice: choice.clone(),
    }])
}

fn apply_ruling(
    current: &EncounterState,
    ruling: &Ruling,
) -> Result<Vec<EventPayload>, CommandRejection> {
    if current.phase == ScenePhase::Finished {
        return Err(rej(
            RejectionCode::InvalidPhase,
            "finished encounters are read-only",
        ));
    }
    if ruling.reason.trim().is_empty() || ruling.reason.chars().count() > 4096 {
        return Err(rej(
            RejectionCode::InvalidRuling,
            "ruling reason must contain 1 to 4096 Unicode characters",
        ));
    }
    let target = current
        .participants
        .get(ruling.operation.participant())
        .ok_or_else(|| {
            rej(
                RejectionCode::UnknownActor,
                "ruling target is not a participant",
            )
        })?;
    match &ruling.operation {
        RulingOperation::SetCurrentHitPoints { value, .. } => {
            let mut candidate = target.hp.clone();
            candidate
                .set_current(*value)
                .map_err(|_| rej(RejectionCode::InvalidRuling, "invalid HP ruling"))?;
        }
        RulingOperation::SetResourceCharges {
            resource, value, ..
        } => {
            let mut candidate = *target
                .resources
                .get(resource)
                .ok_or_else(|| rej(RejectionCode::UnknownResource, "unknown resource ID"))?;
            candidate
                .set_current(*value)
                .map_err(|_| rej(RejectionCode::InvalidRuling, "invalid resource ruling"))?;
        }
    }
    Ok(vec![EventPayload::RulingApplied {
        ruling: ruling.clone(),
    }])
}

fn roll_pending(
    _command: &CommandEnvelope,
    current: &EncounterState,
    request: RollRequest,
    subjects: Vec<ParticipantId>,
) -> Result<PendingResolution, CommandRejection> {
    Ok(PendingResolution {
        id: PendingResolutionId::Roll {
            request: request.id.clone(),
        },
        actor: request.participant_id.clone(),
        active_turn: current.game_time.turn.clone(),
        handler: encounter_forge_domain::RuleHandlerRef {
            id: handler_id("roll-resolution")?,
            version: HandlerVersion::ONE,
        },
        phase: handler_phase("await-roll")?,
        operands: subjects
            .into_iter()
            .map(|participant| crate::ContinuationOperand::Participant { participant })
            .collect(),
        stack: Vec::new(),
        roll_request: Some(request),
        decision_kind: None,
        allow_decline: false,
        choices: Vec::new(),
        prompt: LocalizedText::bilingual("Roll dice", "Бросьте кубы"),
    })
}

fn tie_decision_pending(
    command: &CommandEnvelope,
    current: &EncounterState,
    tied: Vec<ParticipantId>,
) -> Result<PendingResolution, CommandRejection> {
    let actor = tied
        .first()
        .cloned()
        .ok_or_else(|| rej(RejectionCode::InvalidInitiative, "empty initiative tie"))?;
    Ok(PendingResolution {
        id: PendingResolutionId::Decision {
            decision: stable_decision_id(command, current.last_sequence)?,
        },
        actor,
        active_turn: None,
        handler: encounter_forge_domain::RuleHandlerRef {
            id: handler_id("initiative-tie")?,
            version: HandlerVersion::ONE,
        },
        phase: handler_phase("order-tied-initiative")?,
        operands: tied
            .into_iter()
            .map(|participant| crate::ContinuationOperand::Participant { participant })
            .collect(),
        stack: Vec::new(),
        roll_request: None,
        decision_kind: Some(crate::DecisionKind::Ruling),
        allow_decline: false,
        choices: Vec::new(),
        prompt: LocalizedText::bilingual(
            "Choose the order for tied initiative results",
            "Выберите порядок при ничьей инициативы",
        ),
    })
}

fn turn_started(
    participant: &EncounterParticipant,
    current: &EncounterState,
    round: u32,
    surprised: bool,
) -> Result<EventPayload, CommandRejection> {
    let definition = current.definition(participant).ok_or_else(|| {
        rej(
            RejectionCode::UnknownDefinition,
            "missing participant definition",
        )
    })?;
    let movement = if surprised {
        0
    } else {
        definition.speeds.walk.unwrap_or(0)
    };
    Ok(EventPayload::TurnStarted {
        turn: ActiveTurn {
            id: turn_id(&participant.id, round)?,
            participant: participant.id.clone(),
            initiative_entry: initiative_entry_id(&participant.id)?,
            round,
        },
        economy: encounter_forge_domain::ActionEconomyState {
            actions_remaining: if surprised { 0 } else { 1 },
            action_grants: Vec::new(),
            bonus_action_available: !surprised,
            reaction_available: !surprised,
            object_interaction_available: !surprised,
            movement_feet_remaining: movement,
        },
        surprised,
    })
}

fn initiative_modifier(
    current: &EncounterState,
    participant: &EncounterParticipant,
) -> Result<i32, CommandRejection> {
    let definition = current.definition(participant).ok_or_else(|| {
        rej(
            RejectionCode::UnknownDefinition,
            "missing participant definition",
        )
    })?;
    match &definition.combat_stats.initiative {
        CheckModifierModel::Fixed { value } => Ok(*value),
        CheckModifierModel::Derived {
            ability,
            proficiency,
            additional_bonus,
        } => {
            let proficiency_bonus = proficiency_bonus(definition)?;
            let multiplier = match proficiency {
                ProficiencyLevel::None => 0,
                ProficiencyLevel::Proficient => 1,
                ProficiencyLevel::Expertise => 2,
            };
            definition
                .abilities
                .modifier(*ability)
                .checked_add(proficiency_bonus * multiplier)
                .and_then(|value| value.checked_add(*additional_bonus))
                .ok_or_else(|| rej(RejectionCode::StateOverflow, "initiative modifier overflow"))
        }
    }
}

fn proficiency_bonus(definition: &CreatureDefinition) -> Result<i32, CommandRejection> {
    match &definition.combat_stats.proficiency_bonus {
        ProficiencyBonusSource::Fixed { value } => i32::try_from(*value)
            .map_err(|_| rej(RejectionCode::StateOverflow, "proficiency bonus overflow")),
        ProficiencyBonusSource::ChallengeRating { override_value } => override_value
            .map(i32::try_from)
            .transpose()
            .map_err(|_| rej(RejectionCode::StateOverflow, "proficiency bonus overflow"))?
            .ok_or_else(|| {
                rej(
                    RejectionCode::RequiresRuling,
                    "challenge-rating proficiency bonus requires a ruling",
                )
            }),
        ProficiencyBonusSource::CharacterLevel => {
            let CreatureDetails::Character { profile } = &definition.details else {
                return Err(rej(
                    RejectionCode::InvalidDefinition,
                    "character-level proficiency requires a character profile",
                ));
            };
            let bonus = profile
                .proficiency_bonus()
                .map_err(|_| rej(RejectionCode::InvalidDefinition, "invalid character level"))?;
            i32::try_from(bonus)
                .map_err(|_| rej(RejectionCode::StateOverflow, "proficiency bonus overflow"))
        }
    }
}

fn tied_participants(entries: &[InitiativeEntry]) -> Vec<ParticipantId> {
    let mut by_total: BTreeMap<i32, Vec<ParticipantId>> = BTreeMap::new();
    for entry in entries {
        by_total
            .entry(entry.total)
            .or_default()
            .push(entry.participant.clone());
    }
    by_total
        .into_values()
        .filter(|group| group.len() > 1)
        .flatten()
        .collect()
}

fn tie_order_matches(order: &[ParticipantId], tied: &[ParticipantId]) -> bool {
    let order_set = order.iter().cloned().collect::<BTreeSet<_>>();
    let tied_set = tied.iter().cloned().collect::<BTreeSet<_>>();
    order.len() == order_set.len() && order_set == tied_set
}

fn compare_entries(
    left: &InitiativeEntry,
    right: &InitiativeEntry,
    tie_order: &[ParticipantId],
) -> Ordering {
    right.total.cmp(&left.total).then_with(|| {
        let left_position = tie_order
            .iter()
            .position(|participant| participant == &left.participant)
            .unwrap_or(usize::MAX);
        let right_position = tie_order
            .iter()
            .position(|participant| participant == &right.participant)
            .unwrap_or(usize::MAX);
        left_position.cmp(&right_position)
    })
}

fn stable_id<T>(
    prefix: &str,
    command: &CommandEnvelope,
    sequence: EventSequence,
) -> Result<T, CommandRejection>
where
    T: TryFrom<String, Error = DomainError>,
{
    stable_named_id(
        prefix,
        &[command.command_id.as_str(), &sequence.get().to_string()],
    )
}

fn stable_context_id(
    command: &CommandEnvelope,
    sequence: EventSequence,
) -> Result<RollContextId, CommandRejection> {
    stable_id("context", command, sequence)
}

fn stable_decision_id(
    command: &CommandEnvelope,
    sequence: EventSequence,
) -> Result<DecisionId, CommandRejection> {
    stable_id("decision", command, sequence)
}

fn stable_named_id<T>(prefix: &str, parts: &[&str]) -> Result<T, CommandRejection>
where
    T: TryFrom<String, Error = DomainError>,
{
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part.as_bytes());
        hasher.update([0]);
    }
    let digest = hex::encode(hasher.finalize());
    T::try_from(format!("{prefix}-{}", &digest[..32]))
        .map_err(|_| rej(RejectionCode::StateOverflow, "derived ID is invalid"))
}

fn initiative_entry_id(participant: &ParticipantId) -> Result<InitiativeEntryId, CommandRejection> {
    stable_named_id("initiative", &[participant.as_str()])
}

fn turn_id(participant: &ParticipantId, round: u32) -> Result<TurnId, CommandRejection> {
    stable_named_id("turn", &[participant.as_str(), &round.to_string()])
}

fn handler_id(value: &str) -> Result<encounter_forge_domain::HandlerId, CommandRejection> {
    encounter_forge_domain::HandlerId::new(value)
        .map_err(|_| rej(RejectionCode::InvalidDefinition, "invalid handler ID"))
}

fn handler_phase(value: &str) -> Result<encounter_forge_domain::HandlerPhaseId, CommandRejection> {
    encounter_forge_domain::HandlerPhaseId::new(value)
        .map_err(|_| rej(RejectionCode::InvalidDefinition, "invalid handler phase"))
}

fn rule_id(value: &str) -> Result<RuleId, CommandRejection> {
    RuleId::new(value).map_err(|_| rej(RejectionCode::InvalidDefinition, "invalid rule ID"))
}

fn roll_error(error: RollResolutionError) -> CommandRejection {
    match error {
        RollResolutionError::InvalidRequest | RollResolutionError::InvalidFaces => {
            rej(RejectionCode::InvalidRoll, "invalid roll faces or request")
        }
        RollResolutionError::IncompleteNaturalFace => rej(
            RejectionCode::RollInputIncomplete,
            "manual total requires a natural face or confirmed outcome",
        ),
        RollResolutionError::ArithmeticOverflow => {
            rej(RejectionCode::StateOverflow, "roll arithmetic overflow")
        }
        RollResolutionError::AutoDiceUnavailable => rej(
            RejectionCode::AutoRollUnavailable,
            "automatic dice provider is unavailable",
        ),
        RollResolutionError::DiceProvider => rej(
            RejectionCode::AutoRollUnavailable,
            "automatic dice provider failed",
        ),
    }
}

fn rej(code: RejectionCode, details: &'static str) -> CommandRejection {
    CommandRejection::new(code, details)
}
