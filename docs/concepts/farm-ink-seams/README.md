# Farm joints

[Painting and model](lineup.png) · [2.8× gameplay](gameplay.png) · [Sprite details](details.png) · [Native angles](angles.png) · [Two seconds on the map](motion.mp4)

The [Farm pass](https://github.com/RNGesus/roadfolk/issues/239) uses the
[overlap diagnostic](../../webgpu/overlap.md) on the Farm's only pose.
The baseline is `072bf0a5`, Blood 0.0.26, Chromium 159, Radeon Renoir, seed 7.
Each row compares GL with WebGPU in the same inclusive rectangle of the
389 × 296 final colour sprite. The last two columns measure RGB differences
across the whole box. Alpha matched in all three boxes on both builds.

| Contact and original IDs | Top left to bottom right | Coplanar samples | Pixels over 8 | Peak |
| --- | --- | ---: | ---: | ---: |
| Window and door, 19 / 64 | (275,163) to (276,183) | 122 → 0 | 16 → 0 | 35 → 2 |
| Barn thatch, 19 / 30 | (119,86) to (123,91) | 49 → 0 | 27 → 0 | 107 → 1 |
| Wheat fence, 63 / 72 | (144,188) to (149,201) | 35 → 0 | 0 → 0 | 7 → 2 |

The detail sheet enlarges the sprites 4×. Its first three rows follow the
table. The fourth shows the same thatch construction on the house.

- **Yard.** Baseline triangles 18422 and 19792 lie at x = −3.28. The
  short window post starts just 0.01 units along the wall from the taller
  door jamb. The jamb now frames both openings. It overlaps the window
  by 0.02 units and the lintel and stone sill still meet it.
- **Barn.** ID 19 recurs on a different part. Triangles 10533 and 11016
  are the flat ends of the top two courses on the yard side at x = 2.87.
  The rounded ridge cap also ends there. Leave the bottom course and cap
  in place and shorten each successive course at the exposed end by
  0.0001 more model units. This retains the lap, clears the broken ink
  below the cap and also separates the house courses at y = 9.67. The
  opposite ends face away from the bake camera and remain unchanged.
- **Fence.** Triangles 38301 and 38695 belong to two posts at (2.8, −2.7).
  The low contrast hid the duplication at gameplay scale. Keep the 1.54158
  post and omit the 1.41027 post. Both rails still meet it. Both omitted
  timbers reserve their ink IDs and the fence still takes its random draws.

Across the sprite, raw ID disagreements fell from 482 to 84 and coplanar
samples from 462 to 65. Pixels over eight fell from 217 to 47. The 18
cross-renderer alpha differences remain, with **every alpha byte unchanged
within each renderer**. The other 151 poses kept their audit results.
The largest remaining contact is the cart bed and side board (129 / 134,
29 samples, 10 pixels over eight). The window crosses are intentional
joints with peaks of six or less. This pass leaves those and the other
unrelated contacts alone.

## Recheck the boxes

Use two disposable copies of [283cf522](https://github.com/RNGesus/roadfolk/tree/283cf52229b83c6da67e7d77a7ace1aee78446c1).
Its paired runner checks 96 models and 152 poses. Keep the Farm fix from
`f9f3de50` in one copy. In the other, use `farm.blood`, `kit_openings.blood`
and `kit_roof.blood` from [the baseline](https://github.com/RNGesus/roadfolk/tree/072bf0a5d50f93105f650ec8c50a74a7645d4997/pkg/live3d)
in `pkg/live3d/`. Run the following in Bash in each copy.

```bash
set -eu
tools/web-dev --once
probe=$(mktemp -d target/farm-audit.XXXXXX)
cp tools/webgpu/*.{js,html,mjs} "$probe/"
sed -i '/yieldTrial(1, { mode: "catalogue", backend: "webgpu", verify: "compare" });/a\    return out;' "$probe/run.mjs"
sed -i '/const gl = before.get(name).colour/a\    if (name.includes("BuildingKind.Farm }")) poses.find(p => p.name === name).boxes = [[275,163,276,183],[119,86,123,91],[144,188,149,201]].map(b => colourIn(b,w,gl,gpu));' "$probe/seams.js"
node "$probe/run.mjs" verify --seams >"$probe/results.jsonl"
node --input-type=module - "$probe/results.jsonl" <<'JS'
import fs from 'node:fs';
const [, gpu] = fs.readFileSync(process.argv[2], 'utf8').trim().split('\n').map(JSON.parse);
const farm = gpu.seams.find(p => p.boxes);
console.log(farm.changed, farm.coplanar, farm.boxes);
JS
```

The map crops are 288 × 220 at (496,232) on the first frame of a 1280 × 720
browser capture with `?demo&seed=7&warmup=12000&zoom=2.8&look-at=27,30&agent&screenshot=x`.
Both APIs reported tick 12000 and a working Farm at (27,30).
Across this crop, including the surrounding scenery, 52 pixels exceeded
eight RGB levels before the change and nine afterwards. The small bend
in the ink line below each cap is visible only in the enlarged details.
The clip uses the same native view, before on the left, after on the right,
with 120 frames at 60 Hz cropped to 320 × 248 at (480,220) and sampled at
30 fps. The angles use native `--walk-lineup DIR --kinds Farm --turntable 12
--size 960x800 --seed 7`, views 0, 11 and 10.
