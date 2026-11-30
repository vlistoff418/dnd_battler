use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ActionId, ClassId, ConditionId, ContentPackId, DefinitionId, DefinitionRevision, DomainError,
    EffectId, FeatureId, HandlerId, HandlerVersion, InitiativeEntryId, ItemId, Language,
    LanguageId, ParticipantId, ResourceId, RuleId, RulesetId, RulesetRef, RulesetVersion, SourceId,
    SpellId, SubclassId, TurnId, VersionedDefinitionRef,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "LocalizedText.ts")]
pub struct LocalizedText {
    pub values: BTreeMap<Language, String>,
}

impl LocalizedText {
    pub fn bilingual(english: impl Into<String>, russian: impl Into<String>) -> Self {
        Self {
            values: BTreeMap::from([
                (Language::En, english.into()),
                (Language::Ru, russian.into()),
            ]),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "SupportStatus.ts")]
pub enum SupportStatus {
    Automated,
    Assisted,
    Manual,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ContentProvenance.ts")]
pub struct ContentProvenance {
    pub pack_id: ContentPackId,
    pub pack_version: String,
    pub source_id: SourceId,
    pub license: String,
    pub source_description: String,
    pub modified: bool,
    pub support: SupportStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "CreatureKind.ts")]
pub enum CreatureKind {
    Character,
    NonPlayerCharacter,
    Monster,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "SizeCategory.ts")]
pub enum SizeCategory {
    Tiny,
    Small,
    Medium,
    Large,
    Huge,
    Gargantuan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "CreatureType.ts")]
pub enum CreatureType {
    Aberration,
    Beast,
    Celestial,
    Construct,
    Dragon,
    Elemental,
    Fey,
    Fiend,
    Giant,
    Humanoid,
    Monstrosity,
    Ooze,
    Plant,
    Undead,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS,
)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export_to = "Ability.ts")]
pub enum Ability {
    Strength,
    Dexterity,
    Constitution,
    Intelligence,
    Wisdom,
    Charisma,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "AbilityScores.ts")]
pub struct AbilityScores {
    pub strength: i16,
    pub dexterity: i16,
    pub constitution: i16,
    pub intelligence: i16,
    pub wisdom: i16,
    pub charisma: i16,
}

impl AbilityScores {
    pub fn get(self, ability: Ability) -> i16 {
        match ability {
            Ability::Strength => self.strength,
            Ability::Dexterity => self.dexterity,
            Ability::Constitution => self.constitution,
            Ability::Intelligence => self.intelligence,
            Ability::Wisdom => self.wisdom,
            Ability::Charisma => self.charisma,
        }
    }

    /// SRD 5.1 ability modifier: floor((score - 10) / 2).
    pub fn modifier(self, ability: Ability) -> i32 {
        (i32::from(self.get(ability)) - 10).div_euclid(2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "ProficiencyLevel.ts")]
pub enum ProficiencyLevel {
    None,
    Proficient,
    Expertise,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ProficiencySet.ts")]
pub struct ProficiencySet {
    pub saving_throws: BTreeMap<Ability, ProficiencyLevel>,
    pub skills: BTreeMap<String, ProficiencyLevel>,
    pub weapons: BTreeSet<ItemId>,
    pub armor: BTreeSet<String>,
    pub tools: BTreeSet<String>,
    pub additional_check_bonus: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "ProficiencyBonusSource.ts")]
pub enum ProficiencyBonusSource {
    CharacterLevel,
    Fixed { value: u32 },
    ChallengeRating { override_value: Option<u32> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "CheckModifierModel.ts")]
pub enum CheckModifierModel {
    Derived {
        ability: Ability,
        proficiency: ProficiencyLevel,
        additional_bonus: i32,
    },
    /// An authoritative published value; proficiency must not be added again.
    Fixed { value: i32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "ArmorClassBase.ts")]
pub enum ArmorClassBase {
    Fixed { value: i32 },
    Armor { item: ItemId, value: i32 },
    NaturalArmor { value: i32 },
    UnarmoredDefense { rule: RuleId },
    Spell { spell: SpellId, value: i32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ConditionalModifier.ts")]
pub struct ConditionalModifier {
    pub value: i32,
    pub condition: Option<String>,
    pub source: Option<RuleId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ArmorClassProfile.ts")]
pub struct ArmorClassProfile {
    /// Exactly one base formula is selected; incompatible bases cannot be summed.
    pub base: ArmorClassBase,
    pub modifiers: Vec<ConditionalModifier>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "HitDicePool.ts")]
pub struct HitDicePool {
    pub die: u16,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "HitPointDefinition.ts")]
pub struct HitPointDefinition {
    pub base_maximum: u32,
    /// Human-readable source formula, never evaluated as arbitrary code.
    pub formula: Option<String>,
    pub hit_dice: Vec<HitDicePool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "CombatStats.ts")]
pub struct CombatStats {
    pub armor_class: ArmorClassProfile,
    pub hit_points: HitPointDefinition,
    pub initiative: CheckModifierModel,
    pub proficiency_bonus: ProficiencyBonusSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "MovementSpeeds.ts")]
