//! Bread-chain hub pods: the layout `docs/live-steering.md` ("Bread chain (economy)" under "Goal trials") gives a
//! first-person scout, and a picker that finds one on any map. Two pods on different sides of the
//! HQ, each a hub flag with its own trunk road to the HQ flag:
//!
//! ```text
//! 2–5 Farms ─► Mill ─► Hub flag ─(trunk)─► HQ flag
//!                       │    ▲
//!              Bakery (leaf)  Well (leaf)
//! ```
//!
//! The placement functions choose sites the way the first-person tools (`tools/place-flag.mjs
//! --new`, `tools/place.mjs --connect-to ... --split`) rank the `?agent` snapshot's lists, and
//! build with the same world commands the game's input sends. [`plan`] tries hub pairs on a copy
//! of the world with those functions, so the game's `?agent` snapshot (`podPlan`), the tools that
//! read it (`--pod N`) and `crates/sim/tests/bread_pods.rs` all follow one layout. Nothing here
//! runs during play: the game calls [`plan`] only for `?agent` pages.

use crate::{
    Building, BuildingKind, Command, Map, NodeId, OUTPUT_CAP, Object, SE, Size, Stock, Terrain,
    Ware, World,
};

/// Farms keep this many steps from other Farms where they can (`--spread 4`).
pub const SPREAD: u32 = 4;
/// A Farm wants this much field room ([`farm_room`]) where any site has it.
pub const ROOM: usize = 12;
/// Farms per pod in the first [`Search`]: the first pod's Mill gets four, the second's three.
/// Seven Farms grow a little less grain than two Bakeries use, so a streak lives on buffered
/// grain. The start stock's 30 Stone allows no eighth Farm (3 Stone each).
pub const FARMS: [usize; 2] = [4, 3];
/// Sites the `?agent` snapshot lists round a focus: building sites, open flag sites.
const BUILD_SITES: usize = 64;
const OPEN_SITES: usize = 32;

/// Is `n` open to a new road (as `World::find_road_path` searches)?
pub fn passable(world: &World, n: NodeId) -> bool {
    let m = &world.map;
    let i = n as usize;
    m.terrain[i] != Terrain::Water
        && m.object[i] == Object::None
        && m.road[i].is_none()
        && !world.ruins.blocks_road(n)
}

/// The road a new flag at `from` would need to the nearest of `targets` (flag nodes), as steps
/// and the target, searching like `World::find_road_path` (40 steps) with `blocked` (a future
/// building) in the way. With `kind`, `from` is that building's site: its southeast flag may
/// already sit on a target (no road, 0 steps) or split a road between two targets (0 steps);
/// on any other flag or road it joins something else, so there is no link. (Snapshot `roadLen`.)
pub fn link(
    world: &World,
    kind: Option<BuildingKind>,
    from: NodeId,
    targets: &[NodeId],
) -> Option<(u32, NodeId)> {
    let map = &world.map;
    let mut seen = vec![false; map.len()];
    let start = match kind {
        Some(kind) => {
            let gate = map.neighbor(from, SE)?;
            if targets.contains(&gate) {
                return Some((0, gate));
            }
            if let Some(r) = map.road[gate as usize] {
                let ends = world.roads[r as usize]
                    .ends
                    .map(|f| world.flags[f as usize].node);
                return ends
                    .iter()
                    .all(|e| targets.contains(e))
                    .then_some((0, gate));
            }
            if world.flag_at(gate).is_some() {
                return None;
            }
            for n in world.footprint(kind.size(), from).into_iter().chain([from]) {
                seen[n as usize] = true;
            }
            gate
        }
        None => from,
    };
    seen[start as usize] = true;
    let mut queue = std::collections::VecDeque::from([(start, 0)]);
    while let Some((n, depth)) = queue.pop_front() {
        for next in map.neighbors(n) {
            let i = next as usize;
            if seen[i] {
                continue;
            }
            seen[i] = true;
            if targets.contains(&next) && world.flag_at(next).is_some() {
                return Some((depth + 1, next));
            }
            if depth + 1 < 40 && passable(world, next) {
                queue.push_back((next, depth + 1));
            }
        }
    }
    None
}

