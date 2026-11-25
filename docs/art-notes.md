# Art notes: style, weak spots, next steps

Working notes on the modelled art (`crates/vox`, baked in `crates/game/src/voxart.rs`), written to pick
the work up again later. State as of 2026-11-24 (after commit 8dd0b19, desert and asian themes).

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

There is no display on the dev machine, so the art has only been judged from contact sheets, never in the
running game.

- `--art <style> --voxel-sheet out.png` writes every model of one style.
- `--art fine --theme-sheet out.png [--kinds Mill,Well]` writes the same buildings in every theme.
- `--art fine --game-sheet out.png` writes everything at game size (0.58 screen px per sprite px, HiDPI).
- `--art fine --props-sheet out.png` writes the small things (see below): one sheet per theme
  (`out-<theme>.png`) and all themes at game size (`out-game.png`). `PROPS_ZOOM=4 PROPS_ROWS=3,4` zooms in
  on chosen rows (0 ware icons, 1 flags, fields and mills, 2 decoration, 3 and 4 work poses).
- For close-ups: `FOCUS=out.png [FOCUS_CLOSE=Bakery,Fisher] [FOCUS_THEME=desert] cargo test -p roadfolk focus -- --ignored`.
- To see the art in the game, use `--visible --screenshot` on a machine with a display, or
  `tools/play-remote.sh`. Remote play needs packages that are not installed here; ask before installing.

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
- **Never seen in the running game**, like all modelled art. These were set by eye on sheets and need a
  look in play: where wares sit on heads and at flags (the flag's ware slots were laid out for the smaller
  2D icons, so the larger wares may overlap), how far workers stand from their spot, and how dense the
  decoration is.
- **Archers facing lower right** hold the bow edge-on in front of the body; it reads only facing the other
  way.
- **In the voxel style, workers at work** use fine voxels and look finer than the walking catalog people.
- **The asian banner** hangs almost still; only its edge ripples.
- **Item 7 of the voxel list is not done:** military buildings, ships and border posts need the sim
  first (players, soldiers, water transport, territory). The fixed grid sizes per building also limit new
  kinds.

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
7. **Check the art in the real game once there is a way to see it.** Scale, readability next to roads,
   carriers and terrain, and how the yards sit on the map have never been checked in the running game.
   The same goes for the small things (wares, flags, fields, sails, work poses, decoration).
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
