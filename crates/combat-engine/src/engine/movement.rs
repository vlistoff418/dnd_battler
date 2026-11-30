//! Shared movement and placement legality used by the command planner, the
//! event reducer (authoritative revalidation) and the read-side previews.
//! All geometry comes from the headless `spatial` crate; this module only
//! adapts encounter state to it. P0 automates voluntary walk movement;
//! other modes are explicit rulings (spec §4.4, §18.2).

use encounter_forge_domain::{EncounterParticipant, GridPosition, MapDefinition, ParticipantId};
use encounter_forge_spatial::{
    Mover, Occupancy, Occupant, OccupantRelation, PathRejection, ValidatedPath, footprint_cells,
    validate_path,
};

use super::EncounterState;
use crate::MovementMode;

/// Technical input bound for one Move command, not a game rule.
pub const MAX_MOVE_PATH_STEPS: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveLegalityError {
    MapNotSet,
    UnknownParticipant,
    MissingPosition,
    UnsupportedMode,
    PathTooLong,
    Path(PathRejection),
    ExceedsBudget { total_ft: u32, budget_ft: u32 },
    InvalidMover,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveLegality {
    pub start: GridPosition,
    pub path: ValidatedPath,
    pub budget_ft: u32,
}

pub fn mover_profile(state: &EncounterState, mover: &ParticipantId) -> Option<Mover> {
    let participant = state.participant(mover)?;
    let definition = state.definition(participant)?;
    Some(Mover {
        footprint: participant.footprint,
        size: definition.size,
    })
}

/// Occupancy of every other positioned participant. P0 conservative default:
/// same faction is non-hostile, anything else is hostile until a faction
/// relation matrix is modeled (spec §2.4).
pub fn occupancy_for(state: &EncounterState, mover: &ParticipantId) -> Occupancy {
    let mover_faction = state.participant(mover).map(|p| p.faction.clone());
    let occupants = state
        .participants()
        .values()
        .filter(|participant| &participant.id != mover)
        .filter_map(|participant| {
            let position = participant.position?;
            let definition = state.definition(participant)?;
            let relation = if Some(&participant.faction) == mover_faction.as_ref() {
                OccupantRelation::NonHostile
            } else {
                OccupantRelation::Hostile
            };
            Some(Occupant::from_footprint(
                position,
                participant.footprint,
                definition.size,
                relation,
            ))
        })
        .collect();
    Occupancy::new(occupants)
}

/// Full legality of a voluntary walk move: map, mode, explicit path and the
/// remaining movement budget. Pure; the caller decides how to report errors.
pub fn check_move(
    state: &EncounterState,
    mover: &ParticipantId,
    mode: MovementMode,
    path: &[GridPosition],
) -> Result<MoveLegality, MoveLegalityError> {
    if mode != MovementMode::Walk {
        return Err(MoveLegalityError::UnsupportedMode);
    }
    let map = state.map().ok_or(MoveLegalityError::MapNotSet)?;
    let participant = state
        .participant(mover)
        .ok_or(MoveLegalityError::UnknownParticipant)?;
    let start = participant
        .position
        .ok_or(MoveLegalityError::MissingPosition)?;
    if path.len() > MAX_MOVE_PATH_STEPS {
        return Err(MoveLegalityError::PathTooLong);
    }
    let profile = mover_profile(state, mover)
        .ok_or(MoveLegalityError::InvalidMover)?
        .validate()
        .map_err(|_| MoveLegalityError::InvalidMover)?;
    let occupancy = occupancy_for(state, mover);
    let validated =
        validate_path(map, &occupancy, &profile, start, path).map_err(MoveLegalityError::Path)?;
    let budget_ft = participant.economy.movement_feet_remaining;
    if validated.total_ft > budget_ft {
        return Err(MoveLegalityError::ExceedsBudget {
            total_ft: validated.total_ft,
            budget_ft,
        });
    }
    Ok(MoveLegality {
        start,
        path: validated,
        budget_ft,
    })
}

/// Walk speed granted by Dash for the current turn (spec §6.4). P0 uses the
/// walk speed; creatures without one gain no movement from Dash.
pub fn dash_speed(state: &EncounterState, participant: &ParticipantId) -> Option<u32> {
    let participant = state.participant(participant)?;
    let definition = state.definition(participant)?;
    Some(definition.speeds.walk.unwrap_or(0))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlacementError {
    OutsideMap,
    BlockedTerrain,
    Overlap { other: ParticipantId },
    MissingPosition { participant: ParticipantId },
}

/// Placement legality of one footprint anchor: inside the map, not on
/// blocking terrain, not overlapping another positioned participant.
pub fn validate_placement(
    map: &MapDefinition,
    participants: &std::collections::BTreeMap<ParticipantId, EncounterParticipant>,
    subject: &ParticipantId,
    anchor: GridPosition,
    footprint: encounter_forge_domain::Footprint,
) -> Result<(), PlacementError> {
    if !map
        .grid
        .contains_footprint(anchor, footprint.width_cells, footprint.height_cells)
    {
        return Err(PlacementError::OutsideMap);
    }
    if footprint_cells(anchor, footprint)
        .iter()
        .any(|cell| map.is_blocked(*cell))
    {
        return Err(PlacementError::BlockedTerrain);
    }
    for other in participants.values() {
        if &other.id == subject {
            continue;
        }
        let Some(other_anchor) = other.position else {
            continue;
        };
        if footprints_overlap(anchor, footprint, other_anchor, other.footprint) {
            return Err(PlacementError::Overlap {
                other: other.id.clone(),
            });
        }
    }
    Ok(())
}

/// Validates every participant that already has a position (used when a map
/// is pinned during Setup).
pub fn validate_placed_positions(
    map: &MapDefinition,
    participants: &std::collections::BTreeMap<ParticipantId, EncounterParticipant>,
) -> Result<(), PlacementError> {
    for participant in participants.values() {
        if let Some(anchor) = participant.position {
            validate_placement(
                map,
                participants,
                &participant.id,
                anchor,
                participant.footprint,
            )?;
        }
    }
    Ok(())
}

/// Every participant needs a legal position before initiative setup starts
/// on a mapped scene (spec §6.2 "check positions").
pub fn validate_all_positions(
    map: &MapDefinition,
    participants: &std::collections::BTreeMap<ParticipantId, EncounterParticipant>,
) -> Result<(), PlacementError> {
    for participant in participants.values() {
        let anchor = participant
            .position
            .ok_or(PlacementError::MissingPosition {
                participant: participant.id.clone(),
            })?;
        validate_placement(
            map,
            participants,
            &participant.id,
            anchor,
            participant.footprint,
        )?;
    }
    Ok(())
}

fn footprints_overlap(
    a_anchor: GridPosition,
    a_footprint: encounter_forge_domain::Footprint,
    b_anchor: GridPosition,
    b_footprint: encounter_forge_domain::Footprint,
) -> bool {
    let a_max_x = i64::from(a_anchor.x) + i64::from(a_footprint.width_cells);
    let a_max_y = i64::from(a_anchor.y) + i64::from(a_footprint.height_cells);
    let b_max_x = i64::from(b_anchor.x) + i64::from(b_footprint.width_cells);
    let b_max_y = i64::from(b_anchor.y) + i64::from(b_footprint.height_cells);
    i64::from(a_anchor.x) < b_max_x
        && i64::from(b_anchor.x) < a_max_x
        && i64::from(a_anchor.y) < b_max_y
        && i64::from(b_anchor.y) < a_max_y
}
