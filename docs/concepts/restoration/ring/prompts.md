## Meadow stone ring restoration

[Native source](meadow-stone-ring-front.png) · [Paintovers](meadow-stone-ring-front-paintover-restoration.png)

Read the panels from left to right. First the grounds are cleared and both fallen stones stay down. Then the two stones are raised and mended. Finally the two floating capstones align over their pairs. The colours show the crimson variant. The other ring uses emerald vapour.

The first study rounded the plinth and flattened the projected angle of both capstones. The native views below restore the chipped plinth and the two distinct angles. The second entrance pass raised the right stump and turned its fracture. In the last pass, pale mortar and two dark bronze staples on each stone show where the original breaks were repaired. A faint soil stain marks the buried part of the right stone. The same worn trail runs through all three panels.

### Native references

Use the two 894 × 1118 PNGs beside this file. Both came from the model half of a native 1800 × 1600 front lineup with the same crop, `-crop 894x1118+904+155 +repage`. The unmodified view is `meadow-stone-ring-front.png`. The [geometry guide](native-guide.png) is a study render at the same camera with the existing plinth cleared, both lintel beds at 37.5 units and the tilt, yaw offset and animated spin removed. Its upper half preserves the original two-stepped crest and spur, the smaller saddle and both curls at the actual angles over their pairs.

### Extract the finished panels

To get the exact pixels without regenerating the paint, start at the checkout root and split the full-size sheet. The first seven checks below also work on these extracts.

```sh
refs=docs/concepts/restoration/ring
out=target/restoration/ring-panels
mkdir -p "$out"
cp "$refs/meadow-stone-ring-front.png" "$refs/native-guide.png" "$out/"
magick "$refs/meadow-stone-ring-front-paintover-restoration.png" -crop 894x1118 +repage -scene 1 "$out/painting-%d.png"
```

### Recreate the paintover

For a fresh study, start at the checkout root and run these steps in order. The intermediate images stay under `target/`. Each prompt records one edit, so the earlier dark fractures are visible only in the intermediate stages.

```sh
refs=docs/concepts/restoration/ring
out=target/restoration/ring-replay
mkdir -p "$out/work"
cp "$refs/meadow-stone-ring-front.png" "$refs/native-guide.png" "$out/"
cd "$out"
magick meadow-stone-ring-front.png -crop 894x550+0+0 +repage work/sky.png
magick native-guide.png -crop 894x568+0+550 +repage work/ground.png
magick work/sky.png work/ground.png -append +repage work/base.png
magick native-guide.png -crop 840x525+27+565 +repage work/entry-1.png
magick work/entry-1.png -resize 96% work/input-1.png
```

The following four edits used the built-in ImageGen tool with one opaque input each. The first three used 806 × 504 crops. The final pass used a 576 × 360 crop. All four outputs measured 1586 × 992. Check the fit of the selections before applying them to a new generation.

### Clear the grounds

Use `work/input-1.png` as the edit target. Save the result to `work/raw-1.png`.

```text
Use case: precise-object-edit. The sole input is the edit target, a close crop of the foreground of an existing native game capture. Preserve its exact 8:5 landscape framing, scale and orthographic view. Only change the faint broken strip of trodden dirt leading up the middle of the meadow to the central low chipped stone plinth.

Join up the worn sections of this same narrow footpath. Keep the exposed dirt subdued dusty earthy umber, slightly darker, with a little old moss, irregularly frayed edges, subtle ruts and wisps of flattened grass. The meandering strip of dirt should be barely one person's width, about HALF the opening between the fallen stone on the left and the broken stump on the right, and about one fifth the width of the plinth. Leave plenty of yellow-green turf either side. Trace the existing track, from its original point on the lower grass edge up to the middle of the plinth's front lip. Clear the small weeds in the path. Do not widen the path into a fan or an apron. No pale ribbon, road, gravel, pavers, pebbles, added objects, text or markings.

Keep everything else exactly as in the original, INCLUDING the very low, chipped, faceted bare central plinth with the distinctive double peak along its back edge, BOTH low foreground fragments still lying in grass, all six taller standing stones including the partially visible ones, the side shrubs and yellow-green grass. Keep fine dark ink contours, chunky native low-poly geometry, high warm sunlight from the left, mottled surfaces. Same edge-to-edge crop, no borders.
```

Keep a narrow strip below the lip of the plinth. The native background colour clips the lower end to the meadow silhouette.

