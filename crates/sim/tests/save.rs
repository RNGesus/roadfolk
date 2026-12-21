use sim::save::{DEPOSITS, FORMAT, LoadError, MAX_HEIGHT};
use sim::*;

fn run(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        world.tick();
    }
}

/// A busy world: the demo economy a few minutes in (carriers on the way, goods on flags, workers out).
fn busy(seed: u64) -> World {
    let mut world = World::new(seed);
    scenario::build_demo_economy(&mut world);
    run(&mut world, 20 * 60 * 4 + 7);
    world
}

#[test]
fn a_loaded_world_continues_exactly_like_the_saved_one() {
    for seed in [3, 42] {
        let mut original = busy(seed);
        let bytes = original.to_bytes();
        let mut loaded = World::from_bytes(&bytes).expect("loads");
        assert_eq!(
            loaded.to_bytes(),
            bytes,
            "seed {seed}: loading and saving again gives the same bytes"
        );
        assert_eq!(loaded.checksum(), original.checksum());
        assert_eq!(loaded.seed, seed);

        // Player input after loading behaves the same too.
        for w in [&mut original, &mut loaded] {
            let _ = scenario::auto_place(w, BuildingKind::Storehouse);
        }
        run(&mut original, 3_000);
        run(&mut loaded, 3_000);
        assert_eq!(
            loaded.to_bytes(),
            original.to_bytes(),
            "seed {seed}: same state 3000 ticks later"
        );
    }
}

#[test]
fn growth_tracks_tile_edits_and_resumes_at_the_same_age_after_loading() {
    let mut world = World::new(7);
    world.tick(); // No young plants yet.
    let mut trees = world
        .map
        .object
        .iter()
        .enumerate()
        .filter_map(|(i, o)| matches!(o, Object::Tree { .. }).then_some(i));
    let (a, b) = (trees.next().unwrap(), trees.next().unwrap());
    world.map.object[a] = Object::Tree {
        age: TREE_MATURE - 3,
    };
    world.map.object[b] = Object::Field {
        age: GRAIN_RIPE - 2,
    };
    world.tick();
    assert_eq!(
        world.map.object[a],
        Object::Tree {
            age: TREE_MATURE - 2
        }
    );
    assert_eq!(
        world.map.object[b],
        Object::Field {
            age: GRAIN_RIPE - 1
        }
    );

    let mut loaded = World::from_bytes(&world.to_bytes()).unwrap();
    for _ in 0..3 {
        world.tick();
        loaded.tick();
        assert_eq!(world.to_bytes(), loaded.to_bytes());
    }
    assert_eq!(loaded.map.object[a], Object::Tree { age: TREE_MATURE });
    assert_eq!(loaded.map.object[b], Object::Field { age: GRAIN_RIPE });

    loaded.map.object[a] = Object::Field { age: 0 };
    loaded.tick();
    assert_eq!(loaded.map.object[a], Object::Field { age: 1 });
    loaded.map.object[a] = Object::None;
    loaded.tick();
    assert_eq!(loaded.map.object[a], Object::None);
}

#[test]
fn a_fresh_world_round_trips() {
    let world = World::new(7);
    let loaded = World::from_bytes(&world.to_bytes()).unwrap();
    assert_eq!(loaded.checksum(), world.checksum());
    assert_eq!(loaded.map.terrain, world.map.terrain);
    assert_eq!(loaded.map.height, world.map.height);
}

#[test]
fn keep_all_round_trips_in_the_existing_stock_targets() {
    let mut world = World::new(7);
    let original = world.to_bytes();
    world
        .apply(Command::KeepAll {
            ware: Ware::Bread,
            on: true,
        })
        .unwrap();
    let mut loaded = World::from_bytes(&world.to_bytes()).unwrap();
    for ware in Ware::ALL {
        assert_eq!(
            loaded.keeps_all(ware),
            matches!(ware, Ware::Log | Ware::Plank | Ware::Stone | Ware::Bread)
        );
    }
    loaded
        .apply(Command::KeepAll {
            ware: Ware::Bread,
            on: false,
        })
        .unwrap();
    assert_eq!(loaded.to_bytes(), original);
}

