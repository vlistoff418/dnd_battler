use std::collections::BTreeSet;

use encounter_forge_domain::{Footprint, GridPosition, MAX_MAP_CELLS_PER_SIDE, WorldPoint};

/// Chebyshev distance in cells: one diagonal step counts as one cell (the
/// default 2014 grid profile, spec §4.2).
pub fn chebyshev_cells(a: GridPosition, b: GridPosition) -> u32 {
    let dx = (i64::from(a.x) - i64::from(b.x)).unsigned_abs();
    let dy = (i64::from(a.y) - i64::from(b.y)).unsigned_abs();
    u32::try_from(dx.max(dy)).unwrap_or(u32::MAX)
}

/// Distance between two cells in feet under the default profile, saturating
/// at `u32::MAX` if the exact distance is not representable or the cell size is zero.
pub fn cell_distance_ft(a: GridPosition, b: GridPosition, cell_size_ft: u32) -> u32 {
    if cell_size_ft == 0 {
        return u32::MAX;
    }
    chebyshev_cells(a, b).saturating_mul(cell_size_ft)
}

/// Minimum distance between two rectangular footprints in feet: the gap
/// between the occupied cell intervals on each axis, then `5 * max(gap)`
/// (spec §4.2). Adjacent footprints are 5 ft apart. Invalid footprints and
/// distances exceeding the return type yield `u32::MAX`.
pub fn footprint_distance_ft(
    a_anchor: GridPosition,
    a_footprint: Footprint,
    b_anchor: GridPosition,
    b_footprint: Footprint,
    cell_size_ft: u32,
) -> u32 {
    if cell_size_ft == 0
        || !valid_footprint(a_anchor, a_footprint)
        || !valid_footprint(b_anchor, b_footprint)
    {
        return u32::MAX;
    }
    let gap_x = interval_gap(
        a_anchor.x,
        a_footprint.width_cells,
        b_anchor.x,
        b_footprint.width_cells,
    );
    let gap_y = interval_gap(
        a_anchor.y,
        a_footprint.height_cells,
        b_anchor.y,
        b_footprint.height_cells,
    );
    cell_size_ft.saturating_mul(gap_x.max(gap_y))
}

fn interval_gap(a_start: i32, a_len: u32, b_start: i32, b_len: u32) -> u32 {
    // Inclusive cell index ranges: adjacent cells (gap of one index step)
    // are 5 ft apart, overlapping footprints have gap zero.
    let a_last = i64::from(a_start) + i64::from(a_len) - 1;
    let b_last = i64::from(b_start) + i64::from(b_len) - 1;
    let gap = if i64::from(b_start) > a_last {
        i64::from(b_start) - a_last
    } else if i64::from(a_start) > b_last {
        i64::from(a_start) - b_last
    } else {
        0
    };
    u32::try_from(gap).unwrap_or(u32::MAX)
}

// General geometry also serves placement, which is not limited to the
// smaller pathfinding footprint cap. No footprint can exceed a legal map.
fn valid_footprint(anchor: GridPosition, footprint: Footprint) -> bool {
    footprint.validate().is_ok()
        && footprint.width_cells <= MAX_MAP_CELLS_PER_SIDE
        && footprint.height_cells <= MAX_MAP_CELLS_PER_SIDE
        && anchor
            .x
            .checked_add(footprint.width_cells as i32 - 1)
            .is_some()
        && anchor
            .y
            .checked_add(footprint.height_cells as i32 - 1)
            .is_some()
}

/// Every cell occupied by a rectangular footprint anchored at its top-left cell.
/// Invalid or unrepresentable footprints return an empty set.
pub fn footprint_cells(anchor: GridPosition, footprint: Footprint) -> BTreeSet<GridPosition> {
    let mut cells = BTreeSet::new();
    if !valid_footprint(anchor, footprint) {
        return cells;
    }
    for dy in 0..footprint.height_cells {
        for dx in 0..footprint.width_cells {
            cells.insert(GridPosition {
                x: anchor.x + dx as i32,
                y: anchor.y + dy as i32,
            });
        }
    }
    cells
}

/// Center of a footprint in milli-feet. Exact for any footprint size because
/// the cell size in milli-feet is even. Unrepresentable coordinates saturate;
/// map-aware callers must validate the footprint and grid first.
pub fn footprint_center(
    anchor: GridPosition,
    footprint: Footprint,
    cell_size_ft: u32,
) -> WorldPoint {
    let cell_mft = i128::from(cell_size_ft) * 1000;
    let center = |origin: i32, span: u32| {
        (i128::from(origin) * cell_mft + i128::from(span) * cell_mft / 2)
            .clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32
    };
    WorldPoint {
        x_mft: center(anchor.x, footprint.width_cells),
        y_mft: center(anchor.y, footprint.height_cells),
    }
}
