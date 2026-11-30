<img src="assets/icon.svg" width="64" height="64" alt="">

# Roadfolk — road-economy POC (Rust)

A small Settlers-like proof of concept: flags, roads, one carrier per road (plus a donkey when it gets busy),
goods routed over the flag graph to the nearest consumer or warehouse, construction sites requesting materials,
and 24 data-driven building kinds covering the wood/stone, food, mining and metal chains.

```
cargo run --release -p roadfolk               # start menu: continue, new game, load, options
cargo run --release -p roadfolk -- --demo     # skip the menu: a prepared game with an auto-built economy
cargo run --release -p roadfolk -- --seed 7   # skip the menu: a new game on map 7 (any text works: --seed meadow)
cargo run --release -p roadfolk -- --continue # skip the menu: load the most recent save
cargo run --release -p roadfolk -- --ui-scale 2   # override display scale (or ROADFOLK_UI_SCALE=2)
cargo run --release -p roadfolk -- --headless [--seed 7] [--minutes 60]   # no window: demo economy report
cargo run --release -p roadfolk -- --lineup [--kinds Mill,Well] [--zoom 6]   # each building's live model beside its illustration
cargo run --release -p roadfolk -- --lineup --nature   # the trees, stone heaps and grain fields beside their illustrations
cargo test --workspace                        # headless economy + determinism tests
```

### Playing in the browser (live build)

The game also builds for the browser (WebAssembly, WebGL 2), where it renders on your own machine's GPU.
`tools/web-dev.py` builds it, serves it and rebuilds on every change under `crates/`, `web/` and the sprites;
open pages reload themselves after each successful build, and a failed build shows the compiler error on
the page while the last good build keeps running.
```
rustup target add wasm32-unknown-unknown      # once
python3 -I tools/web-dev.py                   # serves on every interface, prints Local and Network URLs
python3 -I tools/web-dev.py --host 127.0.0.1 --port 8081   # this machine only, another port
python3 -I tools/web-dev.py --once            # build target/web once (static files, serve anywhere)
```
Like `vite --host`, it lists the network addresses, including the Tailscale name, so on the same tailnet
you can open e.g. `http://t3code:8080/?demo`. The URL query takes the command-line flags:
`?demo&seed=7&zoom=2.8`. In T3 Code, import the **Play in browser (live)** action from
`t3.json`. `?demo` (and `?seed=…`) skip the start menu; a plain URL opens it. Saves and options live in
the browser's local storage, per site address. The live models bake a few a frame after the start, the
illustrations standing in until each is done.

### Playing on a headless Debian host

The native game needs a graphical session and OpenGL. On a host without a desktop, the remote launcher
starts a private virtual display with Mesa software rendering and serves a noVNC viewer over SSH.
Install the following packages on the host once, alongside a Rust toolchain with Cargo:

```sh
sudo apt-get install --no-install-recommends tigervnc-standalone-server novnc websockify \
  xauth xfonts-base libgl1-mesa-dri libglx-mesa0 libx11-6 libxi6
```

From the checkout on the host, run `./tools/play-remote.sh` for a fresh game, or
`./tools/play-remote.sh --demo` for a built economy. Use `ROADFOLK_REMOTE_SIZE=1280x800`
to override the default 1024×640 desktop size. Remote play caps rendering at 30 FPS by default.

In T3 Code, the **Play over VNC** action in `t3.json` (import it in Settings → Projects → Actions) runs the
launcher with `ROADFOLK_REMOTE_PORT=6080`, so the viewer listens on that localhost port instead of a private
socket. Any user who can log in to the host can reach a localhost port, and the viewer has no password, so
use the port mode only on a host you don't share.

Keep the launcher running. On your computer, run the SSH tunnel command it prints, using the same SSH
destination you normally use for this host. Then open the printed `127.0.0.1` URL in your browser.
Press Ctrl+C in the launcher terminal to end the game session.

Screenshots for checking the renderer:
`roadfolk --demo --warmup 12000 --screenshot shot.png [--size 1600x1000] [--palette] [--stock] [--zoom 2]`;
add `--menu PAGE` (main, new, load, save or options) to capture a menu page, `--walk` to capture
the first-person view, and `--screenshot-frame N` to wait N frames (10 by default) so smoke and
other real-time effects have built up.
They render on a virtual display through `xvfb-run` (Debian: `apt install xvfb xauth`, Arch: `pacman -S xorg-server-xvfb`), so no window
appears and nothing grabs the mouse; without Xvfb, or with `--visible`, a normal window opens briefly.

### Walking and building in first person

