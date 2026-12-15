//! Bread-chain recipe (hub pods), as `docs/live-steering.md` gives it to a first-person scout,
//! replayed with the same world commands the game's input sends. Two pods on different sides of
//! the HQ, each with its own trunk:
//!
//! ```text
//! 3–4 Farms ─► Mill ─► Hub flag ─(trunk)─► HQ flag
//!                       │    ▲
//!              Bakery (leaf)  Well (leaf)
//! ```
//!
//! Every road is split into 2–3 step segments, like `--split`. Sites are chosen as the tools rank
//! the `?agent` snapshot's lists: `place-flag.mjs --new` takes the open tile nearest the side with
//! four free neighbours and a road to the HQ flag; `place.mjs --connect-to` takes the shortest road
//! to the target (Farms: room for fields, then short even roads), joining the target's branch when
//! the target itself has no room; Farms keep 4 steps apart where they can (`--spread 4`). Keep all
//! is on for Bread only. Both Bakeries must then run 6,000 ticks without a pause within the first
//! 20,000 ticks.

use sim::*;

/// Seed 7: HQ at 32,32 with its flag at 32,33. Open grass lies west and north; mountains east.
const SEED: u64 = 7;
/// The recipe's two sides (west, south) and each pod's Farms. Seven Farms grow a little less
/// grain than two Bakeries use, so a streak lives on buffered grain and the layout matters. From
/// each of the 41 start ticks 0, 10, ..., 400 these sides kept both Bakeries running at least
/// 16,556 ticks in a row within 20,000. North 32,29 with south 32,36 passed from 26 of them; west
/// 27,33 or 28,32 instead of 28,33 from none, so the tiles must be exact.
const PODS: [((u32, u32), usize); 2] = [((28, 33), 4), ((32, 37), 3)];
/// Ticks the world runs before the first command: the live game runs a little before a scout
/// pauses it.
const STARTS: [u32; 5] = [0, 100, 200, 300, 400];
/// Sites the snapshot lists round a focus: building sites, open flag sites.
const BUILD_SITES: usize = 64;
const OPEN_SITES: usize = 32;
/// Farms keep this many steps from other Farms where they can; a Farm wants this much field room.
const SPREAD: u32 = 4;
const ROOM: usize = 12;

/// The scout's distance: walk-ground coordinates (odd rows half a step east) to a thousandth of
/// a step, then the row and column, as `nearer` in tools/steer.mjs ranks sites. Hex grids have
/// many exact ties (28,30 and 26,31 are both √7 from 28,33).
fn ground_key(map: &Map, n: NodeId, near: NodeId) -> (i64, NodeId) {
    let at = |n: NodeId| {
        let (x, y) = map.xy(n);
        (x as f64 + (y % 2) as f64 / 2., y as f64 * 3f64.sqrt() / 2.)
    };
    let ((ax, ay), (bx, by)) = (at(n), at(near));
    (((ax - bx).hypot(ay - by) * 1000.).round() as i64, n)
}

fn nearest(map: &Map, mut nodes: Vec<NodeId>, near: NodeId) -> Vec<NodeId> {
    nodes.sort_by_key(|&n| ground_key(map, n, near));
    nodes
}

/// Where to put flags on a new road of `len` steps so its segments are 2–3 steps long, as
/// `tools/place.mjs --split` plans them: `legal(i)` says whether the tile `i` steps from the start
/// takes a flag. Shortest longest segment first, then the most segments (more 2s). The result
/// lists the step counts from the start, in order; empty if the road needs no split.
fn split_points(len: usize, legal: impl Fn(usize) -> bool) -> Vec<usize> {
    for longest in 3..=len.max(3) {
        // best[i]: most segments ending at step i, and the cut before it.
        let mut best: Vec<Option<(usize, usize)>> = vec![None; len + 1];
        best[0] = Some((0, 0));
        for i in 2..=len {
            if i < len && !legal(i) { continue; }
            best[i] = (2..=longest.min(i)).filter_map(|s| best[i - s].map(|(n, _)| (n + 1, i - s))).max();
        }
        if best[len].is_some() {
            let mut points = Vec::new();
            let mut at = best[len].unwrap().1;
            while at > 0 {
                points.push(at);
                at = best[at].unwrap().1;
            }
            points.reverse();
            return points;
        }
    }
    Vec::new()
}

