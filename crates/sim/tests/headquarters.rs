//! The enlarged headquarters footprint: a new world's HQ covers its centre tile and all six
//! neighbours, with its flag two south-east steps away. Roads and placement stay off it, the
//! layout survives a save round trip, and old saves keep their flag on the adjacent tile.

use std::collections::BTreeSet;

use sim::*;

/// The HQ's centre tile and its six neighbours.
fn hq_footprint(world: &World, hq_node: NodeId) -> BTreeSet<NodeId> {
    std::iter::once(hq_node)
        .chain(world.map.neighbors(hq_node))
        .collect()
}

fn offset(map: &Map, mut n: NodeId, dir: usize, steps: usize) -> NodeId {
    for _ in 0..steps {
        n = map.neighbor(n, dir).unwrap();
    }
    n
}

fn assert_new_hq_layout(world: &World, label: &str) {
    let hq = world.hq;
    let hq_node = world.buildings[hq as usize].node;
    assert_eq!(
        world.buildings[hq as usize].kind,
        BuildingKind::Headquarters,
        "{label}"
    );

    assert_eq!(world.hq_size(), Size::Castle, "{label}");
    let expected = hq_footprint(world, hq_node);
    assert_eq!(
        expected.len(),
        7,
        "{label}: the HQ centre has six neighbours"
    );
    for &n in &expected {
        assert_eq!(
            world.map.object[n as usize],
            Object::Building(hq),
            "{label}: HQ covers {:?}",
            world.map.xy(n)
        );
    }
    let covered: BTreeSet<NodeId> = (0..world.map.len() as NodeId)
        .filter(|&n| world.map.object[n as usize] == Object::Building(hq))
        .collect();
    assert_eq!(
        covered, expected,
        "{label}: the HQ occupies exactly its centre and six neighbours"
    );

    let hq_flag = world.hq_flag();
    let flag_node = world.flags[hq_flag as usize].node;
    let expected_flag = offset(&world.map, hq_node, SE, 2);
    assert_eq!(
        flag_node,
        expected_flag,
        "{label}: the HQ flag sits two SE steps from the HQ at {:?}",
        world.map.xy(hq_node)
    );
    assert_eq!(
        world.map.object[expected_flag as usize],
        Object::Flag(hq_flag),
        "{label}"
    );
    assert_eq!(world.flag_at(expected_flag), Some(hq_flag), "{label}");
    assert_eq!(world.buildings[hq as usize].flag, hq_flag, "{label}");
    assert_eq!(world.flags[hq_flag as usize].building, Some(hq), "{label}");
    assert_eq!(
        world.flag_at(world.map.neighbor(hq_node, SE).unwrap()),
        None,
        "{label}: no flag on the old adjacent tile"
    );
}

#[test]
fn new_worlds_give_the_hq_its_seven_tile_footprint_and_a_flag_two_se_steps_away() {
    for seed in 0..60 {
        let world = World::new(seed);
        assert_new_hq_layout(&world, &format!("seed {seed}"));
    }
}

#[test]
fn the_new_hq_layout_survives_a_save_round_trip() {
    for seed in 0..24 {
        let world = World::new(seed);
        let label = format!("seed {seed}");
        assert_new_hq_layout(&world, &label);
        let bytes = world.to_bytes();
        let loaded = World::from_bytes(&bytes)
            .unwrap_or_else(|e| panic!("{label}: new world does not load: {e}"));
        assert_eq!(loaded.checksum(), world.checksum(), "{label}");
        assert_new_hq_layout(&loaded, &format!("{label} after save round trip"));
        assert_eq!(
            loaded.to_bytes(),
            bytes,
            "{label}: saving the loaded world gives the same bytes"
        );
    }
}

#[test]
fn nothing_can_be_placed_on_the_hq_footprint() {
    for seed in [0, 3, 7, 42] {
        let mut world = World::new(seed);
        let hq_node = world.buildings[world.hq as usize].node;
        let footprint = hq_footprint(&world, hq_node);
        for &n in &footprint {
            let at = format!("seed {seed} node {:?}", world.map.xy(n));
            assert!(!world.can_place_flag(n), "{at}: a flag cannot go on the HQ");
            assert_eq!(
                world.max_size_at(n),
                None,
                "{at}: no building fits on the HQ"
            );
            for &kind in &BuildingKind::ALL {
                assert!(
                    !world.can_place(kind, n),
                    "{at}: {} cannot be placed on the HQ",
                    kind.name()
                );
            }
            assert!(
                world.apply(Command::PlaceFlag(n)).is_err(),
                "{at}: PlaceFlag refused"
            );
            assert!(
                world
                    .apply(Command::PlaceBuilding(BuildingKind::Woodcutter, n))
                    .is_err(),
                "{at}: PlaceBuilding refused"
            );
        }
    }
}

