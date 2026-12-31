# WebGPU checks, transfers and image differences

> Historical two-renderer comparison. Run the paired commands below at
> [283cf522](https://github.com/RNGesus/roadfolk/blob/283cf52229b83c6da67e7d77a7ace1aee78446c1/docs/webgpu/README.md#reproduce).
> For current WebGPU checks, see [the runner guide](README.md#reproduce).

[Timing results and reproduction](README.md) · [Renderer design](design.md)

## What ran

The checks in [#194](https://github.com/RNGesus/roadfolk/pull/194) predate the
[switch to WebGPU by default](https://github.com/RNGesus/roadfolk/blob/283cf52229b83c6da67e7d77a7ace1aee78446c1/web/README.md#choosing-a-renderer).

One Radeon Renoir, one Linux render node, Chromium 159 at 1280×720 on a
visible headless tab. ANGLE reported AMD Radeon Graphics with
`radeonsi renoir ACO`. The WebGPU adapter reported `amd / gcn-5` and
`isFallbackAdapter=false`. The release Wasm SHA-256 starts with
`702f3f974f10`. The full web input digest and the results of the
following checks are in [checks.jsonl](checks.jsonl).

Rows labelled `packaged` came from one-off agent-browser checks of the
static index page. They include the missing-image case and clicking the
actual recovery link. The [repository runner](https://github.com/RNGesus/roadfolk/blob/283cf52229b83c6da67e7d77a7ace1aee78446c1/tools/webgpu/run.mjs)
now includes packaged-page checks in the [`interrupt` suite](README.md#reproduce).
It hides the WebGPU API for the unavailable-browser cases and checks that
a synchronous render trap offers the Load menu. The suite also uses a
separate harness page to hold a picking read open and verify the last queued input.

- Separate launches of the packaged index page confirmed that the
  default at the time used only GL. With hardware WebGPU, strict and auto each
  opened one WebGPU canvas and one device. With WebGPU disabled in
  Chromium, strict opened no context and offered the restart link.
  Auto used hardware GL and recorded its fallback reason.
- A simulated 404 on an essential image proved that a device arriving
  after a failed asset load closed exactly once, without claiming a canvas.
  Destroying the device before the mill crop finished left the preceding
  save alone. Closing or losing the device during a held mask read saved
  the game, including a speed key pressed while the transfer was in flight.
  Loss after a frame and during a bake also offered a WebGL 2 link.
- The initial recovery link could replay the original seed and replace the
  autosave. The corrected link drops scene arguments after a successful
  save and uses the game's normal Continue action. In a separate test of
  the packaged page, clicking the link reopened seed 7 at speed 2 on
  WebGL 2. Simulating a quota failure kept the previous save intact and
  opened the menu with a warning on the failed page. These tests destroy
  a device on purpose. They do not simulate a driver reset.
- The controlled cache switch went from cold WebGL 2 to WebGPU. The
  second page reused 519 figure records and zero GL models. Warm WebGPU
  and WebGL 2 then hit 54 and 30 of their own model records. In this run,
  only 38 GL models had been stored on the first cold page. Both sets of
  63 records were present after the final navigation. Hits count records
  returned to Blood. Its decoder still checks them before drawing.
- Both browser paths exercised the pause, stock panel, roof silhouette,
  zoom, resize, walk, movement and return paths. On each, looking around
  left the paused simulation byte-identical. The test then selected a
  Well, checked the legal preview, placed it and verified the save
  contained a nineteenth building at the original paused tick.
- The native debug and release suites passed 537 tests each. The native
  gameplay scripts passed and produced 29 captures. All 13 native
  reference frames were pixel-identical to a clean build of `2feff7e`.
  The ABI and game tests, 31 Python tests and 71 Node tests passed.
  Blood lint reported 14 existing advisories.
- Against that same main build, the shared release Wasm grew from
  4,856,670 to 4,882,880 bytes, or from 1,826,013 to 1,835,524 bytes
  with the deterministic gzip sidecar. Only WebGPU selection loads its
  additional 38,447 bytes of JavaScript and 61,494 bytes of WGSL, before
  compression. The seven shader files are fetched alongside device setup.

## The GPU path and the cache

The [design](design.md) describes the device, dependencies, resource
lifetimes and [Bloodshot shader decision](design.md#bloodshot-shader-review).
The [transfer ledger](transfers.csv) records application-visible bytes
and calls by phase. The driver may allocate, cache or move more data
internally. The counters do not measure physical bus traffic.

| Full catalogue after setup | WebGL 2 | WebGPU |
| --- | ---: | ---: |
| Mesh and stream vertices, bytes | 230,912,040 | 230,693,160 |
| Indices, bytes | 33,193,284 | 33,165,924 |
| Texture uploads, bytes | 85,237,776 | 20,736,000 |
| Model reads to CPU, bytes | 248,838,080 | 0 |
| Indexed draws | 2,677 | 2,677 |
| Immediate draws for sky tiles | 2,280 | 0 |

GL also read four bytes to force completion. The WebGPU run used
326 compute dispatches, 152 submissions and 1,005,296 bytes of aligned
uniform uploads. The GPU still copied 3,800,053,764 bytes between textures,
mostly sky tiles. WebGPU multisample resolves are part of render passes.
GL used explicit framebuffer blits. The remaining WebGPU texture uploads
in this batch are the shared CPU-generated ground shadow maps.

Device residency costs memory. The two 4096² offline sheets with all
levels account for about 171 MiB. The retained padded colour and surface
planes add about 62 MiB. The staged map ended with 4096×3584 sheets
(about 149 MiB for both including mips). These are texture payloads.
Figures, rig targets, MSAA, depth, meshes, old allocations awaiting
submission and browser overhead are additional.

### Transfers through a real map startup

One diagnostic load at zoom 2.8, measured through the ready submission.
The map starts with smaller sheets and repacks as they fill. GL uploads
CPU-initialized sheets and triggers full mip refreshes. WebGPU allocates
empty sheets, copies resident poses on repack, and refreshes dirty regions.
On a warm page the restored CPU pictures need ordinary uploads, including
when a repack changes their placement.

| Bytes through ready | GL cold | WebGPU cold | GL warm | WebGPU warm |
| --- | ---: | ---: | ---: | ---: |
| Texture uploads | 735,398,332 | 82,266,812 | 591,692,776 | 181,569,628 |
| GL raw reads | 231,385,632 | 0 | 117,810,784 | 0 |
| WebGPU persistence pixels | 0 | 34,176,912 | 0 | 3,730,872 |
| WebGPU total mapped, including row padding and mill bounds | 0 | 39,016,208 | 0 | 4,197,392 |
| Prefetched records copied to Wasm | 0 | 0 | 46,270,744 | 45,002,436 |
| Wasm record bytes offered for storage | 60,033,309 | 60,126,405 | 13,832,387 | 6,363,642 |

These rows overlap. For example, persistence pixels are already in the
mapped total. They feed the storage encoder, never a texture upload in
that session. The cold WebGPU page staged 63 models. The warm page hit
54 models and 525 figures. Of the remaining 9 cacheable models,
6 generated persistence snapshots. A miss can still finish before
the browser knows whether an old record exists. Offered writes
can be dropped and are distinct from committed slots.

The [check logs](checks.jsonl) cover the separate mask transfers during
roof picking. Both map and walk diagnostics had zero steady-state pixel
reads or maps over 300 gaps per scene and cache condition. Those runs
did not switch to a new picking tool. Newly visible targets can request
more metadata when the player does.

The first roof selection with cold model records gathered 365,656 bytes
in one read, including alignment. Blood received 362,872 bytes for 35
masks. With warm records the corresponding figures were 168,280 and
167,016 bytes for 11 masks. A cached sprite can provide its silhouette
directly. The game waits between frames for this result, so first use
of a new tool can still cost a frame. These input checks are separate
from the steady pacing test.

### Walking profile

The [entry and frame profile](walking.md) separates scene construction,
visible yards, mesh preparation and render-pass timings for #196.

Before grouping uploads, a diagnostic pass at HQ showed roughly 93 pairs
of vertex and index writes per frame. The forest had 13. Only two
successive solid draws per frame at HQ and eight in the forest repeated
a mesh, range and textures. That evidence favoured grouping the streams
and preserving Blood's existing visibility and scene order. We did not
add new culling, reorder geometry or instance draws.

These are final WebGPU diagnostic averages per frame over 300 gaps
after a cold start. Indexed draws include retained chunks. Adjacent
repeats only count successive depth-writing walk draws with matching
mesh, range and texture bindings. This is a limited test for batching
opportunities, not an estimate of GPU cost.

| View | Triangles | Indexed draws | Streamed draws | Adjacent repeats | Vertex writes | Vertex + index bytes | Uniform bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Map 2.8× | 157,185 | 15.3 | 4.0 | — | 1.00 | 293,433 | 17,093 |
| Map 0.5× | 166,564 | 15.3 | 4.0 | — | 1.00 | 961,965 | 17,093 |
| Walk at HQ | 808,209 | 91.7 | 92.9 | 2.0 | 1.01 | 517,633 | 47,108 |
| Forest | 193,007 | 160.0 | 13.0 | 8.0 | 1.01 | 176,099 | 44,144 |
| Moving walk | 685,602 | 95.6 | 81.3 | 2.8 | 1.11 | 470,556 | 45,135 |

There was one WebGPU submission per steady frame in all five scenes
and an equal number of vertex and index writes. Retained meshes can
still need fresh uploads when the camera moves. The moving walk uploaded
about 9.7 kB of texture data per frame on average. No new render pipelines
were created in these samples. Triangle and draw counts can vary with
elapsed time, camera path and nearby animation.

## Visual checks

The [per-image data](pixels.csv) gives counts at several thresholds. Each
pixel counts once when any RGB channel exceeds the threshold. On the
17 fixed 1280×720 views, 6,545 of 15,667,200 pixels differed by more than
8/255 (0.042%). This average hides concentrated changes. The largest
count was 1,365 on the Watchtower. The normal map had 289, the HQ walk
1,111, the forest walk 78, midnight 129 and the live mill lineup 24.
Including the two restored games and the two extra lighting checks,
8,887 of 19,353,600 pixels in 21 pairs exceeded the threshold (0.046%).

![Matched map, night, Watchtower, fire and build panel crops with an amplified RGB difference](comparison.png)

Left to right, the same native-resolution crops from WebGL 2 and WebGPU,
then the absolute RGB difference amplified eightfold. From top to bottom,
the live mill, night windows, Watchtower stone, a walking view, the
animal lineup and the construction palette. The central tower crop
shows the changed facets.

### Inside the atlases

The [overlapping-face audit](overlap.md) compares raw part IDs before
ink and downsampling and locates the corresponding model triangles.

The full-catalogue comparison matched model keys, pose indices, dimensions
and placements. It checked 16,125,441 interior and replicated gutter texels.
Colour differs by more than 8 in 10,685 of 7,776,190 interior pixels.
The surface plane differs by more than 8 in 1,061 of 6,693,683. There
are 939 colour alpha differences, including 79 texels on opposite sides
of the hit-test threshold. The picking checks passed, but individual
edge clicks can still disagree.

A separate cold/warm WebGPU check ended with identical positions and
bytes across both 4096×3584 sheets and all 13 levels, including the soil
and unused regions. That checks the actual growth repack, ordered cache
hits and skipped jobs. It makes no claim that GL's own scheduling is
repeatable on all worlds. The offline checks read 581,646,336 bytes of
sheets for comparison. These copies are excluded from the timing series.

### The same views after incremental loading

Fixed-step captures bypass the cache. To check the actual loading path,
the staged suite sends Pause before frame one, keeps the normal clock
for baking and IndexedDB and confirms that all art and snapshots have
finished. Once paused, the clock still controls messages, fluttering
flags and other effects. Comparing cold and warm pages three seconds
after each finished initially gave 8,453 WebGPU map pixels over 8.
A welcome message was still on screen on the faster page.

For the comparison below only, one final paused frame reads 60.125
seconds from open on both renderers. Each pair has the same camera and
tick 12,000. The per-frame timing and transfer runs never use that clock
override. Values are pixels over 8/255 in any RGB channel.

| View | GL vs GPU cold | GL vs GPU warm | GL cold vs warm | GPU cold vs warm |
| --- | ---: | ---: | ---: | ---: |
| Map 2.8× | 289 | 2,898 | 2,612 | 0 |
| Map 0.5× | 35 | 152 | 115 | 0 |
| Walk at HQ | 1,094 | 1,094 | 0 | 0 |
| Forest | 81 | 81 | 0 | 0 |

All four WebGPU frames were byte-identical across cold and warm starts.
Both WebGL walking views were also identical.

![A grain field after cold and warm WebGL loads, the matching WebGPU view and an amplified difference between the GL loads](staging.png)

All 2,612 changed pixels over 8 in the GL close map fall in the grain
field area. In the crop shown, just two pixels exceed 8 between WebGPU
and cold GL. This matches the scheduling sensitivity described in
[#191](https://github.com/RNGesus/roadfolk/issues/191). A single pair
does not establish which cache condition will show it on the next load.
The control in that comparison used the original WebGL shelf scheduling.

### Staged map sampling

For [#191](https://github.com/RNGesus/roadfolk/issues/191), build the browser
game and run the GL-only check on a hardware device.

```sh
tools/web-dev --once
node tools/webgpu/run.mjs sampling --output target/sampling >target/sampling.jsonl
```

This loads the seed 7 economy at tick 12,000 with a frozen game clock and
no sprite cache. The test clock ends one Studio slice after the first grain
stage or gives the baker enough time to finish both. A third schedule
changes earlier batches, including the ones that fill the sheet. The runner
checks that the two uploads really occurred on the requested frames and that
the model sheets were repacked. It compares the final camera, positions,
per-pose colour and surface hashes, replicated gutters, every smaller mip
level and the displayed RGB pixels at 0.5×, 2.8× and 3.5× zoom. The JSONL
records the hashes and upload frames. The output folder holds nine PNGs.
These artificial schedules are for pixel checks only.

Before the fix on Chromium 159 and Radeon Renoir, the two 2.8× runs had
matching sprite contents. Only the two grain stages moved. Their padded
origins changed from (3439, 2536) and (3606, 2536) to (3595, 2536) and
(3439, 2536). Filtering averages texels relative to the sheet origin. This
changed ten colour mip levels and 5,821 screen pixels, with 1,559 changing
by more than eight channel values. After the fix, all three schedules
matched at each zoom, including all 101 placed poses and twelve smaller
levels on each sheet. The Node host suite also checks the split and shared
slice placements with mock GL.

### Motion and saves

Each clip shows the GL control on the left and WebGPU on the right.
The comparison uses 60 lossless PNG pairs per scene, sampled from the
running game at the same fixed simulation steps. The MP4s are cropped
and compressed for viewing. Frame counts below refer to full images
before encoding.

| Three-second clip | Median pixels over 8 | Worst frame | What to look at |
| --- | ---: | ---: | --- |
| [Map](map.mp4) | 283 | 298 | Mill sails, smoke, moving workers and their shadows |
| [Walking and turning](traverse.mp4) | 593 | 1,265 | Castle, occlusion, fire, carriers, the moving horizon |
| [Repair](repair.mp4) | 500 | 533 | First tier finishing at tile (56, 44), yard and masonry replacement |
| [Zoom](zoom.mp4) | 89.5 | 292 | Map textures, trees and terrain from 2.8× to 0.523× and back |

The repair kept the same delivery site at (54, 45). WebGPU released 11
obsolete pictures. A single edge pixel in the moving walk can differ as
much as 234 levels. Small counts do not guarantee identical silhouettes.
The comparison contains 42 fixed-step and 16 staged still images, plus
480 film frames of 1280×720 each. The 58 browser screenshots produced
41,194,012 PNG bytes. The film frames produced 605,078,721 PNG bytes,
or 806,772,236 characters when passed through the base64 capture
interface. These are encoded sizes of the selected frames, outside
timed play. The browser does not expose the compositor's copy count.

Loading the existing `dig-economy-0c73355.sav` at tick 7,100 matched
17 buildings with 73 pixels over 8. A separate native save at tick
12,000 had 14 buildings including two staffed mills. The same dual-mill
frame differed at 108 pixels over 8. To generate that world, use
`sim.World.new(7)`, obtain the pods from `sim.pods.plan`, call
`sim.pods.build_plan` and tick the world 12,000 times. Encode it with
`contracts.encode_save` and use the runner's `captures --save` option.

### Independent review

Claude Opus 5.6 at high effort approved visual parity for ordinary play
in the original 17 still pairs and the map, walk and repair films. It
checked those 180 motion pairs numerically, inspected selected crops
and one frame from each of the three MP4s. It did not watch continuous
video. The repair changed on the same sampled frame in both renderers.
No WebGPU-only flicker was identified. A glitch shorter than the sampling
interval could escape this check. All 34 stills and 360 film frames from
the review reproduced byte for byte after the host recovery changes.

The matched images still have visible differences side by side. Opus
found faint changes to the Watchtower cracks and lighter facets, roughly
10–20 pixels on some magnified castle sills, small specks in fireplace
flames and a jagged edge under a roof ridge during the walk. The build
palette's shifted borders were fixed. On the animal review sheet the
ground behind some legs is locally about 15% darker on WebGPU. The
[rounding notes](design.md#why-the-pictures-match-as-closely-as-they-do)
explain a possible cause. We kept the original art and material functions.

The lead subsequently checked the new zoom film and the HQ walk at
ticks 9,600 and 14,400, separately from the Opus samples. Both backends
reported the same three camera zooms. The additional walks had 1,370
and 791 pixels over 8 at noon and midnight respectively. The castle
lighting, worker silhouettes and fire remained aligned in the crops.

An independent Opus correctness review initially requested changes to
the close path and cache fingerprint. The recheck approved correctness
and simplicity after the fixes. A follow-up test reproduced its
additional observation that queued input could be lost at close. The
final code preserves the last key and generates the cache fingerprint
as part of every web build.

## Loading and pacing by scene

All gaps are in milliseconds. Each statistic is the median of four page
statistics, including the per-page maximum. The ready range gives the
minimum and maximum of the four navigation-to-ready times. A page can
present a walk while map sprites continue to bake.

### Loading

| View | Cache | Renderer | Ready frame | p95 gap | Max gap | Ready range |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| Map 2.8× | cold | WebGL 2 | 591 | 48.2 | 193.8 | 17.57–27.67 s |
| Map 2.8× | cold | WebGPU | 480 | 48.5 | 291.8 | 13.61–14.16 s |
| Map 0.5× | cold | WebGL 2 | 569 | 50.8 | 196.2 | 17.27–17.77 s |
| Map 0.5× | cold | WebGPU | 477 | 50.3 | 290.5 | 13.88–14.06 s |
| Walk at HQ | cold | WebGL 2 | 1117 | 43.0 | 877.9 | 28.11–28.49 s |
| Walk at HQ | cold | WebGPU | 1010.5 | 39.4 | 842.6 | 23.94–24.32 s |
| Forest | cold | WebGL 2 | 1107 | 41.4 | 195.4 | 26.30–33.00 s |
| Forest | cold | WebGPU | 1006 | 37.8 | 248.1 | 22.74–23.01 s |
| Moving walk | cold | WebGL 2 | 1118 | 43.0 | 874.7 | 28.00–28.87 s |
| Moving walk | cold | WebGPU | 1009 | 39.4 | 848.9 | 23.95–24.26 s |
| Map 2.8× | warm | WebGL 2 | 92 | 92.1 | 197.1 | 3.90–4.82 s |
| Map 2.8× | warm | WebGPU | 47.5 | 104.8 | 162.6 | 2.43–2.69 s |
| Map 0.5× | warm | WebGL 2 | 86 | 92.7 | 189.4 | 3.71–4.25 s |
| Map 0.5× | warm | WebGPU | 47.5 | 123.4 | 164.2 | 2.82–2.97 s |
| Walk at HQ | warm | WebGL 2 | 615 | 34.7 | 864.6 | 13.61–13.76 s |
| Walk at HQ | warm | WebGPU | 571.5 | 36.5 | 855.0 | 12.08–12.23 s |
| Forest | warm | WebGL 2 | 611 | 31.0 | 191.0 | 12.32–12.76 s |
| Forest | warm | WebGPU | 567 | 32.2 | 164.4 | 11.09–11.24 s |
| Moving walk | warm | WebGL 2 | 620.5 | 34.8 | 898.8 | 13.56–16.02 s |
| Moving walk | warm | WebGPU | 572 | 34.8 | 850.9 | 12.08–12.20 s |

### Walking

Time from navigation to the first returned frame in first-person mode.
The HQ and moving walk have the same camera until steady sampling starts.

| First walking frame | Cache | WebGL 2 | WebGPU | Change |
| --- | --- | ---: | ---: | ---: |
| Walk at HQ | cold | 10.40 s | 10.21 s | −1.8% |
| Forest | cold | 9.60 s | 9.43 s | −1.7% |
| Moving walk | cold | 10.42 s | 10.21 s | −2.0% |
| Walk at HQ | warm | 10.34 s | 10.32 s | −0.2% |
| Forest | warm | 9.67 s | 9.50 s | −1.7% |
| Moving walk | warm | 10.45 s | 10.28 s | −1.6% |

### Steady play

Each page contributes 300 consecutive gaps after a three-second settling
period. FPS uses the elapsed time for those gaps. The count over 25 ms
can be fractional because it is the median of four counts.

| View | Cache | Renderer | Median | p95 | p99 | Max | Over 25 ms | FPS |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Map 2.8× | cold | WebGL 2 | 16.7 | 17.7 | 18.4 | 19.5 | 0 | 60.0 |
| Map 2.8× | cold | WebGPU | 16.7 | 17.4 | 17.9 | 18.1 | 0 | 60.0 |
| Map 0.5× | cold | WebGL 2 | 16.7 | 17.6 | 18.0 | 18.3 | 0 | 60.0 |
| Map 0.5× | cold | WebGPU | 16.7 | 17.3 | 17.8 | 18.0 | 0 | 60.0 |
| Walk at HQ | cold | WebGL 2 | 16.7 | 17.6 | 18.2 | 24.0 | 0 | 60.0 |
| Walk at HQ | cold | WebGPU | 16.7 | 17.2 | 20.4 | 23.4 | 0 | 60.0 |
| Forest | cold | WebGL 2 | 16.7 | 17.4 | 22.2 | 23.1 | 0 | 60.0 |
| Forest | cold | WebGPU | 16.7 | 17.1 | 17.4 | 22.5 | 0 | 60.0 |
| Moving walk | cold | WebGL 2 | 16.7 | 17.8 | 19.2 | 36.4 | 1 | 60.0 |
| Moving walk | cold | WebGPU | 16.7 | 17.4 | 22.9 | 35.5 | 1 | 60.0 |
| Map 2.8× | warm | WebGL 2 | 16.7 | 17.6 | 18.1 | 18.4 | 0 | 60.0 |
| Map 2.8× | warm | WebGPU | 16.7 | 17.3 | 17.8 | 18.1 | 0 | 60.0 |
| Map 0.5× | warm | WebGL 2 | 16.7 | 17.6 | 18.4 | 18.9 | 0 | 60.0 |
| Map 0.5× | warm | WebGPU | 16.7 | 17.2 | 17.7 | 17.9 | 0 | 60.0 |
| Walk at HQ | warm | WebGL 2 | 16.6 | 17.8 | 23.5 | 61.1 | 1 | 59.8 |
| Walk at HQ | warm | WebGPU | 16.7 | 17.2 | 18.4 | 59.5 | 2 | 59.8 |
| Forest | warm | WebGL 2 | 16.7 | 17.4 | 18.5 | 23.4 | 0 | 60.0 |
| Forest | warm | WebGPU | 16.7 | 17.2 | 17.6 | 22.9 | 0 | 60.0 |
| Moving walk | warm | WebGL 2 | 16.7 | 17.9 | 23.8 | 61.0 | 2.5 | 59.8 |
| Moving walk | warm | WebGPU | 16.7 | 17.4 | 23.1 | 59.9 | 3 | 59.7 |
