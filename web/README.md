# Roadfolk Blood browser host

From the repository root, run `tools/web-dev` and open the printed URL.
Try `/?demo=economy&walk=1`. The launcher watches `pkg/`, `apps/`, `web/`, `assets/`,
`workspace.blood`, `package.blood` and `package.lock`. It publishes `native.wasm` with a gzip sidecar
and updates `build.json` for reloads. A failed compile preserves the previous module.
The private tuning link opens `/tune.html`. The server also serves the page at `/tune`
and reads `assets/tune.txt` directly. A game opened with `?tune` fetches that file twice a second
and hands each change to the module through `roadfolk_asset`, so the sliders show without a reload.

For a static build run `tools/web-dev --once` and serve `target/web/` over HTTPS
or on loopback. Alternatively serve the checkout root and visit `/web/` after building. In that
layout the host fetches `/target/web/native.wasm` and `/assets/`. The only accepted
variant is `native`, which is also the default.

## Startup and recovery

The browser game needs a secure context, a hardware WebGPU adapter and enough
memory for the scene. The host claims one `webgpu` canvas. Old `backend=auto`,
`backend=webgpu` and `backend=webgl2` links use this path and keep their game
arguments. Unknown values still produce an error. Recovery links discard the
obsolete selector and preserve observation only when `agent` was present.

| What happened | What the player can do |
| --- | --- |
| Startup failed, or a read-only capture stopped | Check HTTPS or localhost, browser support, graphics acceleration and drivers. Retry the same launch explicitly. |
| Device loss between calls during play | The game processes queued input and Quit without drawing. A confirmed quit autosave offers **Continue from autosave** on a fresh page. |
| Storage rejected the write, or Quit trapped | A warning and a link to the main menu leave earlier slots available. |
| A protected slot prevented a write, or a live call trapped | **Load a save** opens the Load menu. Changes since the last save may be lost. |

Recovery Continue checks a digest of the saved bytes in browser storage and
loads that specific autosave. A changed or missing slot leaves the Load menu
open. Ordinary Continue still uses the newest slot. No live recovery URL
contains the launch seed, warmup or scene options. A refresh on the error
screen opens a menu, and the development watcher leaves live recovery alone.
If a later refresh changes the autosave, the old recovery link opens Load
and explains why. The host reads trap details from memory without calling
a failed instance again.

