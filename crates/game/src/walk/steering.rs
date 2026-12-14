//! Read-only walk queries for ?agent. Use the same collision volumes and rays as input.
use super::{point, Walk};
#[cfg(target_arch = "wasm32")]
use super::{EYE, STEP};
use macroquad::prelude::Vec2;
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

fn sites(world: &World, kind: BuildingKind, start: NodeId, pos: Vec2, stand: impl Fn(NodeId) -> Option<NodeId>) -> Vec<(NodeId, NodeId)> {
    let mut nodes = world.nodes_within(start, 12);
    let distance = |n| point(&world.map, n).truncate().distance_squared(pos);
    nodes.sort_by(|&a, &b| distance(a).total_cmp(&distance(b)));
    nodes.into_iter().filter(|&n| world.can_place(kind, n) && Walk::build_clear(world, kind, n, pos))
        .filter_map(|n| stand(n).map(|s| (n, s))).take(32).collect()
}

#[cfg(target_arch = "wasm32")]
impl Walk {
    pub(crate) fn walk_grid(&self, world: &World) -> Vec<u8> {
        grid(world, self.node(&world.map), self.pos)
    }

    /// Check the ray to the projected tile centre from a hypothetical eye, not the current
    /// camera's frustum. Leave some margin for drift, clipping and HUD at the edge of reach.
    fn stand(&self, world: &World, order: &[NodeId], target: NodeId, kind: Option<BuildingKind>) -> Option<NodeId> {
        let map = &world.map;
        let start = self.node(map);
        let end = point(map, target);
        order.iter().copied().find(|&n| {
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
                && self.hit(world, eye, delta.normalize()) == Some(target)
        })
    }

    pub(crate) fn build_sites(&self, world: &World, edges: &[u8], kind: BuildingKind) -> Vec<(NodeId, NodeId)> {
        let start = self.node(&world.map);
        let order = stands(world, start, edges);
        sites(world, kind, start, self.pos, |n| self.stand(world, &order, n, Some(kind)))
    }

    pub(crate) fn road_target(&self, world: &World, edges: &[u8], start: NodeId, dist: &[u32]) -> Option<(NodeId, NodeId)> {
        let order = stands(world, self.node(&world.map), edges);
        let mut flags: Vec<_> = world.flags.iter().zip(dist).filter(|(_, &d)| d != sim::UNREACHABLE).map(|(f, _)| f.node).collect();
        flags.sort_by_key(|&n| world.map.dist(start, n));
        flags.into_iter().filter(|&n| world.find_road_path(start, n).is_some())
            .find_map(|n| self.stand(world, &order, n, None).map(|s| (n, s)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
