# Animals on the road and in the pens

The map established the size of the animals and the colours that distinguish a
working donkey from the herd. The walk needs eyes, muzzles and feet that still
read from the other side of a fence. The selected style, **A1 (fine and cute)**,
uses dark contours, a small number of colours per surface and distinct shapes for
the ears, bellies and hooves. The foal has a shorter muzzle, the piglet has a
snout of its own, and the stag keeps his antlers when he stops to graze.

[Paintings and paddocks](lineup.png) · [A working road](gameplay.png) ·
[The nine standing and grazing poses](poses.png)

| Look for | Still | Motion |
| --- | --- | --- |
| The rack carrying a log, then the donkey returning empty | [Two deliveries](delivery.png) | [Along the road](route.mp4) |
| Adults and young crossing behind the rails | [Both farms](pens.png) · [The open gate](gate.png) | [The working pens](paddocks.mp4) |
| The lowered neck, nose and antlers | [By the water](wild.png) | [Grazing](grazing.mp4) · [Running and turning](crossing.mp4) |
| Loaded carriers and donkeys the moment a save opens | [Browser startup](first-frame.png) | |

Paired clips show the earlier walk on the left and the current walk on the right.
The pen clip stacks two cameras from the same settlement. The clips sample every
other frame of the game's 60 Hz capture clock for three seconds. The pose sheet
uses a fixed meadow camera, with each crop fitted to the animal. Use the road
and farm views to judge relative size.

## How the pack sits

The [rack comparison](rack.png) shows an early A1 load centred on the
animal and the final one resting on the rear support. The anchor follows
the projected support continuously as the player walks around the donkey.
It can move up to two pixels toward the tail. The log and sword already rest
on the left of the plank, so their bases can only shift to the right.

Look at [both side views](profiles.png) to see the last change to A1.
In the earlier drawing the load hid the tip of the near ear. In the
[three views through a turn](adjacent.png), the ear stays in front as the
donkey approaches and passes broadside. Once the donkey turns away, the
load covers it. The original size of the log makes the fit especially close.

## From model to sprite

The source models in `walk/models/animals.rs` define the proportions, joints,
gait and pack rack. The offline painter in `walk/models/animals/bake.rs`
rasterizes their labelled parts. It separates the near and far legs and adds
pixel-scale features after projection so a small turn cannot erase an eye.

- There are seven bodies, each with four strides and one planted pose. Two
  grazing poses bring the total to 37. Each column holds 13 views, from head
  on to tail on. Reflection and a change of leading foot complete the circle.
- The eye-level texture holds 481 padded cells of 48 × 56 pixels. Each uses a
  foot anchor at (20, 52). At 1776 × 728 the texture and its mipmaps take
  about 6.6 MiB in RGBA8. The game loads it once when the walk starts.
- The walk draws one upright, depth-tested quad per animal. The bearing uses
  the line from the animal to the eye. Turning on the spot leaves the animal
  facing the same way. Walking around it advances the drawing in 15° steps.
  A steep rise can hide a hoof.
- A separate 29 × 640 strip holds the same twenty ware sprites used by the
  map. Each keeps its own mip chain. The lowest visible pixel sets the height
  of the load on the rack. The game can draw loaded animals and carriers,
  waiting goods and construction piles before the map finishes baking.
- The map keeps its existing animal artwork. The farm lineup and the
  [animal turntable](https://github.com/RNGesus/roadfolk/pull/92) share the
  same pose renderer. The option `--animals` shows the walk
  sprites and `--animals --sculpts` shows the underlying 3D source.

In a [portrait capture](antlers.png) the grazing stag reaches farther sideways
than the standing deer. The turntable leaves room for both at one distance.
The camera test projects each visible texel of the standing and grazing poses
through tall, square and landscape frames. Normal gameplay uses its own camera.

## Reproduce the checks

From the repository root, run the workspace tests and rebuild both offline
textures. These commands keep the results in a temporary directory. The final
step compares the decoded pixels, including transparent padding.

```sh
cargo test -q --locked --workspace
scratch=$(mktemp -d)
ANIMAL_ATLAS="$scratch/walk-animals.png" cargo test --locked -p roadfolk bake_animal_atlas -- --ignored
WARE_STRIP="$scratch/wares.png" cargo test --locked -p roadfolk bake_ware_strip -- --ignored
python3 -I - "$scratch" <<'PY'
from pathlib import Path
import sys
from PIL import Image
for name in ('walk-animals.png', 'wares.png'):
    actual = Image.open(Path(sys.argv[1]) / name).convert('RGBA')
    expected = Image.open(Path('assets') / name).convert('RGBA')
    assert actual.size == expected.size and actual.tobytes() == expected.tobytes(), name
    print(name, actual.size)
PY
```

For the static comparison the walk lineup uses fixed pen poses. Ordinary game
saves supplied the working herds and the deliveries. With a loaded route near
a flag, look along the road and around the animal from the opposite side.
Check that the ears sit in front of the load on approach and in profile. The
load passes in front on departure. The saddle is visible again after delivery.

```sh
cargo build --quiet --locked --release -p roadfolk
target/release/roadfolk --walk-lineup "$scratch/pens" --seed 7 --size 1600x1000 --kinds DonkeyBreeder,PigFarm
target/release/roadfolk --walk-lineup "$scratch/tall" --seed 7 --size 416x790 --animals --turntable 8
```
