use std::collections::BTreeSet;

use encounter_forge_domain::{
    Footprint, GRID_CELL_SIZE_FT_5E, GridCalibration, GridEdge, GridPosition, LocalizedText,
    MapDefinition, MapGrid, ParticipantId, SizeCategory,
};
use encounter_forge_spatial::*;

fn pos(x: i32, y: i32) -> GridPosition {
    GridPosition { x, y }
}

fn cells(list: &[(i32, i32)]) -> BTreeSet<GridPosition> {
    list.iter().map(|(x, y)| pos(*x, *y)).collect()
}

fn map(width: u32, height: u32) -> MapDefinition {
    MapDefinition {
        id: encounter_forge_domain::MapId::new("test-map").expect("map ID"),
        revision: encounter_forge_domain::DefinitionRevision::ONE,
        name: LocalizedText::bilingual("Test", "Тест"),
        grid: MapGrid {
            cell_size_ft: GRID_CELL_SIZE_FT_5E,
            width_cells: width,
            height_cells: height,
        },
        asset: None,
        calibration: None,
        difficult_cells: BTreeSet::new(),
        blocked_cells: BTreeSet::new(),
        blocked_edges: BTreeSet::new(),
    }
}

fn edge(a: (i32, i32), b: (i32, i32)) -> GridEdge {
    GridEdge::between(pos(a.0, a.1), pos(b.0, b.1)).expect("adjacent cells")
}

fn mover(width: u32, height: u32, size: SizeCategory) -> Mover {
    Mover {
        footprint: Footprint {
            width_cells: width,
            height_cells: height,
        },
        size,
    }
}

fn occupant(
    anchor: (i32, i32),
    width: u32,
    height: u32,
    size: SizeCategory,
    relation: OccupantRelation,
) -> Occupant {
    Occupant::from_footprint(
        pos(anchor.0, anchor.1),
        Footprint {
            width_cells: width,
            height_cells: height,
        },
        size,
        relation,
    )
}

#[test]
fn chebyshev_and_footprint_distances_follow_the_default_profile() {
    assert_eq!(chebyshev_cells(pos(0, 0), pos(3, 4)), 4);
    assert_eq!(cell_distance_ft(pos(0, 0), pos(3, 4), 5), 20);
    assert_eq!(cell_distance_ft(pos(0, 0), pos(1, 1), 5), 5);
    assert_eq!(cell_distance_ft(pos(2, 2), pos(2, 2), 5), 0);

    let two_by_two = Footprint {
        width_cells: 2,
        height_cells: 2,
    };
    let one = Footprint {
        width_cells: 1,
        height_cells: 1,
    };
    // Adjacent footprints are 5 ft apart, even diagonally.
    assert_eq!(
        footprint_distance_ft(pos(0, 0), two_by_two, pos(2, 0), one, 5),
        5
    );
    assert_eq!(
        footprint_distance_ft(pos(0, 0), two_by_two, pos(3, 3), one, 5),
        10
    );
    assert_eq!(
        footprint_distance_ft(pos(0, 0), two_by_two, pos(1, 1), one, 5),
        0
    );

    assert_eq!(
        footprint_center(pos(0, 0), two_by_two, 5),
        encounter_forge_domain::WorldPoint::new(5000, 5000)
    );
    assert_eq!(
        footprint_center(pos(0, 0), one, 5),
        encounter_forge_domain::WorldPoint::new(2500, 2500)
    );
}