#[test]
fn numeric_stock_targets_round_trip() {
    let mut world = busy(42);
    world
        .apply(Command::SetStockTarget {
            ware: Ware::Bread,
            target: 5,
        })
        .unwrap();
    world
        .apply(Command::SetStockTarget {
            ware: Ware::Fish,
            target: 0,
        })
        .unwrap();
    world
        .apply(Command::SetStockTarget {
            ware: Ware::Tools,
            target: MAX_STOCK_TARGET,
        })
        .unwrap();
    world
        .apply(Command::KeepAll {
            ware: Ware::Meat,
            on: true,
        })
        .unwrap();
    let bytes = world.to_bytes();
    let mut loaded = World::from_bytes(&bytes).expect("loads");
    assert_eq!(loaded.to_bytes(), bytes);
    assert_eq!(loaded.stock_target, world.stock_target);
    assert_eq!(
        (
            loaded.stock_target[Ware::Bread],
            loaded.stock_target[Ware::Fish]
        ),
        (5, 0)
    );
    assert!(loaded.keeps_all(Ware::Meat));
    run(&mut world, 2_000);
    run(&mut loaded, 2_000);
    assert_eq!(
        loaded.to_bytes(),
        world.to_bytes(),
        "the loaded world keeps to the same targets"
    );
}

#[test]
fn damaged_or_foreign_data_is_refused() {
    let bytes = busy(5).to_bytes();
    assert_eq!(World::from_bytes(b"hello").err(), Some(LoadError::NotASave));
    assert_eq!(World::from_bytes(&[]).err(), Some(LoadError::NotASave));

    let mut other = bytes.clone();
    other[7..11].copy_from_slice(&(FORMAT + 1).to_le_bytes());
    assert_eq!(
        World::from_bytes(&other).err(),
        Some(LoadError::Version(FORMAT + 1))
    );

    let mut flipped = bytes.clone();
    let mid = bytes.len() / 2;
    flipped[mid] ^= 0x10;
    assert!(matches!(
        World::from_bytes(&flipped),
        Err(LoadError::Corrupt(_))
    ));

    for cut in [20, bytes.len() / 3, bytes.len() - 1] {
        assert!(World::from_bytes(&bytes[..cut]).is_err(), "cut at {cut}");
    }
}

#[test]
fn saves_are_compact() {
    let bytes = busy(42).to_bytes();
    assert!(bytes.len() < 64 * 1024, "{} bytes", bytes.len());
}

/// Saved by f240d52, before flags had queues: a settlement with Keep all on, 12,000 ticks in, with
/// four carriers standing at full flags (see `flag_queue.rs`).
const BEFORE_QUEUES: &[u8] = include_bytes!("fixtures/jammed-flags-f240d52.rfworld");

fn standing_at_full_flags(world: &World) -> usize {
    let waiting = |c: &&Carrier| match c.job {
        CarrierJob::Deliver { end } => {
            let f = world.roads[c.road as usize].ends[end] as usize;
            !c.walker.is_moving()
                && c.carrying.is_some()
                && world.flags[f].goods.len() >= FLAG_CAPACITY
        }
        _ => false,
    };
    world.carriers.iter().filter(waiting).count()
}

/// The world loaded from `BEFORE_QUEUES`, run until carriers are queued.
fn queued() -> World {
    let mut world = World::from_bytes(BEFORE_QUEUES).unwrap();
    world.tick();
    assert!(world.flags.iter().any(|f| !f.waiting.is_empty()));
    world
}

