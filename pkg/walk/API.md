# Walk integration

All files use `namespace walk`. The package needs no host or GPU capabilities. From the Blood workspace, run `blood map --sig pkg/walk` for current signatures.

## World and camera

- Cache `looks(map, regions)` and `meshes(map, palette)` per map. Land and water are separate indexed `Mesh` values with `scene.SceneLitVertex` vertices and `u32` triangle indices. Walk units are Z-up, east is +X and north is +Y.
- `point` gives the visual node before the water bed is lowered. Inland heights ease toward the six neighbours. Each triangle has two cubic samples on each edge and a centre sample. Shore triangles keep their original planes. `face` still gives coarse weights for tile ownership.
- `surface(map, xy)` returns the nearest node and the height on the drawn facet. `surface_at(map, x, y)` adds a smooth normal shared with `ground_vertex`, which fades a colour into the painted terrain. Interpolate moving positions in XY and sample the height there. Use `water`, `grounded`, `ground_vertex`, `sunk`, `rim`, `footing` and `base` for placement.
- `Camera.facing(eye, aim, size, fov)` is a free camera for films. Set it as `FrameInput.camera` to draw the scene from there instead of through the eyes of the player.
- Create `Obstacles.new(world)` once per map. Call `obstacles.refresh(world, height)` when building footprints, progress or model availability change. Supply finished model heights by building kind. The unloaded fallback is 12. The four entries in `rocks` can be replaced using `rock_extent(variants)` per cut. `ruin_place` returns the origin and yaw, `ruin_circles` gives model-space circles and `obstacles.ruins` holds their world-space transforms.
- `Walk.enter(world, regions, obstacles, node_positions, map_camera)` starts at the map focus. `WalkPose.enter` takes a node directly. Send `Input` and elapsed seconds to `Walk.input` once per frame. Its result identifies a right click. The stored yaw, pitch and `landmark_views` pitches are radians. The `circle` and `look_up` commands take degrees. `look_at` accepts a world-space 3D target.
- For ordered pointer events, call `Walk.look(input)` on right press, movement and release. It identifies a right click immediately without advancing time. Pass only the current `mouse` and `held` state alongside the keys in the frame's `Walk.input`.
- `pose.camera(map, viewport_size)` provides `matrix()`, `ray`, `pick`, `project`, `screen_positions` and `agent_positions`. Clipped points return `None`. `pose.sighted_ruin` is read-only. After the simulation accepts a discovery, call `walk.show_found(node)`. Draw the optional `Notice.banner` and `Found.banner` using their screen Y, alpha, title and subtitle.
- Reuse `pose.walk_grid(map, obstacles)` for `routes`, `landmark_views`, `build_sites`, `road_targets`, `flag_sites` and `open_flag_sites` within one observation. Use `world.flag_dijkstra(world.hq_flag()).dist` for linked flags. The shared road length and room queries remain in `sim.pods`.

## Lighting and drawing

