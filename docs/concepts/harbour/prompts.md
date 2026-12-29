# Buildable Harbour

## harbour-front.png

Original hand-painted game asset design, single compact medieval village HARBOUR cargo landing, an early 90s evocative painted strategy game building sprite rendered as a sumptuous gouache miniature. A clean orthographic three-quarter view from 45 degrees around, elevated 30 degrees. Isolated transparent background. Square composition. Entire subject uncropped on a tiny square dry platform of honey oak deck boards on a low dark timber sill. There is NO pier extension, water, boat, people, flag, ground scenery, text or UI. Visually unmistakable small harbourside goods-handling station. Dominant silhouette on the LEFT is a single tall stout dark oak cargo crane with a vertical mast, rising diagonally outwards to the upper left a thick warm wooden jib on a triangular knee brace, thick straw rope from masthead to pulley wheel at the tip, then straight down suspending a single small slatted wood cargo crate in a rope sling just above the deck. A wooden winch wheel on the post. Two vermilion band wraps on mast head. Beside it on the RIGHT is a little open-sided timber shelter over half the deck on four dark posts, triangular truss and a chunky gabled roof of rows of bevelled blue slate shingles with bright sky-blue lit edges, ridge runs away to upper right. No walls. A single prominent ivory ship anchor emblem on dark wood on the triangular gable end. A barrel and a box under the roof, 4 low stout mooring posts at deck corners with tan rope wraps. Leave open space. Highly legible large shapes with chunky bevels, soft ink contour edges and crisp little highlights. Rich sienna deep brown shadows under eaves, bold warm golden sun from viewer left, muted iron hardware. Warm carved wooden toy proportions, visible end grain, irregular plank tones, painterly brushwork, crisp cutout. No effects.

## Modelling notes

Roadfolk uses one facing for each ordinary building in both views. The buildable Harbour can have its flag on any dry side. The crane lifts over an 11.6-unit square deck. Two of the four mooring posts move in from the painted corners to leave the east and west road approaches clear. The crate hangs higher for the same reason. The roof has two matching anchor badges so its trade is visible from either end. The stand-in boats in the captures belong to the shipping and sailing features.

The slate gable rises from 7.3 units at the eaves, just under the kit's 8-unit cottage eaves. The 13.72-unit mast stands above it. The handwheel faces out along the jib so its six handles clear the bay posts. The kit supplies plank, oak, dark wood, slate, sackcloth rope and bone. The only red is on the mast.

## Capture key

- [Painting and model](harbour-lineup.png) pairs the front concept with the first frame of the native turntable. [Quarter turns](harbour-turns.png) use frames 0, 3, 6 and 9 of a 12-frame turn at 800 × 720.
- [Map at 2.8×](harbour-gameplay.png) and [land and water](harbour-walk.png) compare the stand-in at 2cce828c on the left with the new model on the right. The walk cameras are 23 units south and north of the building, looking back at it from land and from the boat.
- [Flag positions](harbour-flags.png) shows the six possible entrances clockwise from east. Each example uses an existing dry flag and a completed building in a separate preview.
- [Shipping and walk](harbour.mp4) follows a delivery across the inlet, then walks an arc around the Harbour. The crane and its load are static.

The native scene uses `--seed 2 --dig-stage 3,4` with an in-memory save. Connect headquarters to flag 400 and a water route from 400 to 405. Place the Harbour at 399, let it finish, then connect a woodcutter at 408 to flag 405 to request the shipment. Both comparison runs use the same commands and camera positions.
