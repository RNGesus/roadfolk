# Returning WebGPU sprites to Roadfolk without waiting after each pose

**Keep WebGL 2.** This is an opt-in follow-up to [#182](README.md), not a new game backend.
Only the isolated `tools/resident/` runner and its temporary release build use the new imports.
The normal web host, native renderer, game state, persistence and toolchain are unchanged.

## What runs

* `gl` (default): staged WebGL 2 draws, synchronous raw reads and Blood post-processing.
* `glpipe`: the same GL draws and Blood post. Pack lit and parts into one reusable PBO
  per pose, then `getBufferSubData` in order. In play poll a fence without waiting; the
  offline batch blocks on the copy when full or draining. Not zero-copy or a fully
  asynchronous GL batch. The control still allocates the host's raw destination arrays.
* `hybrid`: #182's serial WebGPU → Wasm → GL control, with the same lighting correction as
  `gpupipe`. `resident` is still available for batch-only exploration; a same-device
  consumer is **not** a game endpoint and isn't in this comparison.
* `gpupipe`: submit on the shared rig, start each `mapAsync` immediately. A bounded FIFO
  owns the staging buffers, independent of the resizable rig targets. Only an idle slot
  may be grown. Three adjacent models including the active one, hard limit of 18 poses;
  fail on overflow. A late map may finish first but only the head can copy into freshly
  borrowed Wasm slices. No callback writes into Wasm. Pending models are outside the
  completed bank, protected from priority insertion, and become visible only after all
  poses have been collected. Existing shadow, padding, sheet filing and GL refresh paths.

The offline WebGPU batch suspends the single Wasm caller via JSPI only when it needs an
unfinished head. In play neither pipeline waits for an unready head: yield to figures,
then retry on another frame. Both keep the 20 ms **soft** Studio budget and stop after
one new base per frame. Check time between groups of three camera fits, poses and
shadow generation. Large WebGPU bases (>90,000 indices) split 24 sky draws across three
frames, eight views per submission. A continuation runs before the next Studio slice;
it doesn't retain a Wasm mesh view. Splitting every base added too many frames and
sheet refreshes in exploratory runs. This is a scheduling heuristic, not a time bound:
geometry generation, fitting, draws, uploads, GL refresh and figures can still stall.
GL stages individual draws differently. Don't infer isolated API costs from game gaps.

Unsupported hardware, setup rejection or missing required JSPI falls back to GL for a
single trial. Series and comparisons fail closed. Page exit, hidden tabs, lost devices,
map rejection or GPU errors invalidate the run; pending results are discarded, not
published into a replacement instance. Restart from a fresh page. No mid-game device
migration, interactive world-change test or production recovery claim. The fixed-size
WebGPU sheets alone still cost 128 MiB. No persistent sprite cache.

## Hardware results

AMD Radeon (Renoir), headless Chromium 159, ANGLE GL/EGL `radeonsi renoir ACO`,
WebGPU `amd / gcn-5 / isFallbackAdapter=false`. Local HTTP, Blood 0.0.25, base `e8abbe0`,
one release Wasm (`7cf553b4bc28`) across all arms. Fresh page, game and device each time,
warm browser/compiler caches after a discarded round. Rotate path order. Reject hidden
pages, software, unexpected device identity, wrong model counts, fallback and errors.
No parallel GPU jobs. Wall times, not GPU timestamps. [Per-page data](pipeline.csv)
includes warmups; [diagnostics](diagnostics.json) were collected separately.

**The real handoff keeps the batch win. It doesn't translate to startup.** Five measured
navigations per arm. Median reductions for `gpupipe`: **35.9%** vs current GL, **29.6%**
vs the PBO control, **40.0%** vs serial hybrid. The ≥30% gate clears against the shipped
baseline but not against the better GL batch.

| Batch | Median ms | Range ms |
| --- | ---: | ---: |
| gl | 4,885 | 4,843–4,939 |
| glpipe | 4,446 | 4,397–4,552 |
| hybrid | 5,217 | 5,207–5,251 |
| gpupipe | 3,132 | 3,118–3,182 |

### Running game

Three measured navigations per arm and scene. Default 64² economy, seed 7, 12,000
warmup ticks, 93 models, 1280×720, fixed camera, no input. First = navigation to first
frame return. Ready = navigation through final model **and figure** work and sheet refresh
submission, not presentation or a GPU fence. Gaps are between frame returns, excluding
the first frame. After a further three seconds take 300 steady gaps, simulation running.
Medians of page statistics (including each page's maximum), all gaps in ms.

| Scene / path | First ms | Ready s | Frames | Loading p95 / max | Steady p50 / p95 / p99 | >25 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Map 2.8 / gl | 498 | 25.23 | 549 | 64.7 / 198 | 16.7 / 17.9 / 19.2 | 0 |
| Map / glpipe | 514 | 25.56 | 577 | 61.3 / 228 | 16.7 / 17.9 / 19.0 | 0 |
| Map / gpupipe | 529 | 24.09 | 537 | 71.9 / 178 | 16.7 / 17.9 / 18.5 | 0 |
| Walk / gl | 462 | 40.34 | 1,071 | 60.1 / 857 | 16.7 / 27.4 / 28.9 | 19 |
| Walk / glpipe | 519 | 41.18 | 1,122 | 57.7 / 862 | 16.7 / 27.3 / 28.2 | 20 |
| Walk / gpupipe | 516 | 42.94 | 1,154 | 62.1 / 866 | 16.6 / 27.3 / 28.3 | 19 |

The 20% startup gate fails. First frames are later. Map art finished **4.6% sooner**
than GL with a smaller worst post-first gap but **11% worse loading p95**. On foot,
art finished **6.4% later** by median. Noisy tails: the last walk round included a
55 fps GL page, a 51.19 s GPU ready time and a 48.74 s PBO ready time. All retained.
GPU walk ready ranged 39.37–51.19 s; don't infer a stable effect size. All six median
steady rates were about 60 fps. No clear steady regression in this sample, but that's
refresh-limited GL rendering at two fixed cameras, not a headroom or traversal test.

### Transfers and completion

Seed 7 economy, 128², including both HQs and missing ruin kinds at zero variant/turn.
All 95 models / 151 poses: 230,693,160 vertex and 33,165,924 index bytes. After queue
construction and draining setup, time job execution through GL sheet filing, a GL
fence pixel and (if used) WebGPU queue completion. No scene, figures or mip generation
in the batch. All four arms made **307 GL sheet updates / 85,237,764 B**. Counts are API
payloads, not measured bus traffic. One 1,638,400 B setup mill read is outside the timer.

| Batch diagnostic | GL / PBO | Serial / pipelined WebGPU |
| --- | ---: | ---: |
| Sprite return to CPU | 302 planes / 248,838,080 B | 151 maps / 57,879,492 B |
| Extra GPU staging copy | — | 57,879,492 B |
| Lighting + job blocks | GL uniforms not counted | 199,120 + 4,832 B |

Pipelined WebGPU still moves the final planes into Wasm. Peak **12** slots in this
`diagnose` batch, 25 buffer creations including growth, 17,842,344 B retained capacity.
Cumulative time waiting on the head 930.3 ms, copying/unmapping 7.3 ms; serial **extra**
diagnostic queue fences took 3,193.4 ms before mapping. GL spent 999.7 ms in raw reads;
PBO 264.1 ms enqueueing reads and 166.3 ms collecting. These are instrumented waits,
not additive estimates of GPU work. Separate `verify` runs hashed every GL sheet update
including destination and payload. The two GL hashes matched (`6ac5e0831325`); both GPU
hashes matched (`4ef880b92f12`) but differed from GL. This checks ordering and the
actual bridge, not just the intermediate GPU sheet.

A forced missing adapter returned `fallback` on hardware GL. Injecting a hidden start,
`pagehide` or `device.destroy()` on the first map rejected the respective trials. These
are fault injections, not an observed driver reset. The queue tests also cover out-of-order
completion, reuse, resize, memory growth, cancellation and later-map failure.

## Why the castle changed

On this GL driver the highp `mod` and `floor` in `sky_seen` do not give ideal integer
cells for the uniform 6×4 grid. Views 6, 12 and 18 address column **6** of the preceding
row. The clamped edge can appear as open sky. WGSL's constant grid instead looked up
the intended occluders. This explains the lighter GL wall; it was not a missing lamp.
On the real castle, diagnostic shader outputs isolated a large change in sky visibility
but not albedo, grain or direct sun. Even replacing the entire WebGPU sky atlas with a
readback of GL's atlas left the wall dark. Changing only cell selection fixed it.

[cells.js](../../tools/resident/cells.js) measures the shader expression with a 24×1 GL
draw at setup, not a vendor check. The spare `dirs.w` carries the resulting coordinates.
This deliberately matches a driver-dependent defect, **not** a correction to the shipped
GL shader. Another compiler may optimize the probe and the full shader differently.
Changing the shipped lookup to integer cells would be a separate visual decision.

GL / `gpupipe` / 8× absolute RGB (magenta marks alpha changes):

![Castle shade](pipeline-castle.png)

In the [same wall rectangle](README.md#image-checks), mean RGB is now (100.13, 82.13,
73.33) vs (100.00, 82.01, 73.23). On the same build with just the WGSL cell formula
reverted to #182, WebGPU gave (88.96, 71.53, 62.87). Castle texels with any channel
off by >8 fell from 55,073 to **767**; catalogue-wide from 265,355 to **10,687**.
The lookup change had no effect on raw ID/tag counts.

| Final catalogue diagnostic | Changed / total | Any channel off by >8 |
| --- | ---: | ---: |
| Colour | 587,680 / 7,776,190 | 10,687 |
| Surface | 1,061 / 6,693,683 | 1,061 |

939 colour alpha and 38 surface alpha changes. The largest colour delta is still 235;
Watchtower accounts for 1,614 texels over 8. The 54,060-sample encoding fixture and
16,125,441 retained atlas/gutter texels passed. Neither proves raster parity.

![Watchtower stone facets](pipeline-watchtower.png)

Independent Opus 5.6 review found the painted style, silhouette and castle shading
held up in these captures, but the Watchtower differences are **visible facets**, not
just edge noise. Below the cyan strip a lighter facet wraps the front corner; a pale
diagonal under the right cornice fades. Some castle sills and roof ends change by a
few pixels. Watchtower at gameplay scale, motion and other GPUs remain unverified.

| Raw parts mismatches / 31,104,760 pixels | Coverage change | Both covered, decoded depths within 1 | Other | Total |
| --- | ---: | ---: | ---: | ---: |
| ID | 225 | 7,541 | 626 | 8,392 |
| Alpha tag | 225 | 3,959 | 578 | 4,762 |

No invalid tags. In a separate diagnostic, forcing **only** the parts clip depth to a
constant in both vertex shaders (preserving the packed depth varying, last covered
triangle wins) left 1,305 ID and 3,349 tag differences. This implicates depth competition
for many ID differences; it doesn't identify every seam. Coverage, interpolation of
face codes and driver rasterization still matter. Making the code varying flat made
castle tags substantially worse. Don't replace the GL reference or round away errors.

### What reached the screen

One matched ready frame per scene, 1280×720. GL / `gpupipe` / 8× RGB, actual size map crop:

![Castle on the map](pipeline-map.png)

| Against GL | Changed | Any channel off by >8 | Max |
| --- | ---: | ---: | ---: |
| Map / glpipe | 5,800 | 1,552 | 50 |
| Map / gpupipe | 39,441 | 1,770 | 54 |
| Walk / either | 0 | 0 | 0 |

Most large changes were in two grain fields at left, outside this castle crop.
Only 230 of the map's 1,770 large differences were outside the PBO control's >8 mask.
That control changes when models reach the packer, hence shelf positions and filtering,
even with identical batch sprite bytes. It is not a correction to subtract. The walk
uses live GL geometry; identical pixels here don't establish sprite or motion parity.
Both scenes mapped 149 poses / 53,510,748 B on WebGPU, plus the 1,638,400 B setup read;
GL read 231,385,632 B including setup. **No visual-regression gate claimed.**

## Reproduce

From this checkout, Blood 0.0.25, default compiler/linker. Use a fresh isolated session
on trusted localhost **only**. Hold the exclusive GPU lock across the entire series,
including every navigation. In one shell:

```sh
blood --version
tools/sync-blood-skill.sh --strict
blood pkg fetch
python3 -I tools/resident/build.py
sha256sum target/resident/experiment.wasm tools/resident/*.wgsl tools/resident/{run,gpu,readback,cells}.js
node --test tools/test_resident.mjs
python3 -I -m http.server 18842 --bind 127.0.0.1
```

In another shell, keep this one tab visible until the last `completed` result:

```sh
set -eu
exec 9>/tmp/roadfolk-browser-perf.lock
flock 9
s=pipeline-$$
ab() { agent-browser --session "$s" "$@" 9>&-; }
trap 'ab close' EXIT
flags=--use-angle=gl-egl,--use-gl=angle,--ignore-gpu-blocklist,--enable-unsafe-webgpu,--enable-features=Vulkan,--use-vulkan=native,--disable-vulkan-surface
url=http://127.0.0.1:18842/tools/resident/
ab --args "$flags" open about:blank
for suite in batch play; do
  ab open "${url}?series=$suite"
  ab wait --url '**step=23' --timeout 1500000
  ab wait --fn '!!document.querySelector("#result")?.dataset.status' --timeout 100000
  test "$(ab get attr '#result' data-status)" = completed
  ab get text '#result' > "target/resident/$suite.json"
done
```

For diagnostics navigate separately in a locked session. Wait for `#result` as above
(no step wait; allow 210 s for `visible`) and save its text. For `?scene=full&path=PATH`, run `gl`, `glpipe`,
`hybrid`, `gpupipe` with `&diagnose` for counts, separately `&verify` for GL upload
hashes. `?scene=full&path=diff` compares all poses, `castle` and `well` are smaller
batch scenes. `?scene=map&path=visible` and `?scene=walk&path=visible` run three
successive instances with game dt zero, leaving Studio on the real clock. Inspect the
strips below the result. Stop the local server when done.

For the two extra, untimed shader isolation checks, use disposable copies and a fresh
session. For `idealCells`, restore just `let cell = vec2f(f32(i) % AoGrid.x,
floor(f32(i) / AoGrid.x));` in `sky_seen`. Separately for `constantPartsDepth`, set
`gl_Position.z = 0.0` **after** assigning `depth` in `PARTS_VERTEX`, and replace the
first `Part` constructor argument in `parts` with `vec4f(clip(p).xy, 0.5, 1.0)` for
catalogue inputs (leave the 255×53 occlusion fixture unchanged). Rebuild if editing
Blood; the measurements intercepted shader sources at compilation. Compare `full` /
`diff`; these are diagnostic interventions, not alternative game modes.
