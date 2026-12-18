//! Gridlock watch: dense, looped road networks around the HQ, split into 1-tile segments and
//! flooded by Keep all, must never freeze. A frozen network is a set of full flags whose goods do
//! not change for `FROZEN` ticks while a consumer sits at 0 of an input the warehouses hold.
//!
//! Before flags had queues (6e0a808), 4 of the 12 trial networks in `bakery_starvation_report` froze
//! within 120,000 ticks; with queues none of its 24 networks does, and no full flag stands unchanged
//! for more than ~1,000 ticks. What remains is saturation: the goods keep moving, but the roads to
//! the HQ carry less than the flooding producers make, so the Bakeries still wait for inputs.

use sim::rng::Rng;
use sim::*;

/// Ticks without any change on a full flag that count as frozen.
const FROZEN: u64 = 5_000;

/// The buildings of the seed-7 first-person trial that ended with 11 full flags west of the HQ.
const TRIAL: &[(BuildingKind, u32, u32)] = &[
    (BuildingKind::Farm, 33, 36),
    (BuildingKind::Farm, 29, 35),
    (BuildingKind::Farm, 28, 32),
    (BuildingKind::Farm, 31, 29),
    (BuildingKind::Farm, 35, 30),
    (BuildingKind::Farm, 32, 39),
    (BuildingKind::Farm, 34, 44),
    (BuildingKind::Bakery, 30, 37),
    (BuildingKind::Bakery, 29, 27),
    (BuildingKind::Mill, 27, 29),
    (BuildingKind::Mill, 26, 30),
    (BuildingKind::Mill, 35, 34),
    (BuildingKind::Well, 27, 27),
    (BuildingKind::Well, 25, 33),
    (BuildingKind::Well, 27, 25),
    (BuildingKind::Well, 27, 34),
];

/// Flags reachable from `from`, as road hops (`u32::MAX`: not connected).
fn hops(world: &World, from: u32) -> Vec<u32> {
    let mut d = vec![u32::MAX; world.flags.len()];
    let mut queue = std::collections::VecDeque::from([from]);
    d[from as usize] = 0;
    while let Some(f) = queue.pop_front() {
        for &r in &world.flags[f as usize].roads {
            let ends = world.roads[r as usize].ends;
            let o = if ends[0] == f { ends[1] } else { ends[0] };
            if d[o as usize] == u32::MAX {
                d[o as usize] = d[f as usize] + 1;
                queue.push_back(o);
            }
        }
    }
    d
}

/// A road from the flag at `from` to `to`, split by a flag wherever one fits: 1-tile segments.
fn split_road(world: &mut World, from: NodeId, to: NodeId) -> bool {
    let Some(path) = world.find_road_path(from, to) else {
        return false;
    };
    if world.apply(Command::BuildRoad { from, to }).is_err() {
        return false;
    }
    for &n in &path[..path.len() - 1] {
        let _ = world.apply(Command::PlaceFlag(n));
    }
    true
}

/// Join flag `f` to the nearest flag of the HQ's network.
fn connect(world: &mut World, f: u32) {
    let dist = hops(world, world.hq_flag());
    if dist[f as usize] != u32::MAX {
        return;
    }
    let target = world.flags[f as usize].node;
    let from = world
        .flags
        .iter()
        .enumerate()
        .filter(|(i, _)| dist[*i] != u32::MAX)
        .filter_map(|(_, fl)| {
            world
                .find_road_path(fl.node, target)
                .map(|p| (p.len(), fl.node))
        })
        .min();
    if let Some((_, from)) = from {
        split_road(world, from, target);
    }
}

/// Add up to `count` split roads between flags near the HQ that are close on the map but at least
/// four hops apart on the roads, so the network gets loops around the HQ.
fn add_loops(world: &mut World, rng: &mut Rng, count: usize, radius: u32) {
    let hq = world.buildings[world.hq as usize].node;
    let mut added = 0;
    for _ in 0..300 {
        if added == count {
            break;
        }
        let dist = hops(world, world.hq_flag());
        let near: Vec<u32> = (0..world.flags.len() as u32)
            .filter(|&f| {
                dist[f as usize] != u32::MAX
                    && world.map.dist(world.flags[f as usize].node, hq) <= radius
            })
            .collect();
        let a = near[rng.range(near.len() as u32) as usize];
        let (an, from_a) = (world.flags[a as usize].node, hops(world, a));
        let ends: Vec<u32> = near
            .iter()
            .copied()
            .filter(|&b| {
                (2..=5).contains(&world.map.dist(an, world.flags[b as usize].node))
                    && from_a[b as usize] >= 4
            })
            .collect();
        if ends.is_empty() {
            continue;
        }
        let bn = world.flags[ends[rng.range(ends.len() as u32) as usize] as usize].node;
        if split_road(world, an, bn) {
            added += 1;
        }
    }
}

