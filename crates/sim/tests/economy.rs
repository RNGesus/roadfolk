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
        assert_eq!(
            built.len(),
            scenario::DEMO.len(),
            "seed {seed}: all demo buildings placed and connected"
        );

        run(&mut world, 20 * 60 * 6); // six in-game minutes

        for &b in &built {
            assert!(
                world.buildings[b as usize].is_active(),
                "seed {seed}: building {b} finished"
            );
        }
        let p = world.produced;
        let (logs, planks, stones) = (p[Ware::Log], p[Ware::Plank], p[Ware::Stone]);
        assert!(logs > 5, "seed {seed}: logs produced ({logs})");
        assert!(planks > 2, "seed {seed}: planks produced ({planks})");
        assert!(stones > 2, "seed {seed}: stones produced ({stones})");
        assert_eq!(
            world.carriers.len(),
            world.roads.len(),
            "one carrier per road (no donkeys bred yet)"
        );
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
        .find(|&n| {
            world.map.dist(n, from) == 7
                && world.find_road_path(from, n).is_some_and(|p| p.len() == 7)
        })
        .expect("a reachable spot 7 steps away");
    world.apply(Command::BuildRoad { from, to }).unwrap();
    assert_eq!(world.roads.len(), 1);

    // Near the middle; the headquarters' portal arch takes no flag.
    let middle = *[3, 2, 4]
        .map(|i| world.roads[0].path[i])
        .iter()
        .find(|&&n| world.can_place_flag(n))
        .unwrap();
    world.apply(Command::PlaceFlag(middle)).unwrap();
    assert_eq!(world.roads.len(), 2);
    assert_eq!(world.carriers.len(), 2, "each half gets its own carrier");
    assert_eq!(world.roads[0].path.last(), Some(&middle));
    assert_eq!(world.roads[1].path.first(), Some(&middle));

    // A building at the far end still gets its materials over the split road.
    let site = (0..world.map.len() as NodeId).find(|&n| {
        world.map.neighbor(n, SE) == Some(to) && world.can_place(BuildingKind::Woodcutter, n)
    });
    if let Some(site) = site {
        world
            .apply(Command::PlaceBuilding(BuildingKind::Woodcutter, site))
            .unwrap();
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
            assert!(
                world.connected_to_hq(b.flag),
                "seed {seed}: {:?} at {} not connected",
                b.kind,
                b.node
            );
        }
    }
}

#[test]
fn food_and_metal_chains_produce() {
    for seed in [1, 7, 42, 99] {
        let mut world = World::new(seed);
        scenario::build_demo_economy(&mut world);
        run(&mut world, 20 * 60 * 10);
        let p = world.produced;
        for w in [
            Ware::Fish,
            Ware::Grain,
            Ware::Flour,
            Ware::Bread,
            Ware::Water,
            Ware::Coal,
            Ware::IronOre,
            Ware::Iron,
            Ware::Tools,
        ] {
            assert!(p[w] > 0, "seed {seed}: no {} made in ten minutes", w.name());
        }
    }
}

/// Place `kind` at the first spot near the headquarters where it fits and connect it.
fn place_near_hq(world: &mut World, kind: BuildingKind) -> u32 {
    scenario::auto_place(world, kind).unwrap_or_else(|| panic!("no spot for {}", kind.name()))
}

