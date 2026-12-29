# Ground shading and silhouette edges

[Issue #198](https://github.com/RNGesus/roadfolk/issues/198) asked whether the
dark patch under the animals and the hit-test differences affect ordinary
play. The ground patch comes from different values of the material hash
at one lattice point. A few edge pixels also select different map tiles.
These results come from one Radeon Renoir running Chromium 159 at
1280 × 720, with the original release Wasm (`702f3f974f10`).

## Reproduce

Run from the checkout root. The [comparison runner](README.md#reproduce)
uses a disposable origin and one renderer per page. These are untimed
diagnostics. The game itself has no probe mode.

```sh
python3 -I tools/web-dev.py --once
python3 -I tools/webgpu/run.py verify >target/edges.jsonl
python3 -I tools/webgpu/run.py captures --output target/ground \
  --scenes animals walk forest lattice-animals noise-animals \
  lattice-walk noise-walk lattice-forest noise-forest picks
python3 -I tools/webgpu/run.py motion --scenes traverse --output target/motion
python3 -I tools/webgpu/pixels.py target/motion
```

## What darkened the ground

The `lattice-` captures replace only the ground fragment output. Red
and green encode the two integer lattice coordinates plus 128, clipped
to the output range. Blue shows the hash at the lower corner. The
`noise-` captures show that hash, coarse noise and fine noise in RGB.
The game still supplies the geometry, material functions and camera.
Read a ground pixel clear of silhouettes, shadows and blended effects.
The outputs are 8-bit values after rendering.

| Animal lineup, pixel (1073, 400) | WebGL 2 | WebGPU |
| --- | --- | --- |
| Ordinary RGB | 132, 98, 28 | 110, 82, 23 |
| Lattice X + 128, Y + 128, hash | 127, 127, 255 | 127, 127, 0 |
| Hash, coarse noise, fine noise | 255, 255, 39 | 0, 1, 39 |

Both renderers sampled (−1, −1, 0). The coarse noise changed almost
the full range, while the fine noise matched. Substituting these samples
into `0.88 + 0.16 × coarse + 0.10 × fine` after dividing each by 255
predicts a 15% drop. This supports the [fractional wrap explanation](design.md#why-the-pictures-match-as-closely-as-they-do).
It does not identify a particular compiler instruction.

In the animal view, 4,689 pixels had matching cell coordinates and a
hash difference of at least 250 in both probes. All were in that cell.
Of those, 714 differed by more than eight in a channel in the normal
frame. Neither the HQ nor the forest walk had that near-full-range
hash difference. The ordinary frames had 1,246, 1,111 and 78 pixels
over eight respectively, including differences outside the ground.

An experiment using a fused multiply-add for the fractional scaling
produced byte-identical WebGPU images for the lineup and the three
noise views. Changing the shared paint function would also affect the
models and mills. The shipped materials are unchanged.

## Pointer hits

The WebGPU catalogue row in `verify` reports `atlas.maskEdges` by model
and pose, with top-left sprite coordinates and the two alpha bytes.
The [full list](alpha-edges.csv) contains 79 crossings of the inclusive
128 threshold in 7,776,190 colour texels. They occur in 50 poses of 30
model keys. Animation repeats several of the same edges.

| Model group | Affected poses | Crossings |
| --- | ---: | ---: |
| Buildings excluding the castle | 32 | 56 |
| Castle | 1 | 2 |
| Nature | 10 | 13 |
| Ruins | 2 | 2 |
| Portal arch and oval | 2 | 3 |
| Animals | 3 | 3 |

The Mint accounts for 21 crossings and the Iron Smelter for 10.
In 41 cases the alpha moved from 143 to 127, in 35 from 127 to 143,
in two from 127 to 159 and in one from 159 to 127. Moving the universal
threshold would affect both directions and unrelated sprites.

For the seed 7 economy at tick 12,000 I projected the changed texels
through the actual map quads. I sent mouse movements at integer pixels
inside those texels with the removal tool active. The paired launches
had identical camera, tick and quad coordinates. The hovered tile differed
at 3 of 12 tested points at 2.8×, 4 of 9 at 3.1× and 4 of 9 at 3.5×.
These were deliberately selected boundary points, so the ratios say
nothing about the frequency during play.

| Screen at 2.8× | Pose and texel | Alpha GL / GPU | GL tile | GPU tile |
| --- | --- | --- | --- | --- |
| 930, 254 | Soybean Farm 0 at (18, 179) | 127 / 159 | 35, 30 | 36, 30 |
| 715, 398 | Castle 0 at (404, 780) | 127 / 143 | 33, 32 | 32, 32 |
| 852, 474 | Iron Smelter 4 at (33, 175) | 143 / 127 | 35, 34 | 34, 34 |

The `picks` capture exercises these three pixels through the real event
listeners. It records the hovered tile and first-click confirmation
state, cancels any pending removal and checks the building, flag and
road counts. The earlier [roof check](verification.md#what-ran) tests
the interior of the HQ silhouette. That point still selects the HQ.
The diagnostic allows for different rasterization on other drivers.

## Motion

All 60 pairs in the [moving walk](traverse.mp4) were compared at game
resolution. The median count of pixels with a channel difference above
eight was 593. The maximum was 1,265 in frame 4. In the magnified
samples, the differences trace the underside of a turret roof and
small spots on the edges of the flames. The roof outline against
the sky and the overall position of the fire stayed aligned.

![Animal ground, turret eave and fireplace in GL, WebGPU and amplified RGB difference](edge-samples.png)

Each row contains a 156 × 94 crop, shown at 2×. Left to right are GL,
WebGPU and the absolute RGB difference amplified eightfold. Crop origins
are (991, 351) on the animal lineup, (85, 245) in walking frame 160
and (1129, 499) in frame 10. The three crops contained 222, 84 and 168
pixels over eight respectively. Geometry overlaps and map sprite
placement are tracked separately in [#192](https://github.com/RNGesus/roadfolk/issues/192)
and [#191](https://github.com/RNGesus/roadfolk/issues/191).
