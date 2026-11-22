<img src="assets/icon.svg" width="64" height="64" alt="">

# Roadfolk — road-economy POC (Rust)

A tiny Settlers-like proof of concept: flags, roads, one carrier per road, goods routed over the
flag graph, construction sites requesting materials, and a woodcutter → sawmill / quarry / forester economy.

```
cargo run --release -p roadfolk               # play (seed 42)
cargo run --release -p roadfolk -- --demo     # start with an auto-built economy
cargo run --release -p roadfolk -- --seed 7
cargo test -p sim                             # headless economy + determinism tests
cargo run --release -p sim --example headless # 20 in-game minutes without graphics
```

## Controls
| Input | Action |
|---|---|
| `1` / `2` | Flag tool / road tool |
| `3`–`6` | Woodcutter, Forester, Quarry, Sawmill |
| Left click | Use tool (after placing a building, you're dropped into road mode from its flag) |
| Right click / `Esc` | Cancel |
| Right-drag, `WASD`/arrows, wheel | Scroll / zoom |
| `Space`, `+` / `-` | Pause, game speed |

Tip: put flags on long roads (tool `1`): each split adds a carrier and increases throughput.

## Layout
```
crates/sim    pure simulation, zero dependencies, deterministic (fixed 20 Hz tick, integer math, seeded RNG)
  map.rs        6-neighbour node lattice, terrain generation
  world.rs      flags, roads, carriers, goods, buildings, workers, dispatcher, Command API, checksum
  scenario.rs   auto-placement helpers (demo economy; a starting point for an AI player)
crates/game   macroquad renderer + input; turns clicks into sim::Command
```
The renderer only reads `World` and sends `Command`s, so the sim can be driven headless
(tests, balancing bots, servers) and later moved behind lockstep networking.

## Not in the POC yet
Demolition, territory/borders, soldiers, worker walk-in from HQ, building sizes, more production chains,
data-driven building definitions (TOML), save/load, AI opponent, sprites/art.