#[test]
fn difficult_terrain_adds_one_step_and_never_stacks() {
    let mut test_map = map(6, 6);
    test_map.difficult_cells = cells(&[(1, 0), (2, 0)]);
    let empty = Occupancy::default();
    let walker = mover(1, 1, SizeCategory::Medium);

    let difficult = validate_step(&test_map, &empty, &walker, pos(0, 0), pos(1, 0))
        .expect("difficult step is legal");
    assert_eq!(difficult.cost_ft, 10);
    assert!(difficult.difficult);

    let leaving = validate_step(&test_map, &empty, &walker, pos(1, 0), pos(2, 0))
        .expect("leaving difficult terrain");
    assert_eq!(leaving.cost_ft, 10, "entered cell is difficult");

    let clear =
        validate_step(&test_map, &empty, &walker, pos(2, 0), pos(3, 0)).expect("clear step");
    assert_eq!(clear.cost_ft, 5);

    // Difficult terrain plus a creature space still costs one extra step.
    let ally = Occupancy::new(vec![occupant(
        (1, 0),
        1,
        1,
        SizeCategory::Medium,
        OccupantRelation::NonHostile,
    )]);
    let both = validate_step(&test_map, &ally, &walker, pos(0, 0), pos(1, 0))
        .expect("pass through an ally");
    assert_eq!(both.cost_ft, 10, "difficult sources do not multiply");
}

#[test]
fn walls_blocked_cells_and_corner_cutting_block_steps() {
    let walker = mover(1, 1, SizeCategory::Medium);
    let empty = Occupancy::default();

    let mut walled = map(6, 6);
    walled.blocked_edges.insert(edge((0, 0), (1, 0)));
    assert_eq!(
        validate_step(&walled, &empty, &walker, pos(0, 0), pos(1, 0)),
        Err(StepBlock::Wall)
    );
    // The wall also forbids the diagonal that would cut its corner.
    assert_eq!(
        validate_step(&walled, &empty, &walker, pos(0, 0), pos(1, 1)),
        Err(StepBlock::Wall)
    );
    assert!(validate_step(&walled, &empty, &walker, pos(0, 0), pos(0, 1)).is_ok());

    let mut blocked = map(6, 6);
    blocked.blocked_cells.insert(pos(1, 0));
    assert_eq!(
        validate_step(&blocked, &empty, &walker, pos(0, 0), pos(1, 0)),
        Err(StepBlock::BlockedCell)
    );
    assert_eq!(
        validate_step(&blocked, &empty, &walker, pos(0, 0), pos(1, 1)),
        Err(StepBlock::BlockedCell),
        "diagonal may not clip a blocked corner cell"
    );

    assert_eq!(
        validate_step(&blocked, &empty, &walker, pos(0, 0), pos(2, 0)),
        Err(StepBlock::NotAStep)
    );
    assert_eq!(
        validate_step(&blocked, &empty, &walker, pos(0, 0), pos(0, 0)),
        Err(StepBlock::NotAStep)
    );

    let mut diagonal = map(6, 6);
    diagonal.blocked_edges.insert(edge((1, 1), (2, 1)));
    assert!(
        validate_step(&diagonal, &empty, &walker, pos(0, 0), pos(1, 1)).is_ok(),
        "unrelated wall does not block the step"
    );
}

#[test]
fn swept_footprint_protects_large_creatures() {
    let large = mover(2, 2, SizeCategory::Large);
    let empty = Occupancy::default();

    let mut test_map = map(12, 12);
    test_map.blocked_cells.insert(pos(2, 0));
    assert_eq!(
        validate_step(&test_map, &empty, &large, pos(0, 0), pos(1, 0)),
        Err(StepBlock::BlockedCell),
        "the swept column hits the blocked cell"
    );
    assert!(
        validate_step(&test_map, &empty, &large, pos(0, 0), pos(0, 1)).is_ok(),
        "moving away from the obstacle is legal"
    );

    let mut corner_map = map(12, 12);
    corner_map.blocked_cells.insert(pos(2, 1));
    assert_eq!(
        validate_step(&corner_map, &empty, &large, pos(0, 0), pos(1, 1)),
        Err(StepBlock::BlockedCell),
        "diagonal sweep covers the intermediate column"
    );

    assert_eq!(
        validate_step(&test_map, &empty, &large, pos(10, 10), pos(11, 11)),
        Err(StepBlock::OutOfBounds)
    );
}

