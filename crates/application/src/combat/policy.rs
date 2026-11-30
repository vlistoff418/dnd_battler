use std::collections::BTreeMap;

use encounter_forge_combat_engine::{CombatCommand, CommandSource};
use encounter_forge_domain::ControllerId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ControllerKind {
    Human,
    Test,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct ControllerKey {
    kind: ControllerKind,
    id: ControllerId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControllerRights {
    pub manage_encounter: bool,
    pub control_all_participants: bool,
    pub apply_rulings: bool,
}

impl ControllerRights {
    pub const SINGLE_OPERATOR: Self = Self {
        manage_encounter: true,
        control_all_participants: true,
        apply_rulings: true,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    ManageEncounter,
    ControlParticipant,
    ApplyRuling,
}

pub trait ControllerPolicy {
    fn authorize(
        &self,
        source: &CommandSource,
        permission: Permission,
    ) -> Result<(), AuthorizationError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthorizationError;

/// Explicit local controller-to-rights assignments; no faction or network
/// identity is reused as an authorization boundary.
#[derive(Debug, Clone, Default)]
pub struct StaticControllerPolicy {
    controllers: BTreeMap<ControllerKey, ControllerRights>,
}

impl StaticControllerPolicy {
    pub fn single_human(controller_id: ControllerId) -> Self {
        Self::default().with_controller(
            ControllerKind::Human,
            controller_id,
            ControllerRights::SINGLE_OPERATOR,
        )
    }

    pub fn single_test(controller_id: ControllerId) -> Self {
        Self::default().with_controller(
            ControllerKind::Test,
            controller_id,
            ControllerRights::SINGLE_OPERATOR,
        )
    }

    pub fn with_controller(
        mut self,
        kind: ControllerKind,
        id: ControllerId,
        rights: ControllerRights,
    ) -> Self {
        self.controllers.insert(ControllerKey { kind, id }, rights);
        self
    }

    pub fn has(&self, source: &CommandSource, permission: Permission) -> bool {
        self.authorize(source, permission).is_ok()
    }
}

impl ControllerPolicy for StaticControllerPolicy {
    fn authorize(
        &self,
        source: &CommandSource,
        permission: Permission,
    ) -> Result<(), AuthorizationError> {
        let (kind, id) = match source {
            CommandSource::Human { controller_id } => (ControllerKind::Human, controller_id),
            CommandSource::Test { controller_id } => (ControllerKind::Test, controller_id),
        };
        let rights = self
            .controllers
            .get(&ControllerKey {
                kind,
                id: id.clone(),
            })
            .ok_or(AuthorizationError)?;
        let allowed = match permission {
            Permission::ManageEncounter => rights.manage_encounter,
            Permission::ControlParticipant => rights.control_all_participants,
            Permission::ApplyRuling => rights.apply_rulings,
        };
        if allowed {
            Ok(())
        } else {
            Err(AuthorizationError)
        }
    }
}

pub fn required_permission(command: &CombatCommand) -> Permission {
    match command {
        CombatCommand::AddParticipant { .. }
        | CombatCommand::SetMap { .. }
        | CombatCommand::PlaceParticipant { .. }
        | CombatCommand::BeginInitiativeSetup {}
        | CombatCommand::SetSurprised { .. }
        | CombatCommand::RequestInitiativeRoll { .. }
        | CombatCommand::StartEncounter {}
        | CombatCommand::Pause {}
        | CombatCommand::Resume {}
        | CombatCommand::Finish {} => Permission::ManageEncounter,
        CombatCommand::ResolveDecision { .. }
        | CombatCommand::RequestRoll { .. }
        | CombatCommand::SubmitRoll { .. }
        | CombatCommand::Move { .. }
        | CombatCommand::Dash {}
        | CombatCommand::Attack { .. }
        | CombatCommand::EndTurn {}
        | CombatCommand::SpendReaction { .. } => Permission::ControlParticipant,
        CombatCommand::ApplyRuling { .. } => Permission::ApplyRuling,
    }
}
