# Harbour light restoration

[Art pass #130](https://github.com/RNGesus/roadfolk/issues/130) for
[restoring ruins](../../../ruins.md#restoration) in [#123](https://github.com/RNGesus/roadfolk/issues/123).

1. **Repair the quay.** A timber trestle stands in the breach. Two staggered
   courses of sandstone close the wall. The blocks on each side step back to
   expose three treads and a landing. The crew clears four loose stones
   from the bank and leaves the mooring piles in place. Foam runs against the
   damp bottom step.
2. **Mend both pillars.** A deck spans the water side of the shafts. New
   sandstone follows the taper on both faces of each pier. The joints sit
   at different heights and the narrow gap between the pillars stays open.
3. **Light the beacon.** A side hoist stands clear of the suspended crystal.
   Two curved stones meet on a bevelled joint and close the ring. The crystal
   burns gold or ice blue as it turns. From the bank you can see the plume
   drift up behind the stone. The near rim hides most of it from below.

The shore determines which way the quay faces. The map below shows the ice-blue
light on seed 48. The ground view looks across the water to the amber light on
seed 474. Both quays keep their original land and water footprint.

![Harbour light paintovers above the three native models](lineup.png)

[Original model and paintover prompts](prompts.md) · [Map at two zooms](distance.png)

## In play

The map shows deliveries and work in progress. The walk below it shows what stays.

![Three projects on the map, then the same three repairs from the ground](gameplay.png)

The close-ups pair each work platform with the repaired stone after its removal.

![Work platforms above each final detail](closeup.png)

The [map clip](repairs.mp4) cuts between three orders, each already 90% built.
Each shot runs for three seconds across the actual last tick of work.
[The finished landmark on foot](motion.mp4) runs for 6 seconds. Both clips use the
native game at 60 Hz, cropped and encoded at 30 frames per second.

## One continuous half-twist

Follow one broad face of the sandstone from the top of the eye down to
the piers and back up the other side. The centre of the ring stays in one
vertical plane. The cross-section turns in one direction, finishing half
a turn from where it started. Opposite corners of the bevel then meet at
the last joint. The two lower arms keep their original profile. To fit the
closing stones, the upper stones of the long arm turn a few degrees at the
last repair.

The earlier closing stones turned back towards the start. In the comparison,
look at the seam just above the crystal, then follow its bevel down the
shorter arm. [Orbit the two crowns together](twist.mp4) for a closer look.
The camera makes one circuit in six seconds with the stone and light held
still.

![Earlier and corrected crowns from the front, at an angle and from behind](twist.png)

To check the profile, use the same release build as below. The turntable
writes 120 views at three degrees per step.

```sh
target/release/roadfolk --seed 7 --walk-lineup target/harbour-orbit --ruins harbour \
    --ruin-variant 0 --dig-stage 3,4 --turntable 120 --size 1600x1600
```

## Two shores

[Watch both beacons ignite together](beacons.mp4). The first three seconds
pair the two repairs on the map. The next six follow the crystals from the water
and from the bank. The amber map uses seed 38 at `33,11`. The ice-blue walk
uses seed 6 at `59,5` with `--circle 36,4.8 --look-up 17`. The two sides
start at the same simulation tick.

![Amber repairs at play zoom and from farther back](amber.png)

## Both accents

The two rows use amber and ice blue. They share one clock, camera and scale.
Read from left to right, starting with the untouched landmark.

![The two accent colours in all seven states](stages.png)

## Review

After the [twist correction](https://github.com/RNGesus/roadfolk/issues/160),
Claude Opus 5.6 High checked the cuts in the mesh and separately reviewed
the pictures and motion. The bevel runs through the last stone without
turning back. The turn is easier to see at an angle than head-on. The
crystal still floats and rotates independently. The fourth art review
scored effects **3/5** and the other six criteria **4/5**. The orbit
comparison was labelled so the two versions could be followed throughout.

We followed the same flat face through each section of the native ring,
allowing for the change in width and depth along the ellipse. The old
closed ring unwound about 38.5° near the top. The corrected face turns
180° over one circuit, without reversing at any of the 134 sections.
In the six poses before completion, the same 110 sections keep their original
positions and twist. Both colours gave the same result.

### Earlier studies

The first review caught an uneven closing arc, steps that looked like
grooves and rubble that should have gone. The new stones meet on the same cut
plane at all three joints. Stepping back the flanking blocks exposes the stairs
without extending the quay.

The third review flagged the surviving wisp, its visibility from opposite shores,
the regular facets, subtle pillar mends at a distance and a shoulder on the ring
from below. We kept the [harbour's vapour](../../../ruins.md#shared-look) and
the original crystal shape. On foot the stone can hide the plume. The map shows
both colours above the ring. An animal crosses the blue view as the last job finishes.

The [light comparison](light-study.png) predates the twist correction.
**Current** shows the earlier build. A lights each facet separately.
B spreads the light across the middle of the crystal and softens the halo.
We kept B for the finished crown. Check the last two rows to see how the ice
and gold centres read at a distance.

## Model cost

One seed 7 landmark, in bytes. Map totals include sprite colour, surfaces and shadows.
Walk totals count visible geometry, outlines and moving pieces. Old poses are released.
The figures exclude temporary buffers and allocator overhead. See the
[measurement method](../../../performance.md#restoration-cost).

| State | Map sprites | Map bytes | Walk triangles | Walk bytes |
| --- | ---: | ---: | ---: | ---: |
| As found | 2 | 2,876,884 | 62,534 | 6,891,288 |
| First work | 2 | 2,876,884 | 65,214 | 7,155,288 |
| First repair | 2 | 2,876,884 | 64,966 | 7,170,792 |
| Second work | 2 | 2,876,884 | 68,538 | 7,522,136 |
| Second repair | 2 | 2,876,884 | 71,658 | 7,919,896 |
| Third work | 2 | 3,119,092 | 75,680 | 8,318,320 |
| Third repair | 2 | 2,889,412 | 72,194 | 7,978,328 |

## Recreate the views

Run from the repository root with the Blood version pinned in `workspace.blood`.
The second accent in play is at
`20,42` on seed 48. For a different stage, change the tier in `--dig-stage`.
The second number selects partial delivery (2), nearly complete work (3) or completion (4).

```sh
mkdir -p target/release
blood build native.main --release -o target/release/roadfolk
bin=target/release/roadfolk
"$bin" --seed 7 --walk-lineup target/harbour-review --ruins harbour --ruin-stages --size 2800x1200
"$bin" --seed 7 --walk-lineup target/harbour-front --ruins harbour --dig-stage 3,4 --size 1800x1600
"$bin" --seed 48 --look-at 20,42 --dig-stage 2,2 --zoom 3.45 --size 1280x1240 \
    --screenshot-frame 10 --screenshot target/harbour-work.png
"$bin" --seed 474 --look-at 48,9 --dig-stage 3,4 --walk --circle 0,3.8 --look-up 17 \
    --size 1280x960 --screenshot-frame 360 --screenshot target/harbour-finished.png
```
