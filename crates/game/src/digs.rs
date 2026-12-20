//! Dig sites in the game (#17): which build spots and bills a dig uses, and the digs and portals
//! in the `?agent` state. The rules themselves live in `sim` (`World::dig_ruin_near`,
//! `World::can_post_dig`, `World::portals`).

use sim::{BuildingKind, DigTier, NodeId, Portal, Stock, World};
use std::fmt::Write;

/// Four poses per tier in both cameras. A new tier leaves the old cut visible.
/// Select the middle of a frame, away from rounding at its boundaries.
pub const STAGES: usize = 4;
pub fn phase(b: &sim::Building) -> f32 {
    use sim::BuildState::*;
    let tier = b.dig.map_or(1, |d| d.tier);
    let stage = match b.state {
        Construction { delivered, .. } if delivered.total() == 0 => 0,
        Construction { .. } if b.build_fraction() >= crate::tune::get("dig.reveal") => 2,
        Construction { .. } => 1,
        Active => 3,
    };
    pose_phase(tier, stage)
}

pub fn pose_phase(tier: u8, stage: usize) -> f32 {
    let pose = (tier as usize - 1) * STAGES + stage;
    (pose as f32 + 0.5) / (DigTier::ALL.len() * STAGES) as f32
}

/// Some found ruin still has no dig site, so the build palette offers one.
pub fn site_wanted(world: &World) -> bool {
    world.found.iter().any(|&r| world.dig_spot(r).is_some())
}

/// What placing `kind` costs: a dig site posts the first tier's bill.
pub fn build_cost(kind: BuildingKind) -> Stock {
    if kind == BuildingKind::DigSite { DigTier::of(1).cost() } else { kind.cost() }
}

fn tile(world: &World, n: NodeId) -> String {
    let (x, y) = world.map.xy(n);
    format!("[{x},{y}]")
}

