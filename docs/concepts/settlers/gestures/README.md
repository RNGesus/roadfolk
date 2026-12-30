# Carrier gestures in the walk

The [gameplay crops](gameplay.png), [3× close-ups](close.png) and
[10.6-second film](comparison.mp4) pair the stand-in on the left with the new
poses on the right. From top to bottom, and in the same order in the film,
the carrier tips a cap, nods, stretches, looks down the road and turns toward
a completed repair. Both columns use the same camera and inputs at 60 Hz.
The film keeps every other frame.

The [lineup](lineup.png) uses the [existing outfits](../../settlers-trades.png)
as its reference. Each group starts at rest, then shows the three key poses
for a greeting, stretch or glance. The walk plays the poses in reverse on the
way back to rest. Each facing shows the red cap, bare head and gold cap.

## Capture notes

Use the economy demo at 960 × 640 in walk mode. The greeting shots use a
short scripted press of W on frames 16–18. The native screenshot command
alone holds the player still.

| Action | Seed | Warmup ticks | Tile | Circle | Look up | First frame | Frames |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Cap tip | 61 | 2970 | 34,35 | 0,1 | −7° | 1 | 96 |
| Nod | 7 | 3000 | 33,38 | 180,1 | −7° | 1 | 96 |
| Stretch | 7 | 12000 | 37,39 | 85,1.15 | −6° | 290 | 156 |
| Road glance | 7 | 3000 | 31,29 | 0,1.15 | −6° | 640 | 144 |

The last shot starts from a separate seed 7 game. Discover the ruin at
36,55, order tier one, connect the supply flag at 36,57 to headquarters
and split that road at its first legal flag location from the supply end.
The carrier waits at 37,58. The recording uses an isolated save at tick 2469,
100 ticks before completion. The repair finishes while the player is watching.

```sh
ROADFOLK_SAVE_DIR="$slot_dir" target/release/roadfolk --continue --walk \
    --warmup 75 --look-at 37,58 --circle 0,1.35 --look-up -6 --size 960x640 \
    --screenshot-frame 50 --screenshot-count 144 --screenshot target/repair.png
```

## Brow wipe stand-in

[Watch both outfits](wipe.mp4) after the last delivery. The economy demo
on the left includes an eight-tick lull before the last three loads.
The shortage demo on the right shows a bareheaded carrier. The walk starts
after warmup, so earlier hauling contributes nothing. The two wipes start
at ticks 4310 and 1783. Each lasts 1.5 real seconds unless work resumes.

Record from the checkout root with the release game at normal speed.

```sh
out="$(mktemp -d)"
target/release/roadfolk --demo economy --seed 7 --warmup 3904 --walk \
    --look-at 35,37 --circle 257,0.54 --look-up -12 --size 960x640 \
    --screenshot-frame 1180 --screenshot-count 150 --screenshot "$out/cap.png"
target/release/roadfolk --demo shortage --seed 8 --warmup 1400 --walk \
    --look-at 30,31 --circle 303,0.54 --look-up -12 --size 960x640 \
    --screenshot-frame 1111 --screenshot-count 150 --screenshot "$out/bare.png"
ffmpeg -framerate 60 -start_number 1 -i "$out/cap-%06d.png" \
    -framerate 60 -start_number 1 -i "$out/bare-%06d.png" \
    -filter_complex '[0:v]crop=400:420:280:100[a];[1:v]crop=400:420:280:100[b];[a][b]hstack,fps=30' \
    -c:v libx264 -crf 18 -pix_fmt yuv420p -movflags +faststart -an "$out/wipe.mp4"
```
