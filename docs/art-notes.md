# Art notes: style, weak spots, next steps

> **Since 2026-11-29 the game has one style:** the illustrated one, drawn from the live 3D models
> (`crates/game/src/live3d/`, [live3d-style.md](live3d-style.md)) with the illustrations standing in
> while they bake, and pixel settlers and animals (`pixfolk.rs`). The voxel, smooth and fine styles,
> the desert and asian themes and the first painted set were taken out of the game, with their
> contact sheets (`--voxel-sheet`, `--theme-sheet`, `--game-sheet`, `--props-sheet`,
> `--style-sheet`) and the `V`/`T`/`P` keys. The notes on them below are history; the code that drew
> them is `crates/game/src/voxart.rs` in the git history. To see the illustrations now, use the
> lineup: `--lineup [--kinds Mill]` or `--lineup --nature` (`?lineup`, `?lineup&nature`) puts each
> live model beside its illustration.

Working notes on the modelled art (`crates/vox`, baked in `crates/game/src/voxart.rs`), written to pick
the work up again later. State as of 2026-11-24 (after commit 8dd0b19, desert and asian themes), plus a
first look in the running game on 2026-11-25 (see below).

Live 3D buildings for the illustrated style (`crates/game/src/live3d/`) follow their own design
system: see [live3d-style.md](live3d-style.md).
Since 2026-11-26 every building but the headquarters has a live model (the mill's is in
`mill3d.rs`). In the illustrated style the pens' animals are live 3D models too (`live3d/animals.rs`),
baked in four facings with a four-frame walk; the other styles keep the voxel animals. Weak spots
there: the `bush` shrubs still read a little like lime balls up close, and baking all the models
takes about 30 s under a software renderer (SwiftShader). They bake a step at a time (a few
render passes) in about 30 ms a frame while the game runs on, each painting standing in until its
model is done; screenshots and the lineup wait for all.

## Style direction

- **Goal:** the cohesive look of early-90s isometric road-economy games, but our own: not a recreation of
  any specific game, its peoples or its art, and not too pixelated.
- **Rejected:** the plain voxel look (one shade per voxel cube). It read as Minecraft.
- **Chosen:** two styles built from the same shape models (`models.rs`, `desert.rs`, `asian.rs` on the
  `parts.rs` kit):
  - **smooth:** rays marched to the true surfaces. Flat colours with board seams, stone courses, roof rows
    and rock cracks drawn at pixel scale (`look.rs`).
  - **fine:** the same shapes as voxels a third the size (`voxelize(sc, 3)`), baked at the same image size.
    The user liked 3× density best.
  - The hand-built voxel catalog (`catalog.rs`) stays as the third modelled style. The painted FLUX
    sprites remain the fourth. `V` cycles through all four styles and `T` cycles the theme.
- **What keeps it cohesive:** one shared palette (`Mat` ramps in `lib.rs`), one light and shadow model,
  the same outlines and the same scale (2.75 baked px per world px) for buildings, trees and people. Every
  building stands in its own yard of packed earth.
- **Themes:** default (timber, plaster, tiled gables), desert (adobe, flat roofs with parapets, domes,
  vaults, arches, awnings, palms) and asian (post-and-beam, paper lattice, curved roofs with upturned eaves,
  stone plinths, maples, windswept pines). Themes should differ by **shape**, not just colour.
- **Constraints every model and theme must keep:** the grid size per building (fixed by the sim), the yard
  margin and the mill hub position (`catalog::MILL_HUB`). Tests enforce all three.

## How to look at the art

The dev machine has no display, but the browser build runs headless, so the art can be checked in the
running game there (see the last item). Contact sheets remain the quickest way to compare models side by side.

- `--lineup [--kinds Mill,Well] [--zoom 6]` shows each live building model beside its illustration;
  `--lineup --nature` the trees, stone heaps and fields. `--walk-lineup DIR` writes each building from
  four sides as the first-person walk draws it, `--walk-lineup DIR --nature` the trees and stones,
  and `--walk --look-at forest` steps into the walk among trees and stones.
