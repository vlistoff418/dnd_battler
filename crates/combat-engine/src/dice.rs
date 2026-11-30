use std::collections::BTreeSet;

use encounter_forge_domain::{ParticipantId, RollContextId, RollRequestId, RuleId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS,
)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "RollKind.ts")]
pub enum RollKind {
    Initiative,
    Attack,
    Save,
    Check,
    Damage,
    Heal,
    Concentration,
    DeathSave,
    Recharge,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "AdvantageMode.ts")]
pub enum AdvantageMode {
    Normal,
    Advantage,
    Disadvantage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "DiceGroup.ts")]
pub struct DiceGroup {
    pub sides: u16,
    pub count: u16,
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "RollModifier.ts")]
pub struct RollModifier {
    pub value: i32,
    pub source: Option<RuleId>,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "RollRequest.ts")]
pub struct RollRequest {
    pub id: RollRequestId,
    pub context_id: RollContextId,
    pub participant_id: ParticipantId,
    /// Additional subjects share one recorded roll, used only for identical grouped monsters.
    pub subjects: Vec<ParticipantId>,
    pub kind: RollKind,
    pub groups: Vec<DiceGroup>,
    pub modifiers: Vec<RollModifier>,
    pub advantage: AdvantageMode,
    pub requires_natural_face: bool,
    pub target_number: Option<i32>,
}

impl RollRequest {
    pub fn validate(&self) -> Result<(), RollResolutionError> {
        if self.groups.is_empty() || self.groups.len() > 16 {
            return Err(RollResolutionError::InvalidRequest);
        }
        if self.subjects.is_empty() || self.subjects.len() > 64 {
            return Err(RollResolutionError::InvalidRequest);
        }
        let mut subjects = BTreeSet::new();
        if !self
            .subjects
            .iter()
            .all(|subject| subjects.insert(subject.clone()))
        {
            return Err(RollResolutionError::InvalidRequest);
        }
        if !subjects.contains(&self.participant_id) {
            return Err(RollResolutionError::InvalidRequest);
        }
        if self.modifiers.len() > 32 {
            return Err(RollResolutionError::InvalidRequest);
        }
        for group in &self.groups {
            if group.count == 0 || group.count > 64 || group.sides < 2 {
                return Err(RollResolutionError::InvalidRequest);
            }
        }
        if self.advantage != AdvantageMode::Normal {
            let d20_groups = self
                .groups
                .iter()
                .filter(|group| group.sides == 20)
                .collect::<Vec<_>>();
            if d20_groups.len() != 1 || d20_groups[0].count != 2 {
                return Err(RollResolutionError::InvalidRequest);
            }
        }
        Ok(())
    }

    pub fn modifier_total(&self) -> Result<i32, RollResolutionError> {
        self.modifiers.iter().try_fold(0_i32, |total, modifier| {
            total
                .checked_add(modifier.value)
                .ok_or(RollResolutionError::ArithmeticOverflow)
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "RollRequestInput.ts")]
pub struct RollRequestInput {
    pub participant_id: ParticipantId,
    pub kind: RollKind,
    pub groups: Vec<DiceGroup>,
    pub modifiers: Vec<RollModifier>,
    pub advantage: AdvantageMode,
    pub requires_natural_face: bool,
    pub target_number: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "ConfirmedOutcome.ts")]
pub enum ConfirmedOutcome {
    Success,
    Failure,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "RollSubmission.ts")]
pub enum RollSubmission {
    Auto {
        request: RollRequestId,
    },
    ManualFaces {
        request: RollRequestId,
        faces: Vec<Vec<u16>>,
        policy_override: bool,
    },
    ManualTotal {
        request: RollRequestId,
        total: i32,
        natural_face: Option<u16>,
        confirmed_outcome: Option<ConfirmedOutcome>,
        policy_override: bool,
    },
}

impl RollSubmission {
    pub fn request_id(&self) -> &RollRequestId {
        match self {
            Self::Auto { request }
            | Self::ManualFaces { request, .. }
            | Self::ManualTotal { request, .. } => request,
        }
    }

