use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use crate::{DefinitionId, DomainError, RulesetId};

macro_rules! ordinal_value {
    ($name:ident) => {
        #[derive(
            Debug,
            Default,
            Clone,
            Copy,
            PartialEq,
            Eq,
            PartialOrd,
            Ord,
            Hash,
            Serialize,
            Deserialize,
            JsonSchema,
        )]
        #[serde(transparent)]
        pub struct $name(u32);

        impl $name {
            pub const ZERO: Self = Self(0);

            pub const fn new(value: u32) -> Self {
                Self(value)
            }

            pub const fn get(self) -> u32 {
                self.0
            }

            pub fn checked_next(self) -> Result<Self, DomainError> {
                self.0
                    .checked_add(1)
                    .map(Self)
                    .ok_or(DomainError::ArithmeticOverflow(stringify!($name)))
            }
        }
    };
}

ordinal_value!(Revision);
ordinal_value!(EventSequence);

macro_rules! positive_version {
    ($name:ident, $kind:literal) => {
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema,
        )]
        #[serde(transparent)]
        pub struct $name(u32);

        impl $name {
            pub const ONE: Self = Self(1);

            pub fn new(value: u32) -> Result<Self, DomainError> {
                if value == 0 {
                    return Err(DomainError::InvalidVersion($kind));
                }
                Ok(Self(value))
            }

            pub const fn get(self) -> u32 {
                self.0
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let value = u32::deserialize(deserializer)?;
                Self::new(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

positive_version!(DefinitionRevision, "definition revision");
positive_version!(HandlerVersion, "handler version");
positive_version!(RulesetVersion, "ruleset version");
positive_version!(SchemaVersion, "schema version");

#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VersionedDefinitionRef {
    pub id: DefinitionId,
    pub revision: DefinitionRevision,
    pub ruleset: RulesetId,
}

#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RulesetRef {
    pub id: RulesetId,
    pub version: RulesetVersion,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    En,
    Ru,
}
