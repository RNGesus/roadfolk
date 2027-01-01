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

## Neighbours

[Watch the exchange](neighbours.mp4). The roads meet at the flag at (32,24).
The carrier at (30,23) turns first, then the one at (31,24) looks back
0.4 seconds later. Each plays the existing 1.5-second glance. Record at
normal speed with the player standing still.

```sh
out="$(mktemp -d)"
ROADFOLK_SAVE_DIR="$out" tools/capture --demo economy --seed 13 --warmup 12000 \
    --walk --look-at 30,24 --circle 110,1.9 --look-up -6 --size 1280x800 \
    --screenshot-frame 340 --screenshot-count 192 --screenshot "$out/look.png"
ffmpeg -framerate 60 -start_number 1 -i "$out/look-%06d.png" \
    -vf 'crop=880:440:200:160,fps=30' -c:v libx264 -crf 18 -pix_fmt yuv420p \
    -movflags +faststart -an "$out/neighbours.mp4"
```

## Brow wipe

[Watch the last delivery and the break](brow-wipe/wipe.mp4). The carrier
leans into the raised shoulder, draws the near sleeve across the forehead
and lets the arm fall. Only the low pose plays twice. Four 24-pixel cells
fit in the same space as the stand-in's three 32-pixel cells.

The [gameplay crops](brow-wipe/gameplay.png) pair the stand-in from
`386385c5` with the new poses at frames 61, 79, 93 and 110 of each close
recording below. The [3× detail](brow-wipe/close.png) shows frame 79.
The [lineup](brow-wipe/lineup.png) compares the original carrier outfits,
standing, greeting, stretching, the two raised stand-in poses and the new
sweep in all four facings. Each group shows red cap, bare head and gold cap.

For the film's opening shot, use the same routes below with circle radius
3.1 and `--look-up -4`. Start at frames 1090 and 1021 respectively.
Take 110 frames, cropping 600 × 420 at (38, 80) and (300, 80). Cut to
frames 21–150 of the close recordings, both cropped at (180, 100) to the
same size. Pair the views side by side and keep every other frame at 30 fps.

## Brow wipe stand-in

[Watch both outfits in the original stand-in](wipe.mp4) after the last delivery. The economy demo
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

## Restoration crew

[Watch all four landmarks finish a repair](restoration-crew/crew.mp4) (top:
watchtower and woodland shrine; bottom: stone ring and harbour light). When a
restoration stage completes on foot, a crew member in the quarry mason outfit
brushes warm stone dust off the newly repaired stonework across three sweeps,
steps back along the same line of sight to admire the work with hands on hips,
and walks away. The [Harbour Light exit](restoration-crew/harbour.mp4) shows
the last 3.5 seconds from the waterfront and landward sides in sync. The mason
braces at the end of the quay, hops down to the sand, then walks past the
pier and behind the bushes.

The [gameplay sheet](restoration-crew/gameplay.png) and
[close-up sheet](restoration-crew/close.png) pair matched before, brushing and
admiring views across the watchtower, woodland shrine, stone ring and harbour
light (with a fifth close-up row showing the front-right facing through the
woodland shrine doorway). The [lineup](restoration-crew/lineup.png) compares
the standing quarry mason against the four brush poses, the admire and
stow poses, and the brace and hop in all four facings and three body variants.

```sh
out="$(mktemp -d)"
tools/capture --seed 7 --look-at 56,44 --dig-stage 1,3 --walk \
    --circle 0,3.2 --look-up 8 --size 960x640 --screenshot-frame 160 \
    --screenshot-count 510 --screenshot "$out/tower.png"
tools/capture --seed 7 --look-at 36,55 --dig-stage 1,3 --walk \
    --circle 0,2.8 --look-up 5 --size 960x640 --screenshot-frame 160 \
    --screenshot-count 510 --screenshot "$out/shrine.png"
tools/capture --seed 7 --look-at 18,5 --dig-stage 2,3 --walk \
    --circle 0,3.9 --look-up 4 --size 960x640 --screenshot-frame 340 \
    --screenshot-count 510 --screenshot "$out/ring.png"
tools/capture --seed 474 --look-at 48,9 --dig-stage 1,3 --walk \
    --circle 0,3.5 --look-up 10 --size 960x640 --screenshot-frame 160 \
    --screenshot-count 510 --screenshot "$out/harbour.png"
ffmpeg -framerate 60 -start_number 1 -i "$out/tower-%06d.png" \
    -framerate 60 -start_number 1 -i "$out/shrine-%06d.png" \
    -framerate 60 -start_number 1 -i "$out/ring-%06d.png" \
    -framerate 60 -start_number 1 -i "$out/harbour-%06d.png" \
    -filter_complex '[0:v]crop=480:340:180:180[a];[1:v]crop=480:340:240:180[b];[2:v]crop=480:340:300:210[c];[3:v]crop=480:340:240:180[d];[a][b]hstack[top];[c][d]hstack[bot];[top][bot]vstack,fps=30' \
    -c:v libx264 -crf 18 -pix_fmt yuv420p -movflags +faststart -an "$out/crew.mp4"
tools/capture --seed 474 --look-at 48,9 --dig-stage 1,3 --walk \
    --circle 115,2.6 --look-up 4 --size 960x640 --screenshot-frame 460 \
    --screenshot-count 210 --screenshot "$out/land.png"
ffmpeg -framerate 60 -start_number 301 -i "$out/harbour-%06d.png" \
    -framerate 60 -start_number 1 -i "$out/land-%06d.png" \
    -filter_complex '[0:v]crop=440:300:260:180[a];[1:v]crop=440:300:180:230[b];[a][b]hstack,fps=30' \
    -c:v libx264 -crf 18 -pix_fmt yuv420p -movflags +faststart -an "$out/harbour.mp4"
```