```sh
magick work/raw-1.png -resize 840x525! work/scaled-1.png
magick work/entry-1.png -fill white -opaque '#ccdbd4' -fill black +opaque white -negate work/meadow.png
magick work/entry-1.png -crop 128x307+347+199 +repage -alpha set -channel alpha -evaluate set 100% +channel -alpha extract -shave 11x8 -bordercolor black -border 11x8 -blur 0x7 -level 7%,90% -gravity northwest -background black -extent 840x525-347-199 work/narrow.png
magick work/narrow.png work/meadow.png -compose multiply -composite work/path-mask.png
magick work/entry-1.png work/scaled-1.png work/path-mask.png -alpha off -compose over -composite work/entry-2.png
magick work/base.png work/entry-2.png -geometry +27+565 -compose over -composite work/stage-1.png
magick work/entry-2.png -resize 96% work/input-2.png
```

### Raise the fallen stones

Use `work/input-2.png` as the edit target. Save the result to `work/raw-2.png`. Keep the left upright from this pass.

```text
Use case: precise-object-edit. Image 1 is the sole edit target, a close foreground crop of a native game render. Keep exactly this 8:5 landscape framing, orthographic camera, light and scale. Restore ONLY the two short broken entrance stones flanking the skinny dirt trail in the foreground. Preserve the wide empty entrance. Every other stone, grass and bush stays put, the tall flanking stones on the sides remain MUCH taller, the low bare plinth and path untouched. Never crop or zoom.

LEFT of the footpath raise the fallen mossy ochre stone onto its end as a single short, narrow, strongly faceted, heavy, weather-beaten standing stone. A ragged pitched crown drops steeply from the upper left to a large missing chunk on the right, one deep bite out of the side. Splash of original olive moss and three small ochre cross-shaped lichens. Its foot is still at 31% of the width, 74% down the image. Its very highest tip is just below the plinth bottom, about 42% down the image. No slab remains lying down.

RIGHT of the footpath extend the original snapped stump upward just a little, into a markedly SHORTER and BROADER asymmetrical irregular stone with a blunt sloping top and a chipped-off low left shoulder. Keep its original footprint, the base 65% across, 72% down this image. The tip is about 47% down. Its original rump should be recognizable. A speck or two of old ochre lichen.

Give each short stone a SINGLE irregular subtle unlit fracture where the parts were joined. A steep, stepped, tapered fissure in the face. The left crack starts at the lower left and dies out half way up the face. The right crack runs down from one damaged shoulder. No horizontal lines, no belts, no straps, no bright seams, no plinths under these stones. Strongly unlike crowns and silhouettes. Keep planted with the same small tufts and contact shadow, distinct from all neighbours. Exactly two short uprights in place of the two fragments, nowhere near as tall as the existing pair at the outer edges of this image.

Match the original warm high sunlight and the broad bevels of the existing stones, fine dark ink silhouettes, chunky polygonal faces, mottled mineral texture, grass and cube foliage. No additions elsewhere, captions, labels or borders.
```

```sh
magick work/raw-2.png -resize 840x525! work/scaled-2.png
magick work/scaled-2.png -resize 96% work/input-2b.png
```

Use `work/input-2b.png` as the edit target. Save the result to `work/raw-2b.png`. Keep the right upright from this pass.

```text
Use case: precise-object-edit. Image 1 is the sole edit target. Only adjust the ONE short, broad, low, flat-topped stone immediately RIGHT of the dirt trail in the foreground. Preserve the exact 8:5 landscape framing, orthographic camera, light and scale. Give this right foreground stone a more upright silhouette by making it one third taller without making it wider. Maintain the exact position of its foot on the ground, at the edge of the little leafy bush. Its highest tip should reach just slightly below the highest tip of the short pointed stone on the other side of the path. Keep the distinctive uneven, blunt, worn sloping top with a deep chipped-out nick and low broken shelf on the left. Keep it broader and shorter than the stone on the other side. Turn its one tapered dark fissure so that it descends from the broken left shoulder downward to the right, across part of the face at a steep irregular angle. Just one weathered fracture, no belt or graphic line.

Keep the little tufts, ochre lichen marks, mottled sandstone and the heavy, broad chisel facets of the other uprights. Keep EVERYTHING else in this game art unchanged. The pointed stone on the left of the dirt trail is perfect. Do not touch any of the other stones including the big outer pair or low bare plinth. Keep the narrow path, shrubs, grass, warm high sunlight and shadows. No other changes, no additions, no captions or borders.
```

