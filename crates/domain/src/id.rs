use std::{fmt, str::FromStr};

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use crate::DomainError;

pub const MAX_ID_CHARS: usize = 128;

macro_rules! typed_id {
    ($name:ident, $kind:literal) => {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
        #[serde(transparent)]
        pub struct $name(#[schemars(length(min = 1, max = 128))] String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
                let value = value.into();
                let length = value.chars().count();
                if length == 0 {
                    return Err(DomainError::InvalidId {
                        kind: $kind,
                        reason: "must not be empty",
                    });
                }
                if length > MAX_ID_CHARS {
                    return Err(DomainError::InvalidId {
                        kind: $kind,
                        reason: "must contain at most 128 Unicode characters",
                    });
                }
                if value.chars().any(char::is_control) {
                    return Err(DomainError::InvalidId {
                        kind: $kind,
                        reason: "must not contain control characters",
                    });
                }
                Ok(Self(value))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }

            pub fn into_string(self) -> String {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(self.as_str())
            }
        }

        impl FromStr for $name {
            type Err = DomainError;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Self::new(value)
            }
        }

        impl TryFrom<String> for $name {
            type Error = DomainError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let value = String::deserialize(deserializer)?;
                Self::new(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

typed_id!(ActionId, "action");
typed_id!(ChoiceId, "choice");
typed_id!(CausationId, "causation");
typed_id!(ClassId, "class");
typed_id!(CommandId, "command");
typed_id!(ConditionId, "condition");
typed_id!(ContentPackId, "content pack");
typed_id!(ControllerId, "controller");
typed_id!(CorrelationId, "correlation");
typed_id!(DecisionId, "decision");
typed_id!(DefinitionId, "definition");
typed_id!(EffectId, "effect");
typed_id!(EncounterId, "encounter");
typed_id!(EventId, "event");
typed_id!(FactionId, "faction");
typed_id!(FeatureId, "feature");
typed_id!(HandlerId, "rule handler");
typed_id!(HandlerPhaseId, "handler phase");
typed_id!(InitiativeEntryId, "initiative entry");
typed_id!(ItemId, "item");
typed_id!(LanguageId, "language");
typed_id!(MapId, "map");
typed_id!(ParticipantId, "participant");
typed_id!(ResourceId, "resource");
typed_id!(RollContextId, "roll context");
typed_id!(RollRequestId, "roll request");
typed_id!(RuleId, "rule");
typed_id!(RulesetId, "ruleset");
typed_id!(SourceId, "source");
typed_id!(SpellId, "spell");
typed_id!(SubclassId, "subclass");
typed_id!(TurnId, "turn");

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{CommandId, MAX_ID_CHARS};

    #[test]
    fn ids_are_typed_bounded_and_validated_during_deserialization() {
        let id = CommandId::new("command-🦀").expect("valid Unicode ID");
        assert_eq!(id.as_str(), "command-🦀");
        assert_eq!(
            serde_json::from_value::<CommandId>(json!(id.as_str())).expect("ID must roundtrip"),
            id
        );

        for invalid in ["", "line\nbreak", &"x".repeat(MAX_ID_CHARS + 1)] {
            assert!(CommandId::new(invalid).is_err());
            assert!(serde_json::from_value::<CommandId>(json!(invalid)).is_err());
        }
    }
}
