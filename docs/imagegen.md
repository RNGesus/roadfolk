# Concept images for modelling

Concept images in this repo are generated, then modelled in `crates/game/src/live3d/` (see
[painting-to-model.md](painting-to-model.md)). A single angled painting fixes identity, colour and mood, but not
proportions, depth, layout or scale. The first ruin models drifted badly because of that (see [ruins.md](ruins.md)).
This page sets what every generated image set must contain so that a modeller can build from it.
After the first set, later targets are paintovers of the game itself; see [art-review.md](art-review.md).

## Before generating

- **Check the usage limit.** Pipe `initialize`, `initialized` and `account/rateLimits/read` JSON-RPC messages into
  `codex app-server`. Generate in priority order and save each image as soon as it exists, so a cut-off leaves
  usable results.
- **Read the brief** for the subject (e.g. [ruins.md](ruins.md)) and the house style: [live3d-style.md](live3d-style.md),
  [art-notes.md](art-notes.md), the paintings in `assets/buildings/sprites/illustrated/`.
- **Write the part list into the prompt:** every part, its count, and where it stands. The generator drops or adds
  parts between images (the first stone-ring back view had the wrong number of stones) unless the count is spelled
  out.

## Style, every image

- **Camera:** the game's camera looks along (1, 1) in plan, 30° down, so only two walls show.
- **Light:** high sun from the viewer's left (`SUN` in `crates/game/src/live3d/mod.rs`), warm, with soft shadows.
- **Look:** chunky bevelled masses. Stones are heavy, fused, immovable outcrops, never loose blocks. Vegetation is
  rounded clumps of bevelled leaf cubes. Detail must survive at gameplay size: no thin ivy strands, pebble scatter or
  hairline cracks as main features.
- **Background:** transparent (clean alpha), with a ground patch that is exactly the footprint and nothing beyond it.
  The alpha outline is used to compare silhouettes with the model.
- **Originality:** evoke early-90s road-economy games, but never recreate a specific game's art.

## What a set contains

Files go in `docs/concepts/<set>/` and are named `<subject>-<view>.png`. These views are required:

| View | File | What it is | Why the modeller needs it |
|---|---|---|---|
| Front | `-front.png` | The approved painting at the game camera. | Identity target; the front always wins. |
| Back | `-back.png` | The same subject turned 180°, same camera height. | The sides only seen in first person. |
| Turnaround | `-turnaround.png` | **One image** showing front, right side, back and left side at the game camera's height, side by side, same scale. | Views generated separately drift apart; one generation keeps them consistent. |
| Plan and elevations | `-plan.png` | **One image**: a top-down plan, a straight front elevation and a straight side elevation, flat and orthographic, on a plain grid, with a settler figure and a small house drawn to scale beside them. | Proportions, depth, layout and height. The single painting can't show these. |
| Without effects | `-noeffects.png` | The front without glow, mist or haze. | Effects hide edges: the crimson haze hid the stone-ring capstones' shape. |
| Distance | `-distance.png` | A first-person view from a few regions away, above the trees. | Checks that the silhouette and accent read from far. |

**Image generators are weak at true orthographic views and exact scale.** Treat `-plan.png` as a guide, not a measurement.
The modeller still writes a modelling sheet: footprint, height against a house and a tree, the parts list with sizes,
sampled colours (see [ruins.md](ruins.md)).

## Floating parts and effects

- Show every floating part with a clear gap of sky under it, and the same gap in every view.
- Put the effect (glow, mist, haze) only where the brief says, in the brief's accent colour, and keep it restrained.
  The geometry must read without it, which `-noeffects.png` proves.

## After generating

- **Check every image against the front:** part count, proportions, which side the water or the door is on, the gap
  under floating parts. Regenerate an image that contradicts the front, or record the drift in the brief ("the front
  wins: …").
- **Keep prompts:** append each prompt to `docs/concepts/<set>/prompts.md` with the file it produced, so a view can be
  regenerated consistently.
- **Keep the repo clean:** drafts and rejected variants stay out of the repo, and so do web reference images
  (licensing). The brief only links them.
- **Never overwrite approved `-front.png` paintings.**
