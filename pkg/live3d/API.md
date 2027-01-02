# Live models in Blood

All files use `namespace live3d`. The package has no host or GPU capabilities. Run `tools/blood map --sig pkg/live3d` from the repository root for the current signatures. [Mesh parity](PARITY.md) records the Rust reference counts and comparison results. Follow the file links for fields, variant definitions and units.

## Building and bake entry points

- `building_model(kind, hq_size)` returns `.Some(Model)` for every one of the 26 values of `sim.BuildingKind`, including the mill tower and restoration icon.
- `model(kind, hq_size)` selects map bakes and returns `.None` for the live mill. `models(hq_size)` returns 25 map buildings in `BAKE_ORDER`. The restoration icon occupies the final slot. The mill, mine deposits and icon skip the ordinary ground treatment. Other models share one set of grass locations across their poses.
- `Headquarters` accepts `.Large` or `.Castle`. The latter selects denser roof tiling and the resident, then scales the site by `HQ_SCALE` with the station's eye height preserved. The direct constructor `castle(large)` builds the unscaled geometry. The four mine kinds share `mine(deposit)`.
- The live mill draws `mill().geo` as a fixed tower. Draw `rotor()` and `sailcloth()` separately with the same `rotor_transform(angle)` in radians. It rotates about +X and translates to `HUB`. Wood has painted RGB and zero normals. Cloth carries two-sided normals with `WALK_THIN` and UVs for `assets/buildings/mill3d/linen.png`. Texture loading stays in the renderer. `FRONT_TREAD` anchors the path and `WALL_ENVELOPE` describes the two storeys.
- A `Model` owns `geo`, `poses`, `emitters`, `lamp`, `pens`, `spin`, `fine` and `silhouette_shadow`. `footprint` and `anchor` make the Rust site size and model origin explicit. `footprint_half` gives model units, `top` gives projected pixels. Pose selection uses `bakery_phase(flour)` and `well_phase(remaining)`.
- `Geo.vertices` contains `scene.SceneLitVertex` in Z-up model space. `Geo.indices` is a triangle list of `u32`. On model vertices, `a` is `(part % 255) + 1` and `nw` is `mat.grain().code()`. Preserve both through batching. The shader reserves codes 9 through 11. `light_courses`, `light_bevels`, `light_faces` and `light_blocks` contain vertex offsets into this mesh.
- [Bloodshot geometry](../bloodshot/README.md) feeds indexed Y-up meshes into `Geo.bloodshot_mesh`. Each call adds one material and one ink part in model coordinates.
- Pass `mut g` and `mut rng` to drawing functions. `g.one_part` groups primitives for ink. `g.roof_top` excludes ornaments from `roof_max_z`. The `Spin.vertices` pair is half-open. `Geo.turned` copies the mesh for a spin frame. `Geo.transform` applies a Z rotation then a translation. `Geo.merge` appends geometry and rebases lighting and indices.
- Rust `kit::stone` is `stone`. Rust `stonework::stone` is `dressed_stone`. The wall tuple is `(Frame, f32, Vec<Hole>)`. `outcrop` takes beds with three coordinate pairs and a vector of dressings. Frame, Gable, Boulder and Arch operations use method syntax.
- `pennant_map` and `pennant_walk` return direct-draw geometry with opacity in `a`. Pass game time in seconds. Both views use code 10 on the cloth. The map draws the cloth first and the walk draws the post first.

[collections.blood](collections.blood) holds private collection helpers. [live3d_tests.blood](live3d_tests.blood) contains the Rust reference values and geometry checks. [package.blood](package.blood) declares the dependencies.

## Sculpted forms

Use the [loft kit](kit_loft.blood) for connected cross-sections, including
asymmetric profiles, tapering limbs and creased shells. Author points in
Roadfolk's Z-up model space. The kit handles Bloodshot's axis convention,
shared indices and winding. A finished mesh goes through the usual
`Geo.bloodshot_mesh` material, grain, ink and roof-height handling.

```blood
let shell = Loft.new(8)
let profile = bevel(math.Vec2.new(1.0, 0.8), 0.25)
for z in [0.0f32, 2.0] {
    shell.ring({ j => (profile[j].scale(1.0 - z * 0.2).extend(z), profile[j]) })
    shell.rim(1.0)
}
shell.ridge(0, 0.5)
shell.cap(.Start)
shell.cap(.End)
g.bloodshot_mesh(.Steel, 1.0, math.Vec3.ZERO, shell.mesh(20.0, 1))
```

- `Loft.new(sides)` needs at least three sides. Each `ring` callback returns
  a point and a UV for each corner, counterclockwise as seen from the tip.
  Keep the starting corner aligned between rings. For wood, run U along the grain.
- `control_point(section, corner)` returns the original Z-up position from a
  ring or sheet row. Both indices start at zero. For example, use
  `sheet.control_point(i, 0)` and `sheet.control_point(i + 1, 0)` to fit a
  cut end to an unsubdivided sheet without storing a second grid. Add the
  same origin as the mesh. Subdivision can move the finished edge away
  from these control points.
- `rim(weight)` sharpens the latest perimeter. `ridge(corner, weight)` sharpens
  the edge from the previous ring to that corner. Each subdivision consumes
  one unit of weight. Cap convex, even-sided ends when visible.
- `mesh(smooth_degrees, subdivisions = 0)` splits normals across sharper angles.
  Start with zero passes for facets or one for rounded forms. Each extra
  pass quadruples the quad count. Check silhouettes and contact after smoothing.
- `Loft.branch(sides, across, stations)` sweeps parallel rings through
  `(centre, radius)` pairs. Use a transverse unit vector perpendicular to the
  overall direction. See [boughs and flared trunks](tree_wood.blood) and
  [armour plates and plume](armour.blood). For larger twists use
  [transported sweeps](sweep.blood).
