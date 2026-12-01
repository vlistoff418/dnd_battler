use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{DefinitionRevision, DomainError, GridPosition, LocalizedText, MapId};

/// P0 fixes the game grid at 5 ft per cell (spec §2.2); only the pixel size
/// of a cell may vary. Other cell sizes are rejected as unsupported.
pub const GRID_CELL_SIZE_FT_5E: u32 = 5;
/// Technical bound for map dimensions; benchmark scenes use 100x100 (§15.1).
pub const MAX_MAP_CELLS_PER_SIDE: u32 = 1000;
/// Texture limit used by the S0 renderer; larger images are downscaled on import.
pub const MAX_MAP_ASSET_PIXELS: u32 = 16384;

const MILLI_FEET_PER_FOOT: i32 = 1000;

/// Fixed-point world coordinate in thousandths of a foot. Used for walls,
/// areas and rays; combat logic never uses screen pixels (spec §4.2).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS,
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "WorldPoint.ts")]
pub struct WorldPoint {
    pub x_mft: i32,
    pub y_mft: i32,
}

impl WorldPoint {
    pub const fn new(x_mft: i32, y_mft: i32) -> Self {
        Self { x_mft, y_mft }
    }

    pub fn from_cell_center(cell: GridPosition, cell_size_ft: u32) -> Self {
        let cell_mft = i128::from(cell_size_ft) * i128::from(MILLI_FEET_PER_FOOT);
        let half = cell_mft / 2;
        Self {
            x_mft: clamp_i128_to_i32(i128::from(cell.x) * cell_mft + half),
            y_mft: clamp_i128_to_i32(i128::from(cell.y) * cell_mft + half),
        }
    }

    /// The grid cell containing this point (floor division). Zero cell size
    /// has no containing cell and returns an out-of-map sentinel.
    pub fn cell(self, cell_size_ft: u32) -> GridPosition {
        if cell_size_ft == 0 {
            return GridPosition {
                x: i32::MIN,
                y: i32::MIN,
            };
        }
        let cell_mft = i64::from(cell_size_ft) * i64::from(MILLI_FEET_PER_FOOT);
        GridPosition {
            x: clamp_i64_to_i32(i64::from(self.x_mft).div_euclid(cell_mft)),
            y: clamp_i64_to_i32(i64::from(self.y_mft).div_euclid(cell_mft)),
        }
    }
}

fn clamp_i128_to_i32(value: i128) -> i32 {
    value.clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32
}

fn clamp_i64_to_i32(value: i64) -> i32 {
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// An undirected wall between two orthogonally adjacent cells. Endpoints are
/// normalized so `a < b` in cell ordering; construct via [`GridEdge::between`].
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS,
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "GridEdge.ts")]
pub struct GridEdge {
    pub a: GridPosition,
    pub b: GridPosition,
}

impl GridEdge {
    pub fn between(first: GridPosition, second: GridPosition) -> Result<Self, DomainError> {
        let manhattan =
            u64::from(first.x.abs_diff(second.x)) + u64::from(first.y.abs_diff(second.y));
        if manhattan != 1 {
            return Err(DomainError::InvalidDefinition(
                "a wall edge must connect orthogonally adjacent cells",
            ));
        }
        let (a, b) = if first <= second {
            (first, second)
        } else {
            (second, first)
        };
        Ok(Self { a, b })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "MapGrid.ts")]
pub struct MapGrid {
    pub cell_size_ft: u32,
    pub width_cells: u32,
    pub height_cells: u32,
}

impl MapGrid {
    pub fn validate(self) -> Result<Self, DomainError> {
        if self.cell_size_ft != GRID_CELL_SIZE_FT_5E {
            return Err(DomainError::InvalidDefinition(
                "P0 supports only 5 ft grid cells",
            ));
        }
        if self.width_cells == 0
            || self.height_cells == 0
            || self.width_cells > MAX_MAP_CELLS_PER_SIDE
            || self.height_cells > MAX_MAP_CELLS_PER_SIDE
        {
            return Err(DomainError::InvalidDefinition(
                "map dimensions must be between 1 and 1000 cells per side",
            ));
        }
        Ok(self)
    }

    pub fn contains(self, cell: GridPosition) -> bool {
        cell.x >= 0
            && cell.y >= 0
            && (cell.x as u32) < self.width_cells
            && (cell.y as u32) < self.height_cells
    }

    pub fn contains_footprint(self, anchor: GridPosition, width: u32, height: u32) -> bool {
        if width == 0 || height == 0 || anchor.x < 0 || anchor.y < 0 {
            return false;
        }
        let max_x = i64::from(anchor.x) + i64::from(width) - 1;
        let max_y = i64::from(anchor.y) + i64::from(height) - 1;
        max_x < i64::from(self.width_cells) && max_y < i64::from(self.height_cells)
    }

    pub fn cell_size_mft(self) -> i64 {
        i64::from(self.cell_size_ft) * i64::from(MILLI_FEET_PER_FOOT)
    }
}