- Keep the original `live3d.Geo` for each pose. `hull(geo, least, width, keep)` reads its part IDs. Draw the shell with front faces culled. `clear` makes an unoccluded copy. `bake_occlusion(geo, suns)` returns scenery lighting with fractional shade under the grain. Use a single model-space sun or `suns_round(8)` for arbitrarily turned models.
- The walk shares one 1536 × 1536 depth map between the woodland shrines and harbour lights. Only the nearest visible one within 205 world units casts. Its moving crystal and ink outlines stay out of the map. The native GLES and browser WebGPU hosts share this pass. Draw opaque parts to RG and ivy and leafy shrubs to BA, clearing depth between them. The filter compares both depths at each tap. A foliage-only hit passes a quarter of direct sunlight. The stone, wood and leaf shaders still supply their painted colours and sky fill.
- Within 100 world units, the opaque ruin body fills camera depth before the colour pass. Both passes use the same vertex shader and invariant clip position. This lets the GPU skip shadow filtering behind the visible stone. The extra draw is independent of the cached sun map.
- The map follows the sun and the current restoration mesh. At night, in portraits and on the settlement map the pass is idle. On level terrain the shrine cast fits inside four tile steps. The taller harbour light can reach into the fifth. All receivers fade from four to five steps from the ruin origin. The projected depth of a distant receiver can exceed the caster volume, so clamp its depth for comparison and keep empty texels open.
- Walk trees keep their individual rotations. `tree_trace` samples six bearings at two sun elevations. Each base-three digit in `nw / 16` represents blocked, filtered or open light. The four low bits hold the grain. This leaves both leaf UV coordinates free for the painted edge treatment. For `Lighting.Tree`, pass `Condition` unchanged. It contains two bearing divisors and the weights for blending bearings and elevations.
- A tree shadow atlas stores eight bearings at each of two elevations. The cast projections align with the sun so that the shadow rotates with daylight. Contact stays in tree coordinates. Only wood casts full shade. Leaves and the oak's green core transmit a quarter of direct light, even when several leaf boxes in the same crown overlap. `tree_light.blood` builds terrain receivers with the same scale, yaw and sunken base as the mesh.
- Upload each entry of `Models.tree_shades` as one row of the walk's `TreeSheet` (width `sunlight.WIDTH`, height `TREE_ROWS * sunlight.SIDE`). Bind the same sheet as `Texture` with that `TreeRow` for the tree's ground shadow. The walk uses `WalkFrame.grove_uniforms` for each tree and building, including yards. For world-space foundations use `InstanceParams.footing` as the receiver origin instead of the model translation. Only the raised cap (grain −3) and stone sides (−2) take that cast; the flat apron and path (−1) keep the terrain projection. It selects nearby casters from the ground shadow list, not the visible trunks. The model shader samples the same projections at the fragment's height on the down-sun side of the trunk plane; this approximates depth rather than tracing individual branches. Overlaps take the strongest shade, not a product. Self-lighting, root contact and night lighting stay separate.
- Walk stone heaps use a fixed grid in model space across quarry stages. For larger stone triangles, `stone_trace` samples seven points inside each face and fits a softened sky and sun gradient to the original vertices. Split vertices with the same position and approximate normal share the result. Sample all 17 sun directions once. The granite vertex shader interpolates the adjacent samples for the current time. As with masonry, fitted faces store three bit planes across `nw`, `u` and `v`. Soil, chips and grass keep their UVs and use ordinary corner masks. Synchronous and incremental builds use the same pass.
- For architecture use `bake_building(geo)` or create `Trace.building(geo)`, call `trace.step(geo)` with that same pose until true, then take `Trace.finish(move trace)`. Keep the old mesh visible during tracing. The building shader reads 17 sunlight bits above the material in `nw`. Smoothed stone and plaster also use UV for the two higher bit planes. Upload each output mesh unchanged.
- `scene_vertex()` and `scene_fragment()` compose the shared GLSL for terrain, roads, billboards, models and ink. Bind a white texture for untextured draws. Use byte colours in the 0–255 range. `uniforms(view, instance)` packs Projection, Model and the ten `INSTANCE_UNIFORMS` in order. Use the supplied `Lighting` value to distinguish open surfaces, ordinary scenery, buildings, granite, trees and the nearest shadow-casting ruin.
- Draw a full-screen clip-space quad with `SKY_VERTEX`, `SKY_FRAGMENT`, the light phase and `horizon(pitch)`. Building and quarry shadow atlases use `shade_mesh`, `shade_bank`, `SHADE_VERTEX` and `shade_fragment()` with alpha blending. Scale the atlas half extent by the model scale. A quarry uses `NATURE_SCALE` on terrain, with the same sunken origin as the crag. Each shape and quarry stage has a cached projection of the granite alone. The soil patch and loose chips are excluded.
- `folk(world, herd, view, ware, visible, life)` takes a cache lookup for `WareSprite.new(image)` and a visibility predicate. Draw ground patches at `gaps`, then `contacts.mesh` with `CONTACT_VERTEX`, `CONTACT_FRAGMENT`, `BlendMode.Contact`, depth tested with writes masked. `Contacts.add` accepts extra static footprints. The walk frame draws billboards in order and fits the lower strips of walking figures to the ground. The settler and animal textures are the existing walk atlases.

## Scene lifecycle

The scene owns CPU caches and animation state. The frontend owns its device, textures, viewport and render pass. The same calls work in a headless test.

```blood
let regions = world.regions()
let s = walk.WalkScene.new(world, regions)
let positions = scene.node_positions(world.map)
let hq = world.buildings[world.hq].node
let player = walk.Walk.enter(world, regions, s.obstacles, positions, positions[hq])

s.advance(world, 0.016, 0.016)
let input = walk.FrameInput {
    size: math.Vec2.new(1280.0, 720.0)
    seconds: 0.016
    alpha: 0.5
}
let frame = s.frame(world, player.pose, input)
for d in frame.draws {
    let mesh = s.mesh(frame, d.mesh_id)
    let packed = walk.uniforms(frame.viewpoint, d.instance())
    // Submit mesh.indices and mesh.vertices with the pipeline for d.surface.
}
```

