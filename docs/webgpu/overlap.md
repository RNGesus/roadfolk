# Finding false ink seams in baked models

The [geometry audit](https://github.com/RNGesus/roadfolk/issues/192) compares
two renderings of the same model. When the part at a pixel changes,
the ink pass can draw a boundary through a continuous surface. A part
ID change alone does not establish that the seam is visible.

## WebGPU depth ties

On the current build, `node tools/webgpu/run.mjs verify --seams` checks
**exact depth ties** on two disposable WebGPU catalogue pages. One uses
`less` in the parts pass so the first fragment wins a tie. The other uses
the game's usual `less-equal` so the last wins. Both leave the lit pass
alone. Each page reports `partsDepthCompare`. The second gives the part
IDs, candidate triangles and final colour differences. The game has no
diagnostic switch.

On the Renoir check, this found tied samples for the Fisher, Brewery
and Donkey Breeder. It missed historical examples at the Armory and
Storehouse. Even a small difference between two interpolated depths can
make both tests choose the same face. A zero count cannot rule out a
visible seam on another driver. Keep these results separate from the
cross-renderer counts below.

## Run the check

The rest of this document records the historical WebGL 2 comparison.
Use [283cf522 and its paired tools](https://github.com/RNGesus/roadfolk/blob/283cf52229b83c6da67e7d77a7ace1aee78446c1/docs/webgpu/README.md#reproduce)
for these commands and the original definition of `--seams`.

```sh
tools/web-dev --once
node tools/webgpu/run.mjs verify --seams >target/overlap.jsonl
node --test tools/test_overlap.mjs
```

This optional check runs only on the two offline catalogue pages of
`verify`. It uses the hardware lock and the release game's existing
baker. Use `--expect-gl` and `--expect-webgpu` to pin the adapters as in
the [other comparisons](README.md#reproduce-the-historical-comparison). The raw captures and extra
GPU copies make these pages unsuitable for timing, memory or transfer
estimates. For example, the extra 151 GPU readbacks appear in the runner's
map and persistence-copy counters. Use an ordinary diagnostic run for
transfer counts.

The GL page records the second read of each pose, the part target, and
identifies the pose by its final colour-sheet position. It keeps one
record per pose in IndexedDB on the private comparison origin. On the
next page the WebGPU probe copies the part target in the same command
encoder, after rendering and before the reduction pass. It saves the
indexed mesh and the projection used by the baker. The comparison pairs
the two sets by model key and pose, checking dimensions. Neither the
shipped game nor its shaders contain an audit path.

To list the largest group in each pose and flag any other group whose
rectangle has more changed RGB pixels above eight levels, run

```sh
node --input-type=module <<'JS'
import fs from 'node:fs';
const rows = fs.readFileSync('target/overlap.jsonl','utf8').trim().split('\n').map(JSON.parse);
const poses = rows.find(p => p.mode === 'catalogue' && p.backend === 'webgpu').seams;
for (const pose of poses.sort((a,b) => b.coplanar - a.coplanar)) {
  const pair = pose.pairs[0];
  if (!pair) continue;
  console.log(pose.name, pose.changed, pose.coplanar, pair.ids, pair.bounds, pair.colour);
  const visible = pose.pairs.reduce((a,b) => b.colour.over8 > a.colour.over8 ? b : a);
  if (visible !== pair) console.log('    Most pixels over 8', visible.ids, visible.bounds, visible.colour);
}
JS
```

## From a pixel to the model

1. Count raw part ID disagreements. Keep the samples covered by both
   renderers and project the indexed geometry with the bake camera.
   The target is twice the final sprite size on each axis.
2. At each disputed sample centre, find the nearest depth across **all**
   covering triangles. A third part can hide the apparent overlap.
3. Require triangles with the two reported IDs, each at least 0.01 raw
   texel inside its edges, each within 0.000001 normalized depth of the
   front, and every vertex within 0.00001 model units of the other
   triangle's plane. Count a sample once even if several pairs qualify.
   These tolerances only classify samples in the diagnostic.
4. Inspect the final artwork. Each group in `pairs` gives the two part
   IDs, sample count, inclusive bounds in top-left sprite coordinates
   and one example pair of zero-based triangle indices and model-space
   corners. IDs repeat after 255 parts, so a group can include more
   than one joint. Check the corners before editing a primitive.
5. For **every** pair the runner measures the same rectangle in the two
   unpadded colour sprites. `colour.peak` is the largest absolute RGB
   channel change, `over8` counts pixels exceeding eight in any RGB
   channel, and `alpha` counts changed alpha bytes. The boxes can
   overlap, so adding them can double-count pixels. A low count can
   still identify a visible joint.

## Reproduced examples

On [6606cde](https://github.com/RNGesus/roadfolk/commit/6606cdef47a9d9e78fdfce017b7d6a3008114a59),
Chromium 159 and Radeon Renoir, the 95 models had 151 poses. Of 8,392
raw disagreements, 8,167 were covered on both sides. The geometric test
selected 7,081 samples in 57 poses of 33 models. This reproduces the
original 84.4% figure before the separate [castle sill change](https://github.com/RNGesus/roadfolk/pull/190).
Each pose counts separately. See the [complete pose table](overlap-poses.csv).

The table uses pose 0. I inspected the Armory, Storehouse, Brewery, Tofu
Press, Donkey Breeder, Farm, Soybean Farm, Iron Smelter and the older HQ.
The castle has 925 candidates, the highest count in any single pose.
Its sills have [their own review](https://github.com/RNGesus/roadfolk/pull/190).
The numerical output covers the full set of poses. The visual assessment
here is limited to the inspected examples.

The final column counts sprite pixels in the
largest pair's bounding box with an RGB difference above eight in at
least one channel. It includes all differences in that rectangle, not
just those caused by ink. Alpha matched throughout these six rectangles.

| Model | Raw IDs changed | Coplanar candidates | Largest pair | Pair samples | RGB over 8 |
| --- | ---: | ---: | --- | ---: | ---: |
| Armory | 721 | 708 | 2 / 231 | 636 | 251 |
| Storehouse | 482 | 465 | 2 / 23 | 372 | 118 |
| Brewery | 472 | 455 | 2 / 168 | 304 | 91 |
| Tofu Press | 216 | 207 | 2 / 161 | 179 | 72 |
| Donkey Breeder | 621 | 574 | 98 / 106 | 265 | 66 |
| Farm | 482 | 462 | 19 / 64 | 122 | 16 |

![Six matched model crops with differences on thresholds, a fence corner and a window jamb](overlap-samples.png)

Rows follow the table. For this one-off illustration I exported the
unpadded colour sprites during the atlas check. The runner reports the
measurements directly without writing out each image. The crops show
the GL and WebGPU colour sheets
over the same background and the absolute RGB difference amplified six
times. Each crop is 92 × 56 sprite pixels at 3×. Their top-left origins
are (42, 178), (57, 175), (56, 160), (32, 148), (126, 209) and (230, 142).

- **Doorways.** The first four examples share the plank floor of
  `arched_opening`. It extends to the outside of the wall. The wall
  core below the opening already fills the outer half unit at exactly
  that height. The Armory example has two horizontal faces at z = 0.6
  and a visible stripe across the threshold. The Brewery firebox
  and all five Iron Smelter poses also contain this contact.
- **Posts.** The paddock has four corners where two fence runs build a
  post on the same footprint. These account for 525 of its 574 samples.
  At the front corner both posts have a face at x = 7.61. The Farm
  example in the table is a different contact. The window frame and
  door jamb share part of their front at x = −3.28. The largest pair
  by sample count need not have the largest colour difference. On the
  same Farm pose, IDs 19 / 30 account for only 49 raw candidates but
  27 pixels above eight and a peak of 107 in their box.
- **Lower impact.** The Farm wheat fence also has a doubled post.
  Its 35 candidates (IDs 63 / 72) give at most seven levels of RGB
  difference in the box. At the Brewery, IDs 100 / 103 disagree on
  three samples with no colour or alpha change in the box. Neither
  count alone warrants changing the ink or depth rules.

The diagnostic leaves geometry fixes and their matched art reviews
separate. It does not check map packing order or make a claim about
which face should win on a different device.

## Rebuild the pose table

The table includes unaffected poses and the largest pair by raw sample
count in each affected pose. For other pairs, see the JSONL output.

```sh
node --input-type=module <<'JS'
import fs from 'node:fs';
const rows = fs.readFileSync('target/overlap.jsonl','utf8').trim().split('\n').map(JSON.parse);
const poses = rows.find(p => p.mode === 'catalogue' && p.backend === 'webgpu').seams;
const lines = ['model,pose,width,height,id_changes,both_covered,coplanar_candidates,largest_pair_samples,id_a,id_b,left,top,right,bottom'];
for (const pose of poses.sort((a,b) => a.name < b.name ? -1 : a.name > b.name ? 1 : 0)) {
  const pair = pose.pairs[0] ?? {samples:0, ids:['',''], bounds:Array(4).fill('')};
  const at = pose.name.lastIndexOf('/');
  const row = [pose.name.slice(0,at), pose.name.slice(at+1), pose.w, pose.h, pose.changed,
    pose.covered, pose.coplanar, pair.samples, ...pair.ids, ...pair.bounds];
  lines.push(row.map(v => /[",\n]/.test(v) ? '"' + v.replaceAll('"','""') + '"' : v).join(','));
}
fs.writeFileSync('target/overlap-poses.csv', lines.join('\n') + '\n');
JS
```