/// Draw a road from the flag at `from` to the flag at `to` and split it.
fn road(world: &mut World, from: NodeId, to: NodeId) {
    let path = world.find_road_path(from, to).expect("road path");
    world.apply(Command::BuildRoad { from, to }).expect("road");
    // `path[i - 1]` is i steps from `from`; flags keep a step apart from every other flag.
    let points = split_points(path.len(), |i| world.can_place_flag(path[i - 1]));
    let mut placed: Vec<usize> = Vec::new();
    for i in points {
        if placed.last().is_some_and(|&p| i - p < 2) { continue; }
        world.apply(Command::PlaceFlag(path[i - 1])).expect("split flag");
        placed.push(i);
    }
}

/// Free grass round a Farm site for its fields (scratch study's measure).
fn farm_room(world: &World, node: NodeId) -> usize {
    let m = &world.map;
    let mut fp = world.footprint(Size::Large, node);
    fp.push(node);
    let gate = m.neighbor(node, SE);
    world.nodes_within(node, 4).into_iter().filter(|&n| {
        let i = n as usize;
        m.dist(n, node) >= 2 && !fp.contains(&n) && Some(n) != gate && m.terrain[i] == Terrain::Grass
            && m.object[i] == Object::None && m.road[i].is_none() && !world.ruins.blocks(n)
            && m.neighbors(n).all(|nb| !fp.contains(&nb) && Some(nb) != gate
                && !matches!(m.object[nb as usize], Object::Building(_) | Object::Flag(_)))
    }).count()
}

/// Road-passable neighbours: what a hub needs for a trunk and three spurs.
fn free_neighbours(world: &World, n: NodeId) -> usize {
    let m = &world.map;
    m.neighbors(n).filter(|&x| {
        let i = x as usize;
        m.terrain[i] != Terrain::Water && m.object[i] == Object::None && m.road[i].is_none() && !world.ruins.blocks(x)
    }).count()
}

/// `place-flag --new --near SIDE --connect-to HQ --split`: of the open tiles nearest the side
/// with a road to the HQ flag, one with four free neighbours (a trunk and three spurs) if any.
fn hub(world: &mut World, near: NodeId, to: NodeId) -> NodeId {
    let open: Vec<_> = world.nodes_within(near, 12).into_iter()
        .filter(|&n| world.can_place_flag(n) && world.map.road[n as usize].is_none()).collect();
    let mut open: Vec<_> = nearest(&world.map, open, near).into_iter().take(OPEN_SITES)
        .filter(|&n| world.find_road_path(to, n).is_some()).collect();
    if open.iter().any(|&n| free_neighbours(world, n) >= 4) {
        open.retain(|&n| free_neighbours(world, n) >= 4);
    }
    let n = *open.first().unwrap_or_else(|| panic!("no hub near {:?}", world.map.xy(near)));
    world.apply(Command::PlaceFlag(n)).unwrap();
    road(world, n, to);
    n
}