- Construct once per world. After loading a save, check `s.fits(world)` against the seed, dimensions, HQ position and size, terrain and elevations. Recreate the scene and drop frontend upload caches on a mismatch. Reset animation state when switching sessions. All IDs are local to the scene.
- `s.sync(world)` synchronizes the layout and updates `s.obstacles` for input and picking. Both `advance` and `frame` call it. Buildings use measured full heights and construction progress. The scene measures the six crag shapes for each of the four cuts. Query the warmed result with `s.obstacles.rock(amount)`, or compute one cut with `measured_rock_extent(amount)`. The original `rock_extent(variants)` still accepts geometry.
- For idle carriers and restoration crew reactions, call `s.life.sync(world, true)` on entry and `s.life.sync(world)` after edits (also on the map). After each simulation tick, call `s.life.tick(world, seconds)` in the walk or `s.life.map_tick(world)` if the walk scene is cached on the map. The latter only tracks when work ends an idle spell. After advancing the scene, call `s.update_carriers(world, pose, size, seconds, quiet_greetings)` with the same real-time clock as the frame. Only the walk owns these timers. When a restoration stage finishes during a walk, a crew member briefly brushes dust off the repaired stone and steps back to admire it once the repaired landmark is displayed.
- Call `s.advance(world, real_seconds, game_seconds)` once per animation update. Use zero deltas while paused. The mill uses speed-adjusted game time. Other machinery, `s.herd` and `s.effects` use real time capped at 0.1 seconds. Call `frame` as many times as needed for a still. It reads the simulation and warms caches without ticking the world or advancing animation.
- `FrameInput.size` is the positive viewport width and height in pixels. Supply the interpolated fraction of the current simulation tick in `alpha`, the animation clock in `seconds` for work poses and flags, and optional `contact_alpha` and `contact_size` (defaults 0.31 and 1). `s.frame_tuned(world, pose, input, knob)` also takes a prefix/name lookup for the live settings of ruins and portals. `s.effects.smoke` holds those of smoke. The default preview is inspection. Use `Preview { tool: .Build(.Well), hover: .Some(node) }`, `.Flag` or `.Road` with an optional `road_start`. Hover and road starts are map node IDs.
- For `.Demolish`, use `world.demolition_at(node)` to check the target. Set `Preview.confirming` after the first click. After removing a building, call `s.remove_building(id)` with its old index before syncing the scene so the remaining animations stay with their buildings.
- The initial scene build synchronously bakes placed building kinds, including sunlight atlases and work poses. New building kinds, visible yard clusters, nature and resident sprites are cached on first use. Budget for this on loading screens. Repeated extraction reuses these buffers. `layout_signature` tracks occupancy, site completion, flags, paths and road upgrades. A change replaces layout meshes and increments `s.revision`. Ordinary ticks, growing plants and partial construction progress leave the layout alone.

### Incremental loading

For a single pose, `OcclusionBake.new(geo)` owns its inputs. Call `b.step(max_verts)` until true, then take `OcclusionBake.finish(move b)`. The pair from `b.progress()` counts ray-lit vertices and total vertices. Masonry smoothing follows ray tracing, so wait for the boolean even when the counts match. A zero budget polls without advancing. Both finish functions complete any remaining work synchronously.

For a scene, keep `WalkScene.start_build(world, regions)` across frames. The builder owns a snapshot. Discard it on a world switch. Use `b.fraction()` for estimated progress. Run small batches until the frame budget is spent, as some passes are much cheaper than ray casting.

```blood
let start = Clock.now_ns()
while !b.step(1024) {
    if Clock.now_ns() - start >= 13_000_000 { return }
}
let scene = walk.SceneBuild.finish(move b)
scene.sync(world)
```

The example assumes the caller retains the builder on an early return. Each step advances one terrain, model, shadow, lighting or layout batch. The vertex budget bounds ray work. It is not a wall-clock deadline. Model constructors, individual shadow batches, atlas cells and spinner frames are indivisible. Trees and stones present on the map are warmed separately and acquire mesh IDs on first use. Yards and landmarks still load on demand. The native frontend already uploads the bundled animal sheet. Hosts without that asset can pass `true` as the third argument to generate one cell per step and take `scene.animals`.

### Submitting a WalkFrame

