# Art notes: current style and review

Roadfolk has one illustrated look. The overhead map bakes 3D models into sprites and uses the
paintings in `assets/buildings/sprites/illustrated/` until the bake finishes. The overhead mill
renders its tower and moving sails in 3D; the walk builds a full tower around the same rotor.
The headquarters defaults to the spired ashlar castle; `--hq tower` (browser: `?hq=tower`)
chooses the Z-plan tower house instead.

## Style direction

- **Readable at play zoom.** Give each trade a distinct outline and an unmistakable prop. Judge
  both at zoom 2.8 before adding details that only show up in a close-up.
- **A shared kit and lighting rig.** The buildings share materials sampled from the paintings,
  door and roof proportions, an overhead camera, lighting and ink. See
  [the live 3D design system](live3d-style.md) and [the painting-to-model guide](painting-to-model.md).
- **Ground contact.** The roads are packed earth with rounded corners, ruts and a worn verge.
  Busy roads with a donkey are wider grey gravel. In the walk, sloped sites get stone footings
  down to the terrain; walls, roofs and signs need to read from every side.
- **Pixel settlers and animals.** `pixfolk.rs` renders small shape models into sprites designed
  for the pixel scale: big hands and boots, clear walking poses and silhouettes, and a few flat
  shades with ink. Tool hafts and fishing lines use a lower coverage threshold so they stay
  visible. Settlers and their carried wares share a device-pixel scale; at low zoom they fall back
  to filtered sprites. The illustrated carriers stand in until the pixel sprites are ready.
- **Work is visible.** Mills turn, sawmill blades spin, and the smelter fire and mint press have
  animated poses. `fx.rs` adds smoke, steam, sparks and dust at the model's emitter points.
  Staffed pig farms and donkey breeders populate their pens; `herds.rs` tracks the breeding
  cycle and animals leaving for the flag.

## How to look at the art

- **In a settlement:** `cargo run --release -p roadfolk -- --demo --seed 7 --warmup 12000 --zoom 2.8`.
  For a native capture add `--screenshot /path/to/shot.png`. With Xvfb and xauth installed, it
  uses a private virtual display and waits for the art to bake. `--visible` uses a normal window.
- **In the browser:** start `python3 -I tools/web-dev.py --host 127.0.0.1 --port 8081` and open
  `http://127.0.0.1:8081/?demo&seed=7&warmup=12000&zoom=2.8`. Allow time for the live art to
  replace the stand-ins. For smoke, moving parts and pen activity, record a clip at 1× speed
  rather than judging a still.
- **Beside the painting:** `--lineup --kinds Bakery,Well --zoom 6` (browser:
  `?lineup&kinds=Bakery,Well&zoom=6`). Use `--lineup --nature` for trees, stone heaps and fields.
  Add `--debug-parts` to spot overlaps, floating pieces and gaps.
- **From every side:** `--walk-lineup DIR --kinds Mill,Well` writes four views per building.
  Use `--walk-lineup DIR --nature` for trees, heaps, fields and flags; `--walk --look-at forest`
  starts at ground level in the woods.

## What to watch for

- When the demo hits stock targets, many buildings idle; a still chimney doesn't necessarily
  mean its emitter is broken. Use a scene with production running when checking effects.
- On a software renderer the full bake can take tens of seconds. Don't judge the finished art
  while paintings are still standing in.
- At a fractional browser device-pixel ratio, CSS scaling can make otherwise crisp pixel art
  uneven. Check a whole-number scale as well before changing the sprites.
