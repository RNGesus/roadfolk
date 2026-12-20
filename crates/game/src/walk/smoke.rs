use super::*;

/// Native automation entry point. Drive the same screen picker, build palette,
/// placement and connection as the player, then let the economy finish the job.
pub fn smoke(game: &mut Game, screenshot: Option<&str>) {
    use crate::{Action, Tool};
    use sim::BuildingKind;
    let kind = BuildingKind::Well;
    let center = vec2(screen_width(), screen_height()) * 0.5;
    let walk = game
        .walk
        .as_mut()
        .expect("walk-test starts in first person");
    let initial = walk.pos;
    walk.move_by(&game.world, walk.right() * 1.0);
    assert!(initial.distance(walk.pos) > 0.9, "walk-test could not move");
    layout_matches_the_map(game);
    let walk = game.walk.as_mut().unwrap();
    let aim = |walk: &mut Walk, map: &Map, n: NodeId, z: f32| {
        let d = point(map, n) + Vec3::Z * z - walk.camera(map).position;
        walk.yaw = d.y.atan2(d.x);
        walk.pitch = d.z.atan2(d.truncate().length());
    };
    let map = &game.world.map;
    let gate = game.world.flags[game.world.hq_flag() as usize].node;
    let mut sites: Vec<_> = (0..map.len() as NodeId)
        .filter(|&n| game.world.can_place(kind, n) && walk.build_clear_here(&game.world, kind, n))
        .filter(|&n| map.dist(gate, n) >= 2 && map.dist(gate, n) <= 4)
        .collect();
    sites.sort_by_key(|&n| map.dist(n, walk.node(map)));
    let site = sites
        .into_iter()
        .find(|&n| {
            aim(walk, map, n, 0.);
            walk.pick(&game.world, center) == Some(n)
        })
        .expect("walk-test needs a visible legal site");
    // Picking off the centre of the screen: look a little up and to the side of the site and
    // click where it is drawn.
    let (yaw, pitch) = (walk.yaw, walk.pitch);
    walk.yaw += 0.22;
    walk.pitch += 0.08;
    let drawn = walk.screen_positions(map)[site as usize];
    assert!(drawn.is_finite(), "site in view");
    assert!(
        drawn.distance(center) > 60.,
        "the off-centre pick is not off centre"
    );
    assert_eq!(
        walk.pick(&game.world, drawn),
        Some(site),
        "off-centre picking"
    );
    (walk.yaw, walk.pitch) = (yaw, pitch);
    game.run(Action::Palette);
    let tile = game
        .palette()
        .tiles
        .into_iter()
        .find(|(_, k)| *k == kind)
        .unwrap()
        .0;
    game.left_click(tile.center());
    assert!(game.tool == Tool::Build(kind));
    game.hover = game.hover_at(center);
    capture(game, screenshot, "placement");
    game.left_click(center);
    let b = game.world.buildings.last().unwrap();
    assert_eq!((b.kind, b.node), (kind, site));
    let flag = b.flag;
    assert_eq!(game.road_start, Some(game.world.flags[flag as usize].node));
    let walk = game.walk.as_mut().unwrap();
    aim(walk, &game.world.map, gate, 1.5);
    game.hover = game.hover_at(center);
    assert_eq!(game.hover, Some(gate), "HQ flag picking");
    capture(game, screenshot, "route");
    game.left_click(center);
    assert!(
        game.world.connected_to_hq(flag),
        "walk-test road did not connect"
    );
    let mut half_built = false;
    for _ in 0..8000 {
        let b = game.world.buildings.last().unwrap();
        if b.is_active() {
            break;
        }
        if !half_built && b.build_fraction() >= 0.5 {
            // The site half built, rising inside its scaffolding, wares waiting at the flags.
            half_built = true;
            let walk = game.walk.as_mut().unwrap();
            aim(walk, &game.world.map, site, 2.);
            game.hover = None;
            capture(game, screenshot, "construction");
        }
        game.step_sim();
    }
    assert!(
        game.world.buildings.last().unwrap().is_active(),
        "walk-test construction did not finish"
    );
    game.run(Action::Tool(Tool::Inspect));
    game.msg = None;
    let walk = game.walk.as_mut().unwrap();
    for _ in 0..12 {
        walk.move_by(&game.world, walk.right() * 0.6);
    }
    aim(walk, &game.world.map, site, 3.);
    game.paused = true;
    if screenshot.is_some() {
        let map = &game.world.map;
        let saved = (walk.pos, walk.yaw, walk.pitch);
        let deer = game
            .world
            .animals
            .values()
            .next()
            .expect("wildlife on test map");
        let start = point(map, deer.walker.pos);
        let target = deer.walker.next.map_or(start, |n| {
            start.lerp(
                point(map, n),
                deer.walker.step as f32 / sim::STEP_TICKS as f32,
            )
        });
        let spot = map
            .neighbors(deer.walker.pos)
            .find(|&n| {
                Walk::obstruction(&game.world, point(map, n).truncate()) <= 0.
                    && map.object[n as usize] == Object::None
            })
            .expect("clear viewing spot beside test deer");
        walk.pos = point(map, spot).truncate();
        let towards = target + Vec3::Z * 2.2 - walk.camera(map).position;
        walk.yaw = towards.truncate().to_angle();
        walk.pitch = towards.z.atan2(towards.truncate().length());
        game.hover = None;
        capture(game, screenshot, "wildlife");
        let walk = game.walk.as_mut().unwrap();
        (walk.pos, walk.yaw, walk.pitch) = saved;
    }
    stock_targets(game, screenshot);
    println!(
        "walk-test passed: walked, picked Well at node {site}, connected to HQ at node {gate}, completed construction, set stock targets"
    );
}

