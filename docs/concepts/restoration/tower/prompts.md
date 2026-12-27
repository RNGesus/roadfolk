# Watchtower restoration studies

[Unrestored model](highland-watchtower-front.png) · [Paintovers for stages one, two and three](highland-watchtower-front-paintover-restoration.png)

The starting image comes from the right half of the native lineup on the original
tower. Capture it without a stage selector.

```sh
target/release/roadfolk --walk-lineup target/tower-base --ruins watchtower --seed 7 --size 1800x1600
magick target/tower-base/ruin-highland-watchtower.png -crop 898x1560+902+40 +repage highland-watchtower-front.png
```

The first image generation pass supplied the entrance and wall repair targets. Its final
panel had too little daylight beneath the crown and changed the parapet. The second pass
uses the middle panel as its base with extra sky above it. The comparison keeps the two
accepted panels and the new crown. The standing tower and island in the last two panels
have identical pixels. At the target scale, the reassembled stone spans 281 pixels and
the lookout spans 283. There are 50 clear rows above the parapet.

## First paintover prompt

```text
Use case: precise-object-edit. Make one wide 16:9 progression paintover for a stylized 3D game artist. The attached native game render is the locked base. Duplicate it three times horizontally on its own continuous flat pale grey-green background. Each third shows one complete island and the entire full-height watchtower, at identical large scale, camera pitch and orientation. Align the feet and the lookout slits. Leave a small margin around each. No lettering, no captions or borders.

Match this exact impossibly tall tapered square tower throughout. Preserve the huge unbroken planes of weathered dark warm basalt, fine brown-ink contour, small chipped bevels and subtle stone grain, left face in warm sunlight, right face dark. Keep the two deep horizontal black slits, the long luminous cyan vertical mineral seam inset beside the front corner and its dark banks unchanged. Preserve the speckled grassy shelf, the rocky footprint, golden olive leaf cubes and rough sunny crags. Paint only these cumulative repairs, ordered left to right.

LEFT, first intervention only. Clear the entrance path of weeds and rubble. Fit a short flight of three broad, slightly uneven worn stone steps running down-left to the dirt track. Keep that small dark rectangular entrance open. Shore it with chunky hand-set jamb blocks and one projecting heavy lintel. Tooth a few lighter warm quarried stones into the old base at the door. Everything above the plinth is still broken EXACTLY as in the reference, including the long diagonal split in the right shaft face, the ragged deck and two separate flying stone fragments.

MIDDLE, keep the repaired door and stairs. Mend the diagonal fracture in the shaded right shaft wall with a visible stair-stepping run of close-fitting irregular paler basalt inserts following the old break, bedded flush into the dark stone. Pin the edges with two large inset, dark iron dovetail butterfly keys with warm burnished bronze edges, like bow-tie masonry cramps bridging the joint. Carry a smaller matching patch onto the lit face, keeping clear of the cyan slit. Most of the old monolith stays exposed. Keep the same broken deck, big hovering shard and tiny free chip as on the left.

RIGHT, keep all those repairs. Reassemble the two flying fragments with their missing pieces into ONE substantial broad square basalt crown slab, hovering level directly above the lookout. Span the full tower width. A crisp wide gap of background daylight visibly separates it from the old broken deck and parapet below. Retain the facets, some fitted diagonally cracked joints, worn edges and sparse grass in its seams. No detached chip remains. Keep the original total height.

Use the reference's restrained flat-shaded 3D vocabulary. No scaffolds, no workers, no decorative roof or medieval castle, no extra glow, mist, text, ornament or framing. Keep this old ruin visibly mended and weathered.

```

## Crown paintover prompt

```text
Use case: precise-object-edit. Image 1 is the locked stage-two game render, a 524 by 1100 portrait. Edit ONLY the two floating stones in the empty sky. Replace that pair by one whole reassembled, hovering rock crown centered high over the standing tower. One single vertical panel, no text. Preserve the existing tower and island exactly where they are, the exact original camera and projected scale, especially the tall staircase of stone parapet blocks on the upper left and every existing weathered broken deck stone. Keep the two dark slit windows, two iron butterfly keys, fitted repair stones, cyan mineral seam, doorway, stairs, all grass, bushes and rocks untouched.

The new levitating stone must be ENTIRELY above the old levitating stones. Put the new crown in the empty pale mint headroom, from about x=117 to 400, y=33 to 219 in this image. Erase the two floating originals completely. Leave a conspicuous stripe of empty pale mint sky at least half the width of one dark lookout window between the LOWEST edge of the flying rock and the very HIGHEST point of the old raised parapet. Do not cut down, lower or reshape any standing masonry for this.

Design a single substantial, jagged asymmetric chunk of ancient brown basalt, approximately the lookout width. Its old angular wedge is locked into the other half of a roughly square broken mass and its formerly loose chip fits neatly into a weathered upper corner. Carry the original wedge outline as an oblique fitted seam across the broad uneven upper planes. Two or three fine fitted zigzag joints traverse the different facets. Stepped chipped silhouette with a slightly taller broken ridge off-centre, clipped eroded corners, a distinctly thicker end, two dark underside facets converging to a short worn heel. A few sparse tufts of olive grass sprout from the cracks. No detached chips. No flat lid, polished tile, cap pyramid, roof or neat symmetric silhouette. Match the rest of the image exactly in materials and rendering, warm left face, shaded right face, low-poly chunky facets, worn bright bevels, subtle grain, thin dark brown ink contours. Uniform pale grey-green background. Keep everything below the flying stones intact.
```