/// Road steps from a new building's flag to the nearest of `targets`, with its footprint in
/// the way, as `World::find_road_path` would search after placement. (snapshot `roadLen`)
fn link(world: &World, kind: BuildingKind, site: NodeId, targets: &[NodeId]) -> Option<(usize, NodeId)> {
    let m = &world.map;
    let gate = m.neighbor(site, SE)?;
    // A flag already on the branch, or a split of a road between two of its flags: no new road.
    if targets.contains(&gate) { return Some((0, gate)); }
    if let Some(r) = m.road[gate as usize] {
        let ends = world.roads[r as usize].ends.map(|f| world.flags[f as usize].node);
        return ends.iter().all(|e| targets.contains(e)).then_some((0, gate));
    }
    if m.object[gate as usize] != Object::None { return None; }
    let mut seen = vec![false; m.len()];
    for n in world.footprint(kind.size(), site).into_iter().chain([site, gate]) {
        seen[n as usize] = true;
    }
    let mut queue = std::collections::VecDeque::from([(gate, 0)]);
    while let Some((n, depth)) = queue.pop_front() {
        for next in m.neighbors(n) {
            let i = next as usize;
            if seen[i] { continue; }
            seen[i] = true;
            if targets.contains(&next) { return Some((depth + 1, next)); }
            if depth + 1 < 40 && m.terrain[i] != Terrain::Water && m.object[i] == Object::None && m.road[i].is_none()
                && !world.ruins.blocks(next) {
                queue.push_back((next, depth + 1));
            }
        }
    }
    None
}

/// Flags whose way to the HQ passes `flag` (including it): its branch. Bakery flags stay leaves.
fn behind(world: &World, flag: NodeId) -> Vec<NodeId> {
    let (_, via) = world.flag_dijkstra(world.hq_flag());
    let bakeries: Vec<_> = world.buildings.iter().filter(|b| b.kind == BuildingKind::Bakery).map(|b| b.flag).collect();
    (0..world.flags.len() as u32).filter(|f| !bakeries.contains(f)).filter(|&f| {
        let mut at = f;
        loop {
            if world.flags[at as usize].node == flag { return true; }
            let Some(r) = via[at as usize] else { return false };
            let [a, b] = world.roads[r as usize].ends;
            at = if a == at { b } else { a };
        }
    }).map(|f| world.flags[f as usize].node).collect()
}

/// `place.mjs KIND --near TO --connect-to TO [--spread 4] --split`. Returns the building's flag.
fn building(world: &mut World, kind: BuildingKind, to: NodeId) -> NodeId {
    let map = &world.map;
    let spread = if kind == BuildingKind::Farm { SPREAD } else { 0 };
    let same: Vec<_> = world.buildings.iter().filter(|b| b.kind == kind).map(|b| b.node).collect();
    let legal: Vec<_> = world.nodes_within(to, 12).into_iter()
        .filter(|&n| world.can_place(kind, n) && map.neighbor(n, SE) != Some(to)).collect();
    let listed: Vec<_> = nearest(map, legal, to).into_iter().take(BUILD_SITES).collect();
    let pick = |targets: &[NodeId]| -> Option<(NodeId, NodeId)> {
        let mut linked: Vec<_> = listed.iter().filter_map(|&n| link(world, kind, n, targets).map(|(l, t)| (n, l, t))).collect();
        if linked.iter().any(|&(n, ..)| same.iter().all(|&b| map.dist(n, b) >= spread)) {
            linked.retain(|&(n, ..)| same.iter().all(|&b| map.dist(n, b) >= spread));
        }
        let d = |n| ground_key(map, n, to);
        if kind == BuildingKind::Farm {
            if linked.iter().any(|&(n, ..)| farm_room(world, n) >= ROOM) {
                linked.retain(|&(n, ..)| farm_room(world, n) >= ROOM);
            }
            // A 3-step segment carries less than a 2-step one: odd roads cost a little.
            let score = |&(n, l, _): &(NodeId, usize, NodeId)| l as i32 * 2 + if l % 2 == 1 { 6 } else { 0 } - farm_room(world, n).min(24) as i32 * 3;
            linked.sort_by_key(|&(n, l, t)| (score(&(n, l, t)), d(n)));
        } else {
            linked.sort_by_key(|&(n, l, _)| (l, d(n)));
        }
        linked.first().map(|&(n, _, t)| (n, t))
    };
    let (n, target) = pick(&[to]).or_else(|| pick(&behind(world, to)))
        .unwrap_or_else(|| panic!("no {kind:?} site linking to {:?}", map.xy(to)));
    let gate = map.neighbor(n, SE).unwrap();
    world.apply(Command::PlaceBuilding(kind, n)).unwrap();
    if gate != target { road(world, gate, target); }
    gate
}