- **In the running game, on the dev machine:** serve the live browser build with
  `python3 -I tools/web-dev.py --host 127.0.0.1 --port 8081` (it rebuilds and reloads on every change), and
  drive it with the `agent-browser` CLI. Its headless Chrome renders WebGL 2 without a display:
  ```
  agent-browser set viewport 1600 1000
  agent-browser open "http://127.0.0.1:8081/?demo&seed=7"
  agent-browser press +                          # 4 times for x16, so buildings finish quickly
  agent-browser mouse move 800 300; agent-browser mouse wheel -300   # zoom in at a point
  agent-browser screenshot shot.png
  agent-browser close
  ```
  Hovering a building shows its state in the bottom left. The T3 Code preview pane cannot open the game
  here (the T3 server runs as root, so Chrome's sandbox does not start). The live models bake for a
  while after the start (the illustrations stand in meanwhile), so wait before judging a screenshot.
- **Recording animations** (smoke, sails, the saw blade, the pens): `agent-browser` records the page to
  video, and ffmpeg cuts out the region to show as a cropped MP4. The dev machine's ffmpeg comes from mise and is not on `PATH` by
  default:
  ```
  export PATH=/root/.local/share/mise/installs/ffmpeg/latest/.mise-bins:$PATH
  agent-browser record start clip.mp4            # after zooming in; real time, so keep x1 speed
  agent-browser wait 8000
  agent-browser record stop
  # A region (w:h:x:y) as MP4, the default: full colour and frame rate, about a quarter of a GIF's size
  ffmpeg -i clip.mp4 -vf crop=820:600:490:170 -c:v libx264 -crf 20 -pix_fmt yuv420p -movflags +faststart village.mp4
  # Only when a GIF is wanted (to paste somewhere that won't play video): enlarged with hard pixel
  # edges, 15 fps, its own palette
  ffmpeg -i clip.mp4 -filter_complex "[0:v]fps=15,crop=340:150:585:300,scale=iw*2:ih*2:flags=neighbor,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=none:diff_mode=rectangle" -loop 0 pens.gif
  ```
  T3 Code plays MP4 inline in the chat (Markdown image syntax, absolute path). The demo has no pig farm or donkey
  breeder: add them to `build_demo_economy` while recording and take them out after. A few seconds
  rarely include a breeding cycle ending, so a foal or an animal walking to the flag needs a longer take.
- On a machine with a display: `--visible --screenshot`, or `tools/play-remote.sh`. Remote play needs
  packages that are not installed here; ask before installing.

## First look in the running game (2026-11-25)

A short session in the browser build: the demo (`?demo&art=fine&seed=7`) at x16, the default theme, fine
and painted styles, at two zoom levels. Voxel and smooth were only passed through; desert and asian were not
looked at.

- **Fine reads well at game size.** The HQ, farm, sawmill, well, mill with its baked sails, smelter, mines
  and the trade houses are easy to tell apart next to roads, flags and carriers. The yards sit well on
  the grass.
- **Scale between styles:** at the same zoom, most painted buildings are within about 10% of the modelled
  ones. The exceptions are the **painted mill**, whose drawn 2D sails make it more than twice as tall as
  the modelled mill, and the **painted well**, about 1.6 times as wide as the modelled one. Next to the
  others the modelled well looks small.
- **The demo bakery is often idle** ("Paused: enough in store"): bread stays above the stock target. Work
  animations such as chimney smoke will be rare in the demo unless the target is lowered there.
- **Not checked yet:** wares on heads and at flags, workers at work, decoration density, and close-ups
  of any of these.

## Weak spots

### Themes (largest)
1. **Desert houses look alike.** The woodcutter, forester, fisher, hunter, pig farm and slaughterhouse are
   all the same adobe cube with a flat or shaded roof, and blur together at game size.
2. **Asian square buildings share one roof.** The bakery, toolmaker, mint and the farm family all get the
   same pyramid roof (curved, or thatch on the farm family).
3. **The desert armory** is mostly the default armory recoloured, plus merlons.
4. **The voxel style of the desert and asian themes is coarse.** It is generated from the shapes at full
   voxel size, so curved roofs come out stepped and domes lumpy. The default theme keeps its hand-built
   catalog.
5. **Asian headquarters:** the lower hall roof hides the platform and the hall's lower windows.
6. **Asian storehouse:** the door hoods sit under the eaves and don't show.
7. **Trees:** palm crowns are small and thin at game size, and the maple reads as an orange blob, not a
   canopy.
8. **Mines and the iron smelter** change only materials and the shed roof. The rock mass is the same in
   every theme.
9. **Not themed at all:** carriers look the same in every theme, and the painted art has no themes.

### Styles (smaller)
- **Fine style, curved surfaces:** domes and slopes show a faint brick-like grid, because each tiny step
  has a light top next to a darker side. Ambient occlusion is already weakened for scale > 1 in `bake.rs`.
  A real fix would shade fine voxels with the smooth surface normal (a baker change).
- **Grain rows** look like rounded blocks.
- **Mill sails:** fixed for the modelled styles. They are baked now (see below) and show on the props
  sheet. The painted mill still gets the drawn 2D sails.
- **Shirts** look white on sheets because they are tinted per trade in the game. This is expected.

## Small things (props), added 2026-11-24

Everything on the map besides buildings, trees, stones and animals is modelled too now (`vox::props`,
`nature::decor`, `models::worker`), in all three themes and all modelled styles. The painted style keeps
the old 2D drawing for all of it.

- **Wares** (`props::ware`, in `Ware::ALL` order; a test checks the order): modelled 3× finer than
  buildings, in a 2 × 2 unit box. Each is baked twice: at the game's density (drawn 1.35× larger than true to
  scale, so it reads next to people) at flags, on heads and donkeys and in the construction checklist; and
  at full detail for the HUD. Themes differ in shape: water in a bucket, a clay jar or a bamboo-hooped bucket;
  bread as loaves, flatbreads or a steamer of buns; beer in a barrel, an amphora or a glazed jar; coins
  stacked or strung; straight, curved or slightly curved swords; round, studded leather or tall lacquered
  shields.
