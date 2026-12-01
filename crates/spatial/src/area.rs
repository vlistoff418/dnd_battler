use std::collections::BTreeSet;

use encounter_forge_domain::{
    Footprint, GRID_CELL_SIZE_FT_5E, GridPosition, MAX_MAP_CELLS_PER_SIDE, MapGrid, ParticipantId,
    WorldPoint,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{SpatialError, footprint_cells};

/// Area dimensions are capped far above any legal map extent so that the
/// integer geometry below can never overflow.
pub const MAX_AREA_DIMENSION_FT: u32 = 100_000;

/// Eight quantized compass directions (y grows southward). Arbitrary angles
/// are a P1 concern; quantization is the documented P0 policy (spec §13.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Direction8 {
    N,
    Ne,
    E,
    Se,
    S,
    Sw,
    W,
    Nw,
}

impl Direction8 {
    pub fn vector(self) -> (i64, i64) {
        match self {
            Self::N => (0, -1),
            Self::Ne => (1, -1),
            Self::E => (1, 0),
            Self::Se => (1, 1),
            Self::S => (0, 1),
            Self::Sw => (-1, 1),
            Self::W => (-1, 0),
            Self::Nw => (-1, -1),
        }
    }
}

/// P0 area primitives on the 2D slice (spec §4.6). A cell belongs to an area
/// when its center point is inside the shape (`center_in_area` policy).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum AreaShape {
    /// Sphere (and the 2D slice of a cylinder): every cell center within the radius.
    Sphere { origin: WorldPoint, radius_ft: u32 },
    /// 2014 cone: width at any distance equals that distance from the origin.
    Cone {
        origin: WorldPoint,
        direction: Direction8,
        length_ft: u32,
    },
    /// Axis-aligned cube around its center point.
    Cube { center: WorldPoint, side_ft: u32 },
    /// Rectangle of `width_ft` centered on the ray from the origin.
    Line {
        origin: WorldPoint,
        direction: Direction8,
        length_ft: u32,
        width_ft: u32,
    },
    /// Axis-aligned rectangle from its minimum corner.
    Rectangle {
        min: WorldPoint,
        width_ft: u32,
        height_ft: u32,
    },
    /// Explicit cell set for user-defined effects.
    Cells { cells: BTreeSet<GridPosition> },
}

impl AreaShape {
    pub fn validate(&self) -> Result<(), SpatialError> {
        let positive = |value: u32, name: &'static str| {
            if value == 0 || value > MAX_AREA_DIMENSION_FT {
                Err(SpatialError::Invalid(name))
            } else {
                Ok(())
            }
        };
        match self {
            Self::Sphere { radius_ft, .. } => positive(*radius_ft, "sphere radius"),
            Self::Cone { length_ft, .. } => positive(*length_ft, "cone length"),
            Self::Cube { side_ft, .. } => positive(*side_ft, "cube side"),
            Self::Line {
                length_ft,
                width_ft,
                ..
            } => {
                positive(*length_ft, "line length")?;
                positive(*width_ft, "line width")
            }
            Self::Rectangle {
                width_ft,
                height_ft,
                ..
            } => {
                positive(*width_ft, "rectangle width")?;
                positive(*height_ft, "rectangle height")
            }
            Self::Cells { cells } => {
                if cells.is_empty() {
                    return Err(SpatialError::Invalid("custom area has no cells"));
                }
                Ok(())
            }
        }
    }

    /// Center-in-area test for one world point. All math is exact integer
    /// arithmetic in milli-feet (i128 where products can exceed i64).
    pub fn contains(&self, point: WorldPoint, cell_size_ft: u32) -> bool {
        if cell_size_ft != GRID_CELL_SIZE_FT_5E || self.validate().is_err() {
            return false;
        }
        match self {
            Self::Sphere { origin, radius_ft } => {
                let dx = i128::from(point.x_mft) - i128::from(origin.x_mft);
                let dy = i128::from(point.y_mft) - i128::from(origin.y_mft);
                let radius = i128::from(*radius_ft) * 1000;
                dx * dx + dy * dy <= radius * radius
            }
            Self::Cube { center, side_ft } => {
                let half = i128::from(*side_ft) * 500;
                let dx = (i128::from(point.x_mft) - i128::from(center.x_mft)).abs();
                let dy = (i128::from(point.y_mft) - i128::from(center.y_mft)).abs();
                dx <= half && dy <= half
            }
            Self::Rectangle {
                min,
                width_ft,
                height_ft,
            } => {
                let x = i128::from(point.x_mft);
                let y = i128::from(point.y_mft);
                let min_x = i128::from(min.x_mft);
                let min_y = i128::from(min.y_mft);
                x >= min_x
                    && y >= min_y
                    && x <= min_x + i128::from(*width_ft) * 1000
                    && y <= min_y + i128::from(*height_ft) * 1000
            }
            Self::Cone {
                origin,
                direction,
                length_ft,
            } => {
                let (dx, dy) = direction.vector();
                let rel_x = i128::from(point.x_mft) - i128::from(origin.x_mft);
                let rel_y = i128::from(point.y_mft) - i128::from(origin.y_mft);
                let dot = rel_x * i128::from(dx) + rel_y * i128::from(dy);
                if dot < 0 {
                    return false;
                }
                let dir_len_sq = i128::from(dx * dx + dy * dy);
                let length = i128::from(*length_ft) * 1000;
                if dot * dot > length * length * dir_len_sq {
                    return false;
                }
                // perp <= projection / 2  <=>  2 * |cross| <= dot (dot >= 0)
                let cross = (rel_x * i128::from(dy) - rel_y * i128::from(dx)).abs();
                2 * cross <= dot
            }
            Self::Line {
                origin,
                direction,
                length_ft,
                width_ft,
            } => {
                let (dx, dy) = direction.vector();
                let rel_x = i128::from(point.x_mft) - i128::from(origin.x_mft);
                let rel_y = i128::from(point.y_mft) - i128::from(origin.y_mft);
                let dot = rel_x * i128::from(dx) + rel_y * i128::from(dy);
                if dot < 0 {
                    return false;
                }
                let dir_len_sq = i128::from(dx * dx + dy * dy);
                let length = i128::from(*length_ft) * 1000;
                if dot * dot > length * length * dir_len_sq {
                    return false;
                }
                // perp <= width / 2  <=>  (2 * cross)^2 <= width^2 * |dir|^2
                let cross = (rel_x * i128::from(dy) - rel_y * i128::from(dx)).abs();
                let width = i128::from(*width_ft) * 1000;
                (2 * cross) * (2 * cross) <= width * width * dir_len_sq
            }
            Self::Cells { cells } => cells.contains(&point.cell(cell_size_ft)),
        }
    }

    fn bounding_box_mft(&self) -> Option<(WorldPoint, WorldPoint)> {
        let spread = |center: WorldPoint, radius_mft: i64| {
            let clamp = |value: i64| value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
            (
                WorldPoint {
                    x_mft: clamp(i64::from(center.x_mft) - radius_mft),
                    y_mft: clamp(i64::from(center.y_mft) - radius_mft),
                },
                WorldPoint {
                    x_mft: clamp(i64::from(center.x_mft) + radius_mft),
                    y_mft: clamp(i64::from(center.y_mft) + radius_mft),
                },
            )
        };
        match self {
            Self::Sphere { origin, radius_ft } => {
                Some(spread(*origin, i64::from(*radius_ft) * 1000))
            }
            Self::Cone {
                origin, length_ft, ..
            }
            | Self::Line {
                origin, length_ft, ..
            } => Some(spread(*origin, i64::from(*length_ft) * 1000 + 2_500)),
            Self::Cube { center, side_ft } => Some(spread(*center, i64::from(*side_ft) * 500)),
            Self::Rectangle {
                min,
                width_ft,
                height_ft,
            } => Some((
                *min,
                WorldPoint {
                    x_mft: min
                        .x_mft
                        .saturating_add((*width_ft as i32).saturating_mul(1000)),
                    y_mft: min
                        .y_mft
                        .saturating_add((*height_ft as i32).saturating_mul(1000)),
                },
            )),
            Self::Cells { .. } => None,
        }
    }
}

