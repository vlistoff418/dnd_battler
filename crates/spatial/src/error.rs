use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpatialError {
    Invalid(&'static str),
    ArithmeticOverflow(&'static str),
}

impl fmt::Display for SpatialError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => write!(formatter, "invalid spatial data: {reason}"),
            Self::ArithmeticOverflow(kind) => write!(formatter, "{kind} overflow"),
        }
    }
}

impl std::error::Error for SpatialError {}