- **Flags** (`props::flag`): four waving frames, the cloth in `Mat::Dye` drawn in the owner's colour like
  shirts. There is only one player yet, so the colour is the old blue (`FLAG_BLUE`). Default: a rectangular
  flag; desert: a pennant with a copper finial; asian: a vertical banner on a crossbar.
- **Grain fields** (`props::field`): five growth stages, chosen from the field's age. The soil is a ground
  layer under roads like yards. Desert fields have an earth bank and an irrigation channel; asian fields
  are rice paddies.
- **Mill sails** (`props::sails`): 12 frames covering one blade's turn (4 blades, 6 in the desert), laid
  over the mill on the same node and picked from the sail angle the game already eases. Default: lattice
  sails; desert: cloth fans tied tip to tip; asian: mats with bamboo battens. The mill's icon shows them
  through `Sprite::with_overlay`.
- **Workers at work** (`models::worker`, 7 poses × 3 frames × 4 facings, with the shirt as the tinted
  layer): chop, pick, dig, fish, reap, sow and shoot. They stand beside their tree, stone, field or animal
  facing it (left or right by a hash), and fishers stand at the water's edge facing it.
- **Decoration** (`nature::decor`; bush, flowers, reeds, outcrop; 3 of each): looks only, the sim knows
  nothing of it. It is placed per node by a hash: reeds on about half the grass nodes next to water, set
  toward the water; a bush or flowers on about 16% of grass; an outcrop on about a third of mountain nodes.
  It never sits on roads, objects, or next to buildings and flags, and it disappears when a tree or field
  takes the node.
- **Thin things in the voxel style** (flag cloth, sails, workers' tools) vanish at whole-voxel size. The
  voxel style builds them, and wares, from fine voxels.
- Baking the extra models makes a style's start-up bake about 60% longer (0.25 → 0.41 s for smooth on 12
  cores). The browser build bakes on one thread, so this is noticeable there.