pub struct MovementSpeeds {
    pub walk: Option<u32>,
    pub fly: Option<u32>,
    pub swim: Option<u32>,
    pub climb: Option<u32>,
    pub burrow: Option<u32>,
    pub hover: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "Sense.ts")]
pub struct Sense {
    pub name: String,
    pub range_feet: Option<u32>,
    pub description: Option<String>,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS,
)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "DamageType.ts")]
pub enum DamageType {
    Acid,
    Bludgeoning,
    Cold,
    Fire,
    Force,
    Lightning,
    Necrotic,
    Piercing,
    Poison,
    Psychic,
    Radiant,
    Slashing,
    Thunder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "DefenseCondition.ts")]
pub struct DefenseCondition {
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "DamageDefense.ts")]
pub struct DamageDefense {
    pub damage_type: DamageType,
    /// Empty means unconditional; multiple source conditions remain explicit data.
    pub conditions: Vec<DefenseCondition>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "DefenseProfile.ts")]
pub struct DefenseProfile {
    pub resistances: Vec<DamageDefense>,
    pub immunities: Vec<DamageDefense>,
    pub vulnerabilities: Vec<DamageDefense>,
    pub condition_immunities: BTreeSet<ConditionId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "RuleHandlerRef.ts")]
pub struct RuleHandlerRef {
    pub id: HandlerId,
    pub version: HandlerVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ActionRef.ts")]
pub struct ActionRef {
    pub id: ActionId,
    pub revision: DefinitionRevision,
    pub handler: Option<RuleHandlerRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "FeatureRef.ts")]
pub struct FeatureRef {
    pub id: FeatureId,
    pub revision: DefinitionRevision,
    pub handler: Option<RuleHandlerRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ActionDefinition.ts")]
pub struct ActionDefinition {
    pub id: ActionId,
    pub revision: DefinitionRevision,
    pub ruleset: RulesetRef,
    pub name: LocalizedText,
    pub description: String,
    pub support: SupportStatus,
    pub handler: Option<RuleHandlerRef>,
    pub provenance: ContentProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "FeatureDefinition.ts")]
pub struct FeatureDefinition {
    pub id: FeatureId,
    pub revision: DefinitionRevision,
    pub ruleset: RulesetRef,
    pub name: LocalizedText,
    pub description: String,
    pub support: SupportStatus,
    pub handler: Option<RuleHandlerRef>,
    pub provenance: ContentProvenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "SpellcastingKind.ts")]
pub enum SpellcastingKind {
    Spellcasting,
    PactMagic,
    Innate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "SpellcastingProfile.ts")]
pub struct SpellcastingProfile {
    pub source: FeatureId,
    pub kind: SpellcastingKind,
    pub ability: Option<Ability>,
    pub save_dc: Option<CheckModifierModel>,
    pub attack_bonus: Option<CheckModifierModel>,
    pub resource_ids: Vec<ResourceId>,
    pub spells: Vec<SpellId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "ResourceReset.ts")]
