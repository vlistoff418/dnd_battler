//! Headless domain values and versioned creature definitions.
//!
//! This crate deliberately has no desktop, database, DOM, operating-system RNG,
//! or wall-clock dependency. Rules execution and event reduction live in the
//! combat engine; this crate owns identifiers, data contracts, and invariants.

mod attack;
mod creature;
mod error;
mod id;
mod map;
mod value;

pub use attack::*;
pub use creature::*;
pub use error::DomainError;
pub use id::*;
pub use map::*;
pub use value::*;

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn class(level: u8) -> ClassLevelEntry {
        ClassLevelEntry {
            class_id: ClassId::new("fighter").expect("valid class ID"),
            subclass_id: None,
            level,
            choices: BTreeMap::new(),
        }
    }

    #[test]
    fn ability_modifier_rounds_negative_values_down() {
        let scores = AbilityScores {
            strength: 7,
            dexterity: 8,
            constitution: 9,
            intelligence: 10,
            wisdom: 11,
            charisma: i16::MIN,
        };
        assert_eq!(scores.modifier(Ability::Strength), -2);
        assert_eq!(scores.modifier(Ability::Dexterity), -1);
        assert_eq!(scores.modifier(Ability::Constitution), -1);
        assert_eq!(scores.modifier(Ability::Intelligence), 0);
        assert_eq!(scores.modifier(Ability::Wisdom), 0);
        assert_eq!(scores.modifier(Ability::Charisma), -16_389);
    }

    #[test]
    fn character_proficiency_uses_total_level_and_checks_bounds() {
        for (level, expected) in [
            (1, 2),
            (4, 2),
            (5, 3),
            (8, 3),
            (9, 4),
            (12, 4),
            (13, 5),
            (16, 5),
            (17, 6),
            (20, 6),
        ] {
            let profile = CharacterProfile {
                classes: vec![class(level)],
                ..CharacterProfile::default()
            };
            assert_eq!(profile.total_level().expect("valid level"), level);
            assert_eq!(profile.proficiency_bonus().expect("valid PB"), expected);
        }

        let empty = CharacterProfile::default();
        assert!(empty.total_level().is_err());
        let too_high = CharacterProfile {
            classes: vec![class(20), class(1)],
            ..CharacterProfile::default()
        };
        assert!(too_high.total_level().is_err());
        let zero = CharacterProfile {
            classes: vec![class(0)],
            ..CharacterProfile::default()
        };
        assert!(zero.total_level().is_err());
    }

    #[test]
    fn hit_points_and_resources_enforce_their_invariants() {
        let mut hp = HitPointState::new(20);
        hp.set_current(7).expect("valid current HP");
        hp.set_maximum_modifier(-10)
            .expect("valid maximum modifier");
        assert_eq!(hp.effective_maximum().expect("valid maximum"), 10);
        assert!(hp.set_current(11).is_err());
        assert!(hp.set_maximum_modifier(-20).is_err());

        let mut resource = ResourceState::new(2, 3).expect("valid resource");
        resource.spend(2).expect("sufficient charges");
        assert_eq!(resource.current(), 0);
        assert!(resource.spend(1).is_err());
        assert!(ResourceState::new(4, 3).is_err());
    }

    #[test]
    fn zero_versions_and_invalid_challenge_ratings_are_rejected() {
        assert!(DefinitionRevision::new(0).is_err());
        assert!(serde_json::from_str::<DefinitionRevision>("0").is_err());
        assert!(
            Rational {
                numerator: 1,
                denominator: 0,
            }
            .validate()
            .is_err()
        );
    }
}
