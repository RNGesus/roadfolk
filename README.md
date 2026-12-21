<img src="assets/icon.svg" width="64" height="64" alt="">

# Roadfolk — road-economy POC (Rust)

A small Settlers-like proof of concept: flags, roads, one carrier per road (plus a donkey when it gets busy),
goods routed over the flag graph to the nearest consumer or warehouse, construction sites requesting materials,
and 26 data-driven building kinds (24 placeable, plus headquarters and dig sites) covering the wood/stone, food, mining and metal chains.

All three workspace crates use Rust 2024. The game requires Rust 1.100 or newer.
With rustup, `rust-toolchain.toml` selects stable Rust
and installs rustfmt, Clippy and the WebAssembly target. Run `rustup update stable` to get the latest release.

```
cargo run --release -p roadfolk               # start menu: continue, demos, new game, load, options
cargo run --release -p roadfolk -- --demo     # skip the menu: a prepared game with an auto-built economy
cargo run --release -p roadfolk -- --seed 7   # skip the menu: a new game on map 7 (any text works: --seed meadow)
cargo run --release -p roadfolk -- --seed 7 --map-size 128   # the same, on a 128×128 map (64, 96 or 128; default 64)
cargo run --release -p roadfolk -- --continue # skip the menu: load the most recent save
cargo run --release -p roadfolk -- --ui-scale 2   # override display scale (or ROADFOLK_UI_SCALE=2)
cargo run --release -p roadfolk -- --headless [--seed 7] [--minutes 60]   # no window: demo economy report
cargo run --release -p roadfolk -- --lineup [--kinds Bakery,Well] [--zoom 6]   # baked building models beside their illustrations
cargo run --release -p roadfolk -- --lineup --nature   # the trees, stone heaps and grain fields beside their illustrations
cargo run --release -p roadfolk -- --help     # all command-line options
```

### Playing in the browser (live build)

The game also builds for the browser (WebAssembly, WebGL 2), where it renders on your own machine's GPU.
`tools/web-dev.py` builds it, serves it and rebuilds when Rust sources, Cargo files, web files or embedded
art change. Open pages reload after a successful build; a failed build shows the compiler error while
the last good build keeps running.
```
python3 -I tools/web-dev.py                   # serves on every interface, prints Local and Network URLs
python3 -I tools/web-dev.py --host 127.0.0.1 --port 8081   # this machine only, another port
python3 -I tools/web-dev.py --once            # build target/web once (static files, serve anywhere)
```
The build writes both `roadfolk.wasm` and a precompressed `roadfolk.wasm.gz`. The development
server negotiates gzip automatically. On a static host, enable precompressed delivery for
`/roadfolk.wasm` with `Content-Type: application/wasm`, `Content-Encoding: gzip` and
`Vary: Accept-Encoding` for the compressed response. Keep the raw file for other clients.

Like `vite --host`, it lists the network addresses, including the Tailscale name, so on the same tailnet
you can open e.g. `http://t3code:8080/?demo`. Pass game options in the URL query, as in
`?demo&seed=7&zoom=2.8`; native-only options like file capture don't apply. Bad query options warn in the
browser console without stopping the game. In T3 Code, import **Play in browser (live)** from `t3.json`.
`?demo` (and `?seed=…`) skip the start menu; a plain URL opens it. Saves and options live in the browser's
local storage, per site address. Models bake in stages, with illustrations standing in as they bake.