pub enum ResourceReset {
    Never,
    StartOfTurn,
    ShortRest,
    LongRest,
    Dawn,
    Encounter,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ResourceDefinition.ts")]
pub struct ResourceDefinition {
    pub id: ResourceId,
    pub name: LocalizedText,
    pub maximum: u32,
    pub initial: u32,
    pub reset: ResourceReset,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ClassLevelEntry.ts")]
pub struct ClassLevelEntry {
    pub class_id: ClassId,
    pub subclass_id: Option<SubclassId>,
    pub level: u8,
    pub choices: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "CharacterProfile.ts")]
pub struct CharacterProfile {
    pub ancestry: Option<String>,
    pub background: Option<String>,
    pub classes: Vec<ClassLevelEntry>,
    pub equipped_items: Vec<ItemId>,
    pub known_spells: Vec<SpellId>,
    pub prepared_spells: Vec<SpellId>,
    pub feats: Vec<FeatureId>,
    pub active_features: Vec<FeatureId>,
    pub custom_modifiers: Vec<ConditionalModifier>,
}

impl CharacterProfile {
    pub fn total_level(&self) -> Result<u8, DomainError> {
        let total = self.classes.iter().try_fold(0_u32, |total, entry| {
            if !(1..=20).contains(&entry.level) {
                return Err(DomainError::InvalidCharacterLevel(
                    "each class level must be between 1 and 20",
                ));
            }
            total
                .checked_add(u32::from(entry.level))
                .ok_or(DomainError::InvalidCharacterLevel("class levels overflow"))
        })?;
        if !(1..=20).contains(&total) {
            return Err(DomainError::InvalidCharacterLevel(
                "total character level must be between 1 and 20",
            ));
        }
        u8::try_from(total)
            .map_err(|_| DomainError::InvalidCharacterLevel("total character level is too large"))
    }

    /// SRD 5.1 character proficiency bonus from total character level.
    pub fn proficiency_bonus(&self) -> Result<u32, DomainError> {
        let level = self.total_level()?;
        Ok(if level <= 4 {
            2
        } else if level <= 8 {
            3
        } else if level <= 12 {
            4
        } else if level <= 16 {
            5
        } else {
            6
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "Rational.ts")]
pub struct Rational {
    pub numerator: u32,
    pub denominator: u32,
}

impl Rational {
    pub fn validate(self) -> Result<Self, DomainError> {
        if self.denominator == 0 {
            return Err(DomainError::InvalidDefinition(
                "challenge rating denominator must not be zero",
            ));
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "MonsterStatBlock.ts")]
pub struct MonsterStatBlock {
    pub challenge_rating: Rational,
    pub experience_points: u32,
    pub fixed_saves: BTreeMap<Ability, CheckModifierModel>,
    pub fixed_skills: BTreeMap<String, CheckModifierModel>,
    pub published_notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "CustomCreatureDetails.ts")]
pub struct CustomCreatureDetails {
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "CreatureDetails.ts")]
pub enum CreatureDetails {
    Character { profile: CharacterProfile },
    Monster { stat_block: MonsterStatBlock },
    Custom { details: CustomCreatureDetails },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "CreatureDefinition.ts")]
pub struct CreatureDefinition {
    pub id: DefinitionId,
    pub revision: DefinitionRevision,
    pub ruleset: RulesetRef,
    pub name: LocalizedText,
    pub kind: CreatureKind,
    pub size: SizeCategory,
    pub creature_type: CreatureType,
    pub abilities: AbilityScores,
    pub combat_stats: CombatStats,
    pub proficiencies: ProficiencySet,
    pub speeds: MovementSpeeds,
    pub senses: Vec<Sense>,
    pub languages: Vec<LanguageId>,
    pub defenses: DefenseProfile,
    pub features: Vec<FeatureRef>,
    pub actions: Vec<ActionRef>,
    /// Ordinary weapon attacks available to this creature (ATK-01).
    pub attacks: Vec<crate::AttackProfile>,
    pub spellcasting: Vec<SpellcastingProfile>,
    pub resources: Vec<ResourceDefinition>,
    pub origin: ContentProvenance,
    pub details: CreatureDetails,
}

impl CreatureDefinition {
    pub fn validate(&self) -> Result<(), DomainError> {
        if let CreatureDetails::Character { profile } = &self.details {
            profile.total_level()?;
        }
        if let CreatureDetails::Monster { stat_block } = &self.details {
            stat_block.challenge_rating.validate()?;
        }
        let mut resource_ids = BTreeSet::new();
        for resource in &self.resources {
            if !resource_ids.insert(&resource.id) {
                return Err(DomainError::InvalidDefinition("duplicate resource ID"));
            }
            if resource.initial > resource.maximum {
                return Err(DomainError::InvalidDefinition(
                    "resource initial charges exceed maximum",
                ));
            }
        }
        for spellcasting in &self.spellcasting {
            if spellcasting
                .resource_ids
                .iter()
                .any(|id| !resource_ids.contains(id))
            {
                return Err(DomainError::InvalidDefinition(
                    "spellcasting references an unknown resource",
                ));
            }
        }
        let mut attack_ids = BTreeSet::new();
        for attack in &self.attacks {
            if !attack_ids.insert(&attack.id) {
                return Err(DomainError::InvalidDefinition("duplicate attack ID"));
            }
            attack.validate(&resource_ids)?;
        }
        Ok(())
    }

