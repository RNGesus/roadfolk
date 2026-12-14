//! Compact, read-only browser observations. Only numbers, fixed labels and fieldless enum
//! names enter the JSON; never interpolate arbitrary strings (seed text, messages, saves, etc.).

use super::placement;
use crate::{menu::App, Tool};
use macroquad::prelude::{screen_height, screen_width, Vec2};
use sim::{BuildState, Building, Job, NodeId, Ware, WorkerState, World, OUTPUT_CAP, UNREACHABLE};
use std::fmt::Write;

fn activity(world: &World, b: &Building) -> (&'static str, Option<&'static str>) {
    match b.spec().job {
        Job::Warehouse | Job::WorksOffice => ("active", None),
        _ if !b.staffed => ("paused", Some("tools")),
        Job::Field { .. } if b.worker.is_some_and(|id| world.workers[id as usize].state != WorkerState::Inside) => ("working", None),
        _ if b.work_timer > 0 => ("working", None),
        _ if b.exhausted => ("paused", Some("exhausted")),
        _ if world.saturated(b.kind) => ("paused", Some("stock target")),
        _ if b.output.len() >= OUTPUT_CAP => ("paused", Some("output full")),
        _ if !b.inputs_ready() => ("paused", Some("inputs")),
        _ => ("idle", None),
    }
}

pub(super) fn snapshot(app: &App, walk_screen: Option<&[Vec2]>) -> String {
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
    let mode = if menu.is_some() { "menu" } else if game.walk.is_some() { "walk" } else { "map" };
    let panel = menu.unwrap_or(if game.palette_open { "palette" } else if game.stock_open { "stock" }
        else if game.office_open.is_some() { "office" } else { "none" });
    let tool = match game.tool {
        Tool::Inspect => "inspect".into(),
        Tool::Flag => "flag".into(),
        Tool::Road => "road".into(),
        Tool::Build(kind) => format!("{kind:?}"),
    };
    let mut json = format!(
        r#"{{"mode":"{mode}","panel":"{panel}","seed":"{}","tick":{},"paused":{},"speed":{},"tool":"{tool}","hover":{},"pin":{},"#,
        world.seed, world.tick, game.paused, game.speed, tile(game.hover), tile(game.pinned_node),
    );
    let legal = match (menu, game.hover) {
        (Some(_), _) => Err("menu"),
        (_, None) => Err("no tile"),
        (_, Some(n)) => match (&game.walk, game.tool) {
            (Some(w), Tool::Build(kind)) if !w.build_clear_here(world, kind, n) => Err("step clear"),
            _ => placement::legal(world, game.tool, game.road_start, n),
        },
    };
    write!(json, r#""hoverLegal":{},"#, legal.is_ok()).unwrap();
    if let Err(reason) = legal { write!(json, r#""hoverReason":"{reason}","#).unwrap(); }
    if let Tool::Build(kind) = game.tool {
        json.push_str(r#""sites":["#);
        let on_screen = |p: Vec2| (0.0..screen_width()).contains(&p.x) && (0.0..screen_height()).contains(&p.y);
        let sites = if menu.is_some() {
            Vec::new()
        } else if let (Some(walk), Some(screen)) = (&game.walk, walk_screen) {
            walk.nearby(world).into_iter().filter(|&n| {
                let p = screen[n as usize].round();
                on_screen(p) && world.can_place(kind, n) && walk.build_clear_here(world, kind, n)
                    && game.hover_at(p) == Some(n)
            }).take(8).collect()
        } else {
            placement::sites(world, kind, game.view.cam, &game.node_pos, |n| {
                let p = game.sp(n).round();
                on_screen(p) && !game.over_hud(p)
            })
        };
        for (i, n) in sites.into_iter().enumerate() {
            if i > 0 { json.push(','); }
            json.push_str(&tile(Some(n)));
        }
        json.push_str("],");
    }
    if let Some(walk) = &game.walk {
        let (pos, heading, pitch) = walk.pose();
        let facing = walk.pick(world, Vec2::new(screen_width(), screen_height()) * 0.5);
        write!(json, r#""player":{{"x":{},"y":{},"heading":{heading},"pitch":{pitch},"tile":{},"facing":{}}},"#,
            pos.x, pos.y, tile(Some(walk.node(&world.map))), tile(facing)).unwrap();
    } else {
        let view = &game.view;
        write!(json, r#""camera":{{"x":{},"y":{},"zoom":{}}},"#, view.cam.x, view.cam.y, view.zoom).unwrap();
    }
    let (dist, _) = world.flag_dijkstra(world.hq_flag());
    write!(json, r#""roads":{{"segments":{},"flags":{},"disconnected":{},"start":{}}}"#,
        world.roads.len(), world.flags.len(), dist.iter().filter(|&&d| d == UNREACHABLE).count(), tile(game.road_start)).unwrap();
    for (name, stock) in [("stock", world.stored()), ("produced", world.produced)] {
        write!(json, r#", "{name}":{{"#).unwrap();
        for (i, (ware, amount)) in stock.items().enumerate() {
            if i > 0 { json.push(','); }
            write!(json, r#""{ware:?}":{amount}"#).unwrap();
        }
        json.push('}');
    }
    json.push_str(r#", "keepAll":["#);
    let kept = Ware::ALL.into_iter().filter(|&w| !w.always_kept() && world.keeps_all(w));
    for (i, ware) in kept.enumerate() {
        if i > 0 { json.push(','); }
        write!(json, r#""{ware:?}""#).unwrap();
    }
    json.push(']');
    if game.stock_open && menu.is_none() {
        json.push_str(r#", "keepAllTargets":{"#);
        for (i, (ware, _, r)) in game.stock_rows().filter(|(w, ..)| !w.always_kept()).enumerate() {
            if i > 0 { json.push(','); }
            let p = r.center();
            write!(json, r#""{ware:?}":{{"x":{},"y":{}}}"#, p.x, p.y).unwrap();
        }
        json.push('}');
    }
    json.push_str(r#", "buildings":["#);
    for (i, b) in world.buildings.iter().enumerate() {
        if i > 0 { json.push(','); }
        write!(json, r#"{{"kind":"{:?}","tile":{},"#, b.kind, tile(Some(b.node))).unwrap();
        let linked = dist[b.flag as usize] != UNREACHABLE;
        if !linked { json.push_str(r#""connected":false,"#); }
        let (status, reason) = match b.state {
            BuildState::Construction { delivered, .. } => {
                write!(json, r#""progress":{:.3},"#, b.build_fraction()).unwrap();
                if delivered == b.kind.cost() { ("building", None) }
                else { ("planned", Some(if linked { "materials" } else { "disconnected" })) }
            }
            BuildState::Active => {
                // Only producers that consume something: skip empty objects (HQ, wells, farms).
                let mut wares = b.kind.inputs().iter().flat_map(|slot| slot.wares).peekable();
                if wares.peek().is_some() {
                    json.push_str(r#""inputs":{"#);
                    for (i, &ware) in wares.enumerate() {
                        if i > 0 { json.push(','); }
                        write!(json, r#""{ware:?}":{}"#, b.stock[ware]).unwrap();
                    }
                    json.push_str("},");
                }
                if !b.output.is_empty() { write!(json, r#""output":{},"#, b.output.len()).unwrap(); }
                activity(world, b)
            }
        };
        if let Some(reason) = reason { write!(json, r#""reason":"{reason}","#).unwrap(); }
        write!(json, r#""status":"{status}"}}"#).unwrap();
    }
    json.push_str("]}");
    json
}
