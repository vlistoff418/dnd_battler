use encounter_forge_combat_engine::{
    CommandSource, EncounterState, MovementMode, PendingResolutionId, ResolutionState,
    ResourceCost, ScenePhase,
};
use encounter_forge_domain::{
    ActionId, CoverDegree, EncounterId, GridPosition, ParticipantId, Revision,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ActionQuery.ts")]
pub struct ActionQuery {
    pub encounter_id: EncounterId,
    pub expected_revision: Revision,
    pub actor: Option<ParticipantId>,
    pub source: CommandSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "ActionCommandKind.ts")]
pub enum ActionCommandKind {
    AddParticipant,
    SetMap,
    PlaceParticipant,
    BeginInitiativeSetup,
    SetSurprised,
    RequestInitiativeRoll,
    StartEncounter,
    RequestRoll,
    SubmitRoll,
    Move,
    Dash,
    Attack,
    EndTurn,
    SpendReaction,
    Pause,
    Resume,
    Finish,
    ResolveDecision,
    ApplyRuling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "ActionAvailability.ts")]
pub enum ActionAvailability {
    Available,
    RequiresSelection,
    RequiresRuling,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export_to = "QueryReasonCode.ts")]
pub enum QueryReasonCode {
    InvalidPhase,
    RequiresSelection,
    RequiresRuling,
    NoPendingDecision,
    UnsupportedRule,
    MapNotSet,
    NotActiveParticipant,
    InsufficientMovement,
    MovementBlocked,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "SelectionRequirements.ts")]
pub struct SelectionRequirements {
    pub requires_actor: bool,
    pub requires_definition: bool,
    pub requires_target: bool,
    pub requires_path: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ActionOption.ts")]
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ActionOptions.ts")]
pub struct ActionOptions {
    pub revision: Revision,
    pub actions: Vec<ActionOption>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "MovementQuery.ts")]
pub struct MovementQuery {
    pub encounter_id: EncounterId,
    pub expected_revision: Revision,
    pub actor: ParticipantId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ReachableCell.ts")]
pub struct ReachableCell {
    pub position: GridPosition,
    pub cost_feet: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "MovementOptions.ts")]
pub struct MovementOptions {
    pub revision: Revision,
    pub status: ActionAvailability,
    pub reason_codes: Vec<QueryReasonCode>,
    pub cells: Vec<ReachableCell>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "MovementPreviewQuery.ts")]
pub struct MovementPreviewQuery {
    pub encounter_id: EncounterId,
    pub expected_revision: Revision,
    pub actor: ParticipantId,
    pub path: Vec<GridPosition>,
    pub mode: MovementMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "MovementPreviewStep.ts")]
pub struct MovementPreviewStep {
    pub from: GridPosition,
    pub to: GridPosition,
    pub cost_feet: u32,
    pub difficult: bool,
}

/// Pure preview (UI-04): never mutates state and never rolls dice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "MovementPreview.ts")]
pub struct MovementPreview {
    pub revision: Revision,
    pub status: ActionAvailability,
    pub reason_codes: Vec<QueryReasonCode>,
    pub steps: Vec<MovementPreviewStep>,
    pub total_cost_feet: u32,
    pub budget_feet: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "CoverQuery.ts")]
pub struct CoverQuery {
    pub encounter_id: EncounterId,
    pub expected_revision: Revision,
    pub attacker: ParticipantId,
    pub target: ParticipantId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "CoverStatus.ts")]
pub enum CoverStatus {
    /// The geometric helper found no wall or blocking cell on the ray. This is
    /// not a guarantee of visibility or absence of cover (spec §4.5).
    NoObstructionDetected,
    /// The helper cannot give an exact answer; the operator must decide.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export_to = "CoverReason.ts")]
pub enum CoverReason {
    RayCrossesObstruction,
    NoMapData,
    MissingPosition,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "CoverEstimate.ts")]
pub struct CoverEstimate {
    pub revision: Revision,
    pub status: CoverStatus,
    /// Never derived automatically in P0; reserved for operator-marked cover.
    pub degree: Option<CoverDegree>,
    pub reason_codes: Vec<CoverReason>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "TargetQuery.ts")]
