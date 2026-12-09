# Settler fidelity: findings and plan

Status: findings only, no code changed. This is the brief for the first implementation
session on pixel settler fidelity (faces and clothes), to run on Antigravity with reviews
from Pi `openai-codex/gpt-6.2-sol` (`thinking: xhigh`).

![Walking and standing settlers today, 8× nearest-neighbour](concepts/settlers-before.png)

*The sheet the crop came from: `PIXEL_SHEET=/tmp/pixel_sheet.png PIXEL_ZOOM=8 cargo test --locked -p roadfolk pixel_sheet -- --ignored --nocapture`.*

## What is wrong today

The settlers are baked in `crates/game/src/pixfolk.rs` by ray-marching a small SDF figure
(`figure()`) at [`DENSITY`] texels per world pixel. Three things make them read as faceless
and plain. All numbers below were checked against the code at commit `a8d683b`.

1. **Not enough texels for a face.** A walking figure stands about 22–23 texels tall
   (`DENSITY = 1.4`, `FOLK = 1.12`). The head is an ellipsoid 1.3 units wide on a 4 × 4
   footprint, which leaves roughly 5 × 4 texels of skin. Two eyes, a nose and a mouth cannot
   be drawn in that area; the whole head is about the size of one letter in this sentence.
2. **One eye is lost in the outline.** The eyes are two small `Mat::Dark` ellipsoids on the
   skin sphere (`figure()`). In the two oblique facings the far eye sits on the silhouette
   and merges with the one-texel `INK` outline. What remains is a single dark dot low on a
   flat peach shape. `render()` also gives `Mat::Skin` no self-shadow (`lit = 1.0`) and
   skips the inner edge line under hair or cap next to skin (the `face` exception), so the
   face has no brow shadow, cheek or chin shading at all. The red cap (`Mat::Banner`) covers
   the upper half of the head and its peak points away from the camera in most facings.
3. **Every settler wears the same five-piece outfit.** `figure()` draws one rounded box for
   the shirt, one dark strip for the belt, two trouser rods with boot ellipsoids, two arm
   rods and the same cap. The only per-trade difference is the shirt tint from
   `worker_shirt()` in `crates/game/src/main.rs` (five trades, a default blue for the rest).
   There is no collar, vest, apron, sleeve, cloak, hair or headgear variation, and carriers
   and workers share the body.
4. **The same top-down sprite is shown at eye level.** `crates/game/src/walk/scene.rs`
   billboards the map sprite in the first-person walk (`FOLK_SCALE`). The map is rendered
   from an elevated isometric angle, so the head is tilted away from the camera and the face
   is even less visible when the player walks past a settler.

### The constraint that shapes every fix: texel snapping

[`crate::art::pixel_texel`] rounds the on-screen size of a texel to a whole number of device
pixels, nearest to `zoom / DENSITY`. On-screen height is therefore *texels × round(zoom /
DENSITY)*, and the two factors pull against each other:

| `DENSITY` | Texels tall | Texel size at zoom 2.8 | Height on screen |
| --- | --- | --- | --- |
| 1.4 (today) | ~23 | 2 px | ~46 px |
| 1.95 | ~32 | 1 px (1.44 rounds down) | ~32 px, smaller than today |
| 1.95 | ~32 | 2 px only from zoom 3.9 | ~64 px |

So raising `DENSITY` alone makes settlers *smaller* on screen. A taller texel budget needs
one of these decisions, which is why density is a lead decision and not a patch:

- **Bigger on screen:** about 32 texels at 2 px each (about 64 px tall at zoom 2.8). Check
  the settlers against doors (`live3d/ruins.rs` notes a settler is about 4.5 tall and walks
  through them) and against buildings and animals.
- **Smaller texels:** 1 device pixel per texel, about 32 px tall at zoom 2.8, with the
  default zoom raised if that reads too small. Fine detail is then limited by the display,
  not by the sprite.
- **People only:** a separate density for people, keeping animals and wares at 1.4. The
  shared texel size (`pixel_texel` is worked out "from the density") would then differ
  between sprites on one screen, so this needs care.

