//! Dig sites in the game (#17): which build spots and bills a dig uses, and the digs and portals
//! in the `?agent` state. The rules themselves live in `sim` (`World::dig_ruin_near`,
//! `World::can_post_dig`, `World::portals`).

use sim::{BuildingKind, DigTier, NodeId, Portal, Stock, World};
use std::fmt::Write;

/// Whether `kind` may go up at `n`, as `Command::PlaceBuilding` decides it: a dig site also needs a
/// found ruin without a site within `sim::DIG_REACH` steps, whose first dig is unlocked.
pub fn can_place(world: &World, kind: BuildingKind, n: NodeId) -> bool {
    world.can_place(kind, n)
        && (kind != BuildingKind::DigSite
            || world
                .dig_ruin_near(n)
                .is_some_and(|r| world.can_post_dig(r, 1).is_ok()))
}

/// Some found ruin still has no dig site, so the build palette offers one.
pub fn site_wanted(world: &World) -> bool {
    world
        .ruins
        .all()
        .iter()
        .any(|r| world.found.contains(&r.node) && world.dig_site(r.node).is_none())
}

/// What placing `kind` costs: a dig site posts the first tier's bill.
pub fn build_cost(kind: BuildingKind) -> Stock {
    if kind == BuildingKind::DigSite {
        DigTier::of(1).cost()
    } else {
        kind.cost()
    }
}

fn tile(world: &World, n: NodeId) -> String {
    let (x, y) = world.map.xy(n);
    format!("[{x},{y}]")
}

/// A ruin's `"found":B` and, once staked, `,"dig":{"site":[c,r],"tier":T,"done":B}`, to follow
/// the other fields of its object in the `?agent` state.
pub fn ruin_json(world: &World, ruin: NodeId) -> String {
    let mut json = format!(r#""found":{}"#, world.found.contains(&ruin));
    if let Some((b, dig)) = world
        .dig_site(ruin)
        .map(|s| &world.buildings[s as usize])
        .and_then(|b| Some((b, b.dig?)))
    {
        write!(
            json,
            r#","dig":{{"site":{},"tier":{},"done":{}}}"#,
            tile(world, b.node),
            dig.tier,
            b.is_active()
        )
        .unwrap();
    }
    json
}

/// Keep the original landmark tile and include the reserved approach and safe landing separately.
pub fn portals_json(world: &World) -> String {
    let list: Vec<_> = world
        .portals()
        .into_iter()
        .map(|p| {
            let (kind, n) = match p {
                Portal::Headquarters(n) => ("Headquarters", n),
                Portal::Ruin(n) => ("Ruin", n),
            };
            let gate = crate::walk::portals::gate(world, p);
            let location = |n: Option<NodeId>| n.map_or("null".into(), |n| tile(world, n));
            format!(
                r#"{{"kind":"{kind}","tile":{},"arch":{},"landing":{}}}"#,
                tile(world, n),
                location(gate.map(|g| g.arch)),
                location(gate.and_then(|g| g.landing))
            )
        })
        .collect();
    format!(
        r#""portalCooldown":{},"portals":[{}]"#,
        world.portal_cooldown,
        list.join(",")
    )
}

/// The digs part of the `?agent` state on its own, for native checks (`--dig-test`):
/// `{"ruins":[{"tile":[c,r],"found":B[,"dig":{...}]},...],"portals":[...]}`.
pub fn state_json(world: &World) -> String {
    let ruins: Vec<_> = world
        .ruins
        .all()
        .iter()
        .map(|r| {
            format!(
                r#"{{"tile":{},{}}}"#,
                tile(world, r.node),
                ruin_json(world, r.node)
            )
        })
        .collect();
    format!(
        r#"{{"ruins":[{}],{}}}"#,
        ruins.join(","),
        portals_json(world)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{Command, Ware};

    /// A spot where a dig site may go beside `ruin`, by the sim's own rules.
    fn dig_spot(world: &World, ruin: NodeId) -> Option<NodeId> {
        (0..world.map.len() as NodeId).find(|&n| {
            world.dig_ruin_near(n) == Some(ruin) && world.can_place(BuildingKind::DigSite, n)
        })
    }

    #[test]
    fn dig_spots_follow_the_place_command() {
        let mut world = World::new(7);
        let ruin = world.ruins.all()[0].node;
        assert!(!site_wanted(&world));
        let spots = |world: &World| {
            (0..world.map.len() as NodeId)
                .filter(|&n| can_place(world, BuildingKind::DigSite, n))
                .collect::<Vec<_>>()
        };
        assert!(spots(&world).is_empty(), "no dig before a ruin is found");
        world.apply(Command::DiscoverRuin(ruin)).unwrap();
        assert!(site_wanted(&world));
        let open = spots(&world);
        assert!(!open.is_empty());
        for &n in &open {
            assert!(
                world
                    .clone()
                    .apply(Command::PlaceBuilding(BuildingKind::DigSite, n))
                    .is_ok(),
                "node {n}"
            );
        }
        let n = dig_spot(&world, ruin).unwrap();
        assert!(open.contains(&n));
        world
            .apply(Command::PlaceBuilding(BuildingKind::DigSite, n))
            .unwrap();
        assert!(!site_wanted(&world));
        assert!(spots(&world).is_empty(), "one site per ruin");
        let well = (0..world.map.len() as NodeId)
            .find(|&o| world.can_place(BuildingKind::Well, o))
            .unwrap();
        assert!(
            can_place(&world, BuildingKind::Well, well),
            "other buildings place as before"
        );
    }

    #[test]
    fn a_dig_site_costs_the_first_bill() {
        assert_eq!(
            build_cost(BuildingKind::DigSite),
            Stock::of(&[(Ware::Plank, 4), (Ware::Stone, 2), (Ware::Bread, 1)])
        );
        assert_eq!(build_cost(BuildingKind::Well), BuildingKind::Well.cost());
    }

    #[test]
    fn json_shows_found_ruins_digs_and_portals() {
        let mut world = World::new(7);
        let ruin = world.ruins.all()[0].node;
        assert_eq!(ruin_json(&world, ruin), r#""found":false"#);
        assert_eq!(portals_json(&world), r#""portalCooldown":0,"portals":[]"#);
        world.apply(Command::DiscoverRuin(ruin)).unwrap();
        let n = dig_spot(&world, ruin).unwrap();
        world
            .apply(Command::PlaceBuilding(BuildingKind::DigSite, n))
            .unwrap();
        let (x, y) = world.map.xy(n);
        assert_eq!(
            ruin_json(&world, ruin),
            format!(r#""found":true,"dig":{{"site":[{x},{y}],"tier":1,"done":false}}"#)
        );
        let state = state_json(&world);
        assert_eq!(
            state.matches(r#""found":"#).count(),
            world.ruins.all().len()
        );
        assert!(state.ends_with(r#""portals":[]}"#), "{state}");
    }
}
