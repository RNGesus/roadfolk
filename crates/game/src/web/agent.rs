//! Compact, read-only browser observations. Only numbers, fixed labels and fieldless enum
//! names enter the JSON; never interpolate arbitrary strings (seed text, messages, saves, etc.).

use crate::{menu::App, Tool};
use sim::{BuildState, Building, Job, NodeId, WorkerState, World, OUTPUT_CAP, UNREACHABLE};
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

pub(super) fn snapshot(app: &App) -> String {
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
    if let Some(walk) = &game.walk {
        let (pos, heading, pitch) = walk.pose();
        write!(json, r#""player":{{"x":{},"y":{},"heading":{heading},"pitch":{pitch}}},"#, pos.x, pos.y).unwrap();
    } else {
        let view = &game.view;
        write!(json, r#""camera":{{"x":{},"y":{},"zoom":{}}},"#, view.cam.x, view.cam.y, view.zoom).unwrap();
    }
    let (dist, _) = world.flag_dijkstra(world.hq_flag());
    write!(json, r#""roads":{{"segments":{},"flags":{},"disconnected":{},"start":{}}},"stock":{{"#,
        world.roads.len(), world.flags.len(), dist.iter().filter(|&&d| d == UNREACHABLE).count(), tile(game.road_start)).unwrap();
    for (i, (ware, amount)) in world.stored().items().enumerate() {
        if i > 0 { json.push(','); }
        write!(json, r#""{ware:?}":{amount}"#).unwrap();
    }
    json.push_str(r#"},"buildings":["#);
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
            BuildState::Active => activity(world, b),
        };
        if let Some(reason) = reason { write!(json, r#""reason":"{reason}","#).unwrap(); }
        write!(json, r#""status":"{status}"}}"#).unwrap();
    }
    json.push_str("]}");
    json
}
