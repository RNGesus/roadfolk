//! Map sizes for new games (#21): 64, 96 and 128 nodes a side. Every size keeps the same start
//! (flat core, ore mountain, lake), six regions and five ruins of four kinds (#17); the ruins
//! spread out with the map.
use sim::pods;
use sim::*;

const LARGER: [u32; 2] = [96, 128];

fn run(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        world.tick();
    }
}

#[test]
fn the_default_size_makes_the_world_new_has_always_made() {
    assert!(World::MAP_SIZES.contains(&World::DEFAULT_MAP_SIZE));
    for seed in [3, 7, 42] {
        assert_eq!(
            World::with_size(seed, World::DEFAULT_MAP_SIZE).to_bytes(),
            World::new(seed).to_bytes()
        );
    }
}

#[test]
fn the_same_seed_and_size_give_the_same_world() {
    for size in World::MAP_SIZES {
        for seed in [3, 42] {
            let (mut a, mut b) = (World::with_size(seed, size), World::with_size(seed, size));
            assert_eq!((a.map.w, a.map.h), (size, size));
            assert_eq!(a.to_bytes(), b.to_bytes(), "size {size} seed {seed}");
            assert_eq!(a.regions(), b.regions());
            assert_eq!(a.ruins, b.ruins);
            for w in [&mut a, &mut b] {
                scenario::build_demo_economy(w);
                run(w, 2_000);
            }
            assert_eq!(
                a.checksum(),
                b.checksum(),
                "size {size} seed {seed}: plays on alike"
            );
        }
    }
}

#[test]
fn every_size_has_six_regions_and_five_ruins_of_four_kinds() {
    use RegionKind::*;

    for size in World::MAP_SIZES {
        for seed in 0..16 {
            let world = World::with_size(seed, size);
            let (map, regions) = (&world.map, world.regions());
            let at = format!("size {size} seed {seed}");
            assert_eq!(regions.all().len(), 6, "{at}");
            assert_eq!(
                regions
                    .get(regions.at(world.buildings[world.hq as usize].node))
                    .kind,
                Seat,
                "{at}"
            );
            for kind in [Lakeshore, Highland, Woodland, Meadow] {
                assert!(
                    regions.all().iter().any(|r| r.kind == kind),
                    "{at}: no {kind:?}"
                );
            }
            for r in regions.all() {
                let area = (0..map.len() as NodeId)
                    .filter(|&n| regions.at(n) == r.id)
                    .count();
                assert!(area >= 20, "{at}: {} only has {area} nodes", r.name);
            }
            let ruins = world.ruins.all();
            assert_eq!(ruins.len(), 5, "{at}");
            for kind in RuinKind::ALL {
                assert!(ruins.iter().any(|r| r.kind == kind), "{at}: no {kind:?}");
            }
            for (i, ruin) in ruins.iter().enumerate() {
                let region = regions.get(ruin.region);
                assert_eq!(
                    Some(ruin.kind),
                    RuinKind::of(region.kind),
                    "{at}: {}",
                    ruin.name
                );
                assert!(
                    ruins[..i].iter().all(|r| r.region != ruin.region),
                    "{at}: one ruin per region"
                );
                assert!(
                    ruin.footprint.iter().all(|&n| map.is_interior(n)
                        && world.ruins.at(n).map(|r| r.node) == Some(ruin.node))
                );
            }
            assert!(world.ruins.hq_arch().is_some(), "{at}");
        }
    }
}

/// As on the default map, a few seeds in a few hundred have a ruin with no tile for its portal
/// arch: 678, 734 and 922 at 64, 478 at 96, 0, 100, 242 and 705 at 128. These seeds are clear.
#[test]
fn ruins_on_larger_maps_keep_a_tile_for_their_portal_arch() {
    for size in LARGER {
        for seed in 1..=24 {
            let world = World::with_size(seed, size);
            for ruin in world.ruins.all() {
                let arch = ruin.arch.unwrap_or_else(|| {
                    panic!("size {size} seed {seed}: no arch tile at {}", ruin.name)
                });
                assert_eq!(world.map.dist(arch, ruin.node), ruin.kind.arch_ring());
                assert!(!world.can_place_flag(arch) && world.max_size_at(arch).is_none());
            }
        }
    }
}