#[test]
fn a_save_from_before_flag_queues_loads_and_its_waiting_carriers_queue_up() {
    assert_eq!(World::format_of(BEFORE_QUEUES), Some(FORMAT));
    let mut world = World::from_bytes(BEFORE_QUEUES).expect("an old save loads");
    assert_eq!(world.tick, 12_000);
    assert_eq!(standing_at_full_flags(&world), 4);
    assert!(
        world.flags.iter().all(|f| f.waiting.is_empty()),
        "old saves have no queues"
    );
    // Its stock targets are the old two settings: the default, or Keep all (the bread chain and
    // building materials).
    for ware in Ware::ALL {
        let kept = ware.always_kept()
            || matches!(ware, Ware::Grain | Ware::Flour | Ware::Water | Ware::Bread);
        assert_eq!(
            world.stock_target[ware],
            if kept { u32::MAX } else { STOCK_TARGET },
            "{}",
            ware.name()
        );
    }
    assert_eq!(
        world.to_bytes(),
        BEFORE_QUEUES,
        "with no queues, a world saves exactly as before"
    );

    // On their next update the waiting carriers join the queues of their flags.
    world.tick();
    let queued: usize = world.flags.iter().map(|f| f.waiting.len()).sum();
    assert_eq!(queued, standing_at_full_flags(&world));
    assert!(queued > 0);
    for _ in 0..3_000 {
        world.tick();
    }
    assert!(world.produced[Ware::Bread] > 0);
}

#[test]
fn flag_queues_round_trip() {
    let mut original = queued();
    let bytes = original.to_bytes();
    assert!(bytes.len() > BEFORE_QUEUES.len(), "the queues are stored");
    let mut loaded = World::from_bytes(&bytes).expect("loads");
    assert_eq!(loaded.to_bytes(), bytes);
    assert_eq!(loaded.checksum(), original.checksum());
    for (a, b) in loaded.flags.iter().zip(&original.flags) {
        assert_eq!(a.waiting, b.waiting);
    }
    run(&mut original, 3_000);
    run(&mut loaded, 3_000);
    assert_eq!(
        loaded.to_bytes(),
        original.to_bytes(),
        "same state 3000 ticks later"
    );
}

#[test]
fn a_queue_naming_a_carrier_that_is_not_waiting_there_is_refused() {
    let mut world = queued();
    let f = world
        .flags
        .iter()
        .position(|f| !f.waiting.is_empty())
        .unwrap();
    let idle = world
        .carriers
        .iter()
        .position(|c| c.carrying.is_none())
        .unwrap() as u32;
    world.flags[f].waiting.push(idle);
    assert_eq!(
        World::from_bytes(&world.to_bytes()).err(),
        Some(LoadError::Corrupt("flag queue"))
    );

    let mut world = queued();
    let f = world
        .flags
        .iter()
        .position(|f| !f.waiting.is_empty())
        .unwrap();
    let again = world.flags[f].waiting[0];
    world.flags[f].waiting.push(again);
    assert_eq!(
        World::from_bytes(&world.to_bytes()).err(),
        Some(LoadError::Corrupt("flag queue"))
    );
}

/// Saves store wares, building kinds and deposits by their position in these lists, as they were in
/// format 1 (#16). New entries may go at the end; anything else changes what old saves mean.
#[test]
fn enum_tables_only_grow_at_the_end() {
    const WARES: [&str; 20] = [
        "Log", "Plank", "Stone", "Tools", "Grain", "Flour", "Water", "Bread", "Fish", "Meat",
        "Pig", "Beer", "Coal", "IronOre", "Iron", "Gold", "Coin", "Sword", "Shield", "Donkey",
    ];
    const KINDS: [&str; 25] = [
        "Headquarters",
        "Storehouse",
        "Woodcutter",
        "Forester",
        "Quarry",
        "Sawmill",
        "Fisher",
        "Hunter",
        "Well",
        "Farm",
        "Mill",
        "Bakery",
        "PigFarm",
        "Slaughterhouse",
        "Brewery",
        "DonkeyBreeder",
        "CoalMine",
        "IronMine",
        "GoldMine",
        "GraniteMine",
        "IronSmelter",
        "Toolmaker",
        "Armory",
        "Mint",
        "WorksOffice",
    ];
    const DEPOSIT_NAMES: [&str; 6] = ["None", "Fish", "Coal", "Iron", "Gold", "Granite"];
    fn check(table: &str, pinned: &[&str], now: Vec<String>) {
        assert!(
            now.len() >= pinned.len() && now.iter().zip(pinned).all(|(a, b)| a == b),
            "{table} no longer starts with the format-1 list: append at the end, or raise FORMAT and add a reader (#16)\n\
             format 1: {pinned:?}\nnow:      {now:?}"
        );
    }
    check(
        "Ware::ALL",
        &WARES,
        Ware::ALL.iter().map(|w| format!("{w:?}")).collect(),
    );
    check(
        "BuildingKind::ALL",
        &KINDS,
        BuildingKind::ALL.iter().map(|k| format!("{k:?}")).collect(),
    );
    check(
        "DEPOSITS",
        &DEPOSIT_NAMES,
        DEPOSITS.iter().map(|d| format!("{d:?}")).collect(),
    );
}

