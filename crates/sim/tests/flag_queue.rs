//! Carriers queue at full flags: a freed slot goes to the carrier that has waited longest, so a busy
//! junction cannot starve one road (and the consumers behind it) forever.

use sim::*;

/// Seed-7 settlement where both Bakeries starved of Water for 235,000+ ticks before flags had queues:
/// (kind, col, row) in placement order. Flag `i` is the flag of building `i - 1`; flag 0 is the HQ's.
const BUILDINGS: &[(BuildingKind, u32, u32)] = &[
    (BuildingKind::Farm, 33, 36),
    (BuildingKind::Farm, 29, 35),
    (BuildingKind::Farm, 28, 32),
    (BuildingKind::Farm, 31, 29),
    (BuildingKind::Farm, 36, 31),
    (BuildingKind::Farm, 40, 30),
    (BuildingKind::Farm, 46, 34),
    (BuildingKind::Bakery, 34, 33),
    (BuildingKind::Bakery, 35, 35),
    (BuildingKind::Mill, 29, 27),
    (BuildingKind::Well, 35, 28),
    (BuildingKind::Bakery, 27, 29),
    (BuildingKind::Well, 24, 35),
    (BuildingKind::Mill, 31, 41),
    (BuildingKind::Well, 25, 30),
];

/// A tree of short roads with a single road into the HQ (0-8) that everything shares.
const ROADS: &[(u32, u32)] = &[
    (0, 8),
    (8, 1),
    (1, 2),
    (1, 14),
    (2, 3),
    (3, 15),
    (15, 12),
    (12, 10),
    (3, 4),
    (4, 11),
    (8, 6),
    (6, 7),
];

fn flag_node(world: &World, i: u32) -> NodeId {
    world.flags[world.buildings[i as usize].flag as usize].node
}

/// The jammed settlement, built with player commands, with Keep all on for the bread chain.
fn busy_junction() -> World {
    let mut world = World::new(7);
    for &(kind, col, row) in BUILDINGS {
        world
            .apply(Command::PlaceBuilding(kind, world.map.node(col, row)))
            .unwrap();
    }
    for &(a, b) in ROADS {
        let (from, to) = (flag_node(&world, a), flag_node(&world, b));
        world.apply(Command::BuildRoad { from, to }).unwrap();
    }
    for ware in [Ware::Grain, Ware::Flour, Ware::Water, Ware::Bread] {
        world.apply(Command::KeepAll { ware, on: true }).unwrap();
    }
    world
}

/// The inputs a connected, staffed Bakery or Mill is waiting on.
fn consumer_inputs(world: &World, b: &Building) -> &'static [Ware] {
    if !b.is_active() || !b.staffed || !world.connected_to_hq(b.flag) {
        return &[];
    }
    match b.kind {
        BuildingKind::Bakery => &[Ware::Flour, Ware::Water],
        BuildingKind::Mill => &[Ware::Grain],
        _ => &[],
    }
}

#[test]
fn consumers_keep_getting_inputs_when_keep_all_floods_a_busy_junction() {
    const TICKS: u32 = 40_000;
    /// Longest a consumer may sit at 0 of an input while the warehouses hold plenty of it.
    const MAX_STARVED: u32 = 3_000;
    let mut world = busy_junction();
    let mut starved = vec![[0u32; Ware::ALL.len()]; world.buildings.len()];
    let mut plenty_seen = false;
    let mut bread_at_half = 0;
    for _ in 0..TICKS {
        world.tick();
        let stored = world.stored();
        for (bi, b) in world.buildings.iter().enumerate() {
            for &ware in consumer_inputs(&world, b) {
                let run = &mut starved[bi][ware.idx()];
                if b.stock[ware] == 0 && stored[ware] > 100 {
                    plenty_seen = true;
                    *run += 1;
                    assert!(
                        *run <= MAX_STARVED,
                        "tick {}: {} #{bi} has had no {} for {MAX_STARVED} ticks while the warehouses hold {}",
                        world.tick,
                        b.kind.name(),
                        ware.name(),
                        stored[ware],
                    );
                } else {
                    *run = 0;
                }
            }
        }
        if world.tick == TICKS as u64 / 2 {
            bread_at_half = world.produced[Ware::Bread];
        }
    }
    assert!(
        plenty_seen,
        "the warehouses fill up, so the check above means something"
    );
    let bakeries: Vec<&Building> = world
        .buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Bakery && !consumer_inputs(&world, b).is_empty())
        .collect();
    assert_eq!(bakeries.len(), 2);
    for b in bakeries {
        assert!(
            b.cycles > 50,
            "each connected Bakery keeps baking ({} loaves)",
            b.cycles
        );
    }
    let late = world.produced[Ware::Bread] - bread_at_half;
    assert!(late > 100, "bread still comes in the second half ({late})");
}

#[test]
fn queued_flags_play_out_the_same_every_time() {
    let play = || {
        let mut world = busy_junction();
        for _ in 0..15_000 {
            world.tick();
        }
        assert!(
            world.flags.iter().any(|f| !f.waiting.is_empty()),
            "carriers are queued at this point"
        );
        (world.checksum(), world.to_bytes())
    };
    assert!(play() == play());
}

