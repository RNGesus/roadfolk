//! Helpers for loading worlds exported from a live game into a headless test. Use from any test in
//! this directory with `mod support;`.
//!
//! [`load_world`] reads a file written by `tools/export-save.mjs` (a `.rfworld`: exactly what
//! [`World::to_bytes`] writes) or a game save slot (`RFSAVE1`, slot metadata, a zero byte, then the
//! same world bytes; see `crates/game/src/saves.rs`). Either way the world continues exactly as
//! the live one would have, tick for tick. [`report`] prints what a stuck economy needs: every
//! flag's goods and queue, and every consumer's input buffers.
#![allow(dead_code)] // Each test file uses its own subset.

use std::fmt::Write;
use std::path::Path;

use sim::*;

/// The header of a game save slot, in front of the world bytes.
const SLOT_MAGIC: &[u8] = b"RFSAVE1\n";

/// The world in `bytes`: a `.rfworld` export or a game save slot.
pub fn world_from_bytes(bytes: &[u8]) -> Result<World, String> {
    let world = match bytes.strip_prefix(SLOT_MAGIC) {
        Some(rest) => {
            let end = rest
                .iter()
                .position(|&b| b == 0)
                .ok_or("save slot without a world")?;
            &rest[end + 1..]
        }
        None => bytes,
    };
    World::from_bytes(world).map_err(|e| e.to_string())
}

/// The world saved at `path`; panics with the path and the reason if it can't be loaded.
pub fn load_world(path: impl AsRef<Path>) -> World {
    let path = path.as_ref();
    let bytes =
        std::fs::read(path).unwrap_or_else(|e| panic!("can't read {}: {e}", path.display()));
    world_from_bytes(&bytes).unwrap_or_else(|e| panic!("can't load {}: {e}", path.display()))
}

fn tile(world: &World, node: NodeId) -> String {
    let (x, y) = world.map.xy(node);
    format!("[{x},{y}]")
}

/// One line of counts, e.g. `tick 2400, seed 7: 4 buildings, 3 roads, 4 flags, 12 goods`.
pub fn summary(world: &World) -> String {
    format!(
        "tick {}, seed {}: {} buildings, {} roads, {} flags, {} goods, {} carriers",
        world.tick,
        world.seed,
        world.buildings.len(),
        world.roads.len(),
        world.flags.len(),
        world.goods.len(),
        world.carriers.len(),
    )
}

/// Every flag: tile, its building, goods lying there (ware → destination building), carriers
/// queued for a free slot, and its roads (indices into `world.roads`).
pub fn flags_report(world: &World) -> String {
    let mut out = String::new();
    for (i, f) in world.flags.iter().enumerate() {
        // Same ware and destination grouped, in order of first appearance: `Water→Bakery #8 [34,33] ×3`.
        let mut goods: Vec<(String, usize)> = Vec::new();
        for id in &f.goods {
            let g = &world.goods[id];
            let dest = g.dest.map_or("none".into(), |d| {
                let b = &world.buildings[d as usize];
                format!("{} #{d} {}", b.kind.name(), tile(world, b.node))
            });
            let key = format!("{}→{dest}", g.ware.name());
            match goods.iter_mut().find(|(k, _)| *k == key) {
                Some((_, n)) => *n += 1,
                None => goods.push((key, 1)),
            }
        }
        let goods: Vec<String> = goods
            .into_iter()
            .map(|(k, n)| if n > 1 { format!("{k} ×{n}") } else { k })
            .collect();
        let building = f.building.map_or(String::new(), |b| {
            format!(" of {} #{b}", world.buildings[b as usize].kind.name())
        });
        let hq = if world.connected_to_hq(i as u32) {
            ""
        } else {
            " DISCONNECTED"
        };
        writeln!(
            out,
            "flag {i} {}{building}{hq}: {}/{FLAG_CAPACITY} goods [{}], waiting carriers {:?}, roads {:?}",
            tile(world, f.node),
            f.goods.len(),
            goods.join(", "),
            f.waiting,
            f.roads,
        )
        .unwrap();
    }
    out
}

/// Every active building that takes inputs: on-hand stock and deliveries on the way per input
/// ware, finished output awaiting pickup, staffing and HQ link.
pub fn consumers_report(world: &World) -> String {
    let mut out = String::new();
    for (i, b) in world.buildings.iter().enumerate() {
        let wares: Vec<Ware> = b
            .kind
            .inputs()
            .iter()
            .flat_map(|slot| slot.wares.iter().copied())
            .collect();
        if !b.is_active() || wares.is_empty() {
            continue;
        }
        let inputs: Vec<String> = wares
            .iter()
            .map(|&w| format!("{} {} (+{} coming)", w.name(), b.stock[w], b.incoming[w]))
            .collect();
        writeln!(
            out,
            "{} #{i} {}: {}; output {}, cycles {}, staffed {}, connected {}",
            b.kind.name(),
            tile(world, b.node),
            inputs.join(", "),
            b.output.len(),
            b.cycles,
            b.staffed,
            world.connected_to_hq(b.flag),
        )
        .unwrap();
    }
    out
}

/// [`summary`], [`flags_report`] and [`consumers_report`] under one heading.
pub fn report(world: &World, heading: &str) -> String {
    format!(
        "== {heading}: {}\n-- flags\n{}-- consumers\n{}",
        summary(world),
        flags_report(world),
        consumers_report(world)
    )
}
