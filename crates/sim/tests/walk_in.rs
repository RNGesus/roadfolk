//! A finished building's worker walks in from the nearest connected warehouse along the roads,
//! taking the trade's tool from that warehouse's stock (#39).

mod support;

use sim::*;

fn run(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        world.tick();
    }
}

/// Ticks until `done`, at most `max`.
fn run_until(world: &mut World, max: u32, done: impl Fn(&World) -> bool) {
    for _ in 0..max {
        if done(world) {
            return;
        }
        world.tick();
    }
    assert!(done(world), "not done after {max} ticks");
}

/// A flag or a node of a road.
fn on_roads(world: &World, n: NodeId) -> bool {
    world.flag_at(n).is_some() || world.map.road[n as usize].is_some()
}

fn place(world: &mut World, kind: BuildingKind) -> u32 {
    scenario::auto_place(world, kind).unwrap_or_else(|| panic!("no spot for {}", kind.name()))
}

fn tools(world: &World, b: u32) -> u32 {
    world.buildings[b as usize].stock[Ware::Tools]
}

/// Every recruit stands on the roads, at their warehouse's door or at their building's door,
/// and plans only road nodes before that door.
fn assert_recruits_keep_to_the_roads(world: &World) {
    for r in &world.recruits {
        let home = world.buildings[r.building as usize].node;
        let door = |n: NodeId| {
            world.buildings.iter().any(|b| {
                b.kind.is_warehouse()
                    && world.map.neighbor(n, SE) == Some(world.flags[b.flag as usize].node)
            })
        };
        let w = &r.walker;
        assert!(
            on_roads(world, w.pos) || door(w.pos) || w.pos == home,
            "tick {}: a recruit stands off the roads at {}",
            world.tick,
            w.pos
        );
        let ahead: Vec<NodeId> = w.next.iter().chain(&w.path).copied().collect();
        assert_eq!(
            ahead.last(),
            Some(&home),
            "the walk ends at the building's door"
        );
        for &n in &ahead[..ahead.len() - 1] {
            assert!(
                on_roads(world, n),
                "tick {}: a recruit plans to step off the roads at {n}",
                world.tick
            );
        }
    }
}

#[test]
fn a_finished_building_is_staffed_when_its_worker_walks_in() {
    let mut world = World::new(5);
    let hq = world.hq;
    let cutter = place(&mut world, BuildingKind::Woodcutter);
    let well = place(&mut world, BuildingKind::Well);
    let start = tools(&world, hq);
    let mut left = [None, None];
    let mut arrived = [None, None];
    for _ in 0..4_000 {
        world.tick();
        assert!(
            world.goods.values().all(|g| g.ware != Ware::Tools),
            "carriers never bring tools"
        );
        assert_recruits_keep_to_the_roads(&world);
        for (k, b) in [cutter, well].into_iter().enumerate() {
            let bl = &world.buildings[b as usize];
            if let Some(r) = world.recruit_for(b) {
                assert!(
                    bl.is_active() && !bl.staffed,
                    "a worker walks in to a finished, empty building"
                );
                left[k].get_or_insert((world.tick, r.walker.ticks_left()));
            } else if bl.is_active() {
                assert!(
                    bl.staffed || left[k].is_none(),
                    "the building is staffed when its worker arrives"
                );
                if bl.staffed && arrived[k].is_none() {
                    if let Some(worker) = bl.worker {
                        assert_eq!(world.workers[worker as usize].walker.pos, bl.node);
                    }
                    arrived[k] = Some(world.tick);
                }
            } else {
                assert!(!bl.staffed);
            }
        }
        if arrived.iter().all(Option::is_some) {
            break;
        }
    }
    for k in 0..2 {
        let ((left, walk), arrived) = (
            left[k].expect("the worker set out"),
            arrived[k].expect("the worker arrived"),
        );
        assert_eq!(
            arrived - left,
            walk as u64,
            "the walk takes its steps, no more"
        );
    }
    assert_eq!(
        tools(&world, hq),
        start - 1,
        "the woodcutter took one tool, the well none"
    );
    assert!(
        world.buildings[cutter as usize].worker.is_some(),
        "the woodcutter got a body"
    );
    assert!(world.recruits.is_empty());
}

