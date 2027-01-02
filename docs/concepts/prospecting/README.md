# Prospecting the mountain

Open **Demos → Mountain prospecting** to follow a survey. On seed 7 the
prospector walks from headquarters to the flag at (40, 40). Press **Esc**
to put away a tool, then inspect the flag or a finished sign.
The [gameplay guide](../../../README.md#prospecting-a-mountain) covers
dispatch, mine placement and depletion.

[Watch the trip and the first sample in the running game](survey.mp4)
(7.4 seconds, 720 × 520, H.264). The camera changes from the map to
the first-person view on tick 72. The prospector taps the ground three
times, plants the iron sign and moves on.

![The selected road flag and the eight signs in the seed 7 demo](gameplay.png)

Select a sign to see the two-step mining radius. **Choose Gold mine**
selects the building tool. You still decide where to place the mine.
This WebGPU view shows the large deposit at (40, 42) in the same demo.

![The selected gold sign, the dotted reach boundary and the Choose Gold mine button](inspection.png)

## From the study to the game

The ochre hat, brass disc, teal sleeves and leather sample pack identify
the prospector on the road. The two projections use the same poses. At
ground contact the worker leans over the short pick, with both hands on
the haft. The travelling poses and testing poses occupy the new strip
below the restoration crew in the [settler atlas](../../../assets/walk-settlers.png).

![Painted study on the left and matching in-game views on the right](lineup.png)

[Full painting](prospector-front.png) · [Study prompts](prompt.md)

![Pick lifted, swinging and striking the ground, followed by side and rear views](fieldwork.png)

## Reading the signs

Each row adds a clump. From left to right the columns show coal, iron ore,
gold and granite. Each pair shows the sign on foot and a detail of the map
at 1.6 zoom, enlarged twofold with nearest-neighbour sampling. The map and
both sides of the wooden board share the outlines of the mineral pieces.
There is space between the pieces even on the smallest three-clump faces.

![Four minerals at small, medium and large reserves, each shown on foot and on the map](minerals.png)

### Highlights and shadows on foot

The top row shows the first model. The bottom row uses
[Bloodshot vertex colours](../../../pkg/live3d/API.md#painting-a-sheet-and-its-end-faces-together)
on the same corners. The coal catches a blue-grey glint, the iron and gold
have warmer ridges, and the frame is darker in the cut just inside its lip.
The last column shows gold at dusk.

![The same boards before and after the paint pass, with coal, iron, gold, granite and gold at dusk](finish.png)

Across all four minerals and four states, including empty, only the
colours changed. The 12,632 vertices kept their positions, normals, texture
coordinates, grain and ink IDs. All twelve map examples matched pixel for
pixel.

## A working gold mine

These are four points in one seed 7 game. After the survey, a gold mine
at (40, 44) drew from (40, 42), two steps away. The mine and its road
were ordered together. A fisher helped supply meals. The sign follows the
remaining deposit at that tile, while the finished mine reports its whole
catchment. The pale X marks an exhausted tile.

![A mine under construction, then working, as the same sign loses clumps](gold-mine.png)

![The same gold sign at 11, 9, 7 and 0 loads, from daylight to night](reserves.png)

| Game tick | Loads at the sign | Reading |
| --- | ---: | --- |
| 810 | 11 | Large |
| 1,767 | 9 | Medium |
| 2,049 | 7 | Small |
| 3,036 | 0 | Empty |

## Reproducing the views

The stills use the first frame after warmup. These examples show a flag
ready for a second trip and the raised pick in the first test.

```sh
mkdir -p target/prospect
export ROADFOLK_BIN="$(tools/build native.main roadfolk)"
tools/capture --seed 7 --demo prospecting --warmup 810 --zoom 2.1 \
    --size 1440x880 --screenshot-frame 1 --screenshot target/prospect/flag.png
tools/capture --seed 7 --demo prospecting --warmup 73 --walk --look-at 41,40 \
    --circle 180,0.72 --look-up -9 --size 960x760 --screenshot-frame 1 \
    --screenshot target/prospect/raised.png
```

For the mineral sheet, run `--demo prospecting --warmup 820 --screenshot-frame 1`.
Use the following seed and tile for `--look-at`. The middle iron view uses
`--circle 225,0.70` to see the back. The others use `--circle 45,0.70`.
The last number in each entry is the pitch for `--look-up`. The walk
uses a 900 × 740 window. For the map, use the same seed and tile with
`--size 800x600 --zoom 1.6` and omit the walk camera options.

| Mineral | Small | Medium | Large |
| --- | --- | --- | --- |
| Coal | 7 · (43, 44) · 8° | 10 · (36, 18) · −7° | 5 · (27, 28) · 19° |
| Iron ore | 7 · (41, 40) · −6° | 3 · (23, 29) · −7° | 8 · (29, 20) · −7° |
| Gold | 5 · (24, 28) · −7° | 7 · (36, 42) · −6° | 7 · (40, 42) · −11° |
| Granite | 8 · (25, 25) · 14° | 7 · (39, 42) · −8° | 7 · (40, 45) · 7° |

To [record the motion](../../art-review.md#record-motion-in-the-running-game),
use the same release game for both sequences and start with an empty directory.

```sh
mkdir -p target/prospect/film
tools/capture --seed 7 --demo prospecting --warmup 0 --look-at 36,37 \
    --size 1080x820 --zoom 2.4 --screenshot-frame 1 --screenshot-count 216 \
    --screenshot target/prospect/film/road.png
tools/capture --seed 7 --demo prospecting --warmup 72 --walk --look-at 41,40 \
    --circle 200,0.9 --look-up -9 --size 1200x900 --screenshot-frame 1 \
    --screenshot-count 228 --screenshot target/prospect/film/tap.png
ffmpeg -framerate 60 -start_number 1 -i target/prospect/film/road-%06d.png \
    -framerate 60 -start_number 1 -i target/prospect/film/tap-%06d.png \
    -filter_complex '[0:v]crop=720:520:180:108,setsar=1[r];[1:v]crop=720:520:240:140,setsar=1[t];[r][t]concat=n=2:v=1:a=0,fps=30[v]' \
    -map '[v]' -c:v libx264 -preset slow -crf 16 -pix_fmt yuv420p \
    -movflags +faststart -an target/prospect/film/survey.mp4
```