/// Free grass round a Farm at `site` for its fields: tiles 2–4 steps away, clear and not
/// beside the footprint, its flag or another building or flag. The headless bread-pod study
/// ranked Farms by this (at least 12 kept Farms productive). (Snapshot `room`.)
pub fn farm_room(world: &World, site: NodeId) -> usize {
    let map = &world.map;
    let mut covered = world.footprint(Size::Large, site);
    covered.push(site);
    let gate = map.neighbor(site, SE);
    world
        .nodes_within(site, 4)
        .into_iter()
        .filter(|&n| {
            let i = n as usize;
            map.dist(n, site) >= 2
                && !covered.contains(&n)
                && Some(n) != gate
                && map.terrain[i] == Terrain::Grass
                && passable(world, n)
                && map.neighbors(n).all(|m| {
                    !covered.contains(&m)
                        && Some(m) != gate
                        && !matches!(
                            map.object[m as usize],
                            Object::Building(_) | Object::Flag(_)
                        )
                })
        })
        .count()
}

/// Neighbours open to a road: a hub flag needs one per spur and one for its trunk. (Snapshot `free`.)
pub fn free_neighbours(world: &World, n: NodeId) -> usize {
    world
        .map
        .neighbors(n)
        .filter(|&m| passable(world, m))
        .count()
}

