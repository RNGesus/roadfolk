# Woodland shrine restoration

[Native source](woodland-shrine-front.png) · [Paintovers](woodland-shrine-front-paintover-restoration.png)

The front comes from the right half of the 1800×1600 native lineup. Remove the divider and header, then pad each side by 33 pixels in the sampled background colour. No scaling or rotation. The game’s circular plan and camera still govern the model.

```sh
mkdir -p target/restoration/shrine-target
target/release/roadfolk --walk-lineup target/restoration/pristine/feature --seed 7 --ruins shrine --size 1800x1600
cd target/restoration/shrine-target
mkdir -p .work
magick ../pristine/feature/ruin-woodland-shrine.png -crop 894x1060+904+240 +repage \
  -background '#ccdbd4' -gravity center -extent 960x1060 +repage woodland-shrine-front.png
magick woodland-shrine-front.png -duplicate 2 +append .work/strip.png
```

Use the built-in ImageGen image editor with an opaque background. Save the first edit as `.work/draft.png` and the second as `woodland-shrine-front-paintover-restoration.png`. Both renders were 2067×761. The violet seal appears only in the third panel. The second in-game accent uses rose for the same effect.

<details>
<summary>First edit using .work/strip.png and woodland-shrine-front.png in that order</summary>

```text
Use case: precise-object-edit. Make one wide horizontal triptych, a paintover for a native Roadfolk game art comparison. Edit image 1 in place, keeping all three complete shrines at precisely those positions, projected sizes, and camera angles. It is the same locked native capture repeated three times. For fine detail, image 2 is the untouched single crop. The three equal panels are consecutive finished restoration stages, from left to right. Keep the entire irregular ground island and the tip of the soft violet plume inside every frame, on the same plain pale sage #ccdbd4. No text, numbers, dividers or captions.

LEFT, clear the gate only. Take out all the loose boulders and brown creeping roots at the front of BOTH feet, including the little rocks touching the path. Clear the yard of debris. Reveal the worn golden earth path across the wide threshold and continuing inside under the dark lintel. Preserve the old tall asymmetric buttresses, all the high yellow-green leaf clusters climbing the LEFT edge and the little spray on the RIGHT ledge. Keep the broken low wall with staggered gaps behind both shoulders. Keep the old split pointed arch with the existing jagged notch down the right slope, a visible split in its crown, and a real tall pointed hole through the middle. Preserve the dark stone disk with four tiny marks and existing violet mist. No new masonry or rim light in this panel.

MIDDLE, keep the cleared path and every change from the left. Mend only two parts with noticeably lighter warm honey sandstone, visibly fitted into surviving weathered brown stone. Fit a small group of chunky tapering voussoirs and an apex keystone into the crown and broken right slope, closing the cracks and notch while tracing the SAME slim pointed arch and preserving the tall narrow sky opening. Fill broken stretches on both visible low curved wall returns with a staggered course and individual sandstone coping blocks. A few dark olive moss pads remain. Keep the wall LOW and round on the same footprint and leave the gate open. Leave the round door dark stone, the old violet mist and four tiny ticks only, no luminous line yet.

RIGHT, identical to the middle repairs. Activate the existing raised circular door with a single fine, intensely luminous violet line inset along its entire elliptical circumference AND a single ruler-straight violet seam from top to bottom through its centre. Thin light lavender core with a restrained violet glow, crisp and unmistakable in miniature. Keep the interior of both halves visible as warm dark brown stone. Keep the same soft violet mist curling upward in every panel. No additional light motifs, no symbols, no colour changes elsewhere.

In all three, preserve the native flat-shaded facets, dark ink, bevels, golden leaf clumps and leaf cubes, worn stone grain, shadow direction and warm palette. Exact same front camera, perspective, asymmetric shoulders, height, round courtyard and grass island outline. Keep the two open gaps distinct, one tall lancet above the tilted disk and one wide walk-through below. No new architecture, paving, steps, figures, scaffolds, decorative designs or scenery. Mended but ancient, never pristine.
```

</details>

<details>
<summary>Wall refinement using .work/draft.png</summary>

```text
Use case: precise-object-edit. Make only ONE local edit to this single horizontal native Roadfolk game comparison. Preserve the three equal columns, precise original camera, composition, scale and pale sage background. Freeze the entire LEFT third as-is, it is the real broken structure. Leave the left panel unchanged.

In the MIDDLE and RIGHT thirds, mend both side stretches of LOW circular sandstone wall curving behind the brown shrine. Add a clearly legible continuous single course of pale warm honey sandstone coping on top of the original uneven broken wall, a full chunky block taller and slightly wider than the existing coping. The camera must see that extra height on both side arcs. Large angular individually fitted stones should follow the original circle, dark ink joints, warm sun on the top facets, subtle irregularity, sparse olive moss pads. A strong pale mended band on each side still low enough to disappear behind the original shoulders. Do this identically in the middle and right panels only.

Keep every other pixel in all three panels as it is. Especially preserve the left panel's stepped gable and original dark split, the repaired arch keystones of the last two panels, the high leaves, great tilted round disk, thin violet seal and straight vertical strip of light in the final panel only, violet mist and its height, two separate openings and clear earth path. Keep the existing flat-shaded facets with dark ink and old mossy stone. No changes whatsoever to the worn path, ground, foliage, buttresses, jambs or background. No text, borders, new props, figures or extra decoration.
```