#[test]
fn every_size_has_the_same_start() {
    for size in World::MAP_SIZES {
        for seed in 0..12 {
            let world = World::with_size(seed, size);
            let map = &world.map;
            let at = format!("size {size} seed {seed}");
            let centre = map.node(size / 2, size / 2);
            assert!(
                map.dist(world.buildings[world.hq as usize].node, centre) <= 2,
                "{at}: the headquarters stands in the middle"
            );
            let near = |r: u32| (0..map.len() as NodeId).filter(move |&n| map.dist(n, centre) <= r);
            // The flat core.
            for n in near(5) {
                let i = n as usize;
                assert_eq!(
                    (map.terrain[i], map.height[i]),
                    (Terrain::Grass, map.height[centre as usize]),
                    "{at}: {:?}",
                    map.xy(n)
                );
            }
            // The start mountain (12 steps out, all four deposits within 3 of its top) and the lake (10 out).
            for kind in [
                Deposit::Coal,
                Deposit::Iron,
                Deposit::Gold,
                Deposit::Granite,
            ] {
                assert!(
                    near(15).any(|n| map.terrain[n as usize] == Terrain::Mountain
                        && map.resource[n as usize].kind == kind),
                    "{at}: no {kind:?}"
                );
            }
            assert!(
                near(13).any(|n| map.resource[n as usize].kind == Deposit::Fish),
                "{at}: no fishing lake"
            );
        }
    }
}

/// Over land (roads go round water and ruins, trees can be felled), the headquarters reaches
/// every ruin on seeds 1–60 but for a few cut off by water. On the default map these are the
/// ruins `the_walk_graph_reaches_every_ruin_not_cut_off_by_water` in the game lists.
#[test]
fn ruins_are_reachable_over_land_on_every_size() {
    let expected: [(u32, &[(u64, usize)]); 3] = [
        (
            64,
            &[
                (30, 4),
                (31, 0),
                (31, 4),
                (40, 0),
                (41, 0),
                (46, 0),
                (46, 3),
                (47, 0),
                (47, 3),
            ],
        ),
        (96, &[]),
        (128, &[(10, 4), (11, 4), (20, 0), (21, 0)]),
    ];
    for (size, water_locked) in expected {
        let mut cut_off = Vec::new();
        for seed in 1..=60 {
            let world = World::with_size(seed, size);
            let map = &world.map;
            let start = world.flags[world.hq_flag() as usize].node;
            let mut seen = vec![false; map.len()];
            seen[start as usize] = true;
            let mut todo = vec![start];
            while let Some(n) = todo.pop() {
                for m in map.neighbors(n) {
                    let i = m as usize;
                    if !seen[i] && map.terrain[i] != Terrain::Water && !world.ruins.blocks_road(m) {
                        seen[i] = true;
                        todo.push(m);
                    }
                }
            }
            for (i, ruin) in world.ruins.all().iter().enumerate() {
                if !world
                    .nodes_within(ruin.node, ruin.kind.radius() + 1)
                    .iter()
                    .any(|&n| seen[n as usize])
                {
                    cut_off.push((seed, i));
                }
            }
        }
        assert_eq!(cut_off, water_locked, "size {size}");
    }
}

