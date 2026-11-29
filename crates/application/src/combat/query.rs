use encounter_forge_combat_engine::{
    CommandSource, EncounterState, PendingResolutionId, ResolutionState, ResourceCost, ScenePhase,
};
use encounter_forge_domain::{ActionId, EncounterId, GridPosition, ParticipantId, Revision};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActionQuery {
    pub encounter_id: EncounterId,
    pub expected_revision: Revision,
    pub actor: Option<ParticipantId>,
    pub source: CommandSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ActionCommandKind {
    AddParticipant,
    BeginInitiativeSetup,
    SetSurprised,
    RequestInitiativeRoll,
    StartEncounter,
    RequestRoll,
    SubmitRoll,
    EndTurn,
    SpendReaction,
    Pause,
    Resume,
    Finish,
    ResolveDecision,
    ApplyRuling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ActionAvailability {
    Available,
    RequiresSelection,
    RequiresRuling,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum QueryReasonCode {
    InvalidPhase,
    RequiresSelection,
    RequiresRuling,
    NoPendingDecision,
    UnsupportedRule,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SelectionRequirements {
    pub requires_actor: bool,
    pub requires_definition: bool,
    pub requires_target: bool,
    pub requires_path: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActionOption {
    pub command: ActionCommandKind,
    pub status: ActionAvailability,
    pub reason_codes: Vec<QueryReasonCode>,
    pub costs: Vec<ResourceCost>,
    pub restrictions: Vec<String>,
    pub selection: SelectionRequirements,
}

impl ActionOption {
    fn new(command: ActionCommandKind, status: ActionAvailability) -> Self {
        let reason_codes = match status {
            ActionAvailability::RequiresSelection => vec![QueryReasonCode::RequiresSelection],
            ActionAvailability::RequiresRuling => vec![QueryReasonCode::RequiresRuling],
            _ => Vec::new(),
        };
        Self {
            command,
            status,
            reason_codes,
            costs: Vec::new(),
            restrictions: Vec::new(),
            selection: SelectionRequirements::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActionOptions {
    pub revision: Revision,
    pub actions: Vec<ActionOption>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MovementQuery {
    pub encounter_id: EncounterId,
    pub expected_revision: Revision,
    pub actor: ParticipantId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MovementOptions {
    pub revision: Revision,
    pub status: ActionAvailability,
    pub reason_codes: Vec<QueryReasonCode>,
    pub cells: Vec<GridPosition>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetQuery {
    pub encounter_id: EncounterId,
    pub expected_revision: Revision,
    pub actor: ParticipantId,
    pub action: ActionId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetOptions {
    pub revision: Revision,
    pub status: ActionAvailability,
    pub reason_codes: Vec<QueryReasonCode>,
    pub targets: Vec<ParticipantId>,
}

pub(crate) fn legal_actions(state: &EncounterState, query: &ActionQuery) -> ActionOptions {
    let mut actions = Vec::new();
    match state.phase() {
        ScenePhase::Setup => {
            let mut add = ActionOption::new(
                ActionCommandKind::AddParticipant,
                ActionAvailability::RequiresSelection,
            );
            add.selection.requires_definition = true;
            actions.push(add);
            let mut surprise = ActionOption::new(
                ActionCommandKind::SetSurprised,
                ActionAvailability::RequiresSelection,
            );
            surprise.selection.requires_target = true;
            actions.push(surprise);
            actions.push(ActionOption::new(
                ActionCommandKind::BeginInitiativeSetup,
                ActionAvailability::Available,
            ));
        }
        ScenePhase::InitiativeSetup { resolution } => match resolution {
            ResolutionState::AwaitCommand => {
                let mut surprise = ActionOption::new(
                    ActionCommandKind::SetSurprised,
                    ActionAvailability::RequiresSelection,
                );
                surprise.selection.requires_target = true;
                actions.push(surprise);
                let mut initiative = ActionOption::new(
                    ActionCommandKind::RequestInitiativeRoll,
                    ActionAvailability::RequiresSelection,
                );
                initiative.selection.requires_target = true;
                actions.push(initiative);
                actions.push(ActionOption::new(
                    ActionCommandKind::StartEncounter,
                    ActionAvailability::Available,
                ));
            }
            ResolutionState::AwaitRoll { .. } => actions.push(ActionOption::new(
                ActionCommandKind::SubmitRoll,
                ActionAvailability::RequiresSelection,
            )),
            ResolutionState::AwaitDecision { .. } | ResolutionState::AwaitReaction { .. } => {
                actions.push(ActionOption::new(
                    ActionCommandKind::ResolveDecision,
                    ActionAvailability::RequiresSelection,
                ));
            }
            _ => {}
        },
        ScenePhase::Active { resolution } => {
            actions.push(ActionOption::new(
                ActionCommandKind::Pause,
                ActionAvailability::Available,
            ));
            let mut ruling = ActionOption::new(
                ActionCommandKind::ApplyRuling,
                ActionAvailability::RequiresSelection,
            );
            ruling.selection.requires_target = true;
            actions.push(ruling);
            match resolution {
                ResolutionState::AwaitCommand => {
                    if let Some(turn) = state.active_turn() {
                        if query.actor.as_ref() == Some(&turn.participant) {
                            let mut request_roll = ActionOption::new(
                                ActionCommandKind::RequestRoll,
                                ActionAvailability::RequiresSelection,
                            );
                            request_roll.selection.requires_actor = true;
                            actions.push(request_roll);
                            actions.push(ActionOption::new(
                                ActionCommandKind::EndTurn,
                                ActionAvailability::Available,
                            ));
                        }
                        if query.actor.as_ref() == Some(&turn.participant)
                            || query.actor.as_ref().is_some_and(|actor| {
                                state.participant(actor).is_some_and(|participant| {
                                    participant.economy.reaction_available
                                })
                            })
                        {
                            let mut reaction = ActionOption::new(
                                ActionCommandKind::SpendReaction,
                                ActionAvailability::RequiresSelection,
                            );
                            reaction.selection.requires_actor = true;
                            actions.push(reaction);
                        }
                    }
                }
                ResolutionState::AwaitRoll { .. } => actions.push(ActionOption::new(
                    ActionCommandKind::SubmitRoll,
                    ActionAvailability::RequiresSelection,
                )),
                _ => {}
            }
            if matches!(
                resolution,
                ResolutionState::AwaitDecision { .. } | ResolutionState::AwaitReaction { .. }
            ) && query.actor.as_ref().is_some_and(|actor| {
                state.current_pending().is_some_and(|pending| {
                    matches!(
                        pending.id,
                        PendingResolutionId::Decision { .. } | PendingResolutionId::Reaction { .. }
                    ) && &pending.actor == actor
                })
            }) {
                let mut resolve = ActionOption::new(
                    ActionCommandKind::ResolveDecision,
                    ActionAvailability::RequiresSelection,
                );
                resolve.selection.requires_actor = true;
                actions.push(resolve);
            }
        }
        ScenePhase::Paused { .. } => {
            actions.push(ActionOption::new(
                ActionCommandKind::Resume,
                ActionAvailability::Available,
            ));
            actions.push(ActionOption::new(
                ActionCommandKind::Finish,
                ActionAvailability::Available,
            ));
            let mut ruling = ActionOption::new(
                ActionCommandKind::ApplyRuling,
                ActionAvailability::RequiresSelection,
            );
            ruling.selection.requires_target = true;
            actions.push(ruling);
        }
        ScenePhase::Finished => {}
    }
    if matches!(state.phase(), ScenePhase::Active { .. }) {
        actions.push(ActionOption::new(
            ActionCommandKind::Finish,
            ActionAvailability::Available,
        ));
    }
    ActionOptions {
        revision: state.revision(),
        actions,
    }
}

pub(crate) fn unsupported_movement(state: &EncounterState) -> MovementOptions {
    MovementOptions {
        revision: state.revision(),
        status: ActionAvailability::RequiresRuling,
        reason_codes: vec![QueryReasonCode::UnsupportedRule],
        cells: Vec::new(),
    }
}

pub(crate) fn unsupported_targets(state: &EncounterState) -> TargetOptions {
    TargetOptions {
        revision: state.revision(),
        status: ActionAvailability::RequiresRuling,
        reason_codes: vec![QueryReasonCode::UnsupportedRule],
        targets: Vec::new(),
    }
}
