//! Read-only walk queries for ?agent. Use the same collision volumes and rays as input.
#[cfg(target_arch = "wasm32")]
use super::EYE;
use super::{STEP, Walk, point};
use macroquad::prelude::{Vec2, Vec3};
use sim::{BuildingKind, NodeId, World};

// One bit per outgoing edge: bits 0–5 to the neighbours in Map::neighbor order (E, SE, SW, W,
// NW, NE), bits 6–11 the 30° diagonals between them (see `across`). A diagonal runs along the
// border of the two tiles it passes, half a step from both centres, so it slips between two
// trunks or rocks that close both tiles: the walk's colliders are round and stand on centres
// (seed 33: the Shrine of Osdora at 7,9 lies behind a belt of trees that only diagonals cross).
// A clear centre alone isn't enough: a wall or a ruin can cut across an edge. Trunks and rocks
// stand on centres, so samples every quarter step find them (a diagonal's middle sample passes
// closest to its flanks); near walls sample every half unit, as a corner can poke between
// coarse samples. From the walker's own spot (often pressed against a wall) replay the sliding
// movement instead: a line that clips a corner in its first steps can leave the walker pushing
// into it for good (seed 7: from 33,32 beside the HQ towards 32,31).
fn grid(world: &World, start: NodeId, pos: Vec2) -> Vec<u16> {
    let map = &world.map;
    let at = |n| {
        if n == start {
            pos
        } else {
            point(map, n).truncate()
        }
    };
    let clear = |p| Walk::obstruction(world, p) <= 0.;
    let line = |a: Vec2, b: Vec2| {
        let samples = if Walk::walls_near(world, a, b) {
            (a.distance(b) / 0.5).ceil() as usize
        } else {
            4 * (a.distance(b) / STEP).round().max(1.) as usize
        };
        (1..samples).all(|i| clear(a.lerp(b, i as f32 / samples as f32)))
    };
    let open: Vec<_> = (0..map.len() as NodeId)
        .map(|n| n == start || clear(at(n)))
        .collect();
    let mut edges = vec![0; map.len()];
    for n in 0..map.len() as NodeId {
        if !open[n as usize] {
            continue;
        }
        for d in [0, 1, 2, 6, 7, 8] {
            let Some(m) = across(map, n, d) else { continue };
            if !open[m as usize] {
                continue;
            }
            // A diagonal from the walker's spot is long enough for walk-to's heading tolerance
            // to matter: it must work when turned that far off either way.
            let turns: &[f32] = if d < 6 { &[0.] } else { &[0., -0.08, 0.08] };
            let ok = match (n == start, m == start) {
                (true, _) => turns.iter().all(|&turn| leaves(world, pos, m, turn)),
                (_, true) => turns.iter().all(|&turn| leaves(world, pos, n, turn)),
                _ => line(at(n), at(m)),
            };
            if ok {
                edges[n as usize] |= 1 << d;
                edges[m as usize] |= 1 << (d + 3);
            }
        }
    }
    edges
}

/// The tile walk graph bit `d` of `n` leads to: the neighbour in direction `d` for 0–5; for
/// 6–11 the tile two steps out 30° between directions `d - 6` and `d - 5`, the neighbour of both.
/// Bit `d + 3` (mod 6 within each half) leads back.
fn across(map: &sim::Map, n: NodeId, d: usize) -> Option<NodeId> {
    match d {
        0..6 => map.neighbor(n, d),
        _ => map.neighbor(map.neighbor(n, d - 6)?, (d - 5) % 6),
    }
}

/// Holding run towards `to`'s centre from `pos`, as tools/walk-to.mjs does for one press, turned
/// `turn` radians off, does the walker reach that node? Frame steps at 60 fps; [`Walk::slide`]
/// decides each one.
fn leaves(world: &World, mut pos: Vec2, to: NodeId, turn: f32) -> bool {
    let map = &world.map;
    let goal = point(map, to).truncate();
    let step = Vec2::from_angle(turn).rotate((goal - pos).normalize_or_zero()) * 29. / 60.;
    let frames = (pos.distance(goal) / step.length().max(1e-3)).ceil() as usize;
    for _ in 0..frames {
        let next = Walk::slide(world, pos, step);
        if next == pos {
            return false;
        }
        pos = next;
        if super::surface(map, pos).is_some_and(|(n, _)| n == to) {
            return true;
        }
    }
    false
}

/// Reachable stands in walking order. Don't offer a point on the wrong side of a lake.
fn stands(world: &World, start: NodeId, edges: &[u16]) -> Vec<NodeId> {
    routes(&world.map, start, edges).0
}

/// The nodes reachable from `start` on the walk graph `edges`, nearest by route first (a
/// diagonal is √3 steps long; ties go to the node found first, so a graph without diagonals is
/// searched breadth first, as tools/walk-to.mjs does), and each node's predecessor on its
/// route (`u32::MAX` if unreachable; `start` is its own).
fn routes(map: &sim::Map, start: NodeId, edges: &[u16]) -> (Vec<NodeId>, Vec<u32>) {
    use std::cmp::Reverse;
    // Thousandths of a step, as walk-to.mjs measures them.
    const LENGTH: [u32; 2] = [1000, 1732];
    let mut cost = vec![u32::MAX; edges.len()];
    let mut parent = vec![u32::MAX; edges.len()];
    let mut order = Vec::new();
    let mut queue = std::collections::BinaryHeap::from([Reverse((0, 0u32, start))]);
    let mut pushed = 1;
    cost[start as usize] = 0;
    parent[start as usize] = start;
    while let Some(Reverse((c, _, n))) = queue.pop() {
        if c > cost[n as usize] {
            continue;
        }
        order.push(n);
        for d in 0..12 {
            if edges[n as usize] & (1 << d) == 0 {
                continue;
            }
            let m = across(map, n, d).unwrap();
            let total = c + LENGTH[d / 6];
            if total < cost[m as usize] {
                cost[m as usize] = total;
                parent[m as usize] = n;
                queue.push(Reverse((total, pushed, m)));
                pushed += 1;
            }
        }
    }
    (order, parent)
}

/// Heights above a ruin's ground to look at, best first: its body, then low on its footprint
/// (a stone ring's middle is open ground; a ray through it lands on the footprint).
const RUIN_AIMS: [f32; 3] = [8., 3., 0.5];
/// Stands tried per ruin before it is reported without a view; keeps a snapshot cheap.
const RUIN_STANDS: usize = 16;