For repeatable [browser timings](docs/browser-performance.md), run `python3 -I tools/web-dev.py --once`
then `python3 -I tools/bench-web.py`. The benchmark uses a private Chromium session on the GPU and
reports WASM transfer, time to the first game frame, and frame pacing on the map and on foot.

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
add `--menu PAGE` (main, demos, new, load, save or options) to capture a menu page, `--walk` to capture
the first-person view, and `--screenshot-frame N` to advance N frames at a fixed 60 Hz
(10 by default), so smoke and other effects have time to build up. Missing output directories
are created at startup. Screenshots render on a virtual display through `xvfb-run`
(Debian: `apt install xvfb xauth`, Arch: `pacman -S xorg-server-xvfb`), so no window
appears and nothing grabs the mouse; without Xvfb, or with `--visible`, a normal window opens briefly.
Where a GPU and a headless Wayland compositor are available, captures run there first (much faster).
Headless Wayland prefers a 24-bit depth buffer to keep nearby surfaces distinct at a distance.
The [vendored miniquad patch](vendor/miniquad/ROADFOLK.md) keeps the 16-bit fallback for
drivers without a suitable 24-bit configuration. On those drivers you may still see fine
diagonal hatching in the castle walls. `ROADFOLK_NO_GPU=1` selects Xvfb for comparison.

### Walking and building in first person

Press **F** or click **F Walk** to step into the settlement. Use **WASD** to walk, **Shift** to run,
and the **arrow keys** or a **right-drag** to look. The cursor stays free for the toolbar and the ground.
Open **B Build**, choose a building and point to a nearby site. Green outlines mark a legal footprint.
Click to place the site, then point at an existing flag to preview the road and click to connect it.
Use **1** for a standalone flag, **2** to start a road at a flag, and **F Map** to return to the overhead view.

[Watch the settlement walk and Woodcutter construction demo (32-second MP4)](docs/concepts/first-person-settlement-walk.mp4).

The map pairs modelled buildings with pixel settlers and animals. The walk brings you
down to the streets of the same settlement. Look up at the spires of the
[headquarters](docs/concepts/headquarters/one-castle/README.md), walk through a grove of
oaks and firs, or visit a working pig farm or donkey breeder. Grain grows through five
stages, from green shoots in furrowed soil to golden ears. Trees grow, quarrying lowers
the outcrops and the herds fill their pens.

A day lasts eight simulation minutes, starting at noon. The clock stops when paused and
speeds up with the game. The HUD timer still shows elapsed minutes and seconds.
Shadows swing across yards, and occupied windows light up after dusk. Look through
the bakery hatch or into a workshop in first person to see the people inside.
Field workers leave their buildings when they go out. Timber, plaster, masonry and roofs
weather over the first three days after construction. This is cosmetic. Save slots keep
the dates, and buildings in older saves start weathering when first loaded.

To start at ground level in a working settlement, run
`cargo run --release -p roadfolk -- --walk --demo --seed 7 --warmup 12000`.
The browser accepts `?walk&demo&seed=7&warmup=12000`.

Each map has named regions based on its landscape, including a region around headquarters. In
first person, the name appears briefly when you step into a new region. The ground tint and the
mix of oaks and firs change gradually as you cross between regions. On the overhead map, press
`R` or click **R Regions** to show or hide the same names. Zoom out to see more of them.

Every region except the one around headquarters has a landmark ruin that stands above the trees:
- a watchtower in the highlands;
- a harbour light on the lakeshore;
- a shrine in the woods;
- a stone ring in the meadows.

Each takes its region's name ("the Tower of Hartriren"). You can't build on a ruin's ground or remove it, and in
first person you can walk round it (and into the stone ring). See [docs/ruins.md](docs/ruins.md).

To check every side of the buildings as the walk draws them, run
`cargo run -p roadfolk -- --walk-lineup target/walk-lineup [--kinds Mill,Bakery]`. It writes one
PNG per building with four views round it (native only). The portraits show staffed buildings
working from tick zero. Try `--warmup 2200` for dusk, `--warmup 4800` for midnight, or
`--warmup 28800` for three days of wear at noon. Add `--nature` for trees, stone heaps,
fields and flags instead, or `--ruins` for each ruin beside its painting. To step into the walk somewhere other than home, add `--look-at forest`
(the thickest woods with stones in them) or `--look-at X,Y` to `--walk`, `--look-up DEGREES` to tilt the first view, and `--circle DEG[,STEPS]` to walk it round the spot it faces (180 views it from behind, STEPS nodes away).

