use std::collections::BTreeMap;

use encounter_forge_combat_engine::{RollKind, RollRequest, RollSubmission};
use encounter_forge_domain::ParticipantId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum RollMode {
    Auto,
    Manual,
    Either,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RollPolicy {
    pub default_mode: RollMode,
    pub by_kind: BTreeMap<RollKind, RollMode>,
    pub by_participant: BTreeMap<ParticipantId, RollMode>,
    pub allow_request_override: bool,
}

impl Default for RollPolicy {
    fn default() -> Self {
        Self {
            default_mode: RollMode::Either,
            by_kind: BTreeMap::new(),
            by_participant: BTreeMap::new(),
            allow_request_override: true,
        }
    }
}

impl RollPolicy {
    pub fn mode_for(&self, request: &RollRequest) -> RollMode {
        self.by_participant
            .get(&request.participant_id)
            .or_else(|| self.by_kind.get(&request.kind))
            .copied()
            .unwrap_or(self.default_mode)
    }

    pub fn allows(&self, request: &RollRequest, submission: &RollSubmission) -> bool {
        let mode = self.mode_for(request);
        let requested_mode = match submission {
            RollSubmission::Auto { .. } => RollMode::Auto,
            RollSubmission::ManualFaces { .. } | RollSubmission::ManualTotal { .. } => {
                RollMode::Manual
            }
        };
        mode == RollMode::Either
            || mode == requested_mode
            || (requested_mode == RollMode::Manual
                && submission.policy_override()
                && self.allow_request_override)
    }
}
