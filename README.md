<img src="assets/icon.svg" width="64" height="64" alt="">

# Roadfolk — Native Blood

A small Settlers-like proof of concept: flags, roads, one carrier per road (plus a donkey when it gets busy),
goods routed over the flag graph to the nearest consumer or warehouse, construction sites requesting materials,
and 27 data-driven building kinds (25 placeable, plus headquarters and restoration yards) covering the wood/stone, food, mining and metal chains.

## Getting started on Linux

Install Blood 0.0.30, Clang and LLD (tested with LLVM 22), Mesa EGL and OpenGL ES 3,
and the X11 development headers. Linux arm64 requires Clang 18 or newer.
The browser build uses `wasm-ld` from LLD.
Builds, test launchers and capture commands use Blood. Use Node 22.7+ for the
browser host and JavaScript tests, and util-linux `flock` for browser benchmarks. The default toolchain works
without compiler or linker overrides. Run from the checkout root so the game finds `assets/`.

```sh
blood --version
tools/blood check
tools/blood run native.main
tools/build native.main roadfolk
target/release/roadfolk --demo --seed 7
target/release/roadfolk --headless --seed 7 --minutes 60
target/release/roadfolk --help
```

A plain launch opens the menu. Use `--continue` for the latest save, `--seed meadow`
to start a map, or `--map-size 128` to change its size. Set `--ui-scale 2` or
`ROADFOLK_UI_SCALE=2` to override display scaling.
See the [migration report](docs/blood-migration-experiment.md) for the port and performance results.

### Playing in the browser (live build)

The browser build runs the same game in WebAssembly and requires **hardware WebGPU**
on HTTPS or a loopback address such as `http://localhost:8080/`.
`tools/web-dev` builds it and serves it. The watcher and `--once` reuse the
verified Wasm module and gzip file across runs. Changes to the browser host or
runtime assets republish those files without recompiling the game. Live tuning
still updates in place. Changes to the game's source, dependencies or toolchain
trigger a rebuild.
Open pages reload on success, including after a failed startup. A failed
compile shows the error while the last good build keeps running. After a
live game is interrupted, the recovery screen stays open across builds.
```
tools/web-dev                   # serves on every interface, prints Local and Network URLs
tools/web-dev --host 127.0.0.1 --port 8081   # this machine only, another port
tools/web-dev --once            # publish target/web for a static HTTPS host
```
The build writes both `native.wasm` and a precompressed `native.wasm.gz`. The development
server negotiates gzip automatically. On a static host, enable precompressed delivery for
`/native.wasm` with `Content-Type: application/wasm`, `Content-Encoding: gzip` and
`Vary: Accept-Encoding` for the compressed response. Keep the raw file for other clients.

Open the printed local URL for the menu, or add `?demo&seed=7&zoom=2.8` to start
a settlement. In T3 Code, import **Play in browser (live)** from `t3.json`.
Remote play needs HTTPS or a tunnel to localhost. Browser saves stay in the
original profile and site origin (scheme, host and port). Clearing site data deletes them.

