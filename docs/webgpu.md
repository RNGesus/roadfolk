# Should Roadfolk move from WebGL 2 to WebGPU?

**Keep WebGL 2 in the browser and EGL/GLES on Linux.** WebGPU can render our geometry,
resolve 4× MSAA and reproduce the contact blend on this Radeon. But serial readback
in a real bake pass cost more, the two APIs did not produce identical sprites, and
Blood 0.0.23 does not supply a drop-in backend. There is no evidence yet that changing
APIs improves gameplay. If we invest further, test **a whole GPU-resident bake** behind
an opt-in browser path, not a second implementation of every `rf_*` call.

This is the investigation for [#125](https://github.com/RNGesus/roadfolk/issues/125),
against `5076153`. The [migration comparison](blood-migration-experiment.md) included
three frontends; today's checkout ships `apps/native` and its `apps/nativeweb` wrapper.
The [probe](../tools/webgpu/) is not served by `web-dev.py`, linked into the game or
required by CI. It is not a playable WebGPU renderer.

## Same model, same browser, two APIs

The probe opens `?lineup&kinds=Well` with the release Wasm and real WebGL 2 host.
It captures the base pose's indexed **parts** draw: projection and model uniforms,
40-byte `LitVertex` data, 82,728 u32 indices (27,576 triangles), 418 × 448 RGBA8.
It repeats that draw in place and replays the same bytes with a [direct WGSL port](../tools/webgpu/parts.wgsl)
of [`PARTS_VERTEX` and `PARTS_FRAGMENT`](../pkg/bake/shaders.blood). The output is a
CPU-readable, tightly packed 749,056-byte image in both cases.

| Clear → draw → bytes in JS | Median ms per image | Page medians in order (ms) |
| --- | ---: | --- |
| WebGL 2, synchronous `readPixels` | 0.477 | 0.487, 0.477, 0.463, 0.467, 0.477 |
| WebGPU, await each `mapAsync` | 2.343 | 2.343, 2.343, 2.337, 2.350, 2.370 |
| WebGPU, submit three before awaiting all | 0.883 | 0.873, 0.930, 0.877, 0.887, 0.883 |

Five reloads in one headless Chromium session. Per page and path, discard 30 warmup
iterations, then take the median of nine batch means (30 images each); above, the
median of those five medians. Inputs are resident; no shader compilation,
asset loading or post-processing in the timed loop. GL always goes first, already bound,
without the game's framebuffer switches or error drains. WebGPU encodes each pass,
binds, submits, maps, copies out rows (1,792-byte pitch → 1,672 bytes) and unmaps.
Serial and triplet order alternates. The triplet uses three staging buffers and three
submissions; **throughput, not latency**. It still takes a whole batch to get the results.

The improvement from overlapping work suggests round trips matter. These are wall times,
not GPU timestamps, pure draw costs, a comparison with pipelined GL, or a multiplier for
95 models. A WebGL 2 pixel-pack-buffer + `fenceSync` experiment would be a useful control
before crediting the API rather than the scheduling.

### Does it produce the same sprite?

No. The small fixtures passed, but the mesh exposed differences. Across 187,264 pixels
(57,222 covered in GL), 7,534 differed in at least one channel. Counts overlap:

| Parts channel or derived comparison | Different pixels |
| --- | ---: |
| R: part ID | 35 |
| G / B: high / low depth byte | 27 / 7,506 |
| A: foliage or material and face tag | 11 |
| Covered in only one API | 3 |
| Packed depth `G × 255 + B` differs by more than one | 184 |

Most changes were low depth bits. The maximum absolute packed difference was 34,940
out of 65,025, including background transitions. Edge coverage, interpolator precision
and implementation-dependent depth storage are candidates, not established causes.

In a second untimed Wasm run we verify identical WebGL lit and parts inputs, then
substitute **only** the WebGPU parts readback. The real [`post.blood`](../pkg/bake/post.blood)
code uses nearby IDs and depth for ink, flips rows during 2× downsampling, sharpens,
outlines and derives a surface map. **76 colour texels and 4 surface texels changed**
in the base pose's two 225 × 240 uploads (including the 8-pixel gutter). This measures
an actual downstream effect, not its visibility in a moving scene. It says nothing about
other poses, lighting, AO, animation or complete scene parity. Treat nonzero differences
as a review requirement, not an accepted tolerance. All five pages gave the same counts
(Wasm SHA-256 prefix `39f34d699e86`, WGSL `a1a0fc598b1e`).

### State checks on both WebGPU implementations

- [`rig.blood`](../pkg/bake/rig.blood) allocates **4× lit, 1× parts**. The issue's
  suggestion that tags survive a 4× resolve is the wrong invariant. Never average IDs,
  blend them or apply sRGB conversion. At 1×, near over far with `less-equal` preserved
  ID 177 and alpha 128, 214 and 249 in separate fixtures, matching the [native bake
  test](../pkg/bake/bake_tests.blood). The WebGPU fixtures additionally check depth
  bytes 63/191 and occlusion. These are samples, not every code.
- At 4×, `rgba8unorm` + `depth24plus-stencil8`, resolve into a 1× texture **before**
  copying. The synthetic contact draw uses depth testing without writes, additive
  `(zero, one-minus-src)` for RGB and `(zero, one)` for alpha. Source `(0.2,0.4,0.6,0.8)`
  over bytes `(200,150,100,177)` gave `(160,90,40,177)`; edges had partial coverage.
  This tests [the walk blend](../pkg/walk/contact.blood), not a full walk or lit shader.
- Clip depth becomes `(z + w) / 2`, not `z / 2 + 0.5` for perspective. Negate clip Y
  here so the first copied top row corresponds to GL's bottom row. The asymmetric
  65 × 32 fixture checks this and a padded pitch of 512. Don't blindly flip every pass:
  walk needs the same depth remap but upright presentation; audit texture UVs, winding,
  scissor origins and the existing `FLIPPED` composite in [gpu.blood](../apps/native/gpu.blood).
  Keep raw bake reads separate from screenshots, which flip and force opaque alpha.

## What the shipping game costs

Debian 13, AMD Radeon Graphics (Renoir), `/dev/dri/renderD128`, Mesa 25.0.7, Blood
0.0.23. Native GLES and Chromium 159 WebGL 2 used radeonsi (ANGLE GL/EGL in Chromium).
Native WebGPU reported Vulkan RADV, integrated GPU; browser WebGPU reported `amd`,
`gcn-5`, `isFallbackAdapter: false`. No software-renderer timings. One machine, not a
browser support survey. No WebGPU game exists to fill in a second set of game numbers.

Seed 7 economy, 12,000 warmup ticks, 1280 × 720, one run per scene in table order:

| Scene | Browser first frame | Early / later fps | Later p95 gap | Browser draws/frame¹ | Native startup | Native p50 / p95 / mean (ms) | Native draws/frame |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Map 2.8 | 1,705 ms | 34.6 / 60.0 | 18.5 ms | 19.3 | 5,540 ms | 7.15 / 9.45 / 7.82 | 19.3 |
| Map 0.5 | 515 ms | 32.7 / 60.0 | 17.8 ms | 19.3 | 5,523 ms | 5.67 / 8.14 / 6.54 | 19.3 |
| Walk | 512 ms | 37.8 / 60.0 | 26.2 ms | 181.1 | 5,763 ms | 11.20 / 12.29 / 14.41 | 182.2 |

- Browser: [benchmark protocol](browser-performance.md), first callback return from
  navigation, then 10-second windows starting 5 and 60 seconds later. The first page may
  warm caches for the others. Baking is staged; 60 fps is refresh-limited, not GPU time.
- ¹ One-off diagnostic, not part of the stock benchmark commands below. We wrapped
  `WebGL2RenderingContext.prototype.drawElements` and `readPixels` in a temporary
  copy of `tools/bench-web.mjs`. Count `drawElements` between the later window's endpoints
  and divide by completed frames. Count `readPixels` from navigation through the window's
  end: **323 calls, 253,584,896 bytes** per scene (`4 × width × height` per call). This
  includes non-catalogue work such as the still mill. It is not a browser 95-model timer.
  No timing conclusions from that instrumented run; other work overlapped it.
- Native: [`bench`](../apps/native/main.blood), 300 frames with GPU finish per frame.
  The walk mean exceeds p95: a few slow frames materially affect the average. The
  summary doesn't identify them or their cause. Startup includes preparation and
  first frame, excluding simulation warmup. Separately,
  the release bake test timed 94 economy models in 5,812 ms; extending to the full 95
  including both HQ sizes gave 6,067 ms. Not the same work as starting the game.
- Release build observations (fresh `BLOOD_CACHE_DIR` per target after `blood pkg fetch`,
  then unchanged rebuild, no packaging): native 16.95 / 1.26 s, 5,144,432 bytes;
  Wasm 44.26 / 0.05 s, 4,549,725 bytes (1,710,918 served gzip). Single samples under
  varying load, not controlled compiler benchmarks or edited-source rebuilds. The probe
  changes neither binary; a real backend's build and distribution costs are unknown.

## Options and recommendation

| Path | What it buys Roadfolk | What it costs / verdict |
| --- | --- | --- |
| Stay on GLES + WebGL 2 | Shared GLSL ES, synchronous host, existing tests and captures. The map already batches sprites into about 19 draws at both zooms. | No general compute. Measure readback stalls and walk draw submission separately. **Default.** |
| Unified `wgpu-native` or Dawn + `navigator.gpu` | One WGSL library and explicit pass model, compute and reusable pipelines across hosts. | Still two integrations, device/surface lifetime, new native dependencies and a browser fallback. Blood's current contract is insufficient. **Don't start here.** |
| Native-only backend alongside GLES | Poll maps offscreen, test hardware captures and staging without browser scheduling. | Two renderers and native packaging, no evidence about browser pacing. There is no longer a quad/ECS product to isolate. **Useful validation host, not a migration goal.** |
| Browser-only opt-in | No native dependency; fastest way to test a real asynchronous workload and compare in one browser. | Duplicated shaders and regression coverage. **Next experiment only** if it targets a measured problem. |

**Blood 0.0.23.** [`pkg/gpu`](https://github.com/anomalyco/blood/tree/v0.0.23/pkg/gpu)
provides linear handles, indexed draws, compute, fences, row layouts, `FrameRing` and
`LeaseTracker`, not a driver. `Gpu.Sim` checks usage, not pixels. `service.blood`'s
`begin_render` has a single colour target, no depth attachment or resolve target;
`handles.blood` has stride but no attribute layout, a blend boolean rather than factors,
no `depth24plus-stencil8`, and the service lacks sampler binding and async mapping.
Extend the contract or use a narrow pass-level adapter. The [Linux UI renderer](https://github.com/anomalyco/blood/blob/v0.0.23/pkg/ui/linux/wgpu_linux.c)
is useful precedent for event processing and `wgpuDevicePoll`, not a `Gpu` implementation:
optional wgpu-native **v29**, UI-specific bindings and 1× instanced quads.

**Shader choices.** Start with raw WGSL for a bounded experiment. Named vertex inputs,
matrices, texture/sampler pairs and packed ID outputs are explicit. Blood's
[`pkg/shader`](https://github.com/anomalyco/blood/tree/v0.0.23/pkg/shader) wraps a
fullscreen effect with `Frame`/`Params`; its CPU subset excludes matrices and textures.
The GPU-only escape doesn't supply our mesh ABI. A generator could reduce drift later,
but unchanged ES 100 isn't a common build source: both parts stages validated as GLSL
and failed `glslangValidator -V --auto-map-locations --auto-map-bindings` (15.1.0; ES
310+ required, `attribute`/`varying` obsolete). A GLSL → SPIR-V → Naga/Tint → WGSL
route needs modernized inputs, explicit blocks and binding assignments. Conversely,
WGSL → Naga GLSL ES or SPIR-V → SPIRV-Cross GLSL needs ES output/interface validation.
Neither direction was proven. Inventory [scene/post](../pkg/scene/shaders.blood),
[atlas batches](../apps/native/batch.blood), bake depth/parts/lit/copy, [mill](../pkg/bake/mill_shader.blood)
and [walk](../pkg/walk/shade.blood); include generated shader variants. Porting uniforms
also means packing aligned buffers and not overwriting a draw's data before execution.
Replace `generateMipmap` on updated sheets explicitly. Cache pipelines by layout,
formats, samples, depth, culling and blend; walk is the better draw-submission test.

**Where the API boundary must change.** [`shoot`](../pkg/bake/bake.blood) reads lit
and parts synchronously into Wasm. A JS promise cannot complete inside that import.
Returning “not ready” and spinning in `finish_baking` would starve the event loop.

1. Split submit and collect in `Baker.step`. Reserve bounded slots for both images,
   encode resolve → copy before reusing a target, map asynchronously, then yield to the
   browser even when `Studio.work` has budget left. Reacquire Wasm views after growth,
   strip padding and consume in pose order. Use generation IDs on cancel, resize or a
   new dig depth; release buffers only after completion. Adapt blocking lineup/open,
   still-mill and ruin sheet reads too. Native can poll with timeout and loss handling.
2. Better potential payoff: keep lit and parts on the GPU. Use `textureLoad` for IDs,
   separate outputs for neighbourhood filters, preserve quantization between ink,
   reduction, sharpening, leaf/outline and surface steps. File directly into atlases on
   the **same device**. A WebGPU baker feeding WebGL still needs a transfer. Removing
   all reads also means replacing CPU pixel consumers, re-packing and capture paths.
3. Keep WebGL 2 selectable. Probe secure context, adapter, limits and device **before**
   committing the canvas; don't request a different context type on an already-bound
   canvas. On loss, rebuild resources or restart cleanly with another canvas. Use
   hardware jobs for parity and timings; [hosted CI](../.github/workflows/ci.yml) has
   no GPU. Software validation can catch API errors but must not count as hardware.

Revisit the default only after matched full-catalogue and map/walk runs show a repeatable
startup or tail-latency win on multiple devices, with reviewed sprite/scene diffs, device
loss and unsupported-browser tests, and measured build and download overhead.

## Reproduce

From the checkout root, with [project prerequisites](../README.md), `agent-browser`,
Chromium, `uv`, Mesa Vulkan, `vulkan-tools` (Debian's `vulkaninfo`) and render-node access:

```sh
vulkaninfo --summary
# Isolated wheel bundles wgpu-native 27.0.4.0; no system headers or linker changes.
uv run --no-project --with wgpu==0.31.1 python -I tools/webgpu/native.py
python3 -I tools/web-dev.py --once
python3 -I -m http.server 18765 --bind 127.0.0.1  # checkout root, local only
```

The Python probe tests **only** the state fixtures on surfaceless Vulkan, not Blood FFI,
window presentation, the v29 UI host or the Well mesh. In another terminal:

```sh
s=roadfolk-webgpu-$$
flags=--use-angle=gl-egl,--use-gl=angle,--ignore-gpu-blocklist,--enable-unsafe-webgpu,--enable-features=Vulkan,--use-vulkan=native,--disable-vulkan-surface
url=http://127.0.0.1:18765/tools/webgpu/
agent-browser --session "$s" --args "$flags" open "$url"
agent-browser --session "$s" wait --fn '!!document.querySelector("#result")?.dataset.status'
for run in 1 2 3 4 5; do
  agent-browser --session "$s" open "$url"
  agent-browser --session "$s" wait --fn '!!document.querySelector("#result")?.dataset.status'
  agent-browser --session "$s" get text '#result' > "target/webgpu-$run.json"
done
agent-browser --session "$s" close
python3 -I - <<'PY'
import json, statistics
from pathlib import Path
pages = [json.loads(Path(f'target/webgpu-{i}.json').read_text()) for i in range(1, 6)]
for key in ('gl', 'serial', 'triple'):
    values = [statistics.median(page[key]) for page in pages]
    print(key, statistics.median(values), values)
PY
```

Use those flags **only in an isolated session on trusted localhost**. Here, the usual
GL flags alone returned no WebGPU adapter. Don't use a preset that forces SwiftShader.
Verify both adapter identities. The page reports `failed` on fixture or execution errors;
`completed` means a comparison is available, **not parity**. Inspect `diff` (RGBA),
`atlasChanged` (colour, surface) and times (`gl`, `serial`, `triple` in ms/image).
Stop the local server when finished.

For the baselines:

```sh
mkdir -p target/release
blood build native.main --release -o target/release/roadfolk
for view in '--zoom 2.8' '--zoom 0.5' '--walk'; do
  target/release/roadfolk --demo --seed 7 --warmup 12000 --size 1280x720 --bench-frames 300 $view
done
blood test --all-reaching --release -k 'model bank bakes the seed 7 economy' --show-output
# Add the far view to bench-web.py in memory. Read JSON lines in order, not the
# combined map median on stderr (both zooms use the same mode name).
python3 -I -c 'import runpy; b=runpy.run_path("tools/bench-web.py"); b["SCENES"].insert(1,("map","demo&seed=7&warmup=12000&zoom=0.5&agent")); b["main"]()' --runs 1
```
