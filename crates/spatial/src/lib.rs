//! Headless grid geometry: distances, footprints, terrain, pathfinding,
//! areas and conservative cover rays (spec §4). No pixel coordinates, no UI,
//! no RNG and no I/O; every result is a pure function of the map data.
//!
//! P0 policies (spec §2.2, §4.4–4.6):
//! - default diagonal profile: one diagonal step costs the same as an
//!   orthogonal step (Basic Rules 2014 grid variant);
//! - area inclusion uses the explicit `center_in_area` cell policy;
//! - cone and line directions are quantized to eight compass directions;
//! - cover geometry only reports ray obstructions; ambiguous data yields
//!   `Unknown` upstream instead of a fabricated exact answer.

mod area;
mod cover;
mod distance;
mod error;
mod occupancy;
mod path;

pub use area::{AreaShape, Direction8, cells_in_area, footprints_in_area};
pub use cover::{RayObstruction, ray_obstruction};
pub use distance::{
    cell_distance_ft, chebyshev_cells, footprint_cells, footprint_center, footprint_distance_ft,
};
pub use error::SpatialError;
pub use occupancy::{CellOccupancy, Occupancy, Occupant, OccupantRelation, size_difference};
pub use path::{
    MAX_FOOTPRINT_CELLS_PER_SIDE, Mover, PathRejection, PathResult, STEP_DIRECTIONS, StepBlock,
    StepOutcome, ValidatedPath, ValidatedStep, find_path, reachable_cells, validate_path,
    validate_step,
};