/// The tools' distance: walk-ground coordinates (odd rows half a step east) to a thousandth of a
/// step, then the node (row, then column), as `nearer` in tools/steer.mjs ranks sites. Hex grids
/// have many exact ties (28,30 and 26,31 are both √7 from 28,33).
pub fn ground_key(map: &Map, n: NodeId, near: NodeId) -> (i64, NodeId) {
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
/// `planSplits` in tools/steer.mjs plans them: `legal(i)` says whether the tile `i` steps from the
/// start takes a flag. Shortest longest segment first, then the most segments (more 2s). The
/// result lists the step counts from the start, in order; empty if the road needs no split.
pub fn split_points(len: usize, legal: impl Fn(usize) -> bool) -> Vec<usize> {
    for longest in 3..=len.max(3) {
        // best[i]: most segments ending at step i, and the cut before it.
        let mut best: Vec<Option<(usize, usize)>> = vec![None; len + 1];
        best[0] = Some((0, 0));
        for i in 2..=len {
            if i < len && !legal(i) {
                continue;
            }
            best[i] = (2..=longest.min(i))
                .filter_map(|s| best[i - s].map(|(n, _)| (n + 1, i - s)))
                .max();
        }
        if let Some((_, mut at)) = best[len] {
            let mut points = Vec::new();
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

/// Draw a road from the flag at `from` to the flag at `to` and split it (`--split`). Returns its
/// steps.
pub fn split_road(world: &mut World, from: NodeId, to: NodeId) -> Result<usize, &'static str> {
    let path = world.find_road_path(from, to).ok_or("no road path")?;
    world.apply(Command::BuildRoad { from, to })?;
    // `path[i - 1]` is i steps from `from`; flags keep a step apart from every other flag.
    let points = split_points(path.len(), |i| world.can_place_flag(path[i - 1]));
    let mut placed: Vec<usize> = Vec::new();
    for i in points {
        if placed.last().is_some_and(|&p| i - p < 2) {
            continue;
        }
        world.apply(Command::PlaceFlag(path[i - 1]))?;
        placed.push(i);
    }
    Ok(path.len())
}

/// Flags whose way to the HQ passes `flag` (including it): its branch, as `branchFlags` in
/// tools/steer.mjs finds it. Bakery flags are left out, so a Bakery stays a leaf.
pub fn branch(world: &World, flag: NodeId) -> Vec<NodeId> {
    let (_, via) = world.flag_dijkstra(world.hq_flag());
    let bakeries: Vec<_> = world
        .buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Bakery)
        .map(|b| b.flag)
        .collect();
    (0..world.flags.len() as u32)
        .filter(|f| !bakeries.contains(f))
        .filter(|&f| {
            let mut at = f;
            loop {
                if world.flags[at as usize].node == flag {
                    return true;
                }
                let Some(r) = via[at as usize] else {
                    return false;
                };
                let [a, b] = world.roads[r as usize].ends;
                at = if a == at { b } else { a };
            }
        })
        .map(|f| world.flags[f as usize].node)
        .collect()
}

/// `place-flag.mjs --new --near NEAR --connect-to TO --split`: of the open tiles nearest `near`
/// with a road to the flag at `to`, one with four free neighbours (a trunk and three spurs) if
/// any; `prefer` first when it qualifies (`--pod`). Places the flag and its split trunk; returns
/// the flag and the trunk's steps.
pub fn place_hub(
    world: &mut World,
    near: NodeId,
    to: NodeId,
    prefer: Option<NodeId>,
) -> Result<(NodeId, usize), &'static str> {
    let open: Vec<_> = world
        .nodes_within(near, 12)
        .into_iter()
        .filter(|&n| world.can_place_flag(n) && world.map.road[n as usize].is_none())
        .collect();
    let mut open: Vec<_> = nearest(&world.map, open, near)
        .into_iter()
        .take(OPEN_SITES)
        .filter(|&n| link(world, None, n, &[to]).is_some())
        .collect();
    let n = match prefer.filter(|p| open.contains(p)) {
        Some(p) => p,
        None => {
            if open.iter().any(|&n| free_neighbours(world, n) >= 4) {
                open.retain(|&n| free_neighbours(world, n) >= 4);
            }
            *open
                .first()
                .ok_or("no open hub site with a road to the HQ flag")?
        }
    };
    world.apply(Command::PlaceFlag(n))?;
    let trunk = split_road(world, n, to)?;
    Ok((n, trunk))
}

/// `place.mjs KIND --near TO --connect-to TO [--spread 4] --split`: the listed site with the
/// shortest road to the flag at `to` (Farms: room for fields, then short even roads), joining
/// `to`'s [`branch`] when no site reaches `to` itself; `prefer` first when it is listed with a
/// road (`--pod`). Places it and its split road; returns the site and its flag.
pub fn place_building(
    world: &mut World,
    kind: BuildingKind,
    to: NodeId,
    prefer: Option<NodeId>,
) -> Result<(NodeId, NodeId), &'static str> {
    let map = &world.map;
    let spread = if kind == BuildingKind::Farm {
        SPREAD
    } else {
        0
    };
    let same: Vec<_> = world
        .buildings
        .iter()
        .filter(|b| b.kind == kind)
        .map(|b| b.node)
        .collect();
    let legal: Vec<_> = world
        .nodes_within(to, 12)
        .into_iter()
        .filter(|&n| world.can_place(kind, n) && map.neighbor(n, SE) != Some(to))
        .collect();
    let listed: Vec<_> = nearest(map, legal, to)
        .into_iter()
        .take(BUILD_SITES)
        .collect();
    let pick = |targets: &[NodeId]| -> Option<(NodeId, NodeId)> {
        let mut linked: Vec<_> = listed
            .iter()
            .filter_map(|&n| link(world, Some(kind), n, targets).map(|(l, t)| (n, l, t)))
            .collect();
        if let Some(&(n, _, t)) = linked.iter().find(|&&(n, ..)| Some(n) == prefer) {
            return Some((n, t));
        }
        if linked
            .iter()
            .any(|&(n, ..)| same.iter().all(|&b| map.dist(n, b) >= spread))
        {
            linked.retain(|&(n, ..)| same.iter().all(|&b| map.dist(n, b) >= spread));
        }
        let d = |n| ground_key(map, n, to);
        if kind == BuildingKind::Farm {
            let room: Vec<_> = linked.iter().map(|&(n, ..)| farm_room(world, n)).collect();
            let roomy = room.iter().any(|&r| r >= ROOM);
            // A 3-step segment carries less than a 2-step one: odd roads cost a little.
            let score = |l: u32, r: usize| {
                l as i32 * 2 + if l % 2 == 1 { 6 } else { 0 } - r.min(24) as i32 * 3
            };
            let mut scored: Vec<_> = linked
                .iter()
                .zip(room)
                .filter(|&(_, r)| !roomy || r >= ROOM)
                .map(|(&(n, l, t), r)| ((score(l, r), d(n)), n, t))
                .collect();
            scored.sort();
            scored.first().map(|&(_, n, t)| (n, t))
        } else {
            linked.sort_by_key(|&(n, l, _)| (l, d(n)));
            linked.first().map(|&(n, _, t)| (n, t))
        }
    };
    let (n, target) = pick(&[to])
        .or_else(|| pick(&branch(world, to)))
        .ok_or("no site with a road to the flag")?;
    let gate = map.neighbor(n, SE).unwrap();
    world.apply(Command::PlaceBuilding(kind, n))?;
    if gate != target {
        split_road(world, gate, target)?;
    }
    Ok((n, gate))
}

/// One pod as built: the hub flag, its trunk's steps, and the building sites (their flags are
/// the southeast neighbours).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pod {
    pub hub: NodeId,
    pub trunk: usize,
    pub bakery: NodeId,
    pub mill: NodeId,
    pub well: NodeId,
    pub farms: Vec<NodeId>,
}