Measure before choosing: bake at each setting and compare the same crop at 1×, 2× and 4×
against a building and a door.

## What recent HD-2D and pixel-2.5D games do

References to study: *Octopath Traveler*, *Triangle Strategy*, *Dragon Quest III HD-2D*,
*Star Ocean: The Second Story R*, *Songs of Conquest*, *Eastward*, *Sea of Stars*, and the
3D-to-pixels pipelines behind *Dead Cells* (t3ssel8r's "Pixelization" shader). The points
below are the working notes from the first analysis. The pixel sizes are approximations
from memory and have not been measured from screenshots; measure a few before treating them
as targets.

1. **Spend 32–42 pixels on a person.** Sprites of 16–24 pixels cannot hold a face and
   layered clothing. Around 32–38 pixels tall the head gets 9–11 pixels, which is where a
   face stops being a smudge and a torso can hold a collar, a vest, a belt and cuffs.
2. **Draw the face as a 2D graphic, not as lit geometry.**
   - Eyes one pixel wide and two tall, or two clean dots, with a darker pixel row for the
     brow or hairline directly above them. That contrast is what makes a small face read.
   - No mouth or nose unless there is room. Use hair, beard, scarf or hat for expression,
     and a warm cheek or nose pixel against a cooler shadow under the brow.
   - Turn the face a little more towards the camera than the torso in oblique views. A
     sphere seen from an isometric three-quarter angle puts the far eye on the silhouette.
   - *Dead Cells* renders the face from a high-resolution 3D head and lets the
     pixelisation keep it, instead of modelling it at sprite resolution.
3. **Build clothes from two or three contrasting zones, each with its own silhouette.**
   - An outer layer over the shirt: an open vest or jerkin, an apron, a hood or coif, a
     shawl, a short cloak, rolled sleeves showing forearms, or a pale collar and cuffs.
   - One asymmetric detail: a satchel strap, a quiver, a shoulder pad, a tucked tool or a
     scarf tail. It makes the outfit feel alive and shows which way the figure faces.
   - Most of the recognition comes from headgear and hair: straw hat, hood, knit or fur
     cap, bare head with a beard, bandana, baker's white cap. *The Settlers II* works the
     same way.
4. **Shade with hue-shifted ramps and selective outlines.** Three or four steps, with
     warmer highlights and cooler, more saturated shadows. Internal seams (an arm over the
     body, a fold) use a dark shade of the garment itself; near-black ink is kept for the
     outer silhouette, often softened to dark brown or indigo so it does not swallow thin
     features such as the far eye. A one-pixel rim light on the sun-facing shoulder, hat
     crown or hair helps the figure sit in a lit 3D scene.

## Recommended approach

Stay with the procedural `pixfolk.rs` baker. It already produces every walk frame, all four
facings, the carrying pose and the seven work poses with their tools from one body, which
hand-drawn sheets would have to repeat for each outfit. Hand-authored sheets remain the
alternative if the baked results are not good enough after the steps below.

### Step 1: Resolution and size (lead decision)

- Choose the texel budget and the on-screen size from the table above, after measuring.
- A higher `DENSITY` costs ray-march pixels: the count scales with the square, so 1.95 is
  about twice today's work. The walk and stand bakes take under a second natively today;
  the work poses bake a few images per frame (`PixelBake::advance`) and the WASM build runs
  the same bake, so time both before and after.
- Keep the snap rule: texels stay whole device pixels.

### Step 2: A face that reads in every facing and frame

- Make the head slightly wider than deep (flatten the front), and move the eyes in from the
  silhouette so both land on skin in the two front-facing views.
- Draw the face with a small 2D pass in texel space, anchored on the projected head centre
  and chosen by facing, rather than relying on geometry: a brow or hairline row, two eyes
  one texel wide and two tall, and an optional beard or cheek pixel. This is the more
  reliable route at this size and keeps the face stable across animation frames.
- Alternatively give face features priority in `render()` (the way `FRONT_RAYS` keeps a
  hand in front of the body) so they win their texels. Try the simpler one first and
  compare crops.
- Reshape or shrink the default cap so it leaves the brow and eyes clear.

### Step 3: A wardrobe built from the same SDF pieces

- Give the base tunic structure: a pale collar, a hem below the belt, rolled sleeves with
  skin or cuffs showing, and a belt buckle.
- Add an outfit per trade from cheap primitives (`s.rod`, `s.ellipsoid`,
  `s.rounded`), for example:

  | Trade | Headgear | Over the shirt |
  | --- | --- | --- |
  | Carrier | cloth cap, or bare head with varied hair | open vest or a cross-body strap |
  | Farm | straw hat with a wide brim | dark vest, rolled sleeves |
  | Woodcutter | knit or fur cap, or a beard | sleeveless leather jerkin |
  | Hunter | hood | quiver strap |
  | Fisher | broad hat | waist apron |
  | Forester | green hood or cap | short cloak |
  | Others | apron, helmet or bandana by trade | linen or leather apron |

- Vary settlers within a trade: two or three hair, cap and skin variants chosen per
  settler, so a group is not a row of clones.
- The shirt is already a separate tint layer. A second tintable layer (vest, apron or hat)
  would let one bake serve more variation; check the cost in bake time and texture memory
  first.

### Step 4: Shading and outlines in `render()`

- Replace the flat brightness bands (`BANDS`) with hue-shifted steps: warmer in the light,
  cooler and more saturated in the shade. The palette comes from `live3d::Mat`, so keep the
  folk sitting with the buildings.
- Add a one-texel rim light on sun-facing top edges (the `SUN` direction is upper left).
- Use a dark shade of the neighbouring material for inner lines, and keep `INK` for the
  outer silhouette. Soften the outline where it meets skin so it does not take the far eye.

### Step 5: Eye-level view for the walk (optional, after 1–4)

- Render the figures a second time from a lower camera pitch for the first-person walk, or
  tilt the map bake less. The sprite is the same body, so this is a projection change in
  `render()` (`dn`, the view direction) plus a second bake. Decide after seeing Step 2 at
  eye level.

## Checks

- `cargo test -q --locked --workspace`
- Sprite sheet: `PIXEL_SHEET=/tmp/pixel_sheet.png PIXEL_ZOOM=8 cargo test --locked -p roadfolk pixel_sheet -- --ignored --nocapture`, then crop the first rows (walking and standing settlers) and compare with `concepts/settlers-before.png` at the same magnification.
- Overhead: `cargo run -p roadfolk -- --demo --warmup 12000 --screenshot /tmp/demo.png --zoom 2.8`, and at zoom 2.
- Eye level: `cargo run -p roadfolk -- --walk --demo --seed 7 --warmup 12000 --screenshot /tmp/walk.png` with a settler close by; see the [README](../README.md#testing) for `--look-at`.
- Bake time before and after, native and WASM (`tools/web-dev.py`).
- Screenshot comparisons of the same seed before and after, at 1× and magnified.

## Brief for the implementation session

- **Provider:** Antigravity, in its next usage window, in a fresh worktree with this
  document. Work through Steps 1–4 in order; Step 5 only if the window allows.
- **Decisions stay with the lead:** the texel budget and on-screen size (Step 1), anything
  that changes bake time on WASM, and anything touching save compatibility or determinism.
  Follow the routing table in [AGENTS.md](../AGENTS.md).
- **Reviews:** after each step, send a `delegate_task` review to Pi
  `openai-codex/gpt-6.2-sol` with `thinking: xhigh` (provider `pi`), with the diff, the
  before and after crops and the check results. Ask specifically: does the face read at 1×
  in all four facings, do the trades read by silhouette alone, and does anything exceed
  the step's scope? Fix findings in the same session and send a new review for a re-check.
- **Hand back with:** commands run and their results, the crops and screenshots, the
  bake-time numbers, the review verdicts, and any open design choice.