/// For each ruin (in `world.ruins` order): the first stand in walking `order` that is off its
/// footprint but within `radius + 2` steps of its centre, from which a look at the ruin lands on
/// it (`ray` returns the node hit, as `Walk::hit` does), with that look's pitch. The heading is
/// towards the ruin's centre from wherever the walker is on the stand (as `walk-to.mjs --face`
/// turns), so the pitch must work from the stand's centre and from 4 units off it each way. None
/// when no reachable stand sees it.
fn ruin_views(
    world: &World,
    order: &[NodeId],
    ray: impl Fn(Vec3, Vec3) -> Option<NodeId>,
) -> Vec<Option<(NodeId, f32)>> {
    let map = &world.map;
    world
        .ruins
        .all()
        .iter()
        .map(|ruin| {
            let near = |n: NodeId| {
                (ruin.kind.radius() + 1..=ruin.kind.radius() + 2).contains(&map.dist(n, ruin.node))
            };
            let centre = point(map, ruin.node);
            order
                .iter()
                .copied()
                .filter(|&n| near(n))
                .take(RUIN_STANDS)
                .find_map(|n| {
                    let eyes: Vec<Vec3> = [Vec2::ZERO, Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y]
                        .into_iter()
                        .filter_map(|d| {
                            super::surface(map, point(map, n).truncate() + d * 4.)
                                .filter(|&(m, _)| m == n || d == Vec2::ZERO)
                                .map(|(_, z)| {
                                    (point(map, n).truncate() + d * 4.).extend(z + super::EYE)
                                })
                        })
                        .collect();
                    RUIN_AIMS.iter().find_map(|&up| {
                        let pitch = (centre + Vec3::Z * up - eyes[0]).normalize().z.asin();
                        eyes.iter()
                            .all(|&eye| {
                                let flat = (centre.truncate() - eye.truncate()).normalize_or_zero();
                                let hit = ray(eye, (flat * pitch.cos()).extend(pitch.sin()));
                                hit.and_then(|h| world.ruins.at(h))
                                    .is_some_and(|r| r.node == ruin.node)
                            })
                            .then_some((n, pitch))
                    })
                })
        })
        .collect()
}

/// For each region (in `regions.all()` order): the first node in walking `order` that lies well
/// inside it (it and all its neighbours belong to it), where the walk's notice names it. None
/// when the walker can't reach such a node.
fn region_entries(world: &World, regions: &sim::Regions, order: &[NodeId]) -> Vec<Option<NodeId>> {
    let mut entries = vec![None; regions.all().len()];
    let index = |n: NodeId| {
        regions
            .all()
            .iter()
            .position(|r| r.id == regions.at(n))
            .unwrap()
    };
    for &n in order {
        let i = index(n);
        if entries[i].is_none()
            && world
                .map
                .neighbors(n)
                .all(|m| regions.at(m) == regions.at(n))
        {
            entries[i] = Some(n);
        }
    }
    entries
}

/// Would the southeast gate connect after construction? Mirror World::find_road_path's
/// 40-edge search, but start at a not-yet-existing flag, block the future footprint,
/// and accept any targetable HQ-linked flag. Never apply a command to the live world.
fn connectable(
    world: &World,
    dist: &[u32],
    kind: BuildingKind,
    site: NodeId,
    mut targetable: impl FnMut(NodeId) -> bool,
) -> bool {
    let map = &world.map;
    let gate = map.neighbor(site, sim::SE).unwrap();
    let linked = |id: u32| dist[id as usize] != sim::UNREACHABLE;
    // Placement can reuse a flag or split a road; neither needs a click if already linked.
    if world.flag_at(gate).is_some_and(linked)
        || map.road[gate as usize].is_some_and(|r| linked(world.roads[r as usize].ends[0]))
    {
        return true;
    }
    let mut seen = vec![false; map.len()];
    for n in world
        .footprint(kind.size(), site)
        .into_iter()
        .chain([site, gate])
    {
        seen[n as usize] = true;
    }
    let mut queue = std::collections::VecDeque::from([(gate, 0)]);
    while let Some((n, depth)) = queue.pop_front() {
        for next in map.neighbors(n) {
            let i = next as usize;
            if seen[i] {
                continue;
            }
            seen[i] = true;
            if let Some(id) = world.flag_at(next) {
                if linked(id) && targetable(next) {
                    return true;
                }
            } else if depth + 1 < 40
                && map.terrain[i] != sim::Terrain::Water
                && map.object[i] == sim::Object::None
                && map.road[i].is_none()
                && !world.ruins.blocks_road(next)
            {
                queue.push_back((next, depth + 1));
            }
        }
    }
    false
}

/// Points to aim the pick ray at, best first: inside `target`'s own patch of ground,
/// 4.5 units towards the eye (a quarter step, clear of the crest at its vertex), then the
/// centre and the rest of a ring round it for tiles whose near side is hidden.
fn aims(map: &sim::Map, target: NodeId, eye: Vec2) -> Vec<Vec3> {
    let centre = point(map, target);
    let toward = (eye - centre.truncate()).normalize_or(Vec2::X);
    let ring = |i: i32| {
        let p = centre.truncate()
            + toward.rotate(Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_3)) * 4.5;
        super::surface(map, p)
            .filter(|&(n, _)| n == target)
            .map(|(_, z)| p.extend(z))
    };
    ring(0)
        .into_iter()
        .chain([centre])
        .chain([1, -1, 2, -2, 3].into_iter().filter_map(ring))
        .collect()
}

/// Nodes within 12 steps of `start`, nearest `pos` first.
fn nearby(world: &World, start: NodeId, pos: Vec2) -> Vec<NodeId> {
    let mut nodes = world.nodes_within(start, 12);
    let distance = |n| point(&world.map, n).truncate().distance_squared(pos);
    nodes.sort_by(|&a, &b| distance(a).total_cmp(&distance(b)));
    nodes
}

/// Legal flag spots on existing roads within 12 steps, nearest `pos` first, with the nodes of
/// the flags at the road's ends.
fn road_splits(world: &World, start: NodeId, pos: Vec2) -> Vec<(NodeId, [NodeId; 2])> {
    nearby(world, start, pos)
        .into_iter()
        .filter(|&n| world.can_place_flag(n))
        .filter_map(|n| {
            let road = &world.roads[world.map.road[n as usize]? as usize];
            Some((n, road.ends.map(|f| world.flags[f as usize].node)))
        })
        .collect()
}

/// What a stand must be able to pick: bare ground (a building site or a road tile), the same
/// with the eye kept out of a building's future walls, or a flag pole, which stands taller.
#[derive(Clone, Copy, PartialEq)]
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
enum Aim {
    Ground,
    Building(BuildingKind),
    Flag,
}

