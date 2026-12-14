# Live steering

Use this when a bug still needs a repro, the order or duration of inputs matters, or the behavior only appears in a browser or on a GPU. For a known seed, settled sequence or visual comparison, prefer a launch flag, `./tools/test-walk.sh` or the [screenshot tools](../README.md#beforeafter-screenshots). The browser runs on real time, not the capture clock.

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
```

Wait for `curl -fsS http://127.0.0.1:8081/build.json` to show `ok:true`, `building:false` and a new build ID. Don't post the server log (private tuning key). The server rebuilds and reloads on edits; check the build ID again if a run resets. Use an isolated, fresh session so the first `open` sets GPU flags and any normal browser autosaves stay separate from the player's.

```sh
ab --args "--use-angle=gl-egl,--use-gl=angle,--ignore-gpu-blocklist" open "$base"
state --wait 'state.mode === "map"' --timeout 30000
ab eval '(() => { const gl = document.querySelector("#glcanvas").getContext("webgl2"); return gl.getParameter(gl.getExtension("WEBGL_debug_renderer_info").UNMASKED_RENDERER_WEBGL); })()'
state buildings.0
```

Check for `radeonsi` on the AMD host before drawing GPU or timing conclusions. SwiftShader is software rendering. Keep the game tab active.

## Snapshot contract

`window.roadfolk.state()` returns a fresh, JSON-serializable copy of the latest observation, initially `null` until the first frame. The plugin publishes at most four times a second, even while paused. Without `agent` there is no `window.roadfolk` or sampling. This is observation only: use ordinary browser input to play. There is no event log; fast transitions can be missed.

| Field | Meaning |
| --- | --- |
| `mode`, `panel` | `map`, `walk` or `menu`. Panels: `none`, `palette`, `stock`, `office`, or menu page `main`, `demos`, `new`, `load`, `save`, `options`. Menu data describes the underlying game or attract demo, not a seed preview. |
| `seed`, `tick`, `speed`, `paused` | Generated world seed as a decimal string (lossless u64, not the typed name), simulation ticks (20 per game second), speed multiplier and pause toggle. An in-game menu also freezes play. |
| `camera` or `player` | Map `{x,y,zoom}` in map world pixels and user zoom; walk `{x,y,heading,pitch}` in ground units (18 per tile step), angles in radians. Heading from +x towards +y; positive pitch looks up. These are **not** screen or tile coordinates. |
| `tool`, `hover`, `pin` | `inspect`, `flag`, `road` or a building kind; hovered tile and pinned issue tile, each `[column,row]` or `null`. |
| `roads` | `segments`, `flags`, `disconnected` (flags unreachable from HQ), and `start` (selected road-start tile or `null`). |
| `stock` | Nonzero warehouse totals keyed by ware, e.g. `Plank`, `Stone`, `Tools`. Missing means zero; excludes deliveries and workshop buffers. |
| `buildings` | In world order: `kind`, `tile`, `status`; `connected:false` only when disconnected from HQ. `planned` waits for materials/a road, `building` has all materials. Both include `progress` (work fraction 0–1). Completed sites are `active` (storage/office), `working`, `idle` or `paused`. Planned/paused sites include a `reason`, e.g. `disconnected`, `materials`, `tools`, `stock target`, `inputs`, `output full` or `exhausted`. |

`state [dotted.path]` prints JSON, including quoted strings. `--wait` takes a **trusted local JS boolean expression** with the whole `state` in scope, or a predicate like `s => s.tick > 20`. Never run code from a page. It polls about every 250 ms, then prints the matching snapshot or selected field. Default timeout: 10000 ms. Invalid paths, timeouts and browser failures exit nonzero. Don't wait for an exact tick.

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
