use std::cmp::Ordering;

use encounter_forge_domain::{GridEdge, GridPosition, MapDefinition, WorldPoint};

/// First obstruction found along a ray, used for the P0 line-of-sight warning
/// and the conservative cover helper (spec §4.5). Finding nothing means only
/// "no geometric obstruction detected", never a guaranteed line of sight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RayObstruction {
    /// Invalid grid or endpoints: the ray cannot establish a clear passage.
    InvalidInput,
    BlockedCell {
        cell: GridPosition,
    },
    Wall {
        edge: GridEdge,
    },
}

/// Walks the grid cells a segment passes through (exact integer DDA in
/// milli-feet). The start and end cells themselves are not obstructions, but
/// every crossed wall edge and every intermediate blocked cell is. When the
/// ray passes exactly through a grid vertex the behavior is conservative:
/// both orthogonal passages must be clear, mirroring the movement
/// corner-cutting rule.
pub fn ray_obstruction(
    map: &MapDefinition,
    from: WorldPoint,
    to: WorldPoint,
) -> Option<RayObstruction> {
    if map.grid.validate().is_err() {
        return Some(RayObstruction::InvalidInput);
    }
    let cell_size_ft = map.grid.cell_size_ft;
    let cell_mft = i64::from(cell_size_ft) * 1000;
    let (x0, y0) = (i64::from(from.x_mft), i64::from(from.y_mft));
    let (x1, y1) = (i64::from(to.x_mft), i64::from(to.y_mft));
    let start_cell = from.cell(cell_size_ft);
    let end_cell = to.cell(cell_size_ft);
    if !map.grid.contains(start_cell) || !map.grid.contains(end_cell) {
        return Some(RayObstruction::InvalidInput);
    }
    if (x0, y0) == (x1, y1) {
        return None;
    }
    let (dx, dy) = (x1 - x0, y1 - y0);
    let step_x = dx.signum();
    let step_y = dy.signum();

    // Crossing parameters as exact rationals (numerator, denominator > 0).
    let mut t_x = (step_x != 0).then(|| {
        let numerator = if step_x > 0 {
            (i64::from(start_cell.x) + 1) * cell_mft - x0
        } else {
            x0 - i64::from(start_cell.x) * cell_mft
        };
        (i128::from(numerator), i128::from(dx.abs()))
    });
    let mut t_y = (step_y != 0).then(|| {
        let numerator = if step_y > 0 {
            (i64::from(start_cell.y) + 1) * cell_mft - y0
        } else {
            y0 - i64::from(start_cell.y) * cell_mft
        };
        (i128::from(numerator), i128::from(dy.abs()))
    });

    let blocked_cell = |cell: GridPosition| {
        (cell != start_cell && cell != end_cell && map.is_blocked(cell))
            .then_some(RayObstruction::BlockedCell { cell })
    };
    let wall = |a: GridPosition, b: GridPosition| {
        GridEdge::between(a, b)
            .ok()
            .filter(|edge| map.blocked_edges.contains(edge))
            .map(|edge| RayObstruction::Wall { edge })
    };

    let mut cell = start_cell;
    loop {
        if cell == end_cell {
            return None;
        }
        // An endpoint exactly on a grid boundary belongs to its floor cell.
        // Do not cross another edge on an axis that has already reached it.
        if cell.x == end_cell.x {
            t_x = None;
        }
        if cell.y == end_cell.y {
            t_y = None;
        }
        let ordering = match (t_x, t_y) {
            (None, None) => return None,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some((num_x, den_x)), Some((num_y, den_y))) => (num_x * den_y).cmp(&(num_y * den_x)),
        };
        match ordering {
            Ordering::Less => {
                let next = GridPosition {
                    x: cell.x + step_x as i32,
                    y: cell.y,
                };
                if let Some(hit) = wall(cell, next) {
                    return Some(hit);
                }
                cell = next;
                t_x = t_x.map(|(num, den)| (num + i128::from(cell_mft), den));
                if let Some(hit) = blocked_cell(cell) {
                    return Some(hit);
                }
            }
            Ordering::Greater => {
                let next = GridPosition {
                    x: cell.x,
                    y: cell.y + step_y as i32,
                };
                if let Some(hit) = wall(cell, next) {
                    return Some(hit);
                }
                cell = next;
                t_y = t_y.map(|(num, den)| (num + i128::from(cell_mft), den));
                if let Some(hit) = blocked_cell(cell) {
                    return Some(hit);
                }
            }
            Ordering::Equal => {
                // Grid vertex: both orthogonal passages must be clear.
                let side_x = GridPosition {
                    x: cell.x + step_x as i32,
                    y: cell.y,
                };
                let side_y = GridPosition {
                    x: cell.x,
                    y: cell.y + step_y as i32,
                };
                let diagonal = GridPosition {
                    x: cell.x + step_x as i32,
                    y: cell.y + step_y as i32,
                };
                if let Some(hit) = blocked_cell(side_x) {
                    return Some(hit);
                }
                if let Some(hit) = blocked_cell(side_y) {
                    return Some(hit);
                }
                for (a, b) in [
                    (cell, side_x),
                    (side_x, diagonal),
                    (cell, side_y),
                    (side_y, diagonal),
                ] {
                    if let Some(hit) = wall(a, b) {
                        return Some(hit);
                    }
                }
                cell = diagonal;
                t_x = t_x.map(|(num, den)| (num + i128::from(cell_mft), den));
                t_y = t_y.map(|(num, den)| (num + i128::from(cell_mft), den));
                if let Some(hit) = blocked_cell(cell) {
                    return Some(hit);
                }
            }
        }
    }
}
