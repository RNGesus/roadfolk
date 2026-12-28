# Isometric models

All functions use the `bake` namespace. The frontend owns its map textures, submits the draws and controls the loading budget. Use one `platform.Context` throughout the lifetime of a bank or mill renderer.

## Loading and uploads

1. Create `ModelBank.new(mut ctx)?` and call `bank.queue_for_world(world)`. This selects the world's HQ size, queues all map buildings except the live mill, requests the three portals and the world's ruins, then queues nature and animals. Repeated requests reuse completed and pending entries. `queue_all_buildings(size)` selects and queues just the building group. Use `want_ruins(world)` for later landmarks.
2. Between frontend passes call `bank.step(mut ctx, budget)?`. A unit of work is one Baker step. The result is true while work remains. For captures, `bank.finish_baking(mut ctx)?` drains the same queue. `progress()` counts completed and requested models, including floating parts separately.
3. For each key in `bank.take_ready()`, borrow `bank.get(key)` and upload the base and each frame under that key. The notification drain leaves CPU data intact. The RGBA images have straight alpha, top row first. Pose frames reuse the base dimensions, anchor and ground projection. Upload each available surface map and the base `shadow` using the sunlight package's format. Nature and floating parts use silhouette shadows.
4. Call `bank.destroy(mut ctx)` when done. Frontend uploads have their own lifetime.

For a frontend with persistent storage, `bank.step_with_buildings(mut ctx, budget, load, keep)`
uses the same queue. `load(key)` can supply a complete building sprite before
the first GPU step. A hit costs one budget unit and produces the usual ready
notification. On a miss, `keep(key, sprite)` receives the finished bake
after a check for deferred GPU errors. A failed check leaves the key pending.
The callbacks run only for buildings and castles. Once a job starts it runs
to completion even if another process supplies its sprite.
`bank.step_with_sprites` also calls the same callbacks for `Nature` keys;
these sprites have no surface map or separate ground shadow.

Use `building_key(kind, world.hq_size())` to identify a map building. Both HQ keys can coexist. `building(kind)` selects the currently requested size. For an animated pose use `sprite.frame_index(phase)`. The restoration tool has a single scaffold icon. The project itself is part of the landmark.

Nature keys use the indices from `live3d.tree`, `stones`, `SOIL` and `field`. The corresponding bank lookups are `tree`, `stone_heap`, `soil` and `wheat`. Use `animal_key(animal, facing)` with `HerdAnimal` and `live3d.pose_of(frame)` for the stride index. A missing stride index means the base image.

Use `portal_key(art)` for `.Arch`, `.Oval` and `.Dormant`. For landmarks use `ruin_key(world, ruin)`, then `bank.ruin(key)` for the body, `bank.ruin_effects(key)` for dots and motion, and `bank.ruin(key, .Some(i))` for each floating part. Its anchor may be outside the image.

## Drawing

`sprite.place(node, zoom)` and `bank.preview(kind, node, zoom)` align the origin with the screen-space node. Sort on `ground`. Use `footprint(world, kind, node_id)` for occupied nodes and validity. `bank.icon(kind, corner, room)` fits the full image into a palette slot. Both helpers return no placement for a pending bake. Mill placement is always available and uses the live texture.

Supply the bytes of `assets/buildings/mill3d/linen.png` to `MillRenderer.new(mut ctx, linen_png)?`. Call `mill.render(mut ctx, node, zoom, sail_angle, light, condition)?` with radians, a `sunlight.Light` and optional material condition. The frame exposes a resolved white ground mask and a resolved body with separate placements. Apply the frame's dusk tint to the body. Both textures have their bottom row first and MSAA edge colours are premultiplied. Flip V for a top-down quad. Flush each composite before rendering another mill or resizing. The next render reuses the targets. Rebind the frontend pass and its GPU state after baking or drawing the mill. Use `mill_apron()` for the static underlay and `mill_approach(node, zoom, flag)` for the entrance path. Call `mill.destroy(mut ctx)` at shutdown.

A change to the supply yard's stage requests a new `RuinKey`. Call `want_ruins(world)`
again after a project starts or finishes. Use `key.available` to display the last complete
set of stone and floating pieces during a bake. Once the queue drains,
`retire_ruins(world)` returns obsolete keys so the uploader can reuse their atlas slots.
