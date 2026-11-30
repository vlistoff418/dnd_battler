use std::{fmt, str::FromStr};

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

use crate::DomainError;

pub const MAX_ID_CHARS: usize = 128;

macro_rules! typed_id {
    ($name:ident, $kind:literal, $ts_export:literal) => {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema, TS)]
        #[serde(transparent)]
        #[ts(export_to = $ts_export)]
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

typed_id!(ActionId, "action", "ActionId.ts");
typed_id!(ChoiceId, "choice", "ChoiceId.ts");
typed_id!(CausationId, "causation", "CausationId.ts");
typed_id!(ClassId, "class", "ClassId.ts");
typed_id!(CommandId, "command", "CommandId.ts");
typed_id!(ConditionId, "condition", "ConditionId.ts");
typed_id!(ContentPackId, "content pack", "ContentPackId.ts");
typed_id!(ControllerId, "controller", "ControllerId.ts");
typed_id!(CorrelationId, "correlation", "CorrelationId.ts");
typed_id!(DecisionId, "decision", "DecisionId.ts");
typed_id!(DefinitionId, "definition", "DefinitionId.ts");
typed_id!(EffectId, "effect", "EffectId.ts");
typed_id!(EncounterId, "encounter", "EncounterId.ts");
typed_id!(EventId, "event", "EventId.ts");
typed_id!(FactionId, "faction", "FactionId.ts");
typed_id!(FeatureId, "feature", "FeatureId.ts");
typed_id!(HandlerId, "rule handler", "HandlerId.ts");
typed_id!(HandlerPhaseId, "handler phase", "HandlerPhaseId.ts");
typed_id!(
    InitiativeEntryId,
    "initiative entry",
    "InitiativeEntryId.ts"
);
typed_id!(ItemId, "item", "ItemId.ts");
typed_id!(LanguageId, "language", "LanguageId.ts");
typed_id!(MapId, "map", "MapId.ts");
typed_id!(ParticipantId, "participant", "ParticipantId.ts");
typed_id!(ResourceId, "resource", "ResourceId.ts");
typed_id!(RollContextId, "roll context", "RollContextId.ts");
typed_id!(RollRequestId, "roll request", "RollRequestId.ts");
typed_id!(RuleId, "rule", "RuleId.ts");
typed_id!(RulesetId, "ruleset", "RulesetId.ts");
typed_id!(SourceId, "source", "SourceId.ts");
typed_id!(SpellId, "spell", "SpellId.ts");
typed_id!(SubclassId, "subclass", "SubclassId.ts");
typed_id!(TurnId, "turn", "TurnId.ts");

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