</details>

Split the final strip into three equal 689×761 crops and reduce it for review.

```sh
src=woodland-shrine-front-paintover-restoration.png
magick "$src" -crop 3x1@ +repage -scene 1 painting-%d.png
magick "$src" -resize 1152x approved.png
```

## Revised concept for #131

The first two edits above are retained as history. The approved plan still governs the circular footprint and the low rear run. I used the built-in ImageGen editor with an opaque background for each revision below. The inputs are listed in order. All paths in this section are relative to `target/restoration/shrine-revised` after the initial directory change.

### Revision 1

I used three copies of the previous cleared panel as a starting point. The native front guided the stonework and plants. Only the seal from the previous final panel was used to keep the oversized wall blocks out of the reference. The result was `.work/revision-1.png` (2066×761). It kept the tall opening and the fitted peak but barely changed the side walls.

```sh
mkdir -p ../shrine-revised
cd ../shrine-revised
mkdir -p .work
cp ../shrine-target/woodland-shrine-front.png .
magick ../shrine-target/painting-1.png -resize 660x -duplicate 2 +append .work/cleared-three.png
magick woodland-shrine-front.png -resize 736x .work/native-scaled.png
magick ../shrine-target/painting-3.png -crop 199x169+245+348 +repage .work/seal-crop.png
```

<details>
<summary>Revised triptych using .work/cleared-three.png, .work/native-scaled.png and .work/seal-crop.png</summary>

```text
Use case: precise-object-edit. Make one wide horizontal Roadfolk restoration triptych by editing image 1 in place. It shows the SAME shrine three times in three equal columns. Maintain this canvas shape, all three camera angles, each silhouette, the size and position of every shrine, full grass island and violet mist within frame. Preserve flat bevelled stone facets with thin dark ink edges, gentle weathering, warm sunlight and soft pale sage background exactly. Image 2 is a detail guide for the original native shrine. Image 3 is a small reference for the last door seal only.

In ALL THREE columns preserve the cleared yard, broad worn earth threshold and uninterrupted dark walk-through opening exactly as image 1. Retain the high golden ivy, standing buttresses and little tree ledge. Bring back image 2's modest golden leaf sprays and a few thin brown ivy stems climbing the OUTER feet, tucked among grass and attached low rocky ledges on the right, with the path and both inside corners clear. Keep the five loose boulders removed.

LEFT column: leave the old chipped low wall, broken pointed gable and dark door exactly as in image 1.

MIDDLE and RIGHT columns: apply the SAME small masonry repairs to each. Keep every surviving dark ochre stone in the thin, low curved wall at its exact old size and position. Only where the wall is broken or missing a stone, visibly patch the gaps with clusters of SHORT, pale honey sandstone infill and some fresh coping among old blocks. Especially along the two nearest arcs on either side, make each new patch with several small staggered stones, each distinctly jointed in dark ink. Keep a minimum of ten visible short stones of varied lengths along each side arc, chipped corners, leftover olive moss and umber shadow faces. The pale patches must be interrupted by old dark weathered masonry. Keep the original thin width, radius, stepped height and low rear run. No continuous new band, no oversized regular golden blocks.

MIDDLE and RIGHT: mend the crown with a modest honey-coloured fitted apex keystone and a few small fitted wedge stones on either side, with restrained visible dark joints, all within the original pointed stepped gable. Preserve the FULL width and height of the sky opening below the peak. Keep the original curling violet vapour through this opening in ALL three columns. The raised door in LEFT and MIDDLE remains dark brown stone with only the four faint existing ticks.

RIGHT only: trace a single fine, fully illuminated delicate violet circular rim inset around the existing dark disc AND a continuous straight fine violet vertical seam across its centre from top to bottom exactly like image 3. Preserve the dark stone face on either side. Match the MIDDLE column in every other detail.

No scaffolding, workmen, text, labels, dividers, additional props, ornament, new lighting effects, ground changes, paving, or camera changes.
```

</details>

### Revision 2

The side arcs gain small runs of short, staggered stones with the older blocks still visible. The result was `.work/revision-2.png` (2065×761).

```sh
magick .work/revision-1.png -resize 1818x .work/first-reduced.png
```

<details>
<summary>Local patchwork using .work/first-reduced.png</summary>