#[test]
fn the_tool_comes_from_the_nearest_warehouse_that_has_one() {
    let mut world = World::new(5);
    let hq = world.hq;
    let store = place(&mut world, BuildingKind::Storehouse);
    run_until(&mut world, 6_000, |w| {
        w.buildings[store as usize].is_active()
    });

    for (kind, both) in [
        (BuildingKind::Woodcutter, false),
        (BuildingKind::Quarry, true),
    ] {
        let b = place(&mut world, kind);
        let steps = world.road_steps(world.buildings[b as usize].flag);
        let mut houses = [hq, store];
        houses.sort_by_key(|&w| (steps[world.buildings[w as usize].flag as usize], w));
        let [near, far] = houses;
        // Only the farther warehouse has a tool, then both do.
        world.buildings[near as usize].stock[Ware::Tools] = both as u32;
        world.buildings[far as usize].stock[Ware::Tools] = 1;
        run_until(&mut world, 6_000, |w| w.recruit_for(b).is_some());
        let from = if both { near } else { far };
        assert_eq!(
            tools(&world, from),
            0,
            "{}: the tool comes from the nearest warehouse that has one",
            kind.name()
        );
        assert_eq!(
            tools(&world, near) + tools(&world, far),
            both as u32,
            "{}: one tool taken",
            kind.name()
        );
        let start = world.recruit_for(b).unwrap().walker.pos;
        assert_eq!(
            world.map.neighbor(start, SE),
            Some(world.flags[world.buildings[from as usize].flag as usize].node),
            "{}: the worker leaves from that warehouse",
            kind.name()
        );
        run_until(&mut world, 2_000, |w| w.buildings[b as usize].staffed);
    }
}

#[test]
fn without_a_tool_the_worker_waits() {
    let mut world = World::new(5);
    let hq = world.hq as usize;
    world.buildings[hq].stock[Ware::Tools] = 0;
    let cutter = place(&mut world, BuildingKind::Woodcutter);
    let well = place(&mut world, BuildingKind::Well);
    let mut metrics = TransportMetrics::new(&world);
    for _ in 0..3_000 {
        world.tick();
        metrics.observe(&world);
        assert!(
            world.recruit_for(cutter).is_none(),
            "no worker leaves without a tool"
        );
    }
    assert!(
        world.buildings[cutter as usize].is_active() && !world.buildings[cutter as usize].staffed
    );
    assert!(
        world.buildings[well as usize].staffed,
        "drawing water needs no tool"
    );
    let diags = metrics.diagnose_building(&world, cutter as usize);
    assert!(
        diags.iter().any(|d| d.ware == Ware::Tools
            && d.issue == SupplyIssue::StockUnavailable
            && d.waiting_ticks > 0),
        "the Works Office says no warehouse has a tool: {diags:?}"
    );
    let (_, issues) = metrics.overview(&world);
    assert!(issues.iter().any(|i| matches!(i.kind, IssueKind::StockShortage { building, ware: Ware::Tools, .. } if building == cutter)));

    world.buildings[hq].stock[Ware::Tools] = 1;
    run_until(&mut world, 10, |w| w.recruit_for(cutter).is_some());
    assert_eq!(world.buildings[hq].stock[Ware::Tools], 0);
    world.tick();
    metrics.observe(&world);
    let eta = world.recruit_for(cutter).unwrap().walker.ticks_left() as u64;
    let diags = metrics.diagnose_building(&world, cutter as usize);
    assert!(
        diags
            .iter()
            .any(|d| d.ware == Ware::Tools
                && d.issue == SupplyIssue::WorkerOnTheRoad { eta_ticks: eta }),
        "the Works Office says the worker is on the road: {diags:?}"
    );
    run(&mut world, eta as u32);
    assert!(world.buildings[cutter as usize].staffed);
    metrics.observe(&world);
    assert!(
        metrics
            .diagnose_building(&world, cutter as usize)
            .is_empty()
    );
}

