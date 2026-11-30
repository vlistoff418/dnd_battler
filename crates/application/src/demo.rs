//! Built-in demo content for the vertical UI slice.
//!
//! The goblin follows the SRD 5.1 stat block (CC-BY-4.0); the hero is
//! original Encounter Forge demo content. A versioned content pack with
//! catalog import arrives with S5-001. A separate original multi-dice demo
//! profile is available in dedicated test encounters.

use std::collections::{BTreeMap, BTreeSet};

use encounter_forge_domain::*;

fn id<T>(value: &str) -> T
where
    T: TryFrom<String, Error = DomainError>,
{
    T::try_from(value.to_owned()).expect("static demo ID is valid")
}

fn provenance(source_id: &str, license: &str, description: &str) -> ContentProvenance {
    ContentProvenance {
        pack_id: id("ef-demo-pack"),
        pack_version: "1.0.0".to_owned(),
        source_id: id(source_id),
        license: license.to_owned(),
        source_description: description.to_owned(),
        modified: false,
        support: SupportStatus::Automated,
    }
}

/// SRD 5.1 goblin: Small humanoid, AC 15, HP 7 (2d6), scimitar and shortbow.
pub fn demo_goblin() -> CreatureDefinition {
    let ruleset = ruleset_5e_2014().expect("valid ruleset");
    let arrows = ResourceDefinition {
        id: id("arrows"),
        name: LocalizedText::bilingual("Arrows", "Стрелы"),
        maximum: 20,
        initial: 20,
        reset: ResourceReset::Never,
    };
    CreatureDefinition {
        id: id("srd-goblin"),
        revision: DefinitionRevision::ONE,
        ruleset,
        name: LocalizedText::bilingual("Goblin", "Гоблин"),
        kind: CreatureKind::Monster,
        size: SizeCategory::Small,
        creature_type: CreatureType::Humanoid,
        abilities: AbilityScores {
            strength: 8,
            dexterity: 14,
            constitution: 10,
            intelligence: 10,
            wisdom: 8,
            charisma: 8,
        },
        combat_stats: CombatStats {
            armor_class: ArmorClassProfile {
                // P0 records the published value; leather + shield breakdown
                // stays descriptive until item modeling lands.
                base: ArmorClassBase::Fixed { value: 15 },
                modifiers: Vec::new(),
            },
            hit_points: HitPointDefinition {
                base_maximum: 7,
                formula: Some("2d6".to_owned()),
                hit_dice: vec![HitDicePool { die: 6, count: 2 }],
            },
            initiative: CheckModifierModel::Derived {
                ability: Ability::Dexterity,
                proficiency: ProficiencyLevel::None,
                additional_bonus: 0,
            },
            proficiency_bonus: ProficiencyBonusSource::Fixed { value: 2 },
        },
        proficiencies: ProficiencySet {
            saving_throws: BTreeMap::new(),
            skills: BTreeMap::new(),
            weapons: BTreeSet::new(),
            armor: BTreeSet::new(),
            tools: BTreeSet::new(),
            additional_check_bonus: 0,
        },
        speeds: MovementSpeeds {
            walk: Some(30),
            ..MovementSpeeds::default()
        },
        senses: vec![Sense {
            name: "darkvision".to_owned(),
            range_feet: Some(60),
            description: None,
        }],
        languages: vec![id("common"), id("goblin")],
        defenses: DefenseProfile::default(),
        features: Vec::new(),
        actions: Vec::new(),
        attacks: vec![
            AttackProfile {
                id: id("scimitar"),
                name: LocalizedText::bilingual("Scimitar", "Сабля"),
                kind: AttackKind::MeleeWeapon,
                reach_feet: 5,
                normal_range_feet: None,
                long_range_feet: None,
                bonus: AttackBonusModel::Fixed { value: 4 },
                damage: vec![DamageComponent {
                    dice: vec![DamageDice { sides: 6, count: 1 }],
                    flat_bonus: 2,
                    damage_type: DamageType::Slashing,
                    magical: false,
                }],
                properties: BTreeSet::from([WeaponProperty::Finesse, WeaponProperty::Light]),
                versatile_damage: None,
                ammunition_resource: None,
                support: SupportStatus::Automated,
            },
            AttackProfile {
                id: id("shortbow"),
                name: LocalizedText::bilingual("Shortbow", "Короткий лук"),
                kind: AttackKind::RangedWeapon,
                reach_feet: 5,
                normal_range_feet: Some(80),
                long_range_feet: Some(320),
                bonus: AttackBonusModel::Fixed { value: 4 },
                damage: vec![DamageComponent {
                    dice: vec![DamageDice { sides: 6, count: 1 }],
                    flat_bonus: 2,
                    damage_type: DamageType::Piercing,
                    magical: false,
                }],
                properties: BTreeSet::from([WeaponProperty::Ammunition, WeaponProperty::TwoHanded]),
                versatile_damage: None,
                ammunition_resource: Some(id("arrows")),
                support: SupportStatus::Automated,
            },
        ],
        spellcasting: Vec::new(),
        resources: vec![arrows],
        origin: provenance(
            "srd-5.1",
            "CC-BY-4.0",
            "SRD 5.1 goblin stat block; Nimble Escape is not automated in P0",
        ),
        details: CreatureDetails::Monster {
            stat_block: MonsterStatBlock {
                challenge_rating: Rational {
                    numerator: 1,
                    denominator: 4,
                },
                experience_points: 50,
                fixed_saves: BTreeMap::new(),
                fixed_skills: BTreeMap::from([(
                    "stealth".to_owned(),
                    CheckModifierModel::Fixed { value: 6 },
                )]),
                published_notes: None,
            },
        },
    }
}

