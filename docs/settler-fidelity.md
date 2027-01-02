# Pixel settler fidelity

PR #12 (`8eaef90`) introduced the map sprites. The first-person walk uses a separate projection for outdoor walkers (issue [#29](https://github.com/RNGesus/roadfolk/issues/29)).

## Before and after

| Before (`a8d683b`, `DENSITY = 1.4`, ~23 texels tall) |
| --- |
| ![Walking and standing settlers before, 8× nearest-neighbour](concepts/settlers-before.png) |

| After (`8eaef90`, `DENSITY = 2.0`, ~36 texels tall) |
| --- |
| ![Walking and standing settlers after, 8× nearest-neighbour](concepts/settlers-after.png) |

### Trade outfits (front-right and rear-left standing, 8× nearest-neighbour)

From left to right: **Carrier (cap)**, **Carrier (bare)**, **Farm**, **Woodcutter**, **Forester**, **Hunter**, **Fisher**, **Quarry**. Other non-field trades use carrier outfits and counter sprites.

![All eight settler outfits, front-right and rear-left views](concepts/settlers-trades.png)

*Crops from the Rust version's sprite sheet export.*

## What was wrong before

At `a8d683b`, settlers (`DENSITY = 1.4`, `FOLK = 1.12`) stood ~22–23 texels tall:

1. **Not enough texels for a face.** The head left roughly 5 × 4 texels of skin.
2. **One eye lost in the outline.** Geometry eyes on an oblique sphere merged with the 1-texel `INK` silhouette, leaving a single dark dot on flat peach skin with no brow or cheek shading.
3. **One outfit for every trade.** Only the shirt tint (`worker_shirt()`) varied; carriers and all workers shared the same cap, shirt, belt, trousers and boots.
4. **Flat brightness bands.** Three unshifted brightness bands and near-black outlines everywhere flattened silhouettes and swallowed facial features.

## How the figures are built

The figure, palettes and sprite bakes live in `pkg/pixfolk/`.
`pkg/vox/models.blood` sets the hands and tools for field work. The
[matched captures](concepts/settlers/field-and-road/README.md) show how the
same poses read at the two camera heights.

### 1. Resolution and texel snapping

- Raised `DENSITY` from `1.4` to **`2.0`** and set the figure scale to `1.0`, so a walking figure stands **35–36 texels tall** (tested within `32..=38`).
- Kept whole-device-pixel snapping in `pixel_texel` (`pkg/assets/atlas.blood`): at 1× display scale and zoom `2.0–2.8`, each texel is 1 device pixel (~36 px tall on screen, matching building door height); at zoom `3.0`, each texel snaps to 2 device pixels.
- `head_top(trade)` lifts carried wares by an extra `+0.45` model units for `Trade.Farm` and `Trade.Woodcutter` so loads clear the taller straw hat crown and knit cap bobble.

### 2. 2D face pass and softened skin outline

- `shade_grid()` runs a 2D texel-space face pass anchored at `(Grid.ax, Grid.ay - HEAD_Z * hh)`, restricted to texels whose part is `Grid.head` (`Option<u64>`) and whose material is `vox.Mat.Skin`, so raised hands and tools in work poses are never overwritten.
- In front three-quarter views, the two 1 × 2 ink eyes sit on a continuous
  warm skin tone. Keep the two pixels between the eyes and the row immediately
  below them even. A lone dark pixel there makes the face look tired.
  Preserve the carrier's original bar-shaped moustache, including the two lower
  tones and the bare chin below it. The upper edge subtracts (48, 36, 28) from
  the cheek shadow, which gives the bare-headed carrier a warm brown
  (`#6c442c`). Check both the unobstructed face and the raised hand under a load.