- For booleans and signed distance fields see the [Bloodshot guide](../bloodshot/README.md).
  Keep game-specific modelling helpers in `live3d` so updates to the vendored
  algorithms stay independent of the art.

### Painting a sheet and its end faces together

Use `g.tinted` when one stroke crosses a Bloodshot mesh and other geometry.
Draw the parts in the first callback. The second receives a zero-based index
within that group and the finished vertex. Its RGB multipliers apply to the
already shaded colour, so a darker end face keeps its contrast.

```blood
g.tinted({ mut group =>
    group.bloodshot_mesh(.Thatch, 1.0, math.Vec3.ZERO, sheet.mesh(50.0))
    group.face(.Thatch, 0.8, end_normal, end_points, end_uv)
}, { _, v =>
    let crest = v.nz.max(0.0)
    math.Vec3.new(1.0 + 0.1 * crest, 1.0, 0.9)
})
```

For a single flat triangle, return `corner_tints[i]` in face winding order.
A shared mesh vertex gets one tint even if several triangles use it.
Use position, normal or UV for a loft since subdivision and normal splits
can change vertex order. The group adds no ink ID. Use `one_part` when
the whole assembly should share one outline.

### Open sheets and painted folds

Use `Loft.sheet(columns)` for a surface with two free edges. Give each
`row` the same number of samples (at least two). The front normal follows
the direction along a row crossed with the direction to the next row.
Each pair of rows costs `2 × (columns - 1)` triangles before subdivision.
`ridge` and `rim` work on sheets. Only rings take caps.

This sleeve has twelve panels and a separate UV at each side of the seam.
The position wraps to the first point while U keeps increasing.

```blood
let cloth = Loft.sheet(13)
for z in [0.0f32, 1.0, 2.0] {
    cloth.row({ i =>
        let a = (i % 12).to_f32() * std.f32.TAU / 12.0
        let r = if i % 3 == 0 { 0.8f32 } else { 1.0f32 }
        let p = math.Vec3.new(r * a.cos(), r * a.sin(), z)
        (p, math.Vec2.new(i.to_f32() * std.f32.TAU / 12.0, z))
    })
}
g.bloodshot_tinted(.Sack, math.Vec3.ZERO, cloth.mesh(180.0), { p, _, _ =>
    math.Vec3.splat(if p.truncate().length() < 0.9 { 0.82 } else { 1.0 })
})
```

For a split UV seam, use zero subdivision passes. Bloodshot can smooth
normals across coincident ends, but subdivision treats them as boundaries
and can pinch the seam. Put the join in a fold since procedural grain may
differ across it. Use ordinary rings for a continuous subdivided shell.

`bloodshot_tinted` calls the painter once per finished vertex with Z-up
position including the origin, unit normal and grain UV. Return RGB
multipliers for the material. The ink ID, grain, normals and indices stay
intact. For example, the [tree trunk](tree_wood.blood) sets V to the trunk
radius at ridges and zero in hollows. The trunk and bough painters use the
base multiplier from `fir_wood` to shade fir bark and branch collars.

## Nature, animals and yards

- `nature_models()` returns 38 map models with silhouette shadows. `nature_model(index)` builds one or returns `.None` outside that range. `tree(species, variant, young)` selects three mature variants and one sapling per species. Use `.Oak` or `.Pine`. `tree_model` takes a projected-height lookup and returns the index and growth compensation when both heights are available. `walk_tree` builds an all-round crown.
- `stones(shape, size)` indexes the six heaps at four depletion levels. `stone_size(amount)` maps 1–8 stones to 0–3. `stone_heap` builds the mesh directly. `SOIL` indexes the separate field bed. `field(field_stage(growth))` selects one of five plant models. `leaf_box`, `cube_crown`, `Lump` and `crag` are available for other landscape builders.
- `animal_models()` returns the 16 map herd models. `animal_model(index)` selects a pig, piglet, donkey or foal in that order, with four consecutive facings per animal. The planted base and two stride poses use `pose_of(frame)`. `HERD_UNIT` converts herd units to model units. `DONKEYS_PENS` contains the bounds and gates of the donkey breeder. The other animal poses remain available for inspection.
- `animal_mesh(animal, frame)` builds an eye-level sculpt in herd units facing +X (implemented in [sculpts.blood](sculpts.blood), wrapped for the walk in `pkg/walk/animals.blood`). `Animal` includes deer with optional antlers, pack donkeys with a rack at `DONKEY_LOAD_Z`, and pigs and donkeys of both ages. Frame `GRAZE` lowers a deer's head.
- `yard_clusters(kind)` gives the walk slot order for each supported trade, or an empty list. `yard_model(cluster)` and `cluster.build()` return the same local `Geo`, with the working side facing −Y. Use `cluster.radius()` for clearance. `cluster.wear()` supplies the ground tint, radius and peak blend strength. The walk chooses placement and applies terrain wear.

## Restoration, portals and ruins

