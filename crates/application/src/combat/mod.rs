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
    CombatCommandPort, CombatReadPort, CombatRepository, CommandContext, CommandReceipt,
    CommitBatch, EncounterRecord, EncounterSummary, InMemoryCombatRepository, QueryError,
    TransportError, TransportErrorCode, validate_commit, validate_commit_facts,
};
pub use query::{
    ActionAvailability, ActionCommandKind, ActionOption, ActionOptions, ActionQuery, CoverEstimate,
    CoverQuery, CoverReason, CoverStatus, MovementOptions, MovementPreview, MovementPreviewQuery,
    MovementPreviewStep, MovementQuery, QueryReasonCode, ReachableCell, SelectionRequirements,
    TargetOptions, TargetQuery,
};