- **Rear three-quarter views (`facing 2 | 3`):** subtle temple/cheek shading on the visible crescent and crisp hairline/nape contrast.
- **Softened skin outline:** outer silhouette pixels bordering only `vox.Mat.Skin` use the `soft` skin-colour edge value in `shade_grid` (warm dark brown derived from the settler's skin tone) instead of `INK`, so the silhouette encloses the face without competing with the far eye.

### 3. Trade wardrobe and per-settler variants

Each hire has a 50% chance of being female. The world seed and a separate cosmetic counter determine the draw. A carrier keeps it when a road splits. A recruit, the worker in the field and the resident at the window share one draw stored on their building. Neither jobs nor production consult this value.

Both views use `pixfolk.body_variant` to select the same body. Variant 2 has [a swept hairline and an auburn braid with a gold tie](concepts/settlers/female-254/README.md). The trade selects the outfit, with variant 1 wearing `Outfit.CarrierBare` on the road. Base tunics add a skirt hem below the belt, a pale linen collar, a leather belt with brass buckle, and either rolled sleeves showing bare forearms or cuffed sleeves.

| Trade | Headgear | Over the shirt | Sleeves |
| --- | --- | --- | --- |
| **Carrier (cap)** | Tapered felt cap with a brim, leather band and brass pin | Diagonal satchel strap + hip satchel | Cuffed |
| **Carrier (bare)** | Tousled bare hair (variant 1) | Diagonal satchel strap + hip satchel | Cuffed |
| **Farm** | Wide-brimmed straw hat with band | Dark open vest | Rolled |
| **Woodcutter** | Domed knit cap with fur cuff and bobble, with a beard or folded wool collar | Sleeveless leather jerkin with shoulder pads | Rolled |
| **Forester** | Swept-back pointed cap with pale feather | Short draped cloak + gold throat clasp | Cuffed |
| **Hunter** | Deep pointed ranger hood | Angled back quiver with pale fletching + strap | Cuffed |
| **Fisher** | Broad oilskin sou'wester with rear rain flap | Pale canvas bib-and-waist apron | Cuffed |
| **Quarry** | Tied forehead bandana with fluttering back tails | Heavy tan leather workman's apron | Rolled |
| **Prospector** | Ochre field hat with a dark band and brass disc | Teal tunic, leather strap and sample pack | Rolled |

The [prospector](concepts/prospecting/README.md) travels to a flag independently of the trade buildings. Only `BuildingKind.Quarry` maps to `Trade.Quarry`. Other non-field trades use carrier outfits and bare-headed carrier counter staff.

- **Variants at zero extra ray-march cost:** `render_person()` ray-marches each pose once into a `Grid` and shades **`VARIANTS = 3`** palette variants (skin tone, hair colour, trade-specific accent/cap colour, and moustache) sharing one neutral-grey `vox.Mat.Shirt` tint layer.
- The map and walk share the outfit, variant, facing and walk phase. The map gets its figures from `Art.figure` with a `pixfolk.BakeJob` (walking or field-work); the walk looks up the corresponding atlas cells with `walk_cells` and `work_cells` (`pkg/pixfolk/atlas.blood`).

### 4. Hue-shifted shading, rim light and inner seams

- **Four hue-shifted `BANDS`:** shadows shift cooler and more saturated toward `COOL`; highlights shift warmer toward `WARM`; midtone stays faithful to `vox.Mat`, all 6-bit quantized (`quant`). Neutral `vox.Mat.Shirt` skips additive tint mixes so draw-time shirt tinting stays clean.
- **Rim light:** upper-left (`SUN`) outer top/left edges that received direct sun (`t.sunlit`) get a 1-texel warm `rim` (never darker than the band it replaces; omitted on `vox.Mat.Skin`).
- **Inner seams:** part-overlap lines in `colour` use `scaled(shade(t.paint, 0, p), 0.72)` (`0.72×` the garment's own deep shadow band) rather than near-black `INK`.

### 5. Bake performance and pacing

- `march_view()` computes a padded conservative AABB of positive primitives, and `march()` rejects empty rays against it immediately.
- The sprite distance index skips faraway solids that cannot affect a short ray.
  Scenes with cuts keep the full search radius. A pose reuses its sample buffers
  and only the nearest sample of the winning material needs a part lookup.
- **Startup job order (`pkg/pixfolk/queue.blood`):** `pixfolk.jobs()` orders capped carrier slots and counter poses first, followed by the bare-headed carrier, worker outfits, field actions, map animals and wares.
- **Progressive baking (`apps/native/studio.blood`):** `Studio.open` bakes all `sim.WARES` procedurally up front and keeps the remaining `pixfolk.jobs()` list; `Studio.work` runs one figure batch of `min(FIGURE_BATCH, Tasks.width())` (`FIGURE_BATCH = 12`) first, then model steps until the 20 ms (`BAKE_BUDGET = 0.02`) deadline, then additional figure batches while time remains. One batch can still take a frame over budget.
- The map uses each pose as soon as its slot is ready. For a missing walker or worker pose, `Art.figure` looks for a capped carrier as a stand-in.
- Native measurement for PR #12, excluding the new counter poses — **544 ray-marches in ~1.42 s** (40 startup carrier slots in ~110 ms, 504 background jobs in ~1.31 s).

## Eye-level walkers

The [close-ups](concepts/settlers/eye-level-near.png), [walk views](concepts/settlers/eye-level-walk.png)
and [three-second clip](concepts/settlers/eye-level-motion.mp4) compare the 8° walk bake (A) with the
29.5° map bake (B). The lower angle shows less of each hat and keeps the soles visible. Both views
use the same 4 × 4 rays per texel, face pass and palette variants. The near-horizontal bake measures
depth along the view to separate overlapping limbs. The original comparison
covered outdoor walkers. The walk now also uses the lower camera for field work.

When the walk builds the scene (`Trail.open` in `apps/native/trail.blood`) it loads the [settler atlas](../assets/walk-settlers.png)
(2048 × 1920 pixels)
alongside the [animal atlas](../assets/walk-animals.png), and bakes every ware icon procedurally via `pixfolk.ware`. The map and walk use the same facing, trade and worker ID.

| Group | Layout | Cell | Foot anchor |
| --- | --- | --- | --- |
| Walking and carrying | 9 outfits × 40 poses on the left | 32 × 48 | (16, 38) |
| Field work | 9 actions × 12 poses starting at x = 1280 | 48 × 48 | (24, 42) |
| Greeting, stretch, glance | 4 directions × 3 frames each starting at x = 1856 | 32 × 38 | (16, 34) |
| Brow wipe | 4 directions × 4 frames in the same strip width | 24 × 38 | (12, 34) |
| Restoration crew | 4 directions × 8 frames below y = 1536 (3 bodies + shared shirt) | 48 × 48 | (24, 38) |

Each walking group includes four directions, four strides and standing, with and
without a load. Each action includes three frames in each direction. The wider
cells leave space for the axe, pick, scythe, fishing rod and bow. The prospector's
walking and testing cells start at y = 1728, below the restoration crew. All 108 field
poses are baked offline. A woodcutter can swing an axe on the first frame of the
walk even if the map has yet to finish its own bake.

The [gesture lineup](concepts/settlers/gestures/lineup.png) shows standing and the three
key poses in each facing for greetings, stretches and glances. The
[brow wipe](concepts/settlers/gestures/brow-wipe/wipe.mp4) uses four narrower frames
per facing. The low sleeve pose plays again as the arm falls. Gesture cells omit
four blank rows above the head and six
below the feet so the strip fits the existing atlas. Each five-row strip holds the red cap, bare head and gold cap,
then separate shirt masks for the two outfits. Both capped variants share a mask. Two
facings fit side by side. The walk supplies the facing and progress, including the same
glance for a road and a finished repair. The map bake queue stays unchanged.

## Compare settler animations

From the checkout root, run

```sh
tools/blood run settlers.main --release -- --compare
```

Open the PNGs in `target/settler-comparisons/`. On pull requests that touch
settler sprites, models, animation selection or the exporter, download
**settler-comparisons** from the CI run's **Artifacts** section within seven days.
The sheets are generated locally or in CI and stay out of version control.

- Start with a file such as `Eye-Carrier-Wipe.png`, `Map-Carrier-Carry.png` or
  `Eye-Woodcutter-Chop.png`. Read across each facing to compare appearance IDs
  (V0, V1, …), then down from the blue standing row through the numbered keys.
  The line marks the foot anchor. Each source texel fills a 4 × 4 square.
- **Eye** uses the shipped first-person atlas. **Map** uses the overhead bake
  jobs, including the bare-headed counter poses used by first-person residents.
  Gestures use the eye-level projection only. Shirt masks use the game's tint
  for the trade, with a bakery example at the counter and the default worker
  colour for the hunter. A log shows load placement on every carrying sheet.
- Check for hair or clothing that disappears, hands that miss a tool or load,
  cropped silhouettes and shifting feet. The sheets show individual keys.
  Keep [in-game motion captures and independent art review](art-review.md)
  for judging timing, contact and how the poses read during play.

Comparison checks each shipped body and shirt mask against a fresh eye-level
bake before drawing. It fails on missing, stale or clipped layers and leaves
the atlas alone. After an intentional art change, rebuild the checked-in atlas
with `tools/blood run settlers.main --release`, then rerun the comparison.
The pixfolk tests also check recorded pixel hashes. The exporter tests compare
gesture boots with standing, check pose coverage and verify repeatable output.

## Verification commands

```sh
# Figures, outfits, tools and the walk atlas against their recorded pixels
tools/blood test pixfolk vox settlers

# Overhead and first-person screenshot checks
mkdir -p target/release
tools/blood build native.main --release -o target/release/roadfolk
target/release/roadfolk --demo --warmup 12000 --screenshot target/demo.png --zoom 2.8
target/release/roadfolk --walk --demo --seed 7 --warmup 12000 --screenshot target/walk.png
```
