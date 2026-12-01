use std::collections::BTreeSet;

use encounter_forge_domain::{Footprint, GridPosition, SizeCategory};

use crate::footprint_cells;

/// How another creature relates to the mover for pass-through purposes
/// (spec §4.4). The caller computes the relation; P0 treats different
/// factions as hostile until a faction-relation matrix is modeled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OccupantRelation {
    NonHostile,
    Hostile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occupant {
    pub cells: BTreeSet<GridPosition>,
    pub size: SizeCategory,
    pub relation: OccupantRelation,
}

impl Occupant {
    pub fn from_footprint(
        anchor: GridPosition,
        footprint: Footprint,
        size: SizeCategory,
        relation: OccupantRelation,
    ) -> Self {
        Self {
            cells: footprint_cells(anchor, footprint),
            size,
            relation,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellOccupancy {
    Free,
    /// Another creature's space counts as difficult terrain (spec §4.4).
    Difficult,
    /// A hostile creature the mover may not pass through.
    Blocked,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Occupancy {
    pub occupants: Vec<Occupant>,
}

impl Occupancy {
    pub fn new(occupants: Vec<Occupant>) -> Self {
        Self { occupants }
    }

    pub fn cell_occupancy(&self, cell: GridPosition, mover_size: SizeCategory) -> CellOccupancy {
        let mut difficult = false;
        for occupant in &self.occupants {
            if !occupant.cells.contains(&cell) {
                continue;
            }
            match occupant.relation {
                OccupantRelation::NonHostile => difficult = true,
                OccupantRelation::Hostile => {
                    if size_difference(mover_size, occupant.size) >= 2 {
                        difficult = true;
                    } else {
                        return CellOccupancy::Blocked;
                    }
                }
            }
        }
        if difficult {
            CellOccupancy::Difficult
        } else {
            CellOccupancy::Free
        }
    }

    /// A creature may not voluntarily end its movement in an occupied space.
    pub fn is_endable(&self, cells: &BTreeSet<GridPosition>) -> bool {
        !cells.is_empty()
            && !self
                .occupants
                .iter()
                .any(|occupant| occupant.cells.iter().any(|cell| cells.contains(cell)))
    }

    pub fn endable_anchor(&self, anchor: GridPosition, footprint: Footprint) -> bool {
        self.is_endable(&footprint_cells(anchor, footprint))
    }
}

/// Number of size categories between two creatures (Tiny=0 … Gargantuan=5).
pub fn size_difference(a: SizeCategory, b: SizeCategory) -> u32 {
    (a as u32).abs_diff(b as u32)
}
