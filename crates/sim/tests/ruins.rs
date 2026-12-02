use sim::*;

fn run(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        world.tick();
    }
}

#[test]
fn every_region_but_the_seat_gets_its_own_ruin() {
    for seed in 0..24 {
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
            assert_eq!(ruin.footprint.len(), if ruin.kind == RuinKind::StoneRing { 19 } else { 7 });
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
    // A road can't cut through: with flags either side of the tower, the road goes round.
    let tower = world.ruins.all().iter().find(|r| r.kind == RuinKind::Watchtower).unwrap();
    let map = &world.map;
    let (x, y) = map.xy(tower.node);
    let (a, b) = (map.node(x - 2, y), map.node(x + 2, y));
    let mut world = World::new(7);
    if world.can_place_flag(a) && world.can_place_flag(b) {
        world.apply(Command::PlaceFlag(a)).unwrap();
        world.apply(Command::PlaceFlag(b)).unwrap();
        if let Some(path) = world.find_road_path(a, b) {
            assert!(path.iter().all(|&n| !world.ruins.blocks(n)));
        }
    }
}

#[test]
fn an_older_save_that_built_on_a_ruin_keeps_what_it_built() {
    let mut world = World::new(7);
    let ring = world.ruins.all().iter().find(|r| r.kind == RuinKind::StoneRing).unwrap().clone();
    let others = world.ruins.all().len() - 1;
    // As if saved before ruins existed: a flag right in the middle of the stone ring.
    world.ruins = Ruins::default();
    world.apply(Command::PlaceFlag(ring.node)).unwrap();
    assert!(world.flag_at(ring.node).is_some());
    let loaded = World::from_bytes(&world.to_bytes()).unwrap();
    assert!(loaded.flag_at(ring.node).is_some());
    assert_eq!(loaded.ruins.all().len(), others);
    assert!(loaded.ruins.all().iter().all(|r| r.node != ring.node));
    // The ring's site stays reserved, so the other ruins don't move to fill it.
    let kept: Vec<_> = world_new_without(7, ring.node);
    assert_eq!(loaded.ruins.all().iter().map(|r| r.node).collect::<Vec<_>>(), kept);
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