For modelling, use heights of 15.5 units on the left and 12–13 on the right. Measure from ground level in the model. Leave the centre open. The final pass below fills these two diagonal fractures. Keep the mortar and staples non-emissive.

```sh
magick work/raw-2b.png -resize 840x525! work/scaled-2b.png
magick work/entry-1.png -crop 205x222+160+201 +repage -alpha set -channel alpha -evaluate set 100% +channel -alpha extract -shave 10x10 -bordercolor black -border 10x10 -blur 0x5 -level 7%,90% -gravity northwest -background black -extent 840x525-160-201 work/left.png
magick work/entry-1.png -crop 170x188+446+220 +repage -alpha set -channel alpha -evaluate set 100% +channel -alpha extract -shave 10x10 -bordercolor black -border 10x10 -blur 0x5 -level 7%,90% -gravity northwest -background black -extent 840x525-446-220 work/right.png
magick work/entry-2.png work/scaled-2.png work/left.png -alpha off -compose over -composite work/raised-left.png
magick work/raised-left.png work/scaled-2b.png work/right.png -alpha off -compose over -composite work/raised-both.png
magick work/stage-1.png work/raised-both.png -geometry +27+565 -compose over -composite work/stage-2.png
```

### Align the capstones

Reuse the raised stones over the full guide. The only changes from panel two are the lintels and their existing wisps. Copying the upper part directly from the guide preserves the different angles of the two lintels in the 30° map view.

```sh
magick native-guide.png work/raised-both.png -geometry +27+565 -compose over -composite work/stage-3.png
magick work/stage-1.png -crop 576x360+128+718 +repage work/input-grounds.png
magick work/stage-2.png -crop 576x360+128+718 +repage work/input-mending.png
```

### Mend the entrance

Use only `work/input-mending.png` as the edit target. Save the result to `work/raw-mending.png`. Keep the corresponding crop from panel one for the grounds.

```text
Use case: precise-object-edit. Image 1 is the only edit target, a close foreground crop of Roadfolk native game art. Lock this exact 8:5 landscape framing, orthographic camera, sunlight, scale, lighting and silhouettes. Only paint the following tiny repairs into the image.

Each of the two short asymmetric entrance stones in front has ONE visible dark diagonal crack in its face. Repair BOTH cracks in place along their EXACT EXISTING paths. On the left pointed stone the short crack rises from lower left to upper right in the bottom third. On the right blunt stone it descends from the little chipped left shoulder to the lower right. Replace each black gap completely with a narrow, flush, neatly fitted winding seam of pale buff limestone mortar, matte, weathered, lighter than the surrounding brown stone. Give the seam readable width, like the existing crack. Let the old zigzag read in light warm sand with no remaining black gap. Show exactly TWO small, distinct, sturdy dark forged bronze repair staples bridging each seam, FOUR staples in total. Each staple looks like a short flat metal bar set perpendicular across the join with a small dark square head at each end, well separated along the seam, easy to spot, hand-forged, discreet and functional. The two left staples tilt down to the right, the two right staples tilt up to the right. No belts, horizontal bands, runes, lacing, threads, glow, gold lightning, loose shards or new cracks. Mottle the lowest quarter of the right-hand stone with a trace of darker old soil where it was buried, feathered and uneven.

Keep the narrow continuous middle footpath in exactly the same place, with the same gentle bends. Widen its existing worn dirt by about one third. Break up both edges of the path a little with tiny irregular tongues of soil between blades of trampled turf. Keep the muted warm earthy brown and weathered look. No pavement, pebbles, gravel or hard edges.

Preserve EVERYTHING else, especially each existing stone's precise shape, height, angle, facets, colour, dark ink outline, lichen crosses, shadows and surrounding grass. Keep the chipped plinth along the top edge, both partial standing stones on the sides, shrubs, tufts and meadow silhouette fixed. No text or border.
```

Take only the joins and the stain from the new faces. The generated track was too wide, so the horizontal scale of the strip drops to 80% before it blends over the original at 67% opacity. Clip it against both meadow edges to keep the silhouette clean. The full foreground in panels two and three comes from one composite.