/// Original demo hero: a level 1 fighter profile with a longsword, using the
/// derived attack bonus path (STR + proficiency).
pub fn demo_hero() -> CreatureDefinition {
    let ruleset = ruleset_5e_2014().expect("valid ruleset");
    CreatureDefinition {
        id: id("demo-hero"),
        revision: DefinitionRevision::ONE,
        ruleset: ruleset.clone(),
        name: LocalizedText::bilingual("Demo hero", "Герой-демо"),
        kind: CreatureKind::Character,
        size: SizeCategory::Medium,
        creature_type: CreatureType::Humanoid,
        abilities: AbilityScores {
            strength: 14,
            dexterity: 12,
            constitution: 14,
            intelligence: 10,
            wisdom: 12,
            charisma: 10,
        },
        combat_stats: CombatStats {
            armor_class: ArmorClassProfile {
                base: ArmorClassBase::Fixed { value: 16 },
                modifiers: Vec::new(),
            },
            hit_points: HitPointDefinition {
                base_maximum: 12,
                formula: Some("1d10+2".to_owned()),
                hit_dice: vec![HitDicePool { die: 10, count: 1 }],
            },
            initiative: CheckModifierModel::Derived {
                ability: Ability::Dexterity,
                proficiency: ProficiencyLevel::None,
                additional_bonus: 0,
            },
            proficiency_bonus: ProficiencyBonusSource::CharacterLevel,
        },
        proficiencies: ProficiencySet {
            saving_throws: BTreeMap::from([
                (Ability::Strength, ProficiencyLevel::Proficient),
                (Ability::Constitution, ProficiencyLevel::Proficient),
            ]),
            skills: BTreeMap::new(),
            weapons: BTreeSet::new(),
            armor: BTreeSet::new(),
            tools: BTreeSet::new(),
            additional_check_bonus: 0,
        },
        speeds: MovementSpeeds {
            walk: Some(30),
            ..MovementSpeeds::default()
        },
        senses: Vec::new(),
        languages: vec![id("common")],
        defenses: DefenseProfile::default(),
        features: Vec::new(),
        actions: Vec::new(),
        attacks: vec![AttackProfile {
            id: id("longsword"),
            name: LocalizedText::bilingual("Longsword", "Длинный меч"),
            kind: AttackKind::MeleeWeapon,
            reach_feet: 5,
            normal_range_feet: None,
            long_range_feet: None,
            bonus: AttackBonusModel::Derived {
                ability: None,
                proficient: true,
                additional_bonus: 0,
            },
            damage: vec![DamageComponent {
                dice: vec![DamageDice { sides: 8, count: 1 }],
                flat_bonus: 2,
                damage_type: DamageType::Slashing,
                magical: false,
            }],
            properties: BTreeSet::from([WeaponProperty::Versatile]),
            versatile_damage: Some(DamageDice {
                sides: 10,
                count: 1,
            }),
            ammunition_resource: None,
            support: SupportStatus::Automated,
        }],
        spellcasting: Vec::new(),
        resources: Vec::new(),
        origin: provenance(
            "ef-demo-original",
            "CC0-1.0",
            "Original Encounter Forge demo content; no published stat block",
        ),
        details: CreatureDetails::Character {
            profile: CharacterProfile {
                classes: vec![ClassLevelEntry {
                    class_id: id("fighter"),
                    subclass_id: None,
                    level: 1,
                    choices: BTreeMap::new(),
                }],
                ..CharacterProfile::default()
            },
        },
    }
}

