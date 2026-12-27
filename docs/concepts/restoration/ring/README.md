# Stone ring restoration

[Art pass #132](https://github.com/RNGesus/roadfolk/issues/132) for
[restoring ruins](../../../ruins.md#restoration) in [#123](https://github.com/RNGesus/roadfolk/issues/123).

1. **Clear the grounds.** Cut back the tall clumps between the fallen stones
   and around the chipped plinth. The narrow, winding path follows the slope.
2. **Raise the fallen stones.** The two short entrance stones stand inside their
   original circle of six taller neighbours. Their old breaks face the path.
   Limestone fills the irregular gaps and pinned iron straps tie the faces
   together. The taller of the two still carries a patch of moss.
3. **Align the capstones.** Lift the two existing slabs and bring each into line
   over its own pair of uprights. The undersides reach the same level. Their
   outlines, unequal lengths and drifting plumes remain. The slabs rise and
   fall together over eight seconds, with a clear gap even at the bottom of
   the cycle.

The first work platform faces the plinth. The next two stand beside the fallen
stones. The final pair of decks project from the tall uprights, clear of the
entrance. On the map, the supplies for the usual southwest yard stack to the
left of the plinth. This leaves both mends visible. A yard in a different
position in an older save keeps the piles beside its own tile.

![Stone ring paintovers above the three native models](lineup.png)

[Original model and paintover prompts](prompts.md) · [Map at two zooms](distance.png)

## In play

The map shows deliveries and work in progress. The walk below it shows what stays.

![Three projects on the map, then the same three repairs from the ground](gameplay.png)

The close-ups pair each work platform with the repaired stone after its removal.

![Work platforms above each final detail](closeup.png)

The [map clip](repairs.mp4) cuts between three orders, each
already 90% built. Each shot runs for three seconds across the actual last tick of work.
[The finished landmark on foot](motion.mp4) runs for 8 seconds. Both clips use the
native game at 60 Hz, cropped and encoded at 30 frames per second.

## From above and behind

The overhead views show which pair of uprights carries each lintel. From the
rear, look for a wider gap below the stones and the two ends of each slab
lifting into place. Their chipped outlines and unequal lengths stay the same.

![Overhead and rear views before and after the lift](bearings.png)

## Delivery yard

In the first pass, the piles hid a fallen stone, its platform and then its
repaired face. The lower row shows the same half-deliveries after moving
the stacks clear of the route into the ring. All six views use the original
flag and the same three bills.

![Half deliveries in the earlier pass and beside the plinth](supplies.png)

## Plants along the path

Clearing one fern used to change the random samples for the next one.
Compare the tuft at the base of the stone on the left and right with the
earlier pass in the centre. The plants that stay keep their original leaves
and colours.

![Surviving ferns before clearing, after the old cut and after the fix](plants.png)

## Emerald light

The second ring is on seed 1 at `30,14`. Both wisps follow the lifted
slabs. These views use the same poses as the crimson ring.

![All three repairs of the emerald ring on the map and on foot](emerald.png)

## Both accents

The two rows use crimson and emerald. They share one clock, camera and scale.
Read from left to right, starting with the untouched landmark.

![The two accent colours in all seven states](stages.png)

## Review

Claude Opus 5.6 High passed the second blind comparison. Six scores,
including legibility and overall quality, were **4/5**. Form was **3/5**.
The larger lintel keeps its irregular outline and the path still breaks up
on the grass. The seams are easier to see on foot. The final lift shows
most clearly from behind, with the old supports silhouetted against the sky.

The first blind comparison found the lift subtle at a distance and the
two mends hard to see on the map. The final stone faces are broader
at the shoulder but still fit within their collision circles. The iron bars have
small inset heads, and the repaired joints narrow at the ends.

After the lift, the lowest corners of both slabs stay about 6 walk units
above the highest point of the stone circle. The map and walk tests follow
both stones at 60 Hz for a full cycle, including the return to their starting
height. A tree can show through the larger gap on the right.

One detail emerged during code review. Clearing the middle of the path
used to change nearby plants at the same tick. The plant tests now
compare leaves and their colours through both clearances. The delivery
test compares empty, partly filled and full piles at two zooms.

## Model cost

One seed 7 landmark, in bytes. Map totals include sprite colour, surfaces and shadows.
Walk totals count visible geometry, outlines and moving pieces. Old poses are released.
The figures exclude temporary buffers and allocator overhead. See the
[measurement method](../../../performance.md#restoration-cost).

| State | Map sprites | Map bytes | Walk triangles | Walk bytes |
| --- | ---: | ---: | ---: | ---: |
| As found | 3 | 5,815,972 | 176,811 | 16,958,732 |
| First work | 3 | 5,815,972 | 179,122 | 17,187,104 |
| First repair | 3 | 5,815,972 | 170,334 | 16,105,928 |
| Second work | 3 | 5,815,972 | 177,344 | 16,785,968 |
| Second repair | 3 | 5,815,972 | 172,359 | 16,337,308 |
| Third work | 3 | 5,815,972 | 176,559 | 16,744,828 |
| Third repair | 3 | 5,841,324 | 172,359 | 16,337,308 |

## Recreate the views

Run from the repository root with the Blood version pinned in `workspace.blood`.
The second accent in play is at
`30,14` on seed 1. For a different stage, change the tier in `--dig-stage`.
The second number selects partial delivery (2), nearly complete work (3) or completion (4).

```sh
mkdir -p target/release
blood build native.main --release -o target/release/roadfolk
bin=target/release/roadfolk
"$bin" --seed 7 --walk-lineup target/ring-review --ruins ring --ruin-stages --size 3360x1280
"$bin" --seed 7 --walk-lineup target/ring-front --ruins ring --dig-stage 3,4 --size 1800x1600
"$bin" --seed 7 --look-at 18,5 --dig-stage 2,2 --zoom 3.45 --size 1280x1240 \
    --screenshot-frame 10 --screenshot target/ring-work.png
"$bin" --seed 7 --look-at 18,5 --dig-stage 3,4 --walk --circle 0,5.25 --look-up 10 \
    --size 1280x960 --screenshot-frame 360 --screenshot target/ring-finished.png
```
