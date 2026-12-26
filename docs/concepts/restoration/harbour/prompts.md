# Harbour light restoration

[Native source](lakeshore-harbour-light-front.png) · [Paintovers](lakeshore-harbour-light-front-paintover-restoration.png)

The native 1800 × 1600 lineup is the source. Keep its right model half and crop off the label and bottom margin. From the checkout root run

```sh
mkdir -p target/restoration/harbour-target
target/release/roadfolk --walk-lineup target/restoration/pristine/feature --seed 7 --ruins harbour --size 1800x1600
cd target/restoration/harbour-target
magick ../pristine/feature/ruin-lakeshore-harbour-light.png \
  -crop 900x1440+900+88 +repage -resize 720x1152 lakeshore-harbour-light-front.png
```

## Paint the repairs

Use built-in `image_gen` with `lakeshore-harbour-light-front.png` as its sole edit input. Keep the opaque background. Save the result as `draft.png`.

```text
Precise object edit for Roadfolk. Use the attached native screenshot as a locked paintover base. Make a single wide, 15:8 landscape triptych of three consecutive repaired states, side by side, all three full-height. First duplicate this exact image into three equal-width columns. No labels, borders, numbers or text. Match camera, scale, silhouette, colours, soft mint-grey background, lighting and margins in all three. Keep clear space over each ring. Each column has a complete separate patch of turquoise water at front left, two pairs of banded wood pilings, uneven sandy bank on right, olive leaf cubes, and the same tall stone monument. Preserve the native chunky flat-shaded facets, worn chamfers, narrow dark ink edges, warm left-hand sunlight, mottled sandstone and copper-red neck bands. Use few large shapes that read in miniature. This is weathered ancient masonry mended by skilled masons.

LEFT, repair the quay only. Clear loose rubble along the waterline and fit big worn honey sandstone coping slabs onto the old mossy L-shaped wall. In the front edge just right of the near pair of posts, cut three broad chunky slab steps descending from the quay to the water. Keep BOTH original tapered stone pillars unchanged with their old uneven mid-shaft fractures. Retain the original UPPER RIGHT break in the stone ring exactly and the same dark orange faceted hovering gem with its faint amber wisp.

MIDDLE, copy the left panel, including all quay repairs. Now mend BOTH pillars. On the front face of EACH pillar, replace a large central chunk spanning the old fracture with a clearly visible fitted, stepped dovetail-shaped block of paler warm sandstone, broad enough to read at thumbnail size. Deep bevelled shoulders and darker cut joints show how each inserted block grips the old shaft above and below. Retain the tapered silhouette, narrow open cleft to ground, red collars, the same OPEN ring missing its upper-right arc, and the same dim gem.

RIGHT, copy the middle panel including those same two shaped stone keys and the same stairs. Complete ONLY the missing upper-right quarter of the old ring with two fitted curved sandstone voussoirs that match the existing curvature, thickness and worn facets. The entire oval of stone is now continuous with a large OPEN hole. Light the same suspended gem as a strong amber beacon with brilliant gold-white core facets and orange edges. Keep daylight visible on all sides of it. Confine light to the jewel and its immediate halo. No rays, runes, other magic, scaffolds, workers, tower, props or redesign.
```

## Fit the last two stones

Use `magick draft.png -resize 1140x draft-review.png`. Edit only `draft-review.png` with built-in `image_gen` and save the result as `lakeshore-harbour-light-front-paintover-restoration.png`.

```text
Change one detail in this exact horizontal triptych. Add just ONE narrow dark ink stone joint in the RIGHTMOST panel through the stone at 1:30 on the ring, the upper-right arc, from inner rim to outer rim. It divides the large curved repair block in half into two radial stones. Use the same thin dark joint as the stone on the other side. Leave every other pixel the same. In particular keep the two diagonal fracture seams on the two pillars in the first panel, stepped keys on both pillars in the second and third panels, the hovering gems, the opening in the first two rings, exact stone steps, sea, background, scale and colour. No other changes or additions.
```

## Panel crops

The selected sheet measures 1717 × 916. Skip the single spare background pixel at x = 572.

```sh
sheet=lakeshore-harbour-light-front-paintover-restoration.png
magick "$sheet" -crop 572x916+0+0 +repage painting-1.png
magick "$sheet" -crop 572x916+573+0 +repage painting-2.png
magick "$sheet" -crop 572x916+1145+0 +repage painting-3.png
magick "$sheet" -resize 1140x approved.png
```
