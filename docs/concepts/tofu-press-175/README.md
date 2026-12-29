# Tofu workshop · #175

The [map baseline](press-baseline.png) comes from `2f6854ec`. The painting is a lineup reference. The map bakes the workshop from the same model seen on foot.

[Painting and model](painting-vs-model.png) · [Beside the brewery at 2.8×](lineup.png) · [Gameplay](gameplay.png) · [Close-up](close.png) · [Flag approach](approach.png) · [Vats](vats.png) · [Delivery clip](press.mp4)

The gameplay, close-up and approach pairs show the stand-in on the left and the new workshop on the right. The [turnaround](press-turnaround.png), [back](press-back.png) and [distance view](press-distance.png) come from the native model to keep the layout consistent.

## Site and scale

The medium plot extends 7.79 model units from the centre on each axis. The doorway faces +X and the vats sit against the +Y wall. Keep the centre of the two steps clear at Y = −2.9. The southeast flag is at 75° counterclockwise from +X in model space after accounting for the walk's −135° rotation. The near vat clears the 0.83-unit half-width of the worn approach by 0.10 units. The tray bench clears the stairs by 0.14.

The workshop walls span 10.2 × 8.6. Its eaves are at 7, one unit lower than the standard house. The chimney reaches 11.61, below the crown of the first mature oak at about 12.4. The arch, steps, shuttered back windows, back door, masonry, tile courses and smoke source all belong to the existing workshop.

## Reproduce the views

Run from the checkout root with a hardware EGL device. Use separate output directories for each revision.

```sh
mkdir -p target/release
blood build native.main --release -o target/release/roadfolk
game=target/release/roadfolk
out=target/tofu-review
mkdir -p "$out"
"$game" --seed 7 --lineup --kinds TofuPress,Brewery --zoom 2.8 --size 540x560 --screenshot "$out/pair.png"
"$game" --seed 7 --lineup --kinds TofuPress --zoom 10 --size 1760x1080 --screenshot "$out/map.png"
"$game" --seed 7 --walk-lineup "$out/turn" --kinds TofuPress --turntable 16 --size 960x800
"$game" --seed 7 --walk-lineup "$out/parts" --kinds TofuPress --turntable 8 --size 640x540 --debug-parts
"$game" --demo --seed 7 --warmup 12000 --look-at 29,27 --screenshot-frame 360 --size 1440x960 --zoom 2.8 --screenshot "$out/game.png"
"$game" --demo --seed 7 --warmup 12000 --look-at 29,27 --screenshot-frame 360 --size 1440x960 --walk --circle 0,1.35 --look-up -4 --screenshot "$out/walk.png"
"$game" --demo --seed 7 --warmup 12000 --look-at 29,27 --screenshot-frame 360 --size 1440x960 --walk --circle 24,1.35 --look-up -4 --screenshot "$out/approach.png"
"$game" --demo --seed 7 --warmup 12000 --look-at 29,27 --walk --circle 0,3.8 --look-up -2 --size 1440x960 --screenshot-frame 360 --screenshot-count 120 --screenshot "$out/shot.png"
ffmpeg -framerate 60 -start_number 1 -i "$out/shot-%06d.png" -vf "crop=840:480:270:166,fps=30" -c:v libx264 -crf 18 -pix_fmt yuv420p -movflags +faststart -an "$out/press.mp4"
```

## Layout reference

[Front without smoke](press-front.png) · [Plan and elevations](press-plan.png) · [Painting prompts](prompts.md)

In the overhead drawing the door is on the left. Look up from the bottom edge for the vat elevation. The guides run through each object's centre. The entrance elevation looks in from the left edge, so the two vats line up behind the press. The plan shows the wall footprint with eaves omitted for clarity.

| Object | X | Y | Dimensions in model units |
| --- | ---: | ---: | --- |
| Screw press | 5.55 | 3.80 | 5.8 crossbeam, 2.84 bed depth, 9.32 to handle cap |
| Vat 1 | −1.60 | 3.28 | 2.93 across including hoops, 3.3 high |
| Vat 2 | −5.35 | 3.28 | 2.93 across including hoops, 3.3 high |
| Pod basket | −1.05 | 6.38 | 2.60 across, 1.42 to rim |
| Water pail | −4.95 | 6.38 | 2.20 across, 1.81 to rim |
| Trays | 4.67 and 6.63 | −6.66 | One 1.40 square on each 1.76 tray |

The pods and water stand in front of their respective vats, slightly offset toward the entrance. The two trays share a low bench beside the stairs. The approved plan governs the bench orientation and the input positions where the perspective painting differs. The dashed route beside the stairs shows free space to the existing track. These are permanent trade props. Their number does not represent live stocks or recipe quantities.

Sampled from the front in sRGB, the beam is `#dd7716`, the tofu top `#fff9da`, wicker `#d16d14`, shaded pods `#858c0d` and water `#3ea5bf`.

## Review notes

The measured plan resolves a discrepancy between the first painted projections. The revised plan leaves a gap for the flag track and keeps the stairs clear. The vats were narrowed to fit inside the track edge. The four prominent pods and single square per dark tray follow the #176 ware reference. The workshop uses its own geometry with no yard dependency.

Claude Opus 5.6 at high effort passed the revised concept, blockout, shapes and final material review. The final recheck scored 4/5 for map readability and 4/5 for readiness. From the ground, the heap of green pods can still read as leaves, and the rim hides some of the curds. The press handle has less contrast against the roof than it does against sky. No additional effect or machine animation was introduced. The clip shows a carrier collecting the existing ware at the flag and chimney smoke above the workshop.
