# What if Roadfolk kept sprite baking on the GPU?

**Historical report for #182.** See the [bounded readback follow-up](pipeline.md)
for the current runner, GL control, driver-dependent sky lookup and measurements.

**Keep WebGL 2.** This is a follow-up to [#125](https://github.com/RNGesus/roadfolk/issues/125)
and [the single-pass probe](https://github.com/RNGesus/roadfolk/pull/127), not a new game backend.
The [experiment](../../tools/resident/) runs separately on localhost. No changes to the game,
its normal web build, native GLES, dependencies or toolchain.

On Blood 0.0.25 the 95-model batch took **38% less time** with a same-device consumer.
Sending the result to the actual game took **9% more time** than using GL throughout.
The decision gates apply to a path that can replace the existing one:

| Gate | Result |
| --- | --- |
| ≥30% shorter full bake | Only the isolated resident path clears this; hybrid fails. |
| ≥20% shorter browser startup | Fails for first frame and art-ready time. Resident has no game startup. |
| No visual regression | Not established. Visible shading change and non-identical material and ID bytes. |
| No meaningful steady-state regression | None observed in the two fixed-camera samples. Loading hitches got worse. |
| WebGL 2 fallback | Confirmed: without the Vulkan/WebGPU flags, hybrid Well returned `fallback`, rendered by Radeon GL. |

**No migration.** The next useful control would be pipelined GL reads or a bounded queue of
final WebGPU sprites, with identical per-frame work limits. Investigate lighting and tag
differences before expanding any renderer work.

## What runs

[build.py](../../tools/resident/build.py) copies the Blood workspace to a temporary directory,
adds a small set of imports, and builds **one** release Wasm for all arms. The substitutions
are version-specific and fail if their anchors change. The same `nativeweb` creates the world,
loads the game assets, generates the real indexed meshes, fits all 26 cameras, assembles the
sprite metadata and computes ground shadows (`sunlight.Shade.bake`). The browser runner uses
`web/host.js`'s loader helpers, platform and page bridge with persistence disabled, a fixed
1280×720 canvas, scale 1, no input and the agent observer enabled. It is not the shipped HTML.

* **gl** (default): current staged `Baker`, WebGL 2 draws and raw reads, Blood pixel processing,
  then `ModelSheet.file_model`, including CPU edge replication and texture updates.
* **resident** (batch only): [baker.inc](../../tools/resident/baker.inc) supplies each base's
  matrices, lamp and sky directions and the game's packed vertices and wide indices. Direct
  [WGSL](../../tools/resident/lighting.wgsl) renders a 1536² sun map and 24 640² AO views,
  resolving 4× MSAA before copying tiles into a 6×4 grid. Extra poses reuse those maps.
  Bake passes negate clip Y to preserve GL raw row order and remap depth to `[0,w]`. Lit
  colour resolves 4×; parts use **one** sample, linear RGBA8, less-equal depth, no blending.
  ID, two depth bytes and foliage/material/face tags are never filtered together.
  [Compute](../../tools/resident/post.wgsl) inks at 2×, truncates, reduces premultiplied samples
  to straight alpha while flipping rows, then sharpens and outlines using the leaf mask.
  The upper-left tag supplies the surface map. Writes include eight clamped gutter texels on
  dedicated 4096² colour and surface sheets. A compute consumer reads those textures into
  a packed **device buffer** on the same queue. No map. Ground shadows go to another WebGPU
  sheet. One reusable rig, one submission per pose, ordered writes before reuse.
* **hybrid**: same GPU bake and atlas consumer, then copy to staging, `mapAsync`, copy final
  colour and optional surface bytes into Wasm, unmap, and file them again via the normal GL
  path. JS Promise Integration suspends `roadfolk_frame` at that import; no polling or
  re-entry, but each pose waits. Only this WebGPU path can display the game. It still pays
  for GL resource setup and keeps the extra WebGPU rig (128 MiB for the two sheets alone)
  through the run. Not a lower bound for all possible hybrids.

The resident endpoint is **not** a game frame: no WebGPU scene shader, mips, interactive
repacking, replacement for CPU silhouette hit-testing (`apps/native/stonework.blood`), capture,
debug parts or device-loss recovery. No illusion of interoperability: WebGL can't bind these
WebGPU textures. The still mill, figures, live mill, map and first-person rendering remain on
their original paths. Individual trials fall back to GL if the adapter or JSPI (hybrid) is
unavailable or pipeline creation rejects. These are labelled `fallback`, never counted as
WebGPU. Series and diffs fail closed. Device loss and uncaptured GPU errors, even during
setup, invalidate a trial rather than trying to recover game state.

## Measurements

Local AMD Radeon Graphics (Renoir), Mesa 25.0.7, headless Chromium 159, ANGLE GL/EGL
`AMD Radeon Graphics (radeonsi renoir ACO)` and WebGPU `amd / gcn-5 / isFallbackAdapter=false`,
with native Vulkan enabled. The series checks these identities on every applicable page.
One machine, one browser, no software results. All tables below use Blood **0.0.25**
(`main` at `e5057d6`, after [#181](https://github.com/RNGesus/roadfolk/pull/181)). A rebuild
with an empty `BLOOD_CACHE_DIR` produced **byte-identical release Wasm** to 0.0.24 (`cmp`).
The shaders and workload are unchanged. Don't attribute run-to-run timing variation to
compiler code generation. The runner now rejects tabs that start hidden or report a hide
during measurement. SHA-256 prefixes: Wasm `6a99108bc842`, lighting `c824969c9d72`, compute
`5a111ab97442`, `gpu.js` `a0ba579ceee7`. Between the game and batch runs, `run.js` changed
from `714e79d2f42e` to `acbbfc1973af` only to yield for queued visibility events after a
blocking batch, outside the timer.

Fresh game/device per navigation, same browser session per series, warm local HTTP/compiler
caches after one discarded round. No persistent sprite cache. Local static HTTP, not the
production gzip path. Wall times, not GPU timestamps. [0.0.25 runs](runs-0.0.25.csv) and
[original 0.0.24 runs](runs-0.0.24.csv) include warmups in order within each series.
CSV times are in milliseconds.

### Full catalogue

Seed 7 economy, 128×128, before simulation warmup. As in `pkg/bake/bake_tests.blood`, include
both HQ sizes and missing ruin kinds at variant/turn zero, not every possible ruin state.
95 models, 151 poses including bases. First tested Well alone (base plus five poses).
After setup, queue construction (including ruin generation) and a GL drain, time the bank from
first job through base-level sheet filing, GL completion via one fence pixel where applicable,
and WebGPU queue completion where applicable. No figure work, scene draws or mip refresh in
this interval. GL setup is drained, but lazy WebGPU resource initialization may still be
inside the timer. `submittedMs` alone is not completion. Five measured loads per arm, rotating
order. The resident arm does not create GL art records; compare it as a bounded opportunity,
not a drop-in speedup.

| Path | Median ms | Range ms | Elapsed vs GL |
| --- | ---: | ---: | ---: |
| gl | 4,832 | 4,808–4,858 | baseline |
| resident | 3,002 | 2,900–3,085 | −37.9% |
| hybrid | 5,262 | 5,131–5,355 | +8.9% |

For comparison, the [original experiment](https://github.com/RNGesus/roadfolk/blob/fdd71089a147a9e43aee3fd009c5af8ca97c2077/docs/webgpu-resident/README.md)
on 0.0.24 measured 4,802 / 2,934 / 5,173 ms respectively. The ordering is unchanged.

### Browser startup and steady state

Separate staged game pages, seed 7 economy on the default 64×64 map, 12,000 warmup ticks,
93 models. Three measured navigations per arm and scene, alternating order. First = navigation
through return of the first frame, **not** time to presentation. Ready = navigation through
`Studio.work` finishing the last model **and figure** and submitting the sheet refresh, not a
GPU fence. Loading gaps are between frame returns through that frame. They **exclude**
the first frame, which can include expensive HQ work and is timed only with startup, not
as a separate hitch. The maximum is therefore not a bound on every stall. Both paths use the
20 ms soft budget but **not the same scheduling**: GL checks between stages; hybrid can run
an entire model including all poses before yielding. This can trade fewer mip refreshes and
frames for longer freezes. Don't attribute a ready-time win to GPU throughput alone.

| Scene / path | First ms (range) | Ready s (range) | Frames to ready | Loading p95 / max ms |
| --- | ---: | ---: | ---: | ---: |
| Map 2.8 / gl | 486 (471–494) | 24.78 (24.54–24.94) | 547 | 63 / 196 |
| Map 2.8 / hybrid | 544 (508–553) | 22.72 (22.60–23.10) | 433 | 100 / 416 |
| Walk / gl | 484 (473–490) | 38.37 (38.35–39.42) | 1,017 | 59 / 851 |
| Walk / hybrid | 492 (487–493) | 36.16 (36.00–36.35) | 899 | 71 / 839 |

Medians of each column, including the per-page maximum. Hybrid's first frame took **12%
longer on the map and 2% longer on foot**. Art finished 8% and 6% sooner respectively, but
the map showed 114 fewer frames while loading and its longest post-first gap more than doubled.

Three seconds after ready, collect 300 consecutive frame-return gaps at a fixed camera (game
simulation running), checking the final observer mode. Report medians of per-page statistics;
refresh-limited fps and noisy tails, not GPU headroom or a traversal test.

| Scene / path | fps | p50 / p95 / p99 ms | Gaps >25 ms |
| --- | ---: | ---: | ---: |
| Map / gl | 59.99 | 16.7 / 18.0 / 19.6 | 0 |
| Map / hybrid | 60.00 | 16.7 / 17.9 / 18.3 | 0 |
| Walk / gl | 60.00 | 16.7 / 27.5 / 28.3 | 20 |
| Walk / hybrid | 59.73 | 16.7 / 27.3 / 28.2 | 20 |

No meaningful difference detected **after** loading on this sample. Both still draw the
scene with WebGL 2. This does not establish parity for a future WebGPU renderer.

### Where the bytes go

Separate `diagnose` loads of `full`. Counts are API payloads, not measured bus traffic.
All three send 151 vertex and index pairs (230,900,120 + 33,132,924 bytes). WebGPU also sends
95 lighting blocks and 151 job blocks (199,120 + 4,832 bytes). GL uniforms and immediate
quads aren't counted. Common setup outside the timer includes one 1,638,400-byte still-mill
read. Each GL timing fence reads one extra RGBA pixel. The earlier 323 reads were a different
world/build and interval, not a constant to subtract. A fresh GL `map&diagnose` page here
counted **299** raw reads (231,298,816 B) including setup, through the pacing window.

| Path | Sprite reads to CPU | Sheet writes from CPU |
| --- | ---: | ---: |
| gl | 151 lit + 151 parts, 248,751,264 B | 307 GL updates, 85,225,696 B |
| resident | none | 50 ground shadows, 20,736,000 B |
| hybrid | 151 maps, 57,868,640 B | same 307 GL updates as gl |

Hybrid also copies the 57,868,640 bytes from the consumer buffer to staging on-device and
from mapped memory into Wasm. Of the GL updates, 257 are padded sprite planes (64,489,696 B),
the rest shadows. All intermediates before the consumer stay on WebGPU outside diagnostics.

One diagnostic hybrid batch, cumulative wall time across 151 poses: **3,098.9 ms** awaiting
an extra queue fence after submission (includes remaining render, compute, GPU staging copy
and notification), **52.8 ms** for the subsequent maps, **7.7 ms** to get ranges, copy
into Wasm and unmap. Then **10.3 ms** of Blood padding, **55.5 ms** in GL texture update
calls (including shadows and synchronous error checks), **1.7 ms** in the final GL drain.
These are instrumented waits, **not** pure bus or GPU times. The extra fence serializes work
which otherwise overlaps the map; don't subtract these figures from the timed path. The
resident arm still waits for the queue at batch end. Its advantage over hybrid includes
pipelining as well as avoiding transfers. No isolated claim about CPU post time, command
encoding cost, or the API alone.

For comparison, one GL diagnostic batch spent 1,046.5 ms in raw reads (including resolve
and waiting for draws), 7.2 ms padding, 51.0 ms in updates and 1.6 ms in the final drain.
The GL read timer is **not** comparable to the already-fenced WebGPU map timer.

### Image checks

Separate `diff` runs pair keys, dimensions and pose order. Compare actual GL/Blood bytes to
WebGPU output after the atlas consumer but before repadding for GL. Read back the raw parts
texture with padded rows only for diagnostics. Depth means `255 × G + B`, not a low-byte
difference. Count RGBA texels once even if multiple channels changed. The new Well and full
runs reproduced the 0.0.24 difference counts exactly, as well as the batch transfer counts.

| Full batch | Changed / total | Changed where either alpha nonzero / such pixels |
| --- | ---: | ---: |
| Parts | 1,264,990 / 31,093,908 | 1,264,990 / 13,987,390 |
| Colour | 1,875,132 / 7,773,477 | 1,875,132 / 3,561,556 |
| Surface | 1,062 / 6,693,683 | 1,061 / 3,098,635 |

* Parts: **8,407 IDs**, **4,761 alpha tags**, 227 coverage changes, 29,139 decoded depths
  differing by more than one, including coverage transitions. No out-of-range tags. The
  [fixture](../../tools/resident/tags.js) checked 54,060 samples on the same pipelines:
  IDs 1–255, foliage 128, codes 200–249, materials 23/24/25, depth bytes 63/191, occlusion,
  surface values and row order. Correct encoding doesn't imply identical rasterization.
* Colour: 264,820 texels with any absolute channel delta >8, max 231; 942 alpha changes.
  Castle alone has 55,073 over 8. Surface alpha changed at 39 texels; alpha zero can also
  mean grain 6, so both denominators matter. A final diagnostic read of both WebGPU sheets
  checked 16,122,424 texels including gutters against the earlier consumer outputs with **no**
  mismatch. This checks retention/replication, not parity with GL. The hybrid diagnostic uses
  the same WGSL as resident but waits per pose; it does not validate an unfenced game renderer.
* Well alone (six poses) changed 55,360 colour and 25 surface texels. Unlike #127 this changes
  lighting and post as well as parts. Don't attribute the difference to any one stage.

GL, WebGPU, then 8× absolute RGB error (alpha changes marked magenta), left to right. Well
base and a 260×270 castle crop at (155,265) from the diagnostic strips. Silhouettes look
similar here, but the castle's shaded wall is visibly darker. In the crop's rectangle
`[120,154) × [50,130)` mean RGB fell from (100,82,73) to (89,72,63). No whole-scene or
motion parity claim.

![Well comparison](well.png)

![Castle comparison](castle.png)

## Reproduce #182

Use `29fe4ae` for the original schedules, shader and diagnostics below. On the
current branch use the [pipeline instructions](pipeline.md#reproduce) instead.

From the checkout root with the usual pinned toolchain and a GPU-enabled Chromium. The
following flags are for **isolated trusted localhost only**. Use a new session after edits
to avoid stale HTTP caches. `web-dev.py` does not publish this experiment.

```sh
blood --version
tools/sync-blood-skill.sh --strict
python3 -I tools/resident/build.py
sha256sum target/resident/experiment.wasm tools/resident/*.wgsl tools/resident/{run,gpu}.js
python3 -I -m http.server 18791 --bind 127.0.0.1
```

In another shell:

```sh
s=resident-$$
flags=--use-angle=gl-egl,--use-gl=angle,--ignore-gpu-blocklist,--enable-unsafe-webgpu,--enable-features=Vulkan,--use-vulkan=native,--disable-vulkan-surface
url=http://127.0.0.1:18791/tools/resident/
agent-browser --session "$s" --args "$flags" open "${url}?scene=well&path=diff"
agent-browser --session "$s" wait --fn '!!document.querySelector("#result")?.dataset.status'
agent-browser --session "$s" get text '#result'
```

Open the following under `$url`, **one at a time**. Keep the tab foregrounded and the machine
idle. Each series navigates automatically; wait for the **final** JSON array, not `Loading…`.
The benchmark takes minutes. Don't reload an in-progress `step` URL. Start again from the
bare series query if interrupted. After each, inspect `#result`'s `data-status` (must be
`completed`) and save its text before navigating away:

```sh
agent-browser --session "$s" open "${url}?series=batch"
agent-browser --session "$s" wait --url '**step=17' --timeout 240000
agent-browser --session "$s" wait --fn '!!document.querySelector("#result")?.dataset.status' --timeout 90000
agent-browser --session "$s" get text '#result' > target/resident/batch.json
agent-browser --session "$s" open "${url}?series=play"
agent-browser --session "$s" wait --url '**step=15' --timeout 900000
agent-browser --session "$s" wait --fn '!!document.querySelector("#result")?.dataset.status' --timeout 90000
agent-browser --session "$s" get text '#result' > target/resident/play.json
agent-browser --session "$s" close
```

`?scene=full&path=diff` compares the catalogue. `?scene=full&path=hybrid&diagnose` measures
the handoff; repeat for `gl` and `resident`. Other individual scenes: `well`, `map` (2.8),
`far` (0.5), `walk`. `diff` and `resident` are batch-only. To check fallback use a fresh
session without Vulkan/WebGPU flags but with the ANGLE GL flags, then request `hybrid`.
A browser with hardware WebGPU enabled by default may still select it. The series gate is
intentionally specific to this machine and catalogue; revalidate the identities and workload
before porting it. Stop the local server when finished.

```sh
python3 -I - <<'PY'
import json, statistics
from pathlib import Path
for name in ['batch', 'play']:
    rows = json.loads(Path(f'target/resident/{name}.json').read_text())
    groups = sorted({(r['scene'], r['path']) for r in rows})
    for key in groups:
        data = [r for r in rows if (r['scene'], r['path']) == key and not r['warmup']]
        assert len(data) == (5 if name == 'batch' else 3)
        print(key, {k: round(statistics.median(r[k] for r in data), 2)
                    for k, v in data[0].items() if type(v) in (float, int)})
PY
```
