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
/// then the simulation speed and the final checksum.
pub fn run(world: &mut World, minutes: u32, out: &mut impl Write) -> io::Result<()> {
    write!(out, "{:>5}", "time")?;
    for w in SHOWN {
        write!(out, " {:>8}", w.name())?;
    }
    writeln!(out, " {:>8} {:>6}", "carriers", "goods")?;
    let start = Instant::now();
    for minute in 1..=minutes {
        for _ in 0..TICKS_PER_SECOND * 60 {
            world.tick();
        }
        write!(out, "{:>4}m", minute)?;
        for w in SHOWN {
            write!(out, " {:>8}", world.produced[w])?;
        }
        writeln!(out, " {:>8} {:>6}", world.carriers.len(), world.goods.len())?;
    }
    let ticks = minutes as f64 * 60.0 * TICKS_PER_SECOND as f64;
    let el = start.elapsed().as_secs_f64().max(1e-9);
    writeln!(out, "simulated {ticks} ticks in {el:.3}s ({:.0} ticks/s), checksum {:016x}", ticks / el, world.checksum())
}