/// The recipe from the pods' hub tiles: Bakery, Mill and Well round each hub (first pod first),
/// then each pod's Farms round its Mill, as the tools place them: as many as `plan` has, or
/// [`FARMS`] without one. With `plan`, each step prefers the planned tile, as `--pod N` does.
/// Stops at the first step that finds no site.
pub fn build(
    world: &mut World,
    hubs: [NodeId; 2],
    plan: Option<&[Pod; 2]>,
) -> Result<[Pod; 2], &'static str> {
    let farms = plan.map_or(FARMS, |p| [p[0].farms.len(), p[1].farms.len()]);
    build_with(world, hubs, farms, plan)
}

fn build_with(
    world: &mut World,
    hubs: [NodeId; 2],
    farms: [usize; 2],
    plan: Option<&[Pod; 2]>,
) -> Result<[Pod; 2], &'static str> {
    use BuildingKind::*;
    let hq = world.flags[world.hq_flag() as usize].node;
    let mut pods = Vec::new();
    for (i, near) in hubs.into_iter().enumerate() {
        let planned = plan.map(|p| &p[i]);
        let (hub, trunk) = place_hub(world, near, hq, planned.map(|p| p.hub))?;
        let (bakery, _) = place_building(world, Bakery, hub, planned.map(|p| p.bakery))?;
        let (mill, _) = place_building(world, Mill, hub, planned.map(|p| p.mill))?;
        let (well, _) = place_building(world, Well, hub, planned.map(|p| p.well))?;
        pods.push(Pod {
            hub,
            trunk,
            bakery,
            mill,
            well,
            farms: Vec::new(),
        });
    }
    for (i, pod) in pods.iter_mut().enumerate() {
        let mill_flag = world.map.neighbor(pod.mill, SE).unwrap();
        for f in 0..farms[i] {
            let prefer = plan.and_then(|p| p[i].farms.get(f).copied());
            pod.farms
                .push(place_building(world, Farm, mill_flag, prefer)?.0);
        }
    }
    Ok(pods.try_into().unwrap())
}

/// A Bakery that isn't paused as the `?agent` snapshot reports it (Keep all on Bread leaves no
/// stock target): staffed and baking, or with room for bread and both inputs on hand.
pub fn bakery_running(b: &Building) -> bool {
    b.is_active()
        && b.staffed
        && (b.work_timer > 0 || (b.output.len() < OUTPUT_CAP && b.inputs_ready()))
}

/// The headless trial a layout must pass before [`Planner`] offers it: from each of these tick
/// offsets after planning (the scout pauses a little after the plan appears), build it with Keep
/// all on Bread and run until both Bakeries have run [`TRIAL_STREAK`] ticks without a pause,
/// within [`TRIAL_LIMIT`] ticks. Six starts, not three: a layout can pass 0, 400 and 800 and
/// still stall from a start in between (seed 36's first 2+5 layout once workers walk in, #57).
pub const TRIAL_STARTS: [u32; 6] = [0, 100, 300, 400, 600, 800];
pub const TRIAL_LIMIT: u32 = 20_000;
pub const TRIAL_STREAK: u32 = 6_000;

/// One way to look for layouts: which hub tiles, which pairs of them, how the Farms split between
/// the pods, and how many pairs to build and trial.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Search {
    /// Hub tiles within this many steps of the HQ flag...
    pub radius: u32,
    /// ...with a trunk of 2 to this many road steps.
    pub trunk: usize,
    /// Hubs on different sides of the HQ flag: the cosine of the angle between their directions
    /// is at most this (0: at least a right angle apart).
    pub side: f64,
    /// Farms round each pod's Mill.
    pub farms: [usize; 2],
    /// Hub pairs built in full (those whose hubs scored best alone), and ranked layouts trialled
    /// at most.
    pub pairs: usize,
    pub trials: usize,
}

/// The searches [`Planner`] works through, in order, until a layout passes every trial. The first
/// is the original picker; the later ones run only on maps where it finds nothing that passes,
/// so a map it covers keeps its plan. They move one Farm, then two, from the first pod's Mill to
/// the second's. Run the ignored `bread_pods` report for current seed coverage.
pub const SEARCHES: [Search; 3] = [
    Search {
        radius: 6,
        trunk: 4,
        side: 0.,
        farms: FARMS,
        pairs: 60,
        trials: 6,
    },
    Search {
        radius: 6,
        trunk: 4,
        side: 0.,
        farms: [3, 4],
        pairs: 60,
        trials: 6,
    },
    Search {
        radius: 6,
        trunk: 4,
        side: 0.,
        farms: [2, 5],
        pairs: 60,
        trials: 6,
    },
];