/// Display calibration for an imported background image. Purely presentational:
/// combat geometry never depends on pixels (spec §4.1–4.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "GridCalibration.ts")]
pub struct GridCalibration {
    pub cell_size_px: u32,
    pub offset_x_px: i32,
    pub offset_y_px: i32,
}

impl GridCalibration {
    /// Alternative calibration: pick two points on the image and declare the
    /// real distance between them; the cell pixel size follows from the fixed
    /// game cell size. Rounds to the nearest pixel (half away from zero).
    pub fn cell_size_from_two_points(
        first: (i32, i32),
        second: (i32, i32),
        distance_ft: u32,
        cell_size_ft: u32,
    ) -> Result<u32, DomainError> {
        if distance_ft == 0 || cell_size_ft == 0 {
            return Err(DomainError::InvalidDefinition(
                "calibration distance must be positive",
            ));
        }
        let dx = f64::from(second.0) - f64::from(first.0);
        let dy = f64::from(second.1) - f64::from(first.1);
        let pixel_distance = dx.hypot(dy);
        if pixel_distance <= f64::EPSILON {
            return Err(DomainError::InvalidDefinition(
                "calibration points must be distinct",
            ));
        }
        let cell_px = (pixel_distance * f64::from(cell_size_ft) / f64::from(distance_ft)).round();
        if !(1.0..=f64::from(MAX_MAP_ASSET_PIXELS)).contains(&cell_px) {
            return Err(DomainError::InvalidDefinition(
                "calibrated cell size is outside the supported pixel range",
            ));
        }
        Ok(cell_px as u32)
    }

    pub fn validate(self) -> Result<Self, DomainError> {
        if self.cell_size_px == 0 || self.cell_size_px > MAX_MAP_ASSET_PIXELS {
            return Err(DomainError::InvalidDefinition(
                "calibration cell size is outside the supported pixel range",
            ));
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "MapAssetRef.ts")]
pub struct MapAssetRef {
    pub content_hash: String,
    pub width_px: u32,
    pub height_px: u32,
}

impl MapAssetRef {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.content_hash.is_empty() || self.content_hash.chars().count() > 128 {
            return Err(DomainError::InvalidDefinition(
                "map asset hash must contain 1 to 128 characters",
            ));
        }
        if self.width_px == 0
            || self.height_px == 0
            || self.width_px > MAX_MAP_ASSET_PIXELS
            || self.height_px > MAX_MAP_ASSET_PIXELS
        {
            return Err(DomainError::InvalidDefinition(
                "map asset dimensions are outside the supported range",
            ));
        }
        Ok(())
    }
}

/// Scene map: grid, optional background asset with calibration, and the
/// terrain/wall layers stored independently of any image (spec §4.1–4.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "MapDefinition.ts")]
pub struct MapDefinition {
    pub id: MapId,
    pub revision: DefinitionRevision,
    pub name: LocalizedText,
    pub grid: MapGrid,
    pub asset: Option<MapAssetRef>,
    pub calibration: Option<GridCalibration>,
    pub difficult_cells: BTreeSet<GridPosition>,
    pub blocked_cells: BTreeSet<GridPosition>,
    pub blocked_edges: BTreeSet<GridEdge>,
}

impl MapDefinition {
    pub fn validate(&self) -> Result<(), DomainError> {
        self.grid.validate()?;
        if let Some(asset) = &self.asset {
            asset.validate()?;
        }
        if let Some(calibration) = self.calibration {
            calibration.validate()?;
        }
        if self
            .difficult_cells
            .iter()
            .chain(self.blocked_cells.iter())
            .any(|cell| !self.grid.contains(*cell))
        {
            return Err(DomainError::InvalidDefinition(
                "terrain cells must lie inside the map",
            ));
        }
        if self
            .difficult_cells
            .intersection(&self.blocked_cells)
            .next()
            .is_some()
        {
            return Err(DomainError::InvalidDefinition(
                "a cell cannot be both difficult and blocking",
            ));
        }
        if self
            .blocked_edges
            .iter()
            .any(|edge| !self.grid.contains(edge.a) || !self.grid.contains(edge.b))
        {
            return Err(DomainError::InvalidDefinition(
                "wall edges must lie inside the map",
            ));
        }
        Ok(())
    }

    pub fn is_difficult(&self, cell: GridPosition) -> bool {
        self.difficult_cells.contains(&cell)
    }

    pub fn is_blocked(&self, cell: GridPosition) -> bool {
        self.blocked_cells.contains(&cell)
    }

    pub fn has_wall(&self, from: GridPosition, to: GridPosition) -> bool {
        GridEdge::between(from, to)
            .map(|edge| self.blocked_edges.contains(&edge))
            .unwrap_or(false)
    }
}

/// Cover degrees from the 2014 rules (half / three-quarters / full). P0 never
/// derives a degree automatically; the geometric helper only reports ray
/// obstructions, and degrees are assigned by the operator (spec §4.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export_to = "CoverDegree.ts")]
pub enum CoverDegree {
    Half,
    ThreeQuarters,
    Full,
}
