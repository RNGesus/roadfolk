use sim::*;

fn run(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        world.tick();
    }
}

#[test]
fn every_region_but_the_seat_gets_its_own_ruin() {
    // Also cover worlds where the larger shrine needs the last siting pass.
    for seed in (0..24).chain([42, 110, 148]) {
        let world = World::new(seed);
        let regions = world.regions();
        let ruins = world.ruins.all();
        let wanted: Vec<_> = regions.all().iter().filter(|r| r.kind != RegionKind::Seat).collect();
        assert_eq!(ruins.len(), wanted.len(), "seed {seed}");
        for (ruin, region) in ruins.iter().zip(wanted) {
            assert_eq!(ruin.region, region.id);
            assert_eq!(Some(ruin.kind), RuinKind::of(region.kind));
            assert!(ruin.name.ends_with(&format!(" of {}", region.root)), "seed {seed}: {}", ruin.name);
            assert_eq!(ruin.footprint[0], ruin.node);
            let before = ruins.iter().take_while(|r| r.node != ruin.node).filter(|r| r.kind == ruin.kind).count();
            assert_eq!(ruin.variant as usize, before, "seed {seed}: repeats of a kind count up");
            for &n in &ruin.footprint {
                assert_eq!(world.ruins.at(n).map(|r| r.node), Some(ruin.node), "seed {seed}: footprints overlap");
                assert!(world.map.dist(n, ruin.node) <= ruin.kind.radius());
                assert!(world.map.is_interior(n));
                assert!(world.map.terrain[n as usize] == Terrain::Water || world.map.object[n as usize] == Object::None);
            }
            assert_eq!(ruin.footprint.len(), match ruin.kind {
                RuinKind::Shrine => 24,
                RuinKind::StoneRing => 19,
                _ => 7,
            });
            let wet = world.map.neighbors(ruin.node).filter(|&m| world.map.terrain[m as usize] == Terrain::Water).count();
            match ruin.kind {
                RuinKind::HarbourLight => assert!((2..=4).contains(&wet), "seed {seed}: the harbour light stands on the shore"),
                _ => assert!(ruin.footprint.iter().all(|&n| world.map.terrain[n as usize] != Terrain::Water)),
            }
        }
    }
}

#[test]
fn ruins_are_deterministic_and_survive_save_load() {
    for seed in [3, 7, 42] {
        let mut world = World::new(seed);
        assert_eq!(world.ruins, World::new(seed).ruins);
        scenario::build_demo_economy(&mut world);
        run(&mut world, 4_000);
        let loaded = World::from_bytes(&world.to_bytes()).unwrap();
        assert_eq!(loaded.ruins, world.ruins, "seed {seed}");
        assert_eq!(loaded.ruins, World::new(seed).ruins, "seed {seed}: forestry and building don't move ruins");
        // Nothing grew, got built or paved on them meanwhile.
        for ruin in world.ruins.all() {
            for &n in &ruin.footprint {
                assert_eq!(world.map.object[n as usize], Object::None, "seed {seed}: {}", ruin.name);
                assert!(world.map.road[n as usize].is_none());
            }
        }
    }
}

#[test]
fn nothing_goes_on_a_ruin() {
    let world = World::new(7);
    for ruin in world.ruins.all() {
        for &n in &ruin.footprint {
            assert!(!world.can_place_flag(n));
            assert!(BuildingKind::ALL.iter().all(|&k| !world.can_place(k, n)), "{} at {n}", ruin.name);
        }
    }
}

#[test]
fn roads_go_around_the_shrine_yard() {
    let mut world = World::new(7);
    let shrine = world.ruins.all().iter().find(|r| r.kind == RuinKind::Shrine).unwrap().clone();
    let (x, y) = world.map.xy(shrine.node);
    // The straight route crosses the back of the yard, outside the old one-step footprint.
    let (a, b) = (world.map.node(x - 4, y - 2), world.map.node(x + 4, y - 2));
    world.apply(Command::PlaceFlag(a)).unwrap();
    world.apply(Command::PlaceFlag(b)).unwrap();
    let detour = world.find_road_path(a, b).unwrap();
    assert!(detour.iter().all(|&n| !world.ruins.blocks(n)));
    world.ruins = Ruins::default();
    let direct = world.find_road_path(a, b).unwrap();
    assert!(direct.iter().any(|n| shrine.footprint.contains(n)));
    assert!(direct.iter().all(|&n| world.map.dist(n, shrine.node) > 1));
    assert!(detour.len() > direct.len());
}

