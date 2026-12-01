use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use encounter_forge_domain::{Footprint, GridPosition, MapDefinition, SizeCategory};

use crate::{CellOccupancy, Occupancy, SpatialError, footprint_cells};

/// Fixed neighbor generation order (N, NE, E, SE, S, SW, W, NW with y growing
/// southward). Combined with sequence tie-breaking it makes every equal-cost
/// path choice deterministic (spec §4.4).
pub const STEP_DIRECTIONS: [(i32, i32); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];

/// Footprint side limit for pathfinding vertices; larger creatures are not
/// supported by the P0 movement search.
pub const MAX_FOOTPRINT_CELLS_PER_SIDE: u32 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mover {
    pub footprint: Footprint,
    pub size: SizeCategory,
}

impl Mover {
    pub fn validate(self) -> Result<Self, SpatialError> {
        if self.footprint.width_cells == 0
            || self.footprint.height_cells == 0
            || self.footprint.width_cells > MAX_FOOTPRINT_CELLS_PER_SIDE
            || self.footprint.height_cells > MAX_FOOTPRINT_CELLS_PER_SIDE
        {
            return Err(SpatialError::Invalid(
                "mover footprint is outside the supported range",
            ));
        }
        Ok(self)
    }
}

// Search endpoints must be legal stopping positions. Occupancy excludes
// the mover itself; intermediate steps may still cross passable creatures.
fn endable_vertex(
    map: &MapDefinition,
    occupancy: &Occupancy,
    mover: &Mover,
    anchor: GridPosition,
) -> bool {
    if !map.grid.contains_footprint(
        anchor,
        mover.footprint.width_cells,
        mover.footprint.height_cells,
    ) {
        return false;
    }
    let cells = footprint_cells(anchor, mover.footprint);
    !cells.iter().any(|cell| map.is_blocked(*cell)) && occupancy.is_endable(&cells)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepBlock {
    NotAStep,
    OutOfBounds,
    BlockedCell,
    Wall,
    HostileCreature,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepOutcome {
    pub cost_ft: u32,
    pub difficult: bool,
}

/// Validates one unit step of a footprint between two anchors. Checks bounds,
/// blocking cells, wall edges, diagonal corner cutting (the swept footprint
/// may not clip a blocking obstacle) and hostile-creature pass-through
/// (spec §4.4). Difficult terrain adds one normal step to the cost and never
/// stacks with itself or with creature spaces.
pub fn validate_step(
    map: &MapDefinition,
    occupancy: &Occupancy,
    mover: &Mover,
    from: GridPosition,
    to: GridPosition,
) -> Result<StepOutcome, StepBlock> {
    // i64 deltas: command-supplied anchors are unbounded i32 values.
    let dx = i64::from(to.x) - i64::from(from.x);
    let dy = i64::from(to.y) - i64::from(from.y);
    if (dx == 0 && dy == 0) || dx.abs() > 1 || dy.abs() > 1 {
        return Err(StepBlock::NotAStep);
    }
    let (dx, dy) = (dx as i32, dy as i32);
    if map.grid.validate().is_err()
        || mover.validate().is_err()
        || !map.grid.contains_footprint(
            from,
            mover.footprint.width_cells,
            mover.footprint.height_cells,
        )
        || !map.grid.contains_footprint(
            to,
            mover.footprint.width_cells,
            mover.footprint.height_cells,
        )
    {
        return Err(StepBlock::OutOfBounds);
    }
    let source_cells = footprint_cells(from, mover.footprint);
    let target_cells = footprint_cells(to, mover.footprint);
    let shifted = |ox: i32, oy: i32| {
        footprint_cells(
            GridPosition {
                x: from.x + ox,
                y: from.y + oy,
            },
            mover.footprint,
        )
    };
    // Swept footprint: source, target and both orthogonal intermediate
    // positions. For orthogonal steps the intermediates coincide with the
    // source/target, so this is a no-op there.
    let mut swept = source_cells.clone();
    swept.extend(target_cells.iter().copied());
    swept.extend(shifted(dx, 0));
    swept.extend(shifted(0, dy));
    for cell in &swept {
        if !map.grid.contains(*cell) {
            return Err(StepBlock::OutOfBounds);
        }
        if map.is_blocked(*cell) {
            return Err(StepBlock::BlockedCell);
        }
    }
    for cell in &source_cells {
        let neighbor = |ox: i32, oy: i32| GridPosition {
            x: cell.x + ox,
            y: cell.y + oy,
        };
        let crossed: [(GridPosition, GridPosition); 4] = if dx != 0 && dy != 0 {
            // Both orthogonal passages around the corner must be clear;
            // otherwise the diagonal would cut through a wall corner.
            [
                (*cell, neighbor(dx, 0)),
                (neighbor(dx, 0), neighbor(dx, dy)),
                (*cell, neighbor(0, dy)),
                (neighbor(0, dy), neighbor(dx, dy)),
            ]
        } else {
            let edge = (*cell, neighbor(dx, dy));
            [edge, edge, edge, edge]
        };
        for (edge_from, edge_to) in crossed {
            if map.has_wall(edge_from, edge_to) {
                return Err(StepBlock::Wall);
            }
        }
    }
    if source_cells
        .iter()
        .any(|cell| occupancy.cell_occupancy(*cell, mover.size) == CellOccupancy::Blocked)
    {
        return Err(StepBlock::HostileCreature);
    }
    let mut difficult = false;
    for cell in target_cells.difference(&source_cells) {
        match occupancy.cell_occupancy(*cell, mover.size) {
            CellOccupancy::Blocked => return Err(StepBlock::HostileCreature),
            CellOccupancy::Difficult => difficult = true,
            CellOccupancy::Free => {}
        }
        if map.is_difficult(*cell) {
            difficult = true;
        }
    }
    let cost_ft = map.grid.cell_size_ft * if difficult { 2 } else { 1 };
    Ok(StepOutcome { cost_ft, difficult })
}

/// Dijkstra flood limited by a movement budget. Returns every anchor the
/// mover can legally END on, with the minimum cost; pass-through-only cells
/// are expanded but not listed (spec §4.4).
pub fn reachable_cells(
    map: &MapDefinition,
    occupancy: &Occupancy,
    mover: &Mover,
    start: GridPosition,
    budget_ft: u32,
) -> BTreeMap<GridPosition, u32> {
    if map.grid.validate().is_err()
        || mover.validate().is_err()
        || !endable_vertex(map, occupancy, mover, start)
    {
        return BTreeMap::new();
    }
    let mut best: BTreeMap<GridPosition, u32> = BTreeMap::new();
    let mut heap: BinaryHeap<Reverse<(u32, GridPosition)>> = BinaryHeap::new();
    best.insert(start, 0);
    heap.push(Reverse((0, start)));
    while let Some(Reverse((cost, anchor))) = heap.pop() {
        if best.get(&anchor).copied().unwrap_or(u32::MAX) < cost {
            continue;
        }
        for (dx, dy) in STEP_DIRECTIONS {
            let next = GridPosition {
                x: anchor.x + dx,
                y: anchor.y + dy,
            };
            let Ok(step) = validate_step(map, occupancy, mover, anchor, next) else {
                continue;
            };
            let next_cost = cost + step.cost_ft;
            if next_cost > budget_ft {
                continue;
            }
            if next_cost < best.get(&next).copied().unwrap_or(u32::MAX) {
                best.insert(next, next_cost);
                heap.push(Reverse((next_cost, next)));
            }
        }
    }
    best.retain(|anchor, _| occupancy.endable_anchor(*anchor, mover.footprint));
    best
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathResult {
    pub anchors: Vec<GridPosition>,
    pub total_ft: u32,
}

/// A* with the Chebyshev heuristic (admissible: the cheapest step costs one
/// cell). Equal-cost paths resolve deterministically by heuristic value and
/// generation order.
pub fn find_path(
    map: &MapDefinition,
    occupancy: &Occupancy,
    mover: &Mover,
    start: GridPosition,
    goal: GridPosition,
) -> Option<PathResult> {
    if map.grid.validate().is_err()
        || mover.validate().is_err()
        || !endable_vertex(map, occupancy, mover, start)
        || !endable_vertex(map, occupancy, mover, goal)
    {
        return None;
    }
    // With a validated 1000x1000 grid of 5-ft cells, even a simple path
    // visiting every anchor costs at most 10,000,000 ft. Neighbor indices,
    // cumulative costs and the heuristic therefore fit their integer types.
    let heuristic =
        |anchor: GridPosition| crate::cell_distance_ft(anchor, goal, map.grid.cell_size_ft);
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Node {
        estimate: u32,
        heuristic: u32,
        sequence: u64,
        anchor: GridPosition,
        cost: u32,
    }
    impl Ord for Node {
        fn cmp(&self, other: &Self) -> std::cmp::Ordering {
            other
                .estimate
                .cmp(&self.estimate)
                .then(other.heuristic.cmp(&self.heuristic))
                .then(other.sequence.cmp(&self.sequence))
        }
    }
    impl PartialOrd for Node {
        fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
            Some(self.cmp(other))
        }
    }
    let mut best: BTreeMap<GridPosition, u32> = BTreeMap::new();
    let mut came_from: BTreeMap<GridPosition, GridPosition> = BTreeMap::new();
    let mut heap: BinaryHeap<Node> = BinaryHeap::new();
    let mut sequence = 0_u64;
    best.insert(start, 0);
    heap.push(Node {
        estimate: heuristic(start),
        heuristic: heuristic(start),
        sequence,
        anchor: start,
        cost: 0,
    });
    while let Some(node) = heap.pop() {
        if node.anchor == goal {
            let mut anchors = vec![goal];
            let mut current = goal;
            while let Some(previous) = came_from.get(&current) {
                anchors.push(*previous);
                current = *previous;
            }
            anchors.reverse();
            return Some(PathResult {
                anchors,
                total_ft: node.cost,
            });
        }
        if best.get(&node.anchor).copied().unwrap_or(u32::MAX) < node.cost {
            continue;
        }
        for (dx, dy) in STEP_DIRECTIONS {
            let next = GridPosition {
                x: node.anchor.x + dx,
                y: node.anchor.y + dy,
            };
            let Ok(step) = validate_step(map, occupancy, mover, node.anchor, next) else {
                continue;
            };
            let next_cost = node.cost + step.cost_ft;
            if next_cost < best.get(&next).copied().unwrap_or(u32::MAX) {
                best.insert(next, next_cost);
                came_from.insert(next, node.anchor);
                sequence += 1;
                heap.push(Node {
                    estimate: next_cost + heuristic(next),
                    heuristic: heuristic(next),
                    sequence,
                    anchor: next,
                    cost: next_cost,
                });
            }
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathRejection {
    EmptyPath,
    StepNotAdjacent { index: usize },
    StepOutOfBounds { index: usize },
    StepBlocked { index: usize },
    StepWall { index: usize },
    StepHostileCreature { index: usize },
    StartOccupied,
    EndOccupied,
    ArithmeticOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidatedStep {
    pub from: GridPosition,
    pub to: GridPosition,
    pub cost_ft: u32,
    pub difficult: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedPath {
    pub steps: Vec<ValidatedStep>,
    pub total_ft: u32,
    pub destination: GridPosition,
}

/// Validates an explicit anchor-by-anchor path (the `Move` command payload).
/// Intermediate anchors may pass through allowed creature spaces; the final
/// anchor must be endable (spec §4.4).
pub fn validate_path(
    map: &MapDefinition,
    occupancy: &Occupancy,
    mover: &Mover,
    start: GridPosition,
    path: &[GridPosition],
) -> Result<ValidatedPath, PathRejection> {
    if path.is_empty() {
        return Err(PathRejection::EmptyPath);
    }
    if map.grid.validate().is_err()
        || mover.validate().is_err()
        || !map.grid.contains_footprint(
            start,
            mover.footprint.width_cells,
            mover.footprint.height_cells,
        )
    {
        return Err(PathRejection::StepOutOfBounds { index: 0 });
    }
    if !occupancy.endable_anchor(start, mover.footprint) {
        return Err(PathRejection::StartOccupied);
    }
    let mut steps = Vec::with_capacity(path.len());
    let mut total: u64 = 0;
    let mut previous = start;
    for (index, next) in path.iter().enumerate() {
        let step =
            validate_step(map, occupancy, mover, previous, *next).map_err(|block| match block {
                StepBlock::NotAStep => PathRejection::StepNotAdjacent { index },
                StepBlock::OutOfBounds => PathRejection::StepOutOfBounds { index },
                StepBlock::BlockedCell => PathRejection::StepBlocked { index },
                StepBlock::Wall => PathRejection::StepWall { index },
                StepBlock::HostileCreature => PathRejection::StepHostileCreature { index },
            })?;
        total += u64::from(step.cost_ft);
        steps.push(ValidatedStep {
            from: previous,
            to: *next,
            cost_ft: step.cost_ft,
            difficult: step.difficult,
        });
        previous = *next;
    }
    if !occupancy.endable_anchor(previous, mover.footprint) {
        return Err(PathRejection::EndOccupied);
    }
    let total_ft = u32::try_from(total).map_err(|_| PathRejection::ArithmeticOverflow)?;
    Ok(ValidatedPath {
        steps,
        total_ft,
        destination: previous,
    })
}
