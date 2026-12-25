# Live models in Blood

All files use `namespace live3d`. The package has no host or GPU capabilities. Run `export BLOOD_CC=clang-19` from `blood/`, then `blood map --sig pkg/live3d` for the current signatures. The file map below records the foundational port. Follow the file links for fields, variant definitions and units.

## Building and bake entry points

- `bakery()` and `well()` return bare models. `model(kind, hq_size)` adds the same greenery to every pose. `models(hq_size)` returns the available models in Rust bake order. The current dispatcher covers Bakery and Well. Add new builders to both functions in [models.blood](models.blood).
- A `Model` owns `geo`, `poses`, `emitters`, `lamp`, `pens`, `spin`, `fine` and `silhouette_shadow`. `footprint` and `anchor` make the Rust site size and model origin explicit. `footprint_half` gives model units, `top` gives projected pixels. Pose selection uses `bakery_phase(flour)` and `well_phase(remaining)`.
- `Geo.vertices` contains `scene.SceneLitVertex` in Z-up model space. `Geo.indices` is a triangle list of `u32`. On model vertices, `a` is `(part % 255) + 1` and `nw` is `mat.grain().code()`. Preserve both through batching. The shader reserves codes 9 through 11. `light_courses`, `light_bevels`, `light_faces` and `light_blocks` contain vertex offsets into this mesh.
- Pass `mut g` and `mut rng` to drawing functions. `g.one_part` groups primitives for ink. `g.roof_top` excludes ornaments from `roof_max_z`. The `Spin.vertices` pair is half-open. `Geo.turned` copies the mesh for a spin frame. `Geo.transform` applies a Z rotation then a translation. `Geo.merge` appends geometry and rebases lighting and indices.
- Rust `kit::stone` is `stone`. Rust `stonework::stone` is `dressed_stone`. The wall tuple is `(Frame, f32, Vec<Hole>)`. `outcrop` takes beds with three coordinate pairs and a vector of dressings. Frame, Gable, Boulder and Arch operations use method syntax.
- `pennant_map` and `pennant_walk` return direct-draw geometry with opacity in `a`. Pass game time in seconds. Both views use code 10 on the cloth. The map draws the cloth first and the walk draws the post first.

[collections.blood](collections.blood) holds private collection helpers. [live3d_tests.blood](live3d_tests.blood) contains the Rust reference values and geometry checks. [package.blood](package.blood) declares the dependencies.

## Public signatures by file

### [live3d.blood](live3d.blood)

```blood
pub enum Emit
pub struct Geo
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
pub fn models(hq_size: sim.Size) -> Vec<(sim.BuildingKind, Model)>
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
pub fn plate(mut g: Geo, mat: Mat, shade: f32, at: math.Vec3, axes: (math.Vec3, math.Vec3), outline: [(f32, f32)], thick: f32)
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
pub fn hanging_tools(mut g: Geo, mut rng: Rng, f: Frame, u: (f32, f32), z: f32)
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
