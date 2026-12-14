# Live steering

Use this when a bug still needs a repro, the order or duration of inputs matters, or the behavior only appears in a browser or on a GPU. For a known seed, settled sequence or visual comparison, prefer a launch flag, `./tools/test-walk.sh` or the [screenshot tools](../README.md#beforeafter-screenshots). The browser runs on real time, not the capture clock.

**Prefer first person for new trials.** Use `&walk` to start on foot. The overhead map remains available with `F` or by omitting `walk`.

## Start a scout

In a trusted checkout, invoke `/skill:live-steer` in Pi with the suspected bug and a stopping condition. To select the cheap model for **just this run**, start `pi --model opencode-go/deepseek-v4.1-flash --thinking max`. No project model or thinking override is needed. Normal threads see only the skill description and path until it is selected. `pi --list-models deepseek-v4.1-flash` reports image input for OpenCode Go; a Pi print-mode PNG probe also identified a green shape. Use JSON for steering regardless: images are for visual evidence, not polling.

Prerequisites: the [browser build](../README.md#playing-in-the-browser-live-build) including `wasm32-unknown-unknown`, Python 3, Node 22+, agent-browser with Chromium, and ImageMagick for crops. Start at the repo root, in a shell that will keep the background process alive:

```sh
mkdir -p target/steer
python3 -I tools/web-dev.py --host 127.0.0.1 --port 8081 >/dev/null 2>&1 </dev/null & server=$!
name=roadfolk-$$
ab() { agent-browser --session "$name" "$@"; }
state() { node tools/game-state.mjs --session "$name" "$@"; }
base='http://127.0.0.1:8081/?demo&seed=7&agent'
walk_url='http://127.0.0.1:8081/?seed=7&walk&agent'
```

Wait for `curl -fsS http://127.0.0.1:8081/build.json` to show `ok:true`, `building:false` and a new build ID. Don't post the server log (private tuning key). The server rebuilds and reloads on edits; check the build ID again if a run resets. Use an isolated, fresh session so the first `open` sets GPU flags and any normal browser autosaves stay separate from the player's.

```sh
ab --args "--use-angle=gl-egl,--use-gl=angle,--ignore-gpu-blocklist" open "$walk_url"
state player --wait 'state.mode === "walk"' --timeout 30000
ab eval '(() => { const gl = document.querySelector("#glcanvas").getContext("webgl2"); return gl.getParameter(gl.getExtension("WEBGL_debug_renderer_info").UNMASKED_RENDERER_WEBGL); })()'
state buildings.0
```

Check for `radeonsi` on the AMD host before drawing GPU or timing conclusions. SwiftShader is software rendering. Keep the game tab active. To speed up, press `=` **with short waits between presses** and check `state speed` after each change. Rapid presses can be lost: four gave ×8 instead of ×16 in one trial. For example, from ×1: `ab press =; state speed --wait 'state.speed === 2'`.

## Snapshot contract

`window.roadfolk.state()` returns a fresh, JSON-serializable copy of the latest observation, initially `null` until the first frame. The plugin publishes at most four times a second, even while paused. Without `agent` there is no `window.roadfolk` or sampling. This is observation only: use ordinary browser input to play. There is no event log; fast transitions can be missed.

| Field | Meaning |
| --- | --- |
| `mode`, `panel` | `map`, `walk` or `menu`. Panels: `none`, `palette`, `stock`, `office`, or menu page `main`, `demos`, `new`, `load`, `save`, `options`. Menu data describes the underlying game or attract demo, not a seed preview. |
| `seed`, `tick`, `speed`, `paused` | Generated world seed as a decimal string (lossless u64, not the typed name), simulation ticks (20 per game second), speed multiplier and pause toggle. An in-game menu also freezes play. |
| `camera` or `player` | Map `{x,y,zoom}` in map world pixels and user zoom; walk `{x,y,heading,pitch,tile,facing}`. Walk `x,y` are ground units (18 per tile step), angles in radians. Heading from +x towards +y; positive pitch looks up. `tile` is the node underfoot; `facing` is the centre-screen pick (possibly a building, or `null` if nothing in reach). Both tiles use `[col,row]`. |
| `tool`, `hover`, `pin` | `inspect`, `flag`, `road` or a building kind; hovered tile and pinned issue tile, each `[column,row]` or `null`. |
| `hoverLegal`, `hoverReason` | Would a click place the selected building/flag, start a road at a flag, or draw a valid segment? False also for inspect, no tile, a menu, or clicking the start again (cancels). A short reason such as `needs medium site` or `no road path` accompanies false. |
| `sites` | Present with a building tool. Up to eight legal footprint centres `[col,row]`, on screen and outside the HUD. In first person, nearest player first, clear of the walker and pickable from here (six-step reach). Turn or move if empty. On the map, nearest camera first within a local search (12 steps around the approximate view centre); pan to retry. Empty in menus. Not a guarantee of road access, resources or staffing. |
| `roads` | `segments`, `flags`, `disconnected` (flags unreachable from HQ), and `start` (selected road-start tile or `null`). |
| `stock` | Nonzero warehouse totals keyed by ware, e.g. `Plank`, `Stone`, `Tools`. Missing means zero; excludes deliveries and workshop buffers. |
| `keepAll` | Wares with **Keep all** enabled, excluding always-unlimited Log, Plank and Stone. |
| `keepAllTargets` | While the stock panel is visible, clickable toggle centres by ware in viewport CSS pixels, e.g. `keepAllTargets.Bread` is `{x,y}`. Fixed and off-screen controls are omitted. |
| `produced` | Cumulative “made so far” totals by ware, **not** inventory. Missing means zero. Compare `produced.Bread`, `produced.Flour` and `produced.Water` across ticks; starting supplies don't count. |
| `buildings` | In world order: `kind`, `tile`, `status`; `connected:false` only when disconnected from HQ. `planned` waits for materials/a road, `building` has all materials. Both include `progress` (work fraction 0–1). Completed sites are `active` (storage/office), `working`, `idle` or `paused`. Planned/paused sites include a `reason`, e.g. `disconnected`, `materials`, `tools`, `stock target`, `inputs`, `output full` or `exhausted`. Completed buildings that consume wares have `inputs` (on-hand production wares including zeros; omitted for buildings without inputs, such as the HQ, Wells and Farms) and `output` (finished goods awaiting pickup, omitted when zero). For example `{"Flour":0,"Water":4}` identifies the Bakery's missing supply. Construction sites have neither field. |

`state [dotted.path]` prints JSON, including quoted strings. `--wait` takes a **trusted local JS boolean expression** with the whole `state` in scope, or a predicate like `s => s.tick > 20`. Never run code from a page. It polls about every 250 ms, then prints the matching snapshot. **With a dotted path it prints only that field once the predicate holds**: `state paused --wait '!state.paused'` prints `false`. Default timeout: 10000 ms. Invalid paths, timeouts and browser failures exit nonzero. Don't wait for an exact tick.

`node tools/game-state.mjs --session NAME --screen COL,ROW` (or `state --screen COL,ROW` above) queries `window.roadfolk.screen(col,row)` on the last sample. It prints `{"x":640,"y":431}` or `null` for off-screen, behind-camera or out-of-map targets, or in a menu. These are **viewport CSS pixels**, ready for `ab mouse move X Y`; don't multiply by devicePixelRatio. It projects the tile's ground point through the sampled walk camera or map view, including terrain height and staggered rows. Projection alone doesn't check occlusion, reach, HUD or legality. Move the mouse, confirm both the exact `hover` and `hoverLegal`, then click. After moving or turning wait for `player` or `camera` to change and project again. Use `--screen` separately from paths and `--wait`.

## Worked example: walk to a site, build a Well and connect it

Start with the session and `walk_url` above. `node tools/walk-to.mjs --session NAME COL,ROW [--run] [--within N] [--timeout ms]` uses short arrow and W presses (Shift with `--run`), reading `player` between corrections. It stops within one straight-line tile step by default; `--within 0` means stand on that tile. `--face COL,ROW` turns without moving. Both aim slightly down (pitch about −0.15 radians; −0.19 worked here), good for nearby ground and flags. Facing a bearing does **not** guarantee the centre ray hits that tile. Use `--screen`.

```sh
ab set viewport 1280 720
ab open "$walk_url"
state player --wait 'state.mode === "walk"' --timeout 30000   # tile [33,34]
ab press Space
state paused --wait 'state.paused'                       # walking and building still work
walk() { node tools/walk-to.mjs --session "$name" "$@"; }
walk 37,34 --run --within 0                              # six hex steps from HQ
ab press b
state panel --wait 'state.panel === "palette"'
click() { ab mouse down left && ab mouse up left; }
ab mouse move 221 229 && click                           # Well at default scale
state sites --wait 'state.tool === "Well" && state.panel === "none"'
site=$(state sites.0 | node -p 'JSON.parse(require("fs").readFileSync(0)).join(",")')
point_at() {
  xy=$(state --screen "$1" | node -p 'const {x,y} = JSON.parse(require("fs").readFileSync(0)); x + " " + y') &&
    ab mouse move $xy &&
    state hover --wait "state.tool === '$2' && state.hover?.join() === '$1' && state.hoverLegal"
}
point_at "$site" Well && click                           # [38,33] → (284,337) in one run
state buildings.1 --wait 'state.buildings[1]?.kind === "Well" && state.tool === "road" && !!state.roads.start'
state roads                                              # start was [39,34]
# Aim for HQ's flag, southeast of HQ, not the building itself.
gate=$(state buildings.0.tile | node -p 'const [x,y] = JSON.parse(require("fs").readFileSync(0)); [x+y%2,y+1].join(",")')
walk --face "$gate"
point_at "$gate" road && click                           # [32,33] → (655,290) in that run
state buildings.1 --wait 'state.roads.segments === 1 && state.roads.start === null && state.buildings[1]?.connected !== false'
ab press Space
state paused --wait '!state.paused'
```

Stop on a failed check. Timing changes the exact pose and available sites. If the site already shares a linked flag, skip the road. If `--screen` is `null`, turn or move closer; if `hover` differs, an obstacle may be in the way. Check `hoverReason` and try a different angle or site. The helper goes straight, not around obstacles: it prints the last player state and exits nonzero after about four seconds without progress or on timeout (default 30000 ms). Pick a clear intermediate waypoint and retry.

## Worked example: keep all Bread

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

## Worked example: build a Bakery and connect it

`?seed=7&agent` goes straight to a fresh map with HQ only, not the menu or demo. **Pause with Space while thinking**: tools and snapshots keep working. `B` toggles the palette; pick a building by left-clicking its icon (no building hotkey). The Food rows start with Fisher, Hunter, Well, Farm, Mill, then Bakery. At 1280×720 with default display scale, use `(221,229)` for Well, `(304,229)` for Farm, `(386,229)` for Mill and `(56,309)` for Bakery. The palette shrinks with the window, so set the viewport before opening or check the layout once. Always confirm `tool`.

```sh
ab set viewport 1280 720
ab open 'http://127.0.0.1:8081/?seed=7&agent'
state buildings --wait 'state.mode === "map"' --timeout 30000
ab press Space
state paused --wait 'state.paused'
ab press b
state panel --wait 'state.panel === "palette"'
click() { ab mouse down left && ab mouse up left; }
ab mouse move 56 309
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

Stop if a check fails; read `hover`, `hoverReason`, `panel` and `tool` before retrying. Every building's flag is southeast: `[col + (row % 2), row + 1]`. Placement on an existing connected flag needs no road. Otherwise click an existing linked flag to finish, or a legal intermediate tile to extend and check the new `roads.start`. `2` selects the road tool manually; click a flag to start. `1` places flags, including splits on roads. A connected site still needs deliveries and time. For bread, connect a Farm → Mill and a Well to supply the Bakery. Output can pause at a stock target; check `buildings` as well as cumulative production.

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

Take at most 10 screenshots per session and only at visual checkpoints. Crop to the issue. Report the URL, renderer, viewport, input sequence and durations, checkpoint states (tick and relevant fields), expected vs observed behavior and at most three cropped paths. Always clean up, including on failure:

```sh
ab close
kill "$server"  # only the server you started
```

## Preserve a repro

Minimize the sequence first. Replace waiting with `&warmup=12000`, camera motion with `&look-at=X,Y&zoom=2.8`, or starting orientation with `&walk&circle=90&look-up=10` where equivalent (launch angles are degrees). Try the same setup without `agent`. For example `?demo&seed=7&walk&warmup=12000` becomes `cargo run --release -p roadfolk -- --demo --seed 7 --walk --warmup 12000`. If a new flag is needed, hand the reduced case to the lead for the shared parser in `crates/game/src/args.rs` and a parser test.

For movement, picking or building regressions, translate the shortest inputs into `crates/game/src/walk/smoke.rs` using its existing move, aim, pick and click helpers. Assert the observed tile/route or progress transition, advancing fixed simulation ticks with a bound rather than wall time. Run `./tools/test-walk.sh` before and after the fix. Keep a browser-only repro as a URL and steps if native tests cannot exercise the cause.