    pub fn versioned_ref(&self) -> VersionedDefinitionRef {
        VersionedDefinitionRef {
            id: self.id.clone(),
            revision: self.revision,
            ruleset: self.ruleset.id.clone(),
        }
    }
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    Serialize,
    Deserialize,
    JsonSchema,
    TS,
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "GridPosition.ts")]
pub struct GridPosition {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "Footprint.ts")]
pub struct Footprint {
    pub width_cells: u32,
    pub height_cells: u32,
}

impl Footprint {
    pub fn validate(self) -> Result<Self, DomainError> {
        if self.width_cells == 0 || self.height_cells == 0 {
            return Err(DomainError::InvalidDefinition(
                "participant footprint dimensions must be positive",
            ));
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "DeathSaveCounters.ts")]
pub struct DeathSaveCounters {
    pub successes: u8,
    pub failures: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "HitPointState.ts")]
pub struct HitPointState {
    base_maximum: u32,
    maximum_modifier: i32,
    current: u32,
    temporary: u32,
    pub hit_dice: Vec<HitDicePool>,
    pub death_saves: DeathSaveCounters,
}

impl HitPointState {
    pub fn new(base_maximum: u32) -> Self {
        Self {
            base_maximum,
            maximum_modifier: 0,
            current: base_maximum,
            temporary: 0,
            hit_dice: Vec::new(),
            death_saves: DeathSaveCounters {
                successes: 0,
                failures: 0,
            },
        }
    }

    pub fn effective_maximum(&self) -> Result<u32, DomainError> {
        let maximum = i64::from(self.base_maximum) + i64::from(self.maximum_modifier);
        if maximum < 0 || maximum > i64::from(u32::MAX) {
            return Err(DomainError::InvalidHitPoints(
                "effective maximum is outside the u32 range",
            ));
        }
        u32::try_from(maximum).map_err(|_| {
            DomainError::InvalidHitPoints("effective maximum is outside the u32 range")
        })
    }

    pub fn current(&self) -> u32 {
        self.current
    }

    pub fn temporary(&self) -> u32 {
        self.temporary
    }

    pub fn base_maximum(&self) -> u32 {
        self.base_maximum
    }

    pub fn maximum_modifier(&self) -> i32 {
        self.maximum_modifier
    }

    pub fn set_current(&mut self, value: u32) -> Result<(), DomainError> {
        if value > self.effective_maximum()? {
            return Err(DomainError::InvalidHitPoints(
                "current HP exceeds effective maximum",
            ));
        }
        self.current = value;
        Ok(())
    }

    pub fn set_maximum_modifier(&mut self, value: i32) -> Result<(), DomainError> {
        let mut candidate = self.clone();
        candidate.maximum_modifier = value;
        if candidate.current > candidate.effective_maximum()? {
            return Err(DomainError::InvalidHitPoints(
                "current HP exceeds the modified effective maximum",
            ));
        }
        self.maximum_modifier = value;
        Ok(())
    }

    /// Sets temporary HP. They never stack: the caller (operator or effect)
    /// chooses to keep the old amount or replace it (spec §8.4 step 3).
    pub fn set_temporary(&mut self, value: u32) {
        self.temporary = value;
    }

    /// One damage packet: temporary HP absorb first, the remainder reduces
    /// current HP (DMG-01, spec §8.4 step 3). Returns (temporary absorbed,
    /// hit points lost).
    pub fn take_damage(&mut self, amount: u32) -> (u32, u32) {
        let absorbed = self.temporary.min(amount);
        let rest = amount - absorbed;
        let lost = self.current.min(rest);
        self.temporary -= absorbed;
        self.current -= lost;
        (absorbed, lost)
    }