- [Work platforms](restoration.blood) belong to the landmark. Pass `world.restoration(ruin.node)` as the last argument to the model and collision functions. The default is the untouched ruin. `.DigSite` supplies only a toolbar icon.
- [Portals](portal.blood) use `PortalArt.Arch` at HQ and `.Dormant` or `.Oval` at ruins. Call `art.geometry(ground)` for a walk mesh with local heights, or `portal_for_map(art)` for a map symbol. The map broadens the [oval](portal_oval.blood) and turns it towards the camera. The open portal has a lit jewel and a swept rim. The arch opening stays empty.
- [Placement](landmarks.blood) supplies the map and walk anchors. `portal_markers(world)` gives each visible marker with its reserved node, front, terrain anchor, absolute yaw and art. Use `marker.screen(map, project)` with a node-to-screen callback. For the walk, `marker.geometry(map)` includes the rotation relative to `MODEL_YAW`. Draw it at `marker.at` with that house yaw. For the fringe, use `marker.art.glow(landmark_frame(marker.at, marker.yaw), eye, target)`. For live tuning pass a prefix/name lookup to `glow_with`, which asks for `portal.rim-glow` and `portal.crystal-glow`. Portal travel, landing checks and cooldown remain with the simulation and walk.
- [Ruin dispatch](ruins.blood) accepts every `sim.RuinKind`. The [watchtower](ruins_watchtower.blood), [harbour light](ruins_harbour.blood), [shrine](ruins_shrine.blood) and [stone ring](ruins_stonering.blood) share the [stone and planting helpers](ruins_geometry.blood). `ruin_model(kind, variant, stage)` uses flat land and water at zero. `ruin_on_ground` accepts local terrain and lake-height callbacks. Return `.None` on dry land. Variants select alternating accents, including on the floating pieces.
- `ruin_place(map, ruin)` returns the walk base and absolute yaw in radians. The harbour faces its water. Use `colliders(kind, stage)` for local circles and `ruin_colliders(map, ruin, stage)` for world circles. `shrine_gate()` and `shrine_track()` are already turned into model space. The sim owns the occupied tiles. `painted_island_radius` is for framing a portrait.
- For a walk instance, draw `RuinModel.geo` with `landmark_frame(base, yaw)` and each `piece.geo` with `piece.transform(frame, seconds)`. Sort the camera-facing dots from `RuinModel.dots` by depth. For a map bake, pass `map_turn(map, ruin)` to `ruin_for_map`. It returns the body, one model per floating piece, and `MapEffects`. Draw the body, the first group from `fx.dots`, the pieces shifted by `fx.lift`, then the second group. Map dot coordinates are pixel offsets from the node.
- [Effects](ruins_effects.blood) use the committed values in `assets/tune.txt`. For live tuning pass a prefix/name lookup to `Halo.tuned_with`, `Mist.puffs_with`, `MapEffects.dots_with` or `RuinModel.dots_with`. `vapour_alpha()` returns a row-major 64 × 64 alpha mask for a white, linearly filtered texture. `GlowDot` and `MapDot` carry RGBA floats. Texture creation and drawing stay with the renderer.

## Inspection sheets

[Lineup helpers](lineup.blood) consume parsed filters, screen dimensions, scroll in pixels, and game time in seconds. `lineup` keeps the map bake order when filtering by kind. The restoration tool has no painting. `nature_lineup` includes the paintings and carriers, heaps in depletion order and every grain stage over soil. `ruin_lineup` matches substrings of the painting slugs and includes portal views for an explicit `portal` filter. Use `lineup_scroll` with the returned sheet height. Input, text measurement, textures and GPU draws belong to the caller.

## Public signatures by file

### [live3d.blood](live3d.blood)

```blood
pub enum Emit
pub struct Geo
pub fn Geo.bloodshot_mesh(mut g: Geo, mat: Mat, shade: f32, origin: math.Vec3, mesh: bloodshot.Mesh3D)
pub fn Geo.bloodshot_tinted(mut g: Geo, mat: Mat, origin: math.Vec3, mesh: bloodshot.Mesh3D, tint: (math.Vec3, math.Vec3, math.Vec2) -> math.Vec3)
pub fn Geo.tinted(mut g: Geo, draw: (mut Geo) -> (), tint: (u64, scene.SceneLitVertex) -> math.Vec3)
pub fn Geo.bounds(g: Geo) -> (math.Vec3, math.Vec3)
pub fn Geo.face(mut g: Geo, mat: Mat, shade: f32, n: math.Vec3, points: [math.Vec3], uv: [math.Vec2])
pub fn Geo.finer<T>(mut g: Geo, pivot: math.Vec3, scale: f32, draw: (mut Geo) -> T) -> T
pub fn Geo.mark(mut g: Geo, f: Frame, us: (f32, f32), zs: (f32, f32), hole: bool, what: str)
pub fn Geo.merge(mut g: Geo, other: Geo)
pub fn Geo.new() -> Geo
pub fn Geo.next_part(mut g: Geo)
pub fn Geo.one_part(mut g: Geo, draw: (mut Geo) -> ())
pub fn Geo.roof_max_z(g: Geo) -> f32
pub fn Geo.roof_top<T>(mut g: Geo, draw: (mut Geo) -> T) -> T
pub fn Geo.smooth(mut g: Geo, mat: Mat, shade: f32, normals: [math.Vec3], points: [math.Vec3], uv: [math.Vec2])
pub fn Geo.transform(mut g: Geo, angle: f32, offset: math.Vec3)
pub fn Geo.turned(g: Geo, spin: Spin, angle: f32) -> Geo
pub const HQ_SCALE: f32
pub struct LightCourse
pub struct Model
pub fn Model.new() -> Model
pub struct Pen
pub struct Rng
pub fn Rng.f(mut rng: Rng) -> f32
pub fn Rng.new(seed: u64) -> Rng
pub fn Rng.range(mut rng: Rng, lo: f32, hi: f32) -> f32
pub const SPIN_FRAMES: u64
pub const SUN: math.Vec3
pub struct Spin
pub const UNIT: f32
pub const VIEW: math.Vec3
pub struct WallMark
pub fn clears(g: Geo, lo: math.Vec3, hi: math.Vec3) -> bool
pub fn enlarge_hq(mut model: Model)
pub fn footprint_half(size: sim.Size) -> f32
pub fn normal(v: scene.SceneLitVertex) -> math.Vec3
pub fn position(v: scene.SceneLitVertex) -> math.Vec3
pub fn set_normal(mut v: scene.SceneLitVertex, n: math.Vec3)
pub fn set_position(mut v: scene.SceneLitVertex, p: math.Vec3)
pub fn top(geo: Geo) -> f32
pub fn unit2(v: math.Vec2) -> math.Vec2
pub fn unit3(v: math.Vec3) -> math.Vec3
```

