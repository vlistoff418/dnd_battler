use std::collections::BTreeSet;

use encounter_forge_domain::{
    ActionId, CausationId, ChoiceId, CommandId, ControllerId, CorrelationId, DecisionId,
    EncounterId, EncounterParticipant, EventId, EventSequence, GridPosition, HandlerPhaseId,
    LocalizedText, MapDefinition, ParticipantId, ResourceId, Revision, RollRequestId,
    RuleHandlerRef, RuleSourceRef, RulesetRef, TurnId,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::dice::{RecordedRoll, RollRequestInput, RollSubmission};

pub const COMBAT_CONTRACT_VERSION: u16 = 1;
pub const ENCOUNTER_SCHEMA_VERSION: u16 = 1;
pub const EVENT_SCHEMA_VERSION: u16 = 1;
pub const MAX_CONTINUATION_DEPTH: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "CommandEnvelope.ts")]
pub struct CommandEnvelope {
    pub contract_version: u16,
    pub command_id: CommandId,
    pub encounter_id: EncounterId,
    pub expected_revision: Revision,
    pub actor: Option<ParticipantId>,
    pub source: CommandSource,
    pub correlation_id: CorrelationId,
    pub payload: CombatCommand,
}

#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS,
)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "CommandSource.ts")]
pub enum CommandSource {
    Human { controller_id: ControllerId },
    Test { controller_id: ControllerId },
}

impl CommandSource {
    pub fn controller_id(&self) -> &ControllerId {
        match self {
            Self::Human { controller_id } | Self::Test { controller_id } => controller_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "CombatCommand.ts")]
pub enum CombatCommand {
    /// Setup command; definitions are pinned in the initial scene, not imported by this command.
    AddParticipant {
        participant: Box<EncounterParticipant>,
    },
    /// Setup command; pins the scene map and validates already placed tokens.
    SetMap {
        map: Box<MapDefinition>,
    },
    /// Setup placement of a token on the grid (UI-01); legality is validated.
    PlaceParticipant {
        participant: ParticipantId,
        position: GridPosition,
    },
    BeginInitiativeSetup {},
    SetSurprised {
        participant: ParticipantId,
        surprised: bool,
    },
    RequestInitiativeRoll {
        participants: Vec<ParticipantId>,
    },
    StartEncounter {},
    RequestRoll {
        roll: RollRequestInput,
    },
    SubmitRoll {
        submission: RollSubmission,
    },
    /// Voluntary movement of the active participant along an explicit anchor
    /// path. The engine revalidates every step and the movement budget.
    Move {
        path: Vec<GridPosition>,
        mode: MovementMode,
    },
    /// Dash action: spend the action, gain movement equal to the walk speed.
    Dash {},
    /// Attack action: one ordinary weapon attack against a target (ATK-01).
    /// Advantage/disadvantage sources are declared, never stacked into 3d20.
    Attack {
        attack: ActionId,
        target: ParticipantId,
        ability_choice: Option<encounter_forge_domain::Ability>,
        two_handed: bool,
        thrown: bool,
        advantage_sources: Vec<String>,
        disadvantage_sources: Vec<String>,
    },
    EndTurn {},
    SpendReaction {
        participant: ParticipantId,
    },
    Pause {},
    Resume {},
    Finish {},
    ResolveDecision {
        decision: DecisionId,
        choice: DecisionChoice,
    },
    /// A privileged, explicit manual operation. It is not a general state-edit API.
    ApplyRuling {
        ruling: Ruling,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "DecisionChoice.ts")]
pub enum DecisionChoice {
    Selected { choice: ChoiceId },
    Decline {},
    InitiativeOrder { order: Vec<ParticipantId> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "Ruling.ts")]
pub struct Ruling {
    pub reason: String,
    pub source: Option<RuleSourceRef>,
    pub operation: RulingOperation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "RulingOperation.ts")]
pub enum RulingOperation {
    SetCurrentHitPoints {
        participant: ParticipantId,
        value: u32,
    },
    SetResourceCharges {
        participant: ParticipantId,
        resource: ResourceId,
        value: u32,
    },
}

