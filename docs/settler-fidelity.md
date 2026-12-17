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

*Crops generated from `PIXEL_SHEET=/tmp/pixel_sheet.png PIXEL_ZOOM=8 cargo test --locked -p roadfolk pixel_sheet -- --ignored --nocapture`.*

## What was wrong before

At `a8d683b`, settlers baked in `crates/game/src/pixfolk.rs` (`DENSITY = 1.4`, `FOLK = 1.12`) stood ~22–23 texels tall:

1. **Not enough texels for a face.** The head left roughly 5 × 4 texels of skin.
2. **One eye lost in the outline.** Geometry eyes on an oblique sphere merged with the 1-texel `INK` silhouette, leaving a single dark dot on flat peach skin with no brow or cheek shading.
3. **One outfit for every trade.** Only the shirt tint (`worker_shirt()`) varied; carriers and all workers shared the same cap, shirt, belt, trousers and boots.
4. **Flat brightness bands.** Three unshifted brightness bands and near-black outlines everywhere flattened silhouettes and swallowed facial features.

## What shipped

All implementation lives in `crates/game/src/pixfolk.rs`, wired into `art.rs`, `main.rs`, `figures.rs`, `live3d/lineup.rs` and `walk/scene.rs`.

### 1. Resolution and texel snapping

- Raised `DENSITY` from `1.4` to **`2.0`** and set `FOLK = 1.0`, so a walking figure stands **35–36 texels tall** (tested within `32..=38`).
- Kept whole-device-pixel snapping in `crate::art::pixel_texel`: at 1× display scale and zoom `2.0–2.8`, each texel is 1 device pixel (~36 px tall on screen, matching building door height); from zoom `3.0` upward, each texel snaps to 2 device pixels.
- `head_top(trade)` lifts carried wares by an extra `+0.45` model units for `Trade::Farm` and `Trade::Woodcutter` so loads clear the taller straw hat crown and knit cap bobble.

### 2. 2D face pass and softened skin outline