/// Open the stock from the headquarters on foot and set targets with its - and + buttons, then
/// once more on the map (`walk-stock.png`, `walk-stock-map.png`).
fn stock_targets(game: &mut Game, screenshot: Option<&str>) {
    use crate::Action;
    use sim::{MAX_STOCK_TARGET, STOCK_TARGET, Ware};
    let center = vec2(screen_width(), screen_height()) * 0.5;
    let hq = game.world.buildings[game.world.hq as usize].node;
    let walk = game.walk.as_mut().unwrap();
    let map = &game.world.map;
    let stand = (0..map.len() as NodeId)
        .filter(|&n| {
            map.dist(n, hq) == 3 && Walk::obstruction(&game.world, point(map, n).truncate()) <= 0.
        })
        .find(|&n| {
            walk.pos = point(map, n).truncate();
            aim_at(walk, map, hq, 2.);
            walk.pick(&game.world, center) == Some(hq)
        })
        .expect("a spot that sees the headquarters");
    walk.pos = point(map, stand).truncate();
    game.hover = game.hover_at(center);
    assert_eq!(game.hover, Some(hq), "HQ picking on foot");
    game.left_click(center);
    assert!(game.stock_open, "the headquarters opened the stock on foot");

    let row = |game: &Game, ware: Ware| game.stock_rows().find(|r| r.ware == ware).unwrap();
    let click =
        |game: &mut Game, at: Vec2, times: usize| (0..times).for_each(|_| game.left_click(at));
    let target = |game: &Game, ware: Ware| game.world.stock_target[ware];
    let fish = row(game, Ware::Fish);
    click(game, fish.more.center(), 3);
    assert_eq!(
        target(game, Ware::Fish),
        STOCK_TARGET + 3,
        "+ raises the target by one"
    );
    let water = row(game, Ware::Water);
    click(game, water.less.center(), STOCK_TARGET as usize + 2);
    assert_eq!(target(game, Ware::Water), 0, "- stops at 0");
    assert!(
        game.stock_step(Ware::Water, false, false).is_none(),
        "- is off at 0"
    );
    // Keep all switches the number off; a number set later switches Keep all off again.
    let meat = row(game, Ware::Meat);
    game.left_click(meat.keep.center());
    assert!(game.world.keeps_all(Ware::Meat));
    click(game, meat.more.center(), 1);
    assert!(
        game.world.keeps_all(Ware::Meat),
        "+ does nothing while Keep all is on"
    );
    let coal = row(game, Ware::Coal);
    click(game, coal.more.center(), 120);
    assert_eq!(
        target(game, Ware::Coal),
        MAX_STOCK_TARGET,
        "+ stops at the maximum"
    );
    // Building materials have no target to set.
    let planks = row(game, Ware::Plank);
    click(game, planks.less.center(), 1);
    assert!(game.world.keeps_all(Ware::Plank));
    game.hover = None;
    capture(game, screenshot, "stock");

    // The same panel on the map.
    game.run(Action::Walk);
    assert!(game.walk.is_none() && game.stock_open);
    game.view.cam = game.node_pos[hq as usize];
    let fish = row(game, Ware::Fish);
    click(game, fish.less.center(), 1);
    assert_eq!(
        target(game, Ware::Fish),
        STOCK_TARGET + 2,
        "- lowers the target on the map"
    );
    game.hover = None;
    capture(game, screenshot, "stock-map");
}