/// What [`Planner`] chose, with what the layout costs and whether it fits.
#[derive(Clone, Debug)]
pub struct PodPlan {
    pub hq_flag: NodeId,
    pub pods: [Pod; 2],
    /// Plank, Stone and Tools the buildings take (Tools: one set per worker that needs one).
    pub cost: Stock,
    /// The warehouses' Plank, Stone and Tools when planned.
    pub stock: Stock,
    /// Best both-working streak of each trial (one per [`TRIAL_STARTS`] entry, until one fails).
    pub streaks: Vec<u32>,
    /// Layouts trialled, this one included, over all searches.
    pub tried: usize,
    /// The [`SEARCHES`] entry that found it (0 for the original picker).
    pub search: usize,
    /// Both trunks are in the search's range, the start stock covers the cost and every trial
    /// passed. When false, `reason` says why; the pods are then the first layout trialled, for
    /// reference only.
    pub fits: bool,
    pub reason: Option<&'static str>,
}

/// Ground-plane direction from `a` to `b`, in steps.
fn direction(map: &Map, a: NodeId, b: NodeId) -> (f64, f64) {
    let at = |n: NodeId| {
        let (x, y) = map.xy(n);
        (x as f64 + (y % 2) as f64 / 2., y as f64 * 3f64.sqrt() / 2.)
    };
    let ((ax, ay), (bx, by)) = (at(a), at(b));
    (bx - ax, by - ay)
}

/// Hubs on different sides of the HQ flag (`side`: see [`Search::side`]), in products and sums
/// only, so the browser build agrees with the native one to the last bit.
fn apart(map: &Map, hq: NodeId, a: NodeId, b: NodeId, side: f64) -> bool {
    let (da, db) = (direction(map, hq, a), direction(map, hq, b));
    let dot = da.0 * db.0 + da.1 * db.1;
    dot <= 0.
        || (side > 0.
            && dot * dot <= side * side * (da.0 * da.0 + da.1 * da.1) * (db.0 * db.0 + db.1 * db.1))
}

/// Field room of the built Farms, each capped at 24: the headless study's best single sign of a
/// layout that keeps grain coming (higher is better).
fn room(world: &World, pods: &[Pod]) -> i64 {
    pods.iter()
        .flat_map(|p| &p.farms)
        .map(|&f| farm_room(world, f).min(24) as i64)
        .sum()
}

/// Road steps (flag-graph cost) goods travel: Farms to the Mill flag; Mill, Well and Bakery to
/// the hub. Breaks ties between layouts with equal room (lower is better).
fn haul(world: &World, pods: &[Pod]) -> i64 {
    let flag = |site: NodeId| {
        world
            .flag_at(world.map.neighbor(site, SE).unwrap())
            .unwrap()
    };
    let steps =
        |from: NodeId, to: u32| i64::from(world.flag_dijkstra(to).0[flag(from) as usize].min(99));
    pods.iter()
        .map(|p| {
            let (hub, mill) = (world.flag_at(p.hub).unwrap(), flag(p.mill));
            p.farms.iter().map(|&f| steps(f, mill)).sum::<i64>()
                + steps(p.mill, hub)
                + steps(p.well, hub)
                + steps(p.bakery, hub)
        })
        .sum()
}

/// Hub tiles worth trying: open ground with four free neighbours and a road of 2 to
/// `search.trunk` steps to the HQ flag, within `search.radius`, nearest the HQ flag first.
fn hub_candidates(world: &World, hq: NodeId, search: &Search) -> Vec<NodeId> {
    let open: Vec<_> = world
        .nodes_within(hq, search.radius)
        .into_iter()
        .filter(|&n| {
            world.can_place_flag(n)
                && world.map.road[n as usize].is_none()
                && free_neighbours(world, n) >= 4
                && world
                    .find_road_path(hq, n)
                    .is_some_and(|p| (2..=search.trunk).contains(&p.len()))
        })
        .collect();
    nearest(&world.map, open, hq)
}

