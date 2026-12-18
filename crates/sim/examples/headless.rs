//! Runs the economy without any graphics:
//! `cargo run -p sim --release --example headless [seed] [minutes] [scenario]`
//! (the game binary does the same with `roadfolk --headless [--demo NAME]`).

use sim::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let seed = args.next().and_then(|s| s.parse().ok()).unwrap_or(42);
    let minutes = args.next().and_then(|s| s.parse().ok()).unwrap_or(20);
    let sc = match args.next() {
        Some(name) => scenario::Scenario::parse(&name).unwrap_or_else(|| {
            eprintln!("unknown scenario {name:?} (expected: economy, disconnected, long-road, bottleneck, shortage)");
            std::process::exit(2);
        }),
        None => scenario::Scenario::Economy,
    };
    let mut world = World::new(seed);
    let built = scenario::build_scenario(&mut world, sc);
    println!(
        "seed {seed}: {} with {} buildings, {} roads",
        sc.title(),
        built.len(),
        world.roads.len()
    );
    report::run(&mut world, minutes, &mut std::io::stdout().lock()).unwrap();
}