#[test]
fn creature_spaces_follow_pass_through_rules() {
    let walker = mover(1, 1, SizeCategory::Medium);
    let test_map = map(8, 8);

    let ally = Occupancy::new(vec![occupant(
        (1, 0),
        1,
        1,
        SizeCategory::Medium,
        OccupantRelation::NonHostile,
    )]);
    let through_ally = validate_step(&test_map, &ally, &walker, pos(0, 0), pos(1, 0))
        .expect("ally space is passable");
    assert_eq!(
        through_ally.cost_ft, 10,
        "creature space is difficult terrain"
    );
    assert!(!ally.endable_anchor(pos(1, 0), walker.footprint));

    let peer_enemy = Occupancy::new(vec![occupant(
        (1, 0),
        1,
        1,
        SizeCategory::Medium,
        OccupantRelation::Hostile,
    )]);
    assert_eq!(
        validate_step(&test_map, &peer_enemy, &walker, pos(0, 0), pos(1, 0)),
        Err(StepBlock::HostileCreature)
    );

    let small_enemy = Occupancy::new(vec![occupant(
        (1, 0),
        1,
        1,
        SizeCategory::Small,
        OccupantRelation::Hostile,
    )]);
    let large_walker = mover(1, 1, SizeCategory::Large);
    assert!(
        validate_step(&test_map, &small_enemy, &large_walker, pos(0, 0), pos(1, 0)).is_ok(),
        "two size categories of difference allow pass-through"
    );
    assert!(
        validate_step(&test_map, &small_enemy, &walker, pos(0, 0), pos(1, 0)).is_err(),
        "one category of difference does not"
    );

    let path = validate_path(&test_map, &ally, &walker, pos(0, 0), &[pos(1, 0)]);
    assert_eq!(path, Err(PathRejection::EndOccupied));
}

#[test]
fn dijkstra_respects_budget_and_lists_only_endable_cells() {
    let test_map = map(5, 5);
    let walker = mover(1, 1, SizeCategory::Medium);
    let ally = Occupancy::new(vec![occupant(
        (2, 3),
        1,
        1,
        SizeCategory::Medium,
        OccupantRelation::NonHostile,
    )]);

    let reachable = reachable_cells(&test_map, &Occupancy::default(), &walker, pos(2, 2), 5);
    assert_eq!(reachable.len(), 9, "start plus eight neighbors");
    assert_eq!(reachable.get(&pos(2, 2)), Some(&0));
    assert_eq!(reachable.get(&pos(3, 3)), Some(&5));

    let with_ally = reachable_cells(&test_map, &ally, &walker, pos(2, 2), 20);
    assert!(
        !with_ally.contains_key(&pos(2, 3)),
        "occupied space is not endable"
    );
    assert_eq!(
        with_ally.get(&pos(2, 4)),
        Some(&10),
        "detouring around the ally is cheaper than wading through"
    );

    // A one-cell-wide corridor forces the pass-through price: 5 + 10 + 5.
    let corridor = map(1, 5);
    let blocked_ally = Occupancy::new(vec![occupant(
        (0, 1),
        1,
        1,
        SizeCategory::Medium,
        OccupantRelation::NonHostile,
    )]);
    let corridor_cells = reachable_cells(&corridor, &blocked_ally, &walker, pos(0, 0), 20);
    assert!(!corridor_cells.contains_key(&pos(0, 1)));
    assert_eq!(corridor_cells.get(&pos(0, 2)), Some(&15));
    assert_eq!(corridor_cells.get(&pos(0, 3)), Some(&20));
    assert!(!corridor_cells.contains_key(&pos(0, 4)), "over budget");
}