/// Facing north from south of the headquarters, what lies east of it on the map is drawn to
/// the right of it, and what lies north further away: the walk is not a mirror image.
fn layout_matches_the_map(game: &mut Game) {
    let map = &game.world.map;
    let hq = game.world.buildings[game.world.hq as usize].node;
    let (x, y) = map.xy(hq);
    let walk = game.walk.as_mut().unwrap();
    let saved = (walk.pos, walk.yaw, walk.pitch);
    walk.pos = point(map, hq).truncate() - Vec2::Y * 4. * STEP;
    (walk.yaw, walk.pitch) = (std::f32::consts::FRAC_PI_2, 0.);
    let positions = walk.screen_positions(map);
    let at = |n: NodeId| positions[n as usize];
    assert!(at(map.node(x, y + 5)).is_nan(), "behind the camera");
    assert!(at(map.node(x + 10, y)).is_nan(), "outside the view");
    let (home, east, west) = (at(hq), at(map.node(x + 2, y)), at(map.node(x - 2, y)));
    assert!(
        east.x > home.x && home.x > west.x,
        "east is drawn left of west: the walk is mirrored"
    );
    let (near, far) = (at(map.node(x, y + 2)), at(map.node(x, y - 2)));
    assert!(far.y < home.y && home.y < near.y, "north is not ahead");
    (walk.pos, walk.yaw, walk.pitch) = saved;
}

fn capture(game: &mut Game, screenshot: Option<&str>, stage: &str) {
    let Some(path) = screenshot.map(std::path::Path::new) else {
        return;
    };
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("walk");
    let image = path.with_file_name(format!("{stem}-{stage}.png"));
    game.draw(true);
    crate::save_screen(image.to_str().unwrap());
}