### Weak spots of the small things
- **Not yet checked in the running game.** The first look (above) was too far out to judge them.
  They were set by eye on sheets and need a close look in play: where wares sit on heads and at flags
  (the flag's ware slots were laid out for the smaller 2D icons, so the larger wares may overlap), how
  far workers stand from their spot, and how dense the decoration is.
- **Archers facing lower right** hold the bow edge-on in front of the body; it reads only facing the other
  way.
- **In the voxel style, workers at work** use fine voxels and look finer than the walking catalog people.
- **The asian banner** hangs almost still; only its edge ripples.
- **Item 7 of the voxel list is not done:** military buildings, ships and border posts need the sim
  first (players, soldiers, water transport, territory). The fixed grid sizes per building also limit new
  kinds.

## Working buildings and roads, added 2026-11-25

Both were checked in the running game (browser build), in all three themes, fine and painted.

### Building animations (`crates/game/src/fx.rs`)
- **What moves:** chimney and flue smoke (bakery, woodcutter, headquarters), dark soot, sparks and a glow
  over the iron smelter's furnace with a glow in its mouth, steam over the brewing kettle with a glow under
  it, sparks at the toolmaker's grindstone and anvil (in hammer-like bursts), and sawdust where the log
  meets the sawmill's blade (in strokes). The mill's sails were already animated.
- **Sawmill blade:** spins while the sawyer works and coasts to a stop after (about 0.6 turns a
  second, in real time like the particles: at x16 its few frames would strobe). The blade has four dark
  slots, because 16 even teeth alone barely show a turn. The bench and log stand in front of the blade,
  so it can't be laid over the sawmill like the mill's sails. Instead `models::sawmill_frame` and
  `catalog::sawmill_frame` give the whole sawmill at 8 steps of a quarter turn (it looks the same every
  quarter turn), baked with the other art (`ModelArt::saw`). It shows in every modelled style. The
  painted sawmill stays still, since a painted blade can't be turned. A test checks that the frames
  differ and loop without a jump. In the voxel style the whole-voxel blade is chunky, but the turn
  still reads.
- **Where it comes from:** the shape models mark it with `Scene::emit`, and `Scene::chimney` marks its own
  mouth, so every chimney and flue smokes in every theme. The game projects the points onto the baked
  sprite. The voxel catalog uses the shape model's points; its layout matches closely enough. The painted
  sprites have points set by eye in `art.rs`. A test checks that each point sits on its chimney, fire or
  blade in every theme.
- **When:** while the sim's `work_timer` runs, eased in about a second and out a little slower, so the
  last puffs drift away. The headquarters' hearth is always lit. Only for looks: nothing is saved.
- **How it looks:** puffs lit from the upper left like the sprites (a body and a lighter cap), snapped
  to whole screen pixels, leaning with one light breeze. Particles run in real time, not game time, so x16
  doesn't turn smoke into jets. They stop while paused.
- **Live pens** (`crates/game/src/herds.rs`): the pig farm's pigs and the donkey breeder's donkeys walk
  about instead of being baked in, and follow production:
  - a breeding pair while the building is staffed, one in each pen;
  - a young one (piglet, foal) while a cycle runs, small for its first 60%, then grown;
  - one grown animal per finished one waiting at the building (`Building::output`). The sim hands each
    finished animal to the flag at once unless the flag is full, so this count only shows a jam;
  - when one goes to the flag, a grown animal walks along the pen, out through a gap in the fence
    that faces the flag (new in both models), and vanishes at the flag. At most three walk at once.

  The shape models mark the pens (`Scene::pen`: open ground and the gate), and the game maps model
  ground onto the sprite (`Sprite::ground_point`). Animals pace along a pen's long side, rest, and
  sometimes turn round. Pens are only 4–5 units across, so they never stand across one. The buildings
  are baked with empty pens (`models::pig_farm_pens`, `donkey_breeder_pens`); the menu icons still show
  the full models. The painted style keeps its painted animals. Checked in the browser (fine): two pigs,
  three donkeys, clear of trough and hay. Tests cover the foal growing, the walk out to the flag and
  animals staying in their pens; the walk out wasn't caught on screen, because the demo farms soon sit
  "Paused: enough in store".
- **Left out on purpose:** the armory and mint (no fire or flue in their models), mines (nothing
  shows their work yet), the quarry and the farm trades (their workers already show the work), and
  the well.
- **Weak spots:**
  - In the demo most trades soon sit at their stock target ("Paused: enough in store"), so effects are
    rare there after the first minutes.
  - Puffs are smooth circles: softer than the pixel-scale detail on the buildings.
  - Particles cast no shadow, and the glow is plain alpha blending, not additive light.
  - The desert and asian headquarters have no flue, so they never smoke.

### Roads (`crates/game/src/roads.rs`)
- **Before:** three flat strokes (a near-black verge, beige dirt, a pale centre line), sharp corners at
  every node. They read like vector lines next to the buildings.
- **Now:**
  - Packed earth drawn in layers across all roads, so junctions merge: worn grass at the verge, a
    darker edge, dirt whose width gives a little, broken wheel ruts with a lighter strip between, damp and
    dry patches, pebbles, and grass tufts along the edges.
  - Corners are rounded (two passes of corner cutting), so the road still passes close to the nodes
    carriers walk through.
  - Each flag stands on a trodden patch. Footpaths to buildings are narrow and rutless.
  - **Busy roads** (with a donkey) are wider grey gravel with many stones, a visible upgrade.
  - Each theme has its own earth: pale sand for desert, darker grey-brown for asian.
- **Weak spots:**
  - Busy roads were only seen by forcing every road busy, because the demo never gets a donkey.
  - The rounded corners cut the inside of sharp turns by about a world pixel or two, so a carrier at a
    corner node stands slightly off the road's centre.
  - Roads are drawn per frame (tens of thousands of triangles on a big network). Fine so far; cache the
    strips per road if large maps get slow.

## Pixel settlers (`crates/game/src/pixfolk.rs`), added 2026-11-26

An optional early-90s-style look for the people and animals: small, chunky figures with an ink outline
and a few flat shades, drawn over the illustrated or live buildings. Switch it on with
`?settlers=pixel` (`--settlers pixel` natively) or the `P` key. The default stays the current look.

- **How it is made**: the folk are rendered from shape models, but from models drawn for this
  size, not the modelled styles' ones scaled down. Scaling down averaged a settler into a blob:
  the cap merged into the hair, the arms into the body, and the legs into one stump.
  - The settler (`pixfolk::figure`) is designed for about 23 texels, measured against Settlers 1
    (1993) figures as a yardstick, not copied. It has a head and red cap a third of its height, a
    short body with a dark belt between the shirt and the breeches, and thick limbs that swing
    clear of the body. It also has big hands and boots, and dots for eyes. In walking, the feet are
    planted wide, then the foot swinging forward is lifted as it passes the other. Standing (a
    carrier waiting at a flag) has its own frame, feet together and both soles down.
  - Workers keep `models::worker`'s tools and grips on that body.
  - Deer have bigger heads and ears. A grazing deer turns its head out to the camera's side, so
    one seen from behind still reads as a deer (`towards_camera` picks the side per facing; a
    test checks all four).
  - Rendering is at 1.4 texels per world unit, 4×4 rays per texel. A texel takes the nearest
    material that covers 5 of its 16 rays, so a hand in front of the body survives. Thin
    materials (tool hafts and heads, a bow and its string, a fishing line: `pixfolk::thin`) need
    only 3, so they stay an unbroken line one texel wide, even in front of a body that the other
    13 rays hit. Otherwise a texel takes the majority material.
  - The light falls into three shades per material from the `live3d::Mat` palette (Skin, Hair and
    Breeches were added, sampled from the painted carrier).
  - A part behind a nearer one gets a dark inner line (an arm over the body, the cap over the
    hair), and an ink outline goes around the figure.
- **Crisp pixels**: `Sprite::pixel` places these sprites at whole device pixels and scales them to a
  whole number of device pixels per texel (they fall back to true scale with mipmaps below 1). At
  zoom 2.8 one texel is 2 screen pixels. The texel size comes from the zoom and the density alone
  (`art::pixel_texel`), never from a texture's width, so a carrier and its load always share it.
  A load on a head or a donkey's back is lifted by the zoom the folk are really drawn at
  (`pixfolk::zoom`), so it stays on the cap when the zoom changes, and casts its shadow from the
  carrier's ground. In the browser the canvas is sized in CSS pixels (miniquad's `high_dpi` is
  off), so on a fractional device-pixel ratio (1.25, 1.5) the browser's stretch makes some
  texels a device pixel wider than others; whole ratios (1, 2) stay even.
