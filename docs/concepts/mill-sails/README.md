# Mill sails and light on thin surfaces

Each picture shows the previous version on the left and the current one on the right, at the
same camera and tick (seed 7).

- [Close up](close.png) and [from the side](side.png)
- In the settlement at [noon](walk-noon.png) and in the [evening](walk-evening.png), and [turning](turning.mp4)
- [On the map](map.png) at zoom 2.8
- [Grain against the sun](grain-light.png), with the crop's shape unchanged

**Cloth.** The painted sail is laced to its frame at each crossbar and draws in between them.
`sailcloth` in `pkg/live3d/mill_rotor.blood` models that outline, one panel per pair of bars, and
each panel bellies forward. The crossbars lie behind the painted seams, with rope round the stock
and the outer rail. `sailcloth_uv` follows the painted hems. It used to reach the middle of the
painted frame, so every panel carried a second timber and a strip of the meadow behind it. A test
in `pkg/bake/bake_tests.blood` samples `linen.png` across each panel to keep it on the cloth.

**Light.** In the walk, sunlight on a thin surface and sunlight coming through it added up past
white. Each colour channel was then cut off on its own: red first, then green, so the painted
peach linen `(250, 205, 165)` came out lemon and ripe wheat pure yellow. `pkg/walk/shade.blood`
and `web/gpu/walk.wgsl` now ease the three channels down together, back to the material's own
hue and a little creamier, and hold them below white again after the final grade. This covers everything marked `live3d.WALK_THIN`: sailcloth, grain
and flags.

A first version kept the flat cloth and cropped the texture to its middle. A blind review
preferred the old sails to it: they had the painting's curved hems and lashings.