/// A ruin's `"found":B` and, once staked, `,"dig":{"site":[c,r],"tier":T,"done":B}`, to follow
/// the other fields of its object in the `?agent` state.
pub fn ruin_json(world: &World, ruin: NodeId) -> String {
    let mut json = format!(r#""found":{}"#, world.found.contains(&ruin));
    if let Some((b, dig)) = world.dig_site(ruin).map(|s| &world.buildings[s as usize]).and_then(|b| Some((b, b.dig?))) {
        write!(json, r#","dig":{{"site":{},"tier":{},"done":{}}}"#, tile(world, b.node), dig.tier, b.is_active()).unwrap();
    }
    json
}

/// `"portals":[{"kind":"Headquarters"|"Ruin","tile":[c,r]},...]`, in `World::portals` order.
pub fn portals_json(world: &World) -> String {
    let list: Vec<_> = world.portals().into_iter().map(|p| {
        let (kind, n) = match p {
            Portal::Headquarters(n) => ("Headquarters", n),
            Portal::Ruin(n) => ("Ruin", n),
        };
        format!(r#"{{"kind":"{kind}","tile":{}}}"#, tile(world, n))
    }).collect();
    format!(r#""portals":[{}]"#, list.join(","))
}

/// The digs part of the `?agent` state on its own, for native checks (`--dig-test`):
/// `{"ruins":[{"tile":[c,r],"found":B[,"dig":{...}]},...],"portals":[...]}`.
pub fn state_json(world: &World) -> String {
    let ruins: Vec<_> = world.ruins.all().iter().map(|r| format!(r#"{{"tile":{},{}}}"#, tile(world, r.node), ruin_json(world, r.node))).collect();
    format!(r#"{{"ruins":[{}],{}}}"#, ruins.join(","), portals_json(world))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{Command, Ware};

    #[test]
    fn dig_spots_follow_the_place_command() {
        let mut world = World::new(7);
        let ruin = world.ruins.all()[0].node;
        assert!(!site_wanted(&world));
        let spots = |world: &World| (0..world.map.len() as NodeId).filter(|&n| world.can_place(BuildingKind::DigSite, n)).collect::<Vec<_>>();
        assert!(spots(&world).is_empty(), "no dig before a ruin is found");
        world.apply(Command::DiscoverRuin(ruin)).unwrap();
        assert!(site_wanted(&world));
        let open = spots(&world);
        assert_eq!(open.len(), 1);
        for &n in &open {
            assert!(world.clone().apply(Command::PlaceBuilding(BuildingKind::DigSite, n)).is_ok(), "node {n}");
        }
        let n = world.dig_spot(ruin).unwrap();
        assert!(open.contains(&n));
        world.apply(Command::PlaceBuilding(BuildingKind::DigSite, n)).unwrap();
        assert!(!site_wanted(&world));
        assert!(spots(&world).is_empty(), "one site per ruin");
    }

    #[test]
    fn digging_poses_follow_deliveries_work_and_completion_in_each_tier() {
        use sim::BuildState::*;
        let mut world = World::new(7);
        let ruin = world.ruins.all()[0].node;
        world.apply(Command::DiscoverRuin(ruin)).unwrap();
        let n = world.dig_spot(ruin).unwrap();
        world.apply(Command::PlaceBuilding(BuildingKind::DigSite, n)).unwrap();
        let id = world.dig_site(ruin).unwrap();
        let b = &mut world.buildings[id as usize];
        let poses = crate::live3d::model(b.kind).unwrap().poses;
        assert_eq!(poses.len(), DigTier::ALL.len() * STAGES);
        let half = crate::live3d::footprint_half(b.kind.size());
        for (i, tier) in DigTier::ALL.iter().enumerate() {
            b.dig.as_mut().unwrap().tier = i as u8 + 1;
            let reveal = tier.ticks * 3 / 4;
            for (state, stage) in [
                (Construction { delivered: Stock::ZERO, progress: 0 }, 0),
                (Construction { delivered: Stock::of(&[(Ware::Plank, 1)]), progress: 0 }, 1),
                (Construction { delivered: tier.cost(), progress: reveal - 1 }, 1),
                (Construction { delivered: tier.cost(), progress: reveal }, 2),
                (Construction { delivered: tier.cost(), progress: tier.ticks - 1 }, 2),
                (Active, 3),
            ] {
                b.state = state;
                let frame = (phase(b) * poses.len() as f32) as usize;
                assert_eq!(frame, i * STAGES + stage);
                let (lo, hi) = poses[frame].bounds();
                assert!(lo.truncate().min_element() >= -half - 0.001 && hi.truncate().max_element() <= half + 0.001);
            }
        }
    }

    #[test]
    fn a_dig_site_costs_the_first_bill() {
        assert_eq!(build_cost(BuildingKind::DigSite), Stock::of(&[(Ware::Plank, 4), (Ware::Stone, 2), (Ware::Bread, 1)]));
        assert_eq!(build_cost(BuildingKind::Well), BuildingKind::Well.cost());
    }

    #[test]
    fn json_shows_found_ruins_digs_and_portals() {
        let mut world = World::new(7);
        let ruin = world.ruins.all()[0].node;
        assert_eq!(ruin_json(&world, ruin), r#""found":false"#);
        assert_eq!(portals_json(&world), r#""portals":[]"#);
        world.apply(Command::DiscoverRuin(ruin)).unwrap();
        let n = world.dig_spot(ruin).unwrap();
        world.apply(Command::PlaceBuilding(BuildingKind::DigSite, n)).unwrap();
        let (x, y) = world.map.xy(n);
        assert_eq!(ruin_json(&world, ruin), format!(r#""found":true,"dig":{{"site":[{x},{y}],"tier":1,"done":false}}"#));
        let state = state_json(&world);
        assert_eq!(state.matches(r#""found":"#).count(), world.ruins.all().len());
        assert!(state.ends_with(r#""portals":[]}"#), "{state}");
    }
}