## Controls
| Input | Action |
|---|---|
| `1` / `2` | Flag tool / road tool |
| `B` | Build menu (hover a tile for cost, size and inputs/outputs) |
| `I` | Toggle the stock panel (also opens when you inspect a finished HQ or storehouse): wares in store, made so far, each ware's stock target (**-**/**+**, Shift for 10) and **Keep all** |
| Left click | Use tool (after placing a building, you're dropped into road mode from its flag); inspect otherwise |
| Right click | Cancel the active tool or road |
| `Esc` | Close the build palette, cancel the tool/road, or open/close the game menu |
| `F` | Switch between the overhead map and first person |
| Map: `R` | Show or hide region names (off by default) |
| Map: right-drag, `WASD` or arrows | Pan the map |
| Map: mouse wheel | Zoom around the cursor |
| Walk: `WASD`, hold `Shift` | Move, or run |
| Walk: arrows or right-drag | Look around |
| `Space` | Pause/resume |
| `+`/`=` or keypad `+`, `-` or keypad `-` | Increase or decrease simulation speed |
| `Ctrl` + `+`/`=` / `-` / `0` (also keypad) | Display scale up / down / reset |
| Lineup: wheel, `W`/`S` or up/down arrows | Scroll |
| Lineup: `Page Up`; `Page Down` or `Space` | Page up; page down |
| Menus: `Enter`, up/down arrows | Confirm or continue; select a save slot |

Display scale is detected from the desktop (`GDK_SCALE` / `QT_SCALE_FACTOR`, needed under XWayland with
zero-scaling where the window gets raw pixels) and scales both the map and the HUD; the HUD shrinks if the
window is too narrow for the top bar.

Tip: put flags on long roads (tool `1`): each split adds a carrier and increases throughput.

## Menu, saves and seeds
The start menu (and `Esc` or the **Menu** button in game, which pauses) has **Continue** (the most recent
save), **Demos**, **New game**, **Load game**, **Save game** (in game) and **Options**.

- **New game** picks **Standard map** (seed 42) or **Random map**, which rolls a fresh seed each time,
  and the **map size**: 64 × 64 (the default), 96 × 96 or 128 × 128 nodes, `--map-size N` or `?map-size=N` in
  the browser. A live preview shows the map the seed and size make (water, forest, mountains, snow, and what
  is near the start). The same seed makes a different map on each size. Every size has the same start
  (below), six regions and five ruins; on larger maps the regions and ruins spread out. A loaded game keeps
  its save's size; the save lists show it.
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
warehouse, works office, field worker, workshop, mine or dig).
- **Sizes.** Small and medium buildings take one node (medium needs its neighbours free of trees and rocks;
  pig farm and donkey breeder are medium), large ones (farm) also cover the W, E, NW and NE nodes, mines
  need mountain. While placing, legal sites show the selected building's size.
- **Chains.** Wood → sawmill; quarry; fisher, hunter (chases deer), farm (sows and reaps fields) → mill →
  bakery (+ water from a well); pig farm → slaughterhouse; brewery; iron ore + coal → iron smelter → iron
  → toolmaker (with planks) and armory (with coal, for swords and shields); gold + coal → mint;
  granite mine → stone.
- **Build menu tooltips** show the build cost, what one cycle uses and makes, and the time per ware relative
  to a sawmill plank (1x), rounded to 0.5x / 1x / 1.5x / 2x / 3x / 4x… (`BuildingKind::cycle_ticks`; field
  workers include their walk and rest).
- **Farms.** The farmer harvests a ripe field if there is one, otherwise sows a free grass spot within 4 steps
  (not next to a building or flag); fields ripen in 50 s and each grain takes two trips. Output grows with
  free spots up to about 5 (≈4 grain/min) and is limited by the farmer's walking after that.
