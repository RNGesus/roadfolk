//! Read-only placement queries for the browser observer. Never apply a command to probe it.

use crate::{TH, TW, Tool};
use macroquad::prelude::Vec2;
use sim::{BuildingKind, NodeId, Size, World};

pub(super) fn legal(
    world: &World,
    tool: Tool,
    start: Option<NodeId>,
    n: NodeId,
) -> Result<(), &'static str> {
    match tool {
        Tool::Build(kind) => crate::digs::can_place(world, kind, n)
            .then_some(())
            .ok_or(match kind.size() {
                _ if kind == BuildingKind::DigSite && world.can_place(kind, n) => {
                    "needs found ruin within 2"
                }
                Size::Mine => "needs mountain spot",
                Size::Large | Size::Castle => "needs large site",
                Size::Medium => "needs medium site",
                Size::Small => "can't build here",
            }),
        Tool::Flag => world
            .can_place_flag(n)
            .then_some(())
            .ok_or("can't place flag"),
        Tool::Road => match start {
            None => world.flag_at(n).map(|_| ()).ok_or("start at flag"),
            Some(s) if s == n => Err("cancels road"),
            Some(s) => world.find_road_path(s, n).map(|_| ()).ok_or("no road path"),
        },
        Tool::Inspect => Err("no placement tool"),
    }
}

pub(super) fn sites(
    world: &World,
    kind: BuildingKind,
    cam: Vec2,
    positions: &[Vec2],
    visible: impl Fn(NodeId) -> bool,
) -> Vec<NodeId> {
    // Approximate the centre on the flat grid only to bound the search. Rank by the
    // actual projected positions, including stagger and elevation. Stop at eight fits.
    let map = &world.map;
    let col = (cam.x / TW).round() as u32;
    let row = (cam.y / TH).round() as u32;
    let center = map.node(col.min(map.w - 1), row.min(map.h - 1));
    let mut nearby = world.nodes_within(center, 12);
    let distance = |n: NodeId| positions[n as usize].distance_squared(cam);
    nearby.sort_by(|&a, &b| distance(a).total_cmp(&distance(b)));
    nearby
        .into_iter()
        .filter(|&n| crate::digs::can_place(world, kind, n) && visible(n))
        .take(8)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::Command;

    #[test]
    fn suggested_sites_are_nearest_visible_legal_footprints() {
        let world = World::new(7);
        let map = &world.map;
        let positions: Vec<_> = (0..map.len() as NodeId)
            .map(|n| crate::node_world(map, n))
            .collect();
        let hq = world.buildings[world.hq as usize].node;
        let cam = positions[hq as usize];
        let visible = |n: NodeId| positions[n as usize].x > cam.x;
        let kind = BuildingKind::Bakery;
        let actual = sites(&world, kind, cam, &positions, visible);
        let mut expected: Vec<_> = (0..map.len() as NodeId)
            .filter(|&n| visible(n) && world.can_place(kind, n))
            .collect();
        expected.sort_by(|&a, &b| {
            positions[a as usize]
                .distance_squared(cam)
                .total_cmp(&positions[b as usize].distance_squared(cam))
        });
        assert_eq!(actual, expected[..8]);
        assert!(sites(&world, kind, cam, &positions, |_| false).is_empty());
        assert!(legal(&world, Tool::Build(kind), None, hq).is_err());
        assert!(
            actual
                .iter()
                .all(|&n| legal(&world, Tool::Build(kind), None, n).is_ok())
        );
    }

    #[test]
    fn flag_and_road_queries_match_real_click_targets() {
        let mut world = World::new(7);
        let hq = world.buildings[world.hq as usize].node;
        let gate = world.flags[world.hq_flag() as usize].node;
        assert!(legal(&world, Tool::Flag, None, gate).is_err());
        assert!(legal(&world, Tool::Road, None, gate).is_ok());
        assert!(legal(&world, Tool::Road, None, hq).is_err());
        assert!(legal(&world, Tool::Road, Some(gate), gate).is_err());
        assert!(legal(&world, Tool::Road, Some(gate), hq).is_err());
        let end = world
            .nodes_within(gate, 4)
            .into_iter()
            .find(|&n| world.find_road_path(gate, n).is_some())
            .unwrap();
        assert!(legal(&world, Tool::Flag, None, end).is_ok());
        assert!(legal(&world, Tool::Road, Some(gate), end).is_ok());
        world.apply(Command::PlaceFlag(end)).unwrap();
        assert!(legal(&world, Tool::Road, Some(end), gate).is_ok());
        world
            .apply(Command::BuildRoad {
                from: end,
                to: gate,
            })
            .unwrap();
    }
}
