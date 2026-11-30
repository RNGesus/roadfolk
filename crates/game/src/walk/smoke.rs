use super::*;

/// Native automation entry point. Drive the same screen picker, build palette,
/// placement and connection as the player, then let the economy finish the job.
pub fn smoke(game: &mut Game, screenshot: Option<&str>) {
    use crate::{Action, Tool};
    use sim::BuildingKind;
    let kind = BuildingKind::Well;
    let center = vec2(screen_width(), screen_height()) * 0.5;
    let walk = game.walk.as_mut().expect("walk-test starts in first person");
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
    let drawn = on_screen(walk, map, point(map, site)).expect("site in view");
    assert!(drawn.distance(center) > 60., "the off-centre pick is not off centre");
    assert_eq!(walk.pick(&game.world, drawn), Some(site), "off-centre picking");
    (walk.yaw, walk.pitch) = (yaw, pitch);
    game.run(Action::Palette);
    let tile = game.palette().tiles.into_iter().find(|(_, k)| *k == kind).unwrap().0;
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
    assert!(game.world.connected_to_hq(flag), "walk-test road did not connect");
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
        game.world.tick();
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
        let deer = game.world.animals.values().next().expect("wildlife on test map");
        let start = point(map, deer.walker.pos);
        let target = deer.walker.next.map_or(start, |n| {
            start.lerp(point(map, n), deer.walker.step as f32 / sim::STEP_TICKS as f32)
        });
        let spot = map
            .neighbors(deer.walker.pos)
            .find(|&n| Walk::obstruction(&game.world, point(map, n).truncate()) <= 0. && map.object[n as usize] == Object::None)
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
    println!("walk-test passed: walked, picked Well at node {site}, connected to HQ at node {gate}, completed construction");
}

/// Where `p` is drawn on screen, if in front of the camera.
fn on_screen(walk: &Walk, map: &Map, p: Vec3) -> Option<Vec2> {
    let clip = walk.camera(map).matrix() * p.extend(1.);
    (clip.w > 0.).then(|| {
        let ndc = clip.truncate().truncate() / clip.w;
        vec2((ndc.x + 1.) * 0.5 * screen_width(), (1. - ndc.y) * 0.5 * screen_height())
    })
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
    let at = |n| on_screen(walk, map, point(map, n)).expect("in view");
    let (home, east, west) = (at(hq), at(map.node(x + 2, y)), at(map.node(x - 2, y)));
    assert!(east.x > home.x && home.x > west.x, "east is drawn left of west: the walk is mirrored");
    let (near, far) = (at(map.node(x, y + 2)), at(map.node(x, y - 2)));
    assert!(far.y < home.y && home.y < near.y, "north is not ahead");
    (walk.pos, walk.yaw, walk.pitch) = saved;
}

fn capture(game: &mut Game, screenshot: Option<&str>, stage: &str) {
    let Some(path) = screenshot.map(std::path::Path::new) else { return };
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("walk");
    let image = path.with_file_name(format!("{stem}-{stage}.png"));
    game.draw(true);
    get_screen_data().export_png(image.to_str().unwrap());
}