/// Cells whose center lies inside the shape, restricted to the map
/// (spec §4.6 center-in-area policy).
pub fn cells_in_area(shape: &AreaShape, grid: &MapGrid) -> BTreeSet<GridPosition> {
    if grid.validate().is_err() || shape.validate().is_err() {
        return BTreeSet::new();
    }
    let cell_size_ft = grid.cell_size_ft;
    if let AreaShape::Cells { cells } = shape {
        return cells
            .iter()
            .copied()
            .filter(|cell| grid.contains(*cell))
            .collect();
    }
    let Some((min, max)) = shape.bounding_box_mft() else {
        return BTreeSet::new();
    };
    let min_cell = min.cell(cell_size_ft);
    let max_cell = max.cell(cell_size_ft);
    let clamp = |value: i32, limit: u32| value.clamp(0, limit.saturating_sub(1) as i32);
    let (x0, x1) = (
        clamp(min_cell.x, grid.width_cells),
        clamp(max_cell.x, grid.width_cells),
    );
    let (y0, y1) = (
        clamp(min_cell.y, grid.height_cells),
        clamp(max_cell.y, grid.height_cells),
    );
    let mut result = BTreeSet::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            let cell = GridPosition { x, y };
            if shape.contains(
                WorldPoint::from_cell_center(cell, cell_size_ft),
                cell_size_ft,
            ) {
                result.insert(cell);
            }
        }
    }
    result
}

/// Participants whose footprint has at least one cell center inside the
/// shape. Each participant is reported once even when a large footprint
/// overlaps several area cells (spec §9.4 deduplication).
pub fn footprints_in_area(
    shape: &AreaShape,
    cell_size_ft: u32,
    participants: impl IntoIterator<Item = (ParticipantId, GridPosition, Footprint)>,
) -> BTreeSet<ParticipantId> {
    let mut result = BTreeSet::new();
    if cell_size_ft != GRID_CELL_SIZE_FT_5E || shape.validate().is_err() {
        return result;
    }
    // There is no scene map parameter here, but participant anchors must
    // fit within the largest supported P0 grid before world conversion.
    let bounds = MapGrid {
        cell_size_ft,
        width_cells: MAX_MAP_CELLS_PER_SIDE,
        height_cells: MAX_MAP_CELLS_PER_SIDE,
    };
    for (id, anchor, footprint) in participants {
        if !bounds.contains_footprint(anchor, footprint.width_cells, footprint.height_cells) {
            continue;
        }
        let hit = footprint_cells(anchor, footprint).iter().any(|cell| {
            shape.contains(
                WorldPoint::from_cell_center(*cell, cell_size_ft),
                cell_size_ft,
            )
        });
        if hit {
            result.insert(id);
        }
    }
    result
}