#[test]
fn keep_all_lets_a_supplied_bakery_produce_past_the_stock_target() {
    let mut world = World::new(7);
    let bakery = place_near_hq(&mut world, BuildingKind::Bakery) as usize;
    let stock = &mut world.buildings[world.hq as usize].stock;
    stock[Ware::Bread] = 16;
    stock[Ware::Flour] = 10;
    stock[Ware::Water] = 10;
    run(&mut world, 3_000);
    assert!(world.buildings[bakery].staffed && world.buildings[bakery].inputs_ready());
    assert!(world.saturated(BuildingKind::Bakery));
    assert_eq!(world.produced[Ware::Bread], 0);
    assert_eq!(world.stored()[Ware::Bread], 16);

    world
        .apply(Command::KeepAll {
            ware: Ware::Bread,
            on: true,
        })
        .unwrap();
    run(&mut world, 600);
    assert!(world.stored()[Ware::Bread] > 16);
    assert!(!world.saturated(BuildingKind::Bakery));

    world
        .apply(Command::KeepAll {
            ware: Ware::Bread,
            on: false,
        })
        .unwrap();
    assert!(world.saturated(BuildingKind::Bakery));
    run(&mut world, 200); // Let the cycle already in progress finish.
    let made = world.produced[Ware::Bread];
    run(&mut world, 300);
    assert!(world.buildings[bakery].inputs_ready());
    assert_eq!(world.produced[Ware::Bread], made);
}

#[test]
fn building_materials_cannot_be_toggled() {
    let mut world = World::new(7);
    for ware in [Ware::Log, Ware::Plank, Ware::Stone] {
        for on in [false, true] {
            assert!(world.apply(Command::KeepAll { ware, on }).is_err());
            assert!(world.keeps_all(ware));
        }
    }
}

/// A Bakery next to the headquarters with flour and water to spare and 16 Bread in store.
fn supplied_bakery(seed: u64) -> (World, usize) {
    let mut world = World::new(seed);
    let bakery = place_near_hq(&mut world, BuildingKind::Bakery) as usize;
    let stock = &mut world.buildings[world.hq as usize].stock;
    stock[Ware::Bread] = 16;
    stock[Ware::Flour] = 40;
    stock[Ware::Water] = 40;
    run(&mut world, 3_000);
    assert!(world.buildings[bakery].staffed && world.buildings[bakery].inputs_ready());
    (world, bakery)
}

#[test]
fn a_numeric_stock_target_pauses_and_resumes_producers() {
    let (mut world, bakery) = supplied_bakery(7);
    assert!(
        world.saturated(BuildingKind::Bakery),
        "16 Bread meets the default target"
    );
    assert_eq!(world.produced[Ware::Bread], 0);

    // A higher target lets the Bakery bake until the warehouses hold that many.
    world
        .apply(Command::SetStockTarget {
            ware: Ware::Bread,
            target: 20,
        })
        .unwrap();
    assert_eq!(world.stock_target[Ware::Bread], 20);
    assert!(!world.keeps_all(Ware::Bread));
    run(&mut world, 3_000);
    let stored = world.stored()[Ware::Bread];
    assert!(
        (20..=20 + OUTPUT_CAP as u32).contains(&stored),
        "stopped near the target, {stored} in store"
    );
    assert!(world.saturated(BuildingKind::Bakery));
    let made = world.produced[Ware::Bread];
    assert!(made >= 4, "baked up to the target ({made})");
    run(&mut world, 600);
    assert_eq!(world.produced[Ware::Bread], made, "paused at the target");
    assert!(
        world.buildings[bakery].inputs_ready(),
        "paused with inputs ready"
    );

    // Raising it resumes baking; zero stops it however little is in store.
    world
        .apply(Command::SetStockTarget {
            ware: Ware::Bread,
            target: 30,
        })
        .unwrap();
    run(&mut world, 1_500);
    assert!(
        world.produced[Ware::Bread] > made,
        "resumed after raising the target"
    );
    world
        .apply(Command::SetStockTarget {
            ware: Ware::Bread,
            target: 0,
        })
        .unwrap();
    world.buildings[world.hq as usize].stock[Ware::Bread] = 0;
    run(&mut world, 300); // Let the cycle in progress finish and the bread reach store.
    let made = world.produced[Ware::Bread];
    world.buildings[world.hq as usize].stock[Ware::Bread] = 0;
    run(&mut world, 1_500);
    assert_eq!(
        world.produced[Ware::Bread],
        made,
        "a target of 0 keeps the Bakery paused"
    );
    assert!(world.saturated(BuildingKind::Bakery));
}