Use `frame.viewpoint.projection` as the authoritative column-major view-projection, including in inspection views. `frame.camera` supplies the eye and basis. Keep the order of `frame.draws` and preserve depth across batches. The order is Sky → Terrain → YardGround → Roads → Buildings → Yards → Scenery → Ruins → Portals → Contacts → Actors → Placement → Effects. Empty passes produce no draws. The road pass includes flat aprons, tree root patches and bodies, then the terrain tree shadows grouped by atlas. It precedes raised platforms so the lifted ground shadow cannot double-shade them. The building pass includes those platforms, projected building shadows, construction cuts, scaffolding, residents and the two live rotor parts. Scenery includes fluttering pennants, rock shadows, stone heaps and front-culled ink shells.

Each draw is an `InstanceParams` with `pass`, `mesh_id`, optional `node`, `surface`, `model: [f32; 16]`, `cut`, `lamp`, `ghost`, `lighting`, `condition`, `aloft`, `ink_hull`, `cull_face`, `blend`, `depth_test` and `depth_write`. Use less-or-equal when depth testing is enabled. Map the enum values by name in each backend. `d.instance()` selects the values consumed by the existing 58-float scene uniform packer. Vertex colours are unnormalized bytes. Use unsigned 32-bit triangle indices.

| Mesh ID | CPU owner | Upload lifetime |
| --- | --- | --- |
| Below `LAYOUT_BASE` | `s.models.meshes` | Scene, including sky, terrain and immutable models |
| From `LAYOUT_BASE` to below `FRAME_BASE` | Current layout | Key uploads by `frame.revision` and ID. Consume before the next layout change |
| From `FRAME_BASE` upward | `frame.meshes` | This frame only. Stream these buffers anew |

Use `s.mesh(frame, d.mesh_id)` to borrow any of the three without copying. A frame's revision is a layout version, never a unique frame number.

| Surface | Shader and texture |
| --- | --- |
| `.Sky` | Sky shaders, `frame.viewpoint.light.phase` and `frame.horizon`. The mesh is a clip-space quad |
| `.White` | Scene shaders and an opaque white texel |
| `.Linen` | Scene shaders and the mipmapped mill sail texture from `assets/buildings/mill3d/linen.png` |
| `.Shadow(i)` | Shade shaders with day phase and the RGBA atlas in `s.models.shades[i].pixels`, dimensions `sunlight.WIDTH` by `sunlight.SIDE` |
| `.Sprite(t)` | Scene shaders and the walk settler or animal atlas, or the image from `pixfolk.ware(w)` for `.Ware(w)` |
| `.Resident { job, id, shirt }` | Scene shaders and the `pixfolk.BakeJob` image. Cache by `job.slot()`. Select the shirt mask or `body(id)` |
| `.Contact` | Contact shaders, `frame.contact_strength`, eye XY and `BlendMode.Contact`. Keep depth writes masked |
| `.Particle(brush)` | Textured vertex colour with straight alpha and the view-projection. `brush_pixels(brush)` gives linear-filtered RGBA8 data, 64×64 for Vapour and 32×32 for Puff and Haze |

### Landmarks and restoration

`s.frame(world, pose, input)` includes all visible landmarks, seals, portals and repairs. The frontend can submit this ordered list without a landmark callback. The animation clock is `input.seconds`. Use the same time for repeated stills.

- `place(map, ruin)` and its existing alias `ruin_place` give the base and absolute yaw in radians. `map_turn(map, ruin)` gives the extra turn relative to `MODEL_YAW` for the map bake. The harbour faces its water. `ruin_reach(kind)` bounds the visibility and picking tests. Entering on the shrine's centre aims at the doorway from the track axis when clear, with a 16° upward pitch.
- The scene fits each stone body to terrain, keys it by node, kind, variant, supply tile and stage, and uploads each floating piece once. Ruin draws carry the landmark centre in `node`. Use the supplied lighting and `aloft` flag, with front culling for ink. When direct light is positive (`phase.y > 0`), the nearest visible shrine or harbour light less than 205 units away gets `Lighting.Ruin` on its body. Other ruin draws use `Lighting.Scenery`. Halos, mist and portal glows arrive in the shared sorted Effects pass. Preserve the supplied particle order even when brush textures change.
- Offer restoration when `digs.site_wanted(world)`. Resolve map or walk picks with `walk.dig_hover(world, tool, node)`. Build on the ruin centre and use `world.building_gate(.DigSite, centre)` to preview the road start. Inspecting its stones selects the supply yard. Its flag stays selectable.
- The yard has no building mesh or obstacles. Supplies sit on the saved yard tile. The landmark carries scaffolding while a project is underway. `s.sync(world)` refreshes stone and scaffold collisions at stage changes.
- A live frontend can call `s.step_restoration(world)` before drawing, yielding between calls according to its frame budget. It returns true when all previously seen landmarks are current. While a replacement is pending, the last whole model and its collisions stay active together. A new stage supersedes unfinished work. A capture using a fresh scene prepares the requested appearance synchronously.