/// Original test content: multiple dice of one size and a second typed
/// component. Its own definition ID keeps existing demo heroes and saves
/// unchanged. No new combat rule or published stat block is introduced.
pub fn demo_multi_dice_hero() -> CreatureDefinition {
    let mut hero = demo_hero();
    hero.id = id("demo-multi-dice-hero");
    hero.name = LocalizedText::bilingual("Dice-test hero", "Тестовый герой кубов");
    hero.origin = provenance(
        "ef-demo-original",
        "CC0-1.0",
        "Original Encounter Forge multi-dice test profile; no published stat block",
    );
    hero.attacks = vec![AttackProfile {
        id: id("demo-multi-dice-strike"),
        name: LocalizedText::bilingual(
            "Test strike (2d6 + 2 + 1d4)",
            "Тестовый удар (2d6 + 2 + 1d4)",
        ),
        kind: AttackKind::MeleeWeapon,
        reach_feet: 5,
        normal_range_feet: None,
        long_range_feet: None,
        bonus: AttackBonusModel::Derived {
            ability: None,
            proficient: true,
            additional_bonus: 0,
        },
        damage: vec![
            DamageComponent {
                dice: vec![DamageDice { sides: 6, count: 2 }],
                flat_bonus: 2,
                damage_type: DamageType::Slashing,
                magical: false,
            },
            DamageComponent {
                dice: vec![DamageDice { sides: 4, count: 1 }],
                flat_bonus: 0,
                damage_type: DamageType::Fire,
                magical: false,
            },
        ],
        properties: BTreeSet::new(),
        versatile_damage: None,
        ammunition_resource: None,
        support: SupportStatus::Automated,
    }];
    hero
}

/// Definitions available to the setup view of the vertical slice.
pub fn demo_definitions() -> Vec<CreatureDefinition> {
    vec![demo_goblin(), demo_hero(), demo_multi_dice_hero()]
}

/// Empty 12x12 demo map with a short wall and a difficult-terrain patch so
/// movement legality and cost previews are visible in the vertical slice.
pub fn demo_map() -> MapDefinition {
    let blocked_edges = [
        GridEdge::between(GridPosition { x: 5, y: 3 }, GridPosition { x: 5, y: 4 }),
        GridEdge::between(GridPosition { x: 5, y: 4 }, GridPosition { x: 5, y: 5 }),
        GridEdge::between(GridPosition { x: 5, y: 5 }, GridPosition { x: 6, y: 5 }),
    ]
    .into_iter()
    .collect::<Result<BTreeSet<_>, _>>()
    .expect("static demo wall edges are adjacent");
    MapDefinition {
        id: id("demo-map"),
        revision: DefinitionRevision::ONE,
        name: LocalizedText::bilingual("Demo field", "Демо-поле"),
        grid: MapGrid {
            cell_size_ft: GRID_CELL_SIZE_FT_5E,
            width_cells: 12,
            height_cells: 12,
        },
        asset: None,
        calibration: None,
        difficult_cells: BTreeSet::from([GridPosition { x: 6, y: 6 }, GridPosition { x: 7, y: 6 }]),
        blocked_cells: BTreeSet::from([GridPosition { x: 5, y: 4 }]),
        blocked_edges,
    }
}

/// An unplaced participant built from a demo definition; placement happens
/// through the `PlaceParticipant` command (UI-01).
pub fn demo_participant(
    participant_id: &str,
    definition: &CreatureDefinition,
    faction: &str,
) -> EncounterParticipant {
    let mut hp = HitPointState::new(definition.combat_stats.hit_points.base_maximum);
    hp.hit_dice = definition.combat_stats.hit_points.hit_dice.clone();
    EncounterParticipant {
        id: id(participant_id),
        definition: definition.versioned_ref(),
        faction: id(faction),
        position: None,
        footprint: Footprint {
            width_cells: 1,
            height_cells: 1,
        },
        hp,
        resources: EncounterParticipant::initial_resources(definition)
            .expect("valid demo resources"),
        economy: ActionEconomyState::default(),
        life_state: LifeState::Alive,
        surprised: false,
        initiative: None,
        concentration: None,
        token: TokenAppearance {
            label: participant_id.to_owned(),
            color: "#888888".to_owned(),
            image: None,
            display_scale: 1,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_definitions_and_map_are_valid() {
        for definition in demo_definitions() {
            definition.validate().expect("valid demo definition");
        }
        demo_map().validate().expect("valid demo map");
        let goblin = demo_goblin();
        let participant = demo_participant("goblin-1", &goblin, "monsters");
        participant.validate().expect("valid demo participant");
        assert!(participant.position.is_none());
        assert_eq!(participant.hp.current(), 7);
    }
}
