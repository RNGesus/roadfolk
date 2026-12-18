//! Scripted setup helpers: builds a small working economy automatically.
//! Used by tests, the headless example and the game's "Demo" button (and a seed for a future AI player).

use std::cmp::Reverse;

use crate::*;

/// Wood and stone, a food chain (fish and bread) and the metal chain that makes new tools.
pub const DEMO: [BuildingKind; 15] = {
    use BuildingKind::*;
    [
        Woodcutter,
        Woodcutter,
        Forester,
        Quarry,
        Sawmill,
        Fisher,
        Hunter,
        Well,
        Farm,
        Mill,
        Bakery,
        CoalMine,
        IronMine,
        IronSmelter,
        Toolmaker,
    ]
};

/// Named scripted demo setups: the default balanced economy plus four transport-stress layouts
/// designed to trigger Works Office diagnostics and delivery performance metrics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    /// Balanced 15-building economy with short, split roads (`DEMO_SEGMENT = 4`).
    Economy,
    /// Working starter village plus one nearby construction site whose flag has no road connection.
    Disconnected,
    /// Distant production cluster fed from HQ by one long, unsplit road (high transit time & dwell).
    LongRoad,
    /// High-traffic village funneled through one shared junction flag and spine road (flag saturation & jams).
    Bottleneck,
    /// Connected sites with well-split roads whose combined stone demand exceeds HQ stock (no Quarry).
    Shortage,
}

impl Scenario {
    /// Human-readable label for session titles and headless headers.
    pub fn title(self) -> &'static str {
        match self {
            Scenario::Economy => "Demo economy",
            Scenario::Disconnected => "Demo: disconnected site",
            Scenario::LongRoad => "Demo: long unsplit road",
            Scenario::Bottleneck => "Demo: bottleneck junction",
            Scenario::Shortage => "Demo: stock shortage",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "economy" | "default" => Some(Scenario::Economy),
            "disconnected" => Some(Scenario::Disconnected),
            "long-road" | "longroad" | "long_road" => Some(Scenario::LongRoad),
            "bottleneck" | "jam" => Some(Scenario::Bottleneck),
            "shortage" => Some(Scenario::Shortage),
            _ => None,
        }
    }
}

pub fn build_scenario(world: &mut World, scenario: Scenario) -> Vec<u32> {
    match scenario {
        Scenario::Economy => build_demo_economy(world),
        Scenario::Disconnected => build_disconnected_demo(world),
        Scenario::LongRoad => build_long_road_demo(world),
        Scenario::Bottleneck => build_bottleneck_demo(world),
        Scenario::Shortage => build_shortage_demo(world),
    }
}

pub fn build_demo_economy(world: &mut World) -> Vec<u32> {
    DEMO.into_iter()
        .filter_map(|kind| auto_place(world, kind))
        .collect()
}

/// Starter village plus a Works office and one nearby construction site whose flag is intentionally
/// left unconnected.
pub fn build_disconnected_demo(world: &mut World) -> Vec<u32> {
    use BuildingKind::*;
    let mut built: Vec<u32> = [WorksOffice, Woodcutter, Sawmill, Quarry, Well, Mill]
        .into_iter()
        .filter_map(|kind| auto_place(world, kind))
        .collect();
    // Place a Bakery (or fallback building) a short walk from the existing network, without
    // connecting its flag, so the player can spot the stalled site and lay the missing link.
    for kind in [Bakery, Sawmill, Woodcutter] {
        if let Some(b) = place_disconnected_site(world, kind) {
            built.push(b);
            break;
        }
    }
    built
}

/// Distant cluster served from HQ by a single long, unsplit road (10+ steps, one carrier), with a
/// Works office at the far hub.
pub fn build_long_road_demo(world: &mut World) -> Vec<u32> {
    use BuildingKind::*;
    let Some(hub) = build_spine_hub(world, 10, 16) else {
        return Vec::new();
    };
    let hub_node = world.flags[hub as usize].node;
    let spine = world.flags[world.hq_flag() as usize].roads[0];
    let kinds = [
        WorksOffice,
        Woodcutter,
        Sawmill,
        Quarry,
        Well,
        Mill,
        Bakery,
        Woodcutter,
    ];
    let mut built = Vec::new();
    for kind in kinds {
        if let Some(b) = place_around_hub(world, kind, hub_node, 1..=7, 6, false, Some(spine)) {
            built.push(b);
        }
    }
    built
}

