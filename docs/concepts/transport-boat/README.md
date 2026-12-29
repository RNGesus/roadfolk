# Transport ferry

The working boat in [#220](https://github.com/RNGesus/roadfolk/issues/220) has two blunt, raised ends. It can reverse without turning. Red bands cross the mooring decks and continue down the planking. Between them the low floor gives one ware or one standing recruit a clear silhouette.

[Painting](ferry-front.png) · [Painting and model](lineup.png) · [Map](gameplay.png) · [At the flags](shore.png) · [Close views](closeup.png) · [Underway](underway.png) · [Crossing video](crossing.mp4)

## Reading the captures

The left column shows the stand-in at `2cce828c`. The right uses the same camera and simulation tick. The map is at 2.8×. The close sheet includes an 8× inspection view. On foot the camera is at walking eye height, including fixed review positions over water. The underway sheet shows the stand-in, the ferry at the same distance and a closer angle. Its columns show freight, the empty return and a recruit.

The [coal study](load-study.png) is a separate, frozen rendering fixture. It substitutes coal for the plank and samples the two diagonal bearings by changing the middle pair of water nodes without advancing the simulation. The other captures follow actual orders.

## Native setup

Use seed 2, restored harbour light (`--dig-stage 3,4`), a 1200×800 headless GPU stage and an in-memory save store. Build a road from the headquarters flag to (16,6), then a water route to (21,6). Capture the third plank and tick 250 of construction. At world tick 9000 place a woodcutter at (24,6) and connect its flag to (21,6).

For a loaded trip take the first frame with the carrier holding a good, then at 15 and 1 ticks left. Repeat for a sailing job with a passenger. Capture the intervening empty trip with 15 ticks left. The video pairs the map at 3.5× with the moving walk camera at the same ticks. It joins three 45-frame trips at 30 fps, skipping waits and repeated deliveries.

## Model

The hull spans about 9.6 by 4.5 walk units, just over half a tile long. The deck is 0.84 units above water, with 1.43-unit rails and 2.36-unit posts. Four boards fill the floor as planks arrive. The frames, upper sides and fittings follow construction progress. The walk shares one lit mesh and ink outline per stage. The map thickens the outlines and enlarges the rope collars for play scale.

The ferry and its load share a position along the route. The map allows for the painted beach. The walk uses the bank height and water plane. Boarding and unloading follow the simulation's handoff at the flag. There is no separate animation between land and deck.