/// Saved by the build before #39 (`tests/fixtures/tool-on-road-0c35669.rfworld`): a carrier is
/// taking the woodcutter (building 1) its tool.
#[test]
fn a_tool_on_the_road_in_an_old_save_staffs_the_building_the_old_way() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/tool-on-road-0c35669.rfworld"
    );
    let mut world = support::load_world(path);
    let (hq, cutter) = (world.hq, 1);
    let b = &world.buildings[cutter as usize];
    assert!(
        b.kind == BuildingKind::Woodcutter
            && b.is_active()
            && !b.staffed
            && b.incoming[Ware::Tools] == 1
    );
    assert!(!world.needs_recruit(cutter));
    let start = tools(&world, hq);
    run_until(&mut world, 2_000, |w| {
        assert!(
            w.recruit_for(cutter).is_none(),
            "the tool on the road staffs it, not a recruit"
        );
        w.buildings[cutter as usize].staffed
    });
    assert_eq!(tools(&world, cutter), 0, "the delivered tool is used up");
    assert_eq!(
        tools(&world, hq),
        start,
        "no second tool leaves the headquarters"
    );
    assert!(world.buildings[cutter as usize].worker.is_some());

    // A tool already delivered staffs its building on the next tick.
    let mut world = World::new(5);
    let hq = world.hq as usize;
    world.buildings[hq].stock[Ware::Tools] = 0;
    let quarry = place(&mut world, BuildingKind::Quarry);
    run_until(&mut world, 6_000, |w| {
        w.buildings[quarry as usize].is_active()
    });
    world.buildings[quarry as usize].stock[Ware::Tools] = 1;
    let mut world = World::from_bytes(&world.to_bytes()).unwrap();
    assert!(!world.needs_recruit(quarry));
    world.tick();
    assert!(
        world.buildings[quarry as usize].staffed
            && tools(&world, quarry) == 0
            && world.recruits.is_empty()
    );
}

#[test]
fn a_worker_saved_on_the_way_walks_on_after_loading() {
    let mut world = World::new(5);
    let cutter = place(&mut world, BuildingKind::Woodcutter);
    run_until(&mut world, 6_000, |w| {
        w.recruit_for(cutter)
            .is_some_and(|r| r.walker.path.len() == 3)
    });
    let bytes = world.to_bytes();
    let mut loaded = World::from_bytes(&bytes).unwrap();
    assert_eq!(loaded.checksum(), world.checksum());
    assert_eq!(loaded.to_bytes(), bytes, "saves again byte for byte");
    let (a, b) = (
        world.recruit_for(cutter).unwrap(),
        loaded.recruit_for(cutter).unwrap(),
    );
    assert_eq!(
        (a.walker.pos, a.walker.next, a.walker.step, &a.walker.path),
        (b.walker.pos, b.walker.next, b.walker.step, &b.walker.path)
    );
    run(&mut world, 600);
    run(&mut loaded, 600);
    assert_eq!(
        loaded.checksum(),
        world.checksum(),
        "a loaded world plays on like the saved one"
    );
    assert!(loaded.buildings[cutter as usize].staffed);

    // A worker walking in to a building that has one already is a damaged save.
    let mut bad = World::from_bytes(&bytes).unwrap();
    let mut extra = bad.recruits[0].clone();
    extra.building = bad.hq;
    bad.recruits.push(extra);
    assert_eq!(
        World::from_bytes(&bad.to_bytes()).err(),
        Some(save::LoadError::Corrupt("recruit"))
    );
    // So are two workers for one building, one for a building that doesn't exist, and a step
    // past its end; and one for a storehouse, which nobody walks in to.
    let damaged = |change: &dyn Fn(&mut World)| {
        let mut bad = World::from_bytes(&bytes).unwrap();
        change(&mut bad);
        World::from_bytes(&bad.to_bytes()).err()
    };
    let corrupt = Some(save::LoadError::Corrupt("recruit"));
    assert_eq!(
        damaged(&|w| w.recruits.push(w.recruits[0].clone())),
        corrupt
    );
    assert_eq!(
        damaged(&|w| w.recruits[0].building = w.buildings.len() as u32),
        corrupt
    );
    assert_eq!(
        damaged(&|w| w.recruits[0].walker.step = STEP_TICKS),
        corrupt
    );
    assert_eq!(
        damaged(&|w| {
            let store = place(w, BuildingKind::Storehouse);
            assert!(!w.buildings[store as usize].staffed);
            let mut extra = w.recruits[0].clone();
            extra.building = store;
            w.recruits.push(extra);
        }),
        corrupt
    );
}

