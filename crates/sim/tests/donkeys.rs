//! Donkeys walk from their warehouse to a busy road along the roads, never cross-country (#54).

use sim::*;

fn run(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        world.tick();
    }
}

/// A flag or a node of a road.
fn on_roads(world: &World, n: NodeId) -> bool {
    world.flag_at(n).is_some() || world.map.road[n as usize].is_some()
}

/// A spot `steps` away from `from` that a straight road of `steps` steps can reach and `ok` accepts.
fn road_end(world: &World, from: NodeId, steps: u32, ok: impl Fn(NodeId) -> bool) -> NodeId {
    (0..world.map.len() as NodeId)
        .find(|&n| {
            world.map.dist(n, from) == steps
                && ok(n)
                && world
                    .find_road_path(from, n)
                    .is_some_and(|p| p.len() == steps as usize)
        })
        .expect("a reachable spot")
}

/// Two roads of seven steps in a row out of the headquarters flag, the second ending `away` (a range
/// of steps) from the headquarters flag; returns the flag nodes they end at.
fn two_roads(world: &mut World, away: std::ops::RangeInclusive<u32>) -> (NodeId, NodeId) {
    let hq = world.flags[world.hq_flag() as usize].node;
    let a = road_end(world, hq, 7, |_| true);
    world.apply(Command::BuildRoad { from: hq, to: a }).unwrap();
    let b = road_end(world, a, 7, |n| away.contains(&world.map.dist(n, hq)));
    world.apply(Command::BuildRoad { from: a, to: b }).unwrap();
    (a, b)
}

/// Every step of every donkey on its way, until all have joined their roads.
fn walk_donkeys(world: &mut World, max_ticks: u64) {
    while world
        .carriers
        .iter()
        .any(|c| c.donkey && c.job == CarrierJob::Joining)
    {
        for c in world
            .carriers
            .iter()
            .filter(|c| c.donkey && c.job == CarrierJob::Joining)
        {
            let w = &c.walker;
            assert!(
                on_roads(world, w.pos),
                "tick {}: a donkey stands off the roads at {}",
                world.tick,
                w.pos
            );
            for n in w.next.iter().chain(&w.path) {
                assert!(
                    on_roads(world, *n),
                    "tick {}: a donkey plans to step off the roads at {n}",
                    world.tick
                );
            }
        }
        world.tick();
        assert!(world.tick < max_ticks, "the donkeys arrive");
    }
}