```text
Use case: precise-object-edit. Make only one local change to this exact wide Roadfolk triptych. Lock all of the left third and lock all three central shrine buildings, plants, vapour, seals, earth and background.

In the middle and right panels only, visibly REPAIR the low broken ring wall curving out from BEHIND the shrine on both left and right sides. Fill in the missing upper stones where it dips, so that each low stretch now has a SECOND course of small individually inked pale honey limestone pieces stacked on top of the original darker blocks. Add groups of 4 or 5 freshly cut SHORT stones on each of the four side arcs. These little pale new blocks are each SMALLER than a single existing stone with a dark ochre vertical face and pale sunlit cap, staggered joints, some corner chips, irregular lengths. The new patches must visibly raise the LOWEST parts of the wall by one course, while the taller runs at the back remain the original old dark stone with weathered edges and moss. Keep the thin, low curved footprint and the hundreds of little faceted details in the original. The result should read as visibly taller patchwork repairs to an old wall. Avoid a pristine new wall, broad band, large smooth blocks or uniform spacing.

Keep all else exactly as supplied, including the frame, scale, camera, ink outlines, seal lighting on the far right only, bright ivy, openings, violet plume and entire grass island. No text, numbers, dividers or new props.
```

</details>

### Revision 3

The branch in `.work/revision-3.png` (2066×761) had three isolated leaf sprays with dark outlines. I set this version aside and returned to revision 2.

```sh
magick .work/revision-2.png -resize 1548x .work/second-reduced.png
magick .work/native-scaled.png -crop 188x252+501+462 +repage .work/roots-ref.png
```

<details>
<summary>Unused vine study using .work/second-reduced.png and .work/roots-ref.png</summary>

```text
Use case: precise-object-edit. Make only ONE small local correction to the same spot near the right foot in each of the three views of the shrine in image 1. Keep all other pixels of the wide horizontal triptych unchanged. Image 2 is the matching detail from the original native model, a close-up of this right foot.

In each panel on the OUTSIDE of the lower RIGHT buttress, directly beneath the little existing golden sprig on the right-hand ledge, restore the small leafy climbing vine from image 2 with three small sprays of folded ochre yellow and olive leaves along a thin, twisting dark brown stem rooted between a low attached crag and the outer base. Leave a few short roots peeking through the grass there. Keep the nearly vertical right buttress clearly legible. Keep this small and asymmetrical, below the ledge, snug to the outermost right rock, behind the plane of the gate. Preserve the broad clear earth path, no encroachment on the approach and no loose rocks on the ground.

Keep the exact three shrines, columns, scale, camera, ink outlines, existing left ivy, every short dark-jointed stone of the curved wall and the small repaired pale stone patches on the middle and right wall runs intact. Keep each peak, keystone, opening, disc and mist exactly unchanged. Thin violet seal only on the far right. Preserve the entire grass islands including their bottom edges, and identical pale sage background. No text, dividers or new props.
```

</details>

### Revision 4 selected for review

I selected `.work/revision-4.png` (2066×761). The small tree and visible roots sit beside the outer rock. The approach remains clear, the low wall gains distinct small patches in the second and third panels, and only the last disc has a continuous lit rim and seam. The tree sits farther out than in the native capture, and the backdrop is slightly lighter. Keep the native terrain, original standing rocks and exact courtyard geometry in the model.

```sh
magick .work/revision-2.png -resize 1968x .work/wall-reference.png
```

<details>
<summary>Right foot and tree using .work/wall-reference.png and .work/native-scaled.png</summary>

```text
Use case: precise-object-edit. Make only one tiny local correction to the same spot near the right foot in each of the three views of the shrine in image 1. Keep all other pixels of the wide horizontal triptych unchanged. Image 2 is the untouched original for reference, use only its small yellow-leaved tree and roots at far lower right.

In each column restore the low outcrop and small tree at the OUTSIDE of the lower right buttress, in the crevice between the two standing rocks on the far right. Match the native model reference, image 2: a few roots splay over the soil at the very outside of the island, and a short irregular brown stem with natural bushy sprays of tiny yellow and olive leaflets spills out almost sideways from the crevice. Keep the tree low, well below the little existing sprig on the ledge. Match the soft golden leaves of the left-hand ivy exactly, with no ink around the leaves. Keep the large flat vertical face of the right buttress clearly legible and unobstructed. Keep the tree tucked close to the OUTER edge, well away from the gate. Retain the wide clear earth path, no loose stones or roots in front.

Preserve image 1 exactly elsewhere. Keep the camera, scale, colours, each original peak, each tiny wall stone and patch, seal, door face, mist and ground as supplied. Preserve the entire grass islands including their bottom edges, and identical pale sage background. No text, dividers or new props.
```

</details>

### Final strip and review crop

I removed one background column at each outside edge to make the width divisible by three. The 2064×761 strip splits into three 688×761 panels. The reassembled strip has zero changed pixels. The stage zero front is byte-identical to the original. `approved.png` is the 1152×425 overview for review.

```sh
src=woodland-shrine-front-paintover-restoration.png
magick .work/revision-4.png -crop 2064x761+1+0 +repage "$src"
magick "$src" -crop 3x1@ +repage -scene 1 painting-%d.png
magick "$src" -resize 1152x approved.png
magick painting-1.png painting-2.png painting-3.png +append .work/reassembled.png
magick compare -metric AE "$src" .work/reassembled.png null:
cmp woodland-shrine-front.png ../shrine-target/woodland-shrine-front.png
```
