mod dice_policy;
mod gateway;
mod policy;
mod ports;
mod query;

pub use dice_policy::{RollMode, RollPolicy};
pub use gateway::CombatGateway;
pub use policy::{
    AuthorizationError, ControllerKind, ControllerPolicy, ControllerRights, Permission,
    StaticControllerPolicy,
};
pub use ports::{
    CombatCommandPort, CombatReadPort, CombatRepository, CommandReceipt, CommitBatch,
    EncounterRecord, InMemoryCombatRepository, QueryError, TransportError, TransportErrorCode,
};
pub use query::{
    ActionAvailability, ActionCommandKind, ActionOption, ActionOptions, ActionQuery,
    MovementOptions, MovementQuery, QueryReasonCode, SelectionRequirements, TargetOptions,
    TargetQuery,
};
