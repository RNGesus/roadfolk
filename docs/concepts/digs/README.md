# The buried sun

The art for the [dig sites](../../ruins.md#digs), part of #17. One stone pavement with a sun laid into it lies under the
turf beside every ruin. The first dig uncovers the left ray, the second the sun's centre, the third all eight rays and
the crack on the right. The player approved this design (A) and the deeper of two cuts.

![Paintings above, the model below](dig-lineup.png)

## Modelling sheet

- **Only the soil moves.** The pavement, the crack and the three posts are in the same place in all twelve poses. The
  middle post stands exactly in the corner where the two fences meet.
- **Buried, never laid on top.** Only the top face of the stone is modelled. A bank of earth stands over it on every
  side, 0.74 units high (`dig.depth`). No stone edge shows anywhere.
- **Size.** One Small footprint, 13.28 units a side (46 world pixels across the map diamond). The posts reach 6.87 units;
  a carrier stands about 7.5 and a house's eave about 8.
- **Plan.** The rear post is at (−5.1, −5.1). Each fence runs 10.2 between post centres. The posts are 1.28 square, the
  two boards 1.55 and 1.38 high. The sun reaches 4.9 units, its slanting rays 4.2, and its middle lies 0.4 in front of the
  site's.
- **Colours**, sampled from the fronts: cap `#CA572D`, shaded board `#8F4D17`, soil `#6D381E`, stone `#F2C38C`, sun
  `#FCBB48`. The soil is `Mat::Subsoil`, with an earth grain of its own (`Grain::Loam`); everything
  else uses the shared palette, some of it warmed.
- The front painting wins over the plan's stylised elevations and the side views' simplified fence joints. There is no
  glow or motion, so the no-effects front is the same picture.

## The twelve poses

![Three digs, four stages each](dig-stages.png)

| Stage | Shown while | What is there |
|---|---|---|
| Posted | nothing is delivered | posts and rope; from the second dig on, the last opening and its shoring |
| Shoring | supplies come in, and for the first three quarters of the work | boards between the posts, a stack of timber |
| Find | the last quarter (`dig.reveal`) | the new opening, its far end still covered, and a ladder down to the stone |
| Signed | the dig is finished | the whole opening, and a sun plaque on the right-hand post |

The finish changed three things in the approved blockout. The ladder went into the opening, since it had stood on undug
earth. The boards are a little higher, as painted, with a dark gap between them. The slanting rays are shorter and the sun sits a little
further forward, so all eight tips lie clear of the bank.

## In play

One dig per ruin. Players select the ruin to stake it, and the site snaps to one spot: inside the grounds of the stone
ring and the shrine, against the edge of the watchtower's and the harbour light's. The ruin has one delivery flag,
which serves all three digs. The excavation has no flag or path of its own.

![First dig at the shrine, second at the stone ring, third at the watchtower, and the third being dug at the harbour light](dig-gameplay.png)

![The third dig at the shrine, the second at the stone ring, the first at the watchtower, and the third being dug at the harbour light](dig-walk.png)

![The first dig finished and the third being dug, up close](dig-close.png)

- **On a slope** the site stands level, and the turf is banked up to its rim. Other buildings stand on a stone footing
  there, which would make the buried pavement look newly built.
- **Clear ground.** In the walk, the plants, creepers and loose stones that a ruin has on that spot are gone once it is
  staked. The landmark's own stones stay. A test checks this, the flag and the portal on several maps.
- **Supplies** lie past the right corner on the map, and along the right-hand front on foot.

| Supplies on the map | Supplies on foot |
|---|---|
| ![The third dig's supplies on the map](dig-supplies-map.png) | ![The third dig's supplies on foot](dig-supplies-walk.png) |

## Looking at it

```sh
mkdir -p target/release
blood build native.main --release -o target/release/roadfolk
# All twelve poses, as the map draws them. Add --debug-parts to check the joints.
target/release/roadfolk --lineup --kinds DigSite --zoom 5
# The finished third dig as the walk draws it, from four sides.
target/release/roadfolk --walk-lineup target/dig --kinds DigSite
# Any pose beside every ruin in play: tier 1-3, stage 1-4 as in the table. Add --walk for eye level.
target/release/roadfolk --seed 7 --dig-stage 3,4 --look-at 38,56 --zoom 3
```

On seed 7 the digs are at `38,56` (shrine), `18,6` (stone ring), `54,45` (watchtower), and `25,12` and `53,5` (harbour
lights). The **Dig sites** view in `/tune.html` shows the twelve poses. `dig.reveal` changes live. `dig.depth` is part of
the mesh, so reload after changing it.

[Four sides](dig-sides.png) · [Prompts](prompts.md) · approved blockout: [poses](dig-blockout.png),
[parts](dig-blockout-parts.png), [sides](dig-blockout-sides.png)

## Reviews

The concept and the blockout were approved before the finish. The blockout took three independent comparisons; the last
scored 5, 5, 4, 3, 5, 4 and 4 on the [rubric](../../art-review.md#5-the-independent-check).

The finish took four, by a new reviewer each time, comparing the painting with the render without being told which was
which:

| Round | Scores | Verdict | What changed after it |
|---|---|---|---|
| 1 | 3, 3, 2, 3, 4, 4, 2 | fail | soil, ragged edges, rope collars, the ladder moved into the opening |
| 2 | 3, 3, 2, 2, 4, 3, 2 | fail | an earth grain for the soil, turf banked to the rim, warmer stone, fewer joints, the second cut |
| 3 | 3, 4, 3, 3, 4, 4, 3 | fail | crumbs, bolts, plaque, paler wood, slanting second cut, upright grass |
| 4 | 3, 4, 4, 3, 4, 4, 4 | pass | a shorter ladder, clear of the rope; the timber further from the post; more stone round the sun |
