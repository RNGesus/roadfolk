use sim::*;

fn run(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        world.tick();
    }
}

#[test]
fn demo_economy_builds_and_produces() {
    for seed in [1, 7, 42] {
        let mut world = World::new(seed);
        let built = scenario::build_demo_economy(&mut world);
        assert_eq!(built.len(), 5, "seed {seed}: all demo buildings placed and connected");

        run(&mut world, 20 * 60 * 6); // six in-game minutes

        for &b in &built {
            assert!(world.buildings[b as usize].is_active(), "seed {seed}: building {b} finished");
        }
        let [logs, planks, stones] = world.produced;
        assert!(logs > 5, "seed {seed}: logs produced ({logs})");
        assert!(planks > 2, "seed {seed}: planks produced ({planks})");
        assert!(stones > 2, "seed {seed}: stones produced ({stones})");
        assert_eq!(world.carriers.len(), world.roads.len(), "one carrier per road");
    }
}

#[test]
fn simulation_is_deterministic() {
    let play = || {
        let mut world = World::new(99);
        scenario::build_demo_economy(&mut world);
        run(&mut world, 5_000);
        world.checksum()
    };
    assert_eq!(play(), play());
}

#[test]
fn placing_a_flag_on_a_road_splits_it() {
    let mut world = World::new(3);
    let from = world.flags[world.hq_flag() as usize].node;
    // Build one long road (6+ steps) out of the headquarters flag.
    let to = (0..world.map.len() as NodeId)
        .find(|&n| world.map.dist(n, from) == 7 && world.find_road_path(from, n).is_some_and(|p| p.len() == 7))
        .expect("a reachable spot 7 steps away");
    world.apply(Command::BuildRoad { from, to }).unwrap();
    assert_eq!(world.roads.len(), 1);

    let middle = world.roads[0].path[3];
    world.apply(Command::PlaceFlag(middle)).unwrap();
    assert_eq!(world.roads.len(), 2);
    assert_eq!(world.carriers.len(), 2, "each half gets its own carrier");
    assert_eq!(world.roads[0].path.last(), Some(&middle));
    assert_eq!(world.roads[1].path.first(), Some(&middle));

    // A building at the far end still gets its materials over the split road.
    let site = (0..world.map.len() as NodeId)
        .find(|&n| world.map.neighbor(n, SE) == Some(to) && world.can_place_building(n));
    if let Some(site) = site {
        world.apply(Command::PlaceBuilding(BuildingKind::Woodcutter, site)).unwrap();
        run(&mut world, 3_000);
        assert!(world.buildings.last().unwrap().is_active());
    }
}

#[test]
fn demo_leaves_no_unconnected_sites() {
    for seed in [1, 7, 42, 99] {
        let mut world = World::new(seed);
        scenario::build_demo_economy(&mut world);
        for b in &world.buildings {
            assert!(world.connected_to_hq(b.flag), "seed {seed}: {:?} at {} not connected", b.kind, b.node);
        }
    }
}