impl RulingOperation {
    pub fn participant(&self) -> &ParticipantId {
        match self {
            Self::SetCurrentHitPoints { participant, .. }
            | Self::SetResourceCharges { participant, .. } => participant,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "MovementMode.ts")]
pub enum MovementMode {
    Walk,
    Fly,
    Swim,
    Climb,
    Burrow,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "GameTime.ts")]
pub struct GameTime {
    pub round: u32,
    pub turn: Option<TurnId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "InitiativeEntry.ts")]
pub struct InitiativeEntry {
    pub id: encounter_forge_domain::InitiativeEntryId,
    pub participant: ParticipantId,
    pub total: i32,
    pub natural_face: Option<u16>,
    pub roll_request: RollRequestId,
    pub grouped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ActiveTurn.ts")]
pub struct ActiveTurn {
    pub id: TurnId,
    pub participant: ParticipantId,
    pub initiative_entry: encounter_forge_domain::InitiativeEntryId,
    pub round: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "EventMetadata.ts")]
pub struct EventMetadata {
    pub schema_version: u16,
    pub event_id: EventId,
    pub sequence: EventSequence,
    pub revision: Revision,
    pub encounter_id: EncounterId,
    pub command_id: CommandId,
    pub correlation_id: CorrelationId,
    pub causation_id: Option<CausationId>,
    pub actor: Option<ParticipantId>,
    pub target: Option<ParticipantId>,
    pub game_time: GameTime,
    pub rule: Option<RuleSourceRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "CombatEvent.ts")]
pub struct CombatEvent {
    pub metadata: EventMetadata,
    pub payload: EventPayload,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "EventPayload.ts")]
pub enum EventPayload {
    ParticipantAdded {
        participant: Box<EncounterParticipant>,
    },
    MapSet {
        map: Box<MapDefinition>,
    },
    ParticipantPlaced {
        participant: ParticipantId,
        position: GridPosition,
    },
    MovementCompleted {
        participant: ParticipantId,
        mode: MovementMode,
        from: GridPosition,
        path: Vec<GridPosition>,
        feet_spent: u32,
    },
    Dashed {
        participant: ParticipantId,
        added_feet: u32,
    },
    /// Attack declared and its costs (action, ammunition) committed.
    AttackDeclared {
        attacker: ParticipantId,
        attack: ActionId,
        target: ParticipantId,
        mode: crate::AdvantageMode,
        advantage_sources: Vec<String>,
        disadvantage_sources: Vec<String>,
        ability_choice: Option<encounter_forge_domain::Ability>,
        two_handed: bool,
        thrown: bool,
        bonus: i32,
        target_ac: i32,
        ammunition: Option<ResourceId>,
    },
    AttackHit {
        attacker: ParticipantId,
        attack: ActionId,
        target: ParticipantId,
        critical: bool,
        attack_roll: RollRequestId,
    },
    /// Typed damage after defenses, applied to temporary then current HP.
    DamageApplied {
        target: ParticipantId,
        attack: ActionId,
        attack_roll: RollRequestId,
        damage_roll: RollRequestId,
        critical: bool,
        two_handed: bool,
        components: Vec<AppliedDamage>,
        temporary_absorbed: u32,
        hit_points_lost: u32,
        resulting_temporary: u32,
        resulting_current: u32,
        life_state: encounter_forge_domain::LifeState,
    },
    AttackResolved {
        attacker: ParticipantId,
        attack: ActionId,
        target: ParticipantId,
        attack_roll: RollRequestId,
        outcome: AttackOutcome,
    },
    ScenePhaseChanged {
        from: ScenePhase,
        to: ScenePhase,
    },
    ParticipantSurpriseSet {
        participant: ParticipantId,
        surprised: bool,
    },
    RollResolved {
        roll: RecordedRoll,
    },
    InitiativeRecorded {
        entry: InitiativeEntry,
    },
    EncounterStarted {
        round: u32,
        order: Vec<encounter_forge_domain::InitiativeEntryId>,
    },
    TurnStarted {
        turn: ActiveTurn,
        economy: encounter_forge_domain::ActionEconomyState,
        surprised: bool,
    },
    TurnEnded {
        turn: ActiveTurn,
    },
    ReactionSpent {
        participant: ParticipantId,
    },
    DecisionOpened {
        pending: PendingResolution,
    },
    RollRequested {
        pending: PendingResolution,
    },
    DecisionResolved {
        decision: DecisionId,
        choice: DecisionChoice,
    },
    RulingApplied {
        ruling: Ruling,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "ResolutionState.ts")]
