//! Weapon attack profiles (ATK-01, spec §8.1). P0 automates ordinary melee
//! and ranged weapon attacks with finesse, thrown, reach, normal/long range,
//! ammunition and versatile. Spell attacks, loading, magic items and full
//! item/hand restrictions are later tasks and stay explicit rulings.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Ability, ActionId, DamageType, DomainError, LocalizedText, ResourceId, SupportStatus};

/// Technical input bounds, not game rules.
pub const MAX_ATTACK_DICE_GROUPS: usize = 8;
pub const MAX_DAMAGE_COMPONENTS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "DamageDice.ts")]
pub struct DamageDice {
    pub sides: u16,
    pub count: u16,
}

impl DamageDice {
    pub fn validate(self) -> Result<Self, DomainError> {
        if self.sides < 2 || self.count == 0 || self.count > 64 {
            return Err(DomainError::InvalidDefinition(
                "damage dice need 2+ sides and 1 to 64 dice",
            ));
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "DamageComponent.ts")]
pub struct DamageComponent {
    pub dice: Vec<DamageDice>,
    pub flat_bonus: i32,
    pub damage_type: DamageType,
    pub magical: bool,
}

impl DamageComponent {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.dice.is_empty() && self.flat_bonus == 0 {
            return Err(DomainError::InvalidDefinition(
                "a damage component needs dice or a flat bonus",
            ));
        }
        if self.dice.len() > MAX_ATTACK_DICE_GROUPS {
            return Err(DomainError::InvalidDefinition(
                "too many damage dice groups in one component",
            ));
        }
        for dice in &self.dice {
            dice.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "AttackKind.ts")]
pub enum AttackKind {
    MeleeWeapon,
    RangedWeapon,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "AttackBonusModel.ts")]
pub enum AttackBonusModel {
    /// Computed from the ability score; `ability: None` uses the default
    /// (STR melee/thrown, DEX ranged; finesse allows an explicit choice).
    Derived {
        ability: Option<Ability>,
        proficient: bool,
        additional_bonus: i32,
    },
    /// An authoritative published bonus; proficiency is never added again.
    Fixed { value: i32 },
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS,
)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "WeaponProperty.ts")]
pub enum WeaponProperty {
    Ammunition,
    Finesse,
    Heavy,
    Light,
    Loading,
    Reach,
    Thrown,
    TwoHanded,
    Versatile,
    Special,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "AttackProfile.ts")]
pub struct AttackProfile {
    pub id: ActionId,
    pub name: LocalizedText,
    pub kind: AttackKind,
    /// Melee reach in feet (5 for ordinary weapons, 10 with Reach).
    pub reach_feet: u32,
    /// Normal range for ranged and thrown attacks.
    pub normal_range_feet: Option<u32>,
    /// Long range; attacks beyond it are impossible, within it disadvantaged.
    pub long_range_feet: Option<u32>,
    pub bonus: AttackBonusModel,
    pub damage: Vec<DamageComponent>,
    pub properties: BTreeSet<WeaponProperty>,
    /// Versatile damage dice used when wielded with two hands.
    pub versatile_damage: Option<DamageDice>,
    /// Ammunition resource spent per ranged attack (P0: one piece per attack).
    pub ammunition_resource: Option<ResourceId>,
    pub support: SupportStatus,
}

impl AttackProfile {
    pub fn validate(&self, resource_ids: &BTreeSet<&ResourceId>) -> Result<(), DomainError> {
        if self.reach_feet == 0 || self.reach_feet > 30 {
            return Err(DomainError::InvalidDefinition(
                "melee reach must be between 5 and 30 feet",
            ));
        }
        let ranged = self.kind == AttackKind::RangedWeapon
            || self.properties.contains(&WeaponProperty::Thrown);
        match (ranged, self.normal_range_feet, self.long_range_feet) {
            (true, Some(normal), Some(long)) if normal > 0 && long >= normal => {}
            (true, _, _) => {
                return Err(DomainError::InvalidDefinition(
                    "ranged and thrown attacks need a positive normal range and a long range not below it",
                ));
            }
            (false, None, None) => {}
            (false, _, _) => {
                return Err(DomainError::InvalidDefinition(
                    "melee-only attacks must not declare ranges",
                ));
            }
        }
        if self.damage.is_empty() || self.damage.len() > MAX_DAMAGE_COMPONENTS {
            return Err(DomainError::InvalidDefinition(
                "an attack needs 1 to 8 damage components",
            ));
        }
        for component in &self.damage {
            component.validate()?;
        }
        if self.properties.contains(&WeaponProperty::Versatile) {
            let Some(dice) = self.versatile_damage else {
                return Err(DomainError::InvalidDefinition(
                    "a versatile attack needs versatile damage dice",
                ));
            };
            dice.validate()?;
        } else if self.versatile_damage.is_some() {
            return Err(DomainError::InvalidDefinition(
                "versatile damage requires the Versatile property",
            ));
        }
        if self.properties.contains(&WeaponProperty::Ammunition) {
            let Some(resource) = &self.ammunition_resource else {
                return Err(DomainError::InvalidDefinition(
                    "an ammunition attack needs an ammunition resource",
                ));
            };
            if !resource_ids.contains(resource) {
                return Err(DomainError::InvalidDefinition(
                    "ammunition resource is not defined by the creature",
                ));
            }
        } else if self.ammunition_resource.is_some() {
            return Err(DomainError::InvalidDefinition(
                "an ammunition resource requires the Ammunition property",
            ));
        }
        Ok(())
    }
}