/// Up to `limit` legal building sites within 12 steps of `start`, nearest `pos` first, that the
/// walker at `walker` isn't standing in, each with its stand.
fn sites(
    world: &World,
    kind: BuildingKind,
    start: NodeId,
    pos: Vec2,
    walker: Vec2,
    limit: usize,
    stand: impl Fn(NodeId) -> Option<NodeId>,
) -> Vec<(NodeId, NodeId)> {
    nearby(world, start, pos)
        .into_iter()
        .filter(|&n| {
            crate::digs::can_place(world, kind, n) && Walk::build_clear(world, kind, n, walker)
        })
        .filter_map(|n| stand(n).map(|s| (n, s)))
        .take(limit)
        .collect()
}

/// Each region's entry node and each ruin's viewpoint with its pitch, from [`Walk::landmark_views`].
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) type LandmarkViews = (Vec<Option<NodeId>>, Vec<Option<(NodeId, f32)>>);

/// Road ends with their stands, and wanted ends that can't be used with the reason.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) type RoadTargets = (Vec<(NodeId, NodeId)>, Vec<(NodeId, &'static str)>);

/// A point of interest set by the page (`window.roadfolk.focus`, `?agent` only): list sites
/// near `near` instead of near the player, and measure the roads they would need to `to`.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) struct Focus {
    pub near: NodeId,
    pub to: Vec<NodeId>,
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
impl Focus {
    /// From the page's numbers: near column and row, then target columns and rows. Ignores
    /// anything off the map.
    pub(crate) fn parse(map: &sim::Map, numbers: &[i32]) -> Option<Focus> {
        let tile = |c: i32, r: i32| {
            (c >= 0 && r >= 0 && (c as u32) < map.w && (r as u32) < map.h)
                .then(|| map.node(c as u32, r as u32))
        };
        let near = tile(*numbers.first()?, *numbers.get(1)?)?;
        let to = numbers[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .filter_map(|&[c, r]| tile(c, r))
            .collect();
        Some(Focus { near, to })
    }
}

// The snapshot's `roadLen`, `room` and `free`: shared with the headless recipe in `sim::pods`.
#[cfg_attr(not(target_arch = "wasm32"), allow(unused_imports))]
pub(crate) use sim::pods::{farm_room, free_neighbours, link};

/// Open ground (no road) where a new flag may stand, within 12 steps of `start`, nearest `pos`.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn open_flags(world: &World, start: NodeId, pos: Vec2) -> Vec<NodeId> {
    nearby(world, start, pos)
        .into_iter()
        .filter(|&n| world.can_place_flag(n) && world.map.road[n as usize].is_none())
        .collect()
}

#[cfg(target_arch = "wasm32")]
impl Walk {
    /// Viewport points the real picker maps to each nearby tile, for `screen()`. The exact
    /// centre is a poor aim: on a crest a grazing ray meets the ground only at that vertex,
    /// and the 0.35-unit march can step past it onto the lower tile beyond. Try the near-side
    /// [`aims`] at whole pixels, as the mouse will be; keep the plain projection if none hits.
    pub(crate) fn agent_positions(&self, world: &World) -> Vec<Vec2> {
        let map = &world.map;
        let mut positions = self.screen_positions(map);
        let project = self.projector(map);
        for n in world.nodes_within(self.node(map), 6) {
            if !positions[n as usize].is_finite() {
                continue;
            }
            let hit = aims(map, n, self.pos)
                .into_iter()
                .map(|p| project(p).round())
                .find(|&pixel| pixel.is_finite() && self.pick(world, pixel) == Some(n));
            if let Some(pixel) = hit {
                positions[n as usize] = pixel;
            }
        }
        positions
    }

    pub(crate) fn walk_grid(&self, world: &World) -> Vec<u16> {
        grid(world, self.node(&world.map), self.pos)
    }

    /// On the walk graph `edges`: each region's nearest reachable node well inside it (see
    /// [`region_entries`]), and each ruin's nearest reachable viewpoint with the pitch to look
    /// at it from there (see [`ruin_views`]), using the picker's own ray.
    pub(crate) fn landmark_views(
        &self,
        world: &World,
        regions: &sim::Regions,
        edges: &[u16],
    ) -> LandmarkViews {
        let order = stands(world, self.node(&world.map), edges);
        (
            region_entries(world, regions, &order),
            ruin_views(world, &order, |eye, dir| self.hit(world, eye, dir)),
        )
    }

    /// Check rays to the tile's [`aims`] from a hypothetical eye, not the current camera's
    /// frustum. Leave some margin for drift, clipping and HUD at the edge of reach. A building
    /// `kind` also needs the eye clear of its walls.
    fn stand(
        &self,
        world: &World,
        mut order: impl Iterator<Item = NodeId>,
        target: NodeId,
        aim: Aim,
    ) -> Option<NodeId> {
        let map = &world.map;
        let start = self.node(map);
        let end = point(map, target);
        order.find(|&n| {
            let mut eye = point(map, n);
            if n == start {
                if Self::obstruction(world, eye.truncate()) > 0. { return false; }
                eye = self.pos.extend(super::surface(map, self.pos).unwrap().1);
            }
            eye.z += EYE;
            let delta = end - eye;
            let steps = delta.truncate().length() / STEP;
            // Keep ground picks closer than tall flag picks: a little drift can move a
            // shallow ray onto the wrong side of a ridge.
            let max = if aim == Aim::Flag { 4.5 } else { 2.8 };
            (0.9..=max).contains(&steps) && delta.z.abs() < steps * STEP * 0.4
                && !matches!(aim, Aim::Building(k) if !Self::build_clear(world, k, target, eye.truncate()))
                && aims(map, target, eye.truncate()).into_iter().any(|p| self.hit(world, eye, (p - eye).normalize()) == Some(target))
        })
    }

    // The building can close a passage or hide the destination flag. Reuse the walk
    // graph, removing edges near the new walls. Conservatively bound the rotated box
    // by its circumcircle, both for the player and for rays to the destination.
    fn can_link(
        &self,
        world: &World,
        edges: &[u16],
        dist: &[u32],
        kind: BuildingKind,
        site: NodeId,
        from: NodeId,
    ) -> bool {
        let map = &world.map;
        let start = self.node(map);
        let at = |n| {
            if n == start {
                self.pos
            } else {
                point(map, n).truncate()
            }
        };
        let center = point(map, site).truncate();
        let gate = point(map, map.neighbor(site, sim::SE).unwrap()).truncate();
        let radius = (crate::live3d::footprint_half(kind.size()) + super::WALL_REACH)
            * std::f32::consts::SQRT_2;
        let distance = |a: Vec2, b: Vec2, p: Vec2| {
            let line = b - a;
            let t = ((p - a).dot(line) / line.length_squared().max(0.001)).clamp(0., 1.);
            p.distance(a + t * line)
        };
        let mut order = None;
        connectable(world, dist, kind, site, |flag| {
            let reachable = order.get_or_insert_with(|| {
                let mut after = edges.to_vec();
                // A diagonal reaches two steps: from 4 out it can still pass the walls.
                for n in world.nodes_within(site, 4) {
                    for d in [0, 1, 2, 6, 7, 8] {
                        if after[n as usize] & (1 << d) == 0 {
                            continue;
                        }
                        let m = across(map, n, d).unwrap();
                        if distance(at(n), at(m), center) < radius + super::BODY {
                            after[n as usize] &= !(1 << d);
                            after[m as usize] &= !(1 << (d + 3));
                        }
                    }
                }
                stands(world, from, &after)
            });
            let end = point(map, flag).truncate();
            self.stand(
                world,
                reachable.iter().copied().filter(|&n| {
                    distance(at(n), end, center) >= radius && distance(at(n), end, gate) >= 1.6
                }),
                flag,
                Aim::Flag,
            )
            .is_some()
        })
    }

