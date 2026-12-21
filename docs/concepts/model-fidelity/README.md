# Shared building parts

This pass rebuilt the parts that repeat across the buildings. Compare each model before and
after [on foot](walk.png), [beside its painting](map.png) and [in the settlement](gameplay.png).

- **Chimneys:** bonded blocks and a hollow rim, as the paintings lay them.
- **Leaves:** overlapping broad leaves on a dark heart. Spheres read as peas from every distance.
- **Copper:** the still carries painted reflections (`burnish` in `brewery.rs`). The renderer
  gives metal one small glint, and plain copper beneath it looks like fired clay.
- **Antlers:** the tines stand up off the beam. Along it, they hide behind it on the map.
- **Openings:** an open shed takes `kit::shed_window`. The furnished room behind an ordinary
  window shows up inside the shed as a floating box.
- **Flicker:** two faces in one plane shimmer. Let a post, frame or board stand a hair proud of
  the wall it meets, or stop short inside the board that covers its end.

Reproduce a view with
`cargo run --release -p roadfolk -- --walk-lineup target/walk-lineup --kinds Hunter,Brewery --seed 7`
and `--lineup --kinds Hunter --zoom 6`.
