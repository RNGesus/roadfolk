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
        let wanted: Vec<_> = regions
            .all()
            .iter()
            .filter(|r| r.kind != RegionKind::Seat)
            .collect();
        assert_eq!(ruins.len(), wanted.len(), "seed {seed}");
        for (ruin, region) in ruins.iter().zip(wanted) {
            assert_eq!(ruin.region, region.id);
            assert_eq!(Some(ruin.kind), RuinKind::of(region.kind));
            assert!(
                ruin.name.ends_with(&format!(" of {}", region.root)),
                "seed {seed}: {}",
                ruin.name
            );
            assert_eq!(ruin.footprint[0], ruin.node);
            let before = ruins
                .iter()
                .take_while(|r| r.node != ruin.node)
                .filter(|r| r.kind == ruin.kind)
                .count();
            assert_eq!(
                ruin.variant as usize, before,
                "seed {seed}: repeats of a kind count up"
            );
            for &n in &ruin.footprint {
                assert_eq!(
                    world.ruins.at(n).map(|r| r.node),
                    Some(ruin.node),
                    "seed {seed}: footprints overlap"
                );
                assert!(world.map.dist(n, ruin.node) <= ruin.kind.radius());
                assert!(world.map.is_interior(n));
                assert!(
                    world.map.terrain[n as usize] == Terrain::Water
                        || world.map.object[n as usize] == Object::None
                );
            }
            assert_eq!(
                ruin.footprint.len(),
                match ruin.kind {
                    RuinKind::Shrine => 24,
                    RuinKind::StoneRing => 19,
                    _ => 7,
                }
            );
            let wet = world
                .map
                .neighbors(ruin.node)
                .filter(|&m| world.map.terrain[m as usize] == Terrain::Water)
                .count();
            match ruin.kind {
                RuinKind::HarbourLight => assert!(
                    (2..=4).contains(&wet),
                    "seed {seed}: the harbour light stands on the shore"
                ),
                _ => assert!(
                    ruin.footprint
                        .iter()
                        .all(|&n| world.map.terrain[n as usize] != Terrain::Water)
                ),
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
        assert_eq!(
            loaded.ruins,
            World::new(seed).ruins,
            "seed {seed}: forestry and building don't move ruins"
        );
        // Nothing grew, got built or paved on them meanwhile.
        for ruin in world.ruins.all() {
            for &n in &ruin.footprint {
                assert_eq!(
                    world.map.object[n as usize],
                    Object::None,
                    "seed {seed}: {}",
                    ruin.name
                );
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
            assert!(
                BuildingKind::ALL.iter().all(|&k| !world.can_place(k, n)),
                "{} at {n}",
                ruin.name
            );
        }
    }
}

#[test]
fn roads_go_around_the_shrine_yard() {
    let mut world = World::new(7);
    let shrine = world
        .ruins
        .all()
        .iter()
        .find(|r| r.kind == RuinKind::Shrine)
        .unwrap()
        .clone();
    let (x, y) = world.map.xy(shrine.node);
    // The straight route crosses the back of the yard, outside the old one-step footprint.
    let (a, b) = (world.map.node(x - 4, y - 2), world.map.node(x + 4, y - 2));
    world.apply(Command::PlaceFlag(a)).unwrap();
    world.apply(Command::PlaceFlag(b)).unwrap();
    let detour = world.find_road_path(a, b).unwrap();
    assert!(detour.iter().all(|&n| !world.ruins.blocks_road(n)));
    world.ruins = Ruins::default();
    let direct = world.find_road_path(a, b).unwrap();
    assert!(direct.iter().any(|n| shrine.footprint.contains(n)));
    assert!(direct.iter().all(|&n| world.map.dist(n, shrine.node) > 1));
    assert!(detour.len() > direct.len());
}

#[test]
fn an_older_save_that_built_in_the_shrine_yard_keeps_what_it_built() {
    let mut world = World::new(7);
    let shrine = world
        .ruins
        .all()
        .iter()
        .find(|r| r.kind == RuinKind::Shrine)
        .unwrap();
    let centre = shrine.node;
    let yard = shrine
        .footprint
        .iter()
        .copied()
        .find(|&n| {
            world.map.dist(n, centre) == 3 && world.map.terrain[n as usize] == Terrain::Grass
        })
        .expect("the shrine reserves the outer yard");
    assert!(!world.can_place_flag(yard));
    // As in an older save: a flag in the yard, well outside the old one-step footprint.
    world.ruins = Ruins::default();
    world.apply(Command::PlaceFlag(yard)).unwrap();
    let loaded = World::from_bytes(&world.to_bytes()).unwrap();
    assert!(loaded.flag_at(yard).is_some());
    let kept = world_new_without(7, centre);
    assert_eq!(
        loaded
            .ruins
            .all()
            .iter()
            .map(|r| r.node)
            .collect::<Vec<_>>(),
        kept
    );
}

#[test]
fn an_older_save_keeps_a_foresters_reserved_work_site() {
    let mut world = World::new(7);
    let target = world
        .ruins
        .all()
        .iter()
        .find(|r| r.kind == RuinKind::StoneRing)
        .unwrap()
        .node;
    let home = (0..world.map.len() as NodeId)
        .find(|&n| {
            (3..=5).contains(&world.map.dist(n, target))
                && world.can_place(BuildingKind::Forester, n)
        })
        .unwrap();
    world
        .apply(Command::PlaceBuilding(BuildingKind::Forester, home))
        .unwrap();
    let building = (world.buildings.len() - 1) as u32;

    // Save just before the forester arrives at an empty node inside the future ruin.
    world.ruins = Ruins::default();
    world.reserved[target as usize] = true;
    let from = world
        .map
        .neighbors(target)
        .find(|&n| world.map.dist(n, home) < world.map.dist(target, home))
        .unwrap();
    let mut walker = Walker::new(from);
    walker.next = Some(target);
    walker.step = STEP_TICKS - 1;
    world.buildings[building as usize].worker = Some(world.workers.len() as u32);
    world.workers.push(Worker {
        building,
        kind: BuildingKind::Forester,
        walker,
        state: WorkerState::GoingOut,
        timer: 0,
        target: Some(target),
        carrying: None,
        prey: None,
    });

    let mut loaded = World::from_bytes(&world.to_bytes()).unwrap();
    assert!(!loaded.ruins.blocks(target));
    assert!(loaded.reserved[target as usize]);
    run(&mut loaded, 45);
    assert!(matches!(
        loaded.map.object[target as usize],
        Object::Tree { .. }
    ));
    assert!(!loaded.reserved[target as usize]);
    assert_eq!(
        loaded.ruins,
        World::from_bytes(&loaded.to_bytes()).unwrap().ruins
    );
}

/// A farmer on the way to sow the tile an arch would take keeps the arch off it (#113): only
/// planting work rules out an arch, and a field sown on an arch would move it on the next load.
#[test]
fn an_older_save_keeps_a_farmers_sowing_site_off_the_arch() {
    let mut world = World::new(7);
    let target = world.ruins.hq_arch().unwrap();
    let home = (0..world.map.len() as NodeId)
        .find(|&n| {
            (3..=4).contains(&world.map.dist(n, target)) && world.can_place(BuildingKind::Farm, n)
        })
        .unwrap();
    world
        .apply(Command::PlaceBuilding(BuildingKind::Farm, home))
        .unwrap();
    let building = (world.buildings.len() - 1) as u32;

    // Save just before the farmer arrives at the empty tile, from before arches existed.
    world.ruins = Ruins::default();
    world.reserved[target as usize] = true;
    let from = world
        .map
        .neighbors(target)
        .find(|&n| world.map.dist(n, home) < world.map.dist(target, home))
        .unwrap();
    let mut walker = Walker::new(from);
    walker.next = Some(target);
    walker.step = STEP_TICKS - 1;
    world.buildings[building as usize].worker = Some(world.workers.len() as u32);
    world.workers.push(Worker {
        building,
        kind: BuildingKind::Farm,
        walker,
        state: WorkerState::GoingOut,
        timer: 0,
        target: Some(target),
        carrying: None,
        prey: None,
    });

    let mut loaded = World::from_bytes(&world.to_bytes()).unwrap();
    let arch = loaded.ruins.hq_arch();
    assert!(arch.is_some_and(|a| a != target), "{arch:?}");
    for _ in 0..200 {
        if matches!(loaded.map.object[target as usize], Object::Field { .. }) {
            break;
        }
        loaded.tick();
    }
    assert!(matches!(
        loaded.map.object[target as usize],
        Object::Field { .. }
    ));
    assert_eq!(
        loaded.ruins,
        World::from_bytes(&loaded.to_bytes()).unwrap().ruins
    );
}

/// The ruin sites of a fresh world at `seed`, leaving out the one at `node`.
fn world_new_without(seed: u64, node: NodeId) -> Vec<NodeId> {
    World::new(seed)
        .ruins
        .all()
        .iter()
        .map(|r| r.node)
        .filter(|&n| n != node)
        .collect()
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
            assert_eq!(
                got, want,
                "seed {seed}: blocking {} moved another ruin",
                blocked.name
            );
        }
    }
}