    /// Where to search: the focus (up to 64 sites) or the player (32).
    fn origin(&self, world: &World, focus: Option<&Focus>) -> (NodeId, Vec2, usize) {
        match focus {
            Some(f) => (f.near, point(&world.map, f.near).truncate(), 64),
            None => (self.node(&world.map), self.pos, 32),
        }
    }

    pub(crate) fn build_sites(
        &self,
        world: &World,
        edges: &[u16],
        dist: &[u32],
        kind: BuildingKind,
        focus: Option<&Focus>,
    ) -> Vec<(NodeId, NodeId)> {
        let order = stands(world, self.node(&world.map), edges);
        let (start, pos, limit) = self.origin(world, focus);
        sites(world, kind, start, pos, self.pos, limit, |n| {
            let from = self.stand(world, order.iter().copied(), n, Aim::Building(kind))?;
            self.can_link(world, edges, dist, kind, n, from)
                .then_some(from)
        })
    }

    /// Linked flags a road from `start` can reach, each with a stand that sees it: the nearest
    /// 16 by steps from `start`. `wanted` (the focus targets) are checked first; each comes back
    /// with its stand or, in the second list, with why it can't be the road's end.
    pub(crate) fn road_targets(
        &self,
        world: &World,
        edges: &[u16],
        start: NodeId,
        dist: &[u32],
        wanted: &[NodeId],
    ) -> RoadTargets {
        let order = stands(world, self.node(&world.map), edges);
        let linked = |n| {
            world
                .flag_at(n)
                .is_some_and(|f| dist[f as usize] != sim::UNREACHABLE)
        };
        let mut missing = Vec::new();
        let mut first = Vec::new();
        for &n in wanted {
            let why = if world.flag_at(n).is_none() {
                Some("no flag")
            } else if !linked(n) {
                Some("not linked")
            } else if n == start {
                Some("road start")
            } else if world.find_road_path(start, n).is_none() {
                Some("no road path")
            } else {
                None
            };
            match why.map(Err).unwrap_or_else(|| {
                self.stand(world, order.iter().copied(), n, Aim::Flag)
                    .ok_or("no viewpoint")
            }) {
                Ok(s) => first.push((n, s)),
                Err(why) => missing.push((n, why)),
            }
        }
        let mut flags: Vec<_> = world
            .flags
            .iter()
            .map(|f| f.node)
            .filter(|&n| linked(n) && !wanted.contains(&n))
            .collect();
        flags.sort_by_key(|&n| world.map.dist(start, n));
        let near = flags
            .into_iter()
            .filter(|&n| world.find_road_path(start, n).is_some())
            .filter_map(|n| {
                self.stand(world, order.iter().copied(), n, Aim::Flag)
                    .map(|s| (n, s))
            })
            .take(16);
        (first.into_iter().chain(near).collect(), missing)
    }

    /// Road tiles a new flag would split, nearest first like [`Walk::build_sites`], each with a
    /// reachable stand from which the ground pick hits it, and the flags its road joins.
    pub(crate) fn flag_sites(
        &self,
        world: &World,
        edges: &[u16],
        focus: Option<&Focus>,
    ) -> Vec<(NodeId, NodeId, [NodeId; 2])> {
        let order = stands(world, self.node(&world.map), edges);
        let (start, pos, limit) = self.origin(world, focus);
        road_splits(world, start, pos)
            .into_iter()
            .filter_map(|(n, ends)| {
                self.stand(world, order.iter().copied(), n, Aim::Ground)
                    .map(|s| (n, s, ends))
            })
            .take(limit)
            .collect()
    }