#[test]
fn astar_is_deterministic_and_routes_around_obstacles() {
    let mut test_map = map(8, 8);
    for y in 0..8 {
        if y != 4 {
            test_map.blocked_cells.insert(pos(2, y));
        }
    }
    let walker = mover(1, 1, SizeCategory::Medium);
    let empty = Occupancy::default();

    let first = find_path(&test_map, &empty, &walker, pos(0, 0), pos(5, 0)).expect("path exists");
    let second = find_path(&test_map, &empty, &walker, pos(0, 0), pos(5, 0)).expect("path exists");
    assert_eq!(first, second, "equal-cost paths resolve deterministically");
    assert_eq!(first.anchors.first(), Some(&pos(0, 0)));
    assert_eq!(first.anchors.last(), Some(&pos(5, 0)));
    assert!(
        first.anchors.contains(&pos(2, 4)),
        "the only gap in the wall is used: {:?}",
        first.anchors
    );
    assert_eq!(
        first.total_ft,
        (first.anchors.len() as u32 - 1) * 5,
        "every step is clear terrain"
    );

    let ally = Occupancy::new(vec![occupant(
        (5, 0),
        1,
        1,
        SizeCategory::Medium,
        OccupantRelation::NonHostile,
    )]);
    assert!(find_path(&test_map, &ally, &walker, pos(0, 0), pos(5, 0)).is_none());
}

#[test]
fn validate_path_reports_precise_failures() {
    let test_map = map(8, 8);
    let walker = mover(1, 1, SizeCategory::Medium);
    let empty = Occupancy::default();

    assert_eq!(
        validate_path(&test_map, &empty, &walker, pos(0, 0), &[]),
        Err(PathRejection::EmptyPath)
    );
    assert_eq!(
        validate_path(&test_map, &empty, &walker, pos(0, 0), &[pos(2, 0)]),
        Err(PathRejection::StepNotAdjacent { index: 0 })
    );

    let mut walled = map(8, 8);
    walled.blocked_edges.insert(edge((1, 0), (2, 0)));
    assert_eq!(
        validate_path(&walled, &empty, &walker, pos(0, 0), &[pos(1, 0), pos(2, 0)]),
        Err(PathRejection::StepWall { index: 1 })
    );

    let valid = validate_path(
        &test_map,
        &empty,
        &walker,
        pos(0, 0),
        &[pos(1, 0), pos(2, 1), pos(3, 1)],
    )
    .expect("valid path");
    assert_eq!(valid.total_ft, 15);
    assert_eq!(valid.destination, pos(3, 1));
    assert_eq!(valid.steps.len(), 3);
}