#[test]
fn the_headquarters_keeps_one_tile_clear_for_its_portal_arch() {
    for seed in 0..60 {
        let world = World::new(seed);
        let arch = world
            .ruins
            .hq_arch()
            .unwrap_or_else(|| panic!("seed {seed}: no arch tile"));
        let hq = world.buildings[world.hq as usize].node;
        let flag = world.flags[world.hq_flag() as usize].node;
        assert_eq!(world.map.dist(arch, hq), 2, "seed {seed}");
        assert!(
            world.map.dist(arch, flag) >= 2,
            "seed {seed}: the flag's neighbours stay free for roads"
        );
        assert_eq!(
            world.map.xy(arch).1.abs_diff(world.map.xy(hq).1),
            0,
            "seed {seed}: beside the headquarters"
        );
        assert!(
            world.ruins.blocks(arch) && world.ruins.at(arch).is_none(),
            "seed {seed}"
        );
        assert!(
            !world.can_place_flag(arch) && world.max_size_at(arch).is_none(),
            "seed {seed}"
        );
        // A road may pass under the arch, straight between flags on either side.
        let map = &world.map;
        let through = (0..3).find_map(|d| {
            let (a, b) = (map.neighbor(arch, d)?, map.neighbor(arch, d + 3)?);
            (world.can_place_flag(a) && world.can_place_flag(b)).then_some((a, b))
        });
        if let Some((a, b)) = through {
            let mut w = world.clone();
            w.apply(Command::PlaceFlag(a)).unwrap();
            w.apply(Command::PlaceFlag(b)).unwrap();
            assert_eq!(w.find_road_path(a, b), Some(vec![arch, b]), "seed {seed}");
        }
        // Derived, not saved: the same tile after a round trip.
        assert_eq!(
            World::from_bytes(&world.to_bytes())
                .unwrap()
                .ruins
                .hq_arch(),
            Some(arch),
            "seed {seed}"
        );
    }
}

