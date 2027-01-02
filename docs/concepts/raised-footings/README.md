# Raised footings in the walk

The left column shows `201668de`. The right shows `f502fc9f`. Each pair uses
the same camera and crop at native resolution.

## Fisher and Farm

The Fisher's path continues onto the level yard. The bevel narrows at the
uphill end of the Farm wall, closing the green seam under the yard.

![Fisher from the front and beside the boat, then the back of the Farm](fisher-farm.png)

## Quarry and Iron Mine

The same stones turn the corners and run down into the slope. The last two
rows show the downhill face and the shallow rear edge of the Iron Mine.

![Quarry, then the front and back of the Iron Mine](quarry-iron-mine.png)

## Reproduce the views

Run this command on each revision, substituting the values below in row order.

```sh
tools/capture --demo --seed 7 --warmup 9600 --size 1280x800 --walk \
  --look-at X,Y --circle DEGREES,STEPS --look-up PITCH --screenshot FILE.png
```

| View | `--look-at` | `--circle` | `--look-up` | Crop |
|---|---|---|---|---|
| Fisher front | 39,26 | -18,1.32 | -8 | 600x224+328+334 |
| Fisher side | 39,26 | 54,1.04 | -19 | 600x204+278+319 |
| Farm rear | 27,30 | 154,1.65 | 8 | 600x202+374+498 |
| Quarry | 32,38 | -8,1.8 | -2 | 600x197+340+378 |
| Iron Mine front | 41,39 | 12,1.9 | 3 | 600x176+349+354 |
| Iron Mine rear | 41,39 | 172,1.95 | 2 | 600x180+360+371 |

## Verification

The mesh test in `pkg/walk/build_tests.blood` checks that the cap is level and
every open edge lies below ground. Native and WebGPU captures on the AMD GPU
agreed visually at the Fisher side and Iron Mine corner. For the corner,
use `--look-at 41,39 --circle -48,1.23 --look-up -12`.
The two map views at zoom 2.8 matched byte for byte.
In the six isolated lineups, four pixels changed on the Farm and one on the
Quarry. The Fisher, Iron Mine, Mill and Bakery matched exactly.