- `shade_grid()` runs a 2D texel-space face pass anchored at `(anchor.0, anchor.1 - HEAD_Z * hh)`, restricted to texels belonging to `grid.head_part` (`Mat::Skin`) so raised hands and tools in work poses are never overwritten.
- **Front three-quarter views (`facing 0 | 1`):** two 1 × 2 `INK` eyes strictly inside the skin silhouette with a 2-texel skin bridge, a darker brow row directly above, soft cast shadow under hat brims/hoods/hairlines, bright cheek/bridge highlights, and either a warm chin shade or a trimmed jaw-and-chin beard separated from the eyes by a skin-shadow row (`eye_y + 2`).
- **Rear three-quarter views (`facing 2 | 3`):** subtle temple/cheek shading on the visible crescent and crisp hairline/nape contrast.
- **Softened skin outline:** outer silhouette pixels bordering only `Mat::Skin` use `skin_ink()` (warm dark brown derived from the settler's skin tone) instead of `INK`, so the silhouette encloses the face without competing with the far eye.

### 3. Trade wardrobe and per-settler variants

Each settler selects an `Outfit` from its `Trade` (and for carriers, `id % 3 == 1` uses `Outfit::CarrierBare` so roads are not rows of clones). Base tunics add a skirt hem below the belt, a pale linen collar, a leather belt with brass buckle, and either rolled sleeves showing bare forearms or cuffed sleeves.

| Trade | Headgear | Over the shirt | Sleeves |
| --- | --- | --- | --- |
| **Carrier (cap)** | Peaked cloth cap | Diagonal satchel strap + hip satchel | Cuffed |
| **Carrier (bare)** | Tousled bare hair (`id % 3 == 1`) | Diagonal satchel strap + hip satchel | Cuffed |
| **Farm** | Wide-brimmed straw hat with band | Dark open vest | Rolled |
| **Woodcutter** | Domed knit cap with fur cuff & bobble + sculpted beard | Sleeveless leather jerkin with shoulder pads | Rolled |
| **Forester** | Swept-back pointed cap with pale feather | Short draped cloak + gold throat clasp | Cuffed |
| **Hunter** | Deep pointed ranger hood | Angled back quiver with pale fletching + strap | Cuffed |
| **Fisher** | Broad oilskin sou'wester with rear rain flap | Pale canvas bib-and-waist apron | Cuffed |
| **Quarry** | Tied forehead bandana with fluttering back tails | Heavy tan leather workman's apron | Rolled |

Only `BuildingKind::Quarry` maps to `Trade::Quarry`; other non-field trades fall back to `Trade::Carrier` and use carrier outfits / bare-headed carrier counter staff.

- **Variants at zero extra ray-march cost:** `render_person_variants()` ray-marches each pose once into a `TexelGrid` and shades **`VARIANTS = 3`** palette variants (skin tone, hair colour, trade-specific accent/cap colour, and beard toggle) sharing one neutral-grey `Mat::Shirt` tint layer.
- The map and walk share the outfit, variant, facing and walk phase. The map uses `Art::settler` and the walk looks up the corresponding atlas cells with `pixfolk::walk_cells`. Both use `PixelFolk::worker` for field work.

### 4. Hue-shifted shading, rim light and inner seams

- **Four hue-shifted `BANDS`:** shadows shift cooler and more saturated toward `COOL_SHADOW`; highlights shift warmer toward `WARM_SUN`; midtone stays faithful to `live3d::Mat`, all 6-bit quantized (`quant6`). Neutral `Mat::Shirt` skips additive tint mixes so draw-time shirt tinting stays clean.
- **Rim light:** upper-left (`SUN`) outer top/left edges that received direct sun (`t.sunlit`) get a 1-texel warm `rim_shade` (never darker than the band it replaces; omitted on `Mat::Skin`).
- **Inner seams:** part-overlap lines use `inner_line_shade()` (`0.72×` the garment's own deep shadow band) rather than near-black `INK`.
- **3D walk animals:** `walk_albedo()` preserves the original neutral `0.84` multiplier for GPU-lit animal meshes in `walk/models.rs`.

### 5. Bake performance and pacing

- `ray_march()` computes a padded conservative AABB of positive primitives so empty rays reject immediately.
- **Startup (`Settlers::bake()`):** bakes 40 capped carrier slots and 12 counter poses (3 variants each) before the first frame.
- **Background (`PixelBake` / `BakeQueue`):** incrementally ray-marches and uploads the remaining 504 jobs (bare-headed carriers, 6 worker trades, 7 work poses, deer, donkeys, pen animals and wares) within a shared per-frame time budget. Interactive native batches cap at 4 cores (`batch_size(true) <= 4`) and WASM at 1, and the deadline is checked after each GPU upload so finishing never stalls a frame.
- The game uses each outfit once its walking and carrying frames are complete.
- Native `pixel_sheet` measurement for PR #12, excluding the new counter poses — **544 ray-marches in ~1.42 s** (40 startup carrier slots in ~110 ms, 504 background jobs in ~1.31 s).

## Eye-level walkers

The [close-ups](concepts/settlers/eye-level-near.png), [walk views](concepts/settlers/eye-level-walk.png)
and [three-second clip](concepts/settlers/eye-level-motion.mp4) compare the 8° walk bake (A) with the
29.5° map bake (B). The lower angle shows less of each hat and keeps the soles visible. Both views
use the same 4 × 4 rays per texel, face pass and palette variants. The near-horizontal bake measures
depth along the view to separate overlapping limbs. Residents, field-work poses, animals and wares
keep their existing art.

The walk loads [one texture](../assets/walk-settlers.png) when it builds the scene. The 320 poses
are baked offline so they add no jobs to the 12 ms pixel queue. Each outfit has 40 columns (empty or
loaded, four facings, four strides and standing) and four rows (three bodies and a shared shirt mask).
Each padded 32 × 48 cell anchors the feet at (16, 38). Returning to the same walk reuses the texture.

After changing the figures, shading or outfit order, regenerate the atlas from the repository root.
The last step losslessly compresses the PNG with Pillow. The workspace tests compare a sample of
each outfit against a fresh bake.

```sh
WALK_ATLAS=/tmp/walk-settlers.png cargo test --locked -p roadfolk bake_walk_atlas -- --ignored
python3 -I -c 'from PIL import Image; Image.open("/tmp/walk-settlers.png").save("assets/walk-settlers.png", optimize=True)'
```

## Verification commands

```sh
# Full test suite (includes face eyes/brow/beard separation, distinct trade silhouettes,
# worker tool occlusion, hue-shifted ramps/rim/soft skin outline, and BakeQueue pacing)
cargo test -q --locked --workspace

# Regenerate the magnified sprite sheet and print ray-march timing
PIXEL_SHEET=/tmp/pixel_sheet.png PIXEL_ZOOM=8 cargo test --locked -p roadfolk pixel_sheet -- --ignored --nocapture

# Overhead and first-person screenshot checks
cargo run -p roadfolk -- --demo --warmup 12000 --screenshot /tmp/demo.png --zoom 2.8
cargo run -p roadfolk -- --walk --demo --seed 7 --warmup 12000 --screenshot /tmp/walk.png
```
