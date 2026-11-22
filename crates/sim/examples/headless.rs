//! Runs the economy without any graphics: `cargo run -p sim --release --example headless [seed]`
use std::time::Instant;

use sim::*;

fn main() {
    let seed = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(42);
    let mut world = World::new(seed);
    let built = scenario::build_demo_economy(&mut world);
    println!("seed {seed}: demo economy with {} buildings, {} roads", built.len(), world.roads.len());
    println!("{:>6} {:>6} {:>7} {:>7} {:>8} {:>6}", "time", "logs", "planks", "stones", "carriers", "goods");
    let start = Instant::now();
    let minutes = 20;
    for minute in 1..=minutes {
        for _ in 0..TICKS_PER_SECOND * 60 {
            world.tick();
        }
        let [l, p, s] = world.produced;
        println!("{:>4}m {l:>6} {p:>7} {s:>7} {:>8} {:>6}", minute, world.carriers.len(), world.goods.len());
    }
    let ticks = minutes as f64 * 60.0 * TICKS_PER_SECOND as f64;
    let el = start.elapsed().as_secs_f64();
    println!("simulated {ticks} ticks in {el:.3}s ({:.0} ticks/s), checksum {:016x}", ticks / el, world.checksum());
}
