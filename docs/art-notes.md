# Art notes: current style and review

The map pairs **pixel settlers** with **modelled illustrations**; **first-person walk**
shows the same settlement at ground level. The map bakes 3D models into sprites in stages.
Buildings show their plots until their sprites are ready. Construction then shows a faint
preview of the finished model. Trees, rocks and figures appear as their sprites bake. The
paintings in `assets/buildings/sprites/illustrated/` are comparison lineup references only. The
overhead mill renders its tower and moving sails in 3D; the walk builds a full tower around the
same rotor.
The headquarters is the spired ashlar castle. In the comparison lineup it sits beside
`castle.png`, a reduced castle render. The older concept painting is `headquarters.png`.
The old voxel, smooth, fine and FLUX-painted styles and
building themes can be found in [the project history](https://github.com/RNGesus/roadfolk/blob/5a9073f/docs/art-notes.md).

## Style direction

- **Readable at play zoom.** Give each trade a distinct outline and an unmistakable prop. Judge
  both at zoom 2.8 before adding details that only show up in a close-up.
- **A shared kit and lighting rig.** The buildings share materials sampled from the paintings,
  door and roof proportions, an overhead camera, lighting and ink. See
  [the live 3D design system](live3d-style.md) and [the painting-to-model guide](painting-to-model.md).
- **Mountain ground.** Bare rock on the map is a few broad ledges with lit edges, not a grid of outlined
  stones, and stays quieter than the mines on it ([before and after](concepts/mountain-ground/README.md)).
- **Ground contact.** The roads are packed earth with rounded corners, ruts and a worn verge.
  Busy roads with a donkey are wider grey gravel. In the walk, sloped sites get stone footings
  down to the terrain; walls, roofs and signs need to read from every side.
  - **Grass at every foot.** As in the paintings, each baked model (except the mines, on bare mountain
    rock, the dig sites and the live-drawn mill) gets grass tufts and the odd flower along the
    outside of its walls and crags, and now and then by a prop (`live3d.foot_greenery` and
    `plant_greenery`, planted into every pose). Doorways, floors,
    paths and the ground inside walls stay clear. Each blade is one flat kite: the walk traces
    light at every corner, and leafier tufts delayed the weathering pass by seconds. Blades are
    cut short at the footprint edge.
  - **Worn yards and road edges in the walk.** A flat building sits on a rounded apron of worn
    earth that frays into the grass (`foundation` and `apron_point` in `pkg/walk/scene_ground.blood`).
    Roads and flags get a ragged verge with the same blend (`pkg/walk/roads.blood`). Both end in the
    terrain's own paint and light (`ground_vertex`), so they don't leave a seam.
  - **[Roads over slopes in the walk](concepts/roads/README.md).** To follow the
    [rounded grades](concepts/smooth-ground/README.md), the tread and verge split at the same
    thirds as the ground beneath them. A joint at each node covers the corner. All land
    roads at a flag share one joint, wider than the road. Wear comes from noise at the place
    itself, so stripes, ruts and scuffs run on across segments. A sheet sinks as it fades: where
    roads overlap, the more worn one shows.
- **Surfaces.** Moss and ochre roof tiles are mottled per tile (dark, sunny and patchy tiles,
  some bare), with a weaker tile-edge shine than clay. Stone and timber darken near the
  ground (`grime` in both the map and walk shaders). Mine and quarry crags are faceted rock
  (`live3d.Boulder`: cut corners, a ragged waist, tapered and tilted tops), not rounded
  blocks.
- **Building weak spots** (blind reviews, 2026-12-12), and what was done about them:
  - the coal mine's pale blocks with a dotted seam read as faces: its rock is now all coal-dark,
    and seams run as a continuous wandering vein rather than a row of dots;
  - the cart's coal was laid in a spiral and read as a coil: it is now a scattered mound of lumps;
  - the first mine and quarry backs formed a grid of cubes. Staggering the courses helped,
    but a later trial with tall tilted slabs lost the chunky stone steps. Keep the
    [blocky silhouette](concepts/mine-and-quarry/stone.png), vary the widths and chip the
    exposed corners. A bright strip of iron looked stuck on, and clusters of gold looked
    like flowers. Break the stone around [iron and gold](concepts/mine-and-quarry/mineral.png),
    letting a few facets catch the light. Rest the three long props on their
    [own rack](concepts/mine-and-quarry/timbers.png), clear of the rock on all four mines.
  - the gold mine passed for the granite mine, and the fisher's boat for red planks. Gold needs a few large,
    half-buried masses in warm stone, and the boat and net pale bare wood and cord
    ([before and after](concepts/gold-mine-and-fisher/README.md));
  - moss on rocks read as round "broccoli balls": `live3d.moss` lays low pads along a block's edge,
    a few hanging over it. Bushes on open ground keep `live3d.bush`;
  - the walk lineup shows a donkey and foal in their pens. The fisher's boat is hauled up on two log rollers instead of trestles;
  - the sawmill's lean-to hid its planks, and the donkeys merged with a dark pen and fence. Keep the
    planks clear of the roof and the pens on pale straw ([before and after](concepts/donkeys-and-sawmill/README.md));
  - the woodcutter's slit was the log bay's board wall ending flush with the end walls' plaster.
    The storehouse's lone crate moved from in front of the steps to the stack's far end;
  - fine hatching on the castle came from 16-bit depth in headless GPU captures. The capture
    path now prefers 24-bit depth when the driver supports it. Rule that out
    before changing the stones. The faint line at eye height also appeared in Xvfb and remains
    a separate observation.
- **Pixel settlers and animals.** `pkg/pixfolk` renders small shape models into sprites designed
  for the pixel scale: big hands and boots, clear walking poses and silhouettes, and a few flat
  shades with ink. Tool hafts and fishing lines use a lower coverage threshold so they stay
  visible. Settlers and wares share a device-pixel scale. At low zoom they fall back
  to filtered sprites. The game queues capped carriers and the people behind counters first and
  bakes them across the opening frames. Both views use a stable worker ID to select the same face
  and outfit. The map uses a capped carrier when available until the requested pose is ready.
  Deer, pack donkeys and field crops appear as their sprites bake. Only ripe grain has a
  reference painting (`wheat.png`).
- **Animals and loads in the walk.** The [eye-level animals](concepts/animals/road-and-pens/README.md)
  turn in 15° steps. The offline painter keeps the muzzle, feet and eyes legible at that scale.
  Both views use the same twenty ware sprites from the first frame. The lowest visible pixel
  of each load determines where it rests on the donkey’s rack. [Goods at a flag](concepts/flag-wares/README.md) lie in a ring
  wide enough for the widest sprite from any angle. Each stands on its own underside and leans
  only as far as the slope outruns the rise already drawn into planks and logs, and never so far
  that the pixels skew. Shadows under planks and logs run back beneath the far end.
- **Named geography in the walk.** Regional ground colours and oak/fir proportions are blended
  across the border, not painted as hard bands. For seed 7, compare the sandy oak shore with
  the darker, mixed woods and the cooler grass and stone in the fir-heavy highlands. The
  overhead map keeps its existing palette and sprites; press `R` there to toggle region names.
- **Open ground in the walk.** Meadow, sand, rock, snow and lake each have their own paint, and snow
  starts at the same height as on the map. Road verges, aprons and yards fade into that paint through
  `ground_vertex`, so their outer edges don't show ([before and after](concepts/walk-terrain/README.md)).
- **Landmark ruins** ([ruins.md](ruins.md)). There is one per region outside the seat, modelled from approved
  paintings in `docs/concepts/ruins/`.
  - **Style:** the house kit, a little too tall and too precise next to the settlers' houses.
  - **One impossible touch each:** a floating crown, a floating crystal, a sealed door, floating capstones.
  - **One cool accent each:** cyan, amber, violet or crimson. A second ruin of a kind takes a second accent (spring green, ice blue, rose, emerald), so two landmarks never look alike.
  - **Keep the effects quiet:** an emissive seam or tick, a small glow, vapour swirling up into the sky (faint soft dots, paler as they climb; see the `*vapour*` concepts), a slow bob and turn on separate GPU meshes. Don't add more glow, and no dark rims round the stone.
  - **Weak spots:**
    - the shrine's flanking rocks are boxy;
    - the stone ring's hedge still shows distinct blocks at eye level;
    - the capstone curls have less detail inside the cloud than the painted wisps;
    - the shrine’s rear wall has regular courses, and its [curl above the arch](ruins.md#applying-the-stone-ring-pass-to-the-shrine) is taller and softer than painted;
    - the map sprites bake after the buildings, so landmarks can take longer to appear on a slow GPU.
  - **Check them with:** `--walk-lineup DIR --ruins` (painting beside model, plus four sides and a plan from overhead), and
    `--walk --look-at X,Y` at a ruin's node (`--look-up DEGREES` tilts the first view, `--circle DEG[,STEPS]` walks it round the ruin, 180 from behind), and `--look-at X,Y --zoom 2 --screenshot FILE` for the map sprites.
- **Feet in the walk.** Keep [contact shadows](concepts/settlers/ground-contact/README.md)
  short. A person stands over a soft patch, and an animal casts a longer one aligned with
  its body. The ground, road tread and pen floor each set the height. Check both midday
  and night when adjusting `contact.alpha` or `contact.size`.
- **Work is visible.** Mills turn, sawmill blades spin, and the smelter fire and mint press have
  animated poses. `pkg/fx` adds smoke, steam, sparks and dust at the model's emitter points.
  Chimney smoke is a continuous plume of soft vapour-brush puffs that curl and sway, not a row
  of beads; its `smoke.*` knobs are in `assets/tune.txt` (views "Village smoke" and "Map: village smoke").
  Staffed donkey breeders populate their pens. `pkg/herds` tracks the breeding
  cycle and animals leaving for the flag.

## How to look at the art

**New models and effects go through [art-review.md](art-review.md):** stages with gates, an independent
reviewer before you show anything, variant sheets to pick from (`tools/variants`), and live knobs
(`assets/tune.txt`, the `/tune.html` page of `tools/web-dev`).

- **In a settlement:** `target/release/roadfolk --demo --seed 7 --warmup 12000 --zoom 2.8`.
  For a native capture add `--screenshot /path/to/shot.png`. It draws off screen
  on the GPU, without a display, and waits for the art to bake.
- **In the browser:** start `tools/web-dev --host 127.0.0.1 --port 8081` and open
  `http://127.0.0.1:8081/?demo&seed=7&warmup=12000&zoom=2.8`. Allow time for the bake to finish.
  For smoke, moving parts and pen activity, record a clip at 1× speed
  rather than judging a still.
- **Beside the painting:** `--lineup --kinds Bakery,Well --zoom 6` (browser:
  `?lineup&kinds=Bakery,Well&zoom=6`). Use `--lineup --nature` for trees, stone heaps and fields.
  Add `--debug-parts` to spot overlaps, floating pieces and gaps.
- **Restoration.** Use `--seed 7 --dig-stage 2,2 --look-at 56,44 --zoom 2.8` for the watchtower
  during repairs or `--dig-stage 3,4` for the finished tower. Add `--walk` for eye level.
  [Restoration](ruins.md#restoration) lists the stages.
- **From every side:** `--walk-lineup DIR --kinds Mill,Well` writes four views per building.
  Use `--walk-lineup DIR --nature` for trees, heaps, fields and flags, `--walk-lineup DIR --ruins`
  for the ruins beside their paintings; `--walk --look-at forest`
  starts at ground level in the woods.

## What to watch for

- When the demo hits stock targets, many buildings idle; a still chimney doesn't necessarily
  mean its emitter is broken. Use a scene with production running when checking effects.
- On a software renderer the full bake can take tens of seconds. Don't judge the finished art
  while models and figures are still baking.
- At a fractional browser device-pixel ratio, CSS scaling can make otherwise crisp pixel art
  uneven. Check a whole-number scale as well before changing the sprites.