- **Tint**: the shirt texels form the trade-colour tint layer as before. Carriers wear the painted
  carriers' blue (`CARRIER_SHIRT`), against the red cap.
- **Wares**: carried wares are drawn twice their true size, on the cap. A carrying settler raises one
  hand to the load.
- **Weak spots**:
  - All settlers wear the same red cap. Trades are told apart only by the shirt and the tool.
  - The figures are as large as the painted carriers, so larger against the buildings than the
    period's figures were.
  - Wares lying at flags follow the active art style (a modelled log in a modelled style, a
    painted one in the illustrated style); only carried wares are pixel art.
  - The roughly 260 images take about 3 s to render on wasm's one thread. They render a few a
    frame (`pixfolk::PixelBake`, about 12 ms a frame), so the game runs on and the style's own folk
    stand in until they are done.

## What we can or should do

Suggested order:

1. **Tell buildings apart within a theme** (weak spots 1–3 together):
   - Desert: courtyards, a second storey, whitewash mixed with adobe, vaults or awnings on some trades,
     trade props out front.
   - Asian: vary the roofs (gable, hip-and-gable, two-tier), add verandas and the trade props.
   - Give the desert armory its own model.
2. **Trees** (weak spot 7): fuller palm crowns that stay readable at game size, and a maple with a layered
   canopy and some visible branches.