Press **F** or click **F Walk** to step into the settlement. Use **WASD** to walk, **Shift** to run,
and the **arrow keys** or a **right-drag** to look. The cursor stays free for the toolbar and the ground.
Open **B Build**, choose a building and point to a nearby site. Green outlines mark a legal footprint.
Click to place the site, then point at an existing flag to preview the road and click to connect it.
Use **1** for a standalone flag, **2** to start a road at a flag, and **F Map** to return to the overhead view.

[Watch the settlement walk and Woodcutter construction demo (32-second MP4)](docs/concepts/first-person-settlement-walk.mp4).

The game has one look: the illustrated scenery, drawn from live 3D models, with pixel settlers and animals. The 3D headquarters is the irregular-spired castle. Select the tower house with `--hq tower` or `?hq=tower`. In first person, oaks, firs,
stone heaps, grain fields and pixel-style animals have geometry you can walk around. Grain grows through five stages, from green shoots in furrowed soil to golden ears. Trees grow, quarrying lowers
the outcrops, and staffed pig farms and donkey breeders populate their pens.

To start at ground level in a working settlement, run
`cargo run --release -p roadfolk -- --walk --demo --seed 7 --warmup 12000`.
The browser accepts `?walk&demo&seed=7&warmup=12000`.

#### Automated walk test