fn keep_all_bread_chain(world: &mut World) {
    for ware in [Ware::Grain, Ware::Flour, Ware::Water, Ware::Bread] {
        world.apply(Command::KeepAll { ware, on: true }).unwrap();
    }
}

/// The trial's buildings on seed 7, joined to the HQ in a shuffled order with 1-tile segments,
/// plus four loops near the HQ. `variant` seeds the order and the loops.
fn trial_network(variant: u64) -> World {
    let mut world = World::new(7);
    let mut rng = Rng::new(variant.wrapping_mul(0x9E37_79B9).wrapping_add(17));
    for &(kind, col, row) in TRIAL {
        world
            .apply(Command::PlaceBuilding(kind, world.map.node(col, row)))
            .unwrap();
    }
    let mut order: Vec<usize> = (1..world.buildings.len()).collect();
    for i in (1..order.len()).rev() {
        order.swap(i, rng.range(i as u32 + 1) as usize);
    }
    for b in order {
        let f = world.buildings[b].flag;
        connect(&mut world, f);
    }
    add_loops(&mut world, &mut rng, 4, 9);
    keep_all_bread_chain(&mut world);
    world
}

/// A bread economy on map `seed`: Wells, Farms, Mills and Bakeries on random sites 3-8 steps from
/// the HQ, joined with 1-tile segments, plus six loops.
fn random_network(seed: u64) -> World {
    use BuildingKind::*;
    let mut world = World::new(seed);
    let mut rng = Rng::new(seed.wrapping_mul(0x9E37_79B9) ^ 0xD15C0);
    let hq = world.buildings[world.hq as usize].node;
    for kind in [
        Well, Farm, Mill, Well, Farm, Bakery, Well, Farm, Mill, Farm, Bakery, Well, Farm, Mill,
    ] {
        let mut sites: Vec<NodeId> = (0..world.map.len() as NodeId)
            .filter(|&n| (3..=8).contains(&world.map.dist(n, hq)) && world.can_place(kind, n))
            .collect();
        while !sites.is_empty() {
            let n = sites.swap_remove(rng.range(sites.len() as u32) as usize);
            if world.apply(Command::PlaceBuilding(kind, n)).is_ok() {
                let f = world.buildings.last().unwrap().flag;
                connect(&mut world, f);
                break;
            }
        }
    }
    add_loops(&mut world, &mut rng, 6, 12);
    keep_all_bread_chain(&mut world);
    world
}

/// The inputs a staffed, connected Bakery or Mill works with.
fn inputs(world: &World, b: &Building) -> &'static [Ware] {
    if !b.is_active() || !b.staffed || !world.connected_to_hq(b.flag) {
        return &[];
    }
    match b.kind {
        BuildingKind::Bakery => &[Ware::Flour, Ware::Water],
        BuildingKind::Mill => &[Ware::Grain],
        _ => &[],
    }
}

/// Follows a running world: when each flag's goods last changed, and since when each consumer
/// input has been at 0 while the warehouses hold at least 50.
struct Watch {
    goods: Vec<Vec<u32>>,
    changed: Vec<u64>,
    starved: Vec<[Option<u64>; 2]>,
}

impl Watch {
    fn new(world: &World) -> Watch {
        Watch {
            goods: world.flags.iter().map(|f| f.goods.clone()).collect(),
            changed: vec![world.tick; world.flags.len()],
            starved: vec![[None; 2]; world.buildings.len()],
        }
    }

    fn observe(&mut self, world: &World) {
        for (i, f) in world.flags.iter().enumerate() {
            if f.goods != self.goods[i] {
                self.goods[i].clone_from(&f.goods);
                self.changed[i] = world.tick;
            }
        }
        let stored = world.stored();
        for (bi, b) in world.buildings.iter().enumerate() {
            for (k, &w) in inputs(world, b).iter().enumerate() {
                let since = &mut self.starved[bi][k];
                if b.stock[w] == 0 && stored[w] >= 50 {
                    since.get_or_insert(world.tick);
                } else {
                    *since = None;
                }
            }
        }
    }