- **Workers and tools.** A finished trade building's worker walks in from the nearest connected warehouse
  along the roads, and work starts when they arrive. Most trades need a tool: their worker leaves from the
  nearest warehouse that has one and takes it along. With no tool in any connected warehouse the building
  waits, so the smelter → toolmaker chain matters once the 16 starting tools run out. Carriers never bring
  tools to workers. Storehouses, the Works Office and dig sites need no one to walk in: they are staffed
  the moment they are finished ([clip: a quarry worker leaves the headquarters](docs/concepts/workers/walk-in.mp4)).
- **Mines** eat one food (fish, meat or bread) per cycle and dig the deposit within two nodes until it runs out.
- **Warehouses.** The headquarters and storehouses hand out wares nearest-first and take in whatever no one
  needs. Producers pause once the warehouses together hold their product's stock target, 16 unless you change it.
  Set it per ware in the stock panel, from 0 (stop making it) to 99, with **-** and **+** (Shift for steps of 10);
  turn on **Keep all** to remove the limit across the settlement, and off again to go back to 16. Logs, planks and
  stones are always unlimited.
- **Donkeys.** Roads remember how much has been waiting at their flags; past a threshold a donkey from the
  donkey breeder (via a warehouse) joins the carrier as a second porter. It walks from the nearest warehouse
  that has one along the roads to the middle of its road (`World::route_to_road`); if the road is split on
  the way, it re-plans its walk to the half where the road began.
- **Works Office.** Its board lists four issue labels: **DISCONNECTED** (no road to a storehouse), **DELAYED**
  (a requested ware waiting at a bottleneck flag, which it names), **BOTTLENECK** (a busy or stalled flag, or
  one with blocked carriers) and **NO STOCK** (no reachable storehouse has the ware). The building inspector
  shows a delivery still **on the road** (with an ETA; `+N on the way` on a working building) and an unstaffed
  tool trade as **no tool in any storehouse** or **worker on the road** (with an ETA); these are inspector
  messages, not board labels. Click an issue to pin it; on the map the view also jumps there. The figures come
  from `crates/sim/src/metrics.rs`, an observer that never changes `World::checksum` or saves: a delivery is
  congested above 4× its free-flow walking time; a good waiting at a flag is busy after 10 s and stalled after
  25 s. `--demo disconnected|long-road|bottleneck|shortage` builds each case on purpose
  (`crates/sim/tests/transport_demos.rs`).
- **Map.** Each start has a flat core, a mountain with all four ores at distance 12 and a lake at distance 10,
  whatever the map size.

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
  metrics.rs    non-authoritative transport observer and Works Office diagnostics
  pods.rs       bread-chain hub pod layout and planner
  regions.rs    named geography derived from landscape and seed
  rng.rs        tiny deterministic PRNG (xorshift64*)
  ruins.rs      landmark ruins derived from landscape, seed and headquarters
crates/vox    dependency-free shapes and palettes for pixel settlers, animals and wares
  shape.rs      signed distance fields and voxel sampling
  models.rs     tools, grips and stances for workers' work poses
  nature.rs     walking poses for pigs and donkeys
  props.rs      wares for the pixel atlas
  look.rs       face lighting and palette interpolation for the pixel atlas
crates/game   macroquad renderer + input; turns clicks into sim::Command
  main.rs       start-up, input, and map drawing
  clock.rs      frame time for simulation, input and rendering; fixed clock in captures
  args.rs       game options, usage and validation
  web.rs        native arguments and browser URL query parsing; `web/` holds the `?agent` observer
                (`web/agent.rs` compact JSON state, `web/landmarks.rs` regions/ruins/portals,
                `web/placement.rs` read-only placement queries)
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
  sunlight.rs   one clock and sun path for map, walk and portraits; baked ground shadows
  tune.rs       live art knobs from `assets/tune.txt` (`--tune`, `?tune`)
  menu.rs       start/in-game menu: pages, seed field, slot lists, options, autosave
  saves.rs      save slots (meta header + world), options file, text seeds
  preview.rs    map preview for seeds and saves: terrain contours, roads, buildings, HQ
  digs.rs       dig-site placement, costs and `?agent` ruin/portal state
  store.rs      files natively, localStorage in the browser; clipboard, clock
