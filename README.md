<img src="assets/icon.svg" width="64" height="64" alt="">

# Roadfolk — road-economy POC (Rust)

A small Settlers-like proof of concept: flags, roads, one carrier per road (plus a donkey when it gets busy),
goods routed over the flag graph to the nearest consumer or warehouse, construction sites requesting materials,
and 24 data-driven building kinds covering the wood/stone, food, mining and metal chains.

```
cargo run --release -p roadfolk               # play (seed 42)
cargo run --release -p roadfolk -- --demo     # start with an auto-built economy
cargo run --release -p roadfolk -- --seed 7
cargo run --release -p roadfolk -- --ui-scale 2   # override display scale (or ROADFOLK_UI_SCALE=2)
cargo run --release -p roadfolk -- --headless [--seed 7] [--minutes 60]   # no window: demo economy report
cargo run --release -p roadfolk -- --demo --voxels   # voxel art prototype (toggle in game with V)
cargo run --release -p roadfolk -- --voxel-sheet sheet.png   # every voxel model on one image, no window
cargo test --workspace                        # headless economy + determinism tests
```

Screenshots for checking the renderer:
`roadfolk --demo --warmup 12000 --screenshot shot.png [--size 1600x1000] [--palette] [--stock] [--zoom 2]`.
They render on a virtual display through `xvfb-run` (Arch: `pacman -S xorg-server-xvfb`), so no window
appears and nothing grabs the mouse; without Xvfb, or with `--visible`, a normal window opens briefly.

