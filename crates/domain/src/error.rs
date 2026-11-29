use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainError {
    InvalidId {
        kind: &'static str,
        reason: &'static str,
    },
    InvalidVersion(&'static str),
    ArithmeticOverflow(&'static str),
    InvalidHitPoints(&'static str),
    InvalidResource(&'static str),
    InvalidCharacterLevel(&'static str),
    InvalidDefinition(&'static str),
}

impl fmt::Display for DomainError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId { kind, reason } => write!(formatter, "invalid {kind} ID: {reason}"),
            Self::InvalidVersion(kind) => write!(formatter, "{kind} must be greater than zero"),
            Self::ArithmeticOverflow(value) => write!(formatter, "{value} overflow"),
            Self::InvalidHitPoints(reason) => write!(formatter, "invalid hit points: {reason}"),
            Self::InvalidResource(reason) => write!(formatter, "invalid resource: {reason}"),
            Self::InvalidCharacterLevel(reason) => {
                write!(formatter, "invalid character level: {reason}")
            }
            Self::InvalidDefinition(reason) => write!(formatter, "invalid definition: {reason}"),
        }
    }
}

impl std::error::Error for DomainError {}