    pub fn validate(&self) -> Result<(), DomainError> {
        if self.current > self.effective_maximum()? {
            return Err(DomainError::InvalidHitPoints(
                "current HP exceeds effective maximum",
            ));
        }
        if self.death_saves.successes > 3 || self.death_saves.failures > 3 {
            return Err(DomainError::InvalidHitPoints(
                "death save counters must be between 0 and 3",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ResourceState.ts")]
pub struct ResourceState {
    current: u32,
    maximum: u32,
}

impl ResourceState {
    pub fn new(current: u32, maximum: u32) -> Result<Self, DomainError> {
        let state = Self { current, maximum };
        state.validate()?;
        Ok(state)
    }

    pub fn current(self) -> u32 {
        self.current
    }

    pub fn maximum(self) -> u32 {
        self.maximum
    }

    pub fn set_current(&mut self, value: u32) -> Result<(), DomainError> {
        if value > self.maximum {
            return Err(DomainError::InvalidResource(
                "current charges exceed maximum",
            ));
        }
        self.current = value;
        Ok(())
    }

    pub fn spend(&mut self, amount: u32) -> Result<(), DomainError> {
        self.current = self
            .current
            .checked_sub(amount)
            .ok_or(DomainError::InvalidResource(
                "resource charges cannot become negative",
            ))?;
        Ok(())
    }

    pub fn validate(self) -> Result<(), DomainError> {
        if self.current > self.maximum {
            return Err(DomainError::InvalidResource(
                "current charges exceed maximum",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "LifeState.ts")]
pub enum LifeState {
    Alive,
    Dying,
    Stable,
    Dead,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ActionGrant.ts")]
pub struct ActionGrant {
    pub source: FeatureId,
    pub count: u32,
    pub allowed_action_kinds: BTreeSet<String>,
    pub expires_at: Option<TurnId>,
    pub restrictions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ActionEconomyState.ts")]
pub struct ActionEconomyState {
    pub actions_remaining: u32,
    pub action_grants: Vec<ActionGrant>,
    pub bonus_action_available: bool,
    pub reaction_available: bool,
    pub object_interaction_available: bool,
    pub movement_feet_remaining: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "TokenAppearance.ts")]
pub struct TokenAppearance {
    pub label: String,
    pub color: String,
    pub image: Option<String>,
    pub display_scale: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "ConcentrationLink.ts")]
pub struct ConcentrationLink {
    pub effect: EffectId,
    pub source: ParticipantId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "EncounterParticipant.ts")]
pub struct EncounterParticipant {
    pub id: ParticipantId,
    pub definition: VersionedDefinitionRef,
    pub faction: crate::FactionId,
    pub position: Option<GridPosition>,
    pub footprint: Footprint,
    pub hp: HitPointState,
    pub resources: BTreeMap<ResourceId, ResourceState>,
    pub economy: ActionEconomyState,
    pub life_state: LifeState,
    pub surprised: bool,
    pub initiative: Option<InitiativeEntryId>,
    pub concentration: Option<ConcentrationLink>,
    pub token: TokenAppearance,
}

impl EncounterParticipant {
    pub fn validate(&self) -> Result<(), DomainError> {
        self.footprint.validate()?;
        self.hp.validate()?;
        for resource in self.resources.values() {
            resource.validate()?;
        }
        if self.token.display_scale == 0 {
            return Err(DomainError::InvalidDefinition(
                "token display scale must be positive",
            ));
        }
        Ok(())
    }

    pub fn initial_resources(
        definition: &CreatureDefinition,
    ) -> Result<BTreeMap<ResourceId, ResourceState>, DomainError> {
        definition.validate()?;
        definition
            .resources
            .iter()
            .map(|resource| {
                Ok((
                    resource.id.clone(),
                    ResourceState::new(resource.initial, resource.maximum)?,
                ))
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "EffectTarget.ts")]
pub enum EffectTarget {
    Participant { participant: ParticipantId },
    Area { origin: GridPosition },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "EffectDuration.ts")]
pub struct EffectDuration {
    pub description: String,
    pub expires_at_turn: Option<TurnId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "EffectInstance.ts")]
pub struct EffectInstance {
    pub id: EffectId,
    pub rule: RuleId,
    pub source: ParticipantId,
    pub target: EffectTarget,
    pub duration: EffectDuration,
    pub trigger_ids: Vec<RuleId>,
    pub support: SupportStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "RuleSourceRef.ts")]
pub struct RuleSourceRef {
    pub rule: RuleId,
    pub source: SourceId,
    pub edition: String,
    pub section: String,
}

pub const RULESET_5E_2014_ID: &str = "dnd-5e-2014";
pub const RULESET_5E_2014_VERSION: u32 = 1;

pub fn ruleset_5e_2014() -> Result<crate::RulesetRef, DomainError> {
    Ok(crate::RulesetRef {
        id: RulesetId::new(RULESET_5E_2014_ID)?,
        version: RulesetVersion::new(RULESET_5E_2014_VERSION)?,
    })
}
