//! Plain-text economy report: runs a world for some minutes and prints what it made.
//! Shared by `roadfolk --headless` and the `headless` example.

use std::io::{self, Write};
use std::time::Instant;

use crate::*;

/// The wares shown in the per-minute table.
pub const SHOWN: [Ware; 11] = [
    Ware::Log,
    Ware::Plank,
    Ware::Stone,
    Ware::Fish,
    Ware::Meat,
    Ware::Grain,
    Ware::Bread,
    Ware::Coal,
    Ware::IronOre,
    Ware::Iron,
    Ware::Tools,
];

/// Tick `world` for `minutes` in-game minutes, printing the wares made so far after each minute,
/// then a transport performance summary, simulation speed, and the final checksum.
pub fn run(world: &mut World, minutes: u32, out: &mut impl Write) -> io::Result<()> {
    write!(out, "{:>5}", "time")?;
    for w in SHOWN {
        write!(out, " {:>8}", w.name())?;
    }
    writeln!(out, " {:>8} {:>6}", "carriers", "goods")?;
    let mut metrics = TransportMetrics::new(world);
    let start = Instant::now();
    for minute in 1..=minutes {
        for _ in 0..TICKS_PER_SECOND * 60 {
            world.tick();
            metrics.observe(world);
        }
        write!(out, "{:>4}m", minute)?;
        for w in SHOWN {
            write!(out, " {:>8}", world.produced[w])?;
        }
        writeln!(out, " {:>8} {:>6}", world.carriers.len(), world.goods.len())?;
    }
    let ticks = minutes as f64 * 60.0 * TICKS_PER_SECOND as f64;
    let el = start.elapsed().as_secs_f64().max(1e-9);
    let s = metrics.summary(world);
    writeln!(
        out,
        "transport: {} delivered ({} in flight) | transit avg {:.1}s p50 {:.1}s p95 {:.1}s max {:.1}s ({:.2}x free-flow) | flag dwell avg {:.1}s p95 {:.1}s max {:.1}s | blocked {:.1}s",
        s.completed_deliveries,
        s.in_flight_goods,
        s.avg_transit_secs,
        s.p50_transit_secs,
        s.p95_transit_secs,
        s.max_transit_secs,
        s.avg_delay_ratio,
        s.avg_flag_dwell_secs,
        s.p95_flag_dwell_secs,
        s.max_flag_dwell_secs,
        s.blocked_carrier_secs,
    )?;
    let worst_flag = s.worst_flag.map_or_else(
        || "none".to_owned(),
        |(f, dwell, occ)| {
            let (x, y) = world.map.xy(world.flags[f as usize].node);
            format!("#{f}@({x},{y}) {dwell:.1}s max ({occ}/{FLAG_CAPACITY})")
        },
    );
    let worst_road = s.worst_road.map_or_else(
        || "none".to_owned(),
        |(r, load, steps)| format!("#{r} load {load} ({steps} steps)"),
    );
    writeln!(
        out,
        "bottlenecks: worst flag {worst_flag} | worst road {worst_road} | sites: {} disconnected, {} stock-starved, {} delayed",
        s.disconnected_sites, s.stock_starved_sites, s.delayed_sites
    )?;
    writeln!(
        out,
        "simulated {ticks} ticks in {el:.3}s ({:.0} ticks/s), checksum {:016x}",
        ticks / el,
        world.checksum()
    )
}