### Personal boat

Use `world.has_boat()` for the permanent reward. After a scene sync, `player.boat_target(world, s.obstacles)` returns a position when **Q** can launch or land. On a fresh press call `player.use_boat(world, s.obstacles)`. A refused transfer leaves the pose unchanged. During a crossing `pose.sailing` selects water collision, the lower eye and the stand-in bow. Keep the pose across map visits. Request walk routes only on foot.

The hull turns with the heading. Keep it within 3.5 walk units of the player in every direction. The eye is 2.6 units above the drawn water. The transfer checks a single waterline within one step, a clear path, an empty bank at most 2.6 units above water and space to turn afloat.

### Portal input and HUD

Keep the `Walk` value across frames. The pose alone omits the open menu, notices and arrival flash. Call `s.sync(world)` after world edits and before input. Use edge events for E, Escape and mouse presses. The frontend supplies a monotonic clock in seconds and a positive viewport in pixels.

```blood
let event = walk.TravelInput {
    size: viewport, ui: ui_scale, now: seconds
    open: e_pressed, cancel: escape_pressed || right_pressed
    click: if left_pressed { .Some(mouse) } else { .None }
}
let consumed = player.travel_input(mut world, regions, s.obstacles, event)?
let prompt = player.travel_prompt(world, s.obstacles, viewport.y)
let menu = player.travel_layout(world, s.obstacles, viewport, ui_scale)
let flash = player.arrival_alpha(seconds)
```

- Handle `sim.Refused { why }` by displaying `why` and consuming the event. When `consumed` is true skip movement, picking, building and other click handling. On opening, clear hover, select Inspect and close competing panels. `player.travel_menu()` reports the modal state. Cancel closes without cost. The lower-level calls are `player.open_travel(world, obstacles) -> bool` and `player.travel(mut world, regions, obstacles, destination, now)` which can fail with `sim.Refused`.
- `player.nearby(world, obstacles)` finds the nearest open gate within two steps. `player.aiming(world, obstacles, gate)` checks the sight line separately. Travel rechecks both and the destination landing before sending the sim command. It lands facing out, resets pitch, starts the region notice and clears the found notice. The sim ticks down the shared 600-tick timer. The unlocked oval stays lit during recharge. `travel_prompt` returns the optional banner with “E  Travel” or the rounded-up remaining seconds.
- Draw `TravelMenu.panel` over a dark scrim. Its pixel rectangles use top-left coordinates. At `menu.scale`, label it “Travel to” at offset (16, 29) and “Esc  Cancel” at (16, height − 15), scaling the offsets. Each row has `rect`, `portal`, `index`, `title` and `enabled`. Dim disabled rows and append “ (blocked)”. Use `rect.contains(mouse)` for hover and `rect.center()` for automation. Draw the final full-screen flash in RGB (0.65, 0.94, 1) with alpha `flash`. It fades quadratically over 0.6 seconds.
- `live3d.portal_markers(world)` includes dormant seals, active ovals and the unlocked HQ arch. Portal body and ink draws identify the reserved arch in `node`. The projected shadow follows the actual terrain under the inset anchor. `walk.gate(world, obstacles, portal)` resolves a reserved approach even before unlock. `walk.gates(world, obstacles)` returns only open gates in sim order. A `Gate` has `portal`, `arch`, `at`, `front`, optional `landing`, `facing(map)` and `screen(map, project)`. A missing landing means all exits are blocked.

For agent observations, indices are zero-based in `world.portals()`. Only `state_json` includes the enclosing object. `travel_targets_json` returns `None` with the menu closed and omits disabled rows.

```blood
let state = digs.state_json(world, { p => walk.dig_gate(world, s.obstacles, p) })
let portals = digs.portals_json(world, { p => walk.dig_gate(world, s.obstacles, p) })
let facing = player.portal_json(world, s.obstacles)
let targets = player.travel_targets_json(world, s.obstacles, viewport, ui_scale)
```

