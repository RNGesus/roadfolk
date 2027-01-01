# Film a camera move

`tools/film` records a shot in one run of the game and encodes it as an MP4. It uses the same
release build and GPU renderer as `tools/capture`, so materials, outlines, light, smoke and carriers look as they
do on foot. It never writes saves or options.

This is the woodland shrine of seed 7, from its roots past the seal and the broken shoulder to the whole landmark:

```sh
tools/film --shot tools/films/woodland-shrine.shot --out target/film/shrine.mp4
```

![Twelve frames of the shrine film](concepts/films/woodland-shrine.png)

It writes 240 frames at 30 fps, 1440 × 900, over eight seconds.
FFmpeg with libx264 does the encoding. The launcher looks at `$FFMPEG`, then the `PATH`, then mise, and stops before
the recording if there is none. To work without FFmpeg, keep the frames instead:

```sh
tools/film --shot tools/films/woodland-shrine.shot --frames target/film/shrine
```

`--frames DIR` takes a new or empty directory. It can be combined with `--out`. Next to the PNGs is `film.json`,
written last, with the frame rate, the simulation tick of each frame and the camera's place and aim on the map.

## Choose a subject and a move

```sh
tools/film --demo --seed 7 --warmup 8400 --subject headquarters --camera orbit --ease linear --out target/film/castle.mp4
tools/film --demo --seed 7 --warmup 8400 --subject bakery --camera close-up --seconds 4 --out target/film/bakery.mp4
tools/film --seed 7 --subject 26,11 --camera reveal --size 1920x1080 --fps 60 --out target/film/harbour.mp4
```

| `--camera` | Move |
| --- | --- |
| `orbit` (default) | Once round the subject. With `--ease linear` the clip loops. |
| `flyover` | Towards the subject and across the top of it, looking ahead and down. |
| `tracking` | Beside a moving subject, swinging 40° round it. |
| `reveal` | Low and close, up the front, then back until all of it shows. |
| `close-up` | A slow push in with a slight turn. |

`--subject` takes a map tile (`36,55`), `headquarters`, a building kind (`Bakery`; the first one built), a ruin
(`shrine`, `stone-ring`, `harbour-light`, `watchtower`) or `carrier`. A tile with a building or ruin on it means all of it.

The move fits itself to the subject's size. Adjust it with `--distance`, `--height` (both in walk units; a map step
is 18), `--angle` (degrees round the subject; 0 looks from the south), `--fov` and `--ease linear|in|out|smooth`.
`--seconds`, `--fps` and `--size` set the format. The frame rate must divide 60, as the game's effects run on a 60 Hz
clock and each frame shows one of its steps. The camera's place follows from that step, so a 30 fps and a 60 fps
film of the same shot pass the same points at the same time.

The game's haze hides everything beyond about 200 units, so a shot that leaves its subject out there is refused. Narrow
`--fov` values need a shorter `--distance`.

The camera stays above land and water but goes through walls and trees. If something stands in the way, try another
`--angle`, `--distance` or `--height`. The HUD is left out unless you add `--hud`.
Other scene options such as `--warmup`, `--dig-stage`, `--map-size` and `--tune` work as in `tools/capture`.
The game settles for five seconds before the first frame, so that smoke has risen.

### Follow a carrier

```sh
tools/film --demo long-road --seed 7 --warmup 900 --subject carrier --camera tracking \
    --out target/film/carrier.mp4
```

`carrier` picks the one on land who walks most during the shot, so the choice is the same on every run.
The camera follows a little softly to round off the corners.

## Save and replay a shot

`--save-shot FILE` keeps the options and turns the move into camera positions:

```sh
tools/film --seed 7 --subject shrine --camera reveal --save-shot target/film/mine.shot --out target/film/one.mp4
tools/film --shot target/film/mine.shot --out target/film/two.mp4
```

The second film has the same poses and ticks as the first. A shot file is a list of game options without the dashes:

```text
# East, north and up from the subject, in walk units: the camera, then the point it looks at.
seed 7
subject 36,55
seconds 8
key 24,-23,7 16,-8,6
key 0,-79,19 0,1,24
```

The name must end in `.shot`. Shot files set the scene, camera and format only. Output paths and `--tune` stay on the
command line.

Edit the `key` lines or add more. They are spaced evenly in time and joined by a smooth curve, and a path that ends on
its first key loops. Options after `--shot` override the file, so
`--shot mine.shot --subject 18,9` films another landmark along the same path, and `--camera orbit` drops the path.

## Compare before and after

Film the same shot with both builds, then check that only the picture changed:

```sh
tools/film --shot tools/films/woodland-shrine.shot --frames target/film/before --out target/film/before.mp4
# Change the lighting or the model. For art settings alone, add --tune FILE to the second command instead.
tools/film --shot tools/films/woodland-shrine.shot --frames target/film/after --out target/film/after.mp4
cmp target/film/before/film.json target/film/after/film.json
ffmpeg -i target/film/before.mp4 -i target/film/after.mp4 -filter_complex hstack \
    -c:v libx264 -crf 16 -pix_fmt yuv420p target/film/compare.mp4
```

Matching `film.json` files mean the same poses, ticks and final world in both. Use saved keys rather than a preset when a
model's size changes, as a preset would reframe it. To film an older build that has `--film`, set `ROADFOLK_BIN`.

The [Bloodshot study](../tools/films/shrine/README.md) of the same move is optional and separate.