/// Found by `a_loaded_world_plays_on_like_the_saved_one` in `tests/properties.rs` (#100): the
/// granite mine uses up the deposit at (19, 32). Ruins used to score sites on the deposits left at
/// saving, so the loaded world placed the Watchtower a row north.
#[test]
fn a_mined_out_deposit_keeps_the_ruins_where_they_were() {
    let mut world = World::new(12_074_216_824_954_520_014);
    let granite = world.map.node(19, 32) as usize;
    assert_eq!(world.map.resource[granite].kind, Deposit::Granite);
    scenario::auto_place(&mut world, BuildingKind::GraniteMine).expect("a granite mine fits");
    run(&mut world, 1_085);
    assert_eq!(world.map.resource[granite], Resource::NONE, "mined out");
    let loaded = World::from_bytes(&world.to_bytes()).expect("loads");
    assert_eq!(loaded.ruins.all(), world.ruins.all());
    assert_eq!(loaded.ruins.hq_arch(), world.ruins.hq_arch());
}

/// Mines only use deposits up, so ruins are sited on the deposits the map was generated with
/// (#100). With every ore, coal and granite deposit gone, each world still loads with the ruins
/// and arches it started with.
#[test]
fn ruins_stay_put_when_every_deposit_is_mined_out() {
    for seed in 0..12 {
        let mut world = World::new(seed);
        for r in world.map.resource.iter_mut() {
            if r.kind != Deposit::Fish {
                *r = Resource::NONE;
            }
        }
        let loaded = World::from_bytes(&world.to_bytes()).expect("loads");
        assert_eq!(loaded.ruins, world.ruins, "seed {seed}");
    }
}

/// A new world on a `size` map, cut down to its top-left `w` × `h` nodes. It keeps only the
/// headquarters and its flag (no animals), so every node it refers to is renumbered for the new width.
fn cropped(size: u32, w: u32, h: u32) -> World {
    let mut world = World::with_size(0, size);
    world.animals.clear();
    assert_eq!((world.flags.len(), world.buildings.len()), (1, 1));
    assert!(world.roads.is_empty() && world.carriers.is_empty() && world.workers.is_empty());
    let old = world.map.w;
    let kept: Vec<usize> = (0..world.map.len())
        .filter(|&i| (i as u32 % old) < w && (i as u32 / old) < h)
        .collect();
    let renumber = |n: NodeId| {
        let (x, y) = (n % old, n / old);
        assert!(x < w && y < h, "node {n} is cut off");
        y * w + x
    };
    world.flags[0].node = renumber(world.flags[0].node);
    world.buildings[0].node = renumber(world.buildings[0].node);
    let map = &mut world.map;
    fn pick<T: Copy>(v: &[T], kept: &[usize]) -> Vec<T> {
        kept.iter().map(|&i| v[i]).collect()
    }
    map.height = pick(&map.height, &kept);
    map.terrain = pick(&map.terrain, &kept);
    map.road = pick(&map.road, &kept);
    map.resource = pick(&map.resource, &kept);
    map.object = pick(&map.object, &kept).into();
    (map.w, map.h) = (w, h);
    world.reserved = pick(&world.reserved, &kept);
    world
}

/// Loading regenerates the map from the seed to place the ruins, and the generator needs room for
/// the start (a hill 12 nodes from the centre): on a small map it can panic. A save whose map is
/// less than 25 nodes wide or high is refused instead. The game only makes `World::MAP_SIZES`, so
/// no real save is that small.
#[test]
fn a_map_too_small_to_regenerate_is_refused() {
    let small = |world: World| World::from_bytes(&world.to_bytes()).err();
    let refused = Some(LoadError::Corrupt("map size"));
    // Before the limit, this one crashed while loading: `Map::generate(20, 15, _)` overflows.
    assert_eq!(small(cropped(20, 20, 15)), refused);
    assert_eq!(small(cropped(25, 25, 24)), refused, "one row short");
    assert_eq!(small(cropped(25, 24, 25)), refused, "one column short");
    assert_eq!(
        small(cropped(25, 25, 25)),
        None,
        "the smallest map that loads"
    );
}