pub enum ResolutionState {
    AwaitCommand,
    Resolving {
        handler: RuleHandlerRef,
        phase: HandlerPhaseId,
    },
    AwaitRoll {
        request: RollRequestId,
    },
    AwaitDecision {
        decision: DecisionId,
    },
    AwaitReaction {
        decision: DecisionId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "ScenePhase.ts")]
pub enum ScenePhase {
    Setup,
    InitiativeSetup { resolution: ResolutionState },
    Active { resolution: ResolutionState },
    Paused { resolution: ResolutionState },
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "AppliedDefense.ts")]
pub enum AppliedDefense {
    None,
    Resistance,
    Vulnerability,
    Immunity,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "AppliedDamage.ts")]
pub struct AppliedDamage {
    pub damage_type: encounter_forge_domain::DamageType,
    pub raw_amount: i32,
    pub defense: AppliedDefense,
    pub final_amount: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "AttackOutcome.ts")]
pub enum AttackOutcome {
    Hit,
    CriticalHit,
    Miss,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ResourceCost.ts")]
pub struct ResourceCost {
    pub resource: ResourceId,
    pub amount: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ChoiceDescriptor.ts")]
pub struct ChoiceDescriptor {
    pub id: ChoiceId,
    pub label: LocalizedText,
    pub available: bool,
    pub reason_code: Option<String>,
    pub costs: Vec<ResourceCost>,
    pub restrictions: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "DecisionKind.ts")]
pub enum DecisionKind {
    Target,
    Reaction,
    Ruling,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "PendingResolutionId.ts")]
pub enum PendingResolutionId {
    Roll { request: RollRequestId },
    Decision { decision: DecisionId },
    Reaction { decision: DecisionId },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "ContinuationOperand.ts")]
