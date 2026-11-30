use std::collections::BTreeMap;

use encounter_forge_domain::{
    CommandId, CreatureDefinition, CreatureDetails, DecisionId, DefinitionId, DefinitionRevision,
    EffectId, EffectInstance, EncounterId, EncounterParticipant, EventId, EventSequence,
    InitiativeEntryId, ParticipantId, ProficiencyBonusSource, Revision, RollContextId,
    RollRequestId, RulesetRef, TurnId,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub mod attack;
pub mod movement;
mod planner;
use planner::plan;

use crate::{
    ActiveTurn, COMBAT_CONTRACT_VERSION, CombatCommand, CombatEvent, CombatSnapshot,
    CommandEnvelope, CommandRejection, DecisionChoice, DecisionContext, DiceGroup, DiceProvider,
    ENCOUNTER_SCHEMA_VERSION, EVENT_SCHEMA_VERSION, EventMetadata, EventPayload, GameTime,
    InitiativeEntry, MAX_CONTINUATION_DEPTH, MovementMode, NoAutoDice, PendingResolution,
    PendingResolutionId, RecordedRoll, RejectionCode, ResolutionState, RollKind, RollModifier,
    RollRequest, RollResolutionError, Ruling, RulingOperation, ScenePhase, resolve_roll,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateError {
    Invalid(&'static str),
    RevisionOverflow,
    SequenceOverflow,
}

/// Authoritative scene state. Mutations are performed only by `reduce` while
/// applying a validated event; builders below are for new scenes and fixtures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EncounterState {
    id: EncounterId,
    ruleset: RulesetRef,
    schema_version: u16,
    revision: Revision,
    last_sequence: EventSequence,
    last_command_id: Option<CommandId>,
    phase: ScenePhase,
    map: Option<encounter_forge_domain::MapDefinition>,
    participants: BTreeMap<ParticipantId, EncounterParticipant>,
    definitions: BTreeMap<DefinitionId, BTreeMap<DefinitionRevision, CreatureDefinition>>,
    effects: BTreeMap<EffectId, EffectInstance>,
    pending: Vec<PendingResolution>,
    roll_results: BTreeMap<RollRequestId, RecordedRoll>,
    initiative: BTreeMap<InitiativeEntryId, InitiativeEntry>,
    turn_order: Vec<InitiativeEntryId>,
    active_turn: Option<ActiveTurn>,
    initiative_tie_order: Vec<ParticipantId>,
    game_time: GameTime,
}

impl EncounterState {
    pub fn new(id: EncounterId, ruleset: RulesetRef) -> Self {
        Self {
            id,
            ruleset,
            schema_version: ENCOUNTER_SCHEMA_VERSION,
            revision: Revision::ZERO,
            last_sequence: EventSequence::ZERO,
            last_command_id: None,
            phase: ScenePhase::Setup,
            map: None,
            participants: BTreeMap::new(),
            definitions: BTreeMap::new(),
            effects: BTreeMap::new(),
            pending: Vec::new(),
            roll_results: BTreeMap::new(),
            initiative: BTreeMap::new(),
            turn_order: Vec::new(),
            active_turn: None,
            initiative_tie_order: Vec::new(),
            game_time: GameTime {
                round: 0,
                turn: None,
            },
        }
    }

    /// Hydrates a fixture or persisted initial snapshot without pretending that
    /// a lifecycle command crossed the intervening states.
    pub fn with_phase(mut self, phase: ScenePhase) -> Self {
        self.phase = phase;
        self
    }

    pub fn with_definition(mut self, definition: CreatureDefinition) -> Result<Self, StateError> {
        self.pin_definition(definition)?;
        Ok(self)
    }

    pub fn with_participant(
        mut self,
        participant: EncounterParticipant,
    ) -> Result<Self, StateError> {
        if self.phase != ScenePhase::Setup {
            return Err(StateError::Invalid(
                "initial participants can only be inserted in Setup",
            ));
        }
        self.insert_participant(participant)?;
        Ok(self)
    }

    pub fn with_pending(mut self, pending: PendingResolution) -> Result<Self, StateError> {
        pending.validate().map_err(StateError::Invalid)?;
        if !self.participants.contains_key(&pending.actor) {
            return Err(StateError::Invalid("pending actor is not a participant"));
        }
        self.phase = ScenePhase::Active {
            resolution: pending.resolution_state(),
        };
        self.pending = vec![pending];
        Ok(self)
    }

    pub fn id(&self) -> &EncounterId {
        &self.id
    }

    pub fn ruleset(&self) -> &RulesetRef {
        &self.ruleset
    }

    pub fn revision(&self) -> Revision {
        self.revision
    }

    pub fn last_sequence(&self) -> EventSequence {
        self.last_sequence
    }

    pub fn schema_version(&self) -> u16 {
        self.schema_version
    }

    pub fn last_command_id(&self) -> Option<&CommandId> {
        self.last_command_id.as_ref()
    }

    pub fn phase(&self) -> &ScenePhase {
        &self.phase
    }

    pub fn map(&self) -> Option<&encounter_forge_domain::MapDefinition> {
        self.map.as_ref()
    }

    pub fn game_time(&self) -> &GameTime {
        &self.game_time
    }

    pub fn participants(&self) -> &BTreeMap<ParticipantId, EncounterParticipant> {
        &self.participants
    }

    pub fn participant(&self, id: &ParticipantId) -> Option<&EncounterParticipant> {
        self.participants.get(id)
    }

    pub fn pending(&self) -> &[PendingResolution] {
        &self.pending
    }

    pub fn current_pending(&self) -> Option<&PendingResolution> {
        self.pending.last()
    }

    pub fn active_turn(&self) -> Option<&ActiveTurn> {
        self.active_turn.as_ref()
    }

    pub fn initiative(&self) -> &BTreeMap<InitiativeEntryId, InitiativeEntry> {
        &self.initiative
    }

    pub fn turn_order(&self) -> &[InitiativeEntryId] {
        &self.turn_order
    }

    pub fn roll_results(&self) -> &BTreeMap<RollRequestId, RecordedRoll> {
        &self.roll_results
    }

    pub fn definition(&self, participant: &EncounterParticipant) -> Option<&CreatureDefinition> {
        self.definitions
            .get(&participant.definition.id)
            .and_then(|revisions| revisions.get(&participant.definition.revision))
    }

    pub fn decision_context(&self, id: &DecisionId) -> Option<DecisionContext> {
        let pending = self.current_pending()?;
        if pending.decision_id() != Some(id) {
            return None;
        }
        Some(DecisionContext {
            id: id.clone(),
            revision: self.revision,
            actor: pending.actor.clone(),
            active_turn: pending.active_turn.clone(),
            kind: pending.decision_kind?,
            choices: pending.choices.clone(),
        })
    }

    pub fn read_model(&self) -> Result<CombatSnapshot, StateError> {
        Ok(CombatSnapshot {
            encounter_id: self.id.clone(),
            ruleset: self.ruleset.clone(),
            schema_version: self.schema_version,
            revision: self.revision,
            last_sequence: self.last_sequence,
            phase: self.phase.clone(),
            map: self.map.clone(),
            participants: self.participants.values().cloned().collect(),
            definitions: self
                .definitions
                .values()
                .flat_map(|versions| versions.values().cloned())
                .collect(),
            effects: self.effects.values().cloned().collect(),
            pending: self.pending.clone(),
            roll_results: self.roll_results.values().cloned().collect(),
            initiative: self.initiative.values().cloned().collect(),
            turn_order: self.turn_order.clone(),
            active_turn: self.active_turn.clone(),
            game_time: self.game_time.clone(),
            canonical_hash: self.canonical_hash()?,
        })
    }

    /// SHA-256 over deterministic gameplay state. Command/revision/sequence
    /// bookkeeping is excluded; recorded events retain those service facts.
    pub fn canonical_hash(&self) -> Result<String, StateError> {
        let mut canonical = self.clone();
        canonical.revision = Revision::ZERO;
        canonical.last_sequence = EventSequence::ZERO;
        canonical.last_command_id = None;
        let bytes = serde_json::to_vec(&canonical)
            .map_err(|_| StateError::Invalid("state serialization failed"))?;
        Ok(hex::encode(Sha256::digest(bytes)))
    }

    fn pin_definition(&mut self, definition: CreatureDefinition) -> Result<(), StateError> {
        definition
            .validate()
            .map_err(|_| StateError::Invalid("invalid definition"))?;
        if definition.ruleset != self.ruleset {
            return Err(StateError::Invalid(
                "definition ruleset does not match the encounter",
            ));
        }
        let revisions = self.definitions.entry(definition.id.clone()).or_default();
        if let Some(existing) = revisions.get(&definition.revision) {
            if existing != &definition {
                return Err(StateError::Invalid(
                    "an immutable definition revision cannot be replaced",
                ));
            }
            return Ok(());
        }
        revisions.insert(definition.revision, definition);
        Ok(())
    }

    fn insert_participant(&mut self, participant: EncounterParticipant) -> Result<(), StateError> {
        participant
            .validate()
            .map_err(|_| StateError::Invalid("invalid participant"))?;
        if self.participants.contains_key(&participant.id) {
            return Err(StateError::Invalid("duplicate participant ID"));
        }
        let definition = self
            .definitions
            .get(&participant.definition.id)
            .and_then(|versions| versions.get(&participant.definition.revision))
            .ok_or(StateError::Invalid("participant definition is not pinned"))?;
        if participant.definition != definition.versioned_ref() {
            return Err(StateError::Invalid(
                "participant definition reference does not match its definition",
            ));
        }
        self.participants
            .insert(participant.id.clone(), participant);
        Ok(())
    }

    fn validate_transition(from: &ScenePhase, to: &ScenePhase) -> bool {
        match (from, to) {
            (ScenePhase::Setup, ScenePhase::InitiativeSetup { .. })
            | (ScenePhase::InitiativeSetup { .. }, ScenePhase::Active { .. })
            | (ScenePhase::Active { .. }, ScenePhase::Finished)
            | (ScenePhase::Paused { .. }, ScenePhase::Finished) => true,
            (
                ScenePhase::Active { resolution: before },
                ScenePhase::Paused { resolution: after },
            )
            | (
                ScenePhase::Paused { resolution: before },
                ScenePhase::Active { resolution: after },
            ) => before == after,
            _ => false,
        }
    }

    fn apply_ruling(&mut self, ruling: &Ruling) -> Result<(), StateError> {
        if self.phase == ScenePhase::Finished {
            return Err(StateError::Invalid("finished encounters are read-only"));
        }
        if ruling.reason.trim().is_empty() || ruling.reason.chars().count() > 4096 {
            return Err(StateError::Invalid("ruling reason is empty or too long"));
        }
        match &ruling.operation {
            RulingOperation::SetCurrentHitPoints { participant, value } => {
                let participant = self
                    .participants
                    .get_mut(participant)
                    .ok_or(StateError::Invalid("ruling target is not a participant"))?;
                participant
                    .hp
                    .set_current(*value)
                    .map_err(|_| StateError::Invalid("invalid HP ruling"))?;
            }
            RulingOperation::SetResourceCharges {
                participant,
                resource,
                value,
            } => {
                let participant = self
                    .participants
                    .get_mut(participant)
                    .ok_or(StateError::Invalid("ruling target is not a participant"))?;
                let resource = participant
                    .resources
                    .get_mut(resource)
                    .ok_or(StateError::Invalid("ruling resource does not exist"))?;
                resource
                    .set_current(*value)
                    .map_err(|_| StateError::Invalid("invalid resource ruling"))?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Execution {
    pub state: EncounterState,
    pub events: Vec<CombatEvent>,
}

pub trait EventIdFactory {
    type Error;

    fn next_event_id(
        &mut self,
        encounter: &EncounterId,
        sequence: EventSequence,
    ) -> Result<EventId, Self::Error>;
}

#[derive(Debug)]
pub enum ExecuteError<E> {
    Rejected(CommandRejection),
    EventId(E),
    State(StateError),
}

pub fn execute<F>(
    current: &EncounterState,
    command: &CommandEnvelope,
    ids: &mut F,
) -> Result<Execution, ExecuteError<F::Error>>
where
    F: EventIdFactory,
{
    let mut dice = NoAutoDice;
    execute_with_dice(current, command, ids, &mut dice)
}

pub fn execute_with_dice<F>(
    current: &EncounterState,
    command: &CommandEnvelope,
    ids: &mut F,
    dice: &mut dyn DiceProvider,
) -> Result<Execution, ExecuteError<F::Error>>
where
    F: EventIdFactory,
{
    validate_command_header(current, command).map_err(ExecuteError::Rejected)?;

    let planned = plan(current, command, dice).map_err(ExecuteError::Rejected)?;
    let mut state = current.clone();
    let revision = state
        .revision
        .checked_next()
        .map_err(|_| ExecuteError::State(StateError::RevisionOverflow))?;
    let mut events = Vec::with_capacity(1);

    for payload in planned {
        let sequence = state
            .last_sequence
            .checked_next()
            .map_err(|_| ExecuteError::State(StateError::SequenceOverflow))?;
        let event_id = ids
            .next_event_id(current.id(), sequence)
            .map_err(ExecuteError::EventId)?;
        let target = event_target(&payload);
        let rule = event_rule(&payload);
        let event = CombatEvent {
            metadata: EventMetadata {
                schema_version: EVENT_SCHEMA_VERSION,
                event_id,
                sequence,
                revision,
                encounter_id: command.encounter_id.clone(),
                command_id: command.command_id.clone(),
                correlation_id: command.correlation_id.clone(),
                causation_id: None,
                actor: command.actor.clone(),
                target,
                game_time: state.game_time.clone(),
                rule,
            },
            payload,
        };
        reduce(&mut state, event.clone()).map_err(ExecuteError::State)?;
        events.push(event);
    }

    Ok(Execution { state, events })
}

fn validate_command_header(
    current: &EncounterState,
    command: &CommandEnvelope,
) -> Result<(), CommandRejection> {
    if command.contract_version != COMBAT_CONTRACT_VERSION {
        return Err(CommandRejection::new(
            RejectionCode::UnsupportedContractVersion,
            "unsupported combat contract version",
        ));
    }
    if &command.encounter_id != current.id() {
        return Err(CommandRejection::new(
            RejectionCode::EncounterMismatch,
            "command encounter does not match the scene",
        ));
    }
    if let Some(actor) = &command.actor
        && !current.participants.contains_key(actor)
    {
        return Err(CommandRejection::new(
            RejectionCode::UnknownActor,
            "command actor is not a participant",
        ));
    }

    Ok(())
}

/// Plan an ordinary weapon attack without allocating event IDs, consuming
/// resources, rolling dice, or changing the encounter. The same envelope is
/// revalidated by normal command submission after the operator confirms.
pub fn preview_attack(
    current: &EncounterState,
    command: &CommandEnvelope,
) -> Result<PendingResolution, CommandRejection> {
    validate_command_header(current, command)?;
    if command.expected_revision != current.revision() {
        return Err(CommandRejection::new(
            RejectionCode::RevisionConflict,
            "expected revision is stale; refresh before previewing an attack",
        ));
    }
    if !matches!(&command.payload, CombatCommand::Attack { .. }) {
        return Err(CommandRejection::new(
            RejectionCode::InvalidAttack,
            "attack preview requires an attack command",
        ));
    }
    let mut dice = NoAutoDice;
    plan(current, command, &mut dice)?
        .into_iter()
        .find_map(|payload| match payload {
            EventPayload::RollRequested { pending } => Some(pending),
            _ => None,
        })
        .ok_or_else(|| {
            CommandRejection::new(RejectionCode::InvalidAttack, "attack has no roll preview")
        })
}

fn event_target(event: &EventPayload) -> Option<ParticipantId> {
    match event {
        EventPayload::ParticipantAdded { participant } => Some(participant.id.clone()),
        EventPayload::MapSet { .. } => None,
        EventPayload::ParticipantPlaced { participant, .. }
        | EventPayload::MovementCompleted { participant, .. }
        | EventPayload::Dashed { participant, .. } => Some(participant.clone()),
        EventPayload::AttackDeclared { target, .. }
        | EventPayload::AttackHit { target, .. }
        | EventPayload::AttackResolved { target, .. }
        | EventPayload::DamageApplied { target, .. } => Some(target.clone()),
        EventPayload::DecisionOpened { pending } | EventPayload::RollRequested { pending } => {
            Some(pending.actor.clone())
        }
        EventPayload::RulingApplied { ruling } => Some(ruling.operation.participant().clone()),
        EventPayload::ParticipantSurpriseSet { participant, .. }
        | EventPayload::ReactionSpent { participant } => Some(participant.clone()),
        EventPayload::RollResolved { roll } => Some(roll.request.participant_id.clone()),
        EventPayload::InitiativeRecorded { entry } => Some(entry.participant.clone()),
        EventPayload::TurnStarted { turn, .. } | EventPayload::TurnEnded { turn } => {
            Some(turn.participant.clone())
        }
        EventPayload::ScenePhaseChanged { .. }
        | EventPayload::DecisionResolved { .. }
        | EventPayload::EncounterStarted { .. } => None,
    }
}

fn event_rule(event: &EventPayload) -> Option<encounter_forge_domain::RuleSourceRef> {
    match event {
        EventPayload::RulingApplied { ruling } => ruling.source.clone(),
        _ => None,
    }
}

/// Applies one recorded fact without rolls, I/O, clocks, or ID generation.
pub fn reduce(state: &mut EncounterState, event: CombatEvent) -> Result<(), StateError> {
    if event.metadata.schema_version != EVENT_SCHEMA_VERSION {
        return Err(StateError::Invalid("unsupported event schema version"));
    }
    if &event.metadata.encounter_id != state.id() {
        return Err(StateError::Invalid("event encounter mismatch"));
    }
    let expected_sequence = state
        .last_sequence
        .checked_next()
        .map_err(|_| StateError::SequenceOverflow)?;
    if event.metadata.sequence != expected_sequence {
        return Err(StateError::Invalid("event sequence is not contiguous"));
    }
    let expected_revision = if state.last_command_id.as_ref() == Some(&event.metadata.command_id) {
        state.revision
    } else {
        state
            .revision
            .checked_next()
            .map_err(|_| StateError::RevisionOverflow)?
    };
    if event.metadata.revision != expected_revision {
        return Err(StateError::Invalid("event revision is not contiguous"));
    }

    let mut candidate = state.clone();
    candidate.revision = event.metadata.revision;
    match &event.payload {
        EventPayload::ParticipantAdded { participant } => {
            if candidate.phase != ScenePhase::Setup {
                return Err(StateError::Invalid("participant added outside Setup"));
            }
            if let (Some(map), Some(position)) = (&candidate.map, participant.position) {
                movement::validate_placement(
                    map,
                    &candidate.participants,
                    &participant.id,
                    position,
                    participant.footprint,
                )
                .map_err(|_| StateError::Invalid("illegal participant position"))?;
            }
            candidate.insert_participant(participant.as_ref().clone())?;
        }
        EventPayload::MapSet { map } => {
            if candidate.phase != ScenePhase::Setup {
                return Err(StateError::Invalid("map set outside Setup"));
            }
            map.validate()
                .map_err(|_| StateError::Invalid("invalid map definition"))?;
            movement::validate_placed_positions(map, &candidate.participants)
                .map_err(|_| StateError::Invalid("existing position conflicts with the map"))?;
            candidate.map = Some(map.as_ref().clone());
        }
        EventPayload::ParticipantPlaced {
            participant,
            position,
        } => {
            if candidate.phase != ScenePhase::Setup {
                return Err(StateError::Invalid("placement outside Setup"));
            }
            let footprint = candidate
                .participants
                .get(participant)
                .ok_or(StateError::Invalid("placed participant missing"))?
                .footprint;
            if let Some(map) = &candidate.map {
                movement::validate_placement(
                    map,
                    &candidate.participants,
                    participant,
                    *position,
                    footprint,
                )
                .map_err(|_| StateError::Invalid("illegal placement"))?;
            }
            candidate
                .participants
                .get_mut(participant)
                .ok_or(StateError::Invalid("placed participant missing"))?
                .position = Some(*position);
        }
        EventPayload::MovementCompleted {
            participant,
            mode,
            from,
            path,
            feet_spent,
        } => {
            if !matches!(
                candidate.phase,
                ScenePhase::Active {
                    resolution: ResolutionState::AwaitCommand
                }
            ) {
                return Err(StateError::Invalid(
                    "movement requires an active turn without pending windows",
                ));
            }
            let turn = candidate
                .active_turn
                .clone()
                .ok_or(StateError::Invalid("movement without an active turn"))?;
            if &turn.participant != participant
                || event.metadata.actor.as_ref() != Some(participant)
            {
                return Err(StateError::Invalid("movement actor mismatch"));
            }
            let current = candidate
                .participants
                .get(participant)
                .and_then(|mover| mover.position);
            if current != Some(*from) {
                return Err(StateError::Invalid(
                    "movement start does not match position",
                ));
            }
            let legality = movement::check_move(&candidate, participant, *mode, path)
                .map_err(|_| StateError::Invalid("movement event failed revalidation"))?;
            if legality.path.total_ft != *feet_spent {
                return Err(StateError::Invalid("movement cost mismatch"));
            }
            let mover = candidate
                .participants
                .get_mut(participant)
                .ok_or(StateError::Invalid("moving participant missing"))?;
            mover.economy.movement_feet_remaining = mover
                .economy
                .movement_feet_remaining
                .checked_sub(*feet_spent)
                .ok_or(StateError::Invalid("movement budget underflow"))?;
            mover.position = Some(legality.path.destination);
        }
        EventPayload::Dashed {
            participant,
            added_feet,
        } => {
            if !matches!(
                candidate.phase,
                ScenePhase::Active {
                    resolution: ResolutionState::AwaitCommand
                }
            ) {
                return Err(StateError::Invalid("dash requires an active turn"));
            }
            let turn = candidate
                .active_turn
                .clone()
                .ok_or(StateError::Invalid("dash without an active turn"))?;
            if &turn.participant != participant
                || event.metadata.actor.as_ref() != Some(participant)
            {
                return Err(StateError::Invalid("dash actor mismatch"));
            }
            let expected = movement::dash_speed(&candidate, participant)
                .ok_or(StateError::Invalid("dash participant missing"))?;
            if expected != *added_feet {
                return Err(StateError::Invalid("dash speed mismatch"));
            }
            let mover = candidate
                .participants
                .get_mut(participant)
                .ok_or(StateError::Invalid("dashing participant missing"))?;
            if mover.economy.actions_remaining == 0 {
                return Err(StateError::Invalid("dash requires an action"));
            }
            mover.economy.actions_remaining -= 1;
            mover.economy.movement_feet_remaining = mover
                .economy
                .movement_feet_remaining
                .checked_add(*added_feet)
                .ok_or(StateError::Invalid("movement budget overflow"))?;
        }
        EventPayload::AttackDeclared {
            attacker,
            attack: attack_id,
            target,
            mode,
            advantage_sources,
            disadvantage_sources,
            ability_choice,
            two_handed,
            thrown,
            bonus,
            target_ac,
            ammunition,
        } => {
            if !matches!(
                candidate.phase,
                ScenePhase::Active {
                    resolution: ResolutionState::AwaitCommand
                }
            ) {
                return Err(StateError::Invalid(
                    "attack requires an active turn without pending windows",
                ));
            }
            let turn = candidate
                .active_turn
                .clone()
                .ok_or(StateError::Invalid("attack without an active turn"))?;
            if &turn.participant != attacker || event.metadata.actor.as_ref() != Some(attacker) {
                return Err(StateError::Invalid("attack actor mismatch"));
            }
            let input = attack::AttackInput {
                attack: attack_id.clone(),
                target: target.clone(),
                ability_choice: *ability_choice,
                two_handed: *two_handed,
                thrown: *thrown,
                advantage_sources: advantage_sources.clone(),
                disadvantage_sources: disadvantage_sources.clone(),
            };
            let legality = attack::check_attack(&candidate, attacker, &input)
                .map_err(|_| StateError::Invalid("attack declaration failed revalidation"))?;
            if legality.mode != *mode
                || legality.bonus != *bonus
                || legality.target_ac != *target_ac
                || legality.ammunition != *ammunition
            {
                return Err(StateError::Invalid("attack declaration mismatch"));
            }
            let attacker_state = candidate
                .participants
                .get_mut(attacker)
                .ok_or(StateError::Invalid("attacker missing"))?;
            attacker_state.economy.actions_remaining -= 1;
            if let Some(resource) = ammunition {
                attacker_state
                    .resources
                    .get_mut(resource)
                    .ok_or(StateError::Invalid("ammunition resource missing"))?
                    .spend(1)
                    .map_err(|_| StateError::Invalid("ammunition spend failed"))?;
            }
        }
        EventPayload::AttackHit {
            attacker,
            attack: attack_id,
            target,
            critical,
            attack_roll,
        } => {
            if !matches!(candidate.phase, ScenePhase::Active { .. }) {
                return Err(StateError::Invalid("attack hit outside an active scene"));
            }
            let roll = candidate
                .roll_results
                .get(attack_roll)
                .ok_or(StateError::Invalid("attack roll is not recorded"))?;
            if roll.request.kind != crate::RollKind::Attack
                || roll.request.participant_id != *attacker
            {
                return Err(StateError::Invalid("attack hit roll mismatch"));
            }
            if roll.outcome.success != Some(true) {
                return Err(StateError::Invalid("attack hit without a successful roll"));
            }
            if roll.outcome.critical != *critical {
                return Err(StateError::Invalid("attack hit critical mismatch"));
            }
            if event.metadata.target.as_ref() != Some(target) {
                return Err(StateError::Invalid("attack hit target mismatch"));
            }
            let attacker_state = candidate
                .participants
                .get(attacker)
                .and_then(|participant| candidate.definition(participant))
                .ok_or(StateError::Invalid("attack definition is missing"))?;
            if !attacker_state
                .attacks
                .iter()
                .any(|attack| &attack.id == attack_id)
            {
                return Err(StateError::Invalid(
                    "attack is not defined for the attacker",
                ));
            }
            if !candidate.participants.contains_key(target) {
                return Err(StateError::Invalid("attack target missing"));
            }
        }
        EventPayload::DamageApplied {
            target,
            attack: attack_id,
            attack_roll,
            damage_roll,
            critical,
            two_handed,
            components,
            temporary_absorbed,
            hit_points_lost,
            resulting_temporary,
            resulting_current,
            life_state,
        } => {
            if !matches!(candidate.phase, ScenePhase::Active { .. }) {
                return Err(StateError::Invalid(
                    "damage applied outside an active scene",
                ));
            }
            if event.metadata.target.as_ref() != Some(target) {
                return Err(StateError::Invalid("damage target mismatch"));
            }
            let attack_roll = candidate
                .roll_results
                .get(attack_roll)
                .ok_or(StateError::Invalid("attack roll is not recorded"))?;
            let attacker_id = attack_roll.request.participant_id.clone();
            if event.metadata.actor.as_ref() != Some(&attacker_id) {
                return Err(StateError::Invalid("damage actor mismatch"));
            }
            if attack_roll.request.kind != crate::RollKind::Attack
                || attack_roll.outcome.critical != *critical
            {
                return Err(StateError::Invalid("damage attack roll mismatch"));
            }
            let profile = candidate
                .participants
                .get(&attacker_id)
                .and_then(|participant| candidate.definition(participant))
                .and_then(|definition| {
                    definition
                        .attacks
                        .iter()
                        .find(|attack| &attack.id == attack_id)
                })
                .ok_or(StateError::Invalid(
                    "attack is not defined for the attacker",
                ))?;
            let damage_roll = candidate
                .roll_results
                .get(damage_roll)
                .ok_or(StateError::Invalid("damage roll is not recorded"))?;
            if damage_roll.request.kind != crate::RollKind::Damage
                || damage_roll.request.participant_id != attacker_id
            {
                return Err(StateError::Invalid("damage roll mismatch"));
            }
            let target_definition = candidate
                .participants
                .get(target)
                .and_then(|participant| candidate.definition(participant))
                .ok_or(StateError::Invalid("target definition is missing"))?;
            let (expected_components, total) = attack::compute_application(
                profile,
                target_definition,
                damage_roll,
                *two_handed,
                *critical,
            )
            .map_err(|_| StateError::Invalid("damage revalidation failed"))?;
            if expected_components != *components {
                return Err(StateError::Invalid("damage components mismatch"));
            }
            let target_state = candidate
                .participants
                .get(target)
                .ok_or(StateError::Invalid("damage target missing"))?;
            let expected = attack::apply_to_hit_points(target_state, total);
            if expected
                != (
                    *temporary_absorbed,
                    *hit_points_lost,
                    *resulting_temporary,
                    *resulting_current,
                    *life_state,
                )
            {
                return Err(StateError::Invalid("damage HP outcome mismatch"));
            }
            let target_mut = candidate
                .participants
                .get_mut(target)
                .ok_or(StateError::Invalid("damage target missing"))?;
            target_mut.hp.take_damage(total);
            target_mut.life_state = *life_state;
        }
        EventPayload::AttackResolved {
            attacker,
            attack: attack_id,
            target,
            attack_roll,
            outcome,
        } => {
            if !matches!(candidate.phase, ScenePhase::Active { .. }) {
                return Err(StateError::Invalid(
                    "attack resolution outside an active scene",
                ));
            }
            let roll = candidate
                .roll_results
                .get(attack_roll)
                .ok_or(StateError::Invalid("attack roll is not recorded"))?;
            if roll.request.participant_id != *attacker {
                return Err(StateError::Invalid("attack resolution actor mismatch"));
            }
            let valid = match outcome {
                crate::AttackOutcome::Miss => roll.outcome.success == Some(false),
                crate::AttackOutcome::Hit => {
                    roll.outcome.success == Some(true) && !roll.outcome.critical
                }
                crate::AttackOutcome::CriticalHit => {
                    roll.outcome.success == Some(true) && roll.outcome.critical
                }
            };
            if !valid {
                return Err(StateError::Invalid("attack outcome mismatch"));
            }
            if event.metadata.target.as_ref() != Some(target) {
                return Err(StateError::Invalid("attack resolution target mismatch"));
            }
            let attacker_state = candidate
                .participants
                .get(attacker)
                .and_then(|participant| candidate.definition(participant))
                .ok_or(StateError::Invalid("attack definition is missing"))?;
            if !attacker_state
                .attacks
                .iter()
                .any(|attack| &attack.id == attack_id)
            {
                return Err(StateError::Invalid(
                    "attack is not defined for the attacker",
                ));
            }
        }
        EventPayload::ScenePhaseChanged { from, to } => {
            if &candidate.phase != from || !EncounterState::validate_transition(from, to) {
                return Err(StateError::Invalid("illegal scene phase transition"));
            }
            candidate.phase = to.clone();
        }
        EventPayload::ParticipantSurpriseSet {
            participant,
            surprised,
        } => {
            if !matches!(
                candidate.phase,
                ScenePhase::Setup | ScenePhase::InitiativeSetup { .. }
            ) {
                return Err(StateError::Invalid(
                    "surprise changed after encounter start",
                ));
            }
            let participant = candidate
                .participants
                .get_mut(participant)
                .ok_or(StateError::Invalid("surprise participant missing"))?;
            participant.surprised = *surprised;
        }
        EventPayload::RollResolved { roll } => {
            roll.request
                .validate()
                .map_err(|_| StateError::Invalid("recorded roll is invalid"))?;
            let pending = candidate
                .current_pending()
                .cloned()
                .ok_or(StateError::Invalid("no pending roll"))?;
            if pending.decision_id().is_some()
                || pending.roll_request.as_ref() != Some(&roll.request)
                || event.metadata.actor.as_ref() != Some(&pending.actor)
            {
                return Err(StateError::Invalid(
                    "roll resolution does not match pending request",
                ));
            }
            candidate.pending.pop();
            candidate
                .roll_results
                .insert(roll.request.id.clone(), roll.clone());
            let resolution = ResolutionState::AwaitCommand;
            candidate.phase = match candidate.phase {
                ScenePhase::Active { .. } => ScenePhase::Active { resolution },
                ScenePhase::InitiativeSetup { .. } => ScenePhase::InitiativeSetup { resolution },
                _ => return Err(StateError::Invalid("roll resolved outside active scene")),
            };
        }
        EventPayload::InitiativeRecorded { entry } => {
            if !matches!(candidate.phase, ScenePhase::InitiativeSetup { .. }) {
                return Err(StateError::Invalid(
                    "initiative recorded outside initiative setup",
                ));
            }
            if candidate.initiative.contains_key(&entry.id)
                || candidate
                    .initiative
                    .values()
                    .any(|existing| existing.participant == entry.participant)
            {
                return Err(StateError::Invalid("duplicate initiative entry"));
            }
            let roll = candidate
                .roll_results
                .get(&entry.roll_request)
                .ok_or(StateError::Invalid("initiative entry has no recorded roll"))?;
            if !roll.request.subjects.contains(&entry.participant) || roll.total != entry.total {
                return Err(StateError::Invalid(
                    "initiative entry does not match its roll",
                ));
            }
            let participant = candidate
                .participants
                .get_mut(&entry.participant)
                .ok_or(StateError::Invalid("initiative participant missing"))?;
            if participant.initiative.is_some() {
                return Err(StateError::Invalid("participant already has initiative"));
            }
            participant.initiative = Some(entry.id.clone());
            candidate.initiative.insert(entry.id.clone(), entry.clone());
        }
        EventPayload::EncounterStarted { round, order } => {
            if !matches!(candidate.phase, ScenePhase::InitiativeSetup { .. }) || *round == 0 {
                return Err(StateError::Invalid("encounter start is invalid"));
            }
            let unique_order = order
                .iter()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>();
            if order.len() != candidate.initiative.len()
                || unique_order.len() != order.len()
                || order
                    .iter()
                    .any(|entry| !candidate.initiative.contains_key(entry))
            {
                return Err(StateError::Invalid("initiative order is incomplete"));
            }
            candidate.turn_order = order.clone();
            for participant in candidate.participants.values_mut() {
                participant.economy.actions_remaining = 0;
                participant.economy.bonus_action_available = false;
                participant.economy.object_interaction_available = false;
                participant.economy.movement_feet_remaining = 0;
                participant.economy.reaction_available = !participant.surprised;
            }
            candidate.game_time.round = *round;
            candidate.game_time.turn = None;
            candidate.phase = ScenePhase::Active {
                resolution: ResolutionState::AwaitCommand,
            };
        }
        EventPayload::TurnStarted {
            turn,
            economy,
            surprised,
        } => {
            let next_round = candidate
                .game_time
                .round
                .checked_add(1)
                .ok_or(StateError::Invalid("round overflow"))?;
            if !matches!(candidate.phase, ScenePhase::Active { .. })
                || candidate.active_turn.is_some()
                || (candidate.game_time.round != turn.round && next_round != turn.round)
            {
                return Err(StateError::Invalid("turn start is invalid"));
            }
            let entry = candidate
                .initiative
                .get(&turn.initiative_entry)
                .ok_or(StateError::Invalid("turn initiative entry missing"))?;
            if entry.participant != turn.participant {
                return Err(StateError::Invalid("turn participant mismatch"));
            }
            let reset_resources = candidate
                .participants
                .get(&turn.participant)
                .and_then(|participant| candidate.definition(participant))
                .map(|definition| {
                    definition
                        .resources
                        .iter()
                        .filter(|resource| {
                            resource.reset == encounter_forge_domain::ResourceReset::StartOfTurn
                        })
                        .map(|resource| resource.id.clone())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let participant = candidate
                .participants
                .get_mut(&turn.participant)
                .ok_or(StateError::Invalid("turn participant missing"))?;
            if *surprised != participant.surprised {
                return Err(StateError::Invalid("turn surprise state mismatch"));
            }
            participant.economy = economy.clone();
            for resource_id in reset_resources {
                if let Some(state) = participant.resources.get_mut(&resource_id) {
                    state
                        .set_current(state.maximum())
                        .map_err(|_| StateError::Invalid("resource reset failed"))?;
                }
            }
            candidate.active_turn = Some(turn.clone());
            candidate.game_time.round = turn.round;
            candidate.game_time.turn = Some(turn.id.clone());
        }
        EventPayload::TurnEnded { turn } => {
            if candidate.active_turn.as_ref() != Some(turn) {
                return Err(StateError::Invalid("ended turn is not active"));
            }
            if candidate.turn_order.last() == Some(&turn.initiative_entry) {
                candidate.game_time.round = turn
                    .round
                    .checked_add(1)
                    .ok_or(StateError::Invalid("round overflow"))?;
            }
            let participant = candidate
                .participants
                .get_mut(&turn.participant)
                .ok_or(StateError::Invalid("turn participant missing"))?;
            if participant.surprised {
                participant.economy.reaction_available = true;
            }
            participant.surprised = false;
            candidate.active_turn = None;
            candidate.game_time.turn = None;
        }
        EventPayload::ReactionSpent { participant } => {
            let participant = candidate
                .participants
                .get_mut(participant)
                .ok_or(StateError::Invalid("reaction participant missing"))?;
            if !participant.economy.reaction_available {
                return Err(StateError::Invalid("reaction is not available"));
            }
            participant.economy.reaction_available = false;
        }
        EventPayload::DecisionOpened { pending } | EventPayload::RollRequested { pending } => {
            if !matches!(
                candidate.phase,
                ScenePhase::Active { .. } | ScenePhase::InitiativeSetup { .. }
            ) {
                return Err(StateError::Invalid(
                    "pending window opened outside Active or InitiativeSetup",
                ));
            }
            pending.validate().map_err(StateError::Invalid)?;
            if !candidate.participants.contains_key(&pending.actor) {
                return Err(StateError::Invalid("pending actor is not a participant"));
            }
            if candidate.pending.len() >= MAX_CONTINUATION_DEPTH {
                return Err(StateError::Invalid("pending continuation stack is full"));
            }
            if candidate
                .pending
                .iter()
                .any(|existing| existing.id == pending.id)
            {
                return Err(StateError::Invalid("pending ID is already active"));
            }
            match (&event.payload, &pending.id) {
                (EventPayload::DecisionOpened { .. }, PendingResolutionId::Roll { .. })
                | (EventPayload::RollRequested { .. }, PendingResolutionId::Decision { .. })
                | (EventPayload::RollRequested { .. }, PendingResolutionId::Reaction { .. }) => {
                    return Err(StateError::Invalid("pending ID kind does not match event"));
                }
                _ => {}
            }
            candidate.pending.push(pending.clone());
            let resolution = pending.resolution_state();
            candidate.phase = match candidate.phase {
                ScenePhase::Active { .. } => ScenePhase::Active { resolution },
                ScenePhase::InitiativeSetup { .. } => ScenePhase::InitiativeSetup { resolution },
                _ => return Err(StateError::Invalid("pending phase is invalid")),
            };
        }
        EventPayload::DecisionResolved { decision, choice } => {
            let pending = candidate
                .current_pending()
                .cloned()
                .ok_or(StateError::Invalid("no pending decision"))?;
            if pending.decision_id() != Some(decision) {
                return Err(StateError::Invalid("resolved decision is not current"));
            }
            if pending.phase.as_str() != "order-tied-initiative"
                && event.metadata.actor.as_ref() != Some(&pending.actor)
            {
                return Err(StateError::Invalid("decision event actor mismatch"));
            }
            match choice {
                DecisionChoice::Selected { choice } => {
                    let descriptor = pending
                        .choices
                        .iter()
                        .find(|candidate| &candidate.id == choice)
                        .ok_or(StateError::Invalid("unknown decision choice"))?;
                    if !descriptor.available {
                        return Err(StateError::Invalid("selected choice is unavailable"));
                    }
                }
                DecisionChoice::Decline {} if !pending.allow_decline => {
                    return Err(StateError::Invalid("decision cannot be declined"));
                }
                DecisionChoice::Decline {} => {}
                DecisionChoice::InitiativeOrder { order } => {
                    if pending.phase.as_str() != "order-tied-initiative" {
                        return Err(StateError::Invalid("initiative order decision mismatch"));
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
                    let order_set = order
                        .iter()
                        .cloned()
                        .collect::<std::collections::BTreeSet<_>>();
                    let tied_set = tied
                        .iter()
                        .cloned()
                        .collect::<std::collections::BTreeSet<_>>();
                    if order.len() != order_set.len() || order_set != tied_set {
                        return Err(StateError::Invalid("invalid initiative tie order"));
                    }
                    candidate.initiative_tie_order = order.clone();
                }
            }
            candidate.pending.pop();
            let resolution = candidate
                .current_pending()
                .map(PendingResolution::resolution_state)
                .unwrap_or(ResolutionState::AwaitCommand);
            candidate.phase = match candidate.phase {
                ScenePhase::Active { .. } => ScenePhase::Active { resolution },
                ScenePhase::InitiativeSetup { .. } => ScenePhase::InitiativeSetup { resolution },
                _ => return Err(StateError::Invalid("decision phase is invalid")),
            };
        }
        EventPayload::RulingApplied { ruling } => {
            if event.metadata.target.as_ref() != Some(ruling.operation.participant()) {
                return Err(StateError::Invalid("ruling event target mismatch"));
            }
            if event.metadata.rule != ruling.source {
                return Err(StateError::Invalid("ruling event source mismatch"));
            }
            candidate.apply_ruling(ruling)?;
        }
    }
    candidate.last_sequence = event.metadata.sequence;
    candidate.last_command_id = Some(event.metadata.command_id);
    *state = candidate;
    Ok(())
}