/// High-traffic village funneled through a single shared hub flag and unsplit spine road from HQ,
/// with a Works office right beside the funnel junction.
pub fn build_bottleneck_demo(world: &mut World) -> Vec<u32> {
    use BuildingKind::*;
    let Some(funnel) = build_spine_hub(world, 5, 8) else {
        return Vec::new();
    };
    let funnel_node = world.flags[funnel as usize].node;
    let kinds = [
        WorksOffice,
        Woodcutter,
        Woodcutter,
        Quarry,
        Quarry,
        Sawmill,
        Sawmill,
        Well,
        Well,
        Farm,
        Mill,
        Bakery,
        Brewery,
        PigFarm,
    ];
    let mut built = Vec::new();
    for kind in kinds {
        if let Some(b) = place_around_hub(world, kind, funnel_node, 1..=9, 3, true, None) {
            built.push(b);
        }
    }
    built
}

/// Connected sites over normal split roads whose stone demand exceeds HQ's starting stock (no
/// Quarry), with a Works office built first to inspect the shortages.
pub fn build_shortage_demo(world: &mut World) -> Vec<u32> {
    use BuildingKind::*;
    let kinds = [
        WorksOffice,
        Well,
        Bakery,
        Mill,
        Storehouse,
        Storehouse,
        Storehouse,
        Storehouse,
        Bakery,
        Bakery,
        Mill,
        Brewery,
        Brewery,
        Slaughterhouse,
        Slaughterhouse,
        PigFarm,
        PigFarm,
    ];
    kinds
        .into_iter()
        .filter_map(|kind| auto_place_in_range(world, kind, 3..=14))
        .collect()
}

/// Pick a good spot for `kind` near the headquarters, place it and connect it by road.
pub fn auto_place(world: &mut World, kind: BuildingKind) -> Option<u32> {
    let far = matches!(kind.size(), Size::Mine) || kind == BuildingKind::Fisher;
    auto_place_in_range(world, kind, 3..=if far { 15 } else { 11 })
}

fn auto_place_in_range(
    world: &mut World,
    kind: BuildingKind,
    range: std::ops::RangeInclusive<i64>,
) -> Option<u32> {
    if kind == BuildingKind::Headquarters {
        return None;
    }
    let hq = world.buildings[world.hq as usize].node;
    let mut candidates: Vec<(i64, NodeId)> = Vec::new();
    for n in 0..world.map.len() as NodeId {
        let d = world.map.dist(n, hq) as i64;
        if !range.contains(&d) || !world.can_place(kind, n) {
            continue;
        }
        let Some(score) = score_site(world, kind, n, d) else {
            continue;
        };
        candidates.push((score, n));
    }
    candidates.sort_by_key(|&(s, n)| (Reverse(s), n));
    for (_, n) in candidates.into_iter().take(25) {
        if !site_reachable(world, kind.size(), n)
            || world.apply(Command::PlaceBuilding(kind, n)).is_err()
        {
            continue;
        }
        let b = world.buildings.len() as u32 - 1;
        let flag = world.buildings[b as usize].flag;
        if connect_flag(world, flag) {
            return Some(b);
        }
    }
    None
}

fn score_site(world: &World, kind: BuildingKind, n: NodeId, d: i64) -> Option<i64> {
    let m = &world.map;
    let deposit = |dep: Deposit| world.deposit_left(n, dep) as i64;
    let score = match kind {
        BuildingKind::Woodcutter => {
            count_near(m, n, 5, |i| matches!(m.object[i], Object::Tree { .. })) * 10 - d * 4
        }
        BuildingKind::Quarry => {
            count_near(m, n, 5, |i| matches!(m.object[i], Object::Rock { .. })) * 12 - d * 4
        }
        BuildingKind::Forester => {
            let cutters = world
                .buildings
                .iter()
                .filter(|b| b.kind == BuildingKind::Woodcutter && m.dist(b.node, n) <= 5)
                .count() as i64;
            let free = count_near(m, n, 4, |i| {
                m.terrain[i] == Terrain::Grass && m.object[i] == Object::None
            });
            cutters * 40 + free - d * 3
        }
        BuildingKind::Fisher => {
            let fish = count_near(m, n, 4, |i| m.resource[i].kind == Deposit::Fish);
            if fish == 0 {
                return None;
            }
            fish * 6 - d * 3
        }
        BuildingKind::Farm => {
            count_near(m, n, 3, |i| {
                m.terrain[i] == Terrain::Grass && m.object[i] == Object::None
            }) * 3
                - d * 4
        }
        BuildingKind::Hunter => -d * 2,
        _ => match kind.spec().job {
            Job::Mine { deposit: dep, .. } => {
                let left = deposit(dep);
                if left == 0 {
                    return None;
                }
                left * 2 - d * 3
            }
            _ => -d * 10,
        },
    };
    Some(score)
}