```sh
magick work/raw-mending.png -resize 576x360! work/fitted.png

# Feather a rectangular crop, then set the rest of the selection to black.
selection() {
    magick work/input-mending.png -crop "$1+$2+$3" +repage -alpha set -channel alpha -evaluate set 100% +channel -alpha extract \
        -shave "$4" -bordercolor black -border "$4" -blur "0x$5" -level 7%,90% \
        -gravity northwest -background black -extent "576x360-$2-$3" "work/$6.png"
}
selection 48x64 112 149 4x4 2 left-join
selection 85x83 388 134 3x2 1.75 right-join
selection 120x45 375 173 6x6 4 soil
magick work/left-join.png work/right-join.png work/soil.png -evaluate-sequence max work/mends.png

# Reduce the width of the generated strip around its original centre.
magick work/fitted.png -crop 180x360+220+0 +repage -resize 144x360! -gravity northwest -background black -extent 576x360-238+0 work/worn.png
selection 116x314 252 46 12x5 4 trail
magick work/input-mending.png -fill white -opaque '#ccdbd4' -fill black +opaque white -negate work/meadow.png
magick work/worn.png -fuzz 25% -fill white -opaque '#ccdbd4' -fuzz 0% -fill black +opaque white -negate -morphology Erode Diamond:1 -blur 0x1 work/worn-meadow.png
magick work/trail.png work/meadow.png work/worn-meadow.png -evaluate-sequence min -evaluate multiply 0.67 work/wear.png
magick work/input-grounds.png work/worn.png work/wear.png -alpha off -compose over -composite work/cleared.png
magick work/input-mending.png work/worn.png work/wear.png -alpha off -compose over -composite work/raised.png
magick work/raised.png work/fitted.png work/mends.png -alpha off -compose over -composite work/mended.png

magick work/stage-1.png work/cleared.png -geometry +128+718 -compose over -composite painting-1.png
magick work/stage-2.png work/mended.png -geometry +128+718 -compose over -composite painting-2.png
magick work/stage-3.png work/mended.png -geometry +128+718 -compose over -composite painting-3.png
magick painting-1.png painting-2.png painting-3.png +append +repage meadow-stone-ring-front-paintover-restoration.png
magick meadow-stone-ring-front-paintover-restoration.png -resize 1140x approved.png
magick meadow-stone-ring-front-paintover-restoration.png -resize 1072x work/triptych.png
magick painting-2.png -crop 625x312+118+742 +repage work/entry-check.png
```

### Checks

Each comparison should report zero changed pixels. Run the first seven from either output directory. They check the original upper views, the exposed plinth, the full upper guide including its wisps, the shared foreground in panels two and three and the centre of the trail in panels one and two.

```sh
magick compare -metric AE 'painting-1.png[894x670+0+0]' 'meadow-stone-ring-front.png[894x670+0+0]' null:
magick compare -metric AE 'painting-2.png[894x670+0+0]' 'meadow-stone-ring-front.png[894x670+0+0]' null:
magick compare -metric AE 'painting-1.png[894x214+0+550]' 'native-guide.png[894x214+0+550]' null:
magick compare -metric AE 'painting-2.png[894x214+0+550]' 'native-guide.png[894x214+0+550]' null:
magick compare -metric AE 'painting-3.png[894x764+0+0]' 'native-guide.png[894x764+0+0]' null:
magick compare -metric AE 'painting-2.png[894x710+0+408]' 'painting-3.png[894x710+0+408]' null:
magick compare -metric AE 'painting-1.png[83x314+392+764]' 'painting-2.png[83x314+392+764]' null:
```

For a fresh study, also check both fallen stones in the first panel. The loop verifies that every change in the final pass falls inside its selection.

```sh
magick compare -metric AE 'painting-1.png[124x132+252+836]' 'work/stage-1.png[124x132+252+836]' null:
magick compare -metric AE 'painting-1.png[118x132+497+836]' 'work/stage-1.png[118x132+497+836]' null:
magick work/mends.png work/wear.png -evaluate-sequence max work/mask.png
for n in 1 2 3; do
    mask=work/mask.png
    if [ "$n" = 1 ]; then mask=work/wear.png; fi
    magick "$mask" -threshold 0 -gravity northwest -background black -extent 894x1118-128-718 work/allowed.png
    magick "work/stage-$n.png" "painting-$n.png" work/allowed.png -alpha off -compose over -composite work/within.png
    magick compare -metric AE "painting-$n.png" work/within.png null:
done
```
