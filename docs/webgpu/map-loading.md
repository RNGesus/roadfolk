# The first map frame and loading stalls

> Historical two-renderer comparison. Run the paired commands below at
> [283cf522](https://github.com/RNGesus/roadfolk/blob/283cf52229b83c6da67e7d77a7ace1aee78446c1/docs/webgpu/README.md#reproduce).
> For current WebGPU checks, see [the runner guide](README.md#reproduce).

[Issue #195](https://github.com/RNGesus/roadfolk/issues/195) follows up on
the [original comparison](README.md). Finishing the catalogue faster did
little for the first frame because the browser built all the current
landmarks before drawing any of the map.

## Where the time went

I used a separate diagnostic copy of the runner to time adapter and
pipeline promises, intervals between Wasm imports and the host work in
each frame. I also logged model and figure counts, sheet allocations,
uploads and pending metadata reads. These observations explain the choice
of changes. They come from instrumented pages, separate from the timing
series below.

- On a cold 2.8× map the adapter request took 21.5 ms, the device request
  1.7 ms and the six parallel compute pipelines 8.4–10.6 ms each. Wasm
  compilation took 8.1 ms and overlapped other setup. These intervals
  cannot be added to estimate startup time.
- The first frame spent 158.4 ms between its clock read and the first
  sheet refresh. `Studio.follow` requested the geometry for every landmark
  there. The first figure then took another 22.2 ms before its first
  texture update. The first on-screen model still had to finish its sun,
  sky, pose and shadow work. An interactive frame can therefore show
  terrain and controls before the town is fully illustrated.
- At 35 ready models, a fresh sort recovered room on sheets of the
  existing height. At 70, another same-height attempt failed partway
  through. The game created **four** textures for the two attempts,
  filing 190 pictures in one frame on the cold 2.8× page. At 0.5× it
  filed 189 and spent 132 ms in 69 texture updates. Those updates include
  uploading ground shadows again. A warm load can also re-upload cached
  CPU pictures during the failed attempt.
- The initial still-mill read took about 1 ms. The two 2.8× pages required
  no further silhouette reads while loading. At 0.5× nine more batches
  became necessary as distant landmarks appeared. The longest wait was
  83.7 ms. The extra frames also include the normal draw, submission
  and browser scheduling costs. The mask still has to arrive before the
  next input is interpreted.
- On the original cold 2.8× diagnostic page, optional cache persistence
  transferred 34,176,912 bytes back to Wasm through 63 model snapshots.
  That page had no outstanding snapshots at readiness. Other pages can
  finish submitting art before optional persistence catches up. On the
  updated build the fourth measured cold 0.5× launch had four snapshots
  pending then. They drained 33.9 ms later, during the three seconds
  before the runner began measuring steady play. The comparison checks
  the final images independently of the hit count.

## What the sky copies cost

The full offline catalogue encoded 3,800,053,764 bytes of device-local
texture copies. Of these, 2,280 sky cells (95 models × 24 directions ×
640 × 640 × 4 bytes) account for 3,735,552,000 bytes, or 98.3%. These
are copies between textures on the device. They do not pass through
Wasm or measure peak memory use.

For a separate diagnostic I enabled WebGPU timestamp queries on the
existing device. I placed timestamps at both ends of each render and
compute pass in the original release catalogue. For each of the 2,280
copies I measured from the end of the sky render pass to the start of
the next pass in that encoder. All 2,280 intervals were available on
each run. They include any transitions and synchronization between
passes. The queries themselves may affect scheduling.

| GPU intervals summed over the whole catalogue | Run 1 | Run 2 | Run 3 |
| --- | ---: | ---: | ---: |
| Rendering the sky cells | 1,525 ms | 1,655 ms | 1,663 ms |
| Gaps containing the sky copies | 200 ms | 228 ms | 270 ms |
| Mip generation | 7.6 ms | 7.6 ms | 7.7 ms |

A direct atlas render could be worth studying for catalogue throughput.
The gap totals cannot predict the savings because the render targets
and resolve costs would change. Preserving the [three boundary cells](design.md#why-the-pictures-match-as-closely-as-they-do)
also matters. No sky copies run on the first frame of the staged map
in these captures. I left the sky rasterization path unchanged.

## Scheduling and repacking

Interactive WebGPU map startup prepares one missing landmark per frame,
before starting the normal model queue. The bank retains request order
within each priority group, and the real baking and cache-hit paths still
advance the same prefix. On the first four frames of a cold prototype
the work inside a callback took 48, 27, 54 and 50 ms respectively. The
first few frames can show a loading panel at zero while this happens.
A start directly on foot keeps the walk loading panel and the original
schedule. Fixed captures, native and WebGL launches, part-colour views,
later world changes and live restoration keep their existing preparation.

On a full sheet the WebGPU path now tries the existing packing algorithm
on a temporary set of shelves. It includes the smoke dot, still mill,
base pictures and every additional pose in the sorted repack. If those
shelves cannot fit, it goes straight to the next height. A successful
same-height repack still wins. The trial does no texture work. The
normal filing loop remains responsible for allocation failures and any
further growth. No new device, atlas layout, shader, save or cache format
is needed.

## Release timings

Chromium 159, Linux, Radeon Renoir, 1280 × 720, seed 7 economy, 12,000
warmup ticks. Each series used the hardware lock, an explicit renderer,
one discarded round and four measured rounds with alternating renderer
order. I ran the builds in separate sessions, so machine conditions
can also contribute to differences between builds.
The control Wasm starts with `702f3f974f10`. The updated build starts with
`7ddf03a40f1d`. Both versions used the same compiler, assets and renderer
settings. The browser default changed between the two revisions. These
commands select each renderer explicitly.

```sh
tools/web-dev --once
node tools/webgpu/run.mjs first --runs 4 >target/first.jsonl
node tools/webgpu/run.mjs play --runs 4 --scenes map far >target/maps.jsonl
tools/webgpu/report target/first.jsonl target/maps.jsonl --csv target/maps.csv
node tools/webgpu/run.mjs verify
node tools/webgpu/run.mjs staged --scenes map far --output target/staged
node tools/webgpu/run.mjs diagnostics --scenes map far >target/transfers.jsonl
```

The `first` series stops the game after one frame, with the sprite cache
off. Times are medians in milliseconds from navigation. The completion
measurement fences the work already submitted to the GPU. The next
refresh callback does not prove that the display presented the frame.

| Milestone | GL before | GL after | WebGPU before | WebGPU after |
| --- | ---: | ---: | ---: | ---: |
| Game open | 397.8 | 405.7 | 298.3 | 291.0 |
| First return | 586.8 | 598.0 | 500.3 | 335.6 |
| Next refresh callback | 603.2 | 616.0 | 507.2 | 338.4 |
| GPU completion | 597.9 | 610.2 | 563.8 | 395.8 |

WebGPU completion fell 29.8% from its prior median and finished 35.1%
sooner than the updated GL control. That clears the 20% startup goal on
this device. The measured WebGPU completions ranged from 391 to 422 ms,
against 592 to 628 ms for GL. The trade-off is that more of the model
preparation now happens after the first frame.

### While the game continues

The [100 release launches](map-loading.csv) include both builds, the
separate first-frame series and all rounds, including round zero. The
tables below compare the original and updated builds in milliseconds.
Each cell gives the median of four measured runs per build. First is
the return of the first frame during play, without an extra fence.
Ready includes all required art. The loading columns summarize gaps
between frames up to that point.

| Zoom | Cache | API | First | Ready | Loading p95 | Loading max |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| 2.8× | cold | GL | 613.8 → 610.0 | 17,980 → 17,499 | 48.6 → 49.0 | 196.9 → 200.2 |
| 2.8× | cold | WebGPU | 477.1 → 321.4 | 13,927 → 13,631 | 50.0 → 49.7 | 252.4 → 133.7 |
| 2.8× | warm | GL | 587.2 → 598.9 | 4,277 → 4,329 | 93.5 → 90.2 | 190.2 → 191.4 |
| 2.8× | warm | WebGPU | 486.0 → 331.2 | 2,659 → 2,378 | 121.3 → 112.8 | 159.2 → 163.8 |
| 0.5× | cold | GL | 607.8 → 606.2 | 17,969 → 17,423 | 50.0 → 49.2 | 196.1 → 198.9 |
| 0.5× | cold | WebGPU | 478.1 → 326.1 | 14,111 → 13,929 | 52.6 → 50.7 | 227.3 → 143.6 |
| 0.5× | warm | GL | 590.9 → 583.0 | 4,063 → 4,038 | 93.3 → 91.5 | 187.7 → 187.8 |
| 0.5× | warm | WebGPU | 484.6 → 334.9 | 2,796 → 2,510 | 129.2 → 110.5 | 160.8 → 155.7 |

Cold WebGPU loading peaks at 2.8× ranged from 192 to 329 ms before the
change and 122 to 181 ms after. At 0.5× they ranged from 156 to 319 ms
before and 126 to 167 ms after. Warm results were mixed. The longest
gap at 2.8× increased by 4.6 ms even though the p95 fell. Warm loading
p95 on WebGPU was still higher than on GL at both zooms, 112.8 versus
90.2 ms at 2.8× and 110.5 versus 91.5 ms at 0.5×. Both builds
still have perceptible pauses while the cache fills. Cold readiness
improved on GL as well, so the small difference in total cold time
between WebGPU builds could reflect run conditions.

| Zoom | Cache | GL steady p95 | WebGPU steady p95 | GL steady p99 | WebGPU steady p99 |
| --- | --- | ---: | ---: | ---: | ---: |
| 2.8× | cold | 17.5 → 17.5 | 17.2 → 17.4 | 18.2 → 18.4 | 17.5 → 17.8 |
| 2.8× | warm | 17.6 → 17.7 | 17.4 → 17.5 | 18.2 → 18.1 | 17.8 → 17.9 |
| 0.5× | cold | 17.4 → 17.6 | 17.2 → 17.3 | 17.9 → 18.0 | 17.6 → 17.6 |
| 0.5× | warm | 17.7 → 17.6 | 17.2 → 17.4 | 18.4 → 18.1 | 17.5 → 17.8 |

Each page recorded 300 steady gaps. The updated WebGPU medians were
within 0.3 ms of the originals. No measured page of either renderer on
the updated build had a steady gap above 25 ms. In the measured rounds
of the original build, all such gaps occurred on three warm pages in
round four, affecting both renderers. The discarded GL warm-up at 0.5×
also had ten. The comparison retains round four. It does not show
a general improvement in steady play.

## Presentation and image checks

I captured the first frame separately on each renderer at both zooms
and on a walking launch. Both maps showed the terrain, roads, flags,
town layout and controls. The unfinished buildings had their usual
temporary footprints. Only the map showed the model progress panel.
The walking launch showed the message about getting the town ready
to walk in.

All eight staged 1280 × 720 RGB images matched the original release
pixel for pixel within their renderer, across both zooms and both cache
states. The WebGPU cold and warm pages also matched the original colour
and surface hashes over all 13 mip levels. The atlas check covered 101
poses and 14,125,483 interior and gutter texels on each load. The
offline 151-pose catalogue kept the same GL versus WebGPU differences,
including 10,685 colour pixels over eight levels, 1,061 surface pixels
and 79 colour-mask crossings.

## Transfers during interactive loading

I ran a separate diagnostic page per renderer, zoom and cache state
on each build. These are WebGPU setup totals through the ready frame.
Each row reproduced at both zooms. The warm pages had 54 model cache
hits. Figure hits varied, so the exact byte counts describe these runs.

| Cache | Poses baked | GPU pictures filed | Device-local texture copy bytes | Texture upload bytes |
| --- | ---: | ---: | ---: | ---: |
| Cold | 149 → 149 | 349 → 255 | 3,911,356,344 → 3,854,823,608 | 82,266,812 → 68,555,452 |
| Warm | 75 → 75 | 106 → 79 | 1,688,687,128 → 1,647,237,220 | 181,569,628 → 152,775,440 |

Skipping the failed repack saved 94 GPU picture filings cold. The work
still used one device and completed 93 models and 536 figures. Cold
queue submissions rose from 633 to 648 at 2.8× and from 638 to 643 at
0.5× as preparation spread over more frames. The cold 2.8× page still
mapped 39,016,208 bytes in 64 calls. At 0.5×, where the game also needs
distant silhouettes, maps changed from 73 to 75 calls and 39,278,264 to
39,277,928 bytes.

Both cold pages on each build returned 34,176,912 bytes in 63 optional
model snapshots to Wasm by steady play. On the updated 2.8× diagnostic
page, two of those snapshots (157,920 bytes) finished after the ready
frame. Counting only setup would incorrectly suggest a readback saving.