/// Place a reachable building near the existing road network without connecting its flag.
fn place_disconnected_site(world: &mut World, kind: BuildingKind) -> Option<u32> {
    let hq = world.buildings[world.hq as usize].node;
    let (dist, _) = world.flag_dijkstra(world.hq_flag());
    let mut candidates: Vec<(i64, NodeId)> = Vec::new();
    for n in 0..world.map.len() as NodeId {
        let d = world.map.dist(n, hq) as i64;
        if !(3..=11).contains(&d) || !world.can_place(kind, n) {
            continue;
        }
        let Some(flag_node) = world.map.neighbor(n, SE) else {
            continue;
        };
        // Must create a brand-new, unconnected flag rather than snapping onto an existing road or flag.
        if world.flag_at(flag_node).is_some() || world.map.road[flag_node as usize].is_some() {
            continue;
        }
        let min_link = world
            .flags
            .iter()
            .enumerate()
            .filter(|(i, _)| dist[*i] != UNREACHABLE)
            .filter_map(|(_, f)| {
                world
                    .find_road_path(f.node, flag_node)
                    .map(|p| p.len() as i64)
            })
            .min();
        let Some(link_len) = min_link else { continue };
        // Prefer a short, obvious missing link (2..=5 steps from an existing road flag).
        let score = -(link_len - 3).abs() * 20 - d * 4;
        candidates.push((score, n));
    }
    candidates.sort_by_key(|&(s, n)| (Reverse(s), n));
    for (_, n) in candidates.into_iter().take(25) {
        if !site_reachable(world, kind.size(), n) {
            continue;
        }
        if world.apply(Command::PlaceBuilding(kind, n)).is_ok() {
            let b = world.buildings.len() as u32 - 1;
            debug_assert!(!world.connected_to_hq(world.buildings[b as usize].flag));
            return Some(b);
        }
    }
    None
}

/// Build a single unsplit spine road from HQ's flag to a hub flag `min_steps..=max_steps` road
/// steps away, surrounded by buildable land. Returns the hub flag id.
fn build_spine_hub(world: &mut World, min_steps: usize, max_steps: usize) -> Option<u32> {
    let hq_flag = world.hq_flag();
    let hq_flag_node = world.flags[hq_flag as usize].node;
    let mut best: Option<(i64, NodeId)> = None;
    for n in 0..world.map.len() as NodeId {
        let approx = world.map.dist(n, hq_flag_node) as usize;
        if approx < min_steps / 2 || approx > max_steps || !world.can_place_flag(n) {
            continue;
        }
        let Some(path) = world.find_road_path(hq_flag_node, n) else {
            continue;
        };
        let steps = path.len();
        if !(min_steps..=max_steps).contains(&steps) {
            continue;
        }
        let medium_sites = count_near(&world.map, n, 6, |i| {
            world.can_place(BuildingKind::Bakery, i as NodeId)
        });
        let small_sites = count_near(&world.map, n, 6, |i| {
            world.can_place(BuildingKind::Woodcutter, i as NodeId)
        });
        let trees = count_near(&world.map, n, 7, |i| {
            matches!(world.map.object[i], Object::Tree { .. })
        })
        .min(12);
        let rocks = count_near(&world.map, n, 7, |i| {
            matches!(world.map.object[i], Object::Rock { .. })
        })
        .min(8);
        let target = (min_steps + max_steps) as i64 / 2;
        let score = medium_sites * 6 + small_sites * 2 + trees * 3 + rocks * 4
            - (steps as i64 - target).abs() * 10;
        if best.is_none_or(|(bs, bn)| (score, Reverse(n)) > (bs, Reverse(bn))) {
            best = Some((score, n));
        }
    }
    let (_, hub_node) = best?;
    world
        .apply(Command::BuildRoad {
            from: hq_flag_node,
            to: hub_node,
        })
        .ok()?;
    world.flag_at(hub_node)
}