#[test]
fn areas_use_center_in_area_and_dedupe_large_targets() {
    let grid = MapGrid {
        cell_size_ft: GRID_CELL_SIZE_FT_5E,
        width_cells: 12,
        height_cells: 12,
    };
    let center =
        |x: i32, y: i32| encounter_forge_domain::WorldPoint::from_cell_center(pos(x, y), 5);

    // A 10 ft sphere is a circle, not a Chebyshev square.
    let sphere = AreaShape::Sphere {
        origin: center(5, 5),
        radius_ft: 10,
    };
    let area = cells_in_area(&sphere, &grid);
    assert!(area.contains(&pos(5, 5)));
    assert!(area.contains(&pos(7, 5)), "10 ft along the axis is inside");
    assert!(area.contains(&pos(6, 6)));
    assert!(
        !area.contains(&pos(7, 7)),
        "diagonal corner is 14.1 ft away and outside"
    );

    let cone = AreaShape::Cone {
        origin: center(0, 0),
        direction: Direction8::E,
        length_ft: 15,
    };
    let cone_cells = cells_in_area(&cone, &grid);
    assert!(cone_cells.contains(&pos(1, 0)));
    assert!(
        cone_cells.contains(&pos(2, 1)),
        "at 10 ft the half-width is 5 ft"
    );
    assert!(
        !cone_cells.contains(&pos(1, 1)),
        "at 5 ft the half-width is 2.5 ft"
    );
    assert!(!cone_cells.contains(&pos(4, 0)), "beyond the cone length");
    assert!(!cone_cells.contains(&pos(0, 1)), "behind the origin");

    let line = AreaShape::Line {
        origin: center(0, 0),
        direction: Direction8::E,
        length_ft: 10,
        width_ft: 5,
    };
    let line_cells = cells_in_area(&line, &grid);
    assert!(line_cells.contains(&pos(1, 0)));
    assert!(line_cells.contains(&pos(2, 0)));
    assert!(!line_cells.contains(&pos(1, 1)));
    assert!(!line_cells.contains(&pos(3, 0)));

    let cube = AreaShape::Cube {
        center: center(0, 0),
        side_ft: 10,
    };
    let cube_cells = cells_in_area(&cube, &grid);
    assert!(cube_cells.contains(&pos(0, 0)));
    assert!(cube_cells.contains(&pos(1, 1)));
    assert!(!cube_cells.contains(&pos(2, 0)));

    let rectangle = AreaShape::Rectangle {
        min: encounter_forge_domain::WorldPoint::new(0, 0),
        width_ft: 10,
        height_ft: 5,
    };
    let rect_cells = cells_in_area(&rectangle, &grid);
    assert!(rect_cells.contains(&pos(0, 0)));
    assert!(rect_cells.contains(&pos(1, 0)));
    assert!(!rect_cells.contains(&pos(2, 0)));
    assert!(!rect_cells.contains(&pos(0, 1)));

    let custom = AreaShape::Cells {
        cells: cells(&[(0, 0), (1, 0), (99, 99)]),
    };
    let custom_cells = cells_in_area(&custom, &grid);
    assert_eq!(custom_cells, cells(&[(0, 0), (1, 0)]), "clipped to the map");

    // A large target overlapping several area cells is hit once.
    let hits = footprints_in_area(
        &sphere,
        5,
        [
            (
                ParticipantId::new("large").expect("ID"),
                pos(6, 5),
                Footprint {
                    width_cells: 2,
                    height_cells: 2,
                },
            ),
            (
                ParticipantId::new("far").expect("ID"),
                pos(0, 0),
                Footprint {
                    width_cells: 1,
                    height_cells: 1,
                },
            ),
        ],
    );
    assert_eq!(hits.len(), 1);
    assert!(hits.contains(&ParticipantId::new("large").expect("ID")));

    assert!(sphere.validate().is_ok());
    assert!(
        AreaShape::Sphere {
            origin: center(0, 0),
            radius_ft: 0,
        }
        .validate()
        .is_err()
    );
    assert!(
        AreaShape::Cells {
            cells: BTreeSet::new(),
        }
        .validate()
        .is_err()
    );
}

#[test]
fn cover_ray_detects_obstructions_conservatively() {
    let center =
        |x: i32, y: i32| encounter_forge_domain::WorldPoint::from_cell_center(pos(x, y), 5);

    let clear = map(12, 12);
    assert_eq!(ray_obstruction(&clear, center(0, 0), center(5, 5)), None);

    let mut blocked = map(12, 12);
    blocked.blocked_cells.insert(pos(3, 3));
    assert_eq!(
        ray_obstruction(&blocked, center(0, 0), center(5, 5)),
        Some(RayObstruction::BlockedCell { cell: pos(3, 3) })
    );
    // The endpoint cells themselves are never reported as obstructions.
    blocked.blocked_cells.insert(pos(5, 5));
    assert_eq!(
        ray_obstruction(&blocked, center(0, 0), center(5, 5)),
        Some(RayObstruction::BlockedCell { cell: pos(3, 3) })
    );

    let mut walled = map(12, 12);
    walled.blocked_edges.insert(edge((2, 2), (3, 2)));
    assert_eq!(
        ray_obstruction(&walled, center(0, 2), center(5, 2)),
        Some(RayObstruction::Wall {
            edge: edge((2, 2), (3, 2)),
        })
    );
    assert_eq!(ray_obstruction(&walled, center(0, 4), center(5, 4)), None);

    // A ray through a grid vertex is conservative: a blocked cell touching
    // the vertex counts as an obstruction.
    let mut vertex = map(12, 12);
    vertex.blocked_cells.insert(pos(1, 0));
    assert!(ray_obstruction(&vertex, center(0, 0), center(2, 2)).is_some());
    let vertex_clear = map(12, 12);
    assert_eq!(
        ray_obstruction(&vertex_clear, center(0, 0), center(2, 2)),
        None
    );
}