pub enum ContinuationOperand {
    Participant { participant: ParticipantId },
    Action { action: ActionId },
    Resource { resource: ResourceId },
    Position { position: GridPosition },
    Roll { request: RollRequestId },
    Integer { value: i32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ContinuationFrame.ts")]
pub struct ContinuationFrame {
    pub handler: RuleHandlerRef,
    pub phase: HandlerPhaseId,
    pub operands: Vec<ContinuationOperand>,
}

/// Serializable continuation; no closure, future, UI reference, or hidden RNG.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "PendingResolution.ts")]
pub struct PendingResolution {
    pub id: PendingResolutionId,
    pub actor: ParticipantId,
    pub active_turn: Option<TurnId>,
    pub handler: RuleHandlerRef,
    pub phase: HandlerPhaseId,
    pub operands: Vec<ContinuationOperand>,
    pub stack: Vec<ContinuationFrame>,
    pub roll_request: Option<crate::dice::RollRequest>,
    pub decision_kind: Option<DecisionKind>,
    pub allow_decline: bool,
    pub choices: Vec<ChoiceDescriptor>,
    pub prompt: LocalizedText,
}

impl PendingResolution {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.stack.len() > MAX_CONTINUATION_DEPTH {
            return Err("continuation stack exceeds the technical depth limit");
        }
        match &self.id {
            PendingResolutionId::Roll { request } => {
                let Some(roll_request) = &self.roll_request else {
                    return Err("roll continuations require the roll request");
                };
                if &roll_request.id != request {
                    return Err("roll continuation request ID mismatch");
                }
                roll_request
                    .validate()
                    .map_err(|_| "invalid roll request")?;
                if self.decision_kind.is_some() || !self.choices.is_empty() {
                    return Err("roll continuations cannot contain decision choices");
                }
            }
            PendingResolutionId::Decision { .. } | PendingResolutionId::Reaction { .. } => {
                if self.roll_request.is_some() {
                    return Err("decision continuations cannot contain a roll request");
                }
                if self.decision_kind.is_none() {
                    return Err("decision continuations require a decision kind");
                }
                let mut ids = BTreeSet::new();
                if self
                    .choices
                    .iter()
                    .any(|choice| !ids.insert(choice.id.clone()))
                {
                    return Err("decision choices must have unique IDs");
                }
            }
        }
        Ok(())
    }

    pub fn decision_id(&self) -> Option<&DecisionId> {
        match &self.id {
            PendingResolutionId::Decision { decision }
            | PendingResolutionId::Reaction { decision } => Some(decision),
            PendingResolutionId::Roll { .. } => None,
        }
    }

    pub fn resolution_state(&self) -> ResolutionState {
        match &self.id {
            PendingResolutionId::Roll { request } => ResolutionState::AwaitRoll {
                request: request.clone(),
            },
            PendingResolutionId::Decision { decision } => ResolutionState::AwaitDecision {
                decision: decision.clone(),
            },
            PendingResolutionId::Reaction { decision } => ResolutionState::AwaitReaction {
                decision: decision.clone(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "DecisionContext.ts")]
pub struct DecisionContext {
    pub id: DecisionId,
    pub revision: Revision,
    pub actor: ParticipantId,
    pub active_turn: Option<TurnId>,
    pub kind: DecisionKind,
    pub choices: Vec<ChoiceDescriptor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "CommandOutcome.ts")]
pub enum CommandOutcome {
    Accepted {
        revision: Revision,
        events: Vec<CombatEvent>,
        pending: Vec<PendingResolution>,
    },
    Rejected {
        code: RejectionCode,
        details: String,
        current_revision: Revision,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export_to = "RejectionCode.ts")]
pub enum RejectionCode {
    UnsupportedContractVersion,
    EncounterMismatch,
    UnknownActor,
    Unauthorized,
    RevisionConflict,
    CommandIdConflict,
    InvalidPhase,
    DuplicateParticipant,
    UnknownDefinition,
    InvalidDefinition,
    InvalidParticipant,
    DecisionNotPending,
    DecisionActorMismatch,
    InvalidChoice,
    UnknownResource,
    InvalidRuling,
    InvalidInitiative,
    TieDecisionRequired,
    RollNotPending,
    InvalidRoll,
    RollInputIncomplete,
    AutoRollUnavailable,
    RollPolicyDenied,
    NotYourTurn,
    NoPendingResolution,
    InsufficientResource,
    MapNotSet,
    InvalidMap,
    MovementBlocked,
    InsufficientMovement,
    InvalidTarget,
    OutOfRange,
    InvalidAttack,
    RequiresRuling,
    StateOverflow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandRejection {
    pub code: RejectionCode,
    pub details: &'static str,
}

impl CommandRejection {
    pub const fn new(code: RejectionCode, details: &'static str) -> Self {
        Self { code, details }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "CombatSnapshot.ts")]
pub struct CombatSnapshot {
    pub encounter_id: EncounterId,
    pub ruleset: RulesetRef,
    pub schema_version: u16,
    pub revision: Revision,
    pub last_sequence: EventSequence,
    pub phase: ScenePhase,
    pub map: Option<MapDefinition>,
    pub participants: Vec<encounter_forge_domain::EncounterParticipant>,
    pub definitions: Vec<encounter_forge_domain::CreatureDefinition>,
    pub effects: Vec<encounter_forge_domain::EffectInstance>,
    pub pending: Vec<PendingResolution>,
    pub roll_results: Vec<RecordedRoll>,
    pub initiative: Vec<InitiativeEntry>,
    pub turn_order: Vec<encounter_forge_domain::InitiativeEntryId>,
    pub active_turn: Option<ActiveTurn>,
    pub game_time: GameTime,
    pub canonical_hash: String,
}