### [materials.blood](materials.blood)

```blood
pub enum Grain
pub fn Grain.code(value: Grain) -> f32
pub enum Mat
pub fn Mat.grain(value: Mat) -> Grain
pub fn Mat.rgb(value: Mat) -> (u8, u8, u8)
pub fn Mat.self_lit(mat: Mat) -> bool
```

### [models.blood](models.blood)

```blood
pub fn model(kind: sim.BuildingKind, hq_size: sim.Size) -> Option<Model>
pub fn building_model(kind: sim.BuildingKind, hq_size: sim.Size) -> Option<Model>
pub const BAKE_ORDER: [sim.BuildingKind; 25]
pub fn models(hq_size: sim.Size) -> Vec<(sim.BuildingKind, Model)>
pub fn yard_clusters(kind: sim.BuildingKind) -> Vec<Cluster>
pub fn yard_model(cluster: Cluster) -> Geo
pub const NATURE_COUNT: u64
pub fn nature_model(index: u64) -> Option<Model>
pub const ANIMAL_COUNT: u64
pub fn animal_model(index: u64) -> Option<Model>
```

### [portal.blood](portal.blood)

```blood
pub enum PortalArt
pub fn PortalArt.geometry(this: PortalArt, ground: (math.Vec2) -> f32) -> Geo
pub fn portal_for_map(kind: PortalArt) -> Model
```

### [portal_oval.blood](portal_oval.blood)

```blood
pub fn rim(angle: f32) -> math.Vec3
pub fn oval_loop_of_light(mut g: Geo, thickness: f32)
pub fn PortalArt.glow(art: PortalArt, frame: math.Mat4, eye: math.Vec3, target: math.Vec3) -> Vec<GlowDot>
pub fn PortalArt.glow_with(art: PortalArt, frame: math.Mat4, eye: math.Vec3, target: math.Vec3, knob: (str, str) -> f32) -> Vec<GlowDot>
```

### [ruins.blood](ruins.blood)

```blood
pub struct RuinModel
pub fn painted_island_radius(kind: sim.RuinKind) -> f32
pub fn shrine_gate() -> math.Vec2
pub fn shrine_track() -> Vec<(math.Vec2, f32)>
pub fn colliders(kind: sim.RuinKind, stage: sim.Restoration = sim.Restoration {}) -> Vec<(math.Vec2, f32)>
pub struct Accent
pub fn accents(kind: sim.RuinKind) -> [Accent; 2]
pub fn accent(kind: sim.RuinKind, variant: u8) -> Accent
pub fn ruin_model(kind: sim.RuinKind, variant: u8, stage: sim.Restoration = sim.Restoration {}) -> RuinModel
pub fn ruin_on_ground(kind: sim.RuinKind, variant: u8, ground: (math.Vec2) -> f32, lake: (math.Vec2) -> Option<f32>, stage: sim.Restoration = sim.Restoration {}) -> RuinModel
pub const MAP_SCALE: f32
pub struct MapEffects
pub fn ruin_for_map(kind: sim.RuinKind, variant: u8, turn: f32, stage: sim.Restoration = sim.Restoration {}) -> (Model, Vec<Model>, MapEffects)
```

### [ruins_harbour.blood](ruins_harbour.blood)

```blood
pub const QUAY_X: f32
pub const QUAY_Y: f32
pub const QUAY_BACK: f32
```

### [landmarks.blood](landmarks.blood)

```blood
pub const MODEL_YAW: f32
pub fn ruin_place(map: sim.Map, ruin: sim.Ruin) -> (math.Vec3, f32)
pub fn map_turn(map: sim.Map, ruin: sim.Ruin) -> f32
pub fn ruin_colliders(map: sim.Map, ruin: sim.Ruin, stage: sim.Restoration = sim.Restoration {}) -> Vec<(math.Vec2, f32)>
pub fn landmark_frame(base: math.Vec3, yaw: f32) -> math.Mat4
pub fn Floating.transform(piece: Floating, frame: math.Mat4, seconds: f32) -> math.Mat4
pub fn MapEffects.lift(fx: MapEffects, i: u64, seconds: f32, zoom: f32) -> f32
pub fn landmark_screen(p: math.Vec3, zoom: f32) -> math.Vec2
pub struct PortalMarker
pub fn PortalMarker.screen(marker: PortalMarker, map: sim.Map, project: u32 -> math.Vec2) -> math.Vec2
pub fn PortalMarker.geometry(marker: PortalMarker, map: sim.Map) -> Geo
pub fn portal_markers(world: sim.World) -> Vec<PortalMarker>
```

### [ruins_effects.blood](ruins_effects.blood)

```blood
pub struct Floating
pub struct Halo
pub fn Halo.tuned_with(this: Halo, knob: (str, str) -> f32) -> (f32, f32)
pub struct Mist
pub enum MistSource
pub struct Puff
pub fn Mist.arch_visibility(this: Mist, at: math.Vec3) -> f32
pub fn Mist.puffs(this: Mist, t: f32, every: u64, accent: math.Vec3) -> Vec<Puff>
pub fn Mist.puffs_with(this: Mist, t: f32, stride: u64, accent: math.Vec3, knob: (str, str) -> f32) -> Vec<Puff>
pub fn ruin_knob(prefix: str, name: str) -> f32
pub fn vapour_alpha() -> Vec<u8>
pub enum Brush
pub struct GlowDot
pub struct MapDot
pub fn MapEffects.dots(fx: MapEffects, seconds: f32, zoom: f32) -> (Vec<MapDot>, Vec<MapDot>)
pub fn RuinModel.dots(m: RuinModel, frame: math.Mat4, seconds: f32, eye: math.Vec3, toward: math.Vec3, right: math.Vec3, walk: bool) -> Vec<GlowDot>
```

### [lineup.blood](lineup.blood)

