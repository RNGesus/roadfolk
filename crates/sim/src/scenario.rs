//! Scripted setup helpers: builds a small working economy automatically.
//! Used by tests, the headless example and the game's "Demo" button (and a seed for a future AI player).

use std::cmp::Reverse;

use crate::*;

/// Wood and stone, a food chain (fish and bread) and the metal chain that makes new tools.
pub const DEMO: [BuildingKind; 15] = {
    use BuildingKind::*;
    [
        Woodcutter, Woodcutter, Forester, Quarry, Sawmill, Fisher, Hunter, Well, Farm, Mill, Bakery, CoalMine, IronMine,
        IronSmelter, Toolmaker,
    ]
};

pub fn build_demo_economy(world: &mut World) -> Vec<u32> {
    DEMO.into_iter().filter_map(|kind| auto_place(world, kind)).collect()
}

/// Pick a good spot for `kind` near the headquarters, place it and connect it by road.
pub fn auto_place(world: &mut World, kind: BuildingKind) -> Option<u32> {
    if kind == BuildingKind::Headquarters {
        return None;
    }
    let hq = world.buildings[world.hq as usize].node;
    let mut candidates: Vec<(i64, NodeId)> = Vec::new();
    for n in 0..world.map.len() as NodeId {
        let d = world.map.dist(n, hq) as i64;
        let far = matches!(kind.size(), Size::Mine) || kind == BuildingKind::Fisher;
        if !(3..=if far { 15 } else { 11 }).contains(&d) || !world.can_place(kind, n) {
            continue;
        }
        let m = &world.map;
        let deposit = |dep: Deposit| world.deposit_left(n, dep) as i64;
        let score = match kind {
            BuildingKind::Woodcutter => count_near(m, n, 5, |i| matches!(m.object[i], Object::Tree { .. })) * 10 - d * 4,
            BuildingKind::Quarry => count_near(m, n, 5, |i| matches!(m.object[i], Object::Rock { .. })) * 12 - d * 4,
            BuildingKind::Forester => {
                let cutters = world
                    .buildings
                    .iter()
                    .filter(|b| b.kind == BuildingKind::Woodcutter && m.dist(b.node, n) <= 5)
                    .count() as i64;
                let free = count_near(m, n, 4, |i| m.terrain[i] == Terrain::Grass && m.object[i] == Object::None);
                cutters * 40 + free - d * 3
            }
            BuildingKind::Fisher => {
                let fish = count_near(m, n, 4, |i| m.resource[i].kind == Deposit::Fish);
                if fish == 0 {
                    continue;
                }
                fish * 6 - d * 3
            }
            BuildingKind::Farm => count_near(m, n, 3, |i| m.terrain[i] == Terrain::Grass && m.object[i] == Object::None) * 3 - d * 4,
            BuildingKind::Hunter => -d * 2,
            _ => match kind.spec().job {
                Job::Mine { deposit: dep, .. } => {
                    let left = deposit(dep);
                    if left == 0 {
                        continue;
                    }
                    left * 2 - d * 3
                }
                _ => -d * 10,
            },
        };
        candidates.push((score, n));
    }
    candidates.sort_by_key(|&(s, n)| (Reverse(s), n));
    for (_, n) in candidates.into_iter().take(25) {
        if !site_reachable(world, kind.size(), n) || world.apply(Command::PlaceBuilding(kind, n)).is_err() {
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
        .filter_map(|(_, f)| world.find_road_path(f.node, target).map(|p| (p.len(), f.node)))
        .min();
    let Some((_, from)) = best else { return false };
    let path = world.find_road_path(from, target).unwrap();
    if world.apply(Command::BuildRoad { from, to: target }).is_err() {
        return false;
    }
    // Flags split the road into segments of at most DEMO_SEGMENT steps, spread evenly along it (a
    // carrier per segment), not at every spot that could take one.
    let steps = path.len();
    let segments = steps.div_ceil(DEMO_SEGMENT);
    for k in 1..segments {
        let _ = world.apply(Command::PlaceFlag(path[k * steps / segments - 1]));
    }
    true
}

/// Longest road between two flags that [`connect_flag`] builds, in steps.
pub const DEMO_SEGMENT: usize = 4;

/// Could a road reach the flag of a building placed at `n`? (Forests and water block roads.)
fn site_reachable(world: &mut World, size: Size, n: NodeId) -> bool {
    let Some(flag_node) = world.map.neighbor(n, SE) else { return false };
    if world.flag_at(flag_node).is_some_and(|f| world.connected_to_hq(f)) {
        return true;
    }
    // Pretend the building is already there so the road can't route through its spot.
    let mut covered = world.footprint(size, n);
    covered.push(n);
    let saved: Vec<Object> = covered.iter().map(|&x| world.map.object[x as usize]).collect();
    for &x in &covered {
        world.map.object[x as usize] = Object::Building(u32::MAX);
    }
    let (dist, _) = world.flag_dijkstra(world.hq_flag());
    let ok = world
        .flags
        .iter()
        .enumerate()
        .any(|(i, f)| dist[i] != UNREACHABLE && world.find_road_path(f.node, flag_node).is_some());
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
