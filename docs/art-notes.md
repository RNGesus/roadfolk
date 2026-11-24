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
- **Mill sails** are only drawn by the game, so the sheets show the mills without them.
- **Shirts** look white on sheets because they are tinted per trade in the game. This is expected.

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