/// Heights in a save are checked against a generous bound (new maps run from 2 to about 31), so
/// a damaged save can't overflow the height differences that placement and ruin sites compare.
#[test]
fn heights_beyond_the_bound_are_refused() {
    let load = |height: &dyn Fn(usize) -> i32| {
        let mut world = World::new(7);
        for (i, h) in world.map.height.iter_mut().enumerate() {
            *h = height(i);
        }
        World::from_bytes(&world.to_bytes()).err()
    };
    let refused = Some(LoadError::Corrupt("height"));
    // Before the bound, this one crashed while loading: `hi - lo` overflows in the ruin search.
    assert_eq!(
        load(&|i| if i % 2 == 0 { i32::MAX } else { i32::MIN }),
        refused
    );
    assert_eq!(load(&|i| if i == 0 { MAX_HEIGHT + 1 } else { 4 }), refused);
    assert_eq!(load(&|i| if i == 0 { -MAX_HEIGHT - 1 } else { 4 }), refused);
    // At the bound itself the world loads.
    assert_eq!(
        load(&|i| if i % 2 == 0 { MAX_HEIGHT } else { -MAX_HEIGHT }),
        None
    );
}

/// A height no `i32` can hold, written straight into the save the way the writer encodes
/// integers (zigzag, then 7 bits a byte), is refused too: even `i64::MIN`, whose absolute value
/// doesn't exist.
#[test]
fn heights_beyond_any_i32_are_refused() {
    fn varint(mut v: u64) -> Vec<u8> {
        let mut out = Vec::new();
        loop {
            let byte = (v & 0x7f) as u8;
            v >>= 7;
            if v == 0 {
                out.push(byte);
                return out;
            }
            out.push(byte | 0x80);
        }
    }
    let zigzag = |v: i64| ((v << 1) ^ (v >> 63)) as u64;
    let world = World::new(7);
    let bytes = world.to_bytes();
    // The header (magic, format, checksum), then seed, tick and RNG state, the map size, and the
    // first node's height.
    let at = 7
        + 4
        + 8
        + [world.seed, world.tick, world.rng.state()]
            .iter()
            .chain(&[world.map.w as u64, world.map.h as u64])
            .map(|&v| varint(v).len())
            .sum::<usize>();
    let first = varint(zigzag(world.map.height[0] as i64));
    assert_eq!(
        bytes[at..at + first.len()],
        first[..],
        "the first height is here"
    );
    for height in [i64::MIN, i64::MAX, i32::MIN as i64 - 1, i32::MAX as i64 + 1] {
        let mut save = bytes[..at].to_vec();
        save.extend(varint(zigzag(height)));
        save.extend(&bytes[at + first.len()..]);
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for &b in &save[19..] {
            hash = (hash ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
        save[11..19].copy_from_slice(&hash.to_le_bytes());
        assert_eq!(
            World::from_bytes(&save).err(),
            Some(LoadError::Corrupt("height")),
            "height {height}"
        );
    }
}

/// A hunter's hut within reach of `spot` (an arch, or a tile inside a future ruin), built and
/// staffed through ordinary play with its flag and road off `keep_clear`, and an animal steered
/// onto `spot` until the hunter goes out for it. Animals may amble onto an arch tile themselves
/// ([`Ruins::can_step`] only keeps them out of a ruin's siting disc); the steering just saves
/// waiting for one to. Returns the world a few steps into the hunt.
fn hunting_on(mut world: World, spot: NodeId, keep_clear: &[NodeId]) -> World {
    let from = world
        .map
        .neighbors(spot)
        .find(|&n| world.map.terrain[n as usize] == Terrain::Grass)
        .expect("grass beside the spot");
    assert!(world.ruins.can_step(&world.map, from, spot));
    let mut sites: Vec<NodeId> = (0..world.map.len() as NodeId)
        .filter(|&n| (3..=6).contains(&world.map.dist(n, spot)))
        .filter(|&n| world.can_place(BuildingKind::Hunter, n))
        .collect();
    sites.sort_by_key(|&n| (world.map.dist(n, spot), n));
    let hut = sites
        .into_iter()
        .find_map(|n| {
            let mut w = world.clone();
            w.apply(Command::PlaceBuilding(BuildingKind::Hunter, n))
                .ok()?;
            let b = w.buildings.len() as u32 - 1;
            let flag = w.buildings[b as usize].flag;
            let clear = |w: &World| {
                keep_clear.iter().all(|&n| {
                    w.map.object[n as usize] == Object::None && w.map.road[n as usize].is_none()
                })
            };
            (scenario::connect_flag(&mut w, flag) && clear(&w)).then(|| {
                world = w;
                b
            })
        })
        .expect("a connected hunter's hut near the spot");
    let prey = *world.animals.keys().next().expect("an animal");
    for _ in 0..40_000 {
        world.tick();
        let Some(wi) = world.buildings[hut as usize].worker else {
            continue;
        };
        let worker = &world.workers[wi as usize];
        if worker.target == Some(spot) && worker.prey == Some(prey) {
            // A few steps out, well before the hunt ends.
            run(&mut world, 2 * STEP_TICKS);
            let worker = &world.workers[wi as usize];
            assert_eq!(worker.target, Some(spot));
            assert!(matches!(
                worker.state,
                WorkerState::GoingOut | WorkerState::Working
            ));
            assert!(world.reserved[spot as usize]);
            return world;
        }
        if worker.state == WorkerState::Inside {
            let a = world.animals.get_mut(&prey).expect("the prey lives");
            a.walker = Walker::new(spot);
        }
    }
    panic!("the hunter never went out for the animal on the spot");
}

/// #113: the hunter reserves the prey's tile for the whole hunt, and loading used to count any
/// reserved tile as built on, moving the headquarters' arch to its next candidate.
#[test]
fn a_hunt_on_the_headquarters_arch_keeps_the_arch_on_load() {
    let world = World::new(7);
    let arch = world.ruins.hq_arch().expect("seed 7 has an arch");
    let world = hunting_on(world, arch, &[arch]);
    let loaded = World::from_bytes(&world.to_bytes()).expect("loads");
    assert_eq!(loaded.ruins.hq_arch(), Some(arch));
    assert_eq!(loaded.ruins, world.ruins);
}

/// #113, at a ruin: a hunt on its arch tile used to move that ruin's arch on load.
#[test]
fn a_hunt_on_a_ruins_arch_keeps_the_arch_on_load() {
    let world = World::new(7);
    let arch = world
        .ruins
        .all()
        .iter()
        .filter_map(|r| r.arch)
        .min_by_key(|&n| world.map.dist(n, world.buildings[world.hq as usize].node))
        .expect("seed 7 has a ruin with an arch");
    let world = hunting_on(world, arch, &[arch]);
    let loaded = World::from_bytes(&world.to_bytes()).expect("loads");
    assert_eq!(loaded.ruins.all(), world.ruins.all());
    assert_eq!(loaded.ruins, world.ruins);
}

/// #113, in a save from before the ruins: animals graze where a ruin will appear, and a hunt
/// under way on its footprint used to leave the whole ruin out on load.
#[test]
fn a_hunt_inside_a_future_ruin_keeps_the_ruin_on_load() {
    let mut world = World::new(7);
    let ruin = world
        .ruins
        .all()
        .iter()
        .find(|r| r.kind == RuinKind::StoneRing)
        .expect("seed 7 has a stone ring")
        .clone();
    world.ruins = Ruins::default();
    let world = hunting_on(world, ruin.node, &ruin.footprint);
    let loaded = World::from_bytes(&world.to_bytes()).expect("loads");
    let found = loaded.ruins.at(ruin.node).expect("the ruin is there");
    assert_eq!(found.node, ruin.node);
    assert_eq!(found.footprint, ruin.footprint);
}
