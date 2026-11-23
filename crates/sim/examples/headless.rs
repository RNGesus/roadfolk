//! Runs the economy without any graphics: `cargo run -p sim --release --example headless [seed] [minutes]`
//! (the game binary does the same with `roadfolk --headless`).

use sim::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let seed = args.next().and_then(|s| s.parse().ok()).unwrap_or(42);
    let minutes = args.next().and_then(|s| s.parse().ok()).unwrap_or(20);
    let mut world = World::new(seed);
    let built = scenario::build_demo_economy(&mut world);
    println!("seed {seed}: demo economy with {} buildings, {} roads", built.len(), world.roads.len());
    report::run(&mut world, minutes, &mut std::io::stdout().lock()).unwrap();
}
