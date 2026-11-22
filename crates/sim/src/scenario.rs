//! Scripted setup helpers: builds a small working economy automatically.
//! Used by tests, the headless example and the game's "Demo" button (and a seed for a future AI player).

use std::cmp::Reverse;

use crate::*;

pub fn build_demo_economy(world: &mut World) -> Vec<u32> {
    use BuildingKind::*;
    [Woodcutter, Woodcutter, Forester, Quarry, Sawmill]
        .into_iter()
        .filter_map(|kind| auto_place(world, kind))
        .collect()
}

/// Pick a good spot for `kind` near the headquarters, place it and connect it by road.
pub fn auto_place(world: &mut World, kind: BuildingKind) -> Option<u32> {
    let hq = world.buildings[world.hq as usize].node;
    let mut candidates: Vec<(i64, NodeId)> = Vec::new();
    for n in 0..world.map.len() as NodeId {
        let d = world.map.dist(n, hq) as i64;
        if !(3..=11).contains(&d) || !world.can_place_building(n) {
            continue;
        }
        let m = &world.map;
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
            _ => -d * 10,
        };
        candidates.push((score, n));
    }
    candidates.sort_by_key(|&(s, n)| (Reverse(s), n));
    for (_, n) in candidates.into_iter().take(25) {
        if !site_reachable(world, n) || world.apply(Command::PlaceBuilding(kind, n)).is_err() {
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

/// Connect `flag` to the nearest flag of the headquarters' network, then add flags along the road.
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
    // More flags = shorter segments = more carriers = more throughput.
    for &n in path.iter().skip(1).step_by(2) {
        let _ = world.apply(Command::PlaceFlag(n));
    }
    true
}

/// Could a road reach the flag of a building placed at `n`? (Forests and water block roads.)
fn site_reachable(world: &mut World, n: NodeId) -> bool {
    let Some(flag_node) = world.map.neighbor(n, SE) else { return false };
    if world.flag_at(flag_node).is_some_and(|f| world.connected_to_hq(f)) {
        return true;
    }
    // Pretend the building is already there so the road can't route through its spot.
    let saved = world.map.object[n as usize];
    world.map.object[n as usize] = Object::Building(u32::MAX);
    let (dist, _) = world.flag_dijkstra(world.hq_flag());
    let ok = world
        .flags
        .iter()
        .enumerate()
        .any(|(i, f)| dist[i] != UNREACHABLE && world.find_road_path(f.node, flag_node).is_some());
    world.map.object[n as usize] = saved;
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
