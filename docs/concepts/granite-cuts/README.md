# Stone heap 0: two quarry cuts

[Painting and models](lineup.png) · [2.8× map](gameplay.png) · [4× sprite details](details.png) · [Walk angles](angles.png) · [Camera move](motion.mp4)

This is one contact from [#192](https://github.com/RNGesus/roadfolk/issues/192),
not a clean catalogue. On the stub (top row of the details), the joint between
the two pale tops takes a sharp detour into the right-hand rock on WebGPU.
On the next size up (bottom row) the diagonal shifts and has a small kink.
Both are subtle on the map. The joint itself is intentional.

The main crag and the smaller one at (−1, 1.8) both stopped at z = 1.7 or
3.2. Give the smaller rock 1.001 times the cut height, a step of 0.0017 or
0.0032 model units. Its full height is 4.1, below the next cut at 5.6, so
neither of the two larger sizes changes. No change to the part IDs, rock
seeds, mesh counts or bounds.

## What changed

Baseline `bba8bec6`, Blood 0.0.29, Radeon Renoir, Chromium 159. These are
**native GL vs WebGPU**, using the same build on both sides of each
comparison. Both contacts are IDs 3 / 6, pose 0. Boxes are inclusive in the
final sprite; the last two columns measure the entire original box.

| Nature index | Example triangles | Box | Raw ID changes | Coplanar samples | Pixels over 8 RGB | Peak |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| 8 (stub) | 92 / 215 | (96,42)–(103,45) | 62 → 3 | 59 → 0 | 24 → 0 | 74 → 2 |
| 9 | 107 / 273 | (77,42)–(88,48) | 99 → 4 | 95 → 0 | 52 → 0 | 94 → 2 |

Across the whole sprites, six and two pixels respectively still differ by
more than eight RGB levels. Five cross-renderer alpha differences remain on
the stub, none on the second size. Every alpha byte matched before/after
within each renderer. The other 150 poses retained their audit results.

Across 96 models / 152 poses, raw disagreements went from 4,803 to 4,649;
covered disagreements from 4,565 to 4,411; coplanar candidates from 3,549
to 3,395 (56 poses of 32 models remain). These include the Castle (239),
legacy HQ (137), Brewery (135), Storehouse (93), Armory (72), Farm (65)
and Donkey Breeder (49). Mint and Bakery account for 714 and 504 samples
across seven and six poses respectively. These counts do not establish
visible defects. For example, the Brewery contacts 97/98 and 97/99
peak at four levels, whereas the two contacts with the ridge board at
its gable peak at 70 and 78. Roof joints need their own assessment.

## Recheck

- `tools/blood test live3d -k 'two lowest cuts'` checks the two distinct cap
  heights on the generated geometry. `tools/web-dev --once` then
  `node tools/webgpu/run.mjs verify --seams` gives the **separate WebGPU
  exact-tie** check: 59 → 58 raw, 52 → 51 coplanar. It only caught one
  sample on index 9 and none on 8. This is not the historical WebGL check.
- To compare native GL with the normal WebGPU page, I used disposable
  instrumentation with the existing [overlap diagnostic](../../webgpu/overlap.md).
  In a `bake` test, queue the seed 7, 128×128 economy with `queue_for_world`
  and `queue_all_buildings(.Large)`. For each key in `bank.order`, use
  `next_model`, `Baker.start` and `Baker.step`. After each unfinished step
  with `job.base` present, save `job.room.parts` using `read_target_rgba_raw`
  at twice the camera width and height, and the frame's `rgba` bytes
  (base for pose 0, otherwise the last of `job.frames`). Match by key and
  pose, not atlas coordinates. In a copy of `tools/webgpu` under `target/`,
  pass the native part bytes instead of `reference.bytes` to `inspect` in
  `seams.js`, and native frame bytes instead of `before.get(name).colour`
  to `colourIn` in `measureSeams`. Run that copy's `run.mjs verify --seams`.
  The detail crops are 64×48 at (66,20) and (51,20).
- For the native map and walk, use an isolated `ROADFOLK_SAVE_DIR` with
  `autosave.sav` from `sim.World.new(7)` with `map.object` set to `.Rock(2)`
  at (25,32) and `.Rock(4)` at (26,32). Both nodes select shape 0. Use
  `--continue --look-at 25,32 --zoom 2.8 --size 1280x720` for the map
  (crop 268×136 at 550,280), and `--lineup --nature --zoom 2.8 --size
  1600x1000` for the lineup. For the film, use `--continue --subject 25,32
  --key '9,-21,22 9,0,1' --key '15,-20,26 9,-1,1' --size 768x432 --seconds 2
  --fps 30 --film DIR`. The camera moves; the rocks are static. The two
  `film.json` files matched. Angles: frames 1, 30 and 60, before above
  after. Clip: crop 696×344 at (36,56), before left, after right.