[Download and restore saves](../docs/save-migrations.md#transfer-a-browser-save)
at `saves.html`. This page can list and download slots even on an old HTTP
origin, with no WebGPU or Wasm. Only an explicit import loads Wasm to run
the normal save decoder. See [measurements and limitations](../docs/webgpu/README.md).

Keep `gpu/` and the generated `gpu-version.js` beside the published host and Wasm.
The source copy of that module exports `null`. The build replaces it with a
fingerprint so a static package can live even at `/web/` without being
mistaken for a source checkout. Rebuild after editing the sources,
including when serving the checkout at `/web/`.

## Frontend contract

Use Blood 0.0.26 with `--target wasm32-unknown-unknown --emit cdylib`. The entry
package needs `common: Link { ld_flags: ["--allow-undefined", "--export-memory"] }`
in its FFI manifest. The only permitted imports are the functions implemented by
the platform and browser bridge in module `env`. The host uses exported `memory`,
`blood_alloc`, `blood_free`, `__blood_last_trap_ptr` and, when present,
`__wasm_call_ctors` (once). A slice below expands to two i32 values, pointer and
element count. Pointers are byte addresses. A u64 is an i64 in Wasm and a BigInt
in JavaScript, including opaque handles whose high bit is set.

| Blood export in call order | Behavior |
| --- | --- |
| `roadfolk_create() -> u64` | Create the state, typically with `std.hot.box_new`. Zero signals failure. |
| `roadfolk_asset(id: u64, name: [u8], data: [u8]) -> i32` | Called once per file before opening. With `?tune` also called with a newer `assets/tune.txt` between frames, which replaces the last. Copy or decode both borrowed slices before return. Return 1 on success, 0 on failure. |
| `roadfolk_open(id: u64, width: u32, height: u32, dpi: f32, argv: [u8], recover: u32) -> i32` | Open the window. Pass 0 for ordinary launches, 1 to load the verified autosave or 2 to explain a stale link on Load. Return 1 for play, 2 for a read-only scene or 0 on failure. |
| `roadfolk_ready(id: u64) -> i32` | Finish opening after the host obtains the cropped mill bounds. Return 1 on success. |
| `roadfolk_frame(id: u64, now_ns: u64) -> i32` | Advance and present one frame. Return 1 to continue, 0 to close or a negative value on failure. |
| `roadfolk_close(id: u64)` | Close the context and release the handle, including after a rejected asset or open. |

Asset names are UTF-8 paths in order, `assets/walk-settlers.png`, `assets/walk-animals.png`,
`assets/wares.png`, `assets/tune.txt`. With `?lineup` the host also sends the paintings that the
sheet shows, `assets/buildings/sprites/illustrated/*.png`: those of `kinds` (all building paintings
except the mill when `kinds` is omitted, with shared paintings for trades that reuse one) or of
`nature`, and none for `animals` or `kinds=DigSite`. One that can't be fetched is left out, and
the sheet says so. The argv slice holds UTF-8 strings separated by
NUL bytes with no trailing NUL or executable name. An empty slice means no arguments.
The host strips `variant`, `backend` and `agent` and translates `walk=1` to the bare flag `--walk`.
All borrowed slices expire when the export returns.

The saves page calls `roadfolk_valid_save(bytes: [u8]) -> i32` in a separate
instance with every host operation disabled. A return value of 1 means the
game decoded the file. The decoder cannot access the player's slots.

Use `Context.poll_events` for all input including resize and close via
`rf_poll_events`. Coordinates and dimensions are framebuffer pixels. The agent API converts
them to CSS pixels. The browser controls vsync through requestAnimationFrame.

The WebGPU host starts two kinds of metadata reads. The still mill needs four crop
coordinates before `roadfolk_ready`. The next input needs one bit per texel for new
pickable silhouettes. Wait between calls with only JS-owned memory in flight. A page
can deliver Quit synchronously while a mask is pending. The separate snapshot pool
for IndexedDB never delays a game frame waiting for a particular model.

The comparison harness also calls `roadfolk_loading` for progress, `roadfolk_catalogue`
on a disposable session for offline timings, and `roadfolk_placements` for atlas verification.
The normal host never calls these three exports.

## Optional browser imports

Use these names with `extern service`. Lengths and status codes return i32. A take
operation returns 1 for a successful copy or 0 for missing data or insufficient space.

- `rf_web_storage_read(key: [u8]) -> i32` caches a slot and returns its length or -1.
  `rf_web_storage_take(mut out: [u8]) -> i32` consumes it. Keys are UTF-8, prefixed
  with `roadfolk/` in localStorage. Values are base64.
- `rf_web_storage_write(key: [u8], data: [u8]) -> i32` and
  `rf_web_storage_remove(key: [u8]) -> i32` return 1 on success.
- `rf_web_bake_enabled(path: [u8]) -> u32` tests the `bakes/models`, `bakes/figures`
  or `bakes/writable` capability. For a cache file it also reports whether a
  prefetched or late record is already known, to avoid a redundant snapshot.
  `rf_web_bake_read(path: [u8]) -> i32` returns the
  prefetched length or -1. `rf_web_bake_take(mut out: [u8]) -> u32` consumes it.
  `rf_web_bake_write(path: [u8], data: [u8])` queues a best-effort write.
- The clipboard of `platform.Context` (`rf_clipboard_set` and `rf_clipboard_get`) is the desktop's and
  does nothing here, as a page gets pasted text by an event.
  `rf_web_copy_text(text: [u8])`, `rf_web_paste_len() -> i32` (0 if empty),
  `rf_web_paste_take(mut out: [u8]) -> i32` use UTF-8.
- `rf_web_agent_enabled() -> u32`, `rf_web_agent_requests() -> u32` (read and clear
  save bit 1 and full snapshot bit 2), `rf_web_agent_focus(mut out: [i32]) -> i32`
  (number of entries or -1) implement the opt-in `?agent` observer.
- `rf_web_saved(meta: [u8], data: [u8])` takes UTF-8 JSON metadata and raw world bytes.
  `rf_web_snapshot(json: [u8], @ptr positions: [f32], cols: u32, rows: u32, ox: f32, oy: f32, scale: f32)`
  takes UTF-8 JSON and an interleaved array of x,y positions in row-major order.
  The positions pointer has no length argument. Supply two floats per tile.

## Baked sprites

Only staged play uses the cache. After the first frame the page hashes the actual
Wasm and loaded assets, including tuning. These inputs identify the Blood-rendered
figures. Models additionally require an identifiable adapter, browser version,
the renderer module fingerprint and
the actual text of all seven WGSL files. A driver change invisible to the browser
can go undetected. The storage index includes version and slot.

Read-ahead follows model and figure order independently. A missing, late or
invalid entry costs a normal bake; the first jobs (often the HQ and a few walkers)
may already be underway when storage opens. The page never waits or replaces an
active job. Wasm verifies the slot checksum and decoded dimensions, layers and
metadata before using the usual atlas upload and repack paths. Corrupt records
are replaced on a successful bake. A failed write disables writes for that page.

The ready window holds at most 32 MiB, plus one outstanding range per stream
(up to four buildings, 32 nature entries or 128 figures). Pending writes are
limited to 48 MiB. WebGPU uses at most three active snapshot transfers within a
24 MiB staging pool. The fixed slots bound persisted payloads across builds at
288 MiB for models (32 × 8 MiB and 64 × 512 KiB), plus 60 MiB for
shared figures (640 × 96 KiB), or 348 MiB total. Storage is allocated only for written records.
On opening the version 1 store the game attempts to remove retired model keys
0–95. It keeps figures at 96–735 and WebGPU models at 736–831. A new build
can still require a new bake when the version digest changes.
No map state, atlas coordinates, live mills or world-specific ruins are stored.

## Verification

Run `node web/test_abi.mjs` with Node 22.7+ and Blood 0.0.26.
With no arguments this runs the ABI checks, bake cache, GPU, recovery and all
game scenarios. To run just the affected checks from the checkout root, use

```sh
node web/test_abi.mjs --list
node web/test_abi.mjs -k gpu
node web/test_abi.mjs -k lineup:missing
node web/test_abi.mjs -k capture:screenshot
node web/test_game.mjs -k lineup:
```

Both runners prefer an exact name, then match a case-sensitive substring.
An empty or unmatched filter fails. Listing builds nothing. Only `abi` and
`recovery` need the probe, and only game cases need the release Wasm module.
The ABI checks match imports against the Blood declarations and native C
implementation and exercise the shipped WebGPU platform with a mock device.

Local runs reuse `target/abi/probe.wasm` when the probe, [workspace generator](../tools/builder/probe.blood),
platform and sim sources, manifests, lockfile, toolchain and module still match.
On a miss, the generator copies the packages into a temporary workspace
and builds a debug probe against their normal platform API. It removes the
workspace even on failure. Linked worktrees share the [verified build](../README.md#release-builds).
CI always builds the probe. Use `ROADFOLK_BUILD_CACHE=0 node web/test_abi.mjs`
to force fresh local builds of the probe and game.

The game workers run last and use the same cached release module as
`tools/web-dev`. Run `node web/test_game.mjs` for just those scenarios. Set `ROADFOLK_WASM` to test a specific build instead.
CI builds the game once and passes the published module to the tests. Captures and
benchmarks must leave `localStorage` alone, `?lineup` must show the comparison sheet with its
paintings, and `?tune` must reach a running game and that sheet's digs.

When several of `walkCapture`, `capture:screenshot` and `capture:benchmark` run
together, the first worker builds the CPU figure catalogue. The other workers
receive copies of its packed figures for the same Wasm bytes. They check that
all slots were read without a rewrite. Each worker still starts its own game
and checks its own saves. The staged `sampling` test also consumes this bank, or
starts cold and shares its partial figure bank between the two schedules when run
alone. It still bakes the models from scratch twice, checks the grain upload frames
and compares final slots. The cache lasts one command and never touches browser storage.

For hardware checks, use the [WebGPU runner](../docs/webgpu/README.md#reproduce).
It rejects hidden pages, unverified devices and unexpected contexts.