    pub fn policy_override(&self) -> bool {
        match self {
            Self::Auto { .. } => false,
            Self::ManualFaces {
                policy_override, ..
            }
            | Self::ManualTotal {
                policy_override, ..
            } => *policy_override,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "RollMethod.ts")]
pub enum RollMethod {
    Auto,
    ManualFaces,
    ManualTotal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "RollOutcome.ts")]
pub struct RollOutcome {
    pub success: Option<bool>,
    pub critical: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "RecordedRoll.ts")]
pub struct RecordedRoll {
    pub request: RollRequest,
    pub faces: Vec<Vec<u16>>,
    pub selected_d20: Option<u16>,
    pub total: i32,
    pub natural_face: Option<u16>,
    pub method: RollMethod,
    pub outcome: RollOutcome,
    pub policy_override: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollResolutionError {
    InvalidRequest,
    InvalidFaces,
    IncompleteNaturalFace,
    ArithmeticOverflow,
    AutoDiceUnavailable,
    DiceProvider,
}

pub trait DiceProvider {
    fn roll(&mut self, request: &RollRequest) -> Result<Vec<Vec<u16>>, RollResolutionError>;
}

#[derive(Debug, Default)]
pub struct NoAutoDice;

impl DiceProvider for NoAutoDice {
    fn roll(&mut self, _request: &RollRequest) -> Result<Vec<Vec<u16>>, RollResolutionError> {
        Err(RollResolutionError::AutoDiceUnavailable)
    }
}

pub fn resolve_roll(
    request: &RollRequest,
    submission: &RollSubmission,
    dice: &mut dyn DiceProvider,
) -> Result<RecordedRoll, RollResolutionError> {
    request.validate()?;
    if submission.request_id() != &request.id {
        return Err(RollResolutionError::InvalidRequest);
    }
    match submission {
        RollSubmission::Auto { .. } => {
            let faces = dice.roll(request)?;
            resolve_faces(request, faces, RollMethod::Auto, false, None, None)
        }
        RollSubmission::ManualFaces { faces, .. } => resolve_faces(
            request,
            faces.clone(),
            RollMethod::ManualFaces,
            submission.policy_override(),
            None,
            None,
        ),
        RollSubmission::ManualTotal {
            total,
            natural_face,
            confirmed_outcome,
            ..
        } => {
            if let Some(face) = natural_face
                && !(1..=20).contains(face)
            {
                return Err(RollResolutionError::InvalidFaces);
            }
            if request.requires_natural_face
                && natural_face.is_none()
                && confirmed_outcome.is_none()
            {
                return Err(RollResolutionError::IncompleteNaturalFace);
            }
            let outcome = outcome_from_total(request, *total, *natural_face, *confirmed_outcome);
            Ok(RecordedRoll {
                request: request.clone(),
                faces: Vec::new(),
                selected_d20: *natural_face,
                total: *total,
                natural_face: *natural_face,
                method: RollMethod::ManualTotal,
                outcome,
                policy_override: submission.policy_override(),
            })
        }
    }
}

fn resolve_faces(
    request: &RollRequest,
    faces: Vec<Vec<u16>>,
    method: RollMethod,
    policy_override: bool,
    natural_face: Option<u16>,
    confirmed_outcome: Option<ConfirmedOutcome>,
) -> Result<RecordedRoll, RollResolutionError> {
    if faces.len() != request.groups.len() {
        return Err(RollResolutionError::InvalidFaces);
    }
    for (group, group_faces) in request.groups.iter().zip(&faces) {
        if group_faces.len() != usize::from(group.count)
            || group_faces
                .iter()
                .any(|face| *face < 1 || *face > group.sides)
        {
            return Err(RollResolutionError::InvalidFaces);
        }
    }
    let mut selected_d20 = natural_face;
    let mut total = i64::from(request.modifier_total()?);
    let mut d20_seen = false;
    for (group, group_faces) in request.groups.iter().zip(&faces) {
        if group.sides == 20 && !d20_seen && request.advantage != AdvantageMode::Normal {
            d20_seen = true;
            let selected = if request.advantage == AdvantageMode::Advantage {
                *group_faces
                    .iter()
                    .max()
                    .ok_or(RollResolutionError::InvalidFaces)?
            } else {
                *group_faces
                    .iter()
                    .min()
                    .ok_or(RollResolutionError::InvalidFaces)?
            };
            selected_d20 = Some(selected);
            total = total
                .checked_add(i64::from(selected))
                .ok_or(RollResolutionError::ArithmeticOverflow)?;
            continue;
        }
        if group.sides == 20 && !d20_seen {
            d20_seen = true;
            if group.count == 1 {
                selected_d20 = group_faces.first().copied();
            }
        }
        for face in group_faces {
            total = total
                .checked_add(i64::from(*face))
                .ok_or(RollResolutionError::ArithmeticOverflow)?;
        }
    }
    let total = i32::try_from(total).map_err(|_| RollResolutionError::ArithmeticOverflow)?;
    Ok(RecordedRoll {
        request: request.clone(),
        faces,
        selected_d20,
        total,
        natural_face: selected_d20,
        method,
        outcome: outcome_from_total(request, total, selected_d20, confirmed_outcome),
        policy_override,
    })
}

fn outcome_from_total(
    request: &RollRequest,
    total: i32,
    natural_face: Option<u16>,
    confirmed: Option<ConfirmedOutcome>,
) -> RollOutcome {
    if let Some(confirmed) = confirmed {
        return match confirmed {
            ConfirmedOutcome::Success => RollOutcome {
                success: Some(true),
                critical: false,
            },
            ConfirmedOutcome::Failure => RollOutcome {
                success: Some(false),
                critical: false,
            },
            ConfirmedOutcome::Critical => RollOutcome {
                success: Some(true),
                critical: true,
            },
        };
    }
    let mut outcome = RollOutcome {
        success: request.target_number.map(|target| total >= target),
        critical: false,
    };
    if request.kind == RollKind::Attack {
        match natural_face {
            Some(1) => outcome.success = Some(false),
            Some(20) => {
                outcome.success = Some(true);
                outcome.critical = true;
            }
            _ => {}
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use encounter_forge_domain::{ParticipantId, RollContextId, RollRequestId};

    fn request(advantage: AdvantageMode, count: u16) -> RollRequest {
        RollRequest {
            id: RollRequestId::new("roll-test").expect("valid roll ID"),
            context_id: RollContextId::new("context-test").expect("valid context ID"),
            participant_id: ParticipantId::new("participant-test").expect("valid participant ID"),
            subjects: vec![ParticipantId::new("participant-test").expect("valid participant ID")],
            kind: RollKind::Check,
            groups: vec![DiceGroup {
                sides: 20,
                count,
                label: None,
            }],
            modifiers: vec![RollModifier {
                value: 2,
                source: None,
                label: "test".to_owned(),
            }],
            advantage,
            requires_natural_face: false,
            target_number: None,
        }
    }

    #[test]
    fn normal_multiple_d20_faces_are_summed_without_hidden_selection() {
        let request = request(AdvantageMode::Normal, 2);
        let submission = RollSubmission::ManualFaces {
            request: request.id.clone(),
            faces: vec![vec![10, 5]],
            policy_override: false,
        };
        let roll = resolve_roll(&request, &submission, &mut NoAutoDice).expect("valid roll");
        assert_eq!(roll.total, 17);
        assert_eq!(roll.natural_face, None);
    }

    #[test]
    fn advantage_selects_one_d20_and_records_the_selected_face() {
        let request = request(AdvantageMode::Advantage, 2);
        let submission = RollSubmission::ManualFaces {
            request: request.id.clone(),
            faces: vec![vec![10, 18]],
            policy_override: false,
        };
        let roll = resolve_roll(&request, &submission, &mut NoAutoDice).expect("valid roll");
        assert_eq!(roll.total, 20);
        assert_eq!(roll.natural_face, Some(18));
    }
}
