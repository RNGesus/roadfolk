//! Read-only walk queries for ?agent. Use the same collision volumes and rays as input.
use super::{point, Walk};
#[cfg(target_arch = "wasm32")]
use super::{EYE, STEP};
use macroquad::prelude::{Vec2, Vec3};
use sim::{BuildingKind, NodeId, World};

// One bit per outgoing edge in Map::neighbor order: E, SE, SW, W, NW, NE.
// A clear centre alone isn't enough: a wall or a ruin can cut across an edge.
fn grid(world: &World, start: NodeId, pos: Vec2) -> Vec<u8> {
    let map = &world.map;
    let at = |n| if n == start { pos } else { point(map, n).truncate() };
    let clear = |p| Walk::obstruction(world, p) <= 0.;
    let open: Vec<_> = (0..map.len() as NodeId).map(|n| n == start || clear(at(n))).collect();
    let mut edges = vec![0; map.len()];
    for n in 0..map.len() as NodeId {
        if !open[n as usize] { continue; }
        for d in 0..3 {
            let Some(m) = map.neighbor(n, d) else { continue };
            if open[m as usize] && [0.5, 0.25, 0.75].into_iter().all(|t| clear(at(n).lerp(at(m), t))) {
                edges[n as usize] |= 1 << d;
                edges[m as usize] |= 1 << (d + 3);
            }
        }
    }
    edges
}

/// Reachable stands in walking order. Don't offer a point on the wrong side of a lake.
fn stands(world: &World, start: NodeId, edges: &[u8]) -> Vec<NodeId> {
    let mut seen = vec![false; edges.len()];
    seen[start as usize] = true;
    let mut order = vec![start];
    let mut head = 0;
    while head < order.len() {
        let n = order[head];
        head += 1;
        for d in 0..6 {
            if edges[n as usize] & (1 << d) == 0 { continue; }
            let m = world.map.neighbor(n, d).unwrap();
            if !seen[m as usize] {
                seen[m as usize] = true;
                order.push(m);
            }
        }
    }
    order
}