#[test]
fn extreme_coordinates_are_rejected_without_overflow() {
    let test_map = map(6, 6);
    let walker = mover(1, 1, SizeCategory::Medium);
    let empty = Occupancy::default();
    assert_eq!(
        validate_step(
            &test_map,
            &empty,
            &walker,
            pos(0, 0),
            pos(i32::MAX, i32::MAX)
        ),
        Err(StepBlock::NotAStep)
    );
    assert_eq!(
        validate_step(
            &test_map,
            &empty,
            &walker,
            pos(i32::MIN, 0),
            pos(i32::MAX, 0)
        ),
        Err(StepBlock::NotAStep)
    );
    assert_eq!(
        chebyshev_cells(pos(i32::MIN, 0), pos(i32::MAX, 0)),
        u32::MAX
    );
    assert_eq!(
        validate_step(&test_map, &empty, &walker, pos(5, 5), pos(6, 6)),
        Err(StepBlock::OutOfBounds)
    );
}

#[test]
fn calibration_from_two_points_derives_the_cell_size() {
    let cell_px = GridCalibration::cell_size_from_two_points((0, 0), (300, 400), 100, 5)
        .expect("valid calibration");
    assert_eq!(cell_px, 25, "500 px for 100 ft means 25 px per 5 ft cell");
    assert!(GridCalibration::cell_size_from_two_points((0, 0), (300, 400), 0, 5).is_err());
    assert!(GridCalibration::cell_size_from_two_points((10, 10), (10, 10), 100, 5).is_err());
}

#[test]
fn map_validation_rejects_inconsistent_data() {
    let mut bad_cell = map(4, 4);
    bad_cell.difficult_cells.insert(pos(9, 9));
    assert!(bad_cell.validate().is_err());

    let mut overlap = map(4, 4);
    overlap.difficult_cells.insert(pos(1, 1));
    overlap.blocked_cells.insert(pos(1, 1));
    assert!(overlap.validate().is_err());

    let mut bad_grid = map(4, 4);
    bad_grid.grid.cell_size_ft = 10;
    assert!(bad_grid.validate().is_err(), "P0 fixes the grid at 5 ft");

    assert!(map(0, 4).validate().is_err());
    assert!(map(4, 4).validate().is_ok());
}

#[test]
fn path_apis_reject_invalid_footprints_and_grids() {
    let test_map = map(64, 64);
    let empty = Occupancy::default();
    for (width, height) in [
        (0, 1),
        (1, 0),
        (MAX_FOOTPRINT_CELLS_PER_SIDE + 1, 1),
        (1, MAX_FOOTPRINT_CELLS_PER_SIDE + 1),
        (u32::MAX, u32::MAX),
    ] {
        let invalid = mover(width, height, SizeCategory::Medium);
        assert!(validate_step(&test_map, &empty, &invalid, pos(0, 0), pos(1, 0)).is_err());
        assert!(validate_path(&test_map, &empty, &invalid, pos(0, 0), &[pos(1, 0)]).is_err());
        assert!(reachable_cells(&test_map, &empty, &invalid, pos(0, 0), 0).is_empty());
        assert!(find_path(&test_map, &empty, &invalid, pos(0, 0), pos(0, 0)).is_none());
        assert!(find_path(&test_map, &empty, &invalid, pos(0, 0), pos(1, 0)).is_none());
    }
    let walker = mover(1, 1, SizeCategory::Medium);
    for (width, height, cell_size_ft) in [
        (0, 2, 5),
        (2, 0, 5),
        (u32::MAX, 2, 5),
        (2, u32::MAX, 5),
        (2, 2, 0),
        (2, 2, u32::MAX),
    ] {
        let mut invalid = map(width, height);
        invalid.grid.cell_size_ft = cell_size_ft;
        assert!(validate_step(&invalid, &empty, &walker, pos(0, 0), pos(1, 0)).is_err());
        assert!(validate_path(&invalid, &empty, &walker, pos(0, 0), &[pos(1, 0)]).is_err());
        assert!(reachable_cells(&invalid, &empty, &walker, pos(0, 0), u32::MAX).is_empty());
        assert!(find_path(&invalid, &empty, &walker, pos(0, 0), pos(0, 0)).is_none());
    }
}