#[test]
fn an_older_save_that_built_in_the_shrine_yard_keeps_what_it_built() {
    let mut world = World::new(7);
    let shrine = world.ruins.all().iter().find(|r| r.kind == RuinKind::Shrine).unwrap();
    let centre = shrine.node;
    let yard = shrine.footprint.iter().copied().find(|&n| world.map.dist(n, centre) == 3
        && world.map.terrain[n as usize] == Terrain::Grass).expect("the shrine reserves the outer yard");
    assert!(!world.can_place_flag(yard));
    // As in an older save: a flag in the yard, well outside the old one-step footprint.
    world.ruins = Ruins::default();
    world.apply(Command::PlaceFlag(yard)).unwrap();
    let loaded = World::from_bytes(&world.to_bytes()).unwrap();
    assert!(loaded.flag_at(yard).is_some());
    let kept = world_new_without(7, centre);
    assert_eq!(loaded.ruins.all().iter().map(|r| r.node).collect::<Vec<_>>(), kept);
}

#[test]
fn an_older_save_keeps_a_foresters_reserved_work_site() {
    let mut world = World::new(7);
    let target = world.ruins.all().iter().find(|r| r.kind == RuinKind::StoneRing).unwrap().node;
    let home = (0..world.map.len() as NodeId)
        .find(|&n| (3..=5).contains(&world.map.dist(n, target)) && world.can_place(BuildingKind::Forester, n))
        .unwrap();
    world.apply(Command::PlaceBuilding(BuildingKind::Forester, home)).unwrap();
    let building = (world.buildings.len() - 1) as u32;

    // Save just before the forester arrives at an empty node inside the future ruin.
    world.ruins = Ruins::default();
    world.reserved[target as usize] = true;
    let from = world.map.neighbors(target).find(|&n| world.map.dist(n, home) < world.map.dist(target, home)).unwrap();
    let mut walker = Walker::new(from);
    walker.next = Some(target);
    walker.step = STEP_TICKS - 1;
    world.buildings[building as usize].worker = Some(world.workers.len() as u32);
    world.workers.push(Worker {
        building, kind: BuildingKind::Forester, walker, state: WorkerState::GoingOut,
        timer: 0, target: Some(target), carrying: None, prey: None,
    });

    let mut loaded = World::from_bytes(&world.to_bytes()).unwrap();
    assert!(!loaded.ruins.blocks(target));
    assert!(loaded.reserved[target as usize]);
    run(&mut loaded, 45);
    assert!(matches!(loaded.map.object[target as usize], Object::Tree { .. }));
    assert!(!loaded.reserved[target as usize]);
    assert_eq!(loaded.ruins, World::from_bytes(&loaded.to_bytes()).unwrap().ruins);
}

/// The ruin sites of a fresh world at `seed`, leaving out the one at `node`.
fn world_new_without(seed: u64, node: NodeId) -> Vec<NodeId> {
    World::new(seed).ruins.all().iter().map(|r| r.node).filter(|&n| n != node).collect()
}

#[test]
fn an_older_save_blocking_one_ruin_never_moves_another() {
    // Block each ruin in turn with a flag, as a save from before ruins might have, and check
    // the rest stay where a fresh world puts them, before and after the flag goes.
    for seed in [3, 7, 8, 42] {
        let fresh = World::new(seed);
        for blocked in fresh.ruins.all() {
            let mut world = World::new(seed);
            world.ruins = Ruins::default();
            if world.apply(Command::PlaceFlag(blocked.node)).is_err() {
                continue;
            }
            let loaded = World::from_bytes(&world.to_bytes()).unwrap();
            let want = world_new_without(seed, blocked.node);
            let got: Vec<_> = loaded.ruins.all().iter().map(|r| r.node).collect();
            assert_eq!(got, want, "seed {seed}: blocking {} moved another ruin", blocked.name);
        }
    }
}