/// Native automation for digs (#17), with `--dig-test`: find a ruin on foot by looking at it,
/// stake a dig beside it from the map with the build palette, connect it to the headquarters,
/// let the economy finish its first tier, then check the `?agent` state's digs and portals
/// (`crate::digs::state_json`) and post the next tier from the site panel once a second ruin is
/// found by walking up to it.
pub fn dig_smoke(game: &mut Game, screenshot: Option<&str>, travel: bool) {
    use crate::{Action, Tool, digs};
    use sim::{BuildingKind, Command};
    let kind = BuildingKind::DigSite;
    let center = vec2(screen_width(), screen_height()) * 0.5;
    let gate = game.world.flags[game.world.hq_flag() as usize].node;
    assert!(
        game.world.found.is_empty() && !digs::site_wanted(&game.world),
        "a new world has found nothing"
    );
    // Overhead play finds nothing, wherever the map looks.
    game.run(Action::Walk);
    for r in game.world.ruins.all().to_vec() {
        game.view.cam = game.node_pos[r.node as usize];
        game.discover_ruins();
    }
    assert!(game.world.found.is_empty(), "the map view found a ruin");
    game.run(Action::Walk);

    // For travel, take the most distant reachable ruin instead of the closest one.
    let (ruin, site) = dig_target(&game.world, gate, travel)
        .expect("a ruin with a dig site that can reach the headquarters");
    let walk = game
        .walk
        .as_mut()
        .expect("walk-test starts in first person");
    let map = &game.world.map;
    // A spot out of the near rule's reach that sees the ruin when facing it and doesn't facing away.
    let stand = (0..map.len() as NodeId)
        .filter(|&n| (6..=10).contains(&map.dist(n, ruin)))
        .filter(|&n| {
            game.world
                .ruins
                .all()
                .iter()
                .all(|r| r.footprint.iter().all(|&f| map.dist(n, f) > FIND_NEAR))
        })
        .filter(|&n| Walk::obstruction(&game.world, point(map, n).truncate()) <= 0.)
        .find(|&n| {
            walk.pos = point(map, n).truncate();
            aim_at(walk, map, ruin, 6.);
            let seen = walk.sighted_ruin(&game.world) == Some(ruin);
            walk.yaw += std::f32::consts::PI;
            let away = walk.sighted_ruin(&game.world).is_none();
            seen && away
        })
        .expect("a spot that sees the ruin from afar");
    walk.pos = point(map, stand).truncate();
    aim_at(walk, map, ruin, 6.);
    walk.yaw += std::f32::consts::PI;
    game.discover_ruins();
    assert!(game.world.found.is_empty(), "found facing away");
    let walk = game.walk.as_mut().unwrap();
    aim_at(walk, &game.world.map, ruin, 6.);
    game.discover_ruins();
    assert!(
        game.world.found.contains(&ruin),
        "looking at the ruin did not find it"
    );
    let walk = game.walk.as_mut().unwrap();
    walk.found_notice.as_mut().expect("a found notice").elapsed = 1.;
    assert_eq!(walk.found_notice(), Some(ruin));
    game.hover = None;
    capture(game, screenshot, "found");
    if travel {
        let (gate, art) = portals::markers(&game.world)
            .find(|(g, _)| g.portal == sim::Portal::Ruin(ruin))
            .unwrap();
        assert_eq!(art, crate::live3d::ruins::portal::PortalArt::Dormant);
        assert!(portals::gates(&game.world).next().is_none());
        close_portal(game, screenshot, gate, "dormant");
    }

    // A pick on the visible stones in the walk and a map click select the same site.
    game.run(Action::Tool(Tool::Build(kind)));
    let map = &game.world.map;
    let walk = game.walk.as_mut().unwrap();
    let visible = game.world.nodes_within(ruin, 5).into_iter().any(|n| {
        let pos = point(map, n).truncate();
        if map.dist(n, ruin) < 3 || Walk::obstruction(&game.world, pos) > 0. {
            return false;
        }
        walk.pos = pos;
        aim_at(walk, map, ruin, 6.);
        walk.pick(&game.world, center) == Some(ruin)
    });
    assert!(visible, "a view of the ruin within picking distance");
    assert_eq!(game.hover_at(center), Some(site), "stake on foot");
    game.run(Action::Tool(Tool::Inspect));

    // Stake the dig from the map, with the build palette and a click, as the player does.
    game.run(Action::Walk);
    assert!(game.walk.is_none());
    game.run(Action::Palette);
    let tile = game
        .palette()
        .tiles
        .into_iter()
        .find(|(_, k)| *k == kind)
        .expect("Dig site in the palette")
        .0;
    game.left_click(tile.center());
    assert!(game.tool == Tool::Build(kind));
    game.view.cam = game.node_pos[ruin as usize];
    game.hover = game.hover_at(center);
    assert_eq!(game.hover, Some(site), "the dig snaps to the ruin");
    let preview = game.world.building_gate(kind, site).unwrap();
    game.left_click(center);
    let id = game.world.dig_site(ruin).expect("the dig site was placed");
    let b = &game.world.buildings[id as usize];
    assert_eq!(
        (b.kind, b.node, b.dig.map(|d| d.tier)),
        (kind, site, Some(1))
    );
    assert!(!digs::site_wanted(&game.world), "one site per ruin");
    assert!(
        game.palette().tiles.iter().all(|(_, k)| *k != kind),
        "the palette still offers a dig site"
    );
    let flag = b.flag;
    assert_eq!(game.road_start, Some(preview));
    assert_eq!(game.world.flags[flag as usize].node, preview);
    game.view.cam = game.node_pos[gate as usize];
    game.hover = game.hover_at(center);
    assert_eq!(game.hover, Some(gate), "HQ flag picking");
    game.left_click(center);
    assert!(
        game.world.connected_to_hq(flag),
        "dig-test road did not connect"
    );

    // The site panel shows the bill while carriers bring it.
    game.run(Action::Tool(Tool::Inspect));
    game.msg = None;
    game.view.cam = game.node_pos[preview as usize];
    assert_eq!(
        game.hover_at(center),
        Some(preview),
        "flag stays selectable"
    );
    game.view.cam = game.node_pos[ruin as usize];
    assert_eq!(
        game.hover_at(center),
        Some(site),
        "inspect through the ruin"
    );
    game.view.cam = game.node_pos[site as usize];
    game.hover = game.hover_at(center);
    game.left_click(center);
    assert_eq!(
        game.site_open,
        Some(id),
        "clicking the dig site opens its panel"
    );
    let mut shown = false;
    for _ in 0..40_000 {
        if game.world.buildings[id as usize].is_active() {
            break;
        }
        if !shown
            && matches!(game.world.buildings[id as usize].state, sim::BuildState::Construction { delivered, .. } if delivered.total() >= 4)
        {
            shown = true;
            let panel = game.site_panel().expect("site panel");
            assert!(panel.post.is_none());
            game.hover = None;
            capture(game, screenshot, "site");
        }
        game.step_sim();
    }
    assert!(
        game.world.buildings[id as usize].is_active(),
        "dig-test tier 1 did not finish"
    );
    assert!(
        game.site_panel().expect("site panel").post.is_none(),
        "tier 2 needs a second ruin"
    );

    // What `?agent` reports: the ruin found, its first dig done, a portal there and at home.
    let state = digs::state_json(&game.world);
    let map = game.world.map.clone();
    let at = |n: NodeId| {
        let (x, y) = map.xy(n);
        format!("[{x},{y}]")
    };
    let hq = game.world.buildings[game.world.hq as usize].node;
    let entry = format!(
        r#"{{"tile":{},"found":true,"dig":{{"site":{},"tier":1,"done":true}}}}"#,
        at(ruin),
        at(site)
    );
    assert!(state.contains(&entry), "{state}");
    assert_eq!(state.matches(r#""found":true"#).count(), 1, "{state}");
    for (kind, n) in [("Headquarters", hq), ("Ruin", ruin)] {
        assert!(
            state.contains(&format!(r#"{{"kind":"{kind}","tile":{},"arch":"#, at(n))),
            "{state}"
        );
    }
    assert_eq!(game.world.portals().len(), 2);
    if travel {
        game.site_open = None;
        use crate::live3d::ruins::portal::PortalArt::*;
        for kind in [Arch, Dormant, Oval] {
            assert!(
                game.art.portal(kind).is_some(),
                "{kind:?} sprite missing from the map bake"
            );
        }
        assert!(
            portals::markers(&game.world)
                .any(|(g, k)| g.portal == sim::Portal::Ruin(ruin) && k == Oval)
        );
        game.view.cam = game.node_pos[ruin as usize];
        capture(game, screenshot, "ruin-map");
        game.view.cam = game.node_pos[hq as usize];
        capture(game, screenshot, "map");
        game.run(Action::Walk);
        portal_trip(game, screenshot);
        return;
    }

    // Walking up to a second ruin finds it, which unlocks the next dig here.
    game.run(Action::Walk);
    let walk = game.walk.as_mut().unwrap();
    let map = &game.world.map;
    let (other, near) = game
        .world
        .ruins
        .all()
        .iter()
        .filter(|r| r.node != ruin)
        .find_map(|r| {
            let spot = (0..map.len() as NodeId).find(|&n| {
                r.footprint.iter().map(|&f| map.dist(n, f)).min() == Some(FIND_NEAR)
                    && Walk::obstruction(&game.world, point(map, n).truncate()) <= 0.
            })?;
            Some((r.node, spot))
        })
        .expect("a place beside a second ruin");
    walk.pos = point(map, near).truncate();
    aim_at(walk, map, other, 0.);
    walk.yaw += std::f32::consts::PI;
    game.discover_ruins();
    assert!(
        game.world.found.contains(&other),
        "walking up to a ruin did not find it"
    );
    game.run(Action::Walk);
    let post = game
        .site_panel()
        .and_then(|p| p.post)
        .expect("a button to post the next dig");
    game.hover = None;
    capture(game, screenshot, "post");
    game.left_click(post.center());
    assert_eq!(game.world.buildings[id as usize].flag, flag);
    let b = &game.world.buildings[id as usize];
    assert_eq!(
        (b.dig.map(|d| d.tier), b.is_active()),
        (Some(2), false),
        "the next dig was not posted"
    );
    assert!(
        game.world.apply(Command::PostDig { site: id }).is_err(),
        "posted twice"
    );
    assert_eq!(game.world.portals().len(), 2, "the portals stay open");
    // Opening the stock from the headquarters closes the dig panel: both sit top right.
    let hq = game.world.buildings[game.world.hq as usize].node;
    game.view.cam = game.node_pos[hq as usize];
    game.hover = game.hover_at(center);
    assert_eq!(game.hover, Some(hq), "HQ picking");
    game.left_click(center);
    assert!(
        game.stock_open && game.site_open.is_none(),
        "the stock opened under the dig panel"
    );
    if screenshot.is_some() {
        bill_frames(game, id, screenshot);
    }
    println!(
        "dig-test passed: found ruin {} on foot, staked a dig at node {site}, finished tier 1 (2 portals), posted tier 2",
        at(ruin)
    );
}

/// Screenshots only (`dig-bills-map.png`, `dig-bills-walk.png`, `dig-bills-walk-small.png`): the
/// dig site raised to its deep tier 3 bill, partly delivered, beside an ordinary Bakery site, on
/// the map and on foot. The bills are set by hand, so this runs last and nothing steps after it.
fn bill_frames(game: &mut Game, id: u32, screenshot: Option<&str>) {
    use sim::{BuildState, BuildingKind, Stock, Ware};
    game.stock_open = false;
    game.site_open = None;
    game.hover = None;
    let site = game.world.buildings[id as usize].node;
    let b = &mut game.world.buildings[id as usize];
    b.dig.as_mut().expect("a dig site").tier = 3;
    let delivered = Stock::of(&[
        (Ware::Plank, 5),
        (Ware::Stone, 8),
        (Ware::Iron, 1),
        (Ware::Coin, 2),
    ]);
    b.state = BuildState::Construction {
        delivered,
        progress: 0,
    };
    let map = &game.world.map;
    let small = (0..map.len() as NodeId)
        .filter(|&n| (4..=6).contains(&map.dist(n, site)))
        .find(|&n| game.world.can_place(BuildingKind::Bakery, n))
        .expect("room for a Bakery near the dig site");
    game.world
        .apply(sim::Command::PlaceBuilding(BuildingKind::Bakery, small))
        .expect("Bakery placed");
    let b = game.world.buildings.last_mut().unwrap();
    b.state = BuildState::Construction {
        delivered: Stock::of(&[(Ware::Plank, 1), (Ware::Stone, 2)]),
        progress: 0,
    };
    game.view.cam = (game.node_pos[site as usize] + game.node_pos[small as usize]) * 0.5;
    game.view.zoom = 2.8;
    capture(game, screenshot, "bills-map");
    game.run(crate::Action::Walk);
    // Look at each bill from in front of the site and to the side, a step and a half off.
    for (stage, target) in [("bills-walk", site), ("bills-walk-small", small)] {
        let map = &game.world.map;
        let b = game
            .world
            .buildings
            .iter()
            .find(|b| b.node == target)
            .unwrap();
        let half = crate::live3d::footprint_half(b.kind.size());
        let turn = Vec2::from_angle(super::scene::MODEL_YAW);
        let base = super::scene::base(map, b);
        let bill = base.truncate() + turn.rotate(vec2(half * 0.7 - 2.5, half + 2.));
        let walk = game.walk.as_mut().unwrap();
        walk.pos = bill + turn.rotate(Vec2::from_angle(std::f32::consts::FRAC_PI_4) * 1.6 * STEP);
        let d = bill.extend(base.z) - walk.camera(map).position;
        walk.yaw = d.y.atan2(d.x);
        walk.pitch = d.z.atan2(d.truncate().length());
        capture(game, screenshot, stage);
    }
}

/// The ruin, and the dig site beside it, whose site flag has the shortest road to `gate` (found
/// on a copy of the world).
fn dig_target(world: &World, gate: NodeId, distant: bool) -> Option<(NodeId, NodeId)> {
    let map = &world.map;
    world
        .ruins
        .all()
        .iter()
        .filter_map(|r| {
            let mut copy = world.clone();
            copy.apply(sim::Command::DiscoverRuin(r.node)).ok()?;
            let n = copy.dig_spot(r.node)?;
            copy.apply(sim::Command::PlaceBuilding(sim::BuildingKind::DigSite, n))
                .ok()?;
            let flag = copy.flags[copy.buildings.last()?.flag as usize].node;
            Some((copy.find_road_path(flag, gate)?.len(), r.node, n))
        })
        .min_by_key(|&(steps, ruin, _)| {
            if distant {
                u32::MAX - map.dist(ruin, gate)
            } else {
                steps as u32
            }
        })
        .map(|(_, ruin, site)| (ruin, site))
}

/// Turns the walker to look at `z` above node `n`.
fn aim_at(walk: &mut Walk, map: &Map, n: NodeId, z: f32) {
    aim_point(walk, map, point(map, n) + Vec3::Z * z);
}

fn aim_point(walk: &mut Walk, map: &Map, target: Vec3) {
    let d = target - walk.camera(map).position;
    walk.yaw = d.y.atan2(d.x);
    walk.pitch = d.z.atan2(d.truncate().length());
}

/// Check the same proximity, aim, menu and cooldown state exposed to the web agent.
fn portal_trip(game: &mut Game, screenshot: Option<&str>) {
    let gates = portals::gates(&game.world).collect::<Vec<_>>();
    assert_eq!(gates.len(), 2);
    let distance = game.world.map.dist(gates[0].arch, gates[1].arch);
    let walk = game.walk.as_mut().unwrap();
    walk.pos = point(&game.world.map, gates[0].landing.unwrap()).truncate();
    game.hover = None;
    for (i, stage) in [(0, "home"), (1, "ruin")] {
        let walk = game.walk.as_mut().unwrap();
        let world = &game.world;
        aim_point(walk, &world.map, gates[i].at + Vec3::Z * 4.);
        walk.yaw += std::f32::consts::PI;
        walk.open_travel(world);
        assert!(walk.travel_from.is_none(), "facing away");
        aim_point(walk, &world.map, gates[i].at + Vec3::Z * 4.);
        if i == 1 {
            walk.open_travel(world);
            assert!(walk.travel_from.is_none(), "return during cooldown");
            assert!(crate::digs::state_json(world).contains(r#""portalCooldown":600"#));
            walk.arrived = None;
            capture(game, screenshot, "cooldown");
            for _ in 0..sim::PORTAL_COOLDOWN {
                game.step_sim();
            }
        }
        capture(game, screenshot, stage);
        wide(game, screenshot, gates[i], stage);
        close_portal(game, screenshot, gates[i], &format!("{stage}-close"));
        assert!(game.travel_input(true, false, None));
        assert!(game.travel_input(false, true, None));
        assert_eq!(game.world.portal_cooldown, 0);
        assert!(game.travel_input(true, false, None));
        assert_eq!(
            game.walk.as_ref().unwrap().portal_json(&game.world),
            format!(r#""atPortal":{i},"facingPortal":{i},"portalMenu":true"#)
        );
        capture(game, screenshot, &format!("{stage}-menu"));
        let dest = gates[1 - i];
        let click = portals::first_destination(game, gates[i].portal);
        assert_eq!(
            game.travel_targets_json().unwrap(),
            format!(
                r#""travelTargets":[{{"portal":{},"x":{},"y":{}}}]"#,
                1 - i,
                click.x,
                click.y
            )
        );
        assert!(game.travel_input(false, false, Some(click)));
        let walk = game.walk.as_ref().unwrap();
        assert_eq!(walk.node(&game.world.map), dest.landing.unwrap());
        assert_eq!(
            walk.portal_json(&game.world),
            format!(
                r#""atPortal":{},"facingPortal":null,"portalMenu":false"#,
                1 - i
            )
        );
        assert_eq!(game.world.portal_cooldown, sim::PORTAL_COOLDOWN);
        assert!(crate::digs::state_json(&game.world).contains(r#""portalCooldown":600"#));
    }
    game.walk.as_mut().unwrap().arrived = None;
    println!("portal-test passed: HQ to ruin ({distance} steps) and back, 600-tick cooldown");
}

fn close_portal(game: &mut Game, screenshot: Option<&str>, gate: portals::Gate, stage: &str) {
    if screenshot.is_none() {
        return;
    }
    let map = &game.world.map;
    let walk = game.walk.as_mut().unwrap();
    let pose = (walk.pos, walk.yaw, walk.pitch);
    let home = matches!(gate.portal, sim::Portal::Headquarters(_));
    walk.pos = gate.at.truncate() + gate.facing(map) * if home { 24. } else { 18. };
    aim_point(walk, map, gate.at + Vec3::Z * if home { 9. } else { 3.2 });
    capture(game, screenshot, stage);
    let walk = game.walk.as_mut().unwrap();
    (walk.pos, walk.yaw, walk.pitch) = pose;
}

/// For the docs: `portal-{stage}-wide.png`, the portal with its ruin or headquarters behind it, seen
/// from a few steps out on the arch's outer side or obliquely, from the first spot with nothing in
/// the way and no tree or rock beside it. Puts the walker back where it was.
fn wide(game: &mut Game, screenshot: Option<&str>, gate: portals::Gate, stage: &str) {
    if screenshot.is_none() {
        return;
    }
    let world = &game.world;
    let map = &world.map;
    let (sim::Portal::Headquarters(center) | sim::Portal::Ruin(center)) = gate.portal;
    let (arch, center) = (gate.at.truncate(), point(map, center).truncate());
    let facing = gate.facing(map);
    let out = if facing.dot(arch - center) < 0. {
        -facing
    } else {
        facing
    };
    let walk = game.walk.as_mut().unwrap();
    let pose = (walk.pos, walk.yaw, walk.pitch);
    let open = |walk: &Walk| {
        let n = walk.node(map);
        let to = gate.at + Vec3::Z * 4. - walk.camera(map).position;
        Walk::obstruction(world, walk.pos) <= 0.
            && map.neighbors(n).chain([n]).all(|o| {
                !matches!(
                    map.object[o as usize],
                    Object::Tree { .. } | Object::Rock { .. }
                )
            })
            && walk
                .hit_within(
                    world,
                    walk.camera(map).position,
                    to.normalize(),
                    to.length() - 6.,
                )
                .is_none()
    };
    let turns = if matches!(gate.portal, sim::Portal::Headquarters(_)) {
        [50f32, -50., 25., -25., 0., 75., -75.]
    } else {
        [0., 25., -25., 50., -50., 75., -75.]
    };
    let spots = turns.into_iter().flat_map(|turn| {
        [3., 4., 2.5]
            .map(|steps| arch + Vec2::from_angle(turn.to_radians()).rotate(out) * steps * STEP)
    });
    let look = |walk: &mut Walk, p: Vec2| {
        walk.pos = p;
        let d = arch.lerp(center, 0.35) - p;
        walk.yaw = d.y.atan2(d.x);
        walk.pitch = 0.15;
    };
    let first = spots.clone().next().unwrap();
    if !spots.into_iter().any(|p| {
        look(walk, p);
        open(walk)
    }) {
        look(walk, first);
    }
    capture(game, screenshot, &format!("{stage}-wide"));
    let walk = game.walk.as_mut().unwrap();
    (walk.pos, walk.yaw, walk.pitch) = pose;
}
