# Woodland shrine restoration

[Art pass #131](https://github.com/RNGesus/roadfolk/issues/131) for
[restoring ruins](../../../ruins.md#restoration) in [#123](https://github.com/RNGesus/roadfolk/issues/123).

1. **Clear the gateway.** Cut the long roots back to their stems and clear the five
   loose boulders and scattered rubble. A worn path runs through the gate into
   the courtyard. The tree on the ledge, climbing ivy and the stone buttresses stay.
2. **Mend the wall and arch.** Short runs of sandstone fit the breaks in the curved
   returns. Three wedges on each arm and a central keystone bridge the split
   without filling the pointed opening. Ten small blocks seat the back of the
   round door. The wall opposite the gate stays low.
3. **Light the door seal.** The circular groove meets the straight seam at the top
   and bottom. Both faces light up. A soft fringe on the front keeps a second
   row of light from showing through the slab on the map.

The trestles stand clear of the track. The hoist reaches over the broken arch,
then a lower platform lets the crew work on the door above the passage. Both
decks use splayed timber braces pinned into the stone cheeks.

![Woodland shrine paintovers above the three native models](lineup.png)

[Original model and paintover prompts](prompts.md) · [Map at two zooms](distance.png)

## In play

The map shows deliveries and work in progress. The walk below it shows what stays.

![Three projects on the map, then the same three repairs from the ground](gameplay.png)

The close-ups pair each work platform with the repaired stone after its removal.

![Work platforms above each final detail](closeup.png)

The [map clip](repairs.mp4) cuts between three orders, each already 90% built. Each shot runs for three seconds across the actual last tick of work.
[The finished landmark on foot](motion.mp4) runs for 5 seconds. Both clips use the
native game at 60 Hz, cropped and encoded at 30 frames per second.

## Courtyard and rear face

The upper row shows the yard from above after each repair. The lower row looks
back through the gate from behind the original low wall. The two openings and
the centre of the yard stay in line.

![Overhead plan and the back of the door after each stage](court.png)

The second shrine uses rose light. These views follow the same three jobs on
seed 2 at `10,7`.

![Rose seal on the map and on foot](rose.png)

The two rows show dusk and midnight. [Watch the rose seal after dark](rose.mp4)
to see the vapour drift above the groove. At frame 360,
`--warmup 2080` reaches tick 2200 and `--warmup 4680` reaches tick 4800.

![Violet and rose seals at dusk and at midnight](dusk.png)

## Earlier saves

The three [saved worlds](../../../../fixtures/restoration) from before restoration
resume at the cleared gate, the mended arch and the illuminated door. Each pair
shows the same road, flag, completed work and time of day on the map and on foot.

![Three old saves reloaded, map above and walk below](saved.png)

## Both accents

The two rows use violet and rose. They share one clock, camera and scale.
Read from left to right, starting with the untouched landmark.

![The two accent colours in all seven states](stages.png)

## Review

Claude Opus 5.6 High passed the third blind comparison at **4/5** on each
of the seven criteria. The sun still picks out the left bevel of the keystone,
and the verge has a visible edge on some meadows. The vapour can soften
the outline of the high deck from above. Its supports are easier to inspect
from below.

The first comparison exposed two problems. The decks
looked unsupported, and the back of the door looked like a loose disc.
Both platforms now have braces that reach the stone. The second repair
adds a fitted surround to the rear seal.

[Stone colour study](stone-study.png) compares the earlier yellow cuts with
two treatments and the paintover. The warm tan in column B keeps the
bevels readable at play zoom. Its flatter top faces pick up less light.

The first repair leaves the original arch and wall in place. Compare
the cleared threshold from the front and the new courses from above. The
first and second repairs are harder to distinguish head-on from the ground
than from the side.

## Model cost

One seed 7 landmark, in bytes. Map totals include sprite colour, surfaces and shadows.
Walk totals count visible geometry, outlines and moving pieces. Old poses are released.
The figures exclude temporary buffers and allocator overhead. See the
[measurement method](../../../performance.md#restoration-cost).

| State | Map sprites | Map bytes | Walk triangles | Walk bytes |
| --- | ---: | ---: | ---: | ---: |
| As found | 1 | 2,896,704 | 135,642 | 15,031,944 |
| First work | 1 | 2,896,704 | 135,760 | 15,219,840 |
| First repair | 1 | 2,892,208 | 121,815 | 13,504,260 |
| Second work | 1 | 2,941,400 | 128,857 | 14,188,204 |
| Second repair | 1 | 2,892,208 | 126,731 | 14,088,052 |
| Third work | 1 | 2,892,208 | 129,983 | 14,402,916 |
| Third repair | 1 | 2,892,208 | 126,745 | 14,075,020 |

## Recreate the views

Use Blood 0.0.23 at the repository root. The second accent in play is at
`10,7` on seed 2. For a different stage, change the tier in `--dig-stage`.
The second number selects partial delivery (2), nearly complete work (3) or completion (4).

```sh
mkdir -p target/release
blood build native.main --release -o target/release/roadfolk
bin=target/release/roadfolk
"$bin" --seed 7 --walk-lineup target/shrine-review --ruins shrine --ruin-stages --size 3360x960
"$bin" --seed 7 --walk-lineup target/shrine-front --ruins shrine --dig-stage 3,4 --size 1800x1600
"$bin" --seed 7 --look-at 36,55 --dig-stage 2,2 --zoom 3.45 --size 1280x1240 \
    --screenshot-frame 10 --screenshot target/shrine-work.png
"$bin" --seed 7 --look-at 36,55 --dig-stage 3,4 --walk --circle 0,4.4 --look-up 13 \
    --size 1280x960 --screenshot-frame 360 --screenshot target/shrine-finished.png
"$bin" --seed 7 --look-at 36,55 --dig-stage 3,4 --walk --circle 180,3.95 --look-up 14 \
    --size 1280x1060 --screenshot-frame 360 --screenshot target/shrine-rear.png
```