fn donkey(world: &World) -> Option<&Carrier> {
    world.carriers.iter().find(|c| c.donkey)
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

#[test]
fn road_routes_follow_the_roads() {
    let mut world = World::new(42);
    scenario::build_demo_economy(&mut world);
    let hq = world.flags[world.hq_flag() as usize].node;
    let dist = world.flag_dijkstra(world.hq_flag()).0;
    for (f, flag) in world.flags.iter().enumerate() {
        let Some(route) = world.road_route(hq, f as u32) else {
            assert_eq!(
                dist[f], UNREACHABLE,
                "flag {f} is connected but has no route"
            );
            continue;
        };
        assert_eq!(
            route.last().copied().unwrap_or(hq),
            flag.node,
            "the route to flag {f} ends there"
        );
        let mut at = hq;
        for &n in &route {
            assert_eq!(
                world.map.dist(at, n),
                1,
                "the route to flag {f} steps from node to node"
            );
            assert!(
                on_roads(&world, n),
                "the route to flag {f} leaves the roads at {n}"
            );
            at = n;
        }
    }
    // From the middle of a road, too.
    let road = &world.roads[0];
    let mid = road.path[road.path.len() / 2];
    let other = world.road_route(mid, world.hq_flag()).unwrap();
    assert!(other.iter().all(|&n| on_roads(&world, n)));
}

#[test]
fn donkeys_walk_to_their_road_along_the_roads() {
    let mut world = World::new(42);
    let hq = world.hq as usize;
    world.buildings[hq].stock[Ware::Donkey] = 3;
    scenario::build_demo_economy(&mut world);
    let mut walked = 0;
    for _ in 0..20 * 60 * 6 {
        world.tick();
        for c in world
            .carriers
            .iter()
            .filter(|c| c.donkey && c.job == CarrierJob::Joining)
        {
            walked += 1;
            let w = &c.walker;
            assert!(
                on_roads(&world, w.pos),
                "tick {}: a donkey stands off the roads at {}",
                world.tick,
                w.pos
            );
            for n in w.next.iter().chain(&w.path) {
                assert!(
                    on_roads(&world, *n),
                    "tick {}: a donkey plans to step off the roads at {n}",
                    world.tick
                );
            }
        }
    }
    let joined = world
        .carriers
        .iter()
        .filter(|c| c.donkey && c.job != CarrierJob::Joining)
        .count();
    assert!(
        walked > 0 && joined > 0,
        "donkeys walked ({walked} ticks) and joined their roads ({joined})"
    );
    assert_crewed(&world);
}

#[test]
fn a_donkey_follows_a_bent_road_instead_of_cutting_the_corner() {
    let mut world = World::new(3);
    let hq = world.hq as usize;
    world.buildings[hq].stock[Ware::Donkey] = 1;
    let (a, _) = two_roads(&mut world, 6..=8);
    world.roads[1].load = DONKEY_LOAD * 2;
    while donkey(&world).is_none() {
        world.tick();
        assert!(world.tick < 100, "the busy road asks for the donkey");
    }
    let d = donkey(&world).unwrap();
    assert_eq!(
        d.walker.path.back(),
        world.roads[1].path.get(world.roads[1].path.len() / 2),
        "it heads for the middle"
    );
    assert!(
        d.walker.path.contains(&a),
        "by way of the flag where the roads meet"
    );
    walk_donkeys(&mut world, 400);
    assert_eq!(world.roads[1].donkey, Some(world.carriers.len() as u32 - 1));
    assert_crewed(&world);
}

#[test]
fn a_donkey_on_its_way_finds_its_road_after_a_split() {
    let mut world = World::new(3);
    let hq = world.hq as usize;
    world.buildings[hq].stock[Ware::Donkey] = 1;
    let (a, _) = two_roads(&mut world, 12..=14);
    world.roads[1].load = DONKEY_LOAD * 2; // pretend it has been busy
    while donkey(&world).is_none() {
        world.tick();
        assert!(world.tick < 100, "the busy road asks for the donkey");
    }
    run(&mut world, 12);
    let d = donkey(&world).unwrap();
    assert!(
        world.roads[0].path.contains(&d.walker.pos),
        "the donkey is still on the first road"
    );
    let old = world.roads[1].path.clone();
    let old_mid = old[old.len() / 2];

    // Split the second road before its middle: the donkey heads for the middle of the first half.
    let k = *[3, 2]
        .iter()
        .find(|&&i| world.can_place_flag(old[i]))
        .unwrap();
    world.apply(Command::PlaceFlag(old[k])).unwrap();
    assert_eq!(world.roads.len(), 3);
    assert_crewed(&world);
    let d = world.roads[1]
        .donkey
        .expect("the first half keeps the donkey") as usize;
    while world.carriers[d].job == CarrierJob::Joining {
        let pos = world.carriers[d].walker.pos;
        assert!(
            on_roads(&world, pos),
            "the donkey stands off the roads at {pos}"
        );
        assert!(
            pos != old_mid,
            "the donkey re-planned instead of walking to the old middle"
        );
        world.tick();
        assert!(world.tick < 400, "the donkey arrives");
    }
    let c = &world.carriers[d];
    assert_eq!(c.road, 1);
    assert!(world.roads[1].path.contains(&c.walker.pos) && world.roads[1].path[0] == a);
    assert_crewed(&world);
    run(&mut world, 600);
    assert_crewed(&world);
}

#[test]
fn a_donkey_from_an_old_save_finishes_its_cross_country_walk() {
    let mut world = World::new(3);
    let hq = world.flags[world.hq_flag() as usize].node;
    let a = road_end(&world, hq, 7, |_| true);
    world.apply(Command::BuildRoad { from: hq, to: a }).unwrap();
    let path = world.roads[0].path.clone();
    let mid = path[path.len() / 2];
    // Before #54 a donkey walked cross-country: three steps off the road, straight to its middle.
    let line = (0..6)
        .find_map(|d| {
            let mut line = vec![mid];
            for _ in 0..3 {
                let n = world.map.neighbor(*line.last().unwrap(), d)?;
                if on_roads(&world, n) || !world.map.is_interior(n) {
                    return None;
                }
                line.push(n);
            }
            Some(line)
        })
        .expect("a way off the road");
    let mut walker = Walker::new(line[3]);
    walker.next = Some(line[2]);
    walker.path = [line[1], line[0]].into_iter().collect();
    world.roads[0].donkey = Some(world.carriers.len() as u32);
    world.carriers.push(Carrier {
        road: 0,
        walker,
        idx: 0,
        job: CarrierJob::Joining,
        carrying: None,
        donkey: true,
    });

    // The save format is unchanged, so saving now stands in for a save made before #54.
    let mut loaded = World::from_bytes(&world.to_bytes()).unwrap();
    assert_eq!(loaded.checksum(), world.checksum());
    let d = loaded.roads[0].donkey.unwrap() as usize;

    // Split the road behind the old middle while the donkey is off it: it keeps its path.
    let k = *[2, 3]
        .iter()
        .find(|&&i| loaded.can_place_flag(path[i]))
        .unwrap();
    loaded.apply(Command::PlaceFlag(path[k])).unwrap();
    world.apply(Command::PlaceFlag(path[k])).unwrap();
    assert_eq!(loaded.carriers[d].walker.next, Some(line[2]));
    assert_eq!(loaded.carriers[d].walker.path, [line[1], line[0]]);

    let mut seen = vec![loaded.carriers[d].walker.pos];
    while loaded.carriers[d].job == CarrierJob::Joining {
        loaded.tick();
        world.tick();
        let pos = loaded.carriers[d].walker.pos;
        if seen.last() != Some(&pos) {
            seen.push(pos);
        }
        assert!(loaded.tick < 200, "the donkey arrives");
    }
    assert_eq!(
        &seen[..4],
        &[line[3], line[2], line[1], line[0]],
        "the old path is walked to its end"
    );
    assert!(
        seen[4..].iter().all(|&n| on_roads(&loaded, n)),
        "then the donkey keeps to the roads"
    );
    assert_eq!(loaded.carriers[d].road, 0);
    assert!(
        loaded.roads[0]
            .path
            .contains(&loaded.carriers[d].walker.pos)
    );
    assert_crewed(&loaded);
    run(&mut loaded, 300);
    run(&mut world, 300);
    assert_eq!(
        loaded.checksum(),
        world.checksum(),
        "a loaded world plays on like the saved one"
    );
}
