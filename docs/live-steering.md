# Live steering

Use this when a bug still needs a repro, the order or duration of inputs matters, or the behavior only appears in a browser or on a GPU. For a known seed, settled sequence or visual comparison, prefer a launch flag, `./tools/test-walk.sh` (add `--full` for screenshots) or the [screenshot tools](../README.md#beforeafter-screenshots). The browser runs on real time, not the capture clock.

**Prefer first person for new trials.** Use `&walk` to start on foot. The overhead map remains available with `F` or by omitting `walk`.

## Start a scout

In a trusted checkout, invoke `/skill:live-steer` in Pi with the suspected bug and a stopping condition. To select the cheap model for **just this run**, start `pi --model opencode-go/deepseek-v4.1-flash --thinking max`. No project model or thinking override is needed. Normal threads see only the skill description and path until it is selected. `pi --list-models deepseek-v4.1-flash` reports image input for OpenCode Go; a Pi print-mode PNG probe also identified a green shape. Use JSON for steering regardless: images are for visual evidence, not polling.

Prerequisites: the [browser build](../README.md#playing-in-the-browser-live-build) including `wasm32-unknown-unknown`, Node 22.7+, agent-browser with Chromium, and ImageMagick for crops. Start at the repo root, in a shell that will keep the background process alive:

```sh
mkdir -p target/steer
tools/web-dev --host 127.0.0.1 --port 8081 >/dev/null 2>&1 </dev/null & server=$!
name=roadfolk-$$
ab() { agent-browser --session "$name" "$@"; }
state() { node tools/game-state.mjs --session "$name" "$@"; }
base='http://127.0.0.1:8081/?demo&seed=7&agent'
walk_url='http://127.0.0.1:8081/?seed=7&walk&agent'
```

Wait for `curl -fsS http://127.0.0.1:8081/build.json` to show `ok:true`, `building:false` and a new build ID. Don't post the server log (private tuning key). The server rebuilds and reloads on edits; check the build ID again if a run resets. Use an isolated, fresh session so the first `open` sets GPU flags and any normal browser autosaves stay separate from the player's.

```sh
ab --args "--use-angle=gl-egl,--use-gl=angle,--ignore-gpu-blocklist,--enable-unsafe-webgpu,--enable-features=Vulkan,--use-vulkan=native" open "$walk_url"
state player --wait 'state.mode === "walk"' --timeout 30000
ab eval 'document.querySelector("#game").dataset.backend'
state buildings.0
```

Expect `webgpu`. A canvas alone does not identify the adapter.
The flags above are for local testing on the Linux host. Use the
[hardware runner](webgpu/README.md#reproduce) for WebGPU timings and adapter checks.
Keep the game tab active. To speed up, press `=` **with short waits between presses** and check `state speed` after each change. Rapid presses can be lost: four gave ×8 instead of ×16 in one trial. For example, from ×1: `ab press =; state speed --wait 'state.speed === 2'`.

## Snapshot contract

`window.roadfolk.state()` returns a fresh, JSON-serializable copy of the latest observation, initially `null` until the first frame. The plugin publishes at most four times a second, even while paused. Without `agent` there is no `window.roadfolk` or sampling. This is observation only: use ordinary browser input to play. There is no event log; fast transitions can be missed.

Two more calls ask the game for something and return a promise that the next frame answers (agent-browser `eval` awaits it). Each only sets a request bit in the page; the game reads and clears the bits once a frame, after that frame's simulation steps, so an answer always holds whole ticks. Both work while paused or in a menu, and fail after 10 s if no frame runs (hidden tab, stopped game).

- `window.roadfolk.fullState()`: a snapshot like `state()` plus `roads.paths` (below). Use `state --full`.
- `window.roadfolk.save()`: `{tick, seed, buildings, roads, flags, size, base64}`, where `base64` is the world exactly as `sim::World::to_bytes` writes it, the same bytes a save slot holds after its metadata. It never touches save slots or localStorage. Use `tools/export-save.mjs` (see [Export the world](#export-the-world-and-replay-it-headlessly)).

| Field | Meaning |
| --- | --- |
| `mode`, `panel` | `map`, `walk`, `sail` or `menu`. Panels: `none`, `palette`, `stock`, `office`, `site` (the building inspector, including restoration), `survey` (a flag or mineral sign), `travel` (the portal travel menu), or menu page `main`, `demos`, `new`, `load`, `save`, `options`. Menu data describes the underlying game or attract demo, not a seed preview. |
| `seed`, `mapSize`, `tick`, `speed`, `paused` | Generated world seed as a decimal string (lossless u64, not the typed name), the map's side in tiles (64, 96 or 128; columns and rows run from 0 to `mapSize - 1`), simulation ticks (20 per game second), speed multiplier and pause toggle. An in-game menu also freezes play. |
| `roads.boats` | Present when there are water routes. Each has `from` (building flag), `to`, `planks`, `progress` in work ticks, `ready`, current `tile`, `cargo` (ware or null), and `passengerJob` (destination building tile or null). |
| `hasBoat`, `player.boatAction` | A completed quay sets `hasBoat` in all views. In first person, `boatAction` gives the available **Q** action (`launch`, `land` or `null`). In `sail` mode, steer with the usual movement and look controls. The player still has a pose, but `walking` is false and walking routes, stands and the walk grid are unavailable. |
| `camera` or `player` | Map `{x,y,zoom}` in map world pixels and user zoom; walk `{x,y,heading,pitch,tile,facing}`. Walk `x,y` are ground units (18 per tile step), angles in radians. Heading from +x towards +y; positive pitch looks up. `tile` is the node underfoot; `facing` is the centre-screen pick (possibly a building, or `null` if nothing in reach). Both tiles use `[col,row]`. Walk also gives `region` (index into `regions`), `notice` (the region whose name notice is on screen, or `null`), `foundNotice` (index into `ruins` while its "Found" notice is on screen, else `null`), `facingRuin` (index into `ruins` when `facing` is on a ruin's footprint, else `null`), `walking` (a movement key W, A, S or D is held), `atPortal` (index into `portals` of the open portal within two steps, nearest first, else `null`), `facingPortal` (`atPortal` while the view is aimed at that portal, so E would open the menu once `portalCooldown` is 0, else `null`) and `portalMenu` (the travel menu is open). |
| `regions` | Under `?agent` only, in world order: `{id,kind,name,anchor}`, where `id` is the index the `region` fields use, `kind` one of `Seat`, `Lakeshore`, `Highland`, `Woodland`, `Meadow`, and `anchor` the tile the name was generated for. In walk mode each also has `near`: the first tile, in walking order from the player, whose neighbours all lie in that region, or `null` when none can be reached from here. |
| `ruins` | Under `?agent` only, in world order: `{kind,title,tile,radius,region}`, where `title` is the generated name, `tile` the centre, `radius` the footprint in steps and `region` the index of the region the ruin belongs to and is named after (usually, but not always, the region holding `tile`). Each has `found` (the player has seen it on foot) and, once restoration begins, `dig`: `{site,tier,done}`, the automatic supply yard tile, the tier it works on or last finished (1–3) and whether that tier is finished. For the `DigSite` tool, `sites[].tile` in the walk and the legal hover refer to the landmark centre. Match `dig.site` to `buildings[].tile` for the yard and read that building’s `gate` for deliveries. In walk mode each also has `view`: `{stand,pitch}`, the reachable stand nearest the player in walking order, `radius`+1 or +2 steps from `tile`, from which facing `tile` at `pitch` points the centre-screen pick at the ruin from anywhere on the stand; `null` when none can be reached from here. `near` and `view` cost one walk-graph search per snapshot; the lists themselves are built once per world. |
| `portals`, `portalCooldown` | Under `?agent` only: `{kind,tile,arch,landing}` for each portal, `kind` `Headquarters` (first, once any ruin has a portal) or `Ruin` (a ruin whose tier 1 is finished), in world order. `tile` is the headquarters' or the ruin's centre tile, `arch` the reserved approach tile (the model and aim point sit less than one step from it towards `tile`) and `landing` where a trip to this portal arrives (`null` when nothing is clear, and the portal can't be travelled to). Empty until the first repair is done. `portalCooldown` is the shared cooldown left in ticks (0 when travel is ready, 600 just after a trip). See [Portals](ruins.md#restoration). |
| `travelTargets` | While the travel menu is open (`panel` `travel`): `{portal,x,y}` for each destination that can be picked, where `portal` indexes `portals` and `x,y` is the row's centre in viewport CSS pixels. |
| `priorityTargets` | The open inspector gives button centres in viewport CSS pixels keyed by `Low`, `Normal` and `High`. Construction sites and operating consumers include the current `priority` in `buildings`. |
| `postDigTarget` | While the restoration panel offers the next repair: the button's centre `{x,y}` in viewport CSS pixels. |
| `prospectTarget` | The centre of **Send prospector** in viewport CSS pixels when available in a flag panel. |
| `prospectors`, `signs` | Present while any expedition or sign exists. Each worker has `flag`, `tile`, `phase` (road, walking, testing or returning) and `remainingTicks` for field work. Each sign has `tile`, `mineral` and `grade` (0 empty, 1 small, 2 medium, 3 large). Try `?seed=7&demo=prospecting&agent`. |
| `tool`, `hover`, `pin` | The tool is `inspect`, `flag`, `road`, `demolish`, `draft` or a building kind. The hovered tile and pinned issue tile are each `[column,row]` or `null`. |
| `hoverLegal`, `hoverReason` | Would a click place the selected building/flag, start or draw a road, or select a removable target? False also for inspect, no tile, a menu, or clicking the start again (cancels). A short reason such as `needs medium site`, `Ruins are permanent` or `no road path` accompanies false. |
| `draft` | With a plan in hand (**P** in the walk after choosing a building): `{kind,site,problem}`. `site` is the tile where it was put down or `null`. `problem` is why **Enter** would build nothing, or empty. Until a click sets the site, `hoverLegal` and `hoverReason` say the same for the hovered tile. |
| `confirmingRemoval` | With **3 Remove** (`demolish`), true after the first click on an eligible target. Check the hover again before confirming. Clicking the same building, road or flag a second time removes it. Moving off the target or pressing Escape cancels. Removing a standalone flag also removes its incident roads. |
| `sites` | With a building tool in **walk** mode: up to 32 `{tile:[col,row],stand:[col,row]}` pairs within 12 hex steps, nearest player first in **all directions**. Each footprint is legal and clear, with a reachable stand from which a pick ray hits the tile. The delivery flag either joins the HQ network on placement or has a legal road path around the new footprint to a linked flag with a reachable stand. This is a snapshot, not a reservation: e.g. a farmer can claim a tile on your way there. Move, don't just turn, if empty. **Map** mode keeps up to eight on-screen `[col,row]` pairs outside the HUD, nearest camera first in a local 12-step search. Empty in menus. No road check on the map. Neither mode guarantees resources or staffing. With the **flag tool in walk mode** (`1`), `sites` lists up to 32 road tiles where a flag would split an existing road, `{tile,stand,road:[[col,row],[col,row]]}`, nearest first within 12 steps; `road` gives the flags at that road's ends. Stands use the same pick ray and aim points as building sites. Not listed on the map. |
| `focus`, `openSites` | Set by `window.roadfolk.focus({near:[col,row], to:[[col,row], ...]})` (at most 31 targets; `null` clears it), which the helpers use. The next snapshots echo `focus` and list walk `sites` within 12 steps of `near` instead of the player, nearest `near` first, up to 64 for buildings and flag splits when focused (up to 32 without focus). Building sites then add `gate` (the site's flag), `room` for Farms (free grass 2–4 steps away for fields) and, when a road could link the flag to one of `to`, `roadLen` (steps, 0 when the flag lands on a target or splits a road between two targets) and `linkTo` (that target). The road is searched like the game's, around the new footprint. With the flag tool `openSites` lists up to 32 open tiles (not on a road) where a new flag may stand, `{tile,stand,free[,roadLen,linkTo]}`, nearest `near` first; `free` counts neighbours open to a road. Stands use the same pick ray. The focus only changes what the snapshot lists; it never changes the world. |
| `congestion` | Flags holding 6 or more goods (capacity 8), busiest first: `{tile,goods,waiting}`, where `waiting` counts carriers queued with a good for a free slot. Empty when traffic flows. Split a long road at such a flag to add carriers. |
| `buildTargets`, `roadTargets`, `roadTarget`, `roadFallback`, `roadMissing` | In walk mode with the palette open, `buildTargets.Farm` etc. are clickable viewport CSS points. With a road started, `roadTargets` lists connected flags with a legal road path from the start and a reachable viewpoint, as `{tile,stand}`: any reachable focus `to` flags first (up to 31, in focus order), followed by up to 16 other nearby connected flags nearest by hex distance. Any focus `to` flags that can't be used appear in `roadMissing` as `{tile,reason}` (`no flag`, `not linked`, `road start`, `no road path` or `no viewpoint`). `roadTarget` and `roadFallback` are its first two entries. Each is absent if unavailable. |
| `roads` | `segments`, `flags`, `disconnected` (flags unreachable from HQ), and `start` (selected road-start tile or `null`). With `--full` (`fullState()`) only, `paths` lists every segment in world order as `{ends:[[col,row],[col,row]],path:[[col,row],...]}`: its two flag tiles and every tile from the first to the second, inclusive. It can be large, so plain `state` omits it. |
| `stock` | Warehouse totals keyed by ware for all wares (including zeros), e.g. `Plank`, `Stone`, `Tools`; excludes deliveries and workshop buffers. |
| `keepAll` | Wares with **Keep all** enabled, excluding always-unlimited Log, Plank and Stone. |
| `keepAllTargets` | While the stock panel is visible, clickable toggle centres by ware in viewport CSS pixels, e.g. `keepAllTargets.Bread` is `{x,y}`. Fixed and off-screen controls are omitted. |
| `stockTargets` | Each ware's stock target, the number of it the warehouses together may hold before its producers pause: 0–99, or `null` while **Keep all** is on. Log, Plank and Stone are always unlimited and omitted. |
| `stockDownTargets`, `stockUpTargets` | While the stock panel is visible, the centres of each ware's target `-` and `+` buttons, in viewport CSS pixels like `keepAllTargets`. A click changes the target by 1 (10 with Shift held). A button is omitted while it would change nothing: at 0 or 99, while Keep all is on, or off-screen. |
| `podPlan` | Under `?agent` only: the bread-chain pods `sim::pods` picked for this world (see [the recipe](#bread-chain-economy)). While planning, `{ready:false,stage,search,done,of,plannedAt}` (`stage` is `hubs`, `pairs` or `trials`; `search` is the search under way). Then `{ready:true,fits,plannedAt}`, plus `reason` when `fits` is false; when a layout was built it also has `search` (which search found the plan) and `hq`, `farms`, `pods` (two `{hub,trunk,bakery,mill,millFlag,well,farms}` with tiles as `[col,row]`), `cost` and `stock` (`Plank`, `Stone`, `Tools`), `streaks` (the best streak from each trial start) and `tried` (layouts trialled). If planning fails without building a layout, it is `{ready:true,fits:false,reason,plannedAt}` with no `search`. It is planned once per world, from the first frame outside a menu; `plannedAt` is that tick. |
| `produced` | Cumulative “made so far” totals by ware, **not** inventory. All wares are present with numeric totals including zeros. Compare `produced.Bread`, `produced.Flour` and `produced.Water` across ticks; starting supplies don't count. |
| `buildings` | In world order: `kind`, `tile`, `status`; `connected:false` only when disconnected from HQ. `planned` waits for materials/a road, `building` has all materials. Both include `progress` (work fraction 0–1). Completed sites are `active` (storage/office), `working`, `idle` or `paused`. Planned/paused sites include a `reason`, e.g. `disconnected`, `materials`, `worker on the road` (its worker walks in from a warehouse; `recruitAt` is the tile they stand on), `tools` (no connected warehouse has a tool for the worker), `worker` (no connected warehouse to send one), `stock target`, `inputs`, `output full` or `exhausted`. Completed buildings that consume wares have `inputs` (on-hand production wares including zeros; omitted for buildings without inputs, such as the HQ, Wells and Farms) and `output` (finished goods awaiting pickup, omitted when zero). For example `{"Flour":0,"Water":4}` identifies the Bakery's missing supply. Construction sites have neither field. |

`state [dotted.path] [--full]` prints JSON, including quoted strings. `--full` reads `fullState()` instead of the latest sample, on each poll; e.g. `state roads --full`. `--wait` takes a **trusted local JS boolean expression** with the whole `state` in scope, or a predicate like `s => s.tick > 20`. Never run code from a page. It polls about every 250 ms, then prints the matching snapshot. **With a dotted path it prints only that field once the predicate holds**: `state paused --wait '!state.paused'` prints `false`. Default timeout: 10000 ms. Invalid paths, timeouts and browser failures exit nonzero. Don't wait for an exact tick.

`node tools/game-state.mjs --session NAME --screen COL,ROW` (or `state --screen COL,ROW` above) queries `window.roadfolk.screen(col,row)` on the last sample. It prints `{"x":640,"y":431}` or `null` for off-screen, behind-camera or out-of-map targets, or in a menu. These are **viewport CSS pixels**, ready for `ab mouse move X Y`; don't multiply by devicePixelRatio. It projects the tile's ground point through the sampled walk camera or map view, including terrain height and staggered rows.

On foot, for tiles within six steps, the game tries several whole pixels. It starts a quarter step inside the near edge of the tile, then tries the centre and the rest of a ring. The first pixel that the current tool's ray maps to the requested tile wins. Inspect, Restore and Remove see the visible stonework. A wall can hide one part of a nearby tile while leaving another in reach. Road, Flag and ordinary building tools keep their usual ground targets.

If all candidates miss, the result falls back to the projected tile centre. Projection alone doesn't check occlusion, reach, HUD or legality. Move the mouse, confirm both the exact `hover` and `hoverLegal`, then click. After moving or turning wait for `player` or `camera` to change and project again. Use `--screen` separately from paths and `--wait`.

## First person: place and connect

Start with the session and `walk_url` above. **Place large buildings (especially Farms) first**, before roads and smaller sites fill the HQ ring. `?seed=7&walk&agent` starts **unpaused at ×1**. Check `paused` and `speed` before changing either.

```sh
place() { node tools/place.mjs --session "$name" "$@" --connect; }
state paused                  # false
state speed                   # 1
place Farm
ab press =; state speed --wait 'state.speed === 2'   # optional: let construction run faster
place Bakery --near 31,29
place Mill
place Well
state roads
state buildings
```

`node tools/place.mjs --session NAME KIND [--near COL,ROW] [--connect | --connect-to COL,ROW] [--spread N] [--split] [--no-pause]` (or `KIND --pod N [--split] [--no-pause]`, see [the bread-chain recipe](#bread-chain-economy)) **pauses a running game for the call** (Space) and resumes it afterwards, also on failure, SIGINT or SIGTERM. A game you paused stays paused. `--no-pause` leaves the clock alone. At ×16 farmers sow fields faster than a walk to the stand, so keep the pause unless you are timing something. Walking, turning, hover and snapshots all work while paused. It then opens the palette, selects the named kind, takes the nearest listed site to the player or to `--near` (a preference, **not** a required tile; with a focus the sites are listed round that tile, so it can be anywhere the walk reaches), walks, faces, checks the exact hover and legality, clicks and verifies the new building. If a site goes stale or its hover misses or times out, it reads fresh sites and tries a different tile (up to three sites total); with `--pod` it only ever tries the planned tile. With `--connect` it uses `roadTarget` if needed, tries one different reachable linked flag on failure, and checks the building is linked and the road selection finished. Without it, a disconnected building leaves its flag selected for manual drawing.

Options for planned layouts:

- `--connect-to COL,ROW` links the building to **that** flag with a real road (instead of `--connect`, which takes any linked flag). It only takes sites whose `roadLen` to it is known, never one whose own flag would be that tile. Farms prefer room for fields (12 or more free tiles where any site has them) and short even roads; other kinds take the shortest road, then the site nearest `--near` (default: the flag). If no site can reach the flag, it joins the flag's branch instead (flags whose way to the HQ passes it, never a Bakery flag; `viaBranch:true`). It fails without clicking if neither works.
- `--spread N` prefers sites at least N steps from buildings of the same kind and falls back to the other listed sites.
- `--pod N` takes the building's tile and flag from `podPlan` for pod 1 or 2 (Bakery, Mill and Well round the hub, Farms round the Mill's flag with `--spread 4`, the next planned Farm first) and replaces `--near`, `--connect-to`, `--connect` and `--spread`. It fails without clicking unless the planned tile is listed with a road to its flag or that flag's branch, and adds `pod` and `planned` to the result.
- `--split` (with `--connect-to`) splits the new road into 2–3 step segments with the flag tool, as `place-flag.mjs` does; a tile that can't take a flag lengthens a segment, and a segment no tile can split stays as it is (listed in `unsplit` as `[from, to, steps]`). A missed hover is aimed again once, then planned around.

Ties in distance (common on the hex grid) go to the lower row, then the lower column, so the same call on the same world picks the same site.

One JSON result, e.g. `{"kind":"Farm","site":[27,29],"stand":[27,31],"connected":true,"flag":[28,30],"connectedTo":[31,28],"roadLen":4,"splits":[[30,29]],"distanceToNear":4,"pausedForCall":true,"elapsedMs":14016}`. `flag` is the building's flag, `connectedTo` the flag its new road ends at (null without a road), `roadLen` the road's steps, `splits` the flags `--split` added and `distanceToNear` the steps from `--near`. `pausedForCall` means it paused and resumed the game. A failed resume is added to `reason`. When it retries, `retries` lists each skipped tile and reason. All attempts share one time budget. On failure expect a nonzero exit and `reason`; stop and check `buildings` before retrying. `connected:null` means placement wasn't verified. If placement succeeded but linking failed, the building **remains** (`connected:false`); the helper cancels road selection, not the building. Press `2`, click its delivery flag, then use `roadTarget` to finish manually. Time budget about 30 s (60 s with `--connect-to`); allow cleanup to finish rather than killing a call mid-click.

### Split a busy road

`node tools/place-flag.mjs --session NAME [COL,ROW | --busiest | --new --near COL,ROW [--connect-to COL,ROW [--split]] | --new --pod N [--split] | --split-road COL,ROW --to COL,ROW] [--no-pause]` places one flag with ordinary input: a split of an existing road or, with `--new`, a standalone hub flag. It pauses like `place.mjs`, then presses `1` and reads the flag `sites`. It walks to the stand, faces the tile, checks the exact hover, `hoverLegal` and that the tile is still listed, clicks once, and checks that `roads.flags` and `roads.segments` each rose by one. Then it presses Escape to go back to inspect and resumes. Choosing:

- `COL,ROW` lists the split sites round that tile (through the focus) and takes the nearest. It is a preference, not a required tile; `flag` and `distanceToNear` say where the flag went.
- `--split-road COL,ROW --to COL,ROW` splits an existing road between two flags the same way, following flags an earlier split left on it. Use it with a result's `flag` and `connectedTo` when a `--split` stopped part-way (its `reason` says why; `splits` lists the flags it did place). Running it again on a finished road does nothing.
- `--new --near COL,ROW` places a flag on open ground near the tile, preferring tiles with at least four free neighbours (a trunk and three spurs), and checks that `roads.flags` rose by one and `roads.segments` didn't change. With `--connect-to COL,ROW` it only takes tiles with a road to that flag, then presses `2`, starts a road at the new flag and ends it at the target (through `roadTargets`). `--split` splits that road into 2–3 step segments.
- `--new --pod N` places pod N's planned hub from `podPlan` and draws its trunk to the HQ flag, as `--new --near HUB --connect-to HQ` would, but only on the planned tile.
- `--busiest` takes the first `congestion` flag that has listed sites on its roads. It tries the longest such road (most listed splits) first, starting from that road's middle. If no site is listed within 12 steps, it walks to within 3 steps of the busiest flag and looks again. It fails without pressing `1` if `congestion` is empty.
- With neither, it takes the nearest listed site.

A stale site, missed hover or illegal tile is retried on a different listed tile, three tiles at most, within about 34 s (45 s with `--new`, plus 30 s for the road). A click that doesn't split a road is never repeated. One JSON line, e.g. `{"site":[34,38],"stand":[34,36],"road":[[33,36],[35,41]],"flags":9,"segments":8,"flag":[34,38],"connectedTo":null,"roadLen":null,"splits":[],"pausedForCall":true,"elapsedMs":6120}` (`--new` adds `free`, and with `--connect-to` fills `connectedTo`, `roadLen` and `splits`), plus `busiest` (the chosen `congestion` entry) and `retries` when they apply. It exits nonzero with `reason` on failure.

### Map shots during a first-person trial

`node tools/map-shot.mjs --session NAME --out PATH.png [--around COL,ROW --radius N] [--width PX]` takes one cropped picture of the overhead map and then returns to first person. **In a first-person trial never press F yourself; a map shot is the one exception.** Use it every 5 real minutes and at the end of a trial. It only observes: it never left-clicks and never places anything in map mode. In order, it:

1. records the walk pose (`tile`, `facing`, `heading`, `pitch`);
2. presses F and waits until `mode` is `map`;
3. frames the area. The default is every building plus 2 tiles, at least radius 4; `--around` with `--radius` (default 8) overrides it. It centres the area with right drags and zooms with wheel notches over the screen centre until the area fits in the view (HUD bars may overlap the crop edges);
4. takes an agent-browser screenshot, crops it to the area with ImageMagick and scales it to at most `--width` (1000) px;
5. presses F again, waits for `walk` and compares the pose.

F re-enters the walk south of the spot the map looked at, not where you stood. When the tile, heading or pitch differs, it walks back with `walk-to.mjs` and turns to the recorded heading and pitch (`restoredBy:"walk-to"`). It fails if the tile or angles aren't restored within 0.1 rad. `facingMatched` reports separately whether the centre-screen pick is the same tile. Example result: `{"out":"target/steer/map-05.png","around":[33,31],"radius":5,"zoom":1.32,"crop":{...},"size":"1000x700","pose":{"recorded":{...},"afterF":{...},"restoredBy":"walk-to","final":{...},"matched":true,"facingMatched":true},"elapsedMs":9800}`. Map shots count toward the 10-screenshot limit only when you read them; read them as crops.

### Manual walking and picking

`node tools/walk-to.mjs --session NAME COL,ROW [--run] [--within N] [--timeout ms]` follows a shortest path using arrow and W presses (Shift with `--run`). It heads for the furthest path tile it can reach in a straight line, along a hex direction or 30° between two (where the graph has those diagonal edges), and replans after each observation; presses last up to 1.2 s, or 2.4 s along a straight run of 3 steps or more. It stops within one straight-line tile step by default; `--within 0` means stand on that tile. A blocked destination may still have a reachable neighbour within range. No path fails immediately. After 2 s without progress it backs off once (S) and replans. A further 4 s stall or a timeout (default 30000 ms, or 2 s per step of the first route plus 10 s when that is longer: about 130 s across a 60-step detour) prints the last player state and exits nonzero. `--face COL,ROW --heading RAD [--pitch RAD]` turns to an exact recorded pose instead of towards the tile. The read-only `window.roadfolk.walkGrid()` returns a copy of the last walk graph or `null` outside walk mode. Each `[row][col]` mask has outgoing bits 0–5 for E, SE, SW, W, NW, NE, and bits 6–11 for the diagonals two steps out 30° between each of those and the next (E–SE, SE–SW, …, NE–E). A diagonal runs along the border of the two tiles it passes, half a step from their centres, so it slips between two trunks or rocks the walk can pass too (seed 33's Shrine of Osdora lies behind such a belt). Routes are shortest by length, a diagonal counting √3 steps. Centres and points along edges use walk collision checks: every half unit near building and ruin walls. The edges leaving the player's own spot replay the sliding movement itself, so a corner the walker would push into isn't planned. Key timing can still drift.

`node tools/walk-to.mjs --session NAME --ruin N` walks to ruin N's `view.stand`, faces its tile at the view's pitch (then three nearby pitches if the pick misses) and prints `{ruin,title,stand,looking,onStand,player}`; `--region N` walks to region N's `near` tile and prints `{region,name,near,entered,player}`. Both read the view once, from where you stand, and fail at once with `No reachable viewpoint` or `No reachable tile` when the snapshot has `null`.

To use a `sites` entry or `roadTarget` yourself:

1. Walk to `stand` with `--run --within 0`. Then use `node tools/walk-to.mjs --session NAME --face COL,ROW` on **tile**, not stand. This turns in place and aims slightly down. The centre ray need not hit the tile.
2. Run `state --screen COL,ROW` for the tile, move to the returned CSS point and wait for matching `hover` and `hoverLegal:true`. A changing world or an imprecise stop can invalidate a previously good angle; check `hoverReason` before retrying.
3. Click with `ab mouse down left && ab mouse up left`, then verify `buildings` and `roads.start`. Repeat for the road if needed.

## Worked example: keep all Bread, or set a stock target

Open the demo map (`$base`) with the inspect tool. Click an active headquarters or storehouse to open
the same stock panel as `I`. Project the building tile, but use the toggle's CSS point directly.
The shell helpers below use Node to extract coordinates from the sampled JSON.

```sh
ab set viewport 1280 720
ab open "$base"
state buildings.0 --wait 'state.mode === "map" && state.tool === "inspect" && state.buildings[0].kind === "Headquarters"' --timeout 30000
hq=$(state buildings.0.tile | node -p 'JSON.parse(require("fs").readFileSync(0)).join(",")')
move_to() {
  xy=$(node -p 'const {x,y} = JSON.parse(require("fs").readFileSync(0)); x + " " + y') && ab mouse move $xy
}
click() { ab mouse down left && ab mouse up left; }
state --screen "$hq" | move_to
state hover --wait "state.hover?.join() === '$hq'" && click
state keepAllTargets.Bread --wait 'state.panel === "stock" && !state.keepAll.includes("Bread")' | move_to && click
state keepAll --wait 'state.keepAll.includes("Bread")'    # ["Bread"]
```

To set a number instead, click `-` or `+` once per step and wait for each to land before the next:

```sh
state stockUpTargets.Fish --wait 'state.panel === "stock" && state.stockTargets.Fish === 16' | move_to && click
state stockTargets.Fish --wait 'state.stockTargets.Fish === 17'    # 17
```

## Worked example: build a Bakery and connect it

`?seed=7&agent` goes straight to a fresh map with HQ only, not the menu or demo. **Pause with Space while thinking**: tools and snapshots keep working. `B` toggles the palette; pick a building by left-clicking its icon (no building hotkey). The Food rows start with Fisher, Soy gatherer, Well, Farm, Mill, then Bakery, Soybean farm, Tofu press and Brewery. The gatherer appears as `WildSoybeanGatherer` in the game state. At 1280×720 with default display scale, use `(306,221)` for Well, `(422,221)` for Farm, `(538,221)` for Mill and `(73,306)` for Bakery. The palette shrinks with the window, so set the viewport before opening or check the layout once. Always confirm `tool`.

```sh
ab set viewport 1280 720
ab open 'http://127.0.0.1:8081/?seed=7&agent'
state buildings --wait 'state.mode === "map"' --timeout 30000
ab press Space
state paused --wait 'state.paused'
ab press b
state panel --wait 'state.panel === "palette"'
click() { ab mouse down left && ab mouse up left; }
ab mouse move 73 306
click
state sites --wait 'state.tool === "Bakery" && state.panel === "none"'
state sites.0                  # [32,34] in this run; use your result below
state --screen 32,34           # {"x":640,"y":431}
ab mouse move 640 431
state --wait 'state.hover?.join() === "32,34" && state.tool === "Bakery" && state.hoverLegal' && click
state --wait 'state.buildings[1]?.kind === "Bakery" && state.tool === "road" && !!state.roads.start'
# The new flag [32,35] is already selected. Aim at HQ's flag, not the building.
state --screen 32,33           # {"x":666,"y":399}
ab mouse move 666 399
state --wait 'state.hover?.join() === "32,33" && state.tool === "road" && state.hoverLegal' && click
state --wait 'state.roads.segments === 1 && state.roads.start === null && state.buildings[1]?.connected !== false'
ab press Space
state paused --wait '!state.paused'
```

Stop if a check fails; read `hover`, `hoverReason`, `panel` and `tool` before retrying. A dig or Harbour reports its delivery flag as `gate` on both the walk site and the placed building. Other new buildings in the palette use the southeast neighbour `[col + (row % 2), row + 1]`. Placement on an existing connected flag needs no road. Otherwise click an existing linked flag to finish, or a legal intermediate tile to extend and check the new `roads.start`. `2` selects the road tool manually; click a flag to start. `1` places flags, including splits on roads. A connected site still needs deliveries and time. For bread, connect a Farm → Mill and a Well to supply the Bakery. Output can pause at a stock target; check `buildings` as well as cumulative production.

## Worked example: walk, then look up

```sh
ab open "$base&walk"
state player --wait 'state.mode === "walk"' --timeout 30000
x=$(state player.x)
pitch=$(state player.pitch)
ab batch --bail <<'JSON'
[["keydown","w"],["wait","2000"],["keyup","w"]]
JSON
state player --wait "state.player.x !== $x" --timeout 5000
ab screenshot target/steer/in.png
magick target/steer/in.png -crop 640x380+320+80 +repage target/steer/walk.png
ab batch --bail <<'JSON'
[["keydown","ArrowUp"],["wait","2000"],["keyup","ArrowUp"]]
JSON
state player --wait "state.player.pitch > $pitch" --timeout 5000
```

W moves forward; ArrowUp raises the gaze. One run ended at `(592.1523,-512.8191)` with pitch `1.3`. Use the 2 s waits for **input duration only**. Wait for milestones by state, e.g. for the demo Well to finish construction:

```sh
state buildings --wait 'state.buildings.some(b => b.kind === "Well" && b.progress === undefined)' --timeout 180000
```

Exact checks are assertions, not classifier questions. For a fuzzy judgment only, with permission to send sanitized data to Jev, pipe the smallest relevant JSON into the shared [advisory checker](agent-routing-pilot.md#jev-patch-preflight):

```sh
state buildings | node tools/jev-ask.mjs 'Does the settlement look broadly productive?' \
  'A mix of trades are working across the settlement.' \
  'Work is limited to isolated sites amid stalled or unfinished trades.'
```

Arguments are question, true criterion, false criterion. `{"status":"advisory","p":0.72}` is an example probability of yes, not a verdict. `{"status":"unavailable"}` means no usable answer. Never send secrets, logs, source or arbitrary page text. No Jev access is needed for steering.

Take at most 10 screenshots per session and only at visual checkpoints. Crop to the issue. Report the URL, renderer, viewport, input sequence and durations, checkpoint states (tick and relevant fields), expected vs observed behavior and at most three cropped paths. Always clean up, including on failure. **Before closing the browser at the end of any trial**, keep the final world and state, so a failed trial can be replayed without the browser:

```sh
node tools/export-save.mjs --session "$name" --out target/steer/final.rfworld
state --full > target/steer/final-state.json
ab close
kill "$server"  # only the server you started
```

## Goal trials

A goal trial gives a scout a fixed amount of real time (usually 15 minutes) to reach a goal stated in game terms, such as "two Bakeries working without pause for 6,000 ticks" or "visit every ruin and region". The lead writes the brief and checks the result from the sampler's CSV, not from the scout's report. The trials below are worked examples; a new trial follows the same shape. Every brief says:

- **URL and mode.** For example `?seed=20&walk&agent` with the WebGPU canvas confirmed. First-person trials allow F only inside `map-shot.mjs`.
- **Goal and pass rule,** checked against exact state by a sampler report, never by eye or by Jev.
- **Sampler or tracker.** Don't write one. `tools/sample.mjs` samples once per real second into a CSV, in the background (`&`), stopped with `kill`; `--report CSV` prints the pass check as one JSON line. Buildings mode (the default) follows one building kind; `--track player` follows the walker.
- **Map shots.** One at 5 and 10 real minutes and one at the end (`map-05.png`, `map-10.png`, `map-end.png`), with [`map-shot.mjs`](#map-shots-during-a-first-person-trial).
- **Jev check per map shot (advisory).** Pipe only the few fields the question needs to `jev-ask.mjs` with a yes/no question (each example names them). Record `p` in `jev.csv`. Never decide pass or fail from it; report where it disagrees with the exact state.
- **Budget.** Aim for under 60 tool calls: chain commands that need no judgment, and don't write offline planners. Take at most 10 screenshots in total.
- **End.** Stop the sampler, save `state --full` to `final-state.json`, export with `export-save.mjs` to `final.rfworld`, take the end map shot, then close the browser and the server.
- **Report.** The `--report` JSON and the outcome against the pass rule, a timeline, the relevant final state, every problem with its exact command and output, the Jev table, artifact paths, and counts of tool calls and failed tool calls.

### Bread chain (economy)

**Goal:** two Bakeries running without a pause for 6,000 ticks on `?seed=N&walk&agent`, for any seed whose plan fits. **Pass rule:** `node tools/sample.mjs --report target/steer/bread.csv` gives a `strict` or `unpaused` stretch with `pass:true` (below). **Keep all** only on the final product (Bread): Keep all on intermediates removes the stock-target back-pressure and floods the roads. **Jev per map shot:** pipe tick, buildings (`kind`, `tile`, `status`, `reason`, `inputs`), `congestion`, the relevant stock and produced counts, and ask e.g. "Is the economy flowing?".

Each Bakery gets its own pod, a hub flag with a 2–4 step trunk road to the HQ flag and short spurs:

```text
2–5 Farms ─► Mill ─► Hub flag ─(trunk)─► HQ flag
                      │    ▲
             Bakery (leaf)  Well (leaf)
```

Every road is split into 2–3 step segments (a 2-step segment carries 4.2 goods per 100 ticks, a 3-step one 2.8). The Bakery is a dead end off its hub, so no other goods pass its flag. The mix (2 Bakeries, 2 Mills, 2 Wells, 7 Farms) costs 33 Plank and 29 Stone of the starting 40 and 30, plus 9 of the 16 Tools: there is no material for an eighth Farm or a second try. Seven Farms grow a little less grain than two Bakeries use, so the streak lives on buffered grain and the exact tiles matter. About half of all hub pairs fail, and no simple measure of the layout tells which. Farms with little free grass round them (field room) grow least, and on cramped maps the split of the seven Farms between the two Mills decides whether any layout passes.

**The game picks the tiles.** Under `?agent` the game plans the pods with `sim::pods`, the same code [pods_tests.blood](../pkg/sim/pods_tests.blood) runs headlessly, from the world at the first frame outside a menu (`plannedAt`). It takes hubs within 6 steps of the HQ flag with a 2–4 step trunk and four free sides, pairs hubs on different sides of the HQ whose trunks share no road, and ranks the pairs by field room round the Mills, then by haul. It then builds up to six of them on copies of the world (Keep all Bread, starting 0, 100, 300, 400, 600 and 800 ticks after `plannedAt`) and keeps the first whose Bakeries both run for 6,000 ticks within 20,000 from every start. That is search 0, with 4 Farms round pod 1's Mill and 3 round pod 2's. Only if it finds no layout that passes does the planner search again with the Farms split 3+4 (search 1), then 2+5 (search 2), skipping layouts it already tried; `podPlan.search` says which search it is on or which one found the plan. A map search 0 covers keeps its plan. Planning is spread over frames and takes a few seconds of play, longer when it goes on to later searches; `podPlan.ready` turns true when it ends. Without `?agent` nothing is planned and the game is unchanged.

`--pod N` (pod 1 or 2) makes `place-flag.mjs --new` and `place.mjs` read the tiles from `podPlan`: the hub, then the Bakery, Mill and Well round it, then each Farm round its Mill's flag in plan order. Each call places its building on the planned tile or fails without clicking, and every result says `"pod":N,"planned":true`. A missed hover on a planned tile, or on the flag a road ends at, is aimed at again from the tile's far side, then from a third side. If the planned tile isn't listed (the world has drifted from the plan), it stops with `the map differs from podPlan`. **Buildings can't be moved later**, so stop at the first failure and report it. After a result with a `reason`, check `state buildings`. With no building at its `site`, nothing was placed and the same command may be run once more. With the building there but `"connected":false`, only the road failed: don't rerun the call; draw the road from its `flag` to `connectedTo` by hand (see Manual walking and picking) and check `roads.disconnected` is 0.

Run each command once and read its JSON before the next. Keep the game paused from the first seconds of play until everything is placed: the trials cover placement 0–800 ticks after `plannedAt`.

1. Pause, read the plan and keep all Bread (and nothing else):
   ```sh
   ab press Space; state paused --wait 'state.paused'
   state podPlan --wait 'state.podPlan?.ready' --timeout 60000
   ab press i; state keepAllTargets.Bread --wait 'state.panel === "stock"'   # {"x":X,"y":Y}
   ab mouse move X Y; ab mouse down left; ab mouse up left
   state keepAll --wait 'state.keepAll.includes("Bread")'; ab press i
   ```
   With `"fits":false` **place nothing**: report the seed and `reason`, and pick another seed. The reasons are `no two hubs on different sides leave sites for all thirteen buildings, with the seven Farms split 4+3, 3+4 or 2+5`, `no layout kept both Bakeries running in the headless trials with seven Farms split 4+3, 3+4 or 2+5, and the start stock's Stone allows no more Farms: pick another seed`, and `the start stock doesn't cover the buildings`. An eighth Farm would need 32 Stone of the 30, and the tools have no Quarry variant. With `"fits":true`, `farms` is 7, split between the pods as `pods[0].farms` and `pods[1].farms` list them, and `cost` is what the buildings take from `stock`.
2. Pod 1, its hub and three spurs:
   ```sh
   node tools/place-flag.mjs --session "$name" --new --pod 1 --split
   for kind in Bakery Mill Well; do node tools/place.mjs --session "$name" $kind --pod 1 --split || break; done
   ```
3. Pod 2 the same way with `--pod 2`.
4. Pod 1's Farms round its Mill, then pod 2's, one call per planned tile (4+3, 3+4 or 2+5):
   ```sh
   for pod in 1 2; do
     n=$(state podPlan.pods.$((pod - 1)).farms.length)
     for i in $(seq "$n"); do node tools/place.mjs --session "$name" Farm --pod $pod --split || break 2; done
   done
   ```
   A call after the pod's last planned Farm fails with `planned Farms are all placed` and places nothing.
   Far Farms join the Mill's branch (`viaBranch:true`, `connectedTo` another flag behind the Mill), as they did in the trials.
5. Check: every call exited 0 with `planned:true` and no `reason`; `state buildings` lists 2 Bakery, 2 Mill, 2 Well and 7 Farm, and `state roads.disconnected` is 0. If a `--split` stopped part-way, run `node tools/place-flag.mjs --session "$name" --split-road FLAG --to CONNECTEDTO` with that result's fields. `unsplit` segments are expected (no tile can take a flag).
6. Export the world (`export-save.mjs`) if you want to replay the exact run headlessly. Then unpause and go to ×16 one step at a time: `ab press Space`, then `ab press =; state speed --wait 'state.speed === 2'`, and the same for 4, 8 and 16.
7. Let it run until both Bakeries have gone 6,000 ticks without `paused` (`working`, or `idle` between loaves); at ×16 that is about 20 s of real time, starting near tick 3,000.

**Sampler (buildings mode).** Start it before step 1 with `node tools/sample.mjs --session "$name" --out target/steer/bread.csv &` (defaults: `--kind Bakery --count 2 --ware Bread --interval 1000`) and stop it with `kill`. It appends one CSV row per real second: tick, mode, paused, speed, then tile, status, reason and inputs of each connected building of that kind, then the produced count. `node tools/sample.mjs --report target/steer/bread.csv [--need 6000]` prints the longest `strict` stretch (every building `working` in walk samples, game unpaused) and the longest `unpaused` one (no building `paused`; `idle` between two cycles counts as running), each with `from`, `to`, `span`, the produced `rise` and `pass`, plus sample counts by mode. Report both.

Seed 7 worked example (`podPlan` at tick 0, one layout tried, streaks 6000 from all six starts):

| | hub (trunk) | Bakery | Mill (flag) | Well | Farms |
| --- | --- | --- | --- | --- | --- |
| pod 1 | 31,34 (2) | 30,35 | 29,34 (29,35) | 29,32 | 26,32 · 34,44 · 22,27 · 28,29 |
| pod 2 | 36,35 (4) | 35,36 | 36,31 (37,32) | 35,32 | 40,30 · 46,26 · 48,33 |

[pods_tests.blood](../pkg/sim/pods_tests.blood) checks that the planner picks this seed 7 layout, that all six trials reach 6,000 ticks, and that the build recipe follows it from a later start. Run it with `blood test pkg/sim/pods_tests.blood`. The survey of seeds 1–60 was made with the Rust version, before the port, and has no Blood test. Of the 31 maps in seeds 1–60, 25 fit and pass (21 from search 0, seeds 32 and 52 from search 1, seeds 36 and 60 from search 2). Seeds 42 and 48 build candidate layouts, but none passes the trials (best streaks 972 and 707 ticks). Seeds 1, 12, 22 and 34 get no plan: no two hubs on different sides leave sites for all thirteen buildings, with the seven Farms split 4+3, 3+4 or 2+5.

One run on `?seed=20&walk&agent` on the iGPU (paused at tick 10, plan ready about 9 s after load) took 15 placement calls after the Keep all step, all on planned tiles, and about 4 real minutes; pod 2's Mill needed the far-side look (`retries`). Sampling at ×16 saw both Bakeries unpaused from tick 8,245 to 14,297, and the world exported before unpausing replays headlessly with both Bakeries running from tick 3,226 to the end of the replay at tick 20,010.

### Explorer (first person)

**Goal:** on `?seed=N&walk&agent`, enter every region the snapshot lists under `regions` and, for every ruin under `ruins`, reach it and look at it. Nothing is built; leave the clock as it starts. **Reached** means the player's tile within the ruin's `radius` + 2 steps of its `tile`; **looked at** means `player.facingRuin` is the ruin's index (the centre-screen pick lands on the ruin or its footprint). **Pass rule:** `node tools/sample.mjs --report target/steer/explore.csv` gives `pass:true`: `regions.missing` is empty and every `ruins.list` entry has `reached` and `lookedAt`. Stay on foot throughout the trial. Report `stalls.longest` as well.

1. Start the tracker right after the walk is up, then read the lists once:
   ```sh
   node tools/sample.mjs --session "$name" --track player --out target/steer/explore.csv & tracker=$!
   state regions; state ruins
   ```
   Each region is `{id,kind,name,anchor,near}` and each ruin `{kind,title,tile,radius,region,view}`; `region` and the `player` fields `region`, `notice` and `facingRuin` are indices into these lists. `near` (a tile well inside the region) and `view` (`{stand,pitch}`: a stand within `radius` + 2 steps from which that pitch looks at the ruin) are the nearest the walk graph reaches **from where you stand now**, so they change as you walk; `null` means none can be reached from here. The seat is entered at the start.
2. Plan a round trip once from the ruin tiles: nearest first, sweeping round the map. A ruin usually stands in its own region (`region`), but not always: seed 20's Shrine of Wendoden stands in the Randara Heights, far from Wendoden Woods. So after the ruins, read the tracker's missing regions and walk into each with `--region`.
3. For each ruin: `node tools/walk-to.mjs --session "$name" --ruin I`. It reads the ruin's `view` once, runs to the stand, faces the ruin at the view's pitch (then at three nearby pitches if the pick misses) and prints `{ruin,title,stand,looking,onStand,player}`. Take the one cropped screenshot of the trial at a ruin right after its call (a screenshot of the canvas, cropped to the ruin).
4. For each region not yet entered (the tracker CSV's `region` column, or `player.region` on the way): `node tools/walk-to.mjs --session "$name" --region I` runs to its `near` tile and prints `{region,name,near,entered,player}`. The region notice shows for about 3 s on entering (`player.notice`).
5. On a nonzero exit read the JSON line: `No reachable viewpoint`/`No reachable tile` means the walk graph has no way there from here; walk towards it (`walk-to.mjs COL,ROW --run --within 3`) and try again once. `Blocked` or `Timed out` carry the last `player` state: report the tile and try the call once more.
6. Map shots at 5 and 10 minutes while the tour lasts and at the end, `--around` the HQ with `--radius 20` (the whole tour). **Jev per map shot:** pipe `{tick, player:{tile,region}, regions:{total, entered}, ruins:{total, visited}}` (the totals and the region and ruin indices so far, from `--report`) and ask e.g. "Is the tour on track to visit every landmark?". Without the totals Jev can't tell a finished tour from a short one: a complete seed 33 tour scored 0.32 when they were left out.
7. End: `kill "$tracker"`, then `node tools/sample.mjs --report target/steer/explore.csv` and the usual end steps.

`node tools/sample.mjs --session NAME --track player [--out target/steer/explore.csv] [--interval 1000]` writes one row per real second: `ms` (wall clock since it started; walking goes on while paused), `tick`, `mode`, `paused`, `speed`, `tile`, `region`, `notice`, `facing`, `facing_ruin`, `near_ruin` (the first ruin reached from that tile), `walking` (a movement key held) and `heading`. On its first sample it writes the regions and ruins (names, tiles, radii, without views) to `explore.landmarks.json` beside the CSV. `node tools/sample.mjs --report target/steer/explore.csv [--stall 3]` prints `regions` (`entered` with each one's first `tick` and `ms`, `missing`), `ruins` (`list` with each ruin's first `reached` and `lookedAt`), `stalls` (runs of walk samples on one tile with a movement key held for at least `--stall` seconds, longest first) and `pass`. Map-mode samples count for nothing. Sailing samples appear under `modes.sail`, give no exploration credit and disqualify the walking-only trial.

Example, seed 20 from a fresh walk on the iGPU (2026-12-15): five ruins of four kinds and six regions. Ruins in the order 3, 1, 4, 2, 0, then `--region 5`: the Stones of Torja from 31,42 in 16 s; the Tower of Randara from 51,48 in 72 s (a 60-step detour north round the Randara Heights); the Shrine of Wendoden from 50,46 in 5 s; the Shrine of Arrona from 44,19 in 52 s; the Beacon of Belmara from 28,11 in 19 s; Wendoden Woods at 16,10 in 13 s. Every call ended `looking` or `entered`, the tour took 3 min 23 s and 6 calls, and the report gave `pass:true` with no stall. The end map shot (`--around 33,34 --radius 20`) took 49 s, most of it walking back to the pose. Allow 10 minutes for the tour, map shots and end steps.

## Export the world and replay it headlessly

`node tools/export-save.mjs --session NAME --out PATH [--timeout ms]` calls `window.roadfolk.save()`, checks the reply, writes the decoded bytes to `PATH` (creating its directory) and prints one JSON line, e.g. `{"path":"target/steer/final.rfworld","tick":5120,"seed":"7","size":9876,"buildings":4,"roads":3,"flags":4}`. The counts come from the same frame as the bytes. It exits nonzero with a reason without `?agent` or if no frame answers. The file is the plain world format, also used by `fixtures/saves/*.rfworld`; it has no camera, walk pose or game settings.

The game replays it off screen. A save slot is the same bytes after a short header, so add one and load the slot from a scratch folder:

```sh
saves=$(mktemp -d)
{ printf 'RFSAVE1\nname=Replay\n\0'; cat target/steer/final.rfworld; } > "$saves/autosave.sav"
ROADFOLK_SAVE_DIR="$saves" target/release/roadfolk --continue --warmup 2400 --screenshot target/steer/replay.png
```

It runs `--warmup` ticks (1,200 are one game minute), then about three more while it draws, and prints the final tick and checksum. The world continues exactly as the live one would have without further input. This needs a GPU, or `--allow-software`. Nothing prints the flags and input buffers of a saved world yet; for those, read `state --full` before you export.

To keep a repro, copy the file to `fixtures/saves/` and add a `check_fixture` test for it in [save_tests.blood](../pkg/sim/save_tests.blood). `blood test pkg/sim/save_tests.blood` then loads it, plays 300 ticks and compares the counts and checksum with the file's line in `fixtures/saves/checksums.txt`. For a new file, wrap `line` in `dbg(…)` there once: the failing test then prints the line to add. To assert on the problem itself, load the file with `World.from_bytes` in the same test file.

## Preserve a repro

Minimize the sequence first. Replace waiting with `&warmup=12000`, camera motion with `&look-at=X,Y&zoom=2.8`, or starting orientation with `&walk&circle=90&look-up=10` where equivalent (launch angles are degrees). Try the same setup without `agent`. For example `?demo&seed=7&walk&warmup=12000` becomes `target/release/roadfolk --demo --seed 7 --walk --warmup 12000`. If a new flag is needed, hand the reduced case to the lead for the shared parser in `pkg/contracts/args.blood` and a parser test.

For movement, picking or building regressions, translate the shortest inputs into `pkg/walk/smoke.blood` using its existing move, aim, pick and click helpers. Assert the observed tile/route or progress transition, advancing fixed simulation ticks with a bound rather than wall time. Run `./tools/test-walk.sh` before and after the fix. Keep a browser-only repro as a URL and steps if native tests cannot exercise the cause.