Old links, including `?backend=webgl2`, now open the same scene on WebGPU.
If the device is lost, the page offers Continue only for a confirmed quit autosave.
See [startup and recovery](web/README.md#startup-and-recovery) and
[available hardware evidence](docs/webgpu/README.md).

For repeatable [WebGPU timings](docs/browser-performance.md), run `tools/web-dev --once`
then `node tools/bench.mjs`. The benchmark uses a private Chromium session on the GPU and
reports WASM transfer, time to the first game frame, and frame pacing on the map and on foot.

### Playing on a headless Debian host

The native game needs a graphical session and OpenGL. On a host without a desktop, the remote launcher
starts a private virtual display with Mesa software rendering and serves a noVNC viewer over SSH.
Install the following packages on the host once, alongside the native prerequisites.

```sh
sudo apt-get install --no-install-recommends tigervnc-standalone-server novnc websockify \
  xauth xfonts-base libgl1-mesa-dri libglx-mesa0 libx11-6 libxi6
```

From the checkout on the host, run `./tools/play-remote.sh` for a fresh game, or
`./tools/play-remote.sh --demo` for a built economy. Use `ROADFOLK_REMOTE_SIZE=1280x800`
to override the default 1024×640 desktop size.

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
are created at startup. Native captures use headless EGL on the GPU. They work without
an X11 display. The interactive desktop window uses X11.

To record a camera move as an MP4, for example round a landmark or after a carrier, use
[`tools/film`](docs/films.md).

For a [short motion study](docs/art-review.md#record-motion-in-the-running-game), add
`--screenshot-count 120` to capture two seconds in one run. The first file is
`shot-000001.png` at the requested frame. A single screenshot still uses `shot.png`.

On Linux, Roadfolk reuses baked images under `$XDG_CACHE_HOME/roadfolk` (by default
`~/.cache/roadfolk`). The `figures` folder holds settlers, animals and wares (about
16 MiB). The `models` folder holds map buildings, including poses and shadows
(about 40 MiB each for normal and `--debug-parts` colours). Lineups use the same
building images. A different executable invalidates both caches. A change in the
reported GPU or driver also invalidates building images.

Both folders are safe to delete. Missing or damaged entries are baked again.
If a process is killed during a write, it can leave a hidden temporary file.
You can remove those files when the game and capture tools are closed.
Set `ROADFOLK_FIGURE_CACHE=0` or `ROADFOLK_MODEL_CACHE=0` to skip reads and writes
for that cache. Set both for a [full bake](docs/performance.md#map-renderer).

In a browser, normal play can reuse buildings, vegetation and figures from the
`roadfolk-bakes` IndexedDB database (about 57 MiB for one map). To clear it,
delete **only that database** in developer tools. Clearing all site data also
deletes saves. Storage is optional: on a miss, or without IndexedDB or Web Crypto,
the game bakes as usual. Live tuning, part colours, lineups, screenshots and
fixed-frame benchmarks bypass it. See [browser caching](web/README.md#baked-sprites).

### Walking and building in first person

Press **F** or click **F Walk** to step into the settlement. Use **WASD** to walk, **Shift** to run,
and the **arrow keys** or a **right-drag** to look. The cursor stays free for the toolbar and the ground.
Open **B Build**, choose a building and point to a nearby site. Green outlines mark a legal footprint.
Click to place the site, then point at an existing flag to preview the road and click to connect it.
Use **1** for a standalone flag, **2** to start a road at a flag, and **F Map** to return to the overhead view.

To check a building and its road before placing anything, choose the building and press **P**.
The plan shows the footprint, the delivery flag and the shortest land road to your network with the
building already in the way. Click to put it down and again to move it, and right-drag to look around.
A [red flag and road](docs/concepts/building-drafts/blocked.png) mean the building blocks its own way
out, and a flag that is already connected needs no road. **Enter** builds all of it at the usual cost,
or nothing if the plan no longer works. **Esc** or a right-click discards it, as does returning to the map.
Until then a plan reserves no land and orders no wares.

To read a **site board**, put away your tool with **Esc**, walk up to the sign beside the
scaffolding or restoration supplies, and look straight at it. The board shows what is here,
incoming and missing, plus delivery estimates or the reason for a delay. It disappears when
work finishes. To try a busy sawmill, launch with
`--seed 7 --demo economy --warmup 120 --walk --look-at 29,32 --circle 71,1.3 --look-up -2`.

[Watch the settlement walk and Woodcutter construction demo (32-second MP4)](docs/concepts/first-person-settlement-walk.mp4).

The map pairs modelled buildings with pixel settlers and animals. The walk brings you
down to the streets of the same settlement. Look up at the spires of the
[headquarters](docs/concepts/headquarters/one-castle/README.md), walk through a grove of
oaks and firs, or visit a soybean farm or donkey breeder. Grain grows through five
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
`target/release/roadfolk --walk --demo --seed 7 --warmup 12000`.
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
first person you can walk round it (and into the stone ring). Find one on foot, press **B**, choose
**Restore ruin** and select the landmark. Connect its delivery flag by road. The first repair opens
a portal. Find more ruins and select the landmark again to order the next two repairs.
See [Restoration](docs/ruins.md#restoration) for bills and work times.

**Repair the quay** at a harbour light to get a personal boat. In first person, face open water
from a clear, low shore and press **Q** when the launch prompt appears. Use **WASD** to sail,
**Shift** for speed and the **arrow keys** or a **right-drag** to steer. Face a clear bank and
press **Q** to land. You can launch again at any suitable shore. Land to discover ruins or
use a portal. **F** lets you check the map and return to your boat.

**Mend both pillars** to unlock water routes. With **2 Road**, start at a shoreline flag
connected to your stores, then select another shoreline flag or an open spot for one.
A blue preview means a boat will serve the route. The tool chooses water when the crossing
is shorter than the land route or no land route fits. A land path wins a tie.

Carriers deliver **4 planks** to the first flag. After **30 seconds** of work the boat
carries one ware or one settler per crossing at carrier speed. Inspect either flag or a
route marker to check progress. Use **3 Remove** on a marker to dismantle the route.
Unfinished boats return their planks. The personal boat travels independently.

**Light the beacon** to unlock **Harbour** under **B Build → Logistics**. A Harbour costs
**3 planks and 2 stone**. Place it on clear, low grass beside any lake. The preview shows the
delivery flag, which can be on any dry side. Connect it to supply construction. Harbours have
no projects yet. Water routes work before and after the beacon is lit.

To check every side of the buildings as the walk draws them, run
`target/release/roadfolk --walk-lineup target/walk-lineup [--kinds Mill,Bakery]`. It writes one
PNG per building with four views round it (native only). The portraits show staffed buildings
working from tick zero. Try `--warmup 2200` for dusk, `--warmup 4800` for midnight, or
`--warmup 28800` for three days of wear at noon. Add `--nature` for trees, stone heaps,
fields and flags. To step into the walk somewhere other than home, add `--look-at forest`
(the thickest woods with stones in them) or `--look-at X,Y` to `--walk`, `--look-up DEGREES` to tilt the first view, and `--circle DEG[,STEPS]` to walk it round the spot it faces (180 views it from behind, STEPS nodes away).

## Controls
| Input | Action |
|---|---|
| `1` / `2` | Flag tool / road tool |
| `3` | Remove a building, road or flag. Click once to select, then click the same target to confirm. |
| `B` | Build menu (hover a tile for cost, size and inputs/outputs) |
| Walk: `P` | Plan the chosen building with its flag and road, or go back to building without a plan |
| Walk: `Enter` | Build the plan |
| `I` | Toggle the stock panel (also opens when you inspect a finished HQ or storehouse): wares in store, made so far, each ware's stock target (**-**/**+**, Shift for 10) and **Keep all** |
| `O` | Toggle the Works Office board (once a Works Office is built) |
| `H` | Pin headquarters (and center on it in map view) |
| Left click | Use the selected tool or inspect a site. Placing an unconnected building switches to the road tool at its flag. |
| Inspect a flag or mineral sign | **Send prospector** from a connected flag, or select the mine matching a sign. |
| Right click | Cancel the active tool or road |
| `Esc` | Close the build palette, cancel the tool/road, or open/close the game menu |
| `F` | Switch between the overhead map and first person |
| Map: `R` | Show or hide region names (off by default) |
| Map: right-drag, `WASD` or arrows | Pan the map |
| Map: mouse wheel | Zoom around the cursor |
| Walk: `WASD`, hold `Shift` | Move, or run |
| First person, arrows or right-drag | Look around on land or water |
| `Q` | Launch or land the personal boat at a suitable shore |
| Sailing, `WASD`, hold `Shift` | Move, or speed up |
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

### Prospecting a mountain

Try **Demos → Mountain prospecting**, or start with `--demo prospecting --seed 7`.
The flag is at (40, 40). You can follow the same prospector from the map and on foot.

1. Place a flag within **five steps** of open mountain ground and connect it by land
   to headquarters or a finished storehouse. A building's delivery flag works too.
2. Put away the road tool with **Esc**. Click the flag and choose **Send prospector**.
   The dotted boundary shows how far the survey can reach. One prospector at a time
   leaves for that flag from the nearest reachable warehouse.
   They bring their own pick, so the trip costs no tools.
3. After reaching the flag, the prospector spends up to **30 game seconds** walking
   between samples and testing the ground. Each test takes three seconds. Inspect the
   flag to follow progress. Cutting the only road or removing the flag ends the trip.
4. Read the signs for **coal**, **iron ore**, **gold** or **granite**.
   One mineral clump means a small deposit, two mean medium and three mean large.
   An **X** means the spot is empty. Click a sign to see a mine's reach and choose
   the matching mine tool, then pick the site yourself. You can also take a
   chance on unsurveyed ground.
5. Clumps disappear as miners work. A sign lasts five game minutes unless you build
   over it. Another trip samples unmarked ground, including spots where signs expired.

Each sign describes the deposit beneath it. A mine can reach several deposits
within **two steps**, and nearby mines can draw from the same one. Inspect a
finished mine for its remaining total. Once the last load is claimed, the mine
finishes work in progress and stops ordering food. Promised deliveries still arrive.

[Watch a prospector follow the road and test for iron (7-second MP4)](docs/concepts/prospecting/survey.mp4)
or [compare the twelve mineral signs and see a gold mine work through a deposit](docs/concepts/prospecting/README.md#reading-the-signs).

### Removing buildings, roads and flags

On the map or on foot, press **3** or choose **3 Remove**. Point at a target to see
what would go. Click once to turn the highlight red, then click the same target again
to confirm. Moving off the target, right-clicking or pressing **Esc** cancels the selection.

[Watch a Woodcutter, a road and a junction come out of a running settlement (12-second MP4)](docs/concepts/demolition/removal.mp4).

- **Building or construction site.** Its flag and roads stay. You can reuse the flag
  for another building. Headquarters, ruins, restoration yards and their flags are permanent.
- **Road.** Click between two flags to remove just that stretch. Both flags stay.
- **Flag.** Remove its building first. Removing a standalone flag also removes all
  the roads meeting it. The preview highlights those roads and gives their count.

Loose stock, finished goods, tools, donkeys and supplies delivered to an unfinished site
return to the nearest remaining warehouse on the original network. Headquarters takes
them if no warehouse is reachable. Materials spent on finished buildings stay spent.
Workers and donkeys on their way to a job take a detour when possible. A cut-off
building can request fresh deliveries and staff once you reconnect its flag.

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
  Delete asks twice. Roadfolk reads world formats 1 and 2 and writes format 2.
  Incompatible slots stay visible and protected from overwrite, including the autosave.
  See [save compatibility and recovery](docs/save-migrations.md).
- **Options**: display scale, autosave interval and quiet greetings, remembered between runs.
  Turn on **Quiet greetings** to hide greetings and glances toward completed repairs.
  Carriers still stretch, look along the road and show their work as usual.
- The Linux game uses `ROADFOLK_SAVE_DIR`, then `$XDG_DATA_HOME/roadfolk`, then
  `~/.local/share/roadfolk`. The [world format](pkg/sim/save.blood) is versioned and
  checksummed. [Save tests](pkg/sim/save_tests.blood) check that play resumes identically.
- Older saves keep their building sites, shipments and stock targets. Pigs become soybeans and
  meat becomes tofu blocks. Pig farms become soybean farms and return leftover grain to the road.
  Slaughterhouses become tofu presses. Hunters become gatherers, release any deer they were
  chasing and keep any food already on the way home.

## Economy
Every building kind is one row in the table in `pkg/sim/economy.blood` (size, category, cost, and a job:
warehouse, works office, field worker, workshop, mine or restoration).
- **Sizes.** Small and medium buildings take one node. Medium plots need their neighbours free
  of trees and rocks. The large grain farm also covers the W, E, NW and NE nodes. Mines need
  mountain terrain. While placing, legal sites show the selected building's size.
- **Chains.** Sawmills cut logs into planks. Quarries and granite mines supply stone.
  Fishers work along the shore. Mills grind grain into flour, which bakers mix with water
  from a well. Brewers use grain and water. Smelters turn iron ore and coal into iron.
  Toolmakers need iron and planks. The armory uses iron and coal for swords and shields.
  The mint turns gold and coal into coins.
- **Soybeans and tofu.** A medium **Soybean farm** uses one water to grow a basket of beans
  in its own beds. A small **Wild soybean gatherer** (marked **Soy gatherer** in the build menu)
  can collect the same beans without water. Look for open grass beside mature trees within
  seven steps. Green dots mark patches on the map while placing a gatherer. Gathering
  leaves the trees and ground intact.
  Connect either source and a well to a medium **Tofu press**. It ferments one basket of
  soybeans with one water and presses one tofu block. Miners eat the finished blocks.
- **Build menu tooltips** show the build cost, what one cycle uses and makes, and the time per ware relative
  to a sawmill plank (1x), rounded to 0.25x / 0.5x / 0.75x / 1x / 1.5x / 2x / 3x / 4x / 6x / 8x
  (`BuildingKind.cycle_ticks`; field workers include their walk and rest).
- **Grain farms.** The farmer harvests a ripe field if there is one, otherwise sows a free grass spot within 4 steps
  (not next to a building or flag); fields ripen in 50 s and each grain takes two trips. Output grows with
  free spots up to about 5 (≈4 grain/min) and is limited by the farmer's walking after that.
- **Workers and tools.** A finished trade building's worker walks in from the nearest connected warehouse
  along the roads, and work starts when they arrive. Most trades need a tool: their worker leaves from the
  nearest warehouse that has one and takes it along. With no tool in any connected warehouse the building
  waits, so the smelter → toolmaker chain matters once the 16 starting tools run out. Carriers never bring
  tools to workers. Storehouses, the Works Office and restoration yards need no one to walk in: they are staffed
  the moment they are finished ([clip: a quarry worker leaves the headquarters](docs/concepts/workers/walk-in.mp4)).
- **Mines** eat one food (fish, a tofu block or bread) per cycle.
  [Prospect the mountain](#prospecting-a-mountain) to find a suitable deposit.
- **Delivery priority.** Inspect a construction site or a building that uses inputs and choose
  **Low**, **Normal** or **High**. The choice applies to future orders for all its materials.
  Goods already promised stay on their way. When work finishes the building starts at Normal.
  A request passed over repeatedly gets a turn even against High priority.
- **Warehouses.** A building draws from the nearest connected warehouse that can supply it.
  At equal priority, loose goods prefer nearby requests and warehouse handouts follow building order.
  At a junction where carriers are waiting to unload, an older requested load can go ahead of newer
  surplus headed for storage on the same road. Warehouses take in whatever no one needs.
  Producers pause once the warehouses together hold their product's stock target, 16 unless you change it.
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
  tool trade as **None in storehouse stock (Tools)**, **Waiting for a worker** or **Worker on the road**
  (with an ETA); these are inspector messages, not board labels. Click an issue to pin it; on the map the
  view also jumps there. The figures come from `pkg/sim/metrics.blood`, an observer that never changes
  `World.checksum` or saves: a good waiting at a flag is busy after 10 s and stalled after 25 s.
  `--demo disconnected|long-road|bottleneck|shortage` builds each case on purpose
  (`pkg/sim/scenario.blood`).
- **Supply chains.** With a finished Works Office, hover over a working building for its efficiency and its
  busiest suppliers and customers, and click to hold them open under the building's panel. Each row counts
  completed deliveries apart from goods still **on the way**, and names what holds the building or its goods up.
  Click a row to inspect that building and **Back** to return, **+** to list its own suppliers or customers in
  place, and **Find** to pin the building, or the flag that delays it. Efficiency is the share of the time a
  building worked, leaving out the time it was **paused** because its stock target was met. Wares in a storehouse are pooled: the
  chain ends there with the source unknown, though the storehouse can be inspected in its turn. The figures
  (`pkg/sim/supply.blood`) cover the time since the game was started or loaded and aren't saved.
  Workers, their tools, donkeys and planks for boats aren't counted as deliveries.
- **Map.** Each start has a flat core, a mountain with all four ores at distance 12 and a lake at distance 10,
  whatever the map size.

## Layout

- `workspace.blood` pins the toolchain and lists all members. The root `package.blood`
  names `native.main` as the desktop entry point. `package.lock` pins dependencies.
- `apps/native/` owns the desktop entry point, input, menus, GPU batches and art captures.
  `apps/nativeweb/` exports the same session to the [browser host](web/README.md).
- `pkg/sim/` owns the deterministic 20 Hz simulation, commands, saves and reports.
  `pkg/contracts/` parses launch arguments and formats benchmark results.
- `pkg/live3d/`, `pkg/bake/`, `pkg/vox/` and `pkg/pixfolk/` build models and sprites.
  [Bloodshot geometry](pkg/bloodshot/README.md) adds subdivision, crease normals and solid carving.
  `pkg/scene/` and `pkg/walk/` prepare map and first-person scenes.
- `pkg/platform/` provides EGL, GLES and X11. `pkg/page/` provides browser services.

## Game views and art

- **Pixel settlers** keep their faces and trade outfits in both views. Capped carriers and
  counter poses are queued first and baked progressively across the opening frames within the
  per-frame budget. Each trade outfit and the bare-headed carrier appear as soon as their
  walking and carrying frames are ready. The map bakes work poses and animals as you play.
  Wares on carriers, donkeys and flags are baked up front and ready from the first frame.
- **First-person walk:** explore and build in the same settlement at ground level. Pixel settlers
  and [animals](docs/concepts/animals/road-and-pens/README.md) move among live building models.
  Walk around a donkey to see all 24 views of the animal and its pack.
- **Modelled illustrations:** buildings, trees, stone heaps and grain fields are made in
  `pkg/live3d/` and baked into map sprites after startup. Paintings in
  `assets/buildings/sprites/illustrated/` serve as lineup references.
  The mill uses the same live tower, bearing, and sails on the map and in the walk (`pkg/live3d/mill.blood`).

The `tools/capture` launcher builds or reuses the release executable and
shares [baked images](docs/performance.md#map-renderer) across linked worktrees
when executable bytes match. The game also checks GPU and driver identity for
buildings. Each capture still renders a new PNG. Mesa's shader cache stays shared.
Set `ROADFOLK_BIN` to select another executable. Scroll a windowed
sheet with the wheel, arrow keys, W/S, Page Up/Down or Space. Use `--screenshot` for
a fixed frame. For animals, add `--sculpts` to inspect the source meshes.

```sh
game=tools/capture
"$game" --lineup --kinds Bakery,Well --zoom 4 --screenshot target/buildings.png
"$game" --lineup --nature --zoom 2.8 --screenshot target/nature.png
"$game" --lineup --animals --sculpts --screenshot target/animals.png
"$game" --walk-lineup target/views --kinds Mill,Bakery,Well
"$game" --walk-lineup target/spin --kinds Well --turntable 8 --size 640x480
"$game" --walk-lineup target/parts --kinds Well --turntable 8 --size 640x480 --debug-parts
tools/turntable Well target/spin --parts target/parts --out target/well.html
"$game" --walk-lineup target/repairs --ruins watchtower --ruin-stages --size 2800x1280
"$game" --walk-lineup target/crown --ruins watchtower --dig-stage 3,4 --ruin-variant 1 --turntable 12 --size 800x800
tools/turntable Watchtower target/crown --out target/crown.html
tools/variants committed assets/tune.txt --out target/variants.png
```

The [turntable viewer](docs/art-review.md#compare-two-models-through-a-full-turn)
works offline. Use the same frame count (4–120) and dimensions for both passes.
`tools/turntable` launches the [cached Blood packer](#release-builds).
It streams one frame at a time and replaces the viewer only after all PNGs
pass validation. To run the binary directly from the checkout root, build it
with `tools/build turntable.main turntable`
and use the same arguments. Test it with `node --test apps/turntable/test_cli.mjs`.

Use `--animals` for animal turntables or `--ruins` for [landmark studies](docs/ruins.md#reviewing-restoration). The variants tool needs
ffmpeg with drawtext support.
See [docs/art-notes.md](docs/art-notes.md),
[docs/live3d-style.md](docs/live3d-style.md),
[docs/painting-to-model.md](docs/painting-to-model.md) and
[docs/settler-fidelity.md](docs/settler-fidelity.md).

To [compare settler animation frames](docs/settler-fidelity.md#compare-settler-animations),
run `tools/blood run settlers.main --release -- --compare` or download the
**settler-comparisons** artifact on a pull request that changes settlers.

### Watching idle carriers

With **Quiet greetings** off, tap **W** as soon as the first walk below opens.
The second command captures a turn toward a repair around frame 181. Both use
the regular walk rules, so a pickup ends a gesture immediately.

```sh
ROADFOLK_SAVE_DIR="$(mktemp -d)" tools/capture --demo economy --seed 7 --warmup 3000 \
    --walk --look-at 33,38 --circle 180,1 --look-up -7
tools/capture --demo economy --seed 61 --warmup 3000 --walk --dig-stage 1,3 \
    --look-at 19,34 --circle 60,0.75 --look-up -8 --size 640x480 \
    --screenshot-frame 155 --screenshot-count 140 --screenshot target/repair.png
```

For an idle habit, use the first command with `--look-at 37,32 --circle 0,1`
and stand still. Around 12 seconds in, the carrier shifts weight briefly before
leaving to fetch a load.

To see [two neighbours exchange a glance](docs/concepts/settlers/gestures/neighbours.mp4),
stand still in the walk below. About six seconds in, the carrier on the right
looks over. The carrier on the left looks back a moment later. Both stay on
their own roads. **Quiet greetings** can stay on.

```sh
ROADFOLK_SAVE_DIR="$(mktemp -d)" tools/capture --demo economy --seed 13 --warmup 12000 \
    --walk --look-at 30,24 --circle 110,1.9 --look-up -6 --size 1280x800
```

To see a [carrier wipe their brow](docs/concepts/settlers/gestures/brow-wipe/wipe.mp4),
stand still for about 21 seconds in the walk below. The gold-capped carrier
makes ten deliveries, stops for less than half a second, then makes three more.
After ten seconds of loaded walking, the first half-second rest at the middle
of the road earns a single wipe. Quiet greetings can stay on. Only time spent
in the walk counts, so keep the warmup as shown.

```sh
ROADFOLK_SAVE_DIR="$(mktemp -d)" tools/capture --demo economy --seed 7 --warmup 3904 \
    --walk --look-at 35,37 --circle 257,0.54 --look-up -12
```

## Release builds

Repository tooling runs without Python or Perl. Keep native tooling in Blood,
use thin shell launchers and use JavaScript for the browser and integration
tests. CI checks new scripts, dependency manifests and direct interpreter
commands with `tools/blood run tools/check-tooling.blood`.

Run `tools/build ENTRY NAME` to produce `target/release/NAME`. The command prints
the absolute path on success. Its shell shim starts a [standalone Blood
package](tools/builder/) using the pinned compiler. Keep its toolchain pin in sync
with `workspace.blood`. New executables need no registration; give each its own name.

```sh
tools/build headless.main rf-headless
target/release/rf-headless --help
```

The standard browser target uses the same cache. To prepare just the module
without publishing a site, use the following command.

```sh
tools/build --wasm nativeweb nativeweb.wasm
```

Use `tools/build --probe` for the isolated debug [ABI probe](web/README.md#verification).
For disposable offline builds of a committed revision, see [Casket and the
Thorn evaluation](docs/isolated-builds.md). Neither tool is required for daily builds.

The longer `tools/blood build ENTRY --release -o target/release/NAME` form
still works. For a batch, resolve the binary once with
`game=$(tools/build native.main roadfolk)`, then invoke `"$game"`.

On a cache miss the launcher asks Blood for the entry package's dependencies.
It records the local packages and hashes of the inputs and executable in
`target/release/NAME.build.json`. Later runs verify the package sources,
local C sources and headers, manifests, lockfile, compiler settings and binary.
A change in workspace membership triggers dependency resolution again. If the
entry's graph and build inputs still match, the binary remains reusable.
Unrecognized manifest syntax falls back to hashing the full manifest.
Game assets load at runtime. Editing them or a separate tool doesn't rebuild the game.
Explicit binary overrides skip validation.

Linked Git worktrees of the same repository also share completed native binaries,
Wasm modules, the ABI probe and the compressed game module. On a local miss the
launcher checks the shared copy against the build inputs and a checksum, then
copies it into this checkout. Only simultaneous requests for the same input key
wait for each other. Each worktree keeps its own writable `target/`, published
site and screenshot output. A missing or damaged shared entry can be rebuilt.

The shared builds live under `$XDG_CACHE_HOME/roadfolk/builds/` (by default
`~/.cache/roadfolk/builds/`), grouped by Git's common directory. New writes
trim older entries toward 512 MiB per repository, skipping active builds.
Only share this local cache between trusted worktrees. To force a fresh build
without reusing a local or shared artifact, set `ROADFOLK_BUILD_CACHE=0`
on the command. Blood's own compiler object cache still applies.

CI, other targets, other output locations and custom build flags bypass the cache.
Use `blood build` directly after changing system headers or libraries, or for tools
with build inputs outside their packages.

## Testing

The local `tools/blood` launcher wraps the installed Blood CLI.
At startup it limits Blood to three workers (or fewer if fewer CPUs are available)
when the one-minute load average reaches half the CPU count available to the process.
Otherwise Blood chooses its usual parallelism. An explicit `BLOOD_JOBS` takes precedence.
This applies per invocation, without a shared lock. Local tests ignore an inherited
`BLOOD_NO_VERDICT_CACHE=1` and print a reminder. Use `blood` directly for fresh
measurements. The launcher preserves CI settings.

While editing, run the affected case or package from the checkout root.
For routine native handoff, use **Test workspace (quick)** in T3 or the last command below.

```sh
tools/blood test pkg/walk -k "input clamps frame time" --skip-tag slow
tools/blood test pkg/walk --skip-tag slow
tools/blood quick
```

`quick` runs check, lint and the debug suite with `--skip-tag slow`. It includes quick
GPU tests and needs a hardware EGL device. Without one, run `tools/blood check`,
`tools/blood lint` and `xvfb-run -a tools/blood test --all-reaching --skip-tag gpu,slow`
to match the hosted PR selection. Plain `tools/blood test` keeps Blood's usual selection.

[CI](.github/workflows/ci.yml) runs quick non-GPU tests in debug and release on game PRs,
plus web and gameplay checks. Standalone tools have package and CLI checks.
A local T3 task runs the full native suite on hardware each night, including
[slow tests](docs/performance.md#test-timings). To run extra simulation seeds and
full gameplay captures, select **Actions → CI → Run workflow** on GitHub.
Manual runs include slow tests and can use a separate GPU runner on `main`
when `ROADFOLK_GPU_RUNNER` is configured.

For full verification before release or to investigate a failure, run
`tools/blood handoff` on a GPU host. It checks both profiles and older GLES compatibility.
Linked checkouts can reuse a [matching pass](docs/performance.md#native-handoff).
Use `tools/blood handoff --fresh` to repeat the sequence. To run just the slow tests,
use `BLOOD_TEST_TIMEOUT_MS=300000 xvfb-run -a tools/blood test --all-reaching --release --tag slow`.

Additional checks by area are available on demand.

```sh
tools/test-walk.sh
# Optional PNGs using the same build, before editing any inputs
tools/test-walk.sh --full target/walk-test
tools/shots.sh capture target/reference
tools/web-dev --once
node --test apps/pngdiff/test_cli.mjs
tools/blood run tools/check-tooling.blood
node --test tools/check-tooling.test.mjs tools/builder/*.mjs
node --test tools/test_*.mjs
```

`tools/test-walk.sh` checks the release executable once for all three scenarios.
The default checks gameplay on seed 7. Full mode renders 29 PNGs across the three scenarios.
For one scenario use `tools/test-walk.sh --scenario portal` or
`tools/test-walk.sh --scenario dig --full target/dig`. The third name is `settlement`.

For repeatable [performance comparisons](docs/performance.md), use a fixed map, seed and tick count.

The walk test uses a fixed seed and disables saves. It checks movement, map orientation, first-person
picking, placing a well, connecting it to headquarters and completing construction. It exits nonzero
on failure. In full mode it writes seven PNGs to `target/walk-test/`: `settlement-placement.png`,
`settlement-route.png`, `settlement-construction.png`, `settlement-wildlife.png`, `settlement-stock.png`,
`settlement-stock-map.png` and `settlement.png`.
Last it opens the stock from the headquarters on foot and sets stock targets with the panel's buttons, on foot
(`settlement-stock.png`) and on the map (`settlement-stock-map.png`).
To save the PNGs elsewhere, use `./tools/test-walk.sh --full DIR` or the shorthand `./tools/test-walk.sh DIR`.

The script then runs the restoration test (`--dig-test`, see [Restoration](docs/ruins.md#restoration)). The map view
leaves ruins undiscovered. On foot, looking at a distant ruin reveals it. Both views pick the same
landmark for restoration. The test selects the ruin from the map, connects its delivery flag
to headquarters and checks that the next tier uses the same flag. It checks the `?agent` state for
the discovery, the finished first tier and both portals.
Walking up to a second ruin finds it, and the restoration panel offers tier 2. It writes `dig-found.png`,
`dig-site.png` (the panel during repairs), `dig-post.png` (the panel with the next repair) and `dig.png`.
Last, for screenshots only, it shows the third stage's bill, part delivered, beside an ordinary
Bakery site, and writes them on the map (`dig-bills-map.png`) and in the walk (`dig-bills-walk.png`,
`dig-bills-walk-small.png`).

Last it runs the portal test (`--portal-test`, see [Restoration](docs/ruins.md#restoration)). It finishes tier 1 at
the ruin farthest from the headquarters, then on foot looks at the headquarters' arch, opens the travel menu
with E, clicks the ruin and lands on its landing; it checks the trip back is refused during the 600-tick
cooldown, runs the cooldown out and travels home. Each step asserts on the walker's `?agent` fields
(`atPortal`, `facingPortal`, `portalMenu`, `travelTargets`, `portalCooldown`). Besides the repairs it
checks the dormant crystal, lit oval and headquarters arch have baked. It captures the ruin notice in
`portal-found.png`, the dormant crystal before the first repair in `portal-dormant.png` and the site panel
during restoration in `portal-site.png`, then writes `portal-ruin-map.png` at the ruin, `portal-map.png` at
headquarters, `portal-home.png` (looking at the headquarters' arch), `portal-home-wide.png`,
`portal-home-close.png`, `portal-home-menu.png`, `portal-cooldown.png`, `portal-ruin.png`,
`portal-ruin-wide.png`, `portal-ruin-close.png`, `portal-ruin-menu.png` and `portal.png`.

Run `tools/blood test -k 'personal boat'` for the reward, shore, input and steering checks. To try the
crossing in a preview with the first repairs complete, run
`target/release/roadfolk --seed 2 --walk --look-at 17,6 --circle -90,1 --look-up -5 --dig-stage 1,4`.
Press **Q**, hold **W** across the water, then press **Q** at the far bank and keep walking.
The preview leaves your saves alone.

For a single `token-report` command across projects and worktrees, run
`tools/usage/install` (see [installation and project selection](tools/usage/README.md)).
The compatibility launcher `tools/token-report` still defaults to `--project roadfolk`.
It summarises agent token usage for this project from T3 Code's
database and Pi's transcripts, by provider and model, with the heaviest threads. Use `--since`,
`--by day|thread`, `--json`, or `--images` (slower) to see what images cost in Claude sessions.
The report always queries T3. It caches summaries of unchanged Pi and Claude
transcripts in `$XDG_CACHE_HOME/roadfolk/token-report/` (normally
`~/.cache/roadfolk/token-report/`). This private directory includes message IDs,
token counts and Pi titles derived from the first 55 characters of the
initial user message. It contains no image data or command logs. Delete it to clear saved summaries, or use
`--no-cache` to skip reading and writing them. Changing `--since` refreshes
the Claude image summaries. Tests run with `node --test tools/builder/token.test.mjs`.

### Before/after screenshots

On Linux, `tools/shots.sh capture`, `tools/variants` and `tools/test-walk.sh --full` use the same
cache as `tools/capture`. They reuse the [native release build](#release-builds) automatically.
Set `ROADFOLK_BIN` to select an existing executable instead.
Use an absolute path or a checkout-relative path such as `./target/release/roadfolk`.
Rebuild after source changes when using this override.

`tools/shots.sh capture DIR` renders the 1600×1000 reference set with seed 7 and UI scale 1:

- `demo.png`: settlement after 12,000 simulation ticks, zoom 2.8.
- `buildings.png` and `nature.png`: overhead lineups at zoom 1.5 and 2.8 respectively.
- `walk-lineup/`: four views each of the Mill, Bakery and Well.
- `walk-test/` contains the seven settlement frames listed above.

Select one or more groups with `--only demo buildings nature walk-lineup walk-test`.
For example, `tools/shots.sh capture target/portraits --only walk-lineup`
renders just the three building portraits. Pass tuning variants together to
`tools/variants` to render identical settings once while keeping each tile's label.

Compare on the same GPU and Mesa version. Captures use a fixed 60 Hz frame clock.
Capture needs a new or empty directory and prints one line per checked PNG.
To compare captures from two revisions, run the following command.

```sh
tools/shots.sh compare target/before target/after --out target/diffs
```

`compare` builds or reuses the [Blood comparison tool](apps/pngdiff/main.blood)
and reports missing files and pixel differences by relative path. For one pair,
run the tool directly.

```sh
tools/blood run pngdiff.main --release -- BASE.png NEW.png --out DIFF.png --threshold 0
```

Use non-interlaced 8-bit RGB or RGBA PNGs up to 40 million pixels. The report
counts changed pixels including alpha, gives the percentage and PSNR, and lists
the inclusive bounding box (left, top, right, bottom). Optional `--out` marks changed
pixels in magenta on a dimmed copy of the new image. Equal images produce no overlay.
Exit 0 means the changed percentage is within `--threshold` (default 0), 1 means it
exceeds the threshold, and 2 means invalid input or an error.

For [repeated comparisons](docs/performance.md#png-comparison), the directory
command reuses the same binary automatically. Set `PNGDIFF_BIN` to override it.

```sh
tools/build pngdiff.main pngdiff
target/release/pngdiff BASE.png NEW.png
tools/shots.sh compare target/before target/after
```

## Not in the POC yet
Ideas and planned features are [GitHub issues](https://github.com/RNGesus/roadfolk/issues), not documents in the repo.
The first-person plan is tracked in [#43](https://github.com/RNGesus/roadfolk/issues/43). Features split their gameplay,
art, and follow-up tracks into GitHub sub-issues under the parent feature issue so neither blocks the other. Proposals
that aren't agreed yet carry the `idea` label.