```blood
pub fn display_phase(kind: sim.BuildingKind, angle: f32) -> f32
pub fn lineup_scroll(offset: f32, wheel: f32, rows: f32, pages: f32, dt: f32, height: f32, viewport: f32) -> f32
pub struct LineupCell
pub enum LineupItem
pub enum Painting
pub struct Lineup
pub fn lineup_diamond(node: math.Vec2, half: f32) -> [math.Vec2; 4]
pub fn lineup_animal(pen: Pen, index: u64, young: bool) -> (math.Vec2, math.Vec2)
pub fn lineup(screen: math.Vec2, zoom: f32, only: [sim.BuildingKind], scroll: f32, seconds: f32) -> Lineup
pub fn nature_lineup(width: f32, zoom: f32, scroll: f32) -> Lineup
pub fn ruin_slug(kind: sim.RuinKind) -> str
pub fn ruin_lineup(names: [str]) -> (Vec<sim.RuinKind>, Vec<PortalArt>)
```

### Direct building constructors

Individual builders return bare geometry. Their filenames match the constructor names. [castle_ashlar.blood](castle_ashlar.blood) contains the private masonry helpers.

```blood
pub fn woodcutter() -> Model
pub fn forester() -> Model
pub fn storehouse() -> Model
pub fn sawmill() -> Model
pub fn soybean_farm() -> Model
pub const DONKEYS_PENS: [Pen; 2]
pub fn donkeys() -> Model
pub fn toolmaker() -> Model
pub fn quarry() -> Model
pub fn pick(mut g: Geo, foot: math.Vec3, top: math.Vec3)
pub fn fisher() -> Model
pub fn works_office() -> Model
pub const FIRE_FRAMES: u64
pub fn smelter() -> Model
pub fn tofu_press() -> Model
pub fn brewery() -> Model
pub fn soybean_gatherer() -> Model
pub fn armory() -> Model
pub fn farm() -> Model
pub fn castle(large: bool) -> Model
pub const PRESS_FRAMES: u64
pub fn mint() -> Model
pub enum Deposit
pub fn mine(deposit: Deposit) -> Model
```

### [mill.blood](mill.blood) and [mill_rotor.blood](mill_rotor.blood)

```blood
pub const WALL_ENVELOPE: math.Vec4
pub const HUB: math.Vec3
pub const FRONT_TREAD: math.Vec2
pub fn rotor_transform(angle: f32) -> math.Mat4
pub fn mill() -> Model
pub fn sailcloth() -> Geo
pub fn rotor() -> Geo
```

### [animals.blood](animals.blood) and [sculpts.blood](sculpts.blood)

```blood
pub const HERD_UNIT: f32
pub const WALK_FRAMES: u64
pub fn animal_models() -> Vec<Model>
pub fn pose_of(frame: u64) -> Option<u64>
pub enum Animal
pub const GRAZE: u64
pub const DONKEY_LOAD_Z: f32
pub fn animal_mesh(animal: Animal, frame: u64) -> Geo
```

### [nature.blood](nature.blood)

```blood
pub const OAKS: u64
pub const PINES: u64
pub const STONE_SHAPES: u64
pub const STONE_SIZES: u64
pub const FIELD_STAGES: u64
pub const YOUNG_UNTIL: f32
pub const YOUNG_SIZE: f32
pub const WALK_LEAF: f32
pub const WALK_THIN: f32
pub enum Look
pub fn nature_models() -> Vec<Model>
pub enum TreeSpecies
pub fn walk_tree(species: TreeSpecies, variant: u64, young: bool) -> Model
pub fn tree(species: TreeSpecies, variant: u64, young: bool) -> u64
pub fn tree_model(species: TreeSpecies, variant: u64, growth: f32, top: (u64) -> Option<f32>) -> Option<(u64, f32)>
pub fn stones(shape: u64, size: u64) -> u64
pub const SOIL: u64
pub fn field(stage: u64) -> u64
pub fn field_stage(growth: f32) -> u64
pub fn stone_size(amount: u8) -> u64
pub fn leaf_cube(mut g: Geo, lo: math.Vec3, hi: math.Vec3, rgb: math.Vec3, side: math.Vec3)
pub fn leaf_box(mut g: Geo, o: math.Vec3, axes: [math.Vec3; 3], rgb: math.Vec3, side: math.Vec3)
pub fn cube_crown(look: Look, mut g: Geo, mut rng: Rng, centre: math.Vec3, rx: f32, rz: f32, s: f32, palette: (math.Vec3, math.Vec3))
pub struct Lump
pub fn stone_heap(shape: u64, size: u64) -> Model
pub fn stone_geometry(shape: u64, size: u64) -> (Geo, u64)
pub fn crag(mut g: Geo, mut rng: Rng, l: Lump, top: f32, mat: Mat, tone: f32)
pub const FIELD_HALF: f32
pub fn soil() -> Model
pub fn field_plants(stage: u64) -> Model
```

### [yards.blood](yards.blood)

```blood
pub enum Wear
pub fn Wear.rgb(this: Wear) -> math.Vec3
pub enum Cluster
pub const CLUSTERS: [Cluster; 43]
pub fn Cluster.radius(this: Cluster) -> f32
pub fn Cluster.wear(this: Cluster) -> (Wear, f32, f32)
pub fn Cluster.build(this: Cluster) -> Geo
```

### [bakery.blood](bakery.blood)

```blood
pub fn bakery() -> Model
pub fn bakery_phase(flour: u32) -> f32
```

### [well.blood](well.blood)

```blood
pub fn well() -> Model
pub fn well_phase(remaining: u32) -> f32
```

### [pennant.blood](pennant.blood)

```blood
pub fn pennant_map(p: math.Vec2, zoom: f32, seed: f32, seconds: f32) -> Geo
pub fn pennant_walk(p: math.Vec3, seed: f32, seconds: f32) -> Geo
```

### [stonework.blood](stonework.blood)