/// Place a building clustered around `hub_node` and connect it only to flags behind the spine road
/// (never directly to HQ's flag and never splitting or crowding `keep_clear_spine`).
fn place_around_hub(
    world: &mut World,
    kind: BuildingKind,
    hub_node: NodeId,
    hub_range: std::ops::RangeInclusive<i64>,
    min_hq_dist: i64,
    prefer_hub_direct: bool,
    keep_clear_spine: Option<u32>,
) -> Option<u32> {
    let hq = world.buildings[world.hq as usize].node;
    let hq_flag = world.hq_flag();
    let hub_flag = world.flag_at(hub_node)?;
    let reserved_spine: Vec<NodeId> = keep_clear_spine
        .and_then(|r| world.roads.get(r as usize))
        .filter(|r| r.path.len() > 4)
        .map(|r| r.path[2..r.path.len() - 2].to_vec())
        .unwrap_or_default();
    let mut candidates: Vec<(i64, NodeId)> = Vec::new();
    for n in 0..world.map.len() as NodeId {
        let dh = world.map.dist(n, hub_node) as i64;
        let d_hq = world.map.dist(n, hq) as i64;
        if !hub_range.contains(&dh) || d_hq < min_hq_dist || !world.can_place(kind, n) {
            continue;
        }
        let Some(flag_node) = world.map.neighbor(n, SE) else {
            continue;
        };
        // Never split the spine road, reuse HQ's flag, or crowd splittable spine nodes with an
        // adjacent flag (which would prevent the player from splitting the long spine later).
        if world.map.road[flag_node as usize].is_some()
            || world.flag_at(flag_node) == Some(hq_flag)
            || reserved_spine
                .iter()
                .any(|&s| world.map.dist(flag_node, s) <= 1)
        {
            continue;
        }
        let Some(score) = score_site(world, kind, n, dh) else {
            continue;
        };
        candidates.push((score, n));
    }
    candidates.sort_by_key(|&(s, n)| (Reverse(s), n));
    for (_, n) in candidates.into_iter().take(25) {
        if !site_reachable_excluding_hq(world, kind.size(), n)
            || world.apply(Command::PlaceBuilding(kind, n)).is_err()
        {
            continue;
        }
        let b = world.buildings.len() as u32 - 1;
        let flag = world.buildings[b as usize].flag;
        if connect_flag_excluding_hq(world, flag, hub_flag, prefer_hub_direct, &reserved_spine) {
            return Some(b);
        }
    }
    None
}

/// Connect `flag` to the nearest connected non-HQ flag (preserving HQ's single-spine topology).
fn connect_flag_excluding_hq(
    world: &mut World,
    flag: u32,
    hub_flag: u32,
    prefer_hub_direct: bool,
    reserved_spine: &[NodeId],
) -> bool {
    let hq_flag = world.hq_flag();
    let (dist, _) = world.flag_dijkstra(hq_flag);
    if dist[flag as usize] != UNREACHABLE {
        return true;
    }
    let target = world.flags[flag as usize].node;
    let hub_node = world.flags[hub_flag as usize].node;
    let chosen = if prefer_hub_direct {
        world
            .find_road_path(hub_node, target)
            .filter(|p| p.len() <= 6)
            .map(|_| hub_node)
    } else {
        None
    };
    let from = chosen.or_else(|| {
        world
            .flags
            .iter()
            .enumerate()
            .filter(|&(i, _)| i as u32 != hq_flag && dist[i] != UNREACHABLE)
            .filter_map(|(_, f)| {
                world
                    .find_road_path(f.node, target)
                    .map(|p| (p.len(), f.node))
            })
            .min()
            .map(|(_, node)| node)
    });
    let Some(from) = from else { return false };
    let path = world.find_road_path(from, target).unwrap();
    if world
        .apply(Command::BuildRoad { from, to: target })
        .is_err()
    {
        return false;
    }
    let steps = path.len();
    let segments = steps.div_ceil(DEMO_SEGMENT);
    for k in 1..segments {
        let base = (k * steps / segments).saturating_sub(1) as isize;
        for delta in [0isize, -1, 1, -2, 2] {
            let idx = base + delta;
            if idx <= 0 || idx as usize + 1 >= steps {
                continue;
            }
            let node = path[idx as usize];
            if reserved_spine.iter().any(|&s| world.map.dist(node, s) <= 1) {
                continue;
            }
            if world.apply(Command::PlaceFlag(node)).is_ok() {
                break;
            }
        }
    }
    true
}

