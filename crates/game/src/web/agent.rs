//! Compact, read-only browser observations. Only numbers, fixed labels and fieldless enum
//! names enter the JSON; never interpolate arbitrary strings (seed text, messages, saves, etc.).

use super::{
    landmarks::{Landmarks, region_index},
    placement,
};
use crate::{
    Tool,
    menu::App,
    walk::steering::{Focus, farm_room, free_neighbours, link},
};
use macroquad::prelude::{KeyCode, Vec2, is_key_down, screen_height, screen_width};
use sim::{
    BuildState, Building, Job, NodeId, OUTPUT_CAP, SE, UNREACHABLE, Ware, WorkerState, World,
    pods::Planner,
};
use std::fmt::Write;

/// Flags holding at least this many goods appear under `congestion`.
const BUSY_GOODS: usize = 6;

/// `, "name":{"Ware":{"x":X,"y":Y},...}`: clickable controls by ware.
fn points(json: &mut String, name: &str, points: impl Iterator<Item = (Ware, Vec2)>) {
    write!(json, r#", "{name}":{{"#).unwrap();
    for (i, (ware, p)) in points.enumerate() {
        if i > 0 {
            json.push(',');
        }
        write!(json, r#""{ware:?}":{{"x":{},"y":{}}}"#, p.x, p.y).unwrap();
    }
    json.push('}');
}

fn activity(world: &World, bi: u32, b: &Building) -> (&'static str, Option<&'static str>) {
    match b.spec().job {
        Job::Warehouse | Job::WorksOffice | Job::Dig => ("active", None),
        _ if !b.staffed && world.recruit_for(bi).is_some() => {
            ("paused", Some("worker on the road"))
        }
        _ if !b.staffed && b.spec().tool => ("paused", Some("tools")),
        _ if !b.staffed => ("paused", Some("worker")),
        Job::Field { .. }
            if b.worker
                .is_some_and(|id| world.workers[id as usize].state != WorkerState::Inside) =>
        {
            ("working", None)
        }
        _ if b.work_timer > 0 => ("working", None),
        _ if b.exhausted => ("paused", Some("exhausted")),
        _ if world.saturated(b.kind) => ("paused", Some("stock target")),
        _ if b.output.len() >= OUTPUT_CAP => ("paused", Some("output full")),
        _ if !b.inputs_ready() => ("paused", Some("inputs")),
        _ => ("idle", None),
    }
}

/// `podPlan`: the bread-pod planner's progress, then its plan (`sim::pods`), as one JSON object.
/// `tick` is the world tick it was planned from; `search` the `sim::pods::SEARCHES` entry under
/// way or that found the plan. Reasons are fixed labels.
pub(super) fn pod_plan(world: &World, tick: u64, planner: &Planner) -> String {
    let tile = |n: NodeId| {
        let (x, y) = world.map.xy(n);
        format!("[{x},{y}]")
    };
    let plan = match planner.done() {
        None => {
            let (stage, done, of) = planner.progress();
            return format!(
                r#"{{"ready":false,"search":{},"stage":"{stage}","done":{done},"of":{of},"plannedAt":{tick}}}"#,
                planner.search()
            );
        }
        Some(Err(reason)) => {
            return format!(
                r#"{{"ready":true,"fits":false,"reason":"{reason}","plannedAt":{tick}}}"#
            );
        }
        Some(Ok(plan)) => plan,
    };
    let mut json = format!(r#"{{"ready":true,"fits":{},"#, plan.fits);
    if let Some(reason) = plan.reason {
        write!(json, r#""reason":"{reason}","#).unwrap();
    }
    let farms: usize = plan.pods.iter().map(|p| p.farms.len()).sum();
    write!(
        json,
        r#""search":{},"hq":{},"farms":{farms},"pods":["#,
        plan.search,
        tile(plan.hq_flag)
    )
    .unwrap();
    for (i, p) in plan.pods.iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        let farms: Vec<_> = p.farms.iter().map(|&f| tile(f)).collect();
        write!(
            json,
            r#"{{"hub":{},"trunk":{},"bakery":{},"mill":{},"millFlag":{},"well":{},"farms":[{}]}}"#,
            tile(p.hub),
            p.trunk,
            tile(p.bakery),
            tile(p.mill),
            tile(world.map.neighbor(p.mill, SE).unwrap()),
            tile(p.well),
            farms.join(",")
        )
        .unwrap();
    }
    json.push(']');
    for (name, stock) in [("cost", plan.cost), ("stock", plan.stock)] {
        write!(
            json,
            r#","{name}":{{"Plank":{},"Stone":{},"Tools":{}}}"#,
            stock[Ware::Plank],
            stock[Ware::Stone],
            stock[Ware::Tools]
        )
        .unwrap();
    }
    let streaks: Vec<_> = plan.streaks.iter().map(u32::to_string).collect();
    write!(
        json,
        r#","streaks":[{}],"tried":{},"plannedAt":{tick}}}"#,
        streaks.join(","),
        plan.tried
    )
    .unwrap();
    json
}

/// The observation as JSON. `full_roads` adds `roads.paths`: every segment's end flags and path
/// tiles, which can be large, so only `window.roadfolk.fullState()` asks for it. `focus` (from
/// `window.roadfolk.focus`) lists walk sites near its point and measures roads to its targets.
/// `marks` holds the world's fixed `regions` and `ruins`; in walk mode each ruin gains its `view`.
pub(super) fn snapshot(
    app: &App,
    full_roads: bool,
    focus: Option<&Focus>,
    pod_plan: Option<&str>,
    marks: &Landmarks,
) -> String {
    let game = &app.game;
    let world = &game.world;
    let tile = |node: Option<NodeId>| match node {
        Some(n) => {
            let (x, y) = world.map.xy(n);
            format!("[{x},{y}]")
        }
        None => "null".into(),
    };
    let menu = app.panel();
    let mode = if menu.is_some() {
        "menu"
    } else if game.walk.is_some() {
        "walk"
    } else {
        "map"
    };
    let travel = game.walk.as_ref().is_some_and(|w| w.travel_menu());
    let panel = menu.unwrap_or(if travel {
        "travel"
    } else if game.palette_open {
        "palette"
    } else if game.stock_open {
        "stock"
    } else if game.office_open.is_some() {
        "office"
    } else if game.site_open.is_some() {
        "site"
    } else {
        "none"
    });
    let tool = match game.tool {
        Tool::Inspect => "inspect".into(),
        Tool::Flag => "flag".into(),
        Tool::Road => "road".into(),
        Tool::Build(kind) => format!("{kind:?}"),
    };
    let mut json = format!(
        r#"{{"mode":"{mode}","panel":"{panel}","seed":"{}","mapSize":{},"tick":{},"paused":{},"speed":{},"tool":"{tool}","hover":{},"pin":{},"#,
        world.seed,
        world.map.w,
        world.tick,
        game.paused,
        game.speed,
        tile(game.hover),
        tile(game.pinned_node),
    );
    let legal = match (menu, game.hover) {
        (Some(_), _) => Err("menu"),
        (_, None) => Err("no tile"),
        (_, Some(n)) => match (&game.walk, game.tool) {
            (Some(w), Tool::Build(kind)) if !w.build_clear_here(world, kind, n) => {
                Err("step clear")
            }
            _ => placement::legal(world, game.tool, game.road_start, n),
        },
    };
    write!(json, r#""hoverLegal":{},"#, legal.is_ok()).unwrap();
    if let Err(reason) = legal {
        write!(json, r#""hoverReason":"{reason}","#).unwrap();
    }
    let (dist, _) = world.flag_dijkstra(world.hq_flag());
    let walk = game.walk.as_ref().filter(|_| menu.is_none());
    let grid = walk.map(|w| w.walk_grid(world)).unwrap_or_default();
    let target = |n, stand| {
        format!(
            r#"{{"tile":{},"stand":{}}}"#,
            tile(Some(n)),
            tile(Some(stand))
        )
    };
    let tiles = |nodes: &[NodeId]| {
        nodes
            .iter()
            .map(|&n| tile(Some(n)))
            .collect::<Vec<_>>()
            .join(",")
    };
    if let Some(f) = focus {
        write!(
            json,
            r#""focus":{{"near":{},"to":[{}]}},"#,
            tile(Some(f.near)),
            tiles(&f.to)
        )
        .unwrap();
    }
    let focus = focus.filter(|_| walk.is_some());
    let wanted = focus.map_or(&[][..], |f| &f.to[..]);
    // `,"roadLen":N,"linkTo":[c,r]` for a link to the focus targets, or nothing.
    let linked = |kind, n| match link(world, kind, n, wanted) {
        Some((len, to)) if !wanted.is_empty() => {
            format!(r#","roadLen":{len},"linkTo":{}"#, tile(Some(to)))
        }
        _ => String::new(),
    };
    let views = walk.map(|w| w.landmark_views(world, &game.regions, &grid));
    json.push_str(&marks.json(world, views.as_ref()));
    if let Some(w) = walk {
        write!(
            json,
            r#""walkGrid":[{}],"#,
            grid.chunks(world.map.w as usize)
                .map(|row| format!("{row:?}"))
                .collect::<Vec<_>>()
                .join(",")
        )
        .unwrap();
        if let Some(start) = game.road_start {
            let (targets, missing) = w.road_targets(world, &grid, start, &dist, wanted);
            if let Some(&(n, stand)) = targets.first() {
                write!(json, r#""roadTarget":{},"#, target(n, stand)).unwrap();
            }
            if let Some(&(n, stand)) = targets.get(1) {
                write!(json, r#""roadFallback":{},"#, target(n, stand)).unwrap();
            }
            let list: Vec<_> = targets.iter().map(|&(n, stand)| target(n, stand)).collect();
            write!(json, r#""roadTargets":[{}],"#, list.join(",")).unwrap();
            if !missing.is_empty() {
                let list: Vec<_> = missing
                    .iter()
                    .map(|&(n, why)| format!(r#"{{"tile":{},"reason":"{why}"}}"#, tile(Some(n))))
                    .collect();
                write!(json, r#""roadMissing":[{}],"#, list.join(",")).unwrap();
            }
        }
        if game.palette_open {
            json.push_str(r#""buildTargets":{"#);
            for (i, (rect, kind)) in game.palette().tiles.into_iter().enumerate() {
                if i > 0 {
                    json.push(',');
                }
                let p = rect.center();
                write!(json, r#""{kind:?}":{{"x":{},"y":{}}}"#, p.x, p.y).unwrap();
            }
            json.push_str("},");
        }
    }
    if let Tool::Build(kind) = game.tool {
        json.push_str(r#""sites":["#);
        if let Some(w) = walk {
            for (i, (n, stand)) in w
                .build_sites(world, &grid, &dist, kind, focus)
                .into_iter()
                .enumerate()
            {
                if i > 0 {
                    json.push(',');
                }
                if focus.is_none() && kind != sim::BuildingKind::DigSite {
                    json.push_str(&target(n, stand));
                    continue;
                }
                // A dig can have its flag on any side, even without a focus.
                let gate = world.building_gate(kind, n);
                let room = if kind == sim::BuildingKind::Farm {
                    format!(r#","room":{}"#, farm_room(world, n))
                } else {
                    String::new()
                };
                write!(
                    json,
                    r#"{{"tile":{},"stand":{},"gate":{}{}{room}}}"#,
                    tile(Some(n)),
                    tile(Some(stand)),
                    tile(gate),
                    linked(Some(kind), n)
                )
                .unwrap();
            }
        } else if menu.is_none() {
            let sites = placement::sites(world, kind, game.view.cam, &game.node_pos, |n| {
                let p = game.sp(n).round();
                (0.0..screen_width()).contains(&p.x)
                    && (0.0..screen_height()).contains(&p.y)
                    && !game.over_hud(p)
            });
            for (i, n) in sites.into_iter().enumerate() {
                if i > 0 {
                    json.push(',');
                }
                json.push_str(&tile(Some(n)));
            }
        }
        json.push_str("],");
    }
    if let (Tool::Flag, Some(w)) = (game.tool, walk) {
        json.push_str(r#""sites":["#);
        for (i, (n, stand, ends)) in w.flag_sites(world, &grid, focus).into_iter().enumerate() {
            if i > 0 {
                json.push(',');
            }
            write!(
                json,
                r#"{{"tile":{},"stand":{},"road":[{},{}]}}"#,
                tile(Some(n)),
                tile(Some(stand)),
                tile(Some(ends[0])),
                tile(Some(ends[1]))
            )
            .unwrap();
        }
        json.push_str("],");
        if let Some(f) = focus {
            json.push_str(r#""openSites":["#);
            for (i, (n, stand)) in w.open_flag_sites(world, &grid, f).into_iter().enumerate() {
                if i > 0 {
                    json.push(',');
                }
                write!(
                    json,
                    r#"{{"tile":{},"stand":{},"free":{}{}}}"#,
                    tile(Some(n)),
                    tile(Some(stand)),
                    free_neighbours(world, n),
                    linked(None, n)
                )
                .unwrap();
            }
            json.push_str("],");
        }
    }
    // Busiest first: where a split flag would help most.
    let mut busy: Vec<_> = world
        .flags
        .iter()
        .filter(|f| f.goods.len() >= BUSY_GOODS)
        .collect();
    busy.sort_by_key(|f| std::cmp::Reverse((f.goods.len() + f.waiting.len(), f.waiting.len())));
    json.push_str(r#""congestion":["#);
    for (i, f) in busy.into_iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        write!(
            json,
            r#"{{"tile":{},"goods":{},"waiting":{}}}"#,
            tile(Some(f.node)),
            f.goods.len(),
            f.waiting.len()
        )
        .unwrap();
    }
    json.push_str("],");
    if let Some(walk) = &game.walk {
        let (pos, heading, pitch) = walk.pose();
        let facing = walk.pick(world, Vec2::new(screen_width(), screen_height()) * 0.5);
        let here = walk.node(&world.map);
        // Regions and ruins by their index in `regions` and `ruins`; null for none.
        let index = |i: Option<usize>| i.map_or("null".into(), |i| i.to_string());
        let notice = walk
            .region_notice()
            .map(|id| region_index(&game.regions, id));
        let found = walk
            .found_notice()
            .and_then(|n| world.ruins.all().iter().position(|r| r.node == n));
        let looking = facing
            .and_then(|n| world.ruins.at(n))
            .and_then(|r| world.ruins.all().iter().position(|o| o.node == r.node));
        // A movement key held this frame: the walker is trying to move, whether or not it can.
        let walking = [KeyCode::W, KeyCode::A, KeyCode::S, KeyCode::D]
            .into_iter()
            .any(is_key_down);
        write!(json, r#""player":{{{},"x":{},"y":{},"heading":{heading},"pitch":{pitch},"tile":{},"facing":{},"region":{},"notice":{},"foundNotice":{},"facingRuin":{},"walking":{walking}}},"#,
            walk.portal_json(world), pos.x, pos.y, tile(Some(here)), tile(facing), region_index(&game.regions, game.regions.at(here)), index(notice), index(found), index(looking)).unwrap();
    } else {
        let view = &game.view;
        write!(
            json,
            r#""camera":{{"x":{},"y":{},"zoom":{}}},"#,
            view.cam.x, view.cam.y, view.zoom
        )
        .unwrap();
    }
    write!(
        json,
        r#""roads":{{"segments":{},"flags":{},"disconnected":{},"start":{}"#,
        world.roads.len(),
        world.flags.len(),
        dist.iter().filter(|&&d| d == UNREACHABLE).count(),
        tile(game.road_start)
    )
    .unwrap();
    if full_roads {
        // In world order, so `paths[i]` is road `i` of a save exported in the same frame.
        json.push_str(r#","paths":["#);
        for (i, road) in world.roads.iter().enumerate() {
            if i > 0 {
                json.push(',');
            }
            let [a, b] = road.ends.map(|f| tile(Some(world.flags[f as usize].node)));
            let path: Vec<_> = road.path.iter().map(|&n| tile(Some(n))).collect();
            write!(json, r#"{{"ends":[{a},{b}],"path":[{}]}}"#, path.join(",")).unwrap();
        }
        json.push(']');
    }
    json.push('}');
    for (name, stock) in [("stock", world.stored()), ("produced", world.produced)] {
        write!(json, r#", "{name}":{{"#).unwrap();
        for (i, (ware, amount)) in stock.items().enumerate() {
            if i > 0 {
                json.push(',');
            }
            write!(json, r#""{ware:?}":{amount}"#).unwrap();
        }
        json.push('}');
    }
    json.push_str(r#", "keepAll":["#);
    let kept = Ware::ALL
        .into_iter()
        .filter(|&w| !w.always_kept() && world.keeps_all(w));
    for (i, ware) in kept.enumerate() {
        if i > 0 {
            json.push(',');
        }
        write!(json, r#""{ware:?}""#).unwrap();
    }
    json.push(']');
    // Each ware's stock target, `null` while Keep all is on.
    json.push_str(r#", "stockTargets":{"#);
    for (i, ware) in Ware::ALL
        .into_iter()
        .filter(|w| !w.always_kept())
        .enumerate()
    {
        if i > 0 {
            json.push(',');
        }
        if world.keeps_all(ware) {
            write!(json, r#""{ware:?}":null"#).unwrap();
        } else {
            write!(json, r#""{ware:?}":{}"#, world.stock_target[ware]).unwrap();
        }
    }
    json.push('}');
    if game.stock_open && menu.is_none() {
        let rows: Vec<_> = game
            .stock_rows()
            .filter(|r| !r.ware.always_kept())
            .collect();
        // The Keep all toggles, then the target's - and + buttons where a click would change it.
        points(
            &mut json,
            "keepAllTargets",
            rows.iter().map(|r| (r.ware, r.keep.center())),
        );
        let live = |up: bool| {
            rows.iter()
                .filter(move |r| game.stock_step(r.ware, up, false).is_some())
        };
        points(
            &mut json,
            "stockDownTargets",
            live(false).map(|r| (r.ware, r.less.center())),
        );
        points(
            &mut json,
            "stockUpTargets",
            live(true).map(|r| (r.ware, r.more.center())),
        );
    }
    // The dig site panel's button that posts the next dig, while it shows.
    if let Some(post) = game
        .site_panel()
        .and_then(|p| p.post)
        .filter(|_| menu.is_none())
    {
        let p = post.center();
        write!(json, r#", "postDigTarget":{{"x":{},"y":{}}}"#, p.x, p.y).unwrap();
    }
    // The travel menu's destination rows, while it is open.
    if let Some(targets) = game.travel_targets_json().filter(|_| menu.is_none()) {
        write!(json, ", {targets}").unwrap();
    }
    if let Some(plan) = pod_plan {
        write!(json, r#", "podPlan":{plan}"#).unwrap();
    }
    json.push_str(r#", "buildings":["#);
    for (i, b) in world.buildings.iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        write!(
            json,
            r#"{{"kind":"{:?}","tile":{},"#,
            b.kind,
            tile(Some(b.node))
        )
        .unwrap();
        if b.dig.is_some() {
            let gate = world.flags[b.flag as usize].node;
            write!(json, r#""gate":{},"#, tile(Some(gate))).unwrap();
        }
        let linked = dist[b.flag as usize] != UNREACHABLE;
        if !linked {
            json.push_str(r#""connected":false,"#);
        }
        let (status, reason) = match b.state {
            BuildState::Construction { delivered, .. } => {
                write!(json, r#""progress":{:.3},"#, b.build_fraction()).unwrap();
                if delivered == b.cost() {
                    ("building", None)
                } else {
                    (
                        "planned",
                        Some(if linked { "materials" } else { "disconnected" }),
                    )
                }
            }
            BuildState::Active => {
                // Only producers that consume something: skip empty objects (HQ, wells, farms).
                let mut wares = b
                    .kind
                    .inputs()
                    .iter()
                    .flat_map(|slot| slot.wares)
                    .peekable();
                if wares.peek().is_some() {
                    json.push_str(r#""inputs":{"#);
                    for (i, &ware) in wares.enumerate() {
                        if i > 0 {
                            json.push(',');
                        }
                        write!(json, r#""{ware:?}":{}"#, b.stock[ware]).unwrap();
                    }
                    json.push_str("},");
                }
                if !b.output.is_empty() {
                    write!(json, r#""output":{},"#, b.output.len()).unwrap();
                }
                if let Some(r) = world.recruit_for(i as u32) {
                    write!(json, r#""recruitAt":{},"#, tile(Some(r.walker.pos))).unwrap();
                }
                activity(world, i as u32, b)
            }
        };
        if let Some(reason) = reason {
            write!(json, r#""reason":"{reason}","#).unwrap();
        }
        write!(json, r#""status":"{status}"}}"#).unwrap();
    }
    json.push_str("]}");
    json
}