pub struct TargetQuery {
    pub encounter_id: EncounterId,
    pub expected_revision: Revision,
    pub actor: ParticipantId,
    pub action: ActionId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "TargetOptions.ts")]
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
            let mut set_map = ActionOption::new(
                ActionCommandKind::SetMap,
                ActionAvailability::RequiresSelection,
            );
            set_map.selection.requires_definition = true;
            actions.push(set_map);
            let mut place = ActionOption::new(
                ActionCommandKind::PlaceParticipant,
                ActionAvailability::RequiresSelection,
            );
            place.selection.requires_target = true;
            actions.push(place);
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
                            let mut movement = ActionOption::new(
                                ActionCommandKind::Move,
                                if state.map().is_some() {
                                    ActionAvailability::RequiresSelection
                                } else {
                                    ActionAvailability::Unavailable
                                },
                            );
                            movement.selection.requires_actor = true;
                            movement.selection.requires_path = true;
                            if state.map().is_none() {
                                movement.reason_codes = vec![QueryReasonCode::MapNotSet];
                            }
                            actions.push(movement);
                            let dash = ActionOption::new(
                                ActionCommandKind::Dash,
                                if query.actor.as_ref().is_some_and(|actor| {
                                    state.participant(actor).is_some_and(|participant| {
                                        participant.economy.actions_remaining > 0
                                    })
                                }) {
                                    ActionAvailability::Available
                                } else {
                                    ActionAvailability::Unavailable
                                },
                            );
                            actions.push(dash);
                            let has_action = query.actor.as_ref().is_some_and(|actor| {
                                state.participant(actor).is_some_and(|participant| {
                                    participant.economy.actions_remaining > 0
                                })
                            });
                            let mut attack = ActionOption::new(
                                ActionCommandKind::Attack,
                                if has_action {
                                    ActionAvailability::RequiresSelection
                                } else {
                                    ActionAvailability::Unavailable
                                },
                            );
                            attack.selection.requires_target = true;
                            attack.selection.requires_definition = true;
                            actions.push(attack);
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

pub(crate) fn movement_options(
    state: &EncounterState,
    status: ActionAvailability,
    reason_codes: Vec<QueryReasonCode>,
    cells: Vec<ReachableCell>,
) -> MovementOptions {
    MovementOptions {
        revision: state.revision(),
        status,
        reason_codes,
        cells,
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

/// Real target list for an automated weapon attack profile (ATK-01/AT-31):
/// every other living participant whose footprint distance is verifiably
/// within the attack's maximum range. `None` when the action is not an
/// automated weapon attack, so callers can fall back to a ruling. Thrown
/// weapons use the greater of reach and long range for this listing.
pub(crate) fn weapon_targets(
    state: &EncounterState,
    actor: &ParticipantId,
    action: &ActionId,
) -> Option<TargetOptions> {
    let attacker = state.participant(actor)?;
    let profile = state
        .definition(attacker)?
        .attacks
        .iter()
        .find(|attack| &attack.id == action)?;
    if profile.support != encounter_forge_domain::SupportStatus::Automated {
        return None;
    }
    let max_range = if profile.kind == encounter_forge_domain::AttackKind::RangedWeapon {
        profile.long_range_feet?
    } else {
        profile
            .long_range_feet
            .map_or(profile.reach_feet, |long| long.max(profile.reach_feet))
    };
    let options = |status, reason_codes, targets| TargetOptions {
        revision: state.revision(),
        status,
        reason_codes,
        targets,
    };
    if attacker.position.is_none() {
        return Some(options(
            ActionAvailability::RequiresRuling,
            vec![QueryReasonCode::RequiresRuling],
            Vec::new(),
        ));
    }
    let targets = state
        .participants()
        .values()
        .filter(|participant| {
            participant.id != attacker.id
                && participant.life_state == encounter_forge_domain::LifeState::Alive
                && participant.position.is_some()
        })
        .filter(|participant| {
            encounter_forge_combat_engine::attack::distance_between(state, attacker, participant)
                .is_some_and(|distance| distance <= max_range)
        })
        .map(|participant| participant.id.clone())
        .collect();
    Some(options(ActionAvailability::Available, Vec::new(), targets))
}
