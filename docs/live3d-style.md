# Live 3D buildings: the design system

The overhead map bakes 25 of the 26 building kinds (`pkg/live3d/`) into sprites in stages.
This includes the dig site's palette icon. The yard itself shows supplies during restoration.
Other buildings show their plots until the sprite is ready. A construction site then shows
a faint preview of the finished model. The mill draws the kit-built tower and rotor in
`pkg/live3d/mill.blood` in both views. The map renders them in a depth-tested pass in
`pkg/bake/mill3d.blood`.
These are the shared rules that make the models read as one set.

## 1. One rig (`pkg/bake`): never per model

- **Camera**: orthographic, 45° around and 30° up (`VIEW`), the same as `mill3d`.
  `UNIT` = 2.45 world px per model unit.
- **Sun**: `SUN` = (0.50, 0.15, 0.85), high and from the viewer's left. Both fronts the player
  sees are lit, the left one more. Self-shadows come from a 1536² shadow map (3×3 PCF). The
  ground shadow is baked as 17 sun-direction projections plus a contact mask (`sunlight.Shade`),
  drawn into the game's shadow layer through `BakedSprite.shadow`; flat sprites shear their
  silhouettes by `light.shadow()` in the same pass.
- **Sky occlusion**: 24 cosine-weighted sky directions (`AO_DIRS`), each a depth map, packed
  into one atlas (`AO_COLS` × 640 px tiles). The lit shader averages what each surface point
  sees of the sky, so corners, eaves, the gaps between stones and the inside of an oven go
  dark without any hand-painted shading.
- **Light** (`pkg/bake/shaders.blood`): warm sun, a sky fill that is bluer on top and warmer below, scaled
  by the sky occlusion to a warm dark brown (not grey), contact darkening near the ground, and
  a saturation push in the shade, because painted shadows keep their colour. `Grain.Glow`
  materials (`Ember`, `Flame`, `Blaze`, `HotBread`, `Lamp`) are self-lit. A fire is layered
  tongues: red-orange `Flame` outside, orange `Ember` inside, a yellow `Blaze` heart.
- **Lamp** (`Model.lamp`, optional): one warm point light, unshadowed, that lights only the
  faces turned towards it. It is for a lantern inside an open bay, which the high sun and the
  sky occlusion would otherwise leave dark. Keep it inside the walls: it shines through them.
- **Ink**: every kit part gets its own id (`Geo.next_part`, kept in vertex alpha), rendered in
  a parts pass. Native post-processing and the browser compute shader draw firm lines where a part stands in front of something further
  back, and light lines where two parts touch, as a painter outlines stones, tiles and planks.
  Wrap a surface that should read as one piece in `Geo.one_part` (a plaster wall, a mortar
  core, a dome), or it gets lines along its seams.
- **Bake**: 5 texture px per world px, rendered at 2× with MSAA 4, inked, downsampled,
  sharpened (unsharp mask 0.45), with a 1px ink outline (`INK`), then mipmapped. A model costs
  nothing per frame beyond one sprite.
- **Bake targets** in `pkg/bake/rig.blood` use
  4× MSAA for the lit, shadow and scratch targets, and a single-sample target for the parts pass
  so neighbouring part IDs stay distinct.

## 2. One palette (`Mat`)