Run `./tools/test-walk.sh` on Linux with Xvfb, xauth and Mesa. It starts a fresh, fixed-seed game,
moves the camera, checks the view is not mirrored against the map, selects a well through the
build palette, picks a site in perspective (at and off the screen's centre), connects the new flag
to headquarters and verifies the simulation completes construction.
The command returns a failing exit code on an assertion and writes five PNGs under
`target/walk-test/`: `settlement-placement.png`, `settlement-route.png`, `settlement-construction.png`,
`settlement-wildlife.png` and `settlement.png`.
Pass a directory as the first argument to collect the screenshots elsewhere. The run disables game saves.

To check every side of the buildings as the walk draws them, run
`cargo run -p roadfolk -- --walk-lineup target/walk-lineup [--kinds Mill,Bakery]`. It writes one
PNG per building with four views round it (native only). Add `--nature` for a grove of the trees
and stone heaps instead (`nature.png`: from the eye, from above as the map, and close up). To
step into the walk somewhere else than home, add `--look-at forest` (the thickest woods with stones
in them) or `--look-at X,Y` to `--walk`.

## Controls
| Input | Action |
|---|---|
| `1` / `2` | Flag tool / road tool |
| `B` | Build menu (hover a tile for cost, size and inputs/outputs) |
| `I` | Stock panel: wares in store and made so far |
| Left click | Use tool (after placing a building, you're dropped into road mode from its flag); inspect otherwise |
| Right click / `Esc` | Cancel / close the menu |
| `F` | Switch between the overhead map and first person |
| Right-drag, `WASD`/arrows, wheel | Scroll / zoom on the map |
| `Space`, `+` / `-` | Pause, game speed |
| `Ctrl` + `+` / `-` / `0` | Display scale up / down / reset |

Display scale is detected from the desktop (`GDK_SCALE` / `QT_SCALE_FACTOR`, needed under XWayland with
zero-scaling where the window gets raw pixels) and scales both the map and the HUD; the HUD shrinks if the
window is too narrow for the top bar.

Tip: put flags on long roads (tool `1`): each split adds a carrier and increases throughput.

## Menu, saves and seeds
The start menu (and `Esc` or the **Menu** button in game, which pauses) has **Continue** (the most recent
save), **New game**, **Load game**, **Save game** (in game) and **Options**.

- **New game** picks **Standard map** (seed 42) or **Random map**, which rolls a fresh seed each time,
  with a live preview of the map it makes (water, forest, mountains, snow, and what is near the start).
  Type any number or word to change the seed (words are hashed, so `meadow` is always the same map).
  **Copy** or `Ctrl+C` puts it on the clipboard, `Ctrl+V` pastes one, and **New seed** rolls another.
- **Saves**: eight slots plus an autosave (every 2 minutes by default, set in Options, and when you load
  another game or quit). The load and save lists show name, seed, time played, buildings and a preview.
  Delete asks twice. A save from an incompatible game version is listed but not loaded.
- **Options**: display scale and autosave interval, remembered between runs.
- Saves go to `ROADFOLK_SAVE_DIR` if set, else `~/.local/share/roadfolk` (Linux, `$XDG_DATA_HOME`),
  `~/Library/Application Support/Roadfolk` (macOS) or `%APPDATA%\Roadfolk` (Windows). The world format is
  in `crates/sim/src/save.rs`: versioned, checksummed, about 30 KB, and a loaded game plays on exactly
  as the saved one would have (tested in `crates/sim/tests/save.rs`).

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
  save.rs       world to bytes and back: versioned, checksummed, validated on load
crates/vox    scripted 3D art, zero dependencies (the earlier modelled styles; the pixel folk are
              rendered from its figures, wares and animals)
  lib.rs        shared palette (materials as short colour ramps), Model grid
  kit.rs        parts: walls, half-timbering, gable/cone roofs, towers, doors, windows, logs, saw blade...
  catalog.rs    the voxel models, each a few lines of kit calls
  bake.rs       CPU ray caster to isometric sprites: face light, corner AO, self-shadow, outlines
  shape.rs      models as shapes (signed distance fields): smooth renderer, voxelizer at any density;
                emitters (where a building smokes, steams, sparks or glows while it works)
  parts.rs      the kit again as shapes: round logs, recessed windows, proud beams, sloped roofs
  models.rs     every catalog model as shapes, same layout and units; workers' work poses
  nature.rs     stones, rubble, deer, pack donkeys, decoration (bushes, flowers, reeds, outcrops)
  props.rs      wares, flags, grain fields, mill sails, per theme
  look.rs       face light and pixel-scale surface patterns for the smooth renderer
crates/game   macroquad renderer + input; turns clicks into sim::Command
  main.rs       input, map drawing, stand-in sprites (deer, donkeys, young fields, wares)
  hud.rs        top bar, build menu, stock panel, inspector text
  art.rs        the illustrations and the live models baked over them: placement, sheared shadows,
                construction reveal, emitter points
  live3d/       the buildings, trees, stone heaps, fields and pen animals as 3D models, baked to
                sprites a few a frame; `lineup.rs` shows each beside its illustration
  mill3d.rs     the mill on the map, its sails turning in 3D
  pixfolk.rs    settlers, donkeys, deer and pen animals as pixel art
  figures.rs    a figure's facing and walk frame, shared by the pixel folk and the walk
  walk/         the first-person walk through the settlement
  fx.rs         working buildings: chimney smoke, furnace soot, steam, sparks, sawdust, fire glow
  herds.rs      pigs and donkeys in their pens, following breeding and the animals waiting to leave
  roads.rs      roads as packed earth: rounded corners, verge, ruts, pebbles, tufts; gravel when busy
  gfx.rs        terrain mesh, render targets, shadow layer, bloom + colour grading
  shaders.rs    GLSL: procedural terrain/water, shadow blur, bloom, final grade
  menu.rs       start/in-game menu: pages, seed field, slot lists, options, autosave
  saves.rs      save slots (meta header + world), options file, text seeds
  preview.rs    map preview for seeds and saves: terrain contours, roads, buildings, HQ
  store.rs      files natively, localStorage in the browser; clipboard, clock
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
This made the first painted set (`assets/buildings/sprites/*.png`), which the game no longer draws. The
illustrations it draws are in `assets/buildings/sprites/illustrated`, one for each of the 24 building kinds
(the toolmaker uses the metalworks art). The mill's illustration has no sails: in menus the game draws
them on its hub, with the geometry in `sails.py`; on the map the mill is modelled (`mill3d.rs`).

## Illustrated art and live models
The game draws one style. Every building, tree, stone heap and grain field is modelled in 3D in
`crates/game/src/live3d` after its illustration (`assets/buildings/sprites/illustrated`) and baked into a
sprite a few a frame after the start; until a model is done its illustration stands in, so the
illustrations stay in the game. `--lineup` (`?lineup`) shows each live model beside its illustration,
`--lineup --nature` the trees, heaps and fields; [docs/live3d-style.md](docs/live3d-style.md) and
[docs/painting-to-model.md](docs/painting-to-model.md) describe how a painting becomes a model.

Earlier versions also had voxel, smooth and fine styles built in `crates/vox`, three building themes
(default, desert, asian) and a first painted set (`assets/buildings/sprites/*.png`). The game no longer
draws them; the crate stays for the pixel folk, which are rendered from its figures, wares and
animals, and the git history has the code that drew the rest (`crates/game/src/voxart.rs`).

Style direction, known weak spots and the planned next steps are in [docs/art-notes.md](docs/art-notes.md).

## Not in the POC yet
Demolition, territory/borders, military buildings and soldiers (swords and shields are made but not used yet),
harbours and ships, worker walk-in from HQ, building priorities and stock-target controls in the UI,
AI opponent, painted sprites for trees, rocks and people.