3. **Small fixes:** the Asian headquarters platform and the storehouse door hoods (5, 6).
4. **Theme the rock and mines** (8): e.g. sandstone mesas for desert, mossy rounded boulders for asian.
5. **Carriers per theme** (9): clothing and hats per theme, while keeping the shirt as the tinted layer.
6. **Decide the voxel style's future** (4):
   - (a) Leave it coarse. Cheapest.
   - (b) Hand-build catalog models for both new themes, about 48 models.
   - (c) Drop the hand-built catalog and generate every voxel model from the shapes, so there is only one
     source per building and theme.

   Recommended: (a) for now, since the work has focused on smooth and fine. Revisit (c) if the voxel style
   should stay a first-class option.
7. **Check the art in the real game** (now possible on the dev machine, see "How to look at the art").
   A first look (2026-11-25) found fine readable at game size and the yards sitting well. Still to do:
   the desert and asian themes, the smooth and voxel styles, and close-ups of the small things (wares,
   flags, fields, work poses, decoration). Bring the painted mill and well in line with the others' scale,
   or the modelled well up.
8. **Pick a favourite** between smooth and fine (or keep both) once they have been seen in the game.
   That would let us drop work on the other styles.

## Decisions

- **One theme per player** (decided 2026-11-24). Each player builds in their own tradition, so one map
  will show several themes at once. What that needs:
  - **Sim:** players, and an owner on every building, flag and carrier. The sim has none yet, so this
    comes with opponents (AI or multiplayer). The theme becomes part of the player's setup, it is
    deterministic, and in lockstep multiplayer it is sent with the game setup, not per frame.
  - **Game:** draw each building with its owner's theme. Art is already keyed by (theme, kind), so the
    lookup takes the owner's theme instead of the global one. Bake every theme in play when the game
    starts, not lazily on first use. Baking takes about 0.2 s per style and theme, but texture memory
    grows with the number of themes.
  - **`T` key:** today it switches the theme for the whole map. Keep it only as a debug or preview key,
    or replace it with a theme choice in the new-game setup.
  - **Carriers per theme** (weak spot 9) matters more now: carriers from different players will meet on
    the map. Player colour (e.g. a banner or sash) has to read clearly next to the theme.
  - **Nature follows the map, planted trees follow the player** (decided 2026-11-24): trees, rocks and
    terrain that come with the map use the map's style or climate. Trees a forester plants use that
    player's theme. So a tree needs a style of its own, set when it is created: the map's style when the
    map is generated, the owner's theme when it is planted. A sapling keeps that style as it grows and
    after its forester is gone. The map needs a style setting too, picked independently of the players.

- **Painted style: left as it is for now** (decided 2026-11-24). It keeps only the default theme, with no
  painted desert or asian sets yet. The options for later:
  - (A) Generate painted sets per theme with FLUX. This costs a lot, and the sets may not match.
  - (B) Let the modelled art replace the painted art.
  - (C) A hybrid: use renders of our shape models as FLUX's per-building reference, so the shapes match
    across themes. This is experimental; try it on 3–4 buildings first.
  - Revisit once smooth and fine have been seen in the running game. Until then, a player with a desert or
    asian theme has no painted art.