Every surface takes a `Mat`, and each `Mat` has one RGB value, sampled from the paintings
(Tile, Moss, Slate, Limestone, Plaster, Oak, Plank, Clay, Iron, Steel, Sack, Wicker, Bark,
Endgrain, Leaf, Water, Rock, RustRock (iron mine), CoalRock (coal mine), Pine, Pig, Donkey,
Thatch (the farm's straw roofs), Banner (flags and the shield's field), Ashlar (the castle's
pale dressed stone), Foliage (oak), Trunk (the painted trees' warm orange-brown trunks), Shoot
(young grain), Wheat, Granite (the cool grey rock of the stone heaps), …).
Models don't pick their own colours. Variation comes from a per-piece `jitter` (±6–10 %) and
from grain (`Grain`: wood, stone, tile, plaster, cloth, end-grain rings, dug earth, glow),
which the shader adds procedurally. A colour that is missing becomes a new `Mat` entry, with
the painting it was sampled from noted beside it.

## 3. One kit (`pkg/live3d/kit*.blood`): shared proportions

For a silhouette that changes along its length, try the [Bloodshot loft kit](../pkg/live3d/API.md#sculpted-forms).
Shape a few sections in Z-up model space. Check the outline before subdividing.
Use [open rows and vertex tints](../pkg/live3d/API.md#open-sheets-and-painted-folds)
for draped cloth or for colour that follows a sculpted surface. Keep existing
terrain and road builders for surfaces that need to follow the playable ground.

| Constant | Value | Meaning |
|---|---|---|
| `DOOR_H` × `DOOR_W` | 5.2 × 2.6 | a door fits a carrier (about 7 units tall in chibi scale, as in the paintings) |
| `COURSE` | 0.9 | height of a course of stone (quoins: 1.15 ×) |
| `PLINTH` | 2.7 | the stone footing under plastered walls (the bakery uses 0.7 × of it) |
| `EAVE` | 8.0 | eave height of a one-storey house (cottages and huts under a big roof may set their own lower eave, e.g. the forester and woodcutter at 7.0) |
| `PITCH` | 0.58 | roof rise per unit of run |
| `OVERHANG` | 1.1 | eaves and verges |
| `TILE_W` / `TILE_STEP` / `TILE_T` / `TILE_ARCH` | 1.85 / 1.55 / 0.75 / 0.07 | chunky tiles: thick bevelled slabs laid in columns, each front edge stepping over the course below (chunky, not humpy) |
| ridge rolls | 0.78 | the only rounded tiles, on `Tile` (as `TileRidge`) and `Slate` roofs; the slabs run right out to the verge, as in the paintings. `Moss` roofs get a row of the same chunky slabs laid flat along the ridge |
| tile finish | `edge_shine`, `tuck` | each tile's top is flat and matte (a fine darker grit in the shader, no gradient), darkened only where it tucks under the course above. A thin pale band runs along the crest of its rounded front and side edges, brightest where they face the sun, and the ridge rolls get the same stripe. This is the painted tiles' shine: it outlines every tile, so the roof pops |
| `BEAM`, `WALL`, `PANEL` | 0.5, 0.5, 2.6 | timber size, wall thickness, half-timber post spacing |
| `BEVEL` | 0.16 | every box is chamfered, so no razor edges |

Parts:

- Walls: `masonry`, `plaster`, `quoins`, `half_timber`, `boards` (upright plank walls), with
  `Hole`s and `arched_hole`s for doors and windows; `door`, `arched_door`, `window`
  (= `casement` + `shutters`), `casement`, `frame`, `awning`, `steps`, `post` (an oak post on
  a stone pad), `strut` (braces).
- Stone ([stonework.blood](../pkg/live3d/stonework.blood)): blocks are whole and fitted, as
  on the headquarters. `masonry` and `quoins` take all the walls of a house at once, so that one
  slab turns each corner, the walls taking turns to own it. `Arch` tapers its stones and cuts the
  courses over its shoulders to fit; `course` and `core` lay a shaft or a cornice; `rings` a drum
  or a dome; `coping` tapered slabs round a well or a hearth.
  - Keep every face in its plane and every joint tight. Blocks standing proud by different
    amounts over dark gaps read as plates stuck on a wall.
  - Wear only the edges, and only a little: each corner of a block has its own bevel (`HEWN`), and
    fieldstone and copings are cut rougher than house stone (`RUBBLE`, `COPING`). The castle's
    stone (`Ashlar`) stays true.
  - Joints are fine lines. Pointing lies just behind the bevels: deeper, the joints go dark;
    nearer, it shows through a corner as a seam.
  - An arch stays round, and stands well out of the wall (`Arch.proud`), so its edges catch the
    light and it throws a shadow. Never square it off to fill the opening.
  - The walk blends the light of this stone, and of finely sampled plaster, over the joints
    (`light_course` and `Walls.step` in `pkg/walk/occlusion.blood`). New builders register their
    faces in `Geo.light_faces`, `Geo.light_blocks` or `Geo.light_courses`.
- Backs: `back_wall` lays out the windows (and an optional door) of a wall the map never
  sees, and `dress` frames them: a door with a sill stone, windows with or without shutters.
  Pass the same holes to the wall builder and to `dress`. `sign_back` gives a hanging sign's
  other face, so the emblem shows from both sides.
- Roofs: `Gable` (`build` + `gable_end`; lays a ridge board, so no gap shows along the
  ridge from below), `slope` (one tiled plane), `lean_to` (a porch or side roof off a wall,
  with its header beam; returns its eave height), `hip_roof` (four tiled slopes to a point;
  returns the apex, for a chimney), `pantile`, `chimney` (bonded courses of whole
  blocks under a rim of blocks round a sooty hollow). A small roof takes `Gable.build_finer`:
  the same planes and reach in smaller tiles, so its short slopes show enough courses (0.72 on the
  smelter and tofu press, about the tile of the headquarters' turrets; 0.6 on the well).
- Props: `barrel` (separate staves, a wooden head in three boards), `sack` (six deep folds under a
  cord), `crate_box` (boards behind a braced frame), `loaf`, `bread_basket`, `woodpile` (logs
  lengthwise), `log`, `plank_stack`, `bench`, `saw_blade`, `chopping_block` + `axe`, `anvil`
  (on a stump), `grindstone`, `workbench`, `hammer`, `hanging_tools` (a rack of hammers, saws
  and tongs), `lantern` (returns the flame for a `Glow` emitter), `planter` + `sapling` +
  `leaf`, `cask` (a barrel on any axis, e.g. lying in a rack), `pine` (tiers of thick drooping boughs),
  `bush` (broad leaves shingled over a dark heart, for shrubs at the foot of rock and walls),
  `broad_leaf` (its blunt leaf, also for vines), `sheaf` (bound wheat, ears up),
  `straw_heap`, `hay_bale` (ragged at both ends), `leaf_in`
  (a pointed leaf in any `Mat`, used for the oak, fir and wheat blades).
- Use `corbel_ring` and `cone_roof` for the overhanging stone course and steep
  tiled roof on a tower. The cone returns its tip for a `banner` with a pole, knob and
  double-sided swallowtail. Use `stepped_gable` for a continuous stone gable.
  The castle has its own wall, arch, drum and battlement builders in
  [castle_ashlar.blood](../pkg/live3d/castle_ashlar.blood).
- Thatch: a `Gable` or `slope` with `tile: Mat.Thatch` lays courses of bundled straw with a
  thick, scalloped eave instead of tiles. Each course is one part, so the ink follows the courses and
  not the bundles: outlined one by one, the bundles read as shingles. The ridge is a saddle of straw
  under crossed hazel spars ([before and after](concepts/farm-thatch/README.md)).
- For a rock face, give `outcrop` the limits of each horizontal bed and one entry per
  stone along its longer axis. It staggers the joints and returns each `Boulder` with its
  entry. `build_ledge` sets the coal vein or iron and gold pockets into the side of the
  block, including its chamfers. Low moss can grow along the exposed top.
- Animals: `animals.blood` builds the map herd models (pigs, piglets, donkeys and foals) in four
  facings with a standing pose and two stride poses. `pkg/pixfolk` supplies the overhead figures
  (settlers, deer, pack donkeys and pen animals). The walk and its farm lineup use
  [24-view sprites](concepts/animals/road-and-pens/README.md) painted offline from the models in
  `pkg/live3d/sculpts.blood`. `pkg/herds` moves the animals in their pens.
- Primitives: `cuboid`, `block`, `lathe`, `lathe_arc`, `rod`, `disc`.

A model is composed from these. A part that two buildings would want goes into the kit, not
into the building.

A shared part that gains detail must not move what a model lays after it. Draw the new detail
from `live3d.own_stream(at)` and take as many numbers from the model's `Rng` as the part did before.
Grass moves too: `foot_greenery` plants by the triangles within one unit of the ground, so keep the
lowest faces of a prop where they were. A crate's boards lie over its old flat sides, which show as
the dark joints.

## 4. Footprint and height

The Rust version tested these limits on every model. The Blood tests compare each model with its
recorded mesh instead, so check a new or changed model against them in the lineup:

- Nothing goes below ground.
- Nothing below door height leaves the footprint diamond (`footprint_half`, ±0.3).
  Eaves may overhang by 0.9.
- The building fills its footprint (it reaches at least half way to each front edge).
- The **roof height** (walls and main roof mass, outside `Geo.roof_top`) stays under 2.1 × the
  half footprint; the headquarters may reach 3.2 ×, so it towers over the settlement as the
  castles of the early settlement games do, and the mill 3.7 × (it is a tower with sails).
- **Roof-top features** wrapped in `Geo.roof_top` (cupolas, banner poles, chimneys, finials;
  `live3d.banner` and `live3d.chimney` wrap themselves automatically) are exempt from the roof limit
  and checked only against a looser total-height ceiling (3.2 × the half footprint; 3.7 × for the
  mill) so they stay inside the baked sprite frame without squashing eaves.

The building tests compare emitter kinds and positions, and `Model.lamp`, with recorded values.

A slanted `strut` that starts at z = 0 dips below ground by half its width; start its foot a
little up (the grindstone's trestles start at 0.18).

## 5. Judgement: what a model shows

Turning a painting into a model raises the same conflicts again and again (camera angle,
enlarged props, things hidden by roofs or in the dark). The rules that held up, the strategies
that failed and a checklist are in [painting-to-model.md](painting-to-model.md).

- **Props show the building's real inputs and outputs, where the work would put them.** The
  bakery shows flour sacks by the window, a water barrel by the steps, loaves baking in the
  oven's glowing mouth, and a basket of finished loaves in front of the oven. Its door is
  shut, and no loaves lie on the floor behind it. A painting is
  the reference for mood, colour and silhouette, not a list of things to copy. Drop any
  painted detail that makes no sense.
- **Fidelity: match the painting's materials, not just its shapes.** Model the stones,
  tiles, staves and planks as separate parts, so the ink and the sky occlusion draw them the
  way the painting does. A single box with a texture reads as a toy.
- **No noise posing as detail.** Small marks that only read as grey dashes at bake size (score
  lines on a loaf, for example) are worse than none. Make the shape say it instead (an oval
  loaf, not a ball).
- **Readable at gameplay zoom first.** Check at zoom 2.8, not only up close. Fewer, bigger
  parts beat many small ones. A prop is sized against the carrier.
- **Silhouette and main colours match the painting it replaces**, so the model and its painting
  read as one building in the comparison lineup.
- **Chunky, not humpy.** Tiles are thick bevelled slabs with a barely arched top, not domes.
  One tile shape runs over the whole roof, verges included. Steps are big blocks that stand
  out from the wall, as in the paintings.
- **Fill the footprint as the painting does.** The paintings run their walls nearly corner to
  corner of the footprint diamond, with the props at its front edges. A model that sits in the
  back half reads small and sunk. Check the lineup: the painted and live diamonds are drawn
  the same size.
- **Keep the work where the light reaches and the camera sees.** The sun is high, so the
  inside of an open shop goes dark a few units in. Looking down 30° under a gable's tie beam,
  the camera sees only the lower few units of a back wall more than about 4 units in. Keep
  open bays shallow (the toolmaker closes the back of its bay with a partition and keeps its
  deep building), or bring the work forward (an arm of its bench and the tool board behind it
  stand 1 to 2.6 units in, on the left), hang what the bay shows low (the tool board tops out at
  4.5), keep it to the left of the back wall (the near side wall hides the right), and light it
  with a `Model.lamp`. Leave floor clear in front and to the right, so the bay stays deep.
- **Place a bay's goods for both cameras.** A point `d` behind the opening shows on the map `d`
  further right and 0.8 `d` higher than from the street. In the armory the right jamb hides the
  right of the bay from the map and the suit outside hides the left from the street, so its helms
  and breastplate step down from the left of the shelf to the bench at the front.
- **Model every side.** The map shows only the +x and +y walls, but the first-person walk
  goes all the way round. Every building has windows on its back walls and a back or side door
  where the work would want one (to the yard, the pens, the woodpile), signs and emblems on
  both faces, and round towers coursed and slit all round. The front walls keep their shapes,
  so the map's baked sprite looks the same; its random jitter (stone and tile offsets) may
  reshuffle when back walls are drawn from the same `Rng`, so compare the map lineups before
  and after with [`tools/shots.sh`](../README.md#testing). Where a part can be added late
  (tower backs, mine seams, wheat ears) give it its
  own `Rng` and the front stays byte for byte. Check every side with `--walk-lineup DIR` (four
  views of each building as the walk draws it).
- **Give buildings depth at street level.** The walk traces sun and sky visibility into
  building vertices once per model or pose. A little reflected light keeps the woodwork
  legible under deep eaves. Both views use `pkg/sunlight` to blend adjacent projections
  from 17 sun directions. A separate contact mask grounds the building at night.
  Ground shadows use the base pose so moving parts leave a stable silhouette. The map
  keeps its baked self-shading and uses the parts pass to tint faces by direction,
  material and age. Walk meshes store direct visibility for all 17 directions per vertex:
  yes or no, or in sevenths on fitted stone and plaster, which use no texture coordinates.
- **Give a window a view inside.** Use `live3d.room` for a recessed shelf and furnishings.
  The walk draws one resident per occupied building at `Geo.station`, facing the opening.
  Override the default position after dressing the walls if the trade has a counter or
  workbench. Check the depth of the sill and the view past the mullion from both sides.
- **Glass is `Mat.Glass`.** It is near black by day and lights up after dusk with the `Interior`
  rooms of a staffed building. The map lights every `Interior` face to one flat amber, so keep the
  glow down with its area: each pane of the mint's leaded window is lit at its heart and plain dark
  glass towards its leads. Leads and frame follow `mint.png`. It has only
  two quarries across, in one ink part with its leads: finer panes broke up into specks at
  zoom 2.8. Tint the stone round a lit window towards the glass (`amber` in `mint.blood`), or the
  light looks stuck on.
- **An open arch reads first as a dark doorway.** Set what it shows well back, over an open floor and
  under a dark crown, in browner colours than the props outside, with a low `Model.lamp`
  (0.75 in the tofu press, whose copper and shelves stand 1.2 to 4.1 behind the wall). Brighter and
  nearer the front, they filled the arch like a display cabinet. The press hides the right of the
  arch from the map, so the copper stands on the left.
- **A sill stands 0.02 over its bed.** Flush with the course below, the two swap ink with the camera
  and a dark band crawls along the sill.
- **The walk draws nature as the bake does, by other means.** Its trees and stone heaps are the
  same models (trees with one solid block per leaf block: `live3d.walk_tree`), and it has no
  depth maps or ink pass, so it fakes them (`pkg/walk/occlusion.blood`, `pkg/walk/scene.blood`). Sky occlusion
  and sun visibility are traced once per model on the CPU. Stone heaps follow the map's
  orientation. Each tree turns independently, so the walk samples the sun around the crown at
  two elevations and blends the nearest directions as the day passes. The ground projection
  uses the same rotation, growth scale and root as the tree. The ink round crags, chips and trunks is a shell pushed out about two pixels and drawn
  with its near side culled. Leaf cubes take the same leaf light as on the map (below). The whole walk takes the map's
  colour grade (`scene.COMPOSITE_FRAG`) per pixel. Check with `--walk-lineup DIR --nature`
  (`trees.png`, `nature.png`, and `fields.png` for the fields and a road flag with the sun
  behind the eye and in front of it).
- **The walk lights what the map never shows from below or behind.** Leaf crowns: their
  undersides are halved and their sides glow green, as if the sun came through thin leaves
  (the map's leaf light alone left sides dark and undersides bright from the eye). Thin
  things (`live3d.WALK_THIN`: grain, the sailcloth, flag cloth) are lit on whichever side the
  eye sees, and where the sun is on their far side it shines through them, deep in their own
  colour, most when the eye looks towards the sun. That light can add up past white, so the shader
  eases all three channels down together and [keeps the hue](concepts/mill-sails/README.md). Give thin
  materials the colour they should have in full sun. In the walk, the green parts of each tree
  filter sunlight, including the dark interior of the oak crown. They pass 25% of direct light.
  The branches and trunk block it. Keep the leaf surfaces opaque and let their fill and ground
  shadows show the difference. At night the cast fades out and a little green fill remains.
- **The mill draws live in both views.** Both cameras draw the kit tower and turn the rotor
  on its bearing at `live3d.HUB`. The two views sample the tower's sky and sun exposure when
  they prepare the mesh. The mill skips the map sprite bake so the sails can turn continuously.
- **Keep doors in view.** A porch post or prop in front of a door hides it from the camera.
  Check the door shows between the posts (the forester's porch sits off-centre of its door
  for this).
- **Foliage follows its painting.** The map's trees (`oak.png`, `pine.png`) are painted as
  clumps of rounded leaf cubes, so the live trees are built from cube clumps too, sized and
  coloured like their painting: yellow-green on top, darker underneath, with a clean
  silhouette.
- **Leaf cubes have their own light** (`bake.LEAF_LIGHT`, shared by the bake and the
  walk): the painted cubes are lit hard and warm from the sun and filled green from the sky
  (and the grass below), not mostly by the sky as walls and roofs are, so their tops go a
  warm yellow, their shaded faces a fresh green and their crevices a dark green, never brown
  or grey. The shader rounds each cube's edges (the normal leans out over them), gives the
  sunny edges a soft warm rim, darkens a side face towards its foot and mottles it. Leaf cubes
  get no ink (the bake skips them and outlines a crown faintly): they part by light and shade.
  Leaf cubes may be turned any way (`live3d.leaf_box`): each face's uv packs where on the
  face a point is with the turn of the face's axes, which `leaf_frame` unpacks. The cubes sit in a random arrangement, never a voxel grid; each
  species has three such crowns, picked per node. The
  buildings' planters hold `sapling`s as `forester.png` paints them: a clear stem, three pairs of
  plump pale leaves and one upright at the tip. The leaves are thick enough to show from their
  edges, and the crown is narrow enough to leave air between neighbours;
  the low `bush` at the foot of rock and walls is a round dome of overlapping leaves, not balls.
- **Say the product with colour.** Buildings that share a shape (the four mines) tell apart by
  colour at gameplay zoom: dark coal-seamed rock and a coal heap, rust-red rock and ore, gold
  crystals, cut granite blocks. The cart and heap by the mouth carry the product too.

## 6. Animation: baked frames

A model may turn one part: `Model.spin = .Some(Spin { vertices, centre, axis, cycle })`, where
`vertices` is the range a kit part returned (e.g. `saw_blade`). The bake renders
`SPIN_FRAMES` (4) poses across one `cycle` of the turn. Sky occlusion and the shadow map come
from the first pose only, and the lit, parts and ink passes are redone per pose, so the
frames match exactly. The game picks the pose with `BakedSprite.frame_index(angle)`.

- Make `cycle` the part's own symmetry (one tooth pitch for a blade, `TAU / teeth`), so four
  frames give a smooth endless turn. Everything in the turning range must repeat over that
  cycle too: the blade's ring and hub use segment counts that divide the tooth pitch, or they
  would jump back at the end of each loop.
- Turn it the way the work goes. The sawmill's teeth come down onto the log's end, and the
  hooked tooth faces lead.
- A model with no spin may still animate: `Model.poses` hold whole alternative geometries
  (same parts, other shapes) and become the frames, picked by `BakedSprite.frame_index(angle)` with a
  cycle of 1. The smelter's fire flickers this way through `live3d.FIRE_FRAMES` (4),
  driven in real time, always on (the furnace never goes
  out). The mint's press strikes the same way (`live3d.PRESS_FRAMES`, 6 poses of the arm and
  screw), but only while the mint works.
- Both cameras use the same phase for the working well and the bakery's flour rack (`Life.phase`
  in `apps/native/life.blood`, `building_phase` in `pkg/walk/scene_draw.blood`).
  The well follows the water batch timer through five bucket heights and turns its crank
  as the rope pays out. The bakery shows one sack per unit of flour in stock, up to four.
  The lineups show the bucket at rest and the rack full. Keep a separate random stream
  for variable props so adding a sack leaves the permanent details in place.
- Record a cropped MP4 clip in the running game to judge it. A still can't show speed or
  strobing.

## 7. Adding a building

1. Write `pkg/live3d/<name>.blood` with a function that returns a `Model` from kit parts. Use emitters for
   smoke and glow.
2. Wire it into `BAKE_ORDER` and `model()` in `pkg/live3d/models.blood` (and `sim.KINDS` / `SPECS` in
   `pkg/sim/economy.blood` for a new building kind). The illustrated style now draws it.
3. Add its mesh to `pkg/live3d/live3d_tests.blood` and run `blood test pkg/live3d`.
4. Review in the lineup: `?lineup` (native: `--lineup`) shows the baked building models beside
   their paintings, with the footprint and a carrier, at zoom 2. Up close, one kind fits the
   window: `&kinds=sawmill&zoom=6`. Use the wheel, up/down arrows, W/S or Page Up/Down to
   scroll. Use the walk lineup to review the mill. Then check the model
   in a settlement at zoom 2.8 (`?demo&seed=7&warmup=12000&zoom=2.8`).
   Go through the checklist in [painting-to-model.md](painting-to-model.md#checking-a-model).

The baked models, each with its painting in `assets/buildings/sprites/illustrated/`: bakery,
forester (half-timbered cottage, porch, saplings in planters), woodcutter (mossy roof, log bay,
chopping block), sawmill (open shed with the turning blade, lean-to, plank stacks), toolmaker
(`metalworks.png`: slate roof, open bay with workbench and tools, anvil, grindstone), storehouse,
quarry (block outcrop with a gantry crane), fisher, wild soybean gatherer (cabin with baskets),
well (stone ring, windlass, tiled hood), farm, soybean farm (shed and planted beds),
tofu press (arched workshop with a copper of soy milk, vats and press), brewery (open arch with casks, a cask rack, hops), donkey breeder
(paddock with live donkeys), the four mines (`mine.blood`: one block hill, timber portal, cart on
rails and headframe, coloured by deposit), iron smelter (arched furnace mouth with a flickering
fire, coal shed, tall stack), armory, mint (a big fly press striking before the portico, a
gold coin sign, an arched leaded window), headquarters and the Works Office (`storehouse.png` reference painting). The shared
windmill model lives in `pkg/live3d/mill.blood`. The gatherer, soybean farm and tofu press
share the forester, farm and brewery paintings respectively as lineup references.

New settlements reserve the centre and all six neighbours for headquarters. Its flag
stands two steps southeast. The castle renders at 1.8× scale, with finer tiles on
the hall and gatehouse. Older saves keep their adjacent flag, original model scale
and walking clearance.

The headquarters (`castle.blood`) is a tall pale ashlar castle in
the manner of the early settlement games, made to look as if it grew over time rather than
being planned. A hall under a steep red gable has battlemented blocks of different heights
crowded round it, and round towers that each differ in radius, height and spire: engaged in
walls, rising from a roof, or corbelled out in mid-air. A small gatehouse faces the viewer
between two short turrets. On the enlarged castle a resident looks out from the open
lower hall window. Its arch is too narrow on the smaller site in older saves.
The tests cover both site sizes.

The [masonry study](concepts/headquarters/one-castle/README.md) shows the street,
tower and map views. A course turns the corner with the wall, alternating the direction
of the end block. Keep a window on a bed joint so it cuts only the rows it crosses.
Round towers use deep wedge-shaped blocks, with half blocks where a slit interrupts
the pattern. Match the jambs to the chord between their ends. Use a narrow recessed
joint around each stone. A dark inner cylinder showing through missing blocks used
to make the towers look like thin plates.

`castle.png` is a reduced bake with transparent padding that places the castle on the same
diamond as the live model. `building_picture` selects it for the headquarters in the comparison
lineup. The illustrated `headquarters.png` is the older concept painting and is no longer selected.

`?lineup&kinds=…` passes its kind filter to `live3d.lineup` (`pkg/live3d/lineup.blood`, wired in
`apps/native/lineup.blood`), baking only those kinds (and pen animals only with the donkey breeder)
so a close-up loads fast. The buildings lineup bakes no nature and the nature lineup (`live3d.nature_lineup`)
bakes only nature.
In a settlement `ModelBank.queue_for_world` (`pkg/bake/catalog.blood`) queues the headquarters first,
as the view opens on it, followed by portals, remaining buildings, ruins, nature and animals, a step
at a time (`Baker.step`: the depth from the sun, three sky directions, one pose or the ground shadow),
as many steps as fit in `BAKE_BUDGET` (`0.02` s = 20 ms a frame in `apps/native/studio.blood`), so no
frame waits for a whole model. The lineups keep `models()` order. Native
`--lineup --screenshot` finishes all the required bakes first and uses a fixed frame clock,
including for `--nature`. For a filtered before/after pair, use the same `--kinds`, `--zoom`
and `--screenshot-frame` on both revisions, then run `tools/blood run pngdiff.main --release -- BASE NEW`.

## 8. Nature: trees, stone heaps and fields (`pkg/live3d/nature.blood`)

The illustrated style also models the map's nature. The paintings `oak.png`, `pine.png`,
`stones.png` and `wheat.png` serve as comparison lineup references. Trees, stone heaps and
crops appear on the map as their sprites become available.

- **Oak**: a short, thick `Trunk` with a strong root flare (five thick roots) and two boughs,
  under a rounded crown of leaf cubes, as `oak.png`'s. `cube_crown` spreads clumps over an egg
  in a golden spiral, turned at random per variant, round a dark heart. Each clump is eight
  smaller cubes, 2×2×2, each a little bigger or smaller than the next and set a little off its
  place, round a darker heart cube that fills the cracks between them, so a clump reads as a
  loose heap of cubes, never a grid. Colour runs from `OAK_UNDER` (dark olive) at the bottom to `OAK_TOP`
  (yellow-green) at the top, and each cube's top face is lighter than its sides. 3 variants,
  24–26 world px wide (the painting is 25).
- **Fir**: laid out by hand from `pine.png`, tier by tier (`FirPlan` and `fir_plan`: each tier's height,
  reach, lobe count and turn, and per-lobe nudges to reach and hang that make the rim uneven
  but always the same way). Each tier is an umbrella of bars running out from the trunk, a
  cube wide, stepping down a cube at a time to the rim. The bars go in lobes of two, so
  grooves fan in to the trunk and the rim is lobed with notches between. A dark heart around
  the trunk fills the space between tiers. On top sits a cross of four cubes round a raised
  one, then a cube. Colours run blue-green (`FIR_UNDER`) to lit green (`FIR_TOP`). The first
  variant is the painting; the second is squatter; the third is taller with a fifth tier.
  The young fir is the painting's top three tiers, small. The tests compare the trees with their
  recorded reference meshes.
- **Young trees**: one young oak and one young fir, at `YOUNG_SIZE` of the grown height. The game
  draws a tree younger than `YOUNG_UNTIL` with them, as tall on screen as its grown variant
  would be at that growth (`tree_model`, from each baked model's projected height
  `BakedSprite.top`), so the tree doesn't jump when it swaps to the grown model.
- **Stone heaps**: 6 shapes × 4 sizes of a grey `Granite` outcrop, modelled on how the early
  Settlers games stand quarry rock in the land, not on `stones.png` (whose block-split boulders
  look like loose stones you could pick up and carry). Each shape is its own kind of outcrop,
  so a field of heaps doesn't repeat: a tor (a tall crag with a fin of rock leaning off its top
  and a slab split off its face), twin crags, a ridge of tilted slabs, a broad dome, a boulder
  split in two, and a crag with an overhanging capstone. A whole heap stands well over a
  settler's head, broader than a hut, on a low bed of rock that fuses its lumps, with two or
  three boulders in front and a patch of bare earth, scree and grass tufts round the foot.
  Each lump (`Lump`) is one ink part, so ink runs only along the crevices between lumps: a
  column of irregular eight-sided rings (per-corner chamfers and bumps) that narrows and leans
  as it rises, joined by triangles so its sides break into uneven facets. Quarrying cuts the
  heap down from the top (`heap_cut`, by `stone_size`): each lump is cut off flat where the masons
  stopped, the cut face pale and fresh, the rock below the cut exactly as it stood, and more chips gather at the foot. The
  game draws every size at the same scale.
- **Fields**: one ploughed `soil` bed (ridges and furrows), drawn flat under roads, and one
  plant model for each of the five `live3d.FIELD_STAGES`. Rows of shoots grow into blades, then
  green stalks at uneven heights under slim green-gold ears. Those stages show the soil. These
  models set `Model.fine`, which inks them lightly, or the outline swallows thin stalks.
- **Wheat** ([grain.blood](../pkg/live3d/grain.blood)): the tall field, the ripe field and the
  farm's own plot share one `ear`: four whorls of plump kernels splayed from a dark heart, and a
  last kernel for the tip. Each whorl stands on the model's axes, so the map looks into a groove
  and sees the chevron of `wheat.png`.
  - **Ripe** (`ripe_stand`): 64 ears at rolling, uneven heights, lower round the rim, over a mass
    of straw that runs out to the edge of the bed, so the field is gold from top to foot with no
    soil showing. The straw is stems side by side, each with a lit flank and a dark gap. Dry
    leaves and a few hanging ears cross the sides at every height. Keep them scattered: a row
    at one height reads as a band. Nothing reaches past `FIELD_HALF`.
  - **Colour** (`GrainPaint`): `Mat.Wheat` is the mean of the sunlit ears in `wheat.png`. Each
    vertex carries its own step: a cream glint on the crest of a kernel, honey flanks, amber where
    kernels meet, and straw a step darker than the ears. Evening light takes green and blue away,
    so a more orange base glows like embers, and without those steps ears and straw merge at night.
  - **Cost**: parts share smooth vertices. A kernel is two flanks of five, whose normals turn
    apart at the crest. With one set of normals the walk shows a dark rim on every kernel seen
    from the side. Four neighbouring ears share an ink ID, or the map cages each ear in lines.
  - **The farm's plot** is the same stand in a bed banked up with earth on all four sides.
    `model` adds it after the grass (`plant_greenery`), so changing the crop never moves the rest
    of the farm.

Shadows: on the map, live nature casts its shadow from its sprite's silhouette (`Frame.shade`,
drawn by `scene.Mesh.push_shadow`), not from the projected mesh. So a tree's shadow has the size
and darkness of its sprite. Nature models set `Model.silhouette_shadow`, so the bake makes no
ground shadow for them.

Choosing a variant: the map and walk hash the node id (`id.wrapping_mul(2654435761) >> 7`), so a
tree or stone heap keeps its appearance in both views.
The 38 nature models follow the buildings and ruins in the bake queue. On the first
uncached nature model, `Baker.resize` adjusts the render targets to fit the smaller model.

Review: `?lineup&nature&zoom=6` (native: `--lineup --nature`) shows each painting beside its models: the trees and young trees, the heaps at
every size, and the field stages on their soil. The controls are the same as for the building lineup.
`blood test pkg/live3d` compares them with their recorded meshes. Keep to the limits the models were
built to: every model is finite, stays above ground and within its node, and is under 20k vertices. Check that
the trees match the paintings' width, that the
young trees match `YOUNG_SIZE` and don't jump in height when they swap to the grown model, and
that a heap only shrinks as it is quarried, keeping the boulders it has left.