    /// Open ground near the focus where a new (standalone) flag may go, nearest first, each
    /// with a stand from which the ground pick hits it. Up to 32.
    pub(crate) fn open_flag_sites(
        &self,
        world: &World,
        edges: &[u16],
        focus: &Focus,
    ) -> Vec<(NodeId, NodeId)> {
        let order = stands(world, self.node(&world.map), edges);
        open_flags(world, focus.near, point(&world.map, focus.near).truncate())
            .into_iter()
            .filter_map(|n| {
                self.stand(world, order.iter().copied(), n, Aim::Ground)
                    .map(|s| (n, s))
            })
            .take(32)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{EYE, STEP, surface};
    use super::*;

    #[test]
    fn sites_need_a_targetable_link_after_the_footprint_blocks_the_road() {
        let mut world = World::new(7);
        let kind = BuildingKind::Farm;
        let site = world.map.node(33, 36);
        let gate = world.map.neighbor(site, sim::SE).unwrap();
        let hq = world.flags[world.hq_flag() as usize].node;
        let (dist, _) = world.flag_dijkstra(world.hq_flag());
        assert!(connectable(&world, &dist, kind, site, |n| n == hq));
        assert!(!connectable(&world, &dist, kind, site, |_| false));

        // Leave the only exit through the future Farm. A reverse path to the
        // unbuilt gate exists, but using it to suggest this site would strand it.
        let footprint = world.footprint(kind.size(), site);
        for n in world.map.neighbors(gate).collect::<Vec<_>>() {
            if n != site && !footprint.contains(&n) {
                world.map.object[n as usize] = sim::Object::Field { age: 0 };
            }
        }
        assert!(world.can_place(kind, site));
        assert!(world.find_road_path(hq, gate).is_some());
        assert!(!connectable(&world, &dist, kind, site, |_| true));
        world
            .apply(sim::Command::PlaceBuilding(kind, site))
            .unwrap();
        assert!(world.find_road_path(gate, hq).is_none());
    }

    /// Walk::hit without objects: march along the ray until it is under the ground.
    fn ground_hit(map: &sim::Map, eye: Vec3, aim: Vec3) -> Option<NodeId> {
        let dir = (aim - eye).normalize();
        (0..)
            .map(|i| eye + dir * (0.25 + 0.35 * i as f32))
            .take_while(|p| p.distance(eye) <= 6. * STEP)
            .find_map(|p| {
                surface(map, p.truncate())
                    .filter(|&(_, z)| p.z <= z)
                    .map(|(n, _)| n)
            })
    }

    #[test]
    fn aims_avoid_grazing_a_crest_vertex() {
        let world = World::new(7);
        let map = &world.map;
        // Seed 7 trial: hovering Well 27,29 from the southeast showed 27,28. 27,29 is on a
        // crest (height 7) above 27,28 (6): a ray at the centre vertex just grazes it and
        // the march lands on the lower tile beyond.
        let target = map.node(27, 29);
        assert!(map.height[target as usize] > map.height[map.node(27, 28) as usize]);
        let at = point(map, map.node(29, 31)).truncate() - Vec2::Y * 6.;
        let eye = at.extend(surface(map, at).unwrap().1 + EYE);
        assert_eq!(
            ground_hit(map, eye, point(map, target)),
            Some(map.node(27, 28))
        );
        let first = aims(map, target, at)[0];
        assert_eq!(ground_hit(map, eye, first), Some(target));
        // Over all grass tiles near the HQ and their stands, the near side misses far less.
        let (mut rays, mut centre, mut near) = (0, 0, 0);
        for target in world.nodes_within(world.buildings[0].node, 12) {
            let end = point(map, target);
            let points = |eye: Vec2| aims(map, target, eye);
            for stand in world.nodes_within(target, 3) {
                let at = point(map, stand).truncate();
                let eye = at.extend(point(map, stand).z + EYE);
                let steps = (end - eye).truncate().length() / STEP;
                if map.terrain[target as usize] != sim::Terrain::Grass
                    || !(0.9..=2.8).contains(&steps)
                {
                    continue;
                }
                let aims = points(at);
                assert!(
                    aims.iter()
                        .all(|p| surface(map, p.truncate()).unwrap().0 == target)
                );
                assert!(aims[0].truncate().distance(at) < end.truncate().distance(at));
                rays += 1;
                centre += (ground_hit(map, eye, end) != Some(target)) as u32;
                near += (ground_hit(map, eye, aims[0]) != Some(target)) as u32;
            }
        }
        assert!(
            rays > 1000 && near * 2 < centre,
            "{rays} rays: centre misses {centre}, near side {near}"
        );
    }

    /// Walk::hit with only the ground and the ruins' colliders (no buildings or trees).
    fn ruin_sight(world: &World, eye: Vec3, dir: Vec3) -> Option<NodeId> {
        let map = &world.map;
        let mut distance = 0.25;
        while distance <= 6. * STEP {
            let p = eye + dir * distance;
            let (n, z) = surface(map, p.truncate())?;
            for r in world.ruins.all() {
                let top = point(map, r.node).z + 30.;
                if super::super::ruins::colliders(map, r)
                    .any(|(c, radius)| p.truncate().distance(c) < radius && p.z < top)
                {
                    return Some(r.node);
                }
            }
            if p.z <= super::super::ground::water(map, p.truncate()).map_or(z, |level| level.max(z))
            {
                return Some(n);
            }
            distance += 0.35;
        }
        None
    }

    /// Seed 20 has all four kinds (two shrines): from the spawn by the HQ every ruin has a
    /// reachable viewpoint just off its footprint, and the reported pitch looks at it, also
    /// from a little off the stand's centre, where walk-to.mjs may stop.
    #[test]
    fn every_ruin_has_a_reachable_viewpoint_that_sees_it() {
        let world = World::new(20);
        let map = &world.map;
        let start = world.flags[world.hq_flag() as usize].node;
        let pos = point(map, start).truncate();
        let order = stands(&world, start, &grid(&world, start, pos));
        let views = ruin_views(&world, &order, |eye, dir| ruin_sight(&world, eye, dir));
        let regions = world.regions();
        let entries = region_entries(&world, &regions, &order);
        assert_eq!(entries.len(), regions.all().len());
        for (region, entry) in regions.all().iter().zip(&entries) {
            let n = entry.unwrap_or_else(|| panic!("no way into {}", region.name));
            assert!(order.contains(&n) && regions.at(n) == region.id);
            assert!(map.neighbors(n).all(|m| regions.at(m) == region.id));
        }
        // The seat's entry is right by the HQ; Wendoden Woods lies in the far north-west.
        assert!(map.dist(entries[0].unwrap(), start) <= 2);
        assert!(map.dist(entries[5].unwrap(), start) > 20);
        assert_eq!(views.len(), world.ruins.all().len());
        let kinds: std::collections::HashSet<_> =
            world.ruins.all().iter().map(|r| r.kind).collect();
        assert_eq!(kinds.len(), 4);
        for (ruin, view) in world.ruins.all().iter().zip(&views) {
            let (stand, pitch) = view.unwrap_or_else(|| panic!("no view of {}", ruin.name));
            let steps = map.dist(stand, ruin.node);
            assert!(
                steps > ruin.kind.radius() && steps <= ruin.kind.radius() + 2,
                "{}: {steps}",
                ruin.name
            );
            assert!(world.ruins.at(stand).is_none() && order.contains(&stand));
            let centre = point(map, ruin.node).truncate();
            let (mut seen, mut spots) = (0, 0);
            for offset in [
                Vec2::ZERO,
                Vec2::X * 4.,
                Vec2::Y * 4.,
                -Vec2::X * 4.,
                -Vec2::Y * 4.,
            ] {
                let at = point(map, stand).truncate() + offset;
                if surface(map, at).is_none_or(|(n, _)| n != stand) {
                    continue;
                }
                spots += 1;
                let eye = at.extend(surface(map, at).unwrap().1 + EYE);
                let flat = (centre - at).normalize();
                let dir = (flat * pitch.cos()).extend(pitch.sin());
                seen += ruin_sight(&world, eye, dir)
                    .and_then(|n| world.ruins.at(n))
                    .is_some_and(|r| r.node == ruin.node) as u32;
            }
            assert!(
                spots >= 3 && seen == spots,
                "{}: seen from {seen} of {spots} spots",
                ruin.name
            );
        }
    }

    #[test]
    fn walk_graph_routes_around_hq_and_sites_include_farms_in_all_directions() {
        let world = World::new(7);
        let map = &world.map;
        let start = map.node(33, 34);
        let pos = point(map, start).truncate();
        let edges = grid(&world, start, pos);
        let hq = world.buildings[world.hq as usize].node;
        assert_eq!(edges[hq as usize], 0);
        let order = stands(&world, start, &edges);
        assert!(order.contains(&map.node(31, 30)));
        // The west stand is reachable, but a straight approach crosses the castle.
        let stand = map.node(30, 32);
        assert!(order.contains(&stand));
        assert!(Walk::obstruction(&world, pos.lerp(point(map, stand).truncate(), 0.5)) > 0.);
        assert!(
            order
                .iter()
                .all(|&n| Walk::obstruction(&world, point(map, n).truncate()) <= 0.)
        );
        let kind = BuildingKind::Farm;
        let found = sites(&world, kind, start, pos, pos, 32, |n| {
            order.iter().copied().find(|&s| {
                map.dist(n, s) == 2 && Walk::build_clear(&world, kind, n, point(map, s).truncate())
            })
        });
        let delta = |n| point(map, n).truncate() - pos;
        assert!(found.len() <= 32);
        assert!(found.iter().any(|&(n, _)| delta(n).dot(delta(hq)) < 0.));
        assert!(found.iter().any(|&(n, _)| delta(n).dot(delta(hq)) > 0.));
        assert!(
            found
                .windows(2)
                .all(|p| delta(p[0].0).length() <= delta(p[1].0).length())
        );
        assert!(
            found
                .iter()
                .all(|&(n, _)| world.can_place(kind, n) && map.dist(start, n) <= 12)
        );
    }

    /// tools/walk-to.mjs in miniature: replan on the walk graph after every press, aim at
    /// the furthest node of the straight run ahead, hold W (running) and let the walk slide.
    /// Two minutes of play are enough to cross the map.
    fn steer(world: &World, mut pos: Vec2, target: NodeId, yaw_error: f32) -> Result<Vec2, String> {
        let map = &world.map;
        let goal = point(map, target).truncate();
        let (mut clock, mut best, mut progress) = (0f32, f32::INFINITY, 0f32);
        while clock < 120. {
            let here = surface(map, pos).unwrap().0;
            if here == target {
                return Ok(pos);
            }
            let (_, parent) = routes(map, here, &grid(world, here, pos));
            if parent[target as usize] == u32::MAX {
                return Err(format!("no path from {:?}", map.xy(here)));
            }
            let mut path = vec![target];
            while parent[*path.last().unwrap() as usize] != here {
                path.push(parent[*path.last().unwrap() as usize]);
            }
            path.reverse();
            let start = point(map, here).truncate();
            // The first edge, a step or a diagonal, then on while the route runs straight on.
            let (mut waypoint, mut steps) = (goal, 0);
            let first = point(map, path[0]).truncate() - start;
            for &n in &path {
                let p = point(map, n).truncate();
                if p.distance(start + first * (steps + 1) as f32) > 0.01 {
                    break;
                }
                waypoint = p;
                steps += 1;
            }
            // Route length still to go: a diagonal is √3 steps long.
            let rest: f32 = path[steps.max(1) - 1..]
                .windows(2)
                .map(|w| {
                    point(map, w[0])
                        .truncate()
                        .distance(point(map, w[1]).truncate())
                })
                .sum();
            let error = if steps == 0 {
                rest + point(map, path[0]).truncate().distance(start)
            } else {
                rest
            } + pos.distance(waypoint);
            if error < best - 0.02 {
                (best, progress) = (error, clock);
            } else if clock - progress >= 4. {
                return Err(format!("stalled at {pos} on {:?}", map.xy(here)));
            }
            let dir = Vec2::from_angle((waypoint - pos).to_angle() + yaw_error);
            let seconds = (pos.distance(waypoint) / 29.).clamp(0.04, 1.2);
            for _ in 0..(seconds * 60.).round() as u32 {
                pos = Walk::slide(world, pos, dir * 29. / 60.);
            }
            clock += seconds + 0.33;
        }
        Err("timed out".into())
    }

    /// Within a ruin's viewpoint ring: off its footprint, at most two steps out.
    fn by_ruin(map: &sim::Map, ruin: &sim::Ruin, n: NodeId) -> bool {
        (ruin.kind.radius() + 1..=ruin.kind.radius() + 2).contains(&map.dist(n, ruin.node))
    }

    /// Seed 33 explorer trial: `walk-to.mjs --ruin 2` found no viewpoint of the Shrine of Osdora
    /// (7,9). Lakes and a belt of trees close its clearing, and a graph of neighbour edges alone
    /// can't cross a tree tile. The walk can: a trunk is a thin post on its tile's centre, and
    /// the diagonal between two trunks passes half a step from both. Holding W along the
    /// graph's route, sliding as the walk does, reaches the shrine's viewpoint from the spawn.
    #[test]
    fn the_walk_slips_between_trunks_to_the_shrine_of_osdora() {
        let world = World::new(33);
        let map = &world.map;
        let shrine = &world.ruins.all()[2];
        assert_eq!(
            (shrine.kind, map.xy(shrine.node)),
            (sim::RuinKind::Shrine, (7, 9))
        );
        let start = world.flags[world.hq_flag() as usize].node;
        let pos = point(map, start).truncate();
        let edges = grid(&world, start, pos);

        // Neighbour edges only (the graph before diagonals): nothing within 10 steps of the
        // shrine, as the trial's walkGrid showed, with open ground a step off its footprint.
        let old: Vec<u16> = edges.iter().map(|e| e & 0x3f).collect();
        let cut_off = stands(&world, start, &old);
        assert_eq!(
            cut_off.iter().map(|&n| map.dist(n, shrine.node)).min(),
            Some(10)
        );
        assert!((0..map.len() as NodeId).any(|n| by_ruin(map, shrine, n)
            && Walk::obstruction(&world, point(map, n).truncate()) <= 0.));
        // The way in: from 13,18 between the trees on 12,18 and 12,17 to 11,17, then between
        // those on 11,16 and 12,16 to 11,15, by the clearing.
        let tree = |c, r| {
            matches!(
                map.object[map.node(c, r) as usize],
                sim::Object::Tree { .. }
            )
        };
        assert!(tree(12, 18) && tree(12, 17) && tree(11, 16) && tree(12, 16));
        for (a, b) in [((13, 18), (11, 17)), ((11, 17), (11, 15))] {
            let (a, b) = (map.node(a.0, a.1), map.node(b.0, b.1));
            let d = (6..12).find(|&d| across(map, a, d) == Some(b)).unwrap();
            assert!(edges[a as usize] & (1 << d) != 0 && old[a as usize] & (1 << d) == 0);
        }

        let order = stands(&world, start, &edges);
        let views = ruin_views(&world, &order, |eye, dir| ruin_sight(&world, eye, dir));
        let (stand, _) = views[2].expect("a view of the shrine");
        assert!(by_ruin(map, shrine, stand));
        let at = steer(&world, pos, stand, 0.03)
            .unwrap_or_else(|why| panic!("towards {:?}: {why}", map.xy(stand)));
        assert_eq!(surface(map, at).unwrap().0, stand);
    }

    /// From the spawn by the HQ the walk graph reaches every ruin's viewpoint ring on seeds 1–60
    /// but for a few cut off by water and the map's edge, where the walk can't go either
    /// (`walk_graph_matches_the_walk_at_every_ruin`). Those are for world generation to fix.
    #[test]
    fn the_walk_graph_reaches_every_ruin_not_cut_off_by_water() {
        let water_locked = [
            (30, 4),
            (31, 0),
            (31, 4),
            (40, 0),
            (41, 0),
            (46, 0),
            (46, 3),
            (47, 0),
            (47, 3),
        ];
        let mut cut_off = Vec::new();
        for seed in 1..=60 {
            let world = World::new(seed);
            let map = &world.map;
            let start = world.flags[world.hq_flag() as usize].node;
            let order = stands(
                &world,
                start,
                &grid(&world, start, point(map, start).truncate()),
            );
            for (i, ruin) in world.ruins.all().iter().enumerate() {
                if !order.iter().any(|&n| by_ruin(map, ruin, n)) {
                    cut_off.push((seed, i));
                }
            }
        }
        assert_eq!(cut_off, water_locked);
    }

    /// On the larger maps (#21) the walk graph reaches the same ruins the land does: all but those
    /// `ruins_are_reachable_over_land_on_every_size` in the sim's tests finds cut off by water.
    #[test]
    fn the_walk_graph_reaches_every_ruin_not_cut_off_by_water_on_larger_maps() {
        for (size, water_locked) in [
            (96, &[][..]),
            (128, &[(10, 4), (11, 4), (20, 0), (21, 0)][..]),
        ] {
            let mut cut_off = Vec::new();
            for seed in 1..=60 {
                let world = World::with_size(seed, size);
                let map = &world.map;
                let start = world.flags[world.hq_flag() as usize].node;
                let order = stands(
                    &world,
                    start,
                    &grid(&world, start, point(map, start).truncate()),
                );
                for (i, ruin) in world.ruins.all().iter().enumerate() {
                    if !order.iter().any(|&n| by_ruin(map, ruin, n)) {
                        cut_off.push((seed, i));
                    }
                }
            }
            assert_eq!(cut_off, water_locked, "size {size}");
        }
    }

    /// Where the walk itself can get from `from`: a flood over a lattice of `h`-unit cells, moving
    /// along x or y as [`Walk::slide`] does. Each node with a reachable spot on it is marked.
    fn walkable_nodes(world: &World, from: Vec2, h: f32) -> Vec<bool> {
        let map = &world.map;
        let (w, rows) = (
            ((map.w + 1) as f32 * STEP / h) as i32,
            ((map.h + 1) as f32 * STEP / h) as i32,
        );
        let cell = |x: i32, y: i32| (y * w + x) as usize;
        let spot = |x: i32, y: i32| Vec2::new(x as f32 * h, -y as f32 * h);
        let free: Vec<bool> = (0..rows)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| Walk::obstruction(world, spot(x, y)) <= 0.)
            .collect();
        let first = ((from.x / h).round() as i32, (-from.y / h).round() as i32);
        let mut seen = vec![false; free.len()];
        seen[cell(first.0, first.1)] = true;
        let (mut todo, mut nodes) = (vec![first], vec![false; map.len()]);
        while let Some((x, y)) = todo.pop() {
            nodes[surface(map, spot(x, y)).unwrap().0 as usize] = true;
            for (a, b) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                if a >= 0 && b >= 0 && a < w && b < rows && free[cell(a, b)] && !seen[cell(a, b)] {
                    seen[cell(a, b)] = true;
                    todo.push((a, b));
                }
            }
        }
        nodes
    }

    /// The graph neither misses a ruin the walk reaches nor offers one it can't, on seeds 1–60;
    /// it never leads to a tile the walk can't reach, and slide replay reaches every viewpoint.
    /// Slow in a debug build: `cargo test --release -p roadfolk -- --ignored walk_graph_matches`.
    #[test]
    #[ignore]
    fn walk_graph_matches_the_walk_at_every_ruin() {
        for seed in 1..=60 {
            let world = World::new(seed);
            let map = &world.map;
            let start = world.flags[world.hq_flag() as usize].node;
            let pos = point(map, start).truncate();
            let order = stands(&world, start, &grid(&world, start, pos));
            let walkable = walkable_nodes(&world, pos, 1.);
            assert!(order.iter().all(|&n| walkable[n as usize]), "seed {seed}");
            let views = ruin_views(&world, &order, |eye, dir| ruin_sight(&world, eye, dir));
            for (ruin, view) in world.ruins.all().iter().zip(&views) {
                let planned = order.iter().any(|&n| by_ruin(map, ruin, n));
                let walked =
                    (0..map.len() as NodeId).any(|n| by_ruin(map, ruin, n) && walkable[n as usize]);
                assert_eq!(planned, walked, "seed {seed}: {}", ruin.name);
                assert_eq!(planned, view.is_some(), "seed {seed}: {}", ruin.name);
                if let Some((stand, _)) = view {
                    steer(&world, pos, *stand, 0.03)
                        .unwrap_or_else(|why| panic!("seed {seed}: {}: {why}", ruin.name));
                }
            }
        }
    }

    /// Reproduce the sliding trap at the enlarged HQ's east corner. Sampling
    /// only at ¼, ½ and ¾ misses the first steps that clip the wall.
    #[test]
    fn walk_graph_only_plans_moves_sliding_allows_beside_the_hq() {
        let world = World::new(7);
        let map = &world.map;
        let from = map.node(34, 32);
        let stuck = Vec2::new(604.9, -499.58063);
        assert_eq!(surface(map, stuck).unwrap().0, from);
        assert!(Walk::obstruction(&world, stuck) <= 0.);
        let corner = point(map, map.node(33, 31)).truncate();
        assert!(
            [0.25, 0.5, 0.75]
                .iter()
                .all(|&t| Walk::obstruction(&world, stuck.lerp(corner, t)) <= 0.)
        );
        assert!(Walk::obstruction(&world, stuck.lerp(corner, 0.05)) > 0.5);
        assert_eq!(
            Walk::slide(&world, stuck, (corner - stuck).normalize() * 0.5),
            stuck
        );
        assert_eq!(grid(&world, from, stuck)[from as usize] & (1 << sim::NW), 0);

        let centre = point(map, from).truncate();
        let mut tried = 0;
        for i in -8..=8 {
            for j in -8..=8 {
                let pos = centre + Vec2::new(i as f32, j as f32) * 1.1;
                if surface(map, pos).unwrap().0 != from || Walk::obstruction(&world, pos) > 0. {
                    continue;
                }
                for target in [map.node(33, 30), map.node(33, 31), map.node(34, 28)] {
                    for error in [-0.08, 0.08] {
                        tried += 1;
                        if let Err(why) = steer(&world, pos, target, error) {
                            panic!("{pos} towards {:?}: {why}", map.xy(target));
                        }
                    }
                }
            }
        }
        assert!(tried > 600, "{tried}");
    }

    /// `sites` with the flag tool: only legal splits of existing roads, nearest first, each
    /// with a ground stand as `stand` picks them (without buildings), and the road's ends.
    #[test]
    fn flag_sites_split_existing_roads() {
        let mut world = World::new(7);
        let gate = world.flags[world.hq_flag() as usize].node;
        let end = world
            .nodes_within(gate, 6)
            .into_iter()
            .find(|&n| {
                world.map.dist(gate, n) == 6
                    && world.can_place_flag(n)
                    && world
                        .find_road_path(gate, n)
                        .is_some_and(|p| p.contains(&world.ruins.hq_arch().unwrap()))
            })
            .unwrap();
        world.apply(sim::Command::PlaceFlag(end)).unwrap();
        world
            .apply(sim::Command::BuildRoad {
                from: gate,
                to: end,
            })
            .unwrap();
        let map = &world.map;
        let start = map.node(33, 34);
        let pos = point(map, start).truncate();
        let splits = road_splits(&world, start, pos);
        // The road, less its two ends and the tiles next to them (flags keep a step apart), and
        // the headquarters' arch tile, which it passes under but no flag can take.
        let path = &world.roads.last().unwrap().path;
        assert!(path.contains(&world.ruins.hq_arch().unwrap()));
        let mut expected: Vec<_> = path[2..path.len() - 2]
            .iter()
            .copied()
            .filter(|&n| world.can_place_flag(n))
            .collect();
        expected.sort();
        let mut found: Vec<_> = splits.iter().map(|&(n, _)| n).collect();
        found.sort();
        assert_eq!(found, expected);
        let distance = |n| point(map, n).truncate().distance(pos);
        assert!(
            splits
                .windows(2)
                .all(|p| distance(p[0].0) <= distance(p[1].0))
        );
        for &(n, ends) in &splits {
            assert!(map.road[n as usize].is_some() && world.can_place_flag(n));
            assert!(ends.contains(&gate) && ends.contains(&end));
            let stand = world.nodes_within(n, 3).into_iter().find(|&s| {
                let eye = point(map, s) + Vec3::Z * EYE;
                let steps = (point(map, n) - eye).truncate().length() / STEP;
                (0.9..=2.8).contains(&steps)
                    && ground_hit(map, eye, aims(map, n, eye.truncate())[0]) == Some(n)
            });
            assert!(stand.is_some(), "no ground stand for {:?}", map.xy(n));
        }
        let (flags, roads) = (world.flags.len(), world.roads.len());
        world.apply(sim::Command::PlaceFlag(splits[0].0)).unwrap();
        assert_eq!(
            (world.flags.len(), world.roads.len()),
            (flags + 1, roads + 1)
        );
        assert!(road_splits(&world, start, pos).len() < splits.len());
    }

    #[test]
    fn focus_parses_page_numbers_and_ignores_tiles_off_the_map() {
        let world = World::new(7);
        let map = &world.map;
        let focus = Focus::parse(map, &[32, 29, 32, 33, -1, 4, 31, 28, 9]).unwrap();
        assert_eq!(focus.near, map.node(32, 29));
        assert_eq!(focus.to, vec![map.node(32, 33), map.node(31, 28)]);
        assert!(Focus::parse(map, &[32]).is_none());
        assert!(Focus::parse(map, &[map.w as i32, 0]).is_none());
    }

    #[test]
    fn link_measures_the_road_the_game_then_builds() {
        let mut world = World::new(7);
        let map = &world.map;
        let hq = world.flags[world.hq_flag() as usize].node;
        // A Bakery west of the north hub of the bread recipe, and an open hub tile.
        let (site, hub) = (map.node(30, 29), map.node(32, 29));
        let gate = map.neighbor(site, sim::SE).unwrap();
        let (len, to) = link(&world, Some(BuildingKind::Bakery), site, &[hq]).unwrap();
        assert_eq!(to, hq);
        assert_eq!(link(&world, Some(BuildingKind::Bakery), site, &[]), None);
        // No flag at a target: no link.
        assert_eq!(link(&world, None, hub, &[map.node(20, 20)]), None);
        let (hub_len, _) = link(&world, None, hub, &[hq]).unwrap();
        world.apply(sim::Command::PlaceFlag(hub)).unwrap();
        assert_eq!(world.find_road_path(hub, hq).unwrap().len() as u32, hub_len);
        world
            .apply(sim::Command::PlaceBuilding(BuildingKind::Bakery, site))
            .unwrap();
        assert_eq!(world.find_road_path(gate, hq).unwrap().len() as u32, len);
        // A building whose flag would be the target's flag joins it with no road.
        world
            .apply(sim::Command::BuildRoad { from: hub, to: hq })
            .unwrap();
        let below = world.map.neighbor(hub, sim::NW).unwrap();
        assert_eq!(
            link(&world, Some(BuildingKind::Well), below, &[hub]),
            Some((0, hub))
        );
        // On a road between two targets: a split, no road; with only one of them: no link.
        let mid = world.roads.last().unwrap().path[1];
        let above = world.map.neighbor(mid, sim::NW).unwrap();
        assert_eq!(
            link(&world, Some(BuildingKind::Well), above, &[hub, hq]),
            Some((0, mid))
        );
        assert_eq!(link(&world, Some(BuildingKind::Well), above, &[hub]), None);
    }

    #[test]
    fn farm_room_and_free_neighbours_shrink_as_the_ground_fills() {
        let mut world = World::new(7);
        let map = &world.map;
        let (farm, well, hub) = (map.node(27, 29), map.node(30, 29), map.node(32, 29));
        let room = farm_room(&world, farm);
        assert!(room >= 12, "open grass west of the HQ: {room}");
        let free = free_neighbours(&world, hub);
        assert!(free >= 4, "hub tile: {free}");
        world
            .apply(sim::Command::PlaceBuilding(BuildingKind::Well, well))
            .unwrap();
        world.apply(sim::Command::PlaceFlag(hub)).unwrap();
        assert!(farm_room(&world, farm) < room);
        let gate = world.map.neighbor(well, sim::SE).unwrap();
        world
            .apply(sim::Command::BuildRoad {
                from: gate,
                to: hub,
            })
            .unwrap();
        assert!(free_neighbours(&world, hub) < free);
    }
}