assets/buildings  illustrated stand-ins and references, windmill sailcloth, and offline art inputs
tools/sprites     optional offline FLUX generation and variant picker
```
The renderer only reads `World` and sends `Command`s, so the sim can be driven headless
(tests, balancing bots, servers) and later moved behind lockstep networking.

## Game views and art

- **Pixel settlers** keep their faces and trade outfits in both views. Capped carriers are ready
  before the first frame. Each trade outfit and the bare-headed carrier appear as soon as their
  walking and carrying frames are ready. The map bakes work poses and animals as you play.
  Wares on carriers, donkeys and flags are ready from the first frame.
- **First-person walk:** explore and build in the same settlement at ground level. Pixel settlers
  and [animals](docs/concepts/animals/road-and-pens/README.md) move among live building models.
  Walk around a donkey to see all 24 views of the animal and its pack.
- **Modelled illustrations:** buildings, trees, stone heaps and grain fields are made in
  `crates/game/src/live3d/` and baked into map sprites after startup. Paintings in
  `assets/buildings/sprites/illustrated/` serve as menu art, stand-ins and visual references.
  The mill uses the same live tower, bearing, and sails on the map and in the walk (`live3d/mill.rs`).

`--lineup` (`?lineup`) shows each building model beside its painting; `--lineup --nature` shows
the trees, stone heaps and fields. `--walk-lineup DIR` shows the walk models from four sides.
For [linked turntables](docs/art-review.md#compare-two-models-through-a-full-turn), add
`--turntable 24` with `--kinds IronMine` or `--animals`. Compare two versions offline with
`tools/turntable.py`.
See [docs/art-notes.md](docs/art-notes.md),
[docs/live3d-style.md](docs/live3d-style.md),
[docs/painting-to-model.md](docs/painting-to-model.md) and
[docs/settler-fidelity.md](docs/settler-fidelity.md).

### Offline FLUX tools

`tools/sprites/` made the old painted set, which is no longer shipped. The offline generator,
manifest, reference image, picker and variant metadata are kept for possible future art work;
rembg is an optional matte tool for that pipeline. Picker exports to `assets/buildings/sprites/`
are not read by the game. The illustrated paintings in `sprites/illustrated/` and the windmill sailcloth in
`mill3d/` are separate runtime assets.

## Testing

```sh
cargo fmt --all -- --check
cargo test -q --locked --workspace
./tools/test-walk.sh                 # fast gameplay checks (Linux with Xvfb, xauth and Mesa)
./tools/test-walk.sh --full          # same scenarios with the full visual captures
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked --workspace --lib --bins --target wasm32-unknown-unknown -- -D warnings
python3 -I tools/web-dev.py --once
python3 -I -m unittest discover -s tools -p 'test_*.py'
node --test tools/test_*.mjs
```

Pull requests and pushes to `main` start two independent GitHub Actions workflows:
**CI** (lint, Rust tests, fast gameplay and WebAssembly) and **Tools and audit** (Python,
Node and RustSec). Neither waits for a separate changed-files job. Markdown and documentation
media skip both. Changes confined to web JS/HTML or Python and JS tools (except the web
builder) run only **Tools and audit**. A new push to a PR cancels its previous runs.
Both workflows omit reference art in `docs/concepts/` from checkout, not game assets.

CI runs the game tests and the rest of the Rust workspace in parallel. Each job caches
a [nextest](https://nexte.st/) archive of its compiled tests, never their results. Both jobs
run the tests even on cache hits. The lint job also runs Cargo doctests, which nextest
doesn't cover. Locally, `cargo test -q --locked --workspace` still runs the entire suite.

CI caches Cargo dependencies and workspace crates. `sccache` reuses compiled libraries,
including the vendored miniquad, across jobs. The linked gameplay binary and packaged web
build have separate exact-match keys based on the toolchain and input trees (including
embedded assets). Even on a hit, CI runs the gameplay assertions and verifies the web files
and gzip round trip. Debug symbols are disabled only in CI; debug assertions stay enabled.

The default walk test runs walk, dig and portal travel, including baking and checking all
three portal sprites. It skips the rest of the map bake and screenshot-only scenes.
For the full set of 29 PNGs, use `--full`. The nightly run (06:27 UTC) and **Actions → CI → Run workflow**
also run the full suite and keep the `gameplay-screenshots` artifact for seven days.

CI runs [`cargo audit`](https://rustsec.org/) on code changes and weekly, so advisories appear even
when the lockfile hasn't changed. Vulnerabilities fail the job; informational warnings stay
visible. Dependabot proposes weekly Cargo and GitHub Actions updates. Review changes to
the vendored miniquad patch separately, especially headless Wayland capture.

`crates/sim/tests/properties.rs` holds property-based tests ([proptest](https://proptest-rs.github.io/proptest/)).
They generate seeds and player histories, then check rules that must always hold: roads and buildings stay
consistent, refused commands change nothing, the same history gives the same world, a loaded save plays on
like the original, and damaged saves never panic. The normal test run does a short campaign. Run a longer
one, or replay a shared campaign, with environment variables:

```sh
PROPTEST_CASES=1000 cargo test -p sim --test properties
PROPTEST_RNG_SEED=314159 cargo test -p sim --test properties
```

A failure prints the shrunk history and saves it to `crates/sim/proptest-regressions/properties.txt`, which
later runs replay first. Commit that file with the fix. If the bug deserves a name, also turn the history into
an ordinary test.

For repeatable [performance comparisons](docs/performance.md), use a fixed map, seed and tick count.

The walk test uses a fixed seed and disables saves. It checks movement, map orientation, first-person
picking, placing a well, connecting it to headquarters and completing construction. It exits nonzero
on failure. In full mode it writes seven PNGs to `target/walk-test/`: `settlement-placement.png`,
`settlement-route.png`, `settlement-construction.png`, `settlement-wildlife.png`, `settlement-stock.png`,
`settlement-stock-map.png` and `settlement.png`.
Last it opens the stock from the headquarters on foot and sets stock targets with the panel's buttons, on foot
(`settlement-stock.png`) and on the map (`settlement-stock-map.png`).
To save the PNGs elsewhere, use `./tools/test-walk.sh --full DIR` or the shorthand `./tools/test-walk.sh DIR`.

The script then runs the dig test (`--dig-test`, see [docs/ruins.md](docs/ruins.md#digs)). The map view
leaves ruins undiscovered. On foot, looking at a distant ruin reveals it. Both views pick the same
dig site when aiming at the ruin. The test selects the ruin from the map, connects its delivery flag
to headquarters and checks that the next tier uses the same flag. It checks the `?agent` state for
the discovery, the finished first tier and both portals.
Walking up to a second ruin finds it, and the site panel's button posts tier 2. It writes `dig-found.png`,
`dig-site.png` (the panel during the dig), `dig-post.png` (the panel with the Post button) and `dig.png`.
Last, for screenshots only, it sets the site to the third dig's bill, part delivered, beside an ordinary
Bakery site, and writes them on the map (`dig-bills-map.png`) and in the walk (`dig-bills-walk.png`,
`dig-bills-walk-small.png`).

Last it runs the portal test (`--portal-test`, see [docs/ruins.md](docs/ruins.md#digs)). It digs tier 1 at
the ruin farthest from the headquarters, then on foot looks at the headquarters' arch, opens the travel menu
with E, clicks the ruin and lands on its landing; it checks the trip back is refused during the 600-tick
cooldown, runs the cooldown out and travels home. Each step asserts on the walker's `?agent` fields
(`atPortal`, `facingPortal`, `portalMenu`, `travelTargets`, `portalCooldown`). Besides the dig stages it
checks the dormant crystal, lit oval and headquarters arch have baked. It captures the ruin notice in
`portal-found.png`, the dormant crystal before the first dig in `portal-dormant.png` and the site panel
during the dig in `portal-site.png`, then writes `portal-ruin-map.png` at the ruin, `portal-map.png` at
headquarters, `portal-home.png` (looking at the headquarters' arch), `portal-home-wide.png`,
`portal-home-close.png`, `portal-home-menu.png`, `portal-cooldown.png`, `portal-ruin.png`,
`portal-ruin-wide.png`, `portal-ruin-close.png`, `portal-ruin-menu.png` and `portal.png`.

A world exported from a live `?agent` trial (`tools/export-save.mjs`) replays headlessly with
`ROADFOLK_SAVE=target/steer/final.rfworld cargo test -p sim --test replay -- --ignored --nocapture`;
see [docs/live-steering.md](docs/live-steering.md#export-the-world-and-replay-it-headlessly).

`python3 -I tools/token-report.py` summarises agent token usage for this project from T3 Code's
database and Pi's transcripts, by provider and model, with the heaviest threads. Use `--since`,
`--by day|thread`, `--json`, or `--images` (slower) to see what images cost in Claude sessions.
Its tests run with `python3 -I tools/test_token_report.py`.

### Before/after screenshots

On Linux with Xvfb, xauth, Mesa and Python 3.10+, `./tools/shots.sh capture DIR` builds release
once (reusing Cargo's cache) and renders the 1600×1000 reference set with seed 7 and UI scale 1:

- `demo.png`: settlement after 12,000 simulation ticks, zoom 2.8.
- `buildings.png` and `nature.png`: overhead lineups at zoom 1.5 and 2.8 respectively.
- `walk-lineup/`: four views each of the Mill, Bakery and Well.
- `walk-test/`: the walk-test frames listed above; `tools/shots.py` checks and prints the five core
  frames (`settlement-placement.png`, `settlement-route.png`, `settlement-construction.png`,
  `settlement-wildlife.png` and `settlement.png`).

Compare on the same machine and Mesa version. Captures use software rendering and a fixed 60 Hz
frame clock; interactive play (including the browser) still uses real time. Capture needs a new or
empty directory and prints one line per checked PNG.

With these tools in the baseline commit and your changes not yet committed:

```sh
shots=$(mktemp -d)
git stash push -u
./tools/shots.sh capture "$shots/before"
git stash pop
./tools/shots.sh capture "$shots/after"
./tools/shots.sh compare "$shots/before" "$shots/after" --out "$shots/diffs"
```

`compare` prints the changed-pixel count and percentage, PSNR, and bounding box per shot, and
exits nonzero on any difference or missing shot. `--out` highlights differences in magenta on
otherwise dimmed copies; it only writes overlays for changed images of equal size. For one pair,
run `python3 -I tools/pngdiff.py BASE.png NEW.png [--out DIFF.png] [--threshold PERCENT]`.
The threshold is the maximum allowed percentage of changed pixels (default: 0).

## Not in the POC yet
Ideas and planned features are [GitHub issues](https://github.com/RNGesus/roadfolk/issues), not documents in the repo.
The first-person plan is tracked in [#43](https://github.com/RNGesus/roadfolk/issues/43). Features split their gameplay,
art, and follow-up tracks into GitHub sub-issues under the parent feature issue so neither blocks the other. Proposals
that aren't agreed yet carry the `idea` label.