/// Finds the ruin at `ruin` and stakes a dig site beside it where one road from the headquarters
/// reaches its flag, and builds that road with a flag every few steps. `None` if no road can.
fn stake(world: &mut World, ruin: NodeId) -> Option<u32> {
    let r = world.ruins.at(ruin).unwrap().clone();
    let hq_flag = world.flags[world.hq_flag() as usize].node;
    for n in world.nodes_within(ruin, r.kind.radius() + DIG_REACH) {
        let mut trial = world.clone();
        trial.apply(Command::DiscoverRuin(ruin)).unwrap();
        if trial
            .apply(Command::PlaceBuilding(BuildingKind::DigSite, n))
            .is_err()
        {
            continue;
        }
        let site = trial.buildings.len() as u32 - 1;
        let flag = trial.flags[trial.buildings[site as usize].flag as usize].node;
        if trial
            .apply(Command::BuildRoad {
                from: hq_flag,
                to: flag,
            })
            .is_err()
        {
            continue;
        }
        let path = trial.roads.last().unwrap().path.clone();
        let mut last = 0;
        for (i, &p) in path.iter().enumerate().take(path.len() - 2) {
            if i >= last + 3 && trial.can_place_flag(p) {
                trial.apply(Command::PlaceFlag(p)).unwrap();
                last = i;
            }
        }
        *world = trial;
        return Some(site);
    }
    None
}

#[test]
fn a_dig_on_the_largest_map_saves_mid_dig_and_opens_its_portal() {
    let mut world = World::with_size(7, 128);
    let hq = world.buildings[world.hq as usize].node;
    let mut ruins: Vec<NodeId> = world.ruins.all().iter().map(|r| r.node).collect();
    ruins.sort_by_key(|&n| (world.map.dist(n, hq), n));
    // The nearest ruin one road reaches.
    let (ruin, site) = ruins
        .into_iter()
        .find_map(|n| Some((n, stake(&mut world, n)?)))
        .expect("a ruin one road reaches");
    assert_eq!(
        world.map.dist(ruin, hq),
        36,
        "a long road, relayed by flags"
    );
    run(&mut world, 300);
    let bytes = world.to_bytes();
    let mut loaded = World::from_bytes(&bytes).unwrap();
    assert_eq!((loaded.map.w, loaded.map.h), (128, 128));
    assert_eq!(
        (loaded.checksum(), &loaded.ruins, &loaded.found),
        (world.checksum(), &world.ruins, &world.found)
    );
    assert_eq!(loaded.regions(), world.regions());
    for w in [&mut world, &mut loaded] {
        for _ in 0..20_000 {
            if w.buildings[site as usize].digs_done() >= 1 {
                break;
            }
            w.tick();
        }
        assert_eq!(w.portals(), [Portal::Headquarters(hq), Portal::Ruin(ruin)]);
    }
    assert_eq!(
        loaded.checksum(),
        world.checksum(),
        "the loaded game played on as the saved one"
    );
}

/// The bread-pod planner (`docs/live-steering.md`) on a larger map: the plan fits, and building it
/// as the scouts do keeps both Bakeries running for its streak.
#[test]
fn the_bread_pod_planner_fits_on_larger_maps() {
    for size in LARGER {
        let world = World::with_size(7, size);
        let plan = pods::plan(&world).expect("a plan");
        assert!(plan.fits, "size {size}: {:?}", plan.reason);
        let mut world = world;
        world
            .apply(Command::KeepAll {
                ware: Ware::Bread,
                on: true,
            })
            .unwrap();
        let built = pods::build(
            &mut world,
            [plan.pods[0].hub, plan.pods[1].hub],
            Some(&plan.pods),
        )
        .unwrap();
        assert_eq!(built, plan.pods, "size {size}");
        let bakeries: Vec<_> = (0..world.buildings.len())
            .filter(|&i| world.buildings[i].kind == BuildingKind::Bakery)
            .collect();
        let (mut streak, mut best) = (0, 0);
        for _ in 0..pods::TRIAL_LIMIT {
            world.tick();
            streak = if bakeries
                .iter()
                .all(|&i| pods::bakery_running(&world.buildings[i]))
            {
                streak + 1
            } else {
                0
            };
            best = best.max(streak);
            if best >= pods::TRIAL_STREAK {
                break;
            }
        }
        assert!(
            best >= pods::TRIAL_STREAK,
            "size {size}: both Bakeries ran at most {best} ticks without a pause"
        );
    }
}