    /// Full flags unchanged for `FROZEN` ticks, if a consumer has lacked a stocked input as long.
    fn gridlock(&self, world: &World) -> Vec<(u32, u32)> {
        let starving = self
            .starved
            .iter()
            .flatten()
            .any(|s| s.is_some_and(|t| world.tick - t >= FROZEN));
        let frozen = (0..world.flags.len()).filter(|&f| {
            world.flags[f].goods.len() >= FLAG_CAPACITY && world.tick - self.changed[f] >= FROZEN
        });
        if starving {
            frozen.map(|f| world.map.xy(world.flags[f].node)).collect()
        } else {
            Vec::new()
        }
    }

    /// Longest any currently full flag has gone unchanged.
    fn longest_full(&self, world: &World) -> u64 {
        (0..world.flags.len())
            .filter(|&f| world.flags[f].goods.len() >= FLAG_CAPACITY)
            .map(|f| world.tick - self.changed[f])
            .max()
            .unwrap_or(0)
    }
}

/// The tick a gridlock was seen at, and the (col, row) of its frozen flags.
type Gridlock = (u64, Vec<(u32, u32)>);

/// Run `world` for `ticks` and return the first gridlock and the longest any full flag stood
/// unchanged until then.
fn watch_for_gridlock(mut world: World, ticks: u64) -> (Option<Gridlock>, u64) {
    let mut watch = Watch::new(&world);
    let mut longest = 0;
    for _ in 0..ticks {
        world.tick();
        watch.observe(&world);
        if world.tick.is_multiple_of(250) {
            longest = longest.max(watch.longest_full(&world));
            let frozen = watch.gridlock(&world);
            if !frozen.is_empty() {
                return (Some((world.tick, frozen)), longest);
            }
        }
    }
    (None, longest)
}

#[test]
fn trial_networks_flooded_by_keep_all_never_freeze() {
    // Variants 5, 7 and 11 froze before flags had queues (from tick ~10,000 on, 100,000+ ticks).
    for variant in [5, 7, 11] {
        let world = trial_network(variant);
        let (gridlock, longest) = watch_for_gridlock(world, 40_000);
        assert!(
            gridlock.is_none(),
            "variant {variant}: gridlock {gridlock:?}"
        );
        assert!(
            longest < FROZEN,
            "variant {variant}: a full flag stood unchanged for {longest} ticks"
        );
    }
}

#[test]
fn random_looped_networks_never_freeze() {
    for seed in [3, 8, 24] {
        let world = random_network(seed);
        let (gridlock, longest) = watch_for_gridlock(world, 40_000);
        assert!(gridlock.is_none(), "seed {seed}: gridlock {gridlock:?}");
        assert!(
            longest < FROZEN,
            "seed {seed}: a full flag stood unchanged for {longest} ticks"
        );
    }
}

/// The full sweep behind the two tests above; prints the gridlock rate and how often the Bakeries
/// wait for inputs. `cargo test -p sim --release --test gridlock -- --ignored --nocapture`
#[test]
#[ignore]
fn bakery_starvation_report() {
    const TICKS: u64 = 120_000;
    let mut gridlocked = 0;
    type Build = fn(u64) -> World;
    let builders: [(&str, Build); 2] = [
        ("trial variant", trial_network),
        ("random seed", random_network),
    ];
    let runs: Vec<_> = builders
        .iter()
        .flat_map(|&(name, build)| (0..12).map(move |n| (name, build, n)))
        .collect();
    let total = runs.len();
    for (name, build, n) in runs {
        let name = format!("{name} {n}");
        let (gridlock, longest) = watch_for_gridlock(build(n), TICKS);
        gridlocked += gridlock.is_some() as usize;
        let (paused, samples, bread) = bakery_pauses(build(n), TICKS);
        println!(
            "{name}: gridlock {gridlock:?}, longest full flag unchanged {longest} ticks, Bakeries waiting for inputs {paused:?} of {samples} samples, {bread} bread"
        );
    }
    println!("gridlocked: {gridlocked} of {total}");
}

/// Samples every 250 ticks: how often each Bakery stood idle for lack of inputs.
fn bakery_pauses(mut world: World, ticks: u64) -> (Vec<u32>, u32, u32) {
    let bakeries: Vec<usize> = (0..world.buildings.len())
        .filter(|&b| world.buildings[b].kind == BuildingKind::Bakery)
        .collect();
    let mut paused = vec![0; bakeries.len()];
    let mut samples = 0;
    for _ in 0..ticks {
        world.tick();
        if world.tick.is_multiple_of(250) {
            samples += 1;
            for (k, &b) in bakeries.iter().enumerate() {
                let b = &world.buildings[b];
                if b.is_active() && b.staffed && b.work_timer == 0 && !b.inputs_ready() {
                    paused[k] += 1;
                }
            }
        }
    }
    (paused, samples, world.produced[Ware::Bread])
}