#[test]
fn searches_reject_invalid_start_goal_and_zero_length_paths() {
    let mut test_map = map(6, 6);
    test_map.blocked_cells.insert(pos(2, 2));
    let occupancy = Occupancy::new(vec![occupant(
        (4, 4),
        1,
        1,
        SizeCategory::Medium,
        OccupantRelation::NonHostile,
    )]);
    let walker = mover(2, 2, SizeCategory::Large);
    let valid = pos(0, 0);
    for invalid in [
        pos(-1, 0),
        pos(5, 0),
        pos(0, 5),
        pos(i32::MIN, 0),
        pos(i32::MAX, i32::MAX),
        pos(1, 1), // footprint intersects blocked terrain
        pos(3, 3), // footprint intersects another creature
    ] {
        assert!(reachable_cells(&test_map, &occupancy, &walker, invalid, 0).is_empty());
        assert!(reachable_cells(&test_map, &occupancy, &walker, invalid, 30).is_empty());
        assert!(find_path(&test_map, &occupancy, &walker, invalid, valid).is_none());
        assert!(find_path(&test_map, &occupancy, &walker, valid, invalid).is_none());
        assert!(find_path(&test_map, &occupancy, &walker, invalid, invalid).is_none());
    }
    assert_eq!(
        find_path(&test_map, &occupancy, &walker, valid, valid),
        Some(PathResult {
            anchors: vec![valid],
            total_ft: 0,
        })
    );
    assert_eq!(
        reachable_cells(&test_map, &occupancy, &walker, valid, 0).get(&valid),
        Some(&0)
    );
    assert_eq!(
        validate_path(&test_map, &occupancy, &walker, pos(3, 3), &[pos(4, 3)]),
        Err(PathRejection::StartOccupied)
    );
    assert!(validate_path(&test_map, &occupancy, &walker, pos(-1, 0), &[valid]).is_err());
    assert!(validate_path(&test_map, &occupancy, &walker, pos(4, 0), &[pos(5, 0)]).is_err());
    let hostile = Occupancy::new(vec![occupant(
        (4, 4),
        1,
        1,
        SizeCategory::Medium,
        OccupantRelation::Hostile,
    )]);
    assert_eq!(
        validate_step(&test_map, &hostile, &walker, pos(3, 3), pos(2, 3)),
        Err(StepBlock::HostileCreature)
    );
}

#[test]
fn raw_geometry_does_not_wrap_or_expand_invalid_footprints() {
    use encounter_forge_domain::WorldPoint;

    let one = mover(1, 1, SizeCategory::Medium).footprint;
    let two = mover(2, 2, SizeCategory::Large).footprint;
    let min = pos(i32::MIN, i32::MIN);
    let max = pos(i32::MAX, i32::MAX);
    assert_eq!(cell_distance_ft(min, max, 5), u32::MAX);
    assert_eq!(cell_distance_ft(min, max, 0), u32::MAX);
    assert_eq!(footprint_distance_ft(min, one, max, one, 0), u32::MAX);
    assert_eq!(footprint_distance_ft(min, one, max, one, 5), u32::MAX);
    assert_eq!(footprint_distance_ft(max, two, min, one, 5), u32::MAX);
    assert!(GridEdge::between(min, max).is_err());
    for (anchor, footprint) in [
        (max, two),
        (pos(0, 0), mover(0, 1, SizeCategory::Medium).footprint),
        (
            pos(0, 0),
            mover(u32::MAX, u32::MAX, SizeCategory::Large).footprint,
        ),
    ] {
        assert!(footprint_cells(anchor, footprint).is_empty());
        assert!(!Occupancy::default().endable_anchor(anchor, footprint));
        assert_eq!(
            footprint_distance_ft(anchor, footprint, min, one, 5),
            u32::MAX
        );
    }
    assert_eq!(footprint_cells(max, one), BTreeSet::from([max]));
    assert!(!Occupancy::default().is_endable(&BTreeSet::new()));
    assert_eq!(
        footprint_center(max, two, u32::MAX),
        WorldPoint::new(i32::MAX, i32::MAX)
    );
    assert_eq!(
        WorldPoint::from_cell_center(min, u32::MAX),
        WorldPoint::new(i32::MIN, i32::MIN)
    );
    assert_eq!(WorldPoint::new(0, 0).cell(0), min);
}