#[test]
fn every_ruin_keeps_one_tile_clear_for_its_portal_arch_just_outside() {
    for seed in 0..60 {
        let world = World::new(seed);
        let loaded = World::from_bytes(&world.to_bytes()).unwrap();
        for (i, ruin) in world.ruins.all().iter().enumerate() {
            let arch = ruin
                .arch
                .unwrap_or_else(|| panic!("seed {seed}: no arch tile at {}", ruin.name));
            assert_eq!(
                world.map.dist(arch, ruin.node),
                ruin.kind.arch_ring(),
                "seed {seed}: {}",
                ruin.name
            );
            assert!(
                world.ruins.at(arch).is_none()
                    && world.ruins.blocks(arch)
                    && !world.ruins.blocks_road(arch)
            );
            assert!(
                !world.can_place_flag(arch) && world.max_size_at(arch).is_none(),
                "seed {seed}: {}",
                ruin.name
            );
            assert!(
                world
                    .map
                    .neighbors(arch)
                    .chain([arch])
                    .all(|n| world.map.terrain[n as usize] != Terrain::Water)
            );
            assert_ne!(world.ruins.hq_arch(), Some(arch));
            assert!(world.ruins.all()[..i].iter().all(|r| r.arch != Some(arch)));
            assert_eq!(
                loaded.ruins.all()[i].arch,
                Some(arch),
                "seed {seed}: derived, not saved"
            );
        }
    }
}

#[test]
fn an_older_save_with_a_flag_on_the_arch_tile_keeps_the_flag() {
    let mut world = World::new(7);
    let arch = world.ruins.hq_arch().unwrap();
    let hq = world.buildings[world.hq as usize].node;
    // As in a save from before the arch: a flag on its tile.
    world.ruins = Ruins::default();
    world.apply(Command::PlaceFlag(arch)).unwrap();
    let loaded = World::from_bytes(&world.to_bytes()).unwrap();
    assert!(loaded.flag_at(arch).is_some());
    let moved = loaded.ruins.hq_arch().expect("the next candidate");
    assert_ne!(moved, arch);
    assert_eq!(loaded.map.dist(moved, hq), 2);
    assert!(!loaded.can_place_flag(moved));
    assert_eq!(
        loaded.ruins.all(),
        World::new(7).ruins.all(),
        "the ruins stay where they were"
    );
}
