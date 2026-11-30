use std::collections::{BTreeMap, BTreeSet, VecDeque};

use encounter_forge_combat_engine::{
    ChoiceDescriptor, CombatCommand, CommandEnvelope, CommandSource, DecisionKind, DiceProvider,
    EncounterState, EventIdFactory, PendingResolution, PendingResolutionId, ResolutionState,
    RollRequest, RollResolutionError, ScenePhase,
};
use encounter_forge_domain::*;

#[derive(Debug, Default)]
pub struct SequentialEventIds;

impl EventIdFactory for SequentialEventIds {
    type Error = DomainError;

    fn next_event_id(
        &mut self,
        encounter: &EncounterId,
        sequence: EventSequence,
    ) -> Result<EventId, Self::Error> {
        EventId::new(format!("{}-event-{}", encounter.as_str(), sequence.get()))
    }
}

#[derive(Debug, Default)]
pub struct ScriptedDiceProvider {
    rolls: VecDeque<Vec<Vec<u16>>>,
}

impl ScriptedDiceProvider {
    pub fn new(rolls: Vec<Vec<Vec<u16>>>) -> Self {
        Self {
            rolls: rolls.into(),
        }
    }
}

impl DiceProvider for ScriptedDiceProvider {
    fn roll(&mut self, _request: &RollRequest) -> Result<Vec<Vec<u16>>, RollResolutionError> {
        self.rolls
            .pop_front()
            .ok_or(RollResolutionError::DiceProvider)
    }
}

pub fn id<T>(value: &str) -> T
where
    T: TryFrom<String, Error = DomainError>,
{
    T::try_from(value.to_owned()).expect("valid fixture ID")
}

pub fn definition() -> CreatureDefinition {
    let ruleset = ruleset_5e_2014().expect("valid fixture ruleset");
    let resource = ResourceDefinition {
        id: id("recharge"),
        name: LocalizedText::bilingual("Recharge", "Перезарядка"),
        maximum: 1,
        initial: 1,
        reset: ResourceReset::StartOfTurn,
    };
    let arrows = ResourceDefinition {
        id: id("arrows"),
        name: LocalizedText::bilingual("Arrows", "Стрелы"),
        maximum: 20,
        initial: 20,
        reset: ResourceReset::Never,
    };
    CreatureDefinition {
        id: id("fixture-goblin"),
        revision: DefinitionRevision::ONE,
        ruleset: ruleset.clone(),
        name: LocalizedText::bilingual("Fixture goblin", "Тестовый гоблин"),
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
        senses: Vec::new(),
        languages: Vec::new(),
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
        resources: vec![resource, arrows],
        origin: ContentProvenance {
            pack_id: id("fixture-pack"),
            pack_version: "1.0.0".to_owned(),
            source_id: id("fixture-source"),
            license: "Original test fixture; no closed-book content".to_owned(),
            source_description: "Synthetic data used only by automated tests".to_owned(),
            modified: false,
            support: SupportStatus::Assisted,
        },
        details: CreatureDetails::Monster {
            stat_block: MonsterStatBlock {
                challenge_rating: Rational {
                    numerator: 1,
                    denominator: 4,
                },
                experience_points: 50,
                fixed_saves: BTreeMap::new(),
                fixed_skills: BTreeMap::new(),
                published_notes: None,
            },
        },
    }
}

pub fn participant(name: &str) -> EncounterParticipant {
    participant_at(name, 0, 0)
}

pub fn participant_at(name: &str, x: i32, y: i32) -> EncounterParticipant {
    let definition = definition();
    let mut hp = HitPointState::new(definition.combat_stats.hit_points.base_maximum);
    hp.hit_dice = definition.combat_stats.hit_points.hit_dice.clone();
    EncounterParticipant {
        id: id(name),
        definition: definition.versioned_ref(),
        faction: id("monsters"),
        position: Some(GridPosition { x, y }),
        footprint: Footprint {
            width_cells: 1,
            height_cells: 1,
        },
        hp,
        resources: EncounterParticipant::initial_resources(&definition)
            .expect("valid fixture resources"),
        economy: ActionEconomyState::default(),
        life_state: LifeState::Alive,
        surprised: false,
        initiative: None,
        concentration: None,
        token: TokenAppearance {
            label: name.to_owned(),
            color: "#888888".to_owned(),
            image: None,
            display_scale: 1,
        },
    }
}

