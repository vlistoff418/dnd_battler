//! Weapon attack and typed damage resolution shared by the command planner,
//! the event reducer (authoritative revalidation) and the read side
//! (ATK-01/DMG-01, spec §7.2, §8.1, §8.4). P0 automates ordinary weapon
//! attacks; anything not computable here is an explicit ruling, never a
//! fabricated answer.

use encounter_forge_domain::{
    Ability, ActionId, AttackKind, AttackProfile, CreatureDefinition, DamageType, DefenseProfile,
    EncounterParticipant, LifeState, ParticipantId, ProficiencyBonusSource, ResourceId,
    WeaponProperty,
};
use encounter_forge_spatial::footprint_distance_ft;

use super::EncounterState;
use crate::{AdvantageMode, AppliedDamage, AppliedDefense, DiceGroup, RecordedRoll, RollModifier};

/// Technical input bounds for declared advantage sources, not game rules.
pub const MAX_ADVANTAGE_SOURCES: usize = 8;
pub const MAX_SOURCE_LABEL_LEN: usize = 64;

/// Inputs the attacker declares for one weapon attack. The same shape is
/// rebuilt from the recorded event for reducer revalidation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttackInput {
    pub attack: ActionId,
    pub target: ParticipantId,
    pub ability_choice: Option<Ability>,
    pub two_handed: bool,
    pub thrown: bool,
    pub advantage_sources: Vec<String>,
    pub disadvantage_sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttackLegality {
    pub profile: AttackProfile,
    pub mode: AdvantageMode,
    pub bonus: i32,
    pub target_ac: i32,
    pub distance_ft: u32,
    pub ammunition: Option<ResourceId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttackError {
    UnknownParticipant,
    UnknownAttack,
    MissingDefinition,
    MissingPosition,
    AttackerDown,
    TargetDown,
    SelfTarget,
    OutOfRange,
    NoAction,
    NoAmmunition,
    ConditionalDefense,
    UnsupportedArmorClass,
    ProficiencyRequiresRuling,
    InvalidOption,
    MixedDiceComponent,
    Overflow,
}

/// Advantage and disadvantage sources never stack: at least one of each
/// cancels to a single d20 (spec §7.2).
pub fn advantage_mode(advantage_sources: usize, disadvantage_sources: usize) -> AdvantageMode {
    match (advantage_sources > 0, disadvantage_sources > 0) {
        (true, false) => AdvantageMode::Advantage,
        (false, true) => AdvantageMode::Disadvantage,
        _ => AdvantageMode::Normal,
    }
}

fn cell_size_ft(state: &EncounterState) -> u32 {
    state
        .map()
        .map_or(encounter_forge_domain::GRID_CELL_SIZE_FT_5E, |map| {
            map.grid.cell_size_ft
        })
}

/// Footprint distance in feet; `None` when either side has no position, in
/// which case the attack needs a ruling instead of a fabricated distance.
pub fn distance_between(
    state: &EncounterState,
    attacker: &EncounterParticipant,
    target: &EncounterParticipant,
) -> Option<u32> {
    Some(footprint_distance_ft(
        attacker.position?,
        attacker.footprint,
        target.position?,
        target.footprint,
        cell_size_ft(state),
    ))
}

fn proficiency_bonus(definition: &CreatureDefinition) -> Result<i32, AttackError> {
    match &definition.combat_stats.proficiency_bonus {
        ProficiencyBonusSource::Fixed { value } => {
            i32::try_from(*value).map_err(|_| AttackError::Overflow)
        }
        ProficiencyBonusSource::ChallengeRating { override_value } => override_value
            .map(i32::try_from)
            .transpose()
            .map_err(|_| AttackError::Overflow)?
            .ok_or(AttackError::ProficiencyRequiresRuling),
        ProficiencyBonusSource::CharacterLevel => {
            let encounter_forge_domain::CreatureDetails::Character { profile } =
                &definition.details
            else {
                return Err(AttackError::MissingDefinition);
            };
            i32::try_from(
                profile
                    .proficiency_bonus()
                    .map_err(|_| AttackError::MissingDefinition)?,
            )
            .map_err(|_| AttackError::Overflow)
        }
    }
}

/// Effective armor class: exactly one base formula plus unconditional
/// modifiers. Conditional modifiers and non-numeric bases need a ruling.
pub fn effective_armor_class(definition: &CreatureDefinition) -> Result<i32, AttackError> {
    let profile = &definition.combat_stats.armor_class;
    let base = match &profile.base {
        encounter_forge_domain::ArmorClassBase::Fixed { value }
        | encounter_forge_domain::ArmorClassBase::Armor { value, .. }
        | encounter_forge_domain::ArmorClassBase::NaturalArmor { value } => *value,
        encounter_forge_domain::ArmorClassBase::UnarmoredDefense { .. }
        | encounter_forge_domain::ArmorClassBase::Spell { .. } => {
            return Err(AttackError::UnsupportedArmorClass);
        }
    };
    profile.modifiers.iter().try_fold(base, |total, modifier| {
        if modifier.condition.is_some() {
            return Err(AttackError::ConditionalDefense);
        }
        total
            .checked_add(modifier.value)
            .ok_or(AttackError::Overflow)
    })
}

/// Full legality of one weapon attack declaration. Pure; the caller decides
/// how to report errors.
pub fn check_attack(
    state: &EncounterState,
    attacker: &ParticipantId,
    input: &AttackInput,
) -> Result<AttackLegality, AttackError> {
    let attacker_state = state
        .participant(attacker)
        .ok_or(AttackError::UnknownParticipant)?;
    let attacker_definition = state
        .definition(attacker_state)
        .ok_or(AttackError::MissingDefinition)?;
    let profile = attacker_definition
        .attacks
        .iter()
        .find(|attack| attack.id == input.attack)
        .cloned()
        .ok_or(AttackError::UnknownAttack)?;
    if input.ability_choice.is_some() && !profile.properties.contains(&WeaponProperty::Finesse) {
        return Err(AttackError::InvalidOption);
    }
    if input.two_handed && !profile.properties.contains(&WeaponProperty::Versatile) {
        return Err(AttackError::InvalidOption);
    }
    if input.thrown && !profile.properties.contains(&WeaponProperty::Thrown) {
        return Err(AttackError::InvalidOption);
    }
    if attacker_state.life_state != LifeState::Alive {
        return Err(AttackError::AttackerDown);
    }
    if attacker_state.economy.actions_remaining == 0 {
        return Err(AttackError::NoAction);
    }
    if &input.target == attacker {
        return Err(AttackError::SelfTarget);
    }
    let target = state
        .participant(&input.target)
        .ok_or(AttackError::UnknownParticipant)?;
    if target.life_state != LifeState::Alive {
        return Err(AttackError::TargetDown);
    }
    let target_definition = state
        .definition(target)
        .ok_or(AttackError::MissingDefinition)?;
    let distance_ft =
        distance_between(state, attacker_state, target).ok_or(AttackError::MissingPosition)?;
    let ranged = profile.kind == AttackKind::RangedWeapon || input.thrown;
    let long_range = if ranged {
        let long = profile
            .long_range_feet
            .ok_or(AttackError::MissingDefinition)?;
        if distance_ft > long {
            return Err(AttackError::OutOfRange);
        }
        let normal = profile
            .normal_range_feet
            .ok_or(AttackError::MissingDefinition)?;
        distance_ft > normal
    } else {
        if distance_ft > profile.reach_feet {
            return Err(AttackError::OutOfRange);
        }
        false
    };
    let ammunition = if profile.properties.contains(&WeaponProperty::Ammunition) {
        let resource = profile
            .ammunition_resource
            .clone()
            .ok_or(AttackError::MissingDefinition)?;
        let available = attacker_state
            .resources
            .get(&resource)
            .ok_or(AttackError::MissingDefinition)?;
        if available.current() == 0 {
            return Err(AttackError::NoAmmunition);
        }
        Some(resource)
    } else {
        None
    };
    let bonus = attack_bonus(attacker_definition, &profile, ranged, input)?;
    let target_ac = effective_armor_class(target_definition)?;
    let declared = advantage_mode(
        input.advantage_sources.len(),
        input.disadvantage_sources.len(),
    );
    let mode = if long_range {
        match declared {
            AdvantageMode::Advantage => AdvantageMode::Normal,
            _ => AdvantageMode::Disadvantage,
        }
    } else {
        declared
    };
    Ok(AttackLegality {
        profile,
        mode,
        bonus,
        target_ac,
        distance_ft,
        ammunition,
    })
}

fn attack_bonus(
    definition: &CreatureDefinition,
    profile: &AttackProfile,
    ranged: bool,
    input: &AttackInput,
) -> Result<i32, AttackError> {
    match &profile.bonus {
        encounter_forge_domain::AttackBonusModel::Fixed { value } => Ok(*value),
        encounter_forge_domain::AttackBonusModel::Derived {
            ability,
            proficient,
            additional_bonus,
        } => {
            let default_ability = if ranged && !input.thrown {
                Ability::Dexterity
            } else {
                Ability::Strength
            };
            let ability = input.ability_choice.or(*ability).unwrap_or(default_ability);
            let mut total = definition.abilities.modifier(ability);
            if *proficient {
                total = total
                    .checked_add(proficiency_bonus(definition)?)
                    .ok_or(AttackError::Overflow)?;
            }
            total
                .checked_add(*additional_bonus)
                .ok_or(AttackError::Overflow)
        }
    }
}

/// Damage dice groups and per-component flat modifiers, in component order.
/// A critical hit doubles every damage die, never the flat bonuses
/// (spec §8.4). Versatile swaps the first component's dice when two-handed.
pub fn damage_groups(
    profile: &AttackProfile,
    two_handed: bool,
    critical: bool,
) -> Result<(Vec<DiceGroup>, Vec<RollModifier>), AttackError> {
    let mut groups = Vec::with_capacity(profile.damage.len());
    let mut modifiers = Vec::with_capacity(profile.damage.len());
    for (index, component) in profile.damage.iter().enumerate() {
        let mut dice = component.dice.clone();
        if index == 0 && two_handed {
            let versatile = profile.versatile_damage.ok_or(AttackError::InvalidOption)?;
            dice = vec![versatile];
        }
        let [single] = dice.as_slice() else {
            // Automated resolution needs exactly one dice kind per component
            // so roll groups align 1:1 with typed components (P0 limit).
            return Err(AttackError::MixedDiceComponent);
        };
        let multiplier = if critical { 2 } else { 1 };
        let count = single
            .count
            .checked_mul(multiplier)
            .ok_or(AttackError::Overflow)?;
        groups.push(DiceGroup {
            sides: single.sides,
            count,
            label: Some(format!("{:?}", component.damage_type)),
        });
        modifiers.push(RollModifier {
            value: component.flat_bonus,
            source: None,
            label: format!("{:?} flat", component.damage_type),
        });
    }
    Ok((groups, modifiers))
}

/// Applies one component's typed defenses: immunity zeroes, resistance halves
/// rounding down, vulnerability doubles; resistance before vulnerability,
/// after other modifiers (spec §8.4). Conditional defenses need a ruling.
pub fn apply_defense(
    defenses: &DefenseProfile,
    damage_type: DamageType,
    raw: i32,
) -> Result<(AppliedDefense, u32), AttackError> {
    let raw = u32::try_from(raw.max(0)).map_err(|_| AttackError::Overflow)?;
    let matches = |entry: &encounter_forge_domain::DamageDefense| entry.damage_type == damage_type;
    let conditional = |entry: &encounter_forge_domain::DamageDefense| !entry.conditions.is_empty();
    if defenses.immunities.iter().any(matches) {
        if defenses
            .immunities
            .iter()
            .any(|entry| matches(entry) && conditional(entry))
        {
            return Err(AttackError::ConditionalDefense);
        }
        return Ok((AppliedDefense::Immunity, 0));
    }
    let mut amount = raw;
    let mut applied = AppliedDefense::None;
    if defenses.resistances.iter().any(matches) {
        if defenses
            .resistances
            .iter()
            .any(|entry| matches(entry) && conditional(entry))
        {
            return Err(AttackError::ConditionalDefense);
        }
        amount /= 2;
        applied = AppliedDefense::Resistance;
    }
    if defenses.vulnerabilities.iter().any(matches) {
        if defenses
            .vulnerabilities
            .iter()
            .any(|entry| matches(entry) && conditional(entry))
        {
            return Err(AttackError::ConditionalDefense);
        }
        amount = amount.checked_mul(2).ok_or(AttackError::Overflow)?;
        applied = AppliedDefense::Vulnerability;
    }
    Ok((applied, amount))
}

/// Recomputes the typed damage application from a recorded damage roll and
/// the attack/target definitions. Fully deterministic: no dice, no clock.
pub fn compute_application(
    profile: &AttackProfile,
    target: &CreatureDefinition,
    roll: &RecordedRoll,
    two_handed: bool,
    critical: bool,
) -> Result<(Vec<AppliedDamage>, u32), AttackError> {
    let (groups, modifiers) = damage_groups(profile, two_handed, critical)?;
    if roll.request.groups != groups || roll.request.modifiers != modifiers {
        return Err(AttackError::MissingDefinition);
    }
    if roll.faces.len() != groups.len() {
        return Err(AttackError::MissingDefinition);
    }
    let mut components = Vec::with_capacity(profile.damage.len());
    let mut total = 0_u32;
    for (index, component) in profile.damage.iter().enumerate() {
        let faces_total = roll
            .faces
            .get(index)
            .map(|faces| faces.iter().fold(0_i32, |sum, face| sum + i32::from(*face)))
            .unwrap_or(0);
        let raw = faces_total
            .checked_add(component.flat_bonus)
            .ok_or(AttackError::Overflow)?;
        let (defense, final_amount) = apply_defense(&target.defenses, component.damage_type, raw)?;
        total = total
            .checked_add(final_amount)
            .ok_or(AttackError::Overflow)?;
        components.push(AppliedDamage {
            damage_type: component.damage_type,
            raw_amount: raw,
            defense,
            final_amount,
        });
    }
    Ok((components, total))
}

/// The HP consequence of one damage packet: temporary HP absorb first, the
/// remainder reduces current HP (spec §8.4 step 3). Dropping to 0 HP moves
/// an alive creature to Dying; death saves and instant death are S3-003.
pub fn apply_to_hit_points(
    participant: &EncounterParticipant,
    total: u32,
) -> (u32, u32, u32, u32, LifeState) {
    let hp = &participant.hp;
    let temporary_absorbed = hp.temporary().min(total);
    let rest = total - temporary_absorbed;
    let hit_points_lost = hp.current().min(rest);
    let resulting_current = hp.current() - hit_points_lost;
    let resulting_temporary = hp.temporary() - temporary_absorbed;
    let life_state = if participant.life_state == LifeState::Alive && resulting_current == 0 {
        LifeState::Dying
    } else {
        participant.life_state
    };
    (
        temporary_absorbed,
        hit_points_lost,
        resulting_temporary,
        resulting_current,
        life_state,
    )
}