/// The recipe after `start` ticks: Keep all on Bread; per side a hub with its Bakery, Mill and
/// Well; then each pod's Farms round its Mill.
fn pods(seed: u64, start: u32) -> World {
    use BuildingKind::*;
    let mut world = World::new(seed);
    for _ in 0..start { world.tick(); }
    world.apply(Command::KeepAll { ware: Ware::Bread, on: true }).unwrap();
    let hq = world.flags[world.hq_flag() as usize].node;
    let mut mills = Vec::new();
    for ((col, row), _) in PODS {
        let side = world.map.node(col, row);
        let hub = hub(&mut world, side, hq);
        building(&mut world, Bakery, hub);
        mills.push(building(&mut world, Mill, hub));
        building(&mut world, Well, hub);
    }
    for (mill, (_, farms)) in mills.into_iter().zip(PODS) {
        for _ in 0..farms { building(&mut world, Farm, mill); }
    }
    world
}

/// Not paused as the `?agent` snapshot reports it (Keep all leaves no stock target for Bread).
fn running(b: &Building) -> bool {
    b.is_active() && b.staffed && (b.work_timer > 0 || (b.output.len() < OUTPUT_CAP && b.inputs_ready()))
}

/// The longest stretch (ticks) in which both Bakeries run, and the tick it ends, within `limit`.
fn best_streak(world: &mut World, limit: u32) -> (u32, u32) {
    let bakeries: Vec<_> = (0..world.buildings.len()).filter(|&i| world.buildings[i].kind == BuildingKind::Bakery).collect();
    let (mut streak, mut best, mut at) = (0, 0, 0);
    for tick in 1..=limit {
        world.tick();
        if bakeries.iter().all(|&i| running(&world.buildings[i])) {
            streak += 1;
            if streak > best {
                (best, at) = (streak, tick);
            }
        } else {
            streak = 0;
        }
        if best >= 6_000 {
            break;
        }
    }
    (best, at)
}

#[test]
fn hub_pods_keep_both_bakeries_running_for_6000_ticks() {
    for start in STARTS {
        let mut world = pods(SEED, start);
        let count = |kind| world.buildings.iter().filter(|b| b.kind == kind).count();
        let kinds = [BuildingKind::Bakery, BuildingKind::Mill, BuildingKind::Well, BuildingKind::Farm];
        assert_eq!(kinds.map(count), [2, 2, 2, 7]);
        let (dist, _) = world.flag_dijkstra(world.hq_flag());
        assert!(dist.iter().all(|&d| d != UNREACHABLE), "every flag linked to the HQ");
        for b in world.buildings.iter().filter(|b| b.kind == BuildingKind::Bakery) {
            let flag = &world.flags[b.flag as usize];
            assert_eq!(flag.roads.len(), 1, "Bakery flag {:?} is a leaf", world.map.xy(flag.node));
        }
        // 2–3 step segments, except where no tile of a longer one can take a flag (`--split`
        // leaves those and reports them as `unsplit`).
        for r in &world.roads {
            let len = r.path.len() - 1;
            assert!(len >= 2 && (len <= 3 || !(2..=len - 2).any(|i| world.can_place_flag(r.path[i]))),
                "segment of {len} steps from {:?}", world.map.xy(r.path[0]));
        }
        if start == 0 {
            for r in &world.roads {
                let [a, b] = r.ends.map(|f| world.map.xy(world.flags[f as usize].node));
                println!("road {a:?} - {b:?} {}", r.path.len() - 1);
            }
        }
        let (best, at) = best_streak(&mut world, 20_000);
        let p = world.produced;
        println!("start {start}: best streak {best} ending at tick {at}; produced Grain {} Flour {} Water {} Bread {}",
            p[Ware::Grain], p[Ware::Flour], p[Ware::Water], p[Ware::Bread]);
        assert!(best >= 6_000, "from start tick {start}, both Bakeries ran at most {best} ticks without a pause (to tick {at})");
    }
}