/// One hub's pod built alone on a copy (hub, leaves and the larger pod's Farms), scored by
/// [`room`]; `None` when the hub doesn't come out where asked or its trunk is out of range.
fn single(world: &World, hq: NodeId, hub: NodeId, search: &Search) -> Option<i64> {
    let mut w = world.clone();
    let (h, trunk) = place_hub(&mut w, hub, hq, Some(hub)).ok()?;
    if h != hub || !(2..=search.trunk).contains(&trunk) {
        return None;
    }
    let mut farms = Vec::new();
    place_building(&mut w, BuildingKind::Bakery, h, None).ok()?;
    let mill = place_building(&mut w, BuildingKind::Mill, h, None).ok()?.0;
    place_building(&mut w, BuildingKind::Well, h, None).ok()?;
    let mill_flag = w.map.neighbor(mill, SE).unwrap();
    for _ in 0..search.farms[0].max(search.farms[1]) {
        farms.push(
            place_building(&mut w, BuildingKind::Farm, mill_flag, None)
                .ok()?
                .0,
        );
    }
    Some(farms.iter().map(|&f| farm_room(&w, f).min(24) as i64).sum())
}

/// The whole layout from hubs `a` and `b` on a copy, with its [`room`] and [`haul`]; `None` when
/// a step finds no site or a hub or trunk doesn't come out as planned.
fn pair(world: &World, a: NodeId, b: NodeId, search: &Search) -> Option<(i64, i64, [Pod; 2])> {
    let mut w = world.clone();
    let pods = build_with(&mut w, [a, b], search.farms, None).ok()?;
    if pods[0].hub != a
        || pods[1].hub != b
        || !pods.iter().all(|p| (2..=search.trunk).contains(&p.trunk))
    {
        return None;
    }
    Some((room(&w, &pods), haul(&w, &pods), pods))
}

/// One trial in progress: the world, the ticks left before building, then the streak count.
struct Trial {
    world: World,
    warmup: u32,
    bakeries: Vec<usize>,
    ticks: u32,
    streak: u32,
    best: u32,
}

/// Where the planner is in the current search. Hubs: each hub candidate (nearest the HQ flag
/// first) scored alone by [`single`]. Pairs: the [`Search::pairs`] pairs of hubs on different
/// sides of the HQ (in either order) with the most room between them alone, built in full by
/// [`pair`]. Trials: the layouts by [`room`] (more first), then [`haul`], then the hubs' order,
/// trialled in turn, skipping any an earlier search trialled.
enum Stage {
    Hubs {
        hubs: Vec<NodeId>,
        scored: Vec<(i64, usize, NodeId)>,
    },
    Pairs {
        pairs: Vec<(usize, usize, NodeId, NodeId)>,
        built: Vec<(i64, i64, usize, usize, [Pod; 2])>,
    },
    Trials,
}

/// Why there is no plan, or the plan doesn't fit (the snapshot's `reason`).
pub const NO_SITES: &str = "no two hubs on different sides leave sites for all thirteen buildings, with the seven Farms split 4+3, 3+4 or 2+5";
pub const NO_STREAK: &str = "no layout kept both Bakeries running in the headless trials with seven Farms split 4+3, 3+4 or 2+5, and the start stock's Stone allows no more Farms: pick another seed";
pub const NO_STOCK: &str = "the start stock doesn't cover the buildings";

/// A layout build costs about this many trial ticks of work.
const BUILD_TICKS: u32 = 1_000;

/// Chooses the recipe's two pods for `world` (normally a fresh one) without touching it: for each
/// of [`SEARCHES`] in turn, ranks layouts on copies with the tools' own choices ([`Stage`]), then
/// trials them in order ([`TRIAL_STARTS`]) and takes the first that passes every trial.
/// [`Planner::step`] spends a budget of ticks (a layout build counts as [`BUILD_TICKS`]), so the
/// game can spread the work over frames; [`plan`] runs it to the end. Deterministic.
pub struct Planner {
    world: World,
    hq: NodeId,
    searches: Vec<Search>,
    /// The search under way and its stage.
    search: usize,
    stage: Stage,
    /// Done so far in this stage.
    count: usize,
    ranked: Vec<[Pod; 2]>,
    /// The layout on trial (index into `ranked`), its passed trials' streaks.
    next: usize,
    streaks: Vec<u32>,
    /// Layouts trialled so far in all searches, and the first one with its streaks and search.
    trialled: Vec<[Pod; 2]>,
    first: Option<([Pod; 2], Vec<u32>, usize)>,
    trial: Option<Trial>,
    done: Option<Result<PodPlan, &'static str>>,
}