#[test]
fn roads_go_around_the_whole_hq_footprint() {
    for seed in [0, 3, 7, 42] {
        let mut world = World::new(seed);
        let hq_node = world.buildings[world.hq as usize].node;
        let footprint = hq_footprint(&world, hq_node);
        let hq_flag_node = world.flags[world.hq_flag() as usize].node;

        for &n in &footprint {
            assert!(
                world.find_road_path(hq_flag_node, n).is_none(),
                "seed {seed}: no road to covered tile {:?}",
                world.map.xy(n)
            );
            assert!(
                world
                    .apply(Command::BuildRoad {
                        from: hq_flag_node,
                        to: n
                    })
                    .is_err(),
                "seed {seed}: no road command to covered tile {:?}",
                world.map.xy(n)
            );
        }

        let west = offset(&world.map, hq_node, W, 3);
        let east = offset(&world.map, hq_node, E, 3);
        assert!(
            world.can_place_flag(west),
            "seed {seed}: west flag spot {:?} is free",
            world.map.xy(west)
        );
        assert!(
            world.can_place_flag(east),
            "seed {seed}: east flag spot {:?} is free",
            world.map.xy(east)
        );
        world.apply(Command::PlaceFlag(west)).unwrap();
        world.apply(Command::PlaceFlag(east)).unwrap();

        let path = world
            .find_road_path(west, east)
            .unwrap_or_else(|| panic!("seed {seed}: no road from west to east around the HQ"));
        assert!(
            path.iter().all(|n| !footprint.contains(n)),
            "seed {seed}: road path crosses the HQ footprint: {path:?}"
        );

        world
            .apply(Command::BuildRoad {
                from: west,
                to: east,
            })
            .unwrap();
        let road = world.roads.last().expect("the new road");
        // The preview excludes the starting flag. The built road includes both endpoints.
        assert_eq!(road.path[0], west);
        assert_eq!(
            road.path[1..],
            path,
            "seed {seed}: the built road follows the previewed path"
        );
        assert!(
            road.path.iter().all(|n| !footprint.contains(n)),
            "seed {seed}: built road crosses the HQ footprint: {:?}",
            road.path
        );
        for &n in &footprint {
            assert_eq!(
                world.map.object[n as usize],
                Object::Building(world.hq),
                "seed {seed}: HQ stays intact at {:?}",
                world.map.xy(n)
            );
            assert_eq!(
                world.map.road[n as usize],
                None,
                "seed {seed}: no road tile on {:?}",
                world.map.xy(n)
            );
        }
    }
}

fn assert_old_hq_layout(world: &World, label: &str) {
    let hq = world.hq;
    let hq_node = world.buildings[hq as usize].node;
    let hq_flag = world.hq_flag();
    let flag_node = world.flags[hq_flag as usize].node;
    assert_eq!(
        world.buildings[hq as usize].kind,
        BuildingKind::Headquarters,
        "{label}"
    );
    assert_eq!(
        world.map.object[hq_node as usize],
        Object::Building(hq),
        "{label}: HQ centre tile"
    );
    assert_eq!(world.hq_size(), Size::Large, "{label}");
    let adjacent = world
        .map
        .neighbor(hq_node, SE)
        .expect("the HQ has an SE neighbour");
    assert_eq!(
        flag_node, adjacent,
        "{label}: the old HQ flag stays on the adjacent SE tile"
    );
    assert_eq!(
        world.map.object[adjacent as usize],
        Object::Flag(hq_flag),
        "{label}: the adjacent SE tile still holds the HQ flag"
    );
    assert_eq!(world.flag_at(adjacent), Some(hq_flag), "{label}");
}

#[test]
fn old_rfworld_fixtures_keep_the_adjacent_hq_flag() {
    // Only saves from before the expansion have the adjacent flag.
    for name in [
        "jammed-flags-f240d52",
        "tool-on-road-0c35669",
        "walk-in-072a6c2",
    ] {
        let bytes = std::fs::read(format!("tests/fixtures/{name}.rfworld")).unwrap();
        let world = World::from_bytes(&bytes).unwrap_or_else(|e| panic!("can't load {name}: {e}"));
        assert_old_hq_layout(&world, name);

        let reloaded = World::from_bytes(&world.to_bytes())
            .unwrap_or_else(|e| panic!("{name} does not reload: {e}"));
        assert_old_hq_layout(&reloaded, &format!("{name} after save round trip"));
        assert_eq!(
            reloaded.checksum(),
            world.checksum(),
            "{name}: save round trip preserves state"
        );
    }
}