#[test]
fn stock_targets_are_checked_and_replace_keep_all() {
    let mut world = World::new(7);
    for ware in [Ware::Log, Ware::Plank, Ware::Stone] {
        assert!(
            world
                .apply(Command::SetStockTarget { ware, target: 5 })
                .is_err()
        );
        assert!(world.keeps_all(ware));
    }
    assert!(
        world
            .apply(Command::SetStockTarget {
                ware: Ware::Fish,
                target: MAX_STOCK_TARGET + 1
            })
            .is_err()
    );
    assert_eq!(
        world.stock_target[Ware::Fish],
        STOCK_TARGET,
        "a refused target changes nothing"
    );
    world
        .apply(Command::SetStockTarget {
            ware: Ware::Fish,
            target: MAX_STOCK_TARGET,
        })
        .unwrap();
    assert_eq!(world.stock_target[Ware::Fish], MAX_STOCK_TARGET);

    // A number turns Keep all off; Keep all on and off again goes back to the default.
    world
        .apply(Command::KeepAll {
            ware: Ware::Meat,
            on: true,
        })
        .unwrap();
    world
        .apply(Command::SetStockTarget {
            ware: Ware::Meat,
            target: 3,
        })
        .unwrap();
    assert!(!world.keeps_all(Ware::Meat));
    assert_eq!(world.stock_target[Ware::Meat], 3);
    world
        .apply(Command::KeepAll {
            ware: Ware::Meat,
            on: true,
        })
        .unwrap();
    world
        .apply(Command::KeepAll {
            ware: Ware::Meat,
            on: false,
        })
        .unwrap();
    assert_eq!(world.stock_target[Ware::Meat], STOCK_TARGET);
}

#[test]
fn stock_target_commands_replay_deterministically() {
    let play = |targets: &[(Ware, u32)]| {
        let mut world = World::new(42);
        scenario::build_demo_economy(&mut world);
        run(&mut world, 3_000);
        for &(ware, target) in targets {
            world
                .apply(Command::SetStockTarget { ware, target })
                .unwrap();
        }
        run(&mut world, 6_000);
        world
    };
    let targets = [
        (Ware::Fish, 2),
        (Ware::Water, 40),
        (Ware::Coal, 0),
        (Ware::Tools, 25),
    ];
    let (a, b) = (play(&targets), play(&targets));
    assert_eq!(
        a.to_bytes(),
        b.to_bytes(),
        "the same commands give the same world"
    );
    let plain = play(&[]);
    assert_ne!(
        a.checksum(),
        plain.checksum(),
        "the targets changed what was made"
    );
    assert_ne!(a.produced, plain.produced);
}

#[test]
fn workers_need_tools() {
    let mut world = World::new(5);
    let hq = world.hq as usize;
    world.buildings[hq].stock[Ware::Tools] = 0;
    let cutter = place_near_hq(&mut world, BuildingKind::Woodcutter) as usize;
    let well = place_near_hq(&mut world, BuildingKind::Well) as usize;
    run(&mut world, 3_000);
    assert!(world.buildings[cutter].is_active() && world.buildings[well].is_active());
    assert!(
        !world.buildings[cutter].staffed,
        "a woodcutter can't start without an axe"
    );
    assert!(
        world.buildings[well].staffed,
        "drawing water needs no tools"
    );

    world.buildings[hq].stock[Ware::Tools] = 1;
    run(&mut world, 1_500);
    assert!(
        world.buildings[cutter].staffed,
        "the delivered tools let the woodcutter start"
    );
}