```blood
pub struct Arch
pub fn Arch.lay(arch: Arch, mut g: Geo, mut rng: Rng, f: Frame)
pub struct Cut
pub fn coping(mut g: Geo, mut rng: Rng, look: (Mat, f32), at: math.Vec3, r: (f32, f32), z: (f32, f32), count: u64)
pub fn core(mut g: Geo, mat: Mat, corners: (math.Vec2, math.Vec2), z: (f32, f32))
pub fn course(mut g: Geo, mut rng: Rng, dressing: (Mat, f32, f32), corners: (math.Vec2, math.Vec2), z: (f32, f32), deep: f32, turned: bool)
pub fn dressed_stone(mut g: Geo, cut: Cut, mat: Mat, shade: f32, face: [math.Vec3; 4], inward: [math.Vec3; 4], depth: f32, edge: [bool; 4]) -> [u64; 4]
pub fn masonry(mut g: Geo, mut rng: Rng, walls: [(Frame, f32, Vec<Hole>)], z: (f32, f32), mat: Mat)
pub fn quad(mut g: Geo, mat: Mat, shade: f32, p: [math.Vec3; 4])
pub fn quoins(mut g: Geo, mut rng: Rng, walls: [(Frame, f32, Vec<Hole>)], z: (f32, f32), mat: Mat)
pub fn rings(mut g: Geo, mut rng: Rng, look: (Mat, f32), at: math.Vec3, beds: [(f32, f32)], counts: [u64], depth: f32, aim: f32, gap: (f32) -> f32)
```

### [sweep.blood](sweep.blood)

```blood
pub struct Section
pub fn bevel(half: math.Vec2, cut: f32) -> [math.Vec2; 8]
pub fn twisted_bevel_sweep(mut g: Geo, mat: Mat, shade: f32, across: math.Vec3, sections: [Section])
pub fn twisted_envelope_sweep(mut g: Geo, mat: Mat, shade: f32, across: math.Vec3, sections: [Section])
pub fn twisted_sweep(mut g: Geo, mat: Mat, shade: f32, profile: [math.Vec2], across: math.Vec3, path: [(math.Vec3, f32)])
```

### [kit.blood](kit.blood)

```blood
pub const BEAM: f32
pub const BEVEL: f32
pub const COURSE: f32
pub const DOOR_H: f32
pub const DOOR_W: f32
pub const EAVE: f32
pub const OVERHANG: f32
pub const PANEL: f32
pub const PITCH: f32
pub const PLINTH: f32
pub const TILE_ARCH: f32
pub const TILE_STEP: f32
pub const TILE_T: f32
pub const TILE_W: f32
pub const WALL: f32
pub fn bevel_corners() -> [u64; 72]
pub fn block(mut g: Geo, mat: Mat, shade: f32, lo: math.Vec3, hi: math.Vec3, bevel: f32)
pub fn cone(mut g: Geo, mat: Mat, shade: f32, base: math.Vec3, tip: math.Vec3, r: f32, segments: u64)
pub fn cuboid(mut g: Geo, mat: Mat, shade: f32, o: math.Vec3, a: math.Vec3, b: math.Vec3, c: math.Vec3, bevel: f32)
pub fn cuboid_where(mut g: Geo, mat: Mat, shade: f32, o: math.Vec3, edges: [math.Vec3; 3], cuts: [f32; 8], keep: (math.Vec3) -> bool)
pub fn cylinder(mut g: Geo, mat: Mat, shade: f32, a: math.Vec3, b: math.Vec3, r: f32, segments: u64)
pub fn disc(mut g: Geo, mat: Mat, shade: f32, centre: math.Vec3, facing: math.Vec3, r: f32, segments: u64)
pub fn jitter(mut rng: Rng, amount: f32) -> f32
pub fn lathe(mut g: Geo, mat: Mat, shade: f32, base: math.Vec3, axis: math.Vec3, profile: [(f32, f32)], segments: u64)
pub fn lathe_arc(mut g: Geo, mat: Mat, shade: f32, base: math.Vec3, direction: math.Vec3, profile: [(f32, f32)], segments: u64, start_angle: f32, to: f32)
pub fn own_stream(at: math.Vec3) -> Rng
pub fn prism(mut g: Geo, mat: Mat, shade: f32, profile: [math.Vec2], across: math.Vec3, a: math.Vec3, b: math.Vec3)
pub fn rod(mut g: Geo, side: Mat, ends: Mat, shade: f32, a: math.Vec3, b: math.Vec3, r: f32, segments: u64)
pub fn wallow(mut g: Geo, mut rng: Rng, centre: math.Vec3, r: f32)
```

### [kit_greenery.blood](kit_greenery.blood)

```blood
pub fn flower(mut g: Geo, mut rng: Rng, at: math.Vec3)
pub fn foot_greenery(g: Geo, seed: u64, half: f32, scale: f32) -> Vec<(math.Vec2, math.Vec2)>
pub fn plant_greenery(mut g: Geo, spots: [(math.Vec2, math.Vec2)], seed: u64, half: f32)
pub fn tuft(mut g: Geo, mut rng: Rng, at: math.Vec3, h: f32, bound: f32)
pub fn verge(mut g: Geo, mut rng: Rng, at: math.Vec2, size: f32)
```

### [kit_openings.blood](kit_openings.blood)