/// Would the southeast gate connect after construction? Mirror World::find_road_path's
/// 40-edge search, but start at a not-yet-existing flag, block the future footprint,
/// and accept any targetable HQ-linked flag. Never apply a command to the live world.
fn connectable(world: &World, dist: &[u32], kind: BuildingKind, site: NodeId, mut targetable: impl FnMut(NodeId) -> bool) -> bool {
    let map = &world.map;
    let gate = map.neighbor(site, sim::SE).unwrap();
    let linked = |id: u32| dist[id as usize] != sim::UNREACHABLE;
    // Placement can reuse a flag or split a road; neither needs a click if already linked.
    if world.flag_at(gate).is_some_and(linked)
        || map.road[gate as usize].is_some_and(|r| linked(world.roads[r as usize].ends[0])) {
        return true;
    }
    let mut seen = vec![false; map.len()];
    for n in world.footprint(kind.size(), site).into_iter().chain([site, gate]) {
        seen[n as usize] = true;
    }
    let mut queue = std::collections::VecDeque::from([(gate, 0)]);
    while let Some((n, depth)) = queue.pop_front() {
        for next in map.neighbors(n) {
            let i = next as usize;
            if seen[i] { continue; }
            seen[i] = true;
            if let Some(id) = world.flag_at(next) {
                if linked(id) && targetable(next) { return true; }
            } else if depth + 1 < 40 && map.terrain[i] != sim::Terrain::Water && map.object[i] == sim::Object::None
                && map.road[i].is_none() && !world.ruins.blocks(next) {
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
        let p = centre.truncate() + toward.rotate(Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_3)) * 4.5;
        super::surface(map, p).filter(|&(n, _)| n == target).map(|(_, z)| p.extend(z))
    };
    ring(0).into_iter().chain([centre]).chain([1, -1, 2, -2, 3].into_iter().filter_map(ring)).collect()
}

fn sites(world: &World, kind: BuildingKind, start: NodeId, pos: Vec2, stand: impl Fn(NodeId) -> Option<NodeId>) -> Vec<(NodeId, NodeId)> {
    let mut nodes = world.nodes_within(start, 12);
    let distance = |n| point(&world.map, n).truncate().distance_squared(pos);
    nodes.sort_by(|&a, &b| distance(a).total_cmp(&distance(b)));
    nodes.into_iter().filter(|&n| world.can_place(kind, n) && Walk::build_clear(world, kind, n, pos))
        .filter_map(|n| stand(n).map(|s| (n, s))).take(32).collect()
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
            if !positions[n as usize].is_finite() { continue; }
            let hit = aims(map, n, self.pos).into_iter().map(|p| project(p).round())
                .find(|&pixel| pixel.is_finite() && self.pick(world, pixel) == Some(n));
            if let Some(pixel) = hit { positions[n as usize] = pixel; }
        }
        positions
    }

    pub(crate) fn walk_grid(&self, world: &World) -> Vec<u8> {
        grid(world, self.node(&world.map), self.pos)
    }

    /// Check rays to the tile's [`aims`] from a hypothetical eye, not the current camera's
    /// frustum. Leave some margin for drift, clipping and HUD at the edge of reach.
    fn stand(&self, world: &World, mut order: impl Iterator<Item = NodeId>, target: NodeId, kind: Option<BuildingKind>) -> Option<NodeId> {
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
            let max = if kind.is_some() { 2.8 } else { 4.5 };
            (0.9..=max).contains(&steps) && delta.z.abs() < steps * STEP * 0.4
                && kind.is_none_or(|k| Self::build_clear(world, k, target, eye.truncate()))
                && aims(map, target, eye.truncate()).into_iter().any(|p| self.hit(world, eye, (p - eye).normalize()) == Some(target))
        })
    }

    // The building can close a passage or hide the destination flag. Reuse the walk
    // graph, removing edges near the new walls. Conservatively bound the rotated box
    // by its circumcircle, both for the player and for rays to the destination.
    fn can_link(&self, world: &World, edges: &[u8], dist: &[u32], kind: BuildingKind, site: NodeId, from: NodeId) -> bool {
        let map = &world.map;
        let start = self.node(map);
        let at = |n| if n == start { self.pos } else { point(map, n).truncate() };
        let center = point(map, site).truncate();
        let gate = point(map, map.neighbor(site, sim::SE).unwrap()).truncate();
        let radius = (crate::live3d::footprint_half(kind.size()) + super::WALL_REACH) * std::f32::consts::SQRT_2;
        let distance = |a: Vec2, b: Vec2, p: Vec2| {
            let line = b - a;
            let t = ((p - a).dot(line) / line.length_squared().max(0.001)).clamp(0., 1.);
            p.distance(a + t * line)
        };
        let mut order = None;
        connectable(world, dist, kind, site, |flag| {
            let reachable = order.get_or_insert_with(|| {
                let mut after = edges.to_vec();
                for n in world.nodes_within(site, 3) {
                    for d in 0..3 {
                        if after[n as usize] & (1 << d) == 0 { continue; }
                        let m = map.neighbor(n, d).unwrap();
                        if distance(at(n), at(m), center) < radius + super::BODY {
                            after[n as usize] &= !(1 << d);
                            after[m as usize] &= !(1 << (d + 3));
                        }
                    }
                }
                stands(world, from, &after)
            });
            let end = point(map, flag).truncate();
            self.stand(world, reachable.iter().copied().filter(|&n| {
                distance(at(n), end, center) >= radius && distance(at(n), end, gate) >= 1.6
            }), flag, None).is_some()
        })
    }

    pub(crate) fn build_sites(&self, world: &World, edges: &[u8], dist: &[u32], kind: BuildingKind) -> Vec<(NodeId, NodeId)> {
        let start = self.node(&world.map);
        let order = stands(world, start, edges);
        sites(world, kind, start, self.pos, |n| {
            let from = self.stand(world, order.iter().copied(), n, Some(kind))?;
            self.can_link(world, edges, dist, kind, n, from).then_some(from)
        })
    }

    pub(crate) fn road_targets(&self, world: &World, edges: &[u8], start: NodeId, dist: &[u32]) -> Vec<(NodeId, NodeId)> {
        let order = stands(world, self.node(&world.map), edges);
        let mut flags: Vec<_> = world.flags.iter().zip(dist).filter(|(_, &d)| d != sim::UNREACHABLE).map(|(f, _)| f.node).collect();
        flags.sort_by_key(|&n| world.map.dist(start, n));
        flags.into_iter().filter(|&n| world.find_road_path(start, n).is_some())
            .filter_map(|n| self.stand(world, order.iter().copied(), n, None).map(|s| (n, s))).take(2).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{surface, EYE, STEP};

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
        world.apply(sim::Command::PlaceBuilding(kind, site)).unwrap();
        assert!(world.find_road_path(gate, hq).is_none());
    }

    /// Walk::hit without objects: march along the ray until it is under the ground.
    fn ground_hit(map: &sim::Map, eye: Vec3, aim: Vec3) -> Option<NodeId> {
        let dir = (aim - eye).normalize();
        (0..).map(|i| eye + dir * (0.25 + 0.35 * i as f32)).take_while(|p| p.distance(eye) <= 6. * STEP)
            .find_map(|p| surface(map, p.truncate()).filter(|&(_, z)| p.z <= z).map(|(n, _)| n))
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
        assert_eq!(ground_hit(map, eye, point(map, target)), Some(map.node(27, 28)));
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
                if map.terrain[target as usize] != sim::Terrain::Grass || !(0.9..=2.8).contains(&steps) { continue; }
                let aims = points(at);
                assert!(aims.iter().all(|p| surface(map, p.truncate()).unwrap().0 == target));
                assert!(aims[0].truncate().distance(at) < end.truncate().distance(at));
                rays += 1;
                centre += (ground_hit(map, eye, end) != Some(target)) as u32;
                near += (ground_hit(map, eye, aims[0]) != Some(target)) as u32;
            }
        }
        assert!(rays > 1000 && near * 2 < centre, "{rays} rays: centre misses {centre}, near side {near}");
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
        // Seed 7 live trial: Bakery [31,29] is targetable from [31,32] but the direct
        // approach from spawn clips the HQ's south corner.
        let stand = map.node(31, 32);
        assert!(order.contains(&stand));
        assert!(Walk::obstruction(&world, pos.lerp(point(map, stand).truncate(), 0.5)) > 0.);
        assert!(order.iter().all(|&n| Walk::obstruction(&world, point(map, n).truncate()) <= 0.));
        let kind = BuildingKind::Farm;
        let found = sites(&world, kind, start, pos, |n| order.iter().copied().find(|&s| {
            map.dist(n, s) == 2 && Walk::build_clear(&world, kind, n, point(map, s).truncate())
        }));
        let delta = |n| point(map, n).truncate() - pos;
        assert!(found.len() <= 32);
        assert!(found.iter().any(|&(n, _)| delta(n).dot(delta(hq)) < 0.));
        assert!(found.iter().any(|&(n, _)| delta(n).dot(delta(hq)) > 0.));
        assert!(found.windows(2).all(|p| delta(p[0].0).length() <= delta(p[1].0).length()));
        assert!(found.iter().all(|&(n, _)| world.can_place(kind, n) && map.dist(start, n) <= 12));
    }
}