#[test]
fn large_buildings_and_mines_take_their_ground() {
    let mut world = World::new(11);
    let farm = place_near_hq(&mut world, BuildingKind::Farm) as usize;
    let node = world.buildings[farm].node;
    for n in world.footprint(Size::Large, node) {
        assert_eq!(
            world.map.object[n as usize],
            Object::Building(farm as u32),
            "large footprint is covered"
        );
    }
    let mine = place_near_hq(&mut world, BuildingKind::GraniteMine) as usize;
    assert_eq!(
        world.map.terrain[world.buildings[mine].node as usize],
        Terrain::Mountain
    );
    let grass = (0..world.map.len() as NodeId)
        .find(|&n| world.can_place(BuildingKind::Woodcutter, n))
        .unwrap();
    assert!(
        world
            .apply(Command::PlaceBuilding(BuildingKind::CoalMine, grass))
            .is_err(),
        "no mines on grass"
    );
}

#[test]
fn mines_eat_food_and_deplete_deposits() {
    let mut world = World::new(42);
    let hq = world.hq as usize;
    let mine = place_near_hq(&mut world, BuildingKind::CoalMine) as usize;
    let node = world.buildings[mine].node;
    let before = world.deposit_left(node, Deposit::Coal);
    let food: u32 = FOOD.iter().map(|&w| world.buildings[hq].stock[w]).sum();
    run(&mut world, 20 * 60 * 4);
    let mined = world.produced[Ware::Coal];
    assert!(mined > 0, "the mine produced coal");
    assert_eq!(
        world.deposit_left(node, Deposit::Coal),
        before - mined - world.buildings[mine].work_timer.min(1)
    );
    let food_left: u32 = FOOD
        .iter()
        .map(|&w| world.stored()[w] + world.buildings[mine].stock[w])
        .sum();
    assert!(food_left < food, "miners ate");
}

#[test]
fn busy_roads_get_donkeys() {
    let mut world = World::new(42);
    let hq = world.hq as usize;
    world.buildings[hq].stock[Ware::Donkey] = 3;
    scenario::build_demo_economy(&mut world);
    run(&mut world, 20 * 60 * 6);
    let donkeys = world.carriers.iter().filter(|c| c.donkey).count();
    assert!(donkeys > 0, "some road got busy enough for a donkey");
    assert_crewed(&world);
}

#[test]
fn splitting_a_road_keeps_its_donkey() {
    let mut world = World::new(3);
    let hq = world.hq as usize;
    world.buildings[hq].stock[Ware::Donkey] = 1;
    let from = world.flags[world.hq_flag() as usize].node;
    let to = (0..world.map.len() as NodeId)
        .find(|&n| {
            world.map.dist(n, from) == 7
                && world.find_road_path(from, n).is_some_and(|p| p.len() == 7)
        })
        .expect("a reachable spot 7 steps away");
    world.apply(Command::BuildRoad { from, to }).unwrap();
    world.roads[0].load = DONKEY_LOAD * 2; // pretend it has been busy
    run(&mut world, 400);
    assert!(
        world.roads[0].donkey.is_some(),
        "the busy road got the donkey"
    );
    assert_eq!(world.stored()[Ware::Donkey], 0);
    assert_crewed(&world);

    // Near the middle; the headquarters' portal arch takes no flag.
    let middle = *[3, 2, 4]
        .map(|i| world.roads[0].path[i])
        .iter()
        .find(|&&n| world.can_place_flag(n))
        .unwrap();
    world.apply(Command::PlaceFlag(middle)).unwrap();
    assert_eq!(world.roads.len(), 2);
    assert_eq!(world.carriers.iter().filter(|c| c.donkey).count(), 1);
    assert_crewed(&world);
    run(&mut world, 1_000);
    assert_crewed(&world);
}

fn assert_crewed(world: &World) {
    for (i, r) in world.roads.iter().enumerate() {
        let c = &world.carriers[r.carrier as usize];
        assert!(c.road == i as u32 && !c.donkey, "road {i} has its carrier");
        if let Some(d) = r.donkey {
            let d = &world.carriers[d as usize];
            assert!(
                d.road == i as u32 && d.donkey,
                "road {i}'s donkey belongs to it"
            );
        }
    }
}
