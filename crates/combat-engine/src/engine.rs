use std::collections::BTreeMap;

use encounter_forge_domain::{
    CommandId, CreatureDefinition, DecisionId, DefinitionId, DefinitionRevision, EffectId,
    EffectInstance, EncounterId, EncounterParticipant, EventId, EventSequence, ParticipantId,
    Revision, RulesetRef,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    COMBAT_CONTRACT_VERSION, CombatCommand, CombatEvent, CombatSnapshot, CommandEnvelope,
    CommandRejection, DecisionChoice, DecisionContext, ENCOUNTER_SCHEMA_VERSION,
    EVENT_SCHEMA_VERSION, EventMetadata, EventPayload, GameTime, MAX_CONTINUATION_DEPTH,
    PendingResolution, PendingResolutionId, RejectionCode, ResolutionState, Ruling,
    RulingOperation, ScenePhase,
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
    participants: BTreeMap<ParticipantId, EncounterParticipant>,
    definitions: BTreeMap<DefinitionId, BTreeMap<DefinitionRevision, CreatureDefinition>>,
    effects: BTreeMap<EffectId, EffectInstance>,
    pending: Vec<PendingResolution>,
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
            participants: BTreeMap::new(),
            definitions: BTreeMap::new(),
            effects: BTreeMap::new(),
            pending: Vec::new(),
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

    pub fn phase(&self) -> &ScenePhase {
        &self.phase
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
            participants: self.participants.values().cloned().collect(),
            definitions: self
                .definitions
                .values()
                .flat_map(|versions| versions.values().cloned())
                .collect(),
            effects: self.effects.values().cloned().collect(),
            pending: self.pending.clone(),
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
            (ScenePhase::Setup, ScenePhase::InitiativeSetup)
            | (ScenePhase::InitiativeSetup, ScenePhase::Active { .. })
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
    if command.contract_version != COMBAT_CONTRACT_VERSION {
        return Err(rejection(
            RejectionCode::UnsupportedContractVersion,
            "unsupported combat contract version",
        ));
    }
    if &command.encounter_id != current.id() {
        return Err(rejection(
            RejectionCode::EncounterMismatch,
            "command encounter does not match the scene",
        ));
    }
    if let Some(actor) = &command.actor
        && !current.participants.contains_key(actor)
    {
        return Err(rejection(
            RejectionCode::UnknownActor,
            "command actor is not a participant",
        ));
    }

    let planned = plan(current, command).map_err(ExecuteError::Rejected)?;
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

fn plan(
    current: &EncounterState,
    command: &CommandEnvelope,
) -> Result<Vec<EventPayload>, CommandRejection> {
    let event = match &command.payload {
        CombatCommand::AddParticipant { participant } => {
            if current.phase != ScenePhase::Setup {
                return Err(rejection_inner(
                    RejectionCode::InvalidPhase,
                    "participants can only be added during Setup",
                ));
            }
            if current.participants.contains_key(&participant.id) {
                return Err(rejection_inner(
                    RejectionCode::DuplicateParticipant,
                    "participant ID already exists",
                ));
            }
            participant.validate().map_err(|_| {
                rejection_inner(RejectionCode::InvalidParticipant, "invalid participant")
            })?;
            let definition = current
                .definitions
                .get(&participant.definition.id)
                .and_then(|versions| versions.get(&participant.definition.revision))
                .ok_or_else(|| {
                    rejection_inner(
                        RejectionCode::UnknownDefinition,
                        "participant definition revision is not pinned",
                    )
                })?;
            if participant.definition != definition.versioned_ref() {
                return Err(rejection_inner(
                    RejectionCode::UnknownDefinition,
                    "participant definition reference does not match",
                ));
            }
            EventPayload::ParticipantAdded {
                participant: participant.clone(),
            }
        }
        CombatCommand::BeginInitiativeSetup {} => {
            if current.phase != ScenePhase::Setup {
                return Err(rejection_inner(
                    RejectionCode::InvalidPhase,
                    "initiative setup requires Setup",
                ));
            }
            EventPayload::ScenePhaseChanged {
                from: ScenePhase::Setup,
                to: ScenePhase::InitiativeSetup,
            }
        }
        CombatCommand::Pause {} => match current.phase() {
            ScenePhase::Active { resolution } => EventPayload::ScenePhaseChanged {
                from: current.phase.clone(),
                to: ScenePhase::Paused {
                    resolution: resolution.clone(),
                },
            },
            _ => {
                return Err(rejection_inner(
                    RejectionCode::InvalidPhase,
                    "pause requires an active encounter",
                ));
            }
        },
        CombatCommand::Resume {} => match current.phase() {
            ScenePhase::Paused { resolution } => EventPayload::ScenePhaseChanged {
                from: current.phase.clone(),
                to: ScenePhase::Active {
                    resolution: resolution.clone(),
                },
            },
            _ => {
                return Err(rejection_inner(
                    RejectionCode::InvalidPhase,
                    "resume requires a paused encounter",
                ));
            }
        },
        CombatCommand::Finish {} => match current.phase() {
            ScenePhase::Active { .. } | ScenePhase::Paused { .. } => {
                EventPayload::ScenePhaseChanged {
                    from: current.phase.clone(),
                    to: ScenePhase::Finished,
                }
            }
            _ => {
                return Err(rejection_inner(
                    RejectionCode::InvalidPhase,
                    "finish requires an active or paused encounter",
                ));
            }
        },
        CombatCommand::ResolveDecision { decision, choice } => {
            let ScenePhase::Active { resolution } = current.phase() else {
                return Err(rejection_inner(
                    RejectionCode::InvalidPhase,
                    "decisions can only be resolved in an active encounter",
                ));
            };
            let pending = current.current_pending().ok_or_else(|| {
                rejection_inner(RejectionCode::DecisionNotPending, "no pending decision")
            })?;
            if pending.decision_id() != Some(decision) || pending.resolution_state() != *resolution
            {
                return Err(rejection_inner(
                    RejectionCode::DecisionNotPending,
                    "decision is closed, stale, or not at the top of the continuation stack",
                ));
            }
            if command.actor.as_ref() != Some(&pending.actor) {
                return Err(rejection_inner(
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
                        .ok_or_else(|| {
                            rejection_inner(RejectionCode::InvalidChoice, "unknown choice ID")
                        })?;
                    if !descriptor.available {
                        return Err(rejection_inner(
                            RejectionCode::InvalidChoice,
                            "choice is unavailable",
                        ));
                    }
                }
                DecisionChoice::Decline if !pending.allow_decline => {
                    return Err(rejection_inner(
                        RejectionCode::InvalidChoice,
                        "this decision cannot be declined",
                    ));
                }
                DecisionChoice::Decline => {}
            }
            EventPayload::DecisionResolved {
                decision: decision.clone(),
                choice: choice.clone(),
            }
        }
        CombatCommand::ApplyRuling { ruling } => {
            if current.phase == ScenePhase::Finished {
                return Err(rejection_inner(
                    RejectionCode::InvalidPhase,
                    "finished encounters are read-only",
                ));
            }
            if ruling.reason.trim().is_empty() || ruling.reason.chars().count() > 4096 {
                return Err(rejection_inner(
                    RejectionCode::InvalidRuling,
                    "ruling reason must contain 1 to 4096 Unicode characters",
                ));
            }
            let target = current
                .participants
                .get(ruling.operation.participant())
                .ok_or_else(|| {
                    rejection_inner(
                        RejectionCode::UnknownActor,
                        "ruling target is not a participant",
                    )
                })?;
            match &ruling.operation {
                RulingOperation::SetCurrentHitPoints { value, .. } => {
                    let mut candidate = target.hp.clone();
                    candidate.set_current(*value).map_err(|_| {
                        rejection_inner(RejectionCode::InvalidRuling, "invalid HP ruling")
                    })?;
                }
                RulingOperation::SetResourceCharges {
                    resource, value, ..
                } => {
                    let mut candidate = *target.resources.get(resource).ok_or_else(|| {
                        rejection_inner(RejectionCode::UnknownResource, "unknown resource ID")
                    })?;
                    candidate.set_current(*value).map_err(|_| {
                        rejection_inner(RejectionCode::InvalidRuling, "invalid resource ruling")
                    })?;
                }
            }
            EventPayload::RulingApplied {
                ruling: ruling.clone(),
            }
        }
    };
    Ok(vec![event])
}

fn rejection<E>(code: RejectionCode, details: &'static str) -> ExecuteError<E> {
    ExecuteError::Rejected(CommandRejection::new(code, details))
}

fn rejection_inner(code: RejectionCode, details: &'static str) -> CommandRejection {
    CommandRejection::new(code, details)
}

fn event_target(event: &EventPayload) -> Option<ParticipantId> {
    match event {
        EventPayload::ParticipantAdded { participant } => Some(participant.id.clone()),
        EventPayload::DecisionOpened { pending } | EventPayload::RollRequested { pending } => {
            Some(pending.actor.clone())
        }
        EventPayload::RulingApplied { ruling } => Some(ruling.operation.participant().clone()),
        EventPayload::ScenePhaseChanged { .. } | EventPayload::DecisionResolved { .. } => None,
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
            candidate.insert_participant(participant.as_ref().clone())?;
        }
        EventPayload::ScenePhaseChanged { from, to } => {
            if &candidate.phase != from || !EncounterState::validate_transition(from, to) {
                return Err(StateError::Invalid("illegal scene phase transition"));
            }
            candidate.phase = to.clone();
        }
        EventPayload::DecisionOpened { pending } | EventPayload::RollRequested { pending } => {
            let ScenePhase::Active { .. } = candidate.phase else {
                return Err(StateError::Invalid("pending window opened outside Active"));
            };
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
            candidate.phase = ScenePhase::Active {
                resolution: pending.resolution_state(),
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
            if event.metadata.actor.as_ref() != Some(&pending.actor) {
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
                DecisionChoice::Decline if !pending.allow_decline => {
                    return Err(StateError::Invalid("decision cannot be declined"));
                }
                DecisionChoice::Decline => {}
            }
            candidate.pending.pop();
            let resolution = candidate
                .current_pending()
                .map(PendingResolution::resolution_state)
                .unwrap_or(ResolutionState::AwaitCommand);
            candidate.phase = ScenePhase::Active { resolution };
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