#[test]
fn storehouses_the_works_office_and_dig_sites_are_staffed_when_finished() {
    let mut world = World::new(5);
    let store = place(&mut world, BuildingKind::Storehouse);
    let office = place(&mut world, BuildingKind::WorksOffice);
    for b in [store, office] {
        run_until(&mut world, 12_000, |w| w.buildings[b as usize].is_active());
        assert!(
            world.buildings[b as usize].staffed,
            "{} is staffed the moment it is finished",
            world.buildings[b as usize].spec().name
        );
        assert!(!world.needs_recruit(b) && world.recruit_for(b).is_none());
    }
    // A storehouse sends workers as soon as it is finished.
    world.buildings[world.hq as usize].stock[Ware::Tools] = 0;
    world.buildings[store as usize].stock[Ware::Tools] = 1;
    let cutter = place(&mut world, BuildingKind::Woodcutter);
    run_until(&mut world, 6_000, |w| w.recruit_for(cutter).is_some());
    assert_eq!(
        world.recruit_for(cutter).unwrap().walker.pos,
        world.buildings[store as usize].node
    );
}

/// A woodcutter at the far end of a seven-step road out of the headquarters flag.
fn cutter_down_a_road(world: &mut World) -> (u32, u32) {
    let hq = world.flags[world.hq_flag() as usize].node;
    let site = |w: &World, end: NodeId| {
        (0..w.map.len() as NodeId).find(|&n| {
            w.map.neighbor(n, SE) == Some(end) && w.can_place(BuildingKind::Woodcutter, n)
        })
    };
    let end = (0..world.map.len() as NodeId)
        .find(|&n| {
            world.map.dist(n, hq) == 7
                && world.find_road_path(hq, n).is_some_and(|p| p.len() == 7)
                && {
                    let mut trial = world.clone();
                    trial.apply(Command::BuildRoad { from: hq, to: n }).is_ok()
                        && site(&trial, n).is_some()
                }
        })
        .expect("a spot for a woodcutter seven steps out");
    world
        .apply(Command::BuildRoad { from: hq, to: end })
        .unwrap();
    let n = site(world, end).unwrap();
    world
        .apply(Command::PlaceBuilding(BuildingKind::Woodcutter, n))
        .unwrap();
    (
        world.buildings.len() as u32 - 1,
        world.roads.len() as u32 - 1,
    )
}

#[test]
fn a_worker_on_the_way_walks_on_after_a_split() {
    let mut world = World::new(3);
    let (cutter, road) = cutter_down_a_road(&mut world);
    run_until(&mut world, 6_000, |w| {
        w.recruit_for(cutter)
            .is_some_and(|r| r.walker.path.len() <= 6)
    });
    let path = world.roads[road as usize].path.clone();
    let r = world.recruit_for(cutter).unwrap().clone();
    let at = path
        .iter()
        .position(|&n| n == r.walker.stop_node())
        .expect("the worker is on the road");
    let split = (at + 2..path.len() - 2)
        .find(|&i| world.can_place_flag(path[i]))
        .expect("room for a flag ahead");
    world.apply(Command::PlaceFlag(path[split])).unwrap();
    let after = world.recruit_for(cutter).unwrap();
    assert_eq!(
        (after.walker.pos, after.walker.next, after.walker.step),
        (r.walker.pos, r.walker.next, r.walker.step),
        "the step goes on"
    );
    assert!(
        after.walker.path.contains(&path[split]),
        "past the new flag"
    );
    run_until(&mut world, 200, |w| {
        assert_recruits_keep_to_the_roads(w);
        w.buildings[cutter as usize].staffed
    });
}

/// Builds, splits a road under a walking worker and optionally saves and loads mid-walk.
fn script(reload: bool) -> u64 {
    let mut world = World::new(3);
    let (cutter, road) = cutter_down_a_road(&mut world);
    place(&mut world, BuildingKind::Well);
    place(&mut world, BuildingKind::Storehouse);
    run_until(&mut world, 6_000, |w| w.recruit_for(cutter).is_some());
    if reload {
        world = World::from_bytes(&world.to_bytes()).unwrap();
    }
    let path = world.roads[road as usize].path.clone();
    let k = (2..path.len() - 2)
        .rev()
        .find(|&i| world.can_place_flag(path[i]))
        .unwrap();
    world.apply(Command::PlaceFlag(path[k])).unwrap();
    run(&mut world, 3_000);
    assert!(world.buildings.iter().all(|b| !b.is_active() || b.staffed));
    world.checksum()
}

#[test]
fn walking_in_is_deterministic() {
    assert_eq!(script(false), script(false));
    assert_eq!(
        script(true),
        script(false),
        "saving and loading mid-walk changes nothing"
    );
}