pub fn pending(actor: &ParticipantId) -> PendingResolution {
    PendingResolution {
        id: PendingResolutionId::Reaction {
            decision: id("reaction-1"),
        },
        actor: actor.clone(),
        active_turn: Some(id("turn-1")),
        handler: RuleHandlerRef {
            id: id("fixture-reaction"),
            version: HandlerVersion::ONE,
        },
        phase: id("await-reaction"),
        operands: Vec::new(),
        stack: Vec::new(),
        roll_request: None,
        decision_kind: Some(DecisionKind::Reaction),
        allow_decline: true,
        choices: vec![
            ChoiceDescriptor {
                id: id("use-reaction"),
                label: LocalizedText::bilingual("Use reaction", "Использовать реакцию"),
                available: true,
                reason_code: None,
                costs: Vec::new(),
                restrictions: Vec::new(),
            },
            ChoiceDescriptor {
                id: id("unavailable"),
                label: LocalizedText::bilingual("Unavailable", "Недоступно"),
                available: false,
                reason_code: Some("FIXTURE_UNAVAILABLE".to_owned()),
                costs: Vec::new(),
                restrictions: Vec::new(),
            },
        ],
        prompt: LocalizedText::bilingual("Choose a reaction", "Выберите реакцию"),
    }
}

fn active_participant(name: &str) -> EncounterParticipant {
    let mut participant = participant(name);
    participant.economy = ActionEconomyState {
        actions_remaining: 1,
        action_grants: Vec::new(),
        bonus_action_available: true,
        reaction_available: true,
        object_interaction_available: true,
        movement_feet_remaining: 30,
    };
    participant
}

pub fn encounter_state() -> EncounterState {
    EncounterState::new(id("encounter-1"), ruleset_5e_2014().expect("valid ruleset"))
        .with_definition(definition())
        .expect("valid definition")
        .with_participant(active_participant("goblin-1"))
        .expect("valid first participant")
        .with_participant(active_participant("goblin-2"))
        .expect("valid second participant")
        .with_phase(ScenePhase::Active {
            resolution: ResolutionState::AwaitCommand,
        })
}

pub fn setup_state() -> EncounterState {
    EncounterState::new(id("encounter-1"), ruleset_5e_2014().expect("valid ruleset"))
        .with_definition(definition())
        .expect("valid definition")
        .with_participant(participant("goblin-1"))
        .expect("valid first participant")
}

/// Empty 12x12 grid map for movement tests.
pub fn basic_map() -> MapDefinition {
    MapDefinition {
        id: id("fixture-map"),
        revision: DefinitionRevision::ONE,
        name: LocalizedText::bilingual("Fixture map", "Тестовая карта"),
        grid: MapGrid {
            cell_size_ft: GRID_CELL_SIZE_FT_5E,
            width_cells: 12,
            height_cells: 12,
        },
        asset: None,
        calibration: None,
        difficult_cells: BTreeSet::new(),
        blocked_cells: BTreeSet::new(),
        blocked_edges: BTreeSet::new(),
    }
}

pub fn command(
    command_id: &str,
    expected_revision: u32,
    payload: CombatCommand,
) -> CommandEnvelope {
    command_from(
        command_id,
        expected_revision,
        payload,
        CommandSource::Test {
            controller_id: id("test-controller"),
        },
    )
}

pub fn human_command(
    command_id: &str,
    expected_revision: u32,
    payload: CombatCommand,
) -> CommandEnvelope {
    command_from(
        command_id,
        expected_revision,
        payload,
        CommandSource::Human {
            controller_id: id("human-controller"),
        },
    )
}

pub fn command_from(
    command_id: &str,
    expected_revision: u32,
    payload: CombatCommand,
    source: CommandSource,
) -> CommandEnvelope {
    CommandEnvelope {
        contract_version: 1,
        command_id: id(command_id),
        encounter_id: id("encounter-1"),
        expected_revision: Revision::new(expected_revision),
        actor: None,
        source,
        correlation_id: id("correlation-1"),
        payload,
    }
}

pub fn ruling(participant: &str, hp: u32) -> CombatCommand {
    CombatCommand::ApplyRuling {
        ruling: encounter_forge_combat_engine::Ruling {
            reason: "Fixture manual adjustment".to_owned(),
            source: None,
            operation: encounter_forge_combat_engine::RulingOperation::SetCurrentHitPoints {
                participant: id(participant),
                value: hp,
            },
        },
    }
}
