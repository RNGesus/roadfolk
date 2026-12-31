# Ground shading and silhouette edges

> Historical comparison. Run the paired commands below at
> [283cf522](https://github.com/RNGesus/roadfolk/blob/283cf52229b83c6da67e7d77a7ace1aee78446c1/docs/webgpu/README.md#reproduce).
> For current WebGPU checks, see [the runner guide](README.md#reproduce).

[Issue #198](https://github.com/RNGesus/roadfolk/issues/198) asked whether the
dark patch under the animals and the hit-test differences affect ordinary
play. The ground patch comes from different values of the material hash
at one lattice point. A few edge pixels also select different map tiles.
These results come from one Radeon Renoir running Chromium 159 at
1280 × 720, with the original release Wasm (`702f3f974f10`).

## Reproduce

Run from the checkout root. The [comparison runner](https://github.com/RNGesus/roadfolk/blob/283cf52229b83c6da67e7d77a7ace1aee78446c1/docs/webgpu/README.md#reproduce)
uses a disposable origin and one renderer per page. These are untimed
diagnostics. The game itself has no probe mode.

```sh
tools/web-dev --once
node tools/webgpu/run.mjs verify >target/edges.jsonl
node tools/webgpu/run.mjs captures --output target/ground \
  --scenes animals walk forest lattice-animals noise-animals \
  lattice-walk noise-walk lattice-forest noise-forest picks
target/release/pixels target/ground --ground
node tools/webgpu/run.mjs motion --scenes traverse --output target/motion
target/release/pixels target/motion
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

The comparator selects pixels whose colours changed in both noise
probes, whose encoded cell coordinates match across drivers, and whose
hash bytes match between the two probes on each driver. This filters
out unchanged materials and many blended edges. It cannot identify
every ground fragment. In the HQ and forest walks 90.5% and 85.4% of
selected pixels respectively reached a coordinate channel limit, so
the encoded positions there cannot identify a unique cell.

| View | Selected pixels | Lower-corner hash difference ≥250 | Coarse noise difference >30 | Fine noise difference ≥250 |
| --- | ---: | ---: | ---: | ---: |
| Animal lineup | 155,095 | 4,689 | 2,453 | 1 |
| HQ walk | 142,172 | 0 | 0 | 2 |
| Forest walk | 282,970 | 0 | 0 | 0 |

All 4,689 large lower-corner differences in the animal lineup were at
(−1, −1). Interpolation also uses the other corners. The 2,453 pixels
with a coarse difference above 30 span four cells, with 1,705 in
(−1, −1), 392 in (−2, −1), 256 in (−1, −2) and 100 in (−2, −2).
They include 1,151 of the 1,246 pixels whose ordinary colour differs
by more than eight in a channel.

The HQ walk has a smaller **fine-noise** patch. At (438, 678), the two
noise captures read (138, 183, 253) and (138, 183, 2). The ordinary RGB
changed from (143, 133, 50) to (129, 121, 44). Within x = 424–453 and
y = 670–685 inclusive, 56 pixels differed by more than eight in fine
noise, while coarse noise stayed within one. Seven pixels differed by
more than eight in ordinary colour, with a maximum difference of 14.
The probes do not identify the specific fine-grid corner responsible.

As a separate one-off test I changed the walk shader in the diagnostic
page to use `fma(q, vec3f(17.0), -floor(q) * 17.0)` in place of
`fract(q) * 17.0`, where `q = input * 0.3183099 + 0.1`. The WebGPU
lineup and three noise captures were byte-identical to their originals.
Changing the shared paint function would also affect the models and
mills. The shipped materials are unchanged.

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

In a separate one-off check of the seed 7 economy at tick 12,000, I
projected the changed texels through the actual map quads. I sent
mouse movements at [30 recorded integer pixels](edge-points.csv)
inside those texels with the removal tool active. The paired launches
had identical camera, tick and quad coordinates. The hovered tile differed
at 3 of 12 tested points at 2.8×, 4 of 9 at 3.1× and 4 of 9 at 3.5×.
These were deliberately selected boundary points, so the ratios say
nothing about the frequency during play.

I repeated three of those points with the `picks` capture. It sends a
single click through the real event listeners and records whether the
game asks for confirmation. Both pages cancelled every pending removal
and kept the original building, flag and road counts.

| Screen at 2.8× | Pose and texel | Alpha GL / GPU | GL tile | GPU tile | Confirmation GL / GPU |
| --- | --- | --- | --- | --- | --- |
| 930, 254 | Soybean Farm 0 at (18, 179) | 127 / 159 | 35, 30 | 36, 30 | Yes / Yes |
| 715, 398 | Castle 0 at (404, 780) | 127 / 143 | 33, 32 | 32, 32 | No / No |
| 852, 474 | Iron Smelter 4 at (33, 175) | 143 / 127 | 35, 34 | 34, 34 | Yes / No |

The Iron Smelter edge changes whether the click selects a target for
removal. The [roof check](verification.md#what-ran) tests the interior
of the HQ silhouette, where both renderers select the HQ. The diagnostic
records outcomes on other drivers without requiring the same discrepancy.

## Motion

All 60 pairs in the [moving walk](traverse.mp4) were compared at game
resolution. The median count of pixels with a channel difference above
eight was 593. The maximum was 1,265 in frame 4. In the magnified
samples, the differences trace the underside of a turret roof and
small spots on the edges of the flames. The roof outline against
the sky and the overall position of the fire stayed aligned.

![Animal ground, HQ grass, turret eave and fireplace in GL, WebGPU and amplified RGB difference](edge-samples.png)

Each row contains a 156 × 94 crop, shown at 2×. Left to right are GL,
WebGPU and the absolute RGB difference amplified eightfold. Crop origins
are (991, 351) on the animal lineup, (359, 623) on the HQ walk,
(85, 245) in moving frame 160 and (1124, 499) in frame 10. The crops
contained 222, 7, 84 and 168 pixels over eight respectively. Geometry overlaps and map sprite
placement are tracked separately in [#192](https://github.com/RNGesus/roadfolk/issues/192)
and [#191](https://github.com/RNGesus/roadfolk/issues/191).