```blood
pub struct Station
pub fn arch_ring(mut g: Geo, mut rng: Rng, f: Frame, u0: f32, z0: f32, w: f32, h: f32, mat: Mat, stone: f32)
pub fn arched_door(mut g: Geo, mut rng: Rng, f: Frame, u0: f32, z0: f32, w: f32, h: f32, stone: f32)
pub fn arched_hole(u0: f32, z0: f32, w: f32, h: f32) -> Hole
pub fn arched_opening(mut g: Geo, mut rng: Rng, f: Frame, u0: f32, z0: f32, w: f32, h: f32, deep: f32, mat: Mat, stone: f32)
pub fn awning(mut g: Geo, mut rng: Rng, f: Frame, u: (f32, f32), z: f32, depth: f32, drop: f32)
pub fn back_wall(len: f32, z: (f32, f32), door: Option<f32>) -> Vec<Hole>
pub fn casement(mut g: Geo, f: Frame, u0: f32, z0: f32, w: f32, h: f32)
pub fn chimney(mut g: Geo, mut rng: Rng, at: math.Vec2, z0: f32, z1: f32, w: f32, mat: Mat) -> math.Vec3
pub fn door(mut g: Geo, mut rng: Rng, f: Frame, u0: f32, z0: f32, w: f32, h: f32)
pub fn dress(mut g: Geo, mut rng: Rng, f: Frame, holes: [Hole], shutters: bool)
pub fn frame(mut g: Geo, f: Frame, u0: f32, z0: f32, w: f32, h: f32, to_ground: bool)
pub fn room(mut g: Geo, f: Frame, u: f32, z: f32, w: f32, h: f32)
pub fn shed_window(mut g: Geo, mut rng: Rng, f: Frame, hole: Hole)
pub fn shutters(mut g: Geo, mut rng: Rng, f: Frame, u0: f32, z0: f32, w: f32, h: f32)
pub fn steps(mut g: Geo, mut rng: Rng, f: Frame, u0: f32, u1: f32, n: u64, rise: f32, run: f32)
pub fn window(mut g: Geo, mut rng: Rng, f: Frame, u0: f32, z0: f32, w: f32, h: f32)
```

### [kit_props.blood](kit_props.blood)

```blood
pub fn barrel(mut g: Geo, mut rng: Rng, at: math.Vec3, r: f32, h: f32, top: Mat)
pub fn boards(mut g: Geo, mut rng: Rng, f: Frame, len: f32, z: (f32, f32), holes: [Hole], mat: Mat)
pub fn bread_basket(mut g: Geo, mut rng: Rng, at: math.Vec3, r: f32)
pub fn cask(mut g: Geo, mut rng: Rng, at: math.Vec3, direction: math.Vec3, r: f32, h: f32, top: Mat)
pub fn loaf(mut g: Geo, mut rng: Rng, mat: Mat, at: math.Vec3, dir: math.Vec3, len: f32, r: f32)
pub fn log(mut g: Geo, mut rng: Rng, a: math.Vec3, b: math.Vec3, r: f32)
pub fn post(mut g: Geo, mut rng: Rng, at: math.Vec3, h: f32, w: f32)
pub fn sack(mut g: Geo, mut rng: Rng, at: math.Vec3, r: f32, h: f32)
pub fn woodpile(mut g: Geo, mut rng: Rng, at: math.Vec3, dir: math.Vec3, across: math.Vec3, len: f32, r: f32, per_row: u64, rows: u64)
```

### [kit_rock.blood](kit_rock.blood)

```blood
pub struct Boulder
pub fn Boulder.axes(rock: Boulder) -> (math.Vec3, math.Vec3, math.Vec3)
pub fn Boulder.build(rock: Boulder, mut g: Geo, mut rng: Rng, mat: Mat)
pub fn Boulder.build_ledge(rock: Boulder, mut g: Geo, mut stream: Rng, mat: Mat, vein: Option<(math.Vec3, Mat)>, moss: Option<math.Vec3>)
pub fn Boulder.top(rock: Boulder) -> math.Vec3
pub fn cut_stone(mut g: Geo, mut rng: Rng, at: math.Vec3, size: math.Vec3)
pub fn outcrop<T: Copy>(mut rng: Rng, beds: [([f32; 2], [f32; 2], [f32; 2], Vec<T>)]) -> Vec<(Boulder, T)>
pub fn stone(mut g: Geo, mut rng: Rng, mat: Mat, at: math.Vec3, size: math.Vec3, turn: f32)
```

### [kit_roof.blood](kit_roof.blood)

```blood
pub struct Gable
pub fn Gable.build(roof: Gable, mut g: Geo, mut rng: Rng)
pub fn Gable.build_finer(roof: Gable, mut g: Geo, mut rng: Rng, scale: f32)
pub fn Gable.gable_end(roof: Gable, mut g: Geo, mut rng: Rng, end: f32)
pub fn Gable.ridge_z(roof: Gable) -> f32
pub fn Gable.rise(roof: Gable) -> f32
pub fn hip_roof(mut g: Geo, mut rng: Rng, tile: Mat, centre: math.Vec2, half: f32, eave: f32, pitch: f32) -> math.Vec3
pub fn lean_to(mut g: Geo, mut rng: Rng, tile: Mat, top: math.Vec3, ridge: math.Vec3, len: f32, direction: math.Vec3, pitch: f32, reach: f32) -> f32
pub fn pantile(mut g: Geo, mat: Mat, shade: f32, o: math.Vec3, across: math.Vec3, along: math.Vec3, up: math.Vec3, size: (f32, f32), t: f32, arch: f32)
pub fn slope(mut g: Geo, mut rng: Rng, tile: Mat, top: math.Vec3, ridge: math.Vec3, len: f32, down: math.Vec3, slope_len: f32)
```

### [kit_towers.blood](kit_towers.blood)

```blood
pub fn banner(mut g: Geo, at: math.Vec3, h: f32, dir: math.Vec3, w: f32, fh: f32)
pub fn banner_mat(mut g: Geo, mat: Mat, at: math.Vec3, h: f32, dir: math.Vec3, w: f32, fh: f32)
pub fn cone_roof(mut g: Geo, mut rng: Rng, tile: Mat, c: math.Vec3, r: f32, h: f32, scale: f32) -> math.Vec3
pub fn corbel_ring(mut g: Geo, mut rng: Rng, c: math.Vec3, r: f32, z: f32, out: f32, h: f32, mat: Mat)
pub fn round(a: f32) -> math.Vec3
pub fn stepped_gable(mut g: Geo, mat: Mat, base: math.Vec3, s: math.Vec3, r: math.Vec3, hs: f32, rise: f32, depth: f32)
```