### Models, yards and inspection

- `Models.get(kind)` returns `ModelIds { mesh, ink, shade }` for trees, stones, soil, grain and animal sculpts. Both passing poses and the stand use the same 3D mesh. `Models.building(kind, hq_size)` returns an optional index in `models.buildings`. Keep a single HQ size per bank. `Architecture.at(phase)` selects the mesh ID. `models.rotor` holds the frame and linen IDs.
- `compute_placements(world, obstacles)` returns ordered `Placement` values. `p.model()` pre-rotates a prop cluster for building lighting. `p.ground_mesh(map, palette)` is its regional wear patch. The scene uses both automatically.
- `herd_ground()` returns the donkey breeder’s two pens and the gate direction scaled to the flag in herd coordinates. `herd_source(building)` supplies the production-dependent herd input. `animal_mesh(kind, frame)` gives live3d geometry. `animal_cell(kind, frame, row)` gives packed RGB inks with zero transparent. `animal_atlas()` returns the complete RGBA8 sheet for offline use. The normal frame only references the atlas.
- `s.portrait(world, kind, azimuth, size, mode)` returns an optional frame for `.Lineup(aloft)` or `.Turntable`. In a dedicated comparison scene, `s.models.prepare_parts(kind, s.hq_size)` assigns part colours before lighting. `s.animal_portrait(kind, pose, azimuth, size, tick, sculpt)` selects the 3D sculpt or sprite. `s.grove(mode, size, seconds, tick)` supports Eye, Map, Trees, Stones, Close and Fields with against and close flags. The optional tick defaults to noon. Use `--walk-lineup DIR --nature --warmup 1700` for an evening comparison. Angles are radians. The caller sets the viewport and clears the background.

- For the native landmark lineup, `s.ruin_portrait(kind, azimuth, elevation, fovy, size, seconds, knob)` uses radians for both angles and degrees for the vertical field of view. `s.ruin_ortho(kind, ppu, anchor, size, mask, seconds, knob)` takes pixels per unit and a top-left pixel anchor. A mask omits glow, vapour and water. `s.portal_portrait(art, angle, elevation, size, knob)` uses degrees for both angles. Pass `live3d.ruin_knob` as `knob` for the committed settings. All three return a `WalkFrame` with haze disabled and separate flat-ground models.
- Both ruin cameras accept a trailing `RuinStudy { stage, variant, parts }`. Omit it for an untouched ruin in its first accent. Set `frame_height` and `frame_radius` to the largest bounds across a set for a fixed portrait camera that includes the near side on narrow screens. Discard the matching review uploads and call `s.release_studies()` between one-use poses in a large comparison sheet.

### Scripted checks

Run each on a fresh `sim.World.new(7)`. These assertion-based scenarios exercise picking, simulation commands and timing. Window events, actual HUD buttons, screenshots and file output stay with the frontend.

- `smoke(mut world)` walks, verifies orientation and off-centre picking, places and connects a well, waits for completion and adjusts stock targets.
- `dig_smoke(mut world)` discovers a visible ruin, connects its supply yard, completes tier one, discovers another by proximity and posts tier two. `portal_test(mut world)` is the same as `dig_smoke(mut world, true)`. It selects the distant reachable ruin, checks the dormant and unlocked markers, aim, menu cancellation, row clicks, JSON, both landings and the 600-tick cooldown.
- The result is a `SmokeRun` with site, gate, optional ruin and ordered steps. Use `smoke_with(mut world, visit)` or `dig_smoke_with(mut world, travel, visit)` to observe each live checkpoint through `visit(world, step)`. A `SmokeStep` gives the stage name, tick, pose, placement preview, map-view flag, target node, the open `panel`, and optional `travel_from`, `found` and `notice`. Restore those three on the player to reproduce the menu and banners at a checkpoint. `run.end` is one more step for the state the script leaves behind, which no visit reports. `smoke_through` and `dig_smoke_through` also take `press(mut world, button)`, called for every button of the stock and restoration panels. The native frontend clicks its own there. The other forms use `press_directly`. Use `bill_frames(world, run, visit)` after the non-travel dig to inspect the two partial bills on a copy.

On a restoration change the scene replaces a landmark in one piece. The walk appends the
old body's mesh ID to `models.retired_landmarks` and frees its CPU meshes. Keep a separate
GPU buffer for each landmark, including all its ink and moving parts. Release it once per
retired body. Reset the upload cursor when switching scenes.