fn site_reachable_excluding_hq(world: &mut World, size: Size, n: NodeId) -> bool {
    let hq_flag = world.hq_flag();
    let Some(flag_node) = world.map.neighbor(n, SE) else {
        return false;
    };
    if world
        .flag_at(flag_node)
        .is_some_and(|f| f != hq_flag && world.connected_to_hq(f))
    {
        return true;
    }
    let mut covered = world.footprint(size, n);
    covered.push(n);
    let saved: Vec<Object> = covered
        .iter()
        .map(|&x| world.map.object[x as usize])
        .collect();
    for &x in &covered {
        world.map.object[x as usize] = Object::Building(u32::MAX);
    }
    let (dist, _) = world.flag_dijkstra(hq_flag);
    let ok = world.flags.iter().enumerate().any(|(i, f)| {
        i as u32 != hq_flag
            && dist[i] != UNREACHABLE
            && world.find_road_path(f.node, flag_node).is_some()
    });
    for (&x, o) in covered.iter().zip(saved) {
        world.map.object[x as usize] = o;
    }
    ok
}

/// Connect `flag` to the nearest flag of the headquarters' network, then add flags along the road
/// every [`DEMO_SEGMENT`] steps or less.
pub fn connect_flag(world: &mut World, flag: u32) -> bool {
    let (dist, _) = world.flag_dijkstra(world.hq_flag());
    if dist[flag as usize] != UNREACHABLE {
        return true;
    }
    let target = world.flags[flag as usize].node;
    let best = world
        .flags
        .iter()
        .enumerate()
        .filter(|(i, _)| dist[*i] != UNREACHABLE)
        .filter_map(|(_, f)| {
            world
                .find_road_path(f.node, target)
                .map(|p| (p.len(), f.node))
        })
        .min();
    let Some((_, from)) = best else { return false };
    let path = world.find_road_path(from, target).unwrap();
    if world
        .apply(Command::BuildRoad { from, to: target })
        .is_err()
    {
        return false;
    }
    // Flags split the road into segments of at most DEMO_SEGMENT steps, spread evenly along it (a
    // carrier per segment), not at every spot that could take one. Where the even spot can't take
    // a flag (the headquarters' portal arch, say), the node before or after it can.
    let steps = path.len();
    let segments = steps.div_ceil(DEMO_SEGMENT);
    for k in 1..segments {
        let i = k * steps / segments - 1;
        let _ = [i, i - 1, i + 1]
            .into_iter()
            .any(|j| world.apply(Command::PlaceFlag(path[j])).is_ok());
    }
    true
}

/// Longest road between two flags that [`connect_flag`] builds, in steps.
pub const DEMO_SEGMENT: usize = 4;

/// Could a road reach the flag of a building placed at `n`? (Forests and water block roads.)
fn site_reachable(world: &mut World, size: Size, n: NodeId) -> bool {
    let Some(flag_node) = world.map.neighbor(n, SE) else {
        return false;
    };
    if world
        .flag_at(flag_node)
        .is_some_and(|f| world.connected_to_hq(f))
    {
        return true;
    }
    // Pretend the building is already there so the road can't route through its spot.
    let mut covered = world.footprint(size, n);
    covered.push(n);
    let saved: Vec<Object> = covered
        .iter()
        .map(|&x| world.map.object[x as usize])
        .collect();
    for &x in &covered {
        world.map.object[x as usize] = Object::Building(u32::MAX);
    }
    let (dist, _) = world.flag_dijkstra(world.hq_flag());
    let ok =
        world.flags.iter().enumerate().any(|(i, f)| {
            dist[i] != UNREACHABLE && world.find_road_path(f.node, flag_node).is_some()
        });
    for (&x, o) in covered.iter().zip(saved) {
        world.map.object[x as usize] = o;
    }
    ok
}

fn count_near(m: &Map, n: NodeId, r: u32, pred: impl Fn(usize) -> bool) -> i64 {
    let (x, y) = m.xy(n);
    let mut count = 0;
    for yy in y.saturating_sub(r)..(y + r + 1).min(m.h) {
        for xx in x.saturating_sub(r)..(x + r + 1).min(m.w) {
            let o = m.node(xx, yy);
            if m.dist(o, n) <= r && pred(o as usize) {
                count += 1;
            }
        }
    }
    count
}