/// Junction `j` with two side roads into it; carrier 0 (on the first road) is updated before carrier 1.
fn junction() -> (World, u32, [u32; 2]) {
    let mut world = World::new(3);
    let centre = world.flags[world.hq_flag() as usize].node;
    let reach = |world: &World, from: NodeId, used: &[NodeId]| {
        (0..world.map.len() as NodeId)
            .find(|&n| {
                world.map.dist(n, from) == 3
                    && used.iter().all(|&u| world.map.dist(n, u) >= 3)
                    && world.find_road_path(from, n).is_some_and(|p| p.len() == 3)
            })
            .expect("a free spot three steps away")
    };
    let j_node = reach(&world, centre, &[centre]);
    world.apply(Command::PlaceFlag(j_node)).unwrap();
    let mut ends = Vec::new();
    for _ in 0..2 {
        let used: Vec<NodeId> = [centre, j_node]
            .into_iter()
            .chain(ends.iter().copied())
            .collect();
        let to = reach(&world, j_node, &used);
        world
            .apply(Command::BuildRoad { from: j_node, to })
            .unwrap();
        ends.push(to);
    }
    let j = world.flag_at(j_node).unwrap();
    assert_eq!(world.carriers.len(), 2);
    (world, j, [0, 1])
}

/// A loose good (no destination, so it is not routed anywhere), on flag `at` or carried.
fn loose_good(world: &mut World, id: u32, at: Option<u32>) -> u32 {
    world.goods.insert(
        id,
        Good {
            ware: Ware::Stone,
            flag: at,
            dest: None,
            next_road: None,
            reserved: false,
        },
    );
    if let Some(f) = at {
        world.flags[f as usize].goods.push(id);
    }
    id
}

/// Put carrier `ci` at flag `j`, holding `good`, about to put it down.
fn arrive(world: &mut World, ci: u32, j: u32, good: u32) {
    let road = world.carriers[ci as usize].road;
    let end = world.roads[road as usize]
        .ends
        .iter()
        .position(|&f| f == j)
        .unwrap();
    let c = &mut world.carriers[ci as usize];
    c.walker = Walker::new(world.flags[j as usize].node);
    c.job = CarrierJob::Deliver { end };
    c.carrying = Some(good);
}

#[test]
fn a_freed_slot_goes_to_the_carrier_that_waited_longest() {
    let (mut world, j, [first, second]) = junction();
    for id in 0..FLAG_CAPACITY as u32 {
        loose_good(&mut world, 1_000 + id, Some(j));
    }
    // The later carrier (updated second each tick) reaches the full flag first and queues.
    let late = loose_good(&mut world, 2_000, None);
    arrive(&mut world, second, j, late);
    world.tick();
    assert_eq!(world.flags[j as usize].waiting, [second]);
    assert!(
        !world.flags[j as usize].has_room(),
        "nobody else may fill the flag"
    );

    // A slot frees, and the other carrier arrives. It is updated first, but must not take the slot.
    let gone = world.flags[j as usize].goods.pop().unwrap();
    world.goods.remove(&gone);
    let early = loose_good(&mut world, 2_001, None);
    arrive(&mut world, first, j, early);
    assert!(
        world.flags[j as usize].has_room_for(second)
            && !world.flags[j as usize].has_room_for(first)
    );
    world.tick();
    let flag = &world.flags[j as usize];
    assert!(
        flag.goods.contains(&late) && !flag.goods.contains(&early),
        "the waiting carrier put its good down"
    );
    assert_eq!(flag.waiting, [first], "the newcomer queues behind");
    assert_eq!(world.carriers[first as usize].carrying, Some(early));
    assert_eq!(world.carriers[second as usize].carrying, None);

    // The next free slot is the newcomer's.
    let gone = world.flags[j as usize].goods.remove(0);
    world.goods.remove(&gone);
    world.tick();
    assert!(world.flags[j as usize].goods.contains(&early));
    assert!(world.flags[j as usize].waiting.is_empty());
}

#[test]
fn queues_only_matter_once_a_flag_is_full() {
    let (mut world, j, [first, _]) = junction();
    let flag = &world.flags[j as usize];
    assert!(flag.waiting.is_empty() && flag.has_room() && flag.has_room_for(first));
    for id in 0..FLAG_CAPACITY as u32 - 1 {
        loose_good(&mut world, 1_000 + id, Some(j));
    }
    let flag = &world.flags[j as usize];
    assert!(
        flag.has_room() && flag.has_room_for(first),
        "seven goods and no queue: still room"
    );
    // Unqueued carriers put goods down as before.
    let good = loose_good(&mut world, 2_000, None);
    arrive(&mut world, first, j, good);
    world.tick();
    assert!(world.flags[j as usize].goods.contains(&good));
    assert!(world.flags[j as usize].waiting.is_empty());
}