impl Planner {
    pub fn new(world: &World) -> Planner {
        Planner::with(world, &SEARCHES)
    }

    /// A planner that works through `searches` instead of [`SEARCHES`].
    pub fn with(world: &World, searches: &[Search]) -> Planner {
        let hq = world.flags[world.hq_flag() as usize].node;
        let stage = Stage::Hubs {
            hubs: hub_candidates(world, hq, &searches[0]),
            scored: Vec::new(),
        };
        Planner {
            world: world.clone(),
            hq,
            searches: searches.to_vec(),
            search: 0,
            stage,
            count: 0,
            ranked: Vec::new(),
            next: 0,
            streaks: Vec::new(),
            trialled: Vec::new(),
            first: None,
            trial: None,
            done: None,
        }
    }

    /// The plan, once there is one.
    pub fn done(&self) -> Option<&Result<PodPlan, &'static str>> {
        self.done.as_ref()
    }

    /// The stage (`hubs`, `pairs` or `trials`), how many of its steps are done (in trials, the
    /// layout on trial counts) and how many it has at most, in the search [`Planner::search`].
    pub fn progress(&self) -> (&'static str, usize, usize) {
        match &self.stage {
            Stage::Hubs { hubs, .. } => ("hubs", self.count, hubs.len()),
            Stage::Pairs { pairs, .. } => ("pairs", self.count, pairs.len()),
            Stage::Trials => {
                let of = self.ranked.len().min(self.searches[self.search].trials);
                ("trials", (self.next + 1).min(of), of)
            }
        }
    }

    /// The [`SEARCHES`] entry under way (0 for the original picker).
    pub fn search(&self) -> usize {
        self.search
    }

    /// Work through up to `budget` ticks' worth (at least one step). The plan once there is one.
    pub fn step(&mut self, mut budget: u32) -> Option<&Result<PodPlan, &'static str>> {
        budget = budget.max(1);
        while self.done.is_none() && budget > 0 {
            let search = self.searches[self.search];
            match &mut self.stage {
                Stage::Hubs { hubs, scored } => {
                    if let Some(&hub) = hubs.get(self.count) {
                        if let Some(room) = single(&self.world, self.hq, hub, &search) {
                            scored.push((-room, self.count, hub));
                        }
                        self.count += 1;
                        budget = budget.saturating_sub(BUILD_TICKS);
                        continue;
                    }
                    let mut pairs = Vec::new();
                    for &(ra, i, a) in scored.iter() {
                        for &(rb, j, b) in scored.iter() {
                            if a != b && apart(&self.world.map, self.hq, a, b, search.side) {
                                pairs.push((ra + rb, i, j, a, b));
                            }
                        }
                    }
                    pairs.sort();
                    let pairs = pairs
                        .into_iter()
                        .take(search.pairs)
                        .map(|(_, i, j, a, b)| (i, j, a, b))
                        .collect();
                    self.stage = Stage::Pairs {
                        pairs,
                        built: Vec::new(),
                    };
                    self.count = 0;
                }
                Stage::Pairs { pairs, built } => {
                    if let Some(&(i, j, a, b)) = pairs.get(self.count) {
                        if let Some((room, haul, pods)) = pair(&self.world, a, b, &search) {
                            built.push((-room, haul, i, j, pods));
                        }
                        self.count += 1;
                        budget = budget.saturating_sub(BUILD_TICKS);
                        continue;
                    }
                    built.sort_by_key(|p| (p.0, p.1, p.2, p.3));
                    self.ranked = std::mem::take(built).into_iter().map(|p| p.4).collect();
                    self.stage = Stage::Trials;
                    self.count = 0;
                    self.next = 0;
                }
                Stage::Trials => budget = self.trials(budget),
            }
        }
        self.done.as_ref()
    }

    /// The next search, or the end when this was the last: with no layout trialled in any search,
    /// no plan; otherwise the first layout trialled, marked as not fitting.
    fn next_search(&mut self) {
        self.search += 1;
        if let Some(&search) = self.searches.get(self.search) {
            self.stage = Stage::Hubs {
                hubs: hub_candidates(&self.world, self.hq, &search),
                scored: Vec::new(),
            };
            self.count = 0;
            self.ranked.clear();
            return;
        }
        self.search -= 1;
        self.done = Some(match self.first.take() {
            None => Err(NO_SITES),
            Some((pods, streaks, search)) => {
                self.search = search;
                Ok(self.finish(pods, streaks, Some(NO_STREAK)))
            }
        });
    }

    /// Run trials for up to `ticks` ticks; returns the ticks left.
    fn trials(&mut self, mut ticks: u32) -> u32 {
        while self.trial.is_none()
            && self.next < self.ranked.len().min(self.searches[self.search].trials)
            && self.trialled.contains(&self.ranked[self.next])
        {
            self.next += 1;
        }
        if self.trial.is_none()
            && self.next >= self.ranked.len().min(self.searches[self.search].trials)
        {
            self.next_search();
            return ticks;
        }
        let pods = &self.ranked[self.next];
        let trial = self.trial.get_or_insert_with(|| Trial {
            world: self.world.clone(),
            warmup: TRIAL_STARTS[self.streaks.len()],
            bakeries: Vec::new(),
            ticks: 0,
            streak: 0,
            best: 0,
        });
        let mut result = None;
        while ticks > 0 && result.is_none() {
            if trial.warmup > 0 {
                trial.warmup -= 1;
                trial.world.tick();
            } else if trial.bakeries.is_empty() {
                // The scout's steps: Keep all on Bread, then the planned pods (`--pod`).
                let w = &mut trial.world;
                w.apply(Command::KeepAll {
                    ware: Ware::Bread,
                    on: true,
                })
                .unwrap();
                if build(w, [pods[0].hub, pods[1].hub], Some(pods)).as_ref() != Ok(pods) {
                    result = Some(0);
                    continue;
                }
                trial.bakeries = (0..w.buildings.len())
                    .filter(|&i| w.buildings[i].kind == BuildingKind::Bakery)
                    .collect();
            } else {
                trial.world.tick();
                trial.ticks += 1;
                let b = &trial.world.buildings;
                trial.streak = if trial.bakeries.iter().all(|&i| bakery_running(&b[i])) {
                    trial.streak + 1
                } else {
                    0
                };
                trial.best = trial.best.max(trial.streak);
                if trial.best >= TRIAL_STREAK || trial.ticks >= TRIAL_LIMIT {
                    result = Some(trial.best);
                }
            }
            ticks -= 1;
        }
        let Some(best) = result else { return ticks };
        self.trial = None;
        self.streaks.push(best);
        if best < TRIAL_STREAK || self.streaks.len() == TRIAL_STARTS.len() {
            let pods = self.ranked[self.next].clone();
            let streaks = std::mem::take(&mut self.streaks);
            self.trialled.push(pods.clone());
            if self.first.is_none() {
                self.first = Some((pods.clone(), streaks.clone(), self.search));
            }
            if best >= TRIAL_STREAK {
                self.done = Some(Ok(self.finish(pods, streaks, None)));
            }
            self.next += 1;
        }
        ticks
    }

    fn finish(&self, pods: [Pod; 2], streaks: Vec<u32>, reason: Option<&'static str>) -> PodPlan {
        let mut cost = Stock::ZERO;
        for pod in &pods {
            let kinds = [BuildingKind::Bakery, BuildingKind::Mill, BuildingKind::Well]
                .into_iter()
                .chain(pod.farms.iter().map(|_| BuildingKind::Farm));
            for kind in kinds {
                cost.add(&kind.cost());
                if kind.spec().tool {
                    cost[Ware::Tools] += 1;
                }
            }
        }
        let stored = self.world.stored();
        let mut stock = Stock::ZERO;
        for ware in [Ware::Plank, Ware::Stone, Ware::Tools] {
            stock[ware] = stored[ware];
        }
        let short = [Ware::Plank, Ware::Stone, Ware::Tools]
            .into_iter()
            .any(|w| cost[w] > stock[w]);
        let reason = reason.or(short.then_some(NO_STOCK));
        PodPlan {
            hq_flag: self.hq,
            pods,
            cost,
            stock,
            streaks,
            tried: self.trialled.len(),
            search: self.search,
            fits: reason.is_none(),
            reason,
        }
    }
}

/// [`Planner`] run to the end.
pub fn plan(world: &World) -> Result<PodPlan, &'static str> {
    plan_with(world, &SEARCHES)
}

/// [`Planner::with`] run to the end.
pub fn plan_with(world: &World, searches: &[Search]) -> Result<PodPlan, &'static str> {
    let mut planner = Planner::with(world, searches);
    loop {
        if let Some(done) = planner.step(u32::MAX) {
            return done.clone();
        }
    }
}