### [kit_walls.blood](kit_walls.blood)

```blood
pub struct Frame
pub fn Frame.at(f: Frame, u: f32, z: f32, d: f32) -> math.Vec3
pub fn Frame.boxed(f: Frame, mut g: Geo, mat: Mat, shade: f32, u: (f32, f32), z: (f32, f32), d: (f32, f32), bevel: f32)
pub fn Frame.new(o: math.Vec3, u: math.Vec3, n: math.Vec3) -> Frame
pub struct Hole
pub const PLASTER_LIGHT: f32
pub fn half_timber(mut g: Geo, mut rng: Rng, f: Frame, len: f32, z: (f32, f32), holes: [Hole])
pub fn plaster(mut g: Geo, mut rng: Rng, f: Frame, len: f32, z: (f32, f32), holes: [Hole])
pub fn plaster_with_light_samples(mut g: Geo, mut rng: Rng, f: Frame, len: f32, z: (f32, f32), holes: [Hole], spacing: f32)
pub fn solid(len: f32, z0: f32, z1: f32, holes: [Hole]) -> Vec<((f32, f32), (f32, f32))>
pub fn strut(mut g: Geo, mat: Mat, a: math.Vec3, b: math.Vec3, face: math.Vec3, w: f32)
```

### [kit_woodland.blood](kit_woodland.blood)

```blood
pub fn leaf(mut g: Geo, shade: f32, base: math.Vec3, dir: math.Vec3, len: f32, w: f32)
pub fn leaf_in(mut g: Geo, mat: Mat, shade: f32, base: math.Vec3, dir: math.Vec3, len: f32, w: f32)
pub fn pine(mut g: Geo, mut rng: Rng, at: math.Vec3, h: f32, r: f32)
pub fn planter(mut g: Geo, mut rng: Rng, at: math.Vec3, w: f32, h: f32, tree: f32)
pub fn sapling(mut g: Geo, mut rng: Rng, at: math.Vec3, h: f32)
```

### [kit_workshop.blood](kit_workshop.blood)

```blood
pub fn anvil(mut g: Geo, mut rng: Rng, at: math.Vec3, dir: math.Vec3)
pub fn axe(mut g: Geo, bite: math.Vec3, lean: math.Vec3, rise: f32)
pub fn bench(mut g: Geo, mut rng: Rng, at: math.Vec3, dir: math.Vec3, len: f32, w: f32, h: f32)
pub fn chips(mut g: Geo, mut rng: Rng, at: math.Vec2, along: math.Vec2)
pub fn chopping_block(mut g: Geo, mut rng: Rng, at: math.Vec3, r: f32, h: f32, direction: math.Vec3)
pub fn grindstone(mut g: Geo, mut rng: Rng, at: math.Vec3, axis: math.Vec3, r: f32)
pub fn hammer(mut g: Geo, a: math.Vec3, dir: math.Vec3, side: math.Vec3, len: f32)
pub fn hanging_tools(mut g: Geo, mut rng: Rng, f: Frame, u: (f32, f32), z: f32, reach: f32 = 1.9)
pub fn lantern(mut g: Geo, at: math.Vec3, out: math.Vec3) -> math.Vec3
pub fn plank_stack(mut g: Geo, mut rng: Rng, at: math.Vec3, dir: math.Vec3, len: f32, per_row: u64, rows: u64)
pub fn saw_blade(mut g: Geo, c: math.Vec3, axis: math.Vec3, r: f32, teeth: u64) -> (u64, u64)
pub fn workbench(mut g: Geo, mut rng: Rng, f: Frame, u: (f32, f32), depth: f32, h: f32)
```

### [kit_yard.blood](kit_yard.blood)

```blood
pub fn ball(mut g: Geo, mat: Mat, shade: f32, c: math.Vec3, r: f32, squash: f32)
pub fn broad_leaf(mut g: Geo, shade: f32, base: math.Vec3, dir: math.Vec3, out: math.Vec3, len: f32, w: f32)
pub fn bush(mut g: Geo, mut stream: Rng, at: math.Vec3, r: f32)
pub fn crate_box(mut g: Geo, mut rng: Rng, at: math.Vec3, dir: math.Vec3, w: f32)
pub fn fence(mut g: Geo, mut rng: Rng, a: math.Vec3, b: math.Vec3, h: f32)
pub fn hay_bale(mut g: Geo, mut rng: Rng, at: math.Vec3, dir: math.Vec3, size: math.Vec3)
pub fn moss(mut g: Geo, mut rng: Rng, at: math.Vec3, direction: math.Vec3, r: f32)
pub fn rope(mut g: Geo, mat: Mat, a: math.Vec3, b: math.Vec3, r: f32)
pub fn sheaf(mut g: Geo, mut rng: Rng, at: math.Vec3, h: f32)
pub fn shrub(mut g: Geo, mut rng: Rng, at: math.Vec3, r: f32)
pub fn sign(mut g: Geo, mut rng: Rng, at: math.Vec3, out: math.Vec3, w: f32, h: f32) -> (math.Vec3, math.Vec3)
pub fn sign_back(axes: (math.Vec3, math.Vec3)) -> (math.Vec3, math.Vec3)
pub fn straw_heap(mut g: Geo, at: math.Vec3, r: f32, h: f32, tone: f32)
pub fn trough(mut g: Geo, mut rng: Rng, at: math.Vec3, dir: math.Vec3, len: f32, w: f32, h: f32, fill: Mat)
pub fn wheel(mut g: Geo, mut rng: Rng, c: math.Vec3, axis: math.Vec3, r: f32, w: f32, spokes: u64)
```