#[test]
fn invalid_area_queries_return_no_cells_or_targets() {
    use encounter_forge_domain::WorldPoint;

    let origin = WorldPoint::new(2500, 2500);
    let shape = AreaShape::Sphere {
        origin,
        radius_ft: 5,
    };
    let invalid = AreaShape::Sphere {
        origin,
        radius_ft: u32::MAX,
    };
    let custom = AreaShape::Cells {
        cells: cells(&[(0, 0)]),
    };
    let mut grid = map(2, 2).grid;
    grid.cell_size_ft = 0;
    assert!(cells_in_area(&shape, &grid).is_empty());
    assert!(cells_in_area(&custom, &grid).is_empty());
    assert!(!custom.contains(origin, 0));
    grid.cell_size_ft = 5;
    assert!(!invalid.contains(origin, 5));
    assert!(cells_in_area(&invalid, &grid).is_empty());
    let participant = ParticipantId::new("target").expect("ID");
    assert!(
        footprints_in_area(
            &shape,
            5,
            [(
                participant.clone(),
                pos(0, 0),
                mover(u32::MAX, 1, SizeCategory::Medium).footprint,
            )],
        )
        .is_empty()
    );
    let extreme = AreaShape::Sphere {
        origin: WorldPoint::new(i32::MAX, i32::MAX),
        radius_ft: 5,
    };
    assert!(
        footprints_in_area(
            &extreme,
            5,
            [(
                participant,
                pos(i32::MAX, i32::MAX),
                mover(1, 1, SizeCategory::Medium).footprint,
            )],
        )
        .is_empty()
    );
}

#[test]
fn ray_rejects_invalid_endpoints_and_stops_at_boundary_corner() {
    use encounter_forge_domain::WorldPoint;

    let test_map = map(4, 4);
    let valid = WorldPoint::new(2500, 2500);
    for invalid in [
        WorldPoint::new(-1, 0),
        WorldPoint::new(20_000, 0),
        WorldPoint::new(i32::MAX, i32::MIN),
    ] {
        assert_eq!(
            ray_obstruction(&test_map, valid, invalid),
            Some(RayObstruction::InvalidInput)
        );
        assert_eq!(
            ray_obstruction(&test_map, invalid, valid),
            Some(RayObstruction::InvalidInput)
        );
        assert_eq!(
            ray_obstruction(&test_map, invalid, invalid),
            Some(RayObstruction::InvalidInput)
        );
    }
    let mut invalid_map = test_map.clone();
    invalid_map.grid.cell_size_ft = 0;
    assert_eq!(
        ray_obstruction(&invalid_map, valid, valid),
        Some(RayObstruction::InvalidInput)
    );
    let from = WorldPoint::new(7500, 2500);
    let to = WorldPoint::new(5000, 5000);
    assert_eq!(ray_obstruction(&test_map, from, to), None);
    assert_eq!(ray_obstruction(&test_map, to, from), None);
    let mut walled = test_map;
    walled.blocked_edges.insert(edge((1, 0), (1, 1)));
    assert_eq!(
        ray_obstruction(&walled, from, to),
        Some(RayObstruction::Wall {
            edge: edge((1, 0), (1, 1)),
        })
    );
}