## Controls
| Input | Action |
|---|---|
| `1` / `2` | Flag tool / road tool |
| `B` | Build menu (hover a tile for cost, size and inputs/outputs) |
| `I` | Stock panel: wares in store and made so far |
| Left click | Use tool (after placing a building, you're dropped into road mode from its flag); inspect otherwise |
| Right click / `Esc` | Cancel / close the menu |
| Right-drag, `WASD`/arrows, wheel | Scroll / zoom |
| `Space`, `+` / `-` | Pause, game speed |
| `Ctrl` + `+` / `-` / `0` | Display scale up / down / reset |
| `V` | Voxel art on / off (prototype) |

Display scale is detected from the desktop (`GDK_SCALE` / `QT_SCALE_FACTOR`, needed under XWayland with
zero-scaling where the window gets raw pixels) and scales both the map and the HUD; the HUD shrinks if the
window is too narrow for the top bar.

Tip: put flags on long roads (tool `1`): each split adds a carrier and increases throughput.

## Economy
Every building kind is one row in the table in `crates/sim/src/economy.rs` (size, category, cost, and a job:
warehouse, field worker, workshop or mine).
- **Sizes.** Small and medium buildings take one node (medium needs its neighbours free of trees and rocks),
  large ones (farm, pig farm, donkey breeder) also cover the W, E, NW and NE nodes, mines need mountain.
  While placing, each free node shows the largest size that fits.
- **Chains.** Wood → sawmill; quarry; fisher, hunter (chases deer), farm (sows and reaps fields) → mill →
  bakery (+ water from a well); pig farm → slaughterhouse; brewery; coal, iron, gold and granite mines →
  iron smelter → toolmaker, armory (swords and shields), mint.
- **Build menu tooltips** show the build cost, what one cycle uses and makes, and the time per ware relative
  to a sawmill plank (1x), rounded to 0.5x / 1x / 1.5x / 2x / 3x / 4x… (`BuildingKind::cycle_ticks`; field
  workers include their walk and rest).
- **Farms.** The farmer harvests a ripe field if there is one, otherwise sows a free grass spot within 4 steps
  (not next to a building or flag); fields ripen in 50 s and each grain takes two trips. Output grows with
  free spots up to about 5 (≈4 grain/min) and is limited by the farmer's walking after that.
- **Tools.** Most trades need a tool: a finished building stays empty until a carrier brings one, so the
  smelter → toolmaker chain matters once the 16 starting tools run out.
- **Mines** eat one food (fish, meat or bread) per cycle and dig the deposit within two nodes until it runs out.
- **Warehouses.** The headquarters and storehouses hand out wares nearest-first and take in whatever no one
  needs. Producers pause once the warehouses hold their stock target (16 by default; wood, planks and stone
  are unlimited).
- **Donkeys.** Roads remember how much has been waiting at their flags; past a threshold a donkey from the
  donkey breeder (via a warehouse) joins the carrier as a second porter.
- **Map.** Each start has a flat core, a mountain with all four ores at distance 12 and a lake at distance 10.

## Layout
```
crates/sim    pure simulation, zero dependencies, deterministic (fixed 20 Hz tick, integer math, seeded RNG)
  map.rs        6-neighbour node lattice, terrain, deposits (fish, ores), fields
  economy.rs    wares, building kinds and their data table (size, cost, job, inputs/outputs)
  report.rs     plain-text production report (headless mode)
  world.rs      flags, roads, carriers, donkeys, goods, buildings, workers, animals, dispatcher,
                Command API, checksum
  scenario.rs   auto-placement helpers (demo economy; a starting point for an AI player)
crates/vox    scripted voxel art, zero dependencies
  lib.rs        shared palette (materials as short colour ramps), Model grid
  kit.rs        parts: walls, half-timbering, gable/cone roofs, towers, doors, windows, logs, saw blade...
  catalog.rs    the models, each a few lines of kit calls
  bake.rs       CPU ray caster to isometric sprites: face light, corner AO, self-shadow, outlines
crates/game   macroquad renderer + input; turns clicks into sim::Command
  main.rs       input, map drawing, procedural sprites (trees, people, deer, donkeys, fields, wares)
  hud.rs        top bar, build menu, stock panel, inspector text
  art.rs        painted building sprites: placement, sheared shadows, construction reveal, mill sails
  voxart.rs     bakes the voxel models at start-up (~30 ms), picks person facing/walk frame, contact sheet
  gfx.rs        terrain mesh, render targets, shadow layer, bloom + colour grading
  shaders.rs    GLSL: procedural terrain/water, shadow blur, bloom, final grade
assets/buildings  building art: manifest (buildings.toml), chosen variants (picks.toml), game sprites
tools/sprites     local sprite generation, background removal, variant picker
```
The renderer only reads `World` and sends `Command`s, so the sim can be driven headless
(tests, balancing bots, servers) and later moved behind lockstep networking.

## Building art
Building sprites are generated locally with FLUX.2 klein 4B (run through Unsloth Studio's Python) from
`assets/buildings/buildings.toml`, which lists every building role of the classic road-economy games with
a shared style prompt and reference image. Nothing leaves the machine.
```
PY=~/.unsloth/studio/unsloth_studio/bin/python
$PY -I tools/sprites/gen_buildings.py mill -n 6          # candidates -> assets/buildings/gen/ (git-ignored)
$PY -I tools/sprites/gen_buildings.py --recut            # redo background removal
python3 tools/sprites/sails.py                           # mill previews with the sails the game draws
python3 tools/sprites/picker.py page                     # clickable picker -> gen/picker.html
python3 tools/sprites/picker.py apply 'keep: mill_3  redo: bakery'   # export picks to assets/buildings/sprites
```
The game embeds the sprites of all 24 building kinds the sim has (the toolmaker uses the metalworks art).
Mills get no painted sails (the model draws them wrong): the tower sprite has a hub (`hubs` in the manifest)
where the game draws the sails, turning while the mill works; `sails.py` holds the same geometry.

## Voxel art (prototype)
An alternative style built entirely in code, no textures: models are voxel grids assembled from a small
kit of parts (`crates/vox`), coloured from one shared palette and baked once at start-up into sprites with
the same light, voxel size and outline for everything, which keeps buildings, trees and people cohesive.
So far: woodcutter, sawmill, headquarters, three broadleaf trees, two pines and a carrier with four facings
and a four-frame walk cycle (the shirt is a separate layer, tinted per trade). Other buildings keep the
painted art. Scale: a small building is 16 × 16 voxels, a person 8 voxels tall, 2.75 baked px per world px.

## Not in the POC yet
Demolition, territory/borders, military buildings and soldiers (swords and shields are made but not used yet),
harbours and ships, worker walk-in from HQ, building priorities and stock-target controls in the UI,
save/load, AI opponent, painted sprites for trees, rocks and people.
