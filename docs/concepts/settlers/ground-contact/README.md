# Boots and hooves in the walk

The [farmer](lineup.png) keeps the same clothes, pose and position. At eye level
a little shade directly below the boots makes the grass look close enough to
stand on. The local slope and the surface of a raised road change where that
shade falls. It fades with distance and softens at night.

[In the field](gameplay.png) · [Roads and slopes](work.png) · [Farmer in motion](harvest.mp4)

The [pack route](route.png) uses the [A1 animal art](https://github.com/RNGesus/roadfolk/issues/89).
The [meadow and deliveries](animals.png), [pens seen through the gates](pen.png)
and [road clip](road.mp4) use that same artwork on both sides. The worker views use the same settlers as the main game. Each
clip shows three seconds from a fixed camera, with the original on the left
and contact shadows on the right. The clip uses every second frame of the
60 Hz native capture clock.

## What to check

- A worker's feet stay on the slope as the pose changes. The shade follows
  the worker to the job site and back.
- On a raised road, the centre meets the tread and the sides follow the
  verge. Overlapping figures can darken the same patch of ground.
- A foal or piglet gets a smaller patch. The shade stays above the pen floor,
  even where the terrain underneath drops away.
- The mark approximates contact under the body. It does not track the shape
  of each swinging foot or cast a long silhouette.

The walk draws all visible contacts in one batch before drawing the actors.
Each patch consists of six triangles. Its falloff follows the animal's
heading and its vertices follow local surface heights. A multiplicative blend
preserves the colour of the underlying material. The depth test keeps the
effect behind nearby objects. The renderer masks depth writes only for this
batch, then restores them before the figures and the next depth clear.
The WebGL import in `web/roadfolk.js` supplies the mask operation when the
miniquad loader leaves it out.

Use `contact.alpha` and `contact.size` in `assets/tune.txt` to adjust the
intensity and reach with live tuning. The map uses its original shadow layer.
The fixed model portraits keep their original lighting.

## Repeat the worker views

From the repository root, capture the same seed and clock on each revision.

```sh
mkdir -p target/release
blood build native.main --release -o target/release/roadfolk
out=$(mktemp -d)
contact_view() {
    name=$1
    shift
    target/release/roadfolk --demo --seed 7 --walk --ui-scale 1 "$@" --screenshot "$out/$name.png"
}
contact_view harvest --size 1152x720 --warmup 8300 --look-at 24,30 --circle 0,1.05 --look-up -6
contact_view valley --size 1280x800 --warmup 9321 --look-at 40,39 --circle 22,1.43 --look-up -13
contact_view overlap --size 1280x800 --warmup 8043 --look-at 33,34 --circle 157,0.84 --look-up -11
contact_view night --size 1280x800 --warmup 14400 --look-at 33,33 --circle 0,1.35 --look-up -7
```

The geometry tests cover the faces of a crest, a road across a hollow at both
widths, a pen next to rising ground and a changing herd. For WebGL, inspect
the masked draw on a busy road and at the farm. The checks on this machine
covered 60 frames per view in both Chromium and headless WebKit. Each frame
had one masked draw. The busiest one uploaded 4,424 bytes of vertices and
indices. No texture upload or pixel readback occurred inside the batch.
