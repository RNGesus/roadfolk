use super::ground::{meshes, point, surface, STEP};
use super::models::{Animal, Kind, Models};
use crate::{art, hash01, live3d, mill3d, pixfolk, worker_shirt, Game, Tool};
use macroquad::miniquad::{Comparison, PipelineParams};
use macroquad::prelude::*;
use sim::{BuildingKind, Map, NodeId, Object, Walker, WorkerState, GRAIN_RIPE, STEP_TICKS};
use std::collections::HashMap;

const HAZE: Color = Color::new(0.80, 0.86, 0.83, 1.);
const ANIMAL_SCALE: f32 = 0.34 * vox::bake::H / crate::voxart::PX_PER_WORLD;
const SPRITE_SCALE: f32 = STEP / crate::TW;
/// Trees, stones and fields: model units to walk units, as big against the ground as on the map.
pub(super) const NATURE_SCALE: f32 = SPRITE_SCALE * live3d::UNIT;
/// Settlers' sprites, world px to model units.
const FOLK_SCALE: f32 = 0.34;
/// Settlers closer than this to the eye are not drawn: one passing through the camera would
/// fill the screen.
const NEAREST: f32 = 3.5;
/// Turns a live model into the ground frame. In the bake the model's +x front points to the
/// lower left of the screen and +y to the lower right, with the camera looking north: on the
/// ground that puts +x to the southwest and +y to the southeast, so the face the map shows
/// faces south here too, and the flag (southeast) stands off the +y front as it does on the map.
pub(super) const MODEL_YAW: f32 = -3. * std::f32::consts::FRAC_PI_4;
/// The bake's sun (`live3d::SUN`, in model space) turned by [`MODEL_YAW`], so a model is lit
/// on the same faces as its sprite.
pub(super) const SUN: Vec3 = vec3(-0.247_487_4, -0.459_619_4, 0.85);

const VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
uniform mat4 Projection;
uniform mat4 Model;
uniform vec3 Sun;
varying vec2 uv;
varying lowp vec3 tint;
varying highp vec3 world;
varying highp float distanceToEye;
varying highp float grain;
varying highp float height;
void main() {
    uv = texcoord;
    vec4 p = Model * vec4(position,1.0);
    world = p.xyz;
    height = position.z;
    gl_Position = Projection * p;
    distanceToEye = gl_Position.w;
    grain = normal.w;
    float light = 1.0;
    if (length(normal.xyz) > 0.1 && normal.w != 6.0) {
        light = 0.70 + 0.36 * max(0.0,dot(normalize(mat3(Model)*normal.xyz),Sun));
    }
    tint = color0.rgb / 255.0 * light;
}"#;

const FRAGMENT: &str = r#"#version 100
precision highp float;
uniform sampler2D Texture;
uniform float Cut;
varying vec2 uv;
varying lowp vec3 tint;
varying highp vec3 world;
varying highp float distanceToEye;
varying highp float grain;
varying highp float height;
float hash(vec2 p) { return fract(sin(dot(p,vec2(12.9898,78.233))) * 43758.5453); }
float noise(vec2 p) {
    vec2 i=floor(p), t=fract(p); t=t*t*(3.0-2.0*t);
    return mix(mix(hash(i),hash(i+vec2(1,0)),t.x),mix(hash(i+vec2(0,1)),hash(i+vec2(1)),t.x),t.y);
}
void main() {
    if (height > Cut) discard;
    vec4 tex = texture2D(Texture,uv);
    if (tex.a < 0.45) discard;
    vec3 c = tint * tex.rgb;
    if (grain < -0.5) {
        c *= 0.88 + 0.16*noise(world.xy*0.24) + 0.10*noise(world.xy*4.0);
    } else if (grain > 0.5) {
        c *= 0.95 + 0.08*noise(uv*vec2(1.3,4.0));
    }
    gl_FragColor = vec4(mix(c,vec3(0.80,0.86,0.83),smoothstep(65.,205.,distanceToEye)),1.0);
}"#;

struct BuildingMesh {
    meshes: Vec<Mesh>,
    /// The model with its turning part turned through one cycle (the sawmill's blade), or its
    /// other poses (the smelter's fire, the mint's press), as the bake has them: the building's
    /// angle in `Game::sails` picks one, as it does the baked frame on the map.
    frames: Vec<Vec<Mesh>>,
    cycle: f32,
    height: f32,
    /// Where smoke, sparks and glows come from, in model space.
    emitters: Vec<(vox::shape::Emit, Vec3)>,
}

impl BuildingMesh {
    fn new(kind: BuildingKind) -> Self {
        let model = live3d::model(kind).expect("live building");
        let height = model.geo.vertices.iter().map(|v| v.position.z).fold(0., f32::max);
        let (frames, cycle) = match &model.spin {
            Some(spin) => (
                (0..live3d::SPIN_FRAMES)
                    .map(|f| model.geo.turned(spin, spin.cycle * f as f32 / live3d::SPIN_FRAMES as f32).meshes())
                    .collect(),
                spin.cycle,
            ),
            None => (model.poses.iter().map(|g| g.meshes()).collect(), 1.),
        };
        Self {
            meshes: model.geo.meshes(),
            frames,
            cycle,
            height,
            emitters: model.emitters,
        }
    }

    /// The model at `angle` (see `live3d::Baked::frame`).
    fn at(&self, angle: f32) -> &[Mesh] {
        if self.frames.is_empty() {
            return &self.meshes;
        }
        let n = self.frames.len();
        let f = (angle.rem_euclid(self.cycle) / self.cycle * n as f32) as usize;
        &self.frames[f.min(n - 1)]
    }
}

pub struct Scene {
    /// The map the terrain was built for: its size and seed.
    made_for: (u32, u32, u64),
    terrain: Vec<Mesh>,
    buildings: HashMap<BuildingKind, BuildingMesh>,
    mill: Option<mill3d::Mill>,
    material: Material,
    carrier: art::Sprite,
    nature: Models,
    /// A round dot for smoke puffs and glows.
    puff: Texture2D,
}

impl Scene {
    pub(super) fn new(map: &Map) -> Self {
        let material = load_material(
            ShaderSource::Glsl {
                vertex: VERTEX,
                fragment: FRAGMENT,
            },
            MaterialParams {
                uniforms: vec![UniformDesc::new("Cut", UniformType::Float1), UniformDesc::new("Sun", UniformType::Float3)],
                pipeline_params: PipelineParams {
                    depth_test: Comparison::LessOrEqual,
                    depth_write: true,
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .expect("walk scene material");
        Self {
            made_for: Self::key(map),
            terrain: meshes(map),
            buildings: HashMap::new(),
            mill: None,
            material,
            carrier: art::walk_carrier(),
            nature: Models::default(),
            puff: puff_texture(),
        }
    }

    fn key(map: &Map) -> (u32, u32, u64) {
        // The ground never changes during a game; a new game or a loaded one has another.
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        map.height.hash(&mut h);
        map.terrain.iter().for_each(|&t| (t as u8).hash(&mut h));
        (map.w, map.h, h.finish())
    }

    /// Whether this scene's ground is `map`'s.
    pub(super) fn fits(&self, map: &Map) -> bool {
        self.made_for == Self::key(map)
    }

    /// `kind`'s meshes, made the first time they are wanted. The mill has none here (it draws
    /// itself), only its height.
    fn building(&mut self, kind: BuildingKind) -> &BuildingMesh {
        if !self.buildings.contains_key(&kind) {
            let mesh = if kind == BuildingKind::Mill {
                let height = self.mill.get_or_insert_with(mill3d::Mill::new).height();
                BuildingMesh { meshes: Vec::new(), frames: Vec::new(), cycle: 1., height, emitters: Vec::new() }
            } else {
                BuildingMesh::new(kind)
            };
            self.buildings.insert(kind, mesh);
        }
        &self.buildings[&kind]
    }

    /// Where `kind`'s smoke, sparks and glows come from. The game asks for every building's
    /// each frame (to keep its smoke going whether or not it is in view), so this also makes
    /// the meshes of every kind standing before the first frame is drawn.
    pub(super) fn emitters(&mut self, kind: BuildingKind) -> &[(vox::shape::Emit, Vec3)] {
        &self.building(kind).emitters
    }

    /// How tall `kind`'s model stands, once its meshes are made (a tall guess before).
    pub(super) fn building_height(&self, kind: BuildingKind) -> f32 {
        self.buildings.get(&kind).map_or(12., |b| b.height)
    }

    pub(super) fn draw(&mut self, game: &Game, cam: &Camera3D, right: Vec2, forward: Vec2) {
        set_default_camera();
        clear_background(HAZE);
        let sky = Color::from_rgba(122, 176, 207, 255);
        let horizon = screen_height()
            * (0.5
                + (cam.target.z - cam.position.z) / ((cam.target - cam.position).truncate().length() * 2. * (cam.fovy * 0.5).tan()));
        let top = horizon - screen_height() * 0.6;
        draw_rectangle(0., 0., screen_width(), top.max(0.), sky);
        let sky_quad = [
            (0., top, sky),
            (screen_width(), top, sky),
            (screen_width(), horizon, HAZE),
            (0., horizon, HAZE),
        ];
        quad(sky_quad.map(|(x, y, c)| Vertex::new(x, y, 0., 0., 0., c)));
        set_camera(cam);
        self.material.set_uniform("Cut", 10000f32);
        self.material.set_uniform("Sun", SUN);
        gl_use_material(&self.material);
        for m in &self.terrain {
            draw_mesh(m);
        }
        let half_width = (cam.fovy * 0.5).tan() * screen_width() / screen_height();
        let visible = |p: Vec3| {
            let d = p.truncate() - cam.position.truncate();
            d.length_squared() < 205. * 205.
                && d.dot(forward) > -22.
                && d.dot(right).abs() < (d.dot(forward).max(0.) + 22.) * half_width + 22.
        };
        self.draw_roads(game, &visible);
        self.draw_buildings(game, &visible);
        self.draw_scenery(game, &visible);
        self.draw_folk(game, cam, right.extend(0.), forward, &visible);
        self.draw_placement(game, cam);
        gl_use_default_material();
        self.draw_fx(game, cam, right.extend(0.), &visible);
        set_default_camera();
    }

    /// Smoke, steam, sparks and fire glow over working buildings, from the same particles as the
    /// map view: they rise and drift right (east) on screen there, so here they rise and drift
    /// east, whichever way the walker looks.
    fn draw_fx(&self, game: &Game, cam: &Camera3D, right: Vec3, visible: &impl Fn(Vec3) -> bool) {
        use crate::fx::Look;
        use vox::shape::Emit;
        let map = &game.world.map;
        let turn = Vec2::from_angle(MODEL_YAW);
        // World px of the map view to model units: across as drawn, upright foreshortened by the
        // bake's 30° view.
        let (across, up) = (1. / live3d::UNIT, 1. / (live3d::UNIT * 0.866));
        let toward = (cam.position - cam.target).normalize();
        // Back to front, so the translucent puffs blend over one another.
        let mut dots: Vec<(f32, Vec3, f32, Color)> = Vec::new();
        for (i, b) in game.world.buildings.iter().enumerate() {
            let base = point(map, b.node);
            let Some(emitters) = self.buildings.get(&b.kind).map(|m| &m.emitters) else { continue };
            if emitters.is_empty() || !b.is_active() || !visible(base) {
                continue;
            }
            let at = |e: Vec3| base + turn.rotate(e.truncate()).extend(e.z);
            for &(_, e) in emitters.iter().filter(|(k, _)| *k == Emit::Glow) {
                let a = game.fx.glow(i, e.truncate());
                if a > 0.01 {
                    let p = at(e) + toward * 0.3;
                    dots.push((p.distance(cam.position), p, 3. * across * a.sqrt(), Color::new(1.0, 0.5, 0.12, 0.3 * a)));
                    dots.push((p.distance(cam.position) - 0.01, p + toward * 0.02, 1.5 * across, Color::new(1.0, 0.8, 0.4, 0.6 * a)));
                }
            }
            for (from, offset, look) in game.fx.particles(i) {
                let Some(&(_, e)) = emitters.get(from) else { continue };
                let p = at(e) + Vec3::X * offset.x * across - Vec3::Z * offset.y * up;
                let d = p.distance(cam.position);
                match look {
                    Look::Spark { size, color } => dots.push((d, p, size * across * 0.6, color)),
                    Look::Puff { radius, body, cap } => {
                        let r = radius * across;
                        dots.push((d, p, r, body));
                        dots.push((d - 0.01, p + (Vec3::Z * 0.3 - right * 0.25) * r + toward * 0.03, r * 0.62, cap));
                    }
                }
            }
        }
        dots.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, p, r, color) in dots {
            draw_affine_parallelogram(p - right * r + Vec3::Z * r, -Vec3::Z * 2. * r, right * 2. * r, Some(&self.puff), color);
        }
    }

    fn draw_roads(&self, game: &Game, visible: &impl Fn(Vec3) -> bool) {
        let world = &game.world;
        let map = &world.map;
        for r in &world.roads {
            // Roads with a donkey are wider and gravelled, as on the map (`roads::Kind::Busy`).
            let (edge, dirt, scale) = if r.donkey.is_some() {
                (Color::from_rgba(140, 131, 112, 255), Color::from_rgba(176, 166, 142, 255), 1.27)
            } else {
                (Color::from_rgba(145, 118, 82, 255), Color::from_rgba(189, 159, 113, 255), 1.)
            };
            for ab in r.path.windows(2) {
                if !visible(point(map, ab[0])) && !visible(point(map, ab[1])) {
                    continue;
                }
                strip(map, ab[0], ab[1], 1.65 * scale, 0.09, edge);
                strip(map, ab[0], ab[1], 1.28 * scale, 0.12, dirt);
            }
            // Round every node, so a bend has no notch of grass on its outside.
            for &n in &r.path {
                let p = point(map, n);
                if visible(p) {
                    patch(map, p.truncate(), 1.65 * scale, 0.09, edge);
                    patch(map, p.truncate(), 1.28 * scale, 0.12, dirt);
                }
            }
        }
    }

    fn draw_buildings(&mut self, game: &Game, visible: &impl Fn(Vec3) -> bool) {
        let world = &game.world;
        let map = &world.map;
        for (i, b) in world.buildings.iter().enumerate() {
            let p = point(map, b.node);
            if !visible(p) {
                continue;
            }
            strip(
                map,
                b.node,
                world.flags[b.flag as usize].node,
                0.83,
                0.10,
                Color::from_rgba(179, 151, 107, 255),
            );
            let radius = live3d::footprint_half(b.kind.size());
            patch(map, p.truncate(), radius * 1.15, 0.055, Color::from_rgba(145, 134, 94, 255));
            let angle = game.sails.get(i).map_or(0., |s| s.0);
            let transform = Mat4::from_translation(p) * Mat4::from_rotation_z(MODEL_YAW);
            unsafe {
                get_internal_gl().quad_gl.push_model_matrix(transform);
            }
            // Under construction it rises out of the ground as on the map (`draw_rising`): none
            // of it before the first materials come, all of it when done.
            let height = self.building(b.kind).height;
            let cut = height * b.build_fraction();
            if b.kind == BuildingKind::Mill {
                let mill = self.mill.get_or_insert_with(mill3d::Mill::new);
                if b.is_active() {
                    mill.draw_model(angle);
                } else {
                    mill.draw_rising(cut);
                }
                gl_use_material(&self.material);
            } else {
                let model = &self.buildings[&b.kind];
                if !b.is_active() {
                    self.material.set_uniform("Cut", cut);
                }
                for mesh in model.at(if b.is_active() { angle } else { 0. }) {
                    draw_mesh(mesh);
                }
                if !b.is_active() {
                    self.material.set_uniform("Cut", 10000f32);
                }
            }
            if !b.is_active() {
                // Scaffolding a little above the work done, so the walls rise inside it.
                let wood = Color::from_rgba(150, 100, 57, 255);
                let r = radius * 0.83;
                let h = (cut + 1.2).max(2.4);
                for x in [-r, r] {
                    for y in [-r, r] {
                        solid(vec3(x, y, h * 0.5), vec3(0.35, 0.35, h), wood);
                    }
                    for z in (1..).map(|k| k as f32 * 3.).take_while(|&z| z < h - 1.) {
                        solid(vec3(x, 0., z), vec3(0.22, 2. * r, 0.22), wood);
                        solid(vec3(0., x, z), vec3(2. * r, 0.22, 0.22), wood);
                    }
                    solid(vec3(x, 0., h - 0.45), vec3(0.25, 2. * r, 0.32), wood);
                    solid(vec3(0., x, h - 0.45), vec3(2. * r, 0.25, 0.32), wood);
                }
            }
            unsafe {
                get_internal_gl().quad_gl.pop_model_matrix();
            }
        }
    }

    fn draw_scenery(&mut self, game: &Game, visible: &impl Fn(Vec3) -> bool) {
        let map = &game.world.map;
        for n in 0..map.len() as NodeId {
            let p = point(map, n);
            if !visible(p) {
                continue;
            }
            let variant = (n.wrapping_mul(2654435761) >> 7) as usize;
            let yaw = hash01(n) * std::f32::consts::TAU;
            match map.object[n as usize] {
                Object::Tree { age } => {
                    let pine = game.is_pine(n);
                    let young = (age as f32) < sim::TREE_MATURE as f32 * live3d::nature::YOUNG_UNTIL;
                    let scale = crate::tree_scale(NATURE_SCALE, age, n);
                    let kind = Kind::Tree {
                        pine,
                        variant: if young {
                            0
                        } else {
                            variant % if pine { live3d::nature::PINES } else { live3d::nature::OAKS }
                        },
                        young,
                    };
                    patch(map, p.truncate(), scale * 2.3, 0.055, Color::from_rgba(102, 123, 72, 255));
                    self.nature
                        .draw(kind, p, yaw, if young { scale / live3d::nature::YOUNG_SIZE } else { scale });
                }
                Object::Rock { amount } => {
                    let kind = Kind::Stones {
                        shape: (variant >> 3) % live3d::nature::STONE_SHAPES,
                        size: live3d::nature::stone_size(amount),
                    };
                    self.nature.draw(kind, p, yaw, NATURE_SCALE);
                }
                Object::Field { age } => {
                    let scale = NATURE_SCALE;
                    let bed = field_bed(map, p, live3d::nature::FIELD_HALF * scale);
                    let stage = live3d::nature::field_stage(age as f32 / GRAIN_RIPE as f32);
                    // Square to the buildings, so a field is the diamond it is on the map.
                    self.nature.draw(Kind::Soil, bed, MODEL_YAW, scale);
                    self.nature.draw(Kind::Grain(stage), bed, MODEL_YAW, scale);
                }
                Object::Flag(id) => {
                    solid(p + Vec3::Z * 2.15, vec3(0.25, 0.25, 4.3), Color::from_rgba(96, 70, 44, 255));
                    // The cloth waves as the map's does, and takes the sun on whichever side.
                    let t = get_time() as f32 * 4. + id as f32;
                    let sway = |k: f32| vec3(0., (t - k).sin() * 0.22 * k, 0.);
                    let blue = Color::from_rgba(52, 100, 193, 255);
                    let cloth = [
                        [vec3(0., 0., 4.25), vec3(0.9, 0.34, 4.16) + sway(1.), vec3(0.9, 0.34, 3.13) + sway(1.), vec3(0., 0., 2.98)],
                        [
                            vec3(0.9, 0.34, 4.16) + sway(1.),
                            vec3(2.1, 0.06, 4.02) + sway(2.),
                            vec3(1.95, 0.10, 3.38) + sway(2.),
                            vec3(0.9, 0.34, 3.13) + sway(1.),
                        ],
                    ];
                    for half in cloth {
                        lit_face(half.map(|v| p + v), blue, true);
                    }
                }
                _ => {}
            }
        }
    }

    fn draw_folk(&mut self, game: &Game, cam: &Camera3D, right: Vec3, forward: Vec2, visible: &impl Fn(Vec3) -> bool) {
        let world = &game.world;
        let map = &world.map;
        let folk = game.art.walk_folk();
        let pose = |w: &Walker, id: u32| {
            let a = point(map, w.pos);
            let b = w.next.map_or(a, |n| point(map, n));
            let t = ((w.step as f32 + game.alpha()) / STEP_TICKS as f32).min(1.);
            let delta = w.next.map_or(Vec2::from_angle(hash01(id) * std::f32::consts::TAU), |_| (b - a).truncate());
            (
                a.lerp(b, t),
                delta.to_angle(),
                vec2(delta.dot(right.truncate()), -delta.dot(forward) * 0.6),
                crate::voxart::walk_phase(w.path.len(), t),
            )
        };
        let mut figure = |w: &Walker, id, shirt, load: Option<sim::Ware>, donkey| {
            let (p, yaw, dir, phase) = pose(w, id);
            if !visible(p) || p.truncate().distance(cam.position.truncate()) < NEAREST {
                return;
            }
            let scale = FOLK_SCALE;
            if donkey {
                let frame = crate::voxart::walk_frame(w.is_moving(), phase);
                self.nature.draw(Kind::Animal(Animal::PackDonkey, frame), p, yaw, ANIMAL_SCALE);
            } else if let Some(px) = folk {
                let (body, cloth) = px.person(dir, w.is_moving(), phase, load.is_some());
                body.billboard(p, right, scale, WHITE);
                cloth.billboard(p, right, scale, crate::shirt_tint(shirt));
            } else {
                self.carrier.billboard(p, right, scale, WHITE);
            }
            if let (Some(px), Some(ware)) = (folk, load) {
                let h = if donkey {
                    vox::nature::DONKEY_LOAD_Z * ANIMAL_SCALE
                } else {
                    pixfolk::HEAD_TOP * scale
                };
                px.ware(crate::ware_index(ware)).billboard(p + Vec3::Z * h, right, scale, WHITE);
            }
        };
        // Wares waiting at the flags, in the map's places round the pole (`Game::draw_flag`).
        if let Some(px) = folk {
            const SLOTS: [(f32, f32); 8] =
                [(-6.0, 1.0), (6.0, 1.0), (-4.0, 5.0), (4.0, 5.0), (-9.0, -3.0), (9.0, -3.0), (0.0, 7.0), (0.0, -4.0)];
            for flag in &world.flags {
                let base = point(map, flag.node);
                if flag.goods.is_empty() || !visible(base) {
                    continue;
                }
                for (i, gid) in flag.goods.iter().enumerate() {
                    let (dx, dy) = SLOTS[i % SLOTS.len()];
                    let at = grounded(map, base.truncate() + vec2(dx, -dy) * SPRITE_SCALE, 0.);
                    px.ware(crate::ware_index(world.goods[gid].ware)).billboard(at, right, FOLK_SCALE, WHITE);
                }
            }
        }
        for (i, c) in world.carriers.iter().enumerate() {
            figure(
                &c.walker,
                i as u32,
                pixfolk::CARRIER_SHIRT,
                c.carrying.map(|id| world.goods[&id].ware),
                c.donkey,
            );
        }
        let t = get_time() as f32;
        for (i, w) in world.workers.iter().enumerate() {
            if w.state == WorkerState::Inside {
                continue;
            }
            // At work in the field, as on the map: beside the tree, stone, field or water,
            // facing it, swinging the tool.
            if let (Some(px), Some((pose, at, toward))) = (folk, work_spot(game, i)) {
                if visible(at) && at.truncate().distance(cam.position.truncate()) >= NEAREST {
                    let dir = vec2(toward.dot(right.truncate()), -toward.dot(forward) * 0.6);
                    let (body, cloth) = px.worker(pose, dir, game.work_frame(pose, i as u32, t));
                    body.billboard(at, right, FOLK_SCALE, WHITE);
                    cloth.billboard(at, right, FOLK_SCALE, crate::shirt_tint(worker_shirt(w.kind)));
                }
                continue;
            }
            figure(&w.walker, i as u32, worker_shirt(w.kind), w.carrying, false);
        }
        for (&id, a) in &world.animals {
            let (p, yaw, _, phase) = pose(&a.walker, id);
            if visible(p) {
                let frame = if !a.walker.is_moving() && (world.tick / 60 + u64::from(id)).is_multiple_of(3) {
                    vox::nature::GRAZE
                } else {
                    crate::voxart::walk_frame(a.walker.is_moving(), phase)
                };
                self.nature
                    .draw(Kind::Animal(Animal::Deer { stag: id.is_multiple_of(3) }, frame), p, yaw, ANIMAL_SCALE);
            }
        }
        let turn = Vec2::from_angle(MODEL_YAW);
        let unit = live3d::animals::HERD_UNIT;
        for (i, b) in world.buildings.iter().enumerate() {
            let base = point(map, b.node);
            if !visible(base) || !matches!(b.kind, BuildingKind::PigFarm | BuildingKind::DonkeyBreeder) {
                continue;
            }
            for a in game.herds.views(i) {
                let animal = if a.donkey {
                    Animal::Donkey { young: a.young }
                } else {
                    Animal::Pig { young: a.young }
                };
                // Herds walk in herd units; the pens' floor is the model's ground, unless the hill
                // under it rises higher.
                let at = base.truncate() + turn.rotate(a.pos * unit);
                let ground = surface(map, at).map_or(base.z, |(_, z)| z.max(base.z));
                let frame = crate::voxart::walk_frame(a.moving, a.phase);
                self.nature.draw(
                    Kind::Animal(animal, frame),
                    at.extend(ground + 0.05),
                    MODEL_YAW + a.heading.to_angle(),
                    unit,
                );
            }
        }
    }

    fn draw_placement(&self, game: &Game, cam: &Camera3D) {
        let world = &game.world;
        let map = &world.map;
        if matches!(game.tool, Tool::Build(_) | Tool::Flag) {
            // For mines and fishers, what lies underneath too, as on the map: the wanted
            // deposit bright, the others faint.
            let wanted = match game.tool {
                Tool::Build(k) => match k.spec().job {
                    sim::Job::Mine { deposit, .. } => Some(deposit),
                    sim::Job::Field { task: sim::Task::Fish, .. } => Some(sim::Deposit::Fish),
                    _ => None,
                },
                _ => None,
            };
            for n in 0..map.len() as NodeId {
                let p = point(map, n);
                if p.distance_squared(cam.position) > super::REACH * super::REACH {
                    continue;
                }
                let r = map.resource[n as usize];
                if wanted.is_some() && r.kind != sim::Deposit::None && map.object[n as usize] == Object::None {
                    let c = crate::deposit_color(r.kind);
                    // Faint: most of the way to the grass.
                    let grass = Color::from_rgba(110, 132, 78, 255);
                    let mix = if Some(r.kind) == wanted { 0. } else { 0.65 };
                    let c = Color::new(c.r + (grass.r - c.r) * mix, c.g + (grass.g - c.g) * mix, c.b + (grass.b - c.b) * mix, 1.);
                    patch(map, p.truncate() + vec2(1.4, 1.4), 0.6 + r.amount as f32 * 0.14, 0.2, c);
                }
                let valid = match game.tool {
                    Tool::Build(k) => world.can_place(k, n) && super::Walk::build_clear(world, k, n, cam.position.truncate()),
                    _ => world.can_place_flag(n),
                };
                if valid {
                    let mark = Color::from_rgba(221, 230, 187, 255);
                    face(
                        [vec2(-0.65, 0.), vec2(0., 0.65), vec2(0.65, 0.), vec2(0., -0.65)]
                            .map(|d| grounded(map, p.truncate() + d, 0.22)),
                        mark,
                    );
                }
            }
        }
        let green = Color::from_rgba(146, 242, 142, 255);
        if let (Tool::Road, Some(start)) = (game.tool, game.road_start) {
            outline(map, start, green);
        }
        if let Some(n) = game.hover {
            let red = Color::from_rgba(240, 94, 77, 255);
            let valid = match game.tool {
                Tool::Build(k) => world.can_place(k, n) && super::Walk::build_clear(world, k, n, cam.position.truncate()),
                Tool::Flag => world.can_place_flag(n),
                Tool::Road => match game.road_start {
                    None => world.flag_at(n).is_some(),
                    Some(start) => {
                        if let Some(path) = world.find_road_path(start, n) {
                            let mut a = start;
                            for b in path {
                                strip(map, a, b, 0.7, 0.24, green);
                                a = b;
                            }
                            true
                        } else {
                            start == n
                        }
                    }
                },
                Tool::Inspect => true,
            };
            if game.tool != Tool::Inspect {
                let color = if valid { green } else { red };
                outline(map, n, color);
                if let Tool::Build(k) = game.tool {
                    for f in world.footprint(k.size(), n) {
                        outline(map, f, color);
                    }
                    if let Some(f) = map.neighbor(n, sim::map::SE) {
                        strip(map, n, f, 0.35, 0.26, color);
                    }
                }
            }
        }
    }
}

/// Where worker `i` stands at work in the field (as `Game::work_pose` places it on the map), in
/// what pose, and which way (on the ground) it faces.
fn work_spot(game: &Game, i: usize) -> Option<(crate::Pose, Vec3, Vec2)> {
    use crate::Pose;
    let world = &game.world;
    let map = &world.map;
    let w = &world.workers[i];
    if w.state != WorkerState::Working {
        return None;
    }
    let target = w.target?;
    let sim::Job::Field { task, .. } = w.kind.spec().job else { return None };
    let tp = point(map, target).truncate();
    // Left or right of the spot (east or west, the map's left and right), a little south of it.
    let side = if hash01((i as u32).wrapping_mul(31).wrapping_add(target)) < 0.5 { -1. } else { 1. };
    let beside = |p: Vec2, d: f32| (p + vec2(side * d, -1.5) * SPRITE_SCALE, vec2(-side, 0.));
    let ((at, toward), pose) = match task {
        sim::Task::CutTree => (beside(tp, 7.), Pose::Chop),
        sim::Task::Quarry => (beside(tp, 9.), Pose::Pick),
        sim::Task::PlantTree => (beside(tp, 5.), Pose::Dig),
        sim::Task::Farm => match map.object[target as usize] {
            Object::Field { age } if age >= GRAIN_RIPE => (beside(tp, 8.), Pose::Reap),
            _ => (beside(tp, 4.), Pose::Sow),
        },
        sim::Task::Fish => {
            let water = map
                .neighbors(target)
                .find(|&nb| map.resource[nb as usize].kind == sim::Deposit::Fish)
                .or_else(|| map.neighbors(target).find(|&nb| map.terrain[nb as usize] == sim::Terrain::Water))?;
            let wp = point(map, water).truncate();
            ((tp.lerp(wp, 0.3), wp - tp), Pose::Fish)
        }
        sim::Task::Hunt => {
            let prey = w.prey.and_then(|id| world.animals.get(&id)).map_or(tp, |a| {
                let from = point(map, a.walker.pos);
                let to = a.walker.next.map_or(from, |n| point(map, n));
                from.lerp(to, (a.walker.step as f32 / STEP_TICKS as f32).min(1.)).truncate()
            });
            (beside(prey, 14.), Pose::Shoot)
        }
    };
    Some((pose, grounded(map, at, 0.), toward))
}

/// Level the seedbed (turned by [`MODEL_YAW`]) across the terrain triangles and join its exposed
/// edges to the hillside. Even the first green tips stay above ground.
fn field_bed(map: &Map, center: Vec3, half: f32) -> Vec3 {
    // The bed lies within one ring of terrain faces round its node, so the ground under it peaks
    // at the node or on its rim; the rim is sampled finely enough to follow the faces' creases.
    const PER_SIDE: usize = 6;
    let turn = Vec2::from_angle(MODEL_YAW);
    let corners = [vec2(-1., -1.), vec2(1., -1.), vec2(1., 1.), vec2(-1., 1.)];
    let rim: Vec<Vec3> = (0..4 * PER_SIDE)
        .map(|i| {
            let (side, t) = (i / PER_SIDE, (i % PER_SIDE) as f32 / PER_SIDE as f32);
            let local = corners[side].lerp(corners[(side + 1) % 4], t) * half;
            grounded(map, center.truncate() + turn.rotate(local), 0.)
        })
        .collect();
    let top = rim.iter().fold(center.z, |z, p| z.max(p.z)) + 0.035;
    for i in 0..rim.len() {
        let (a, b) = (rim[i], rim[(i + 1) % rim.len()]);
        face(
            [a, b, b.truncate().extend(top), a.truncate().extend(top)],
            Color::from_rgba(108, 82, 55, 255),
        );
    }
    center.truncate().extend(top)
}

/// A white disc with a soft rim, for puffs and glows.
fn puff_texture() -> Texture2D {
    const N: u16 = 32;
    let mut image = Image::gen_image_color(N, N, Color::new(1., 1., 1., 0.));
    for y in 0..N {
        for x in 0..N {
            let d = vec2(x as f32 + 0.5, y as f32 + 0.5).distance(Vec2::splat(N as f32 * 0.5)) / (N as f32 * 0.5);
            image.set_pixel(x as u32, y as u32, Color::new(1., 1., 1., ((1. - d) * 6.).clamp(0., 1.)));
        }
    }
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Linear);
    texture
}

fn grounded(map: &Map, p: Vec2, lift: f32) -> Vec3 {
    p.extend(surface(map, p).map_or(0., |(_, z)| z) + lift)
}

fn face(points: [Vec3; 4], color: Color) {
    quad(points.map(|p| {
        let mut v = Vertex::new2(p, Vec2::ZERO, color);
        v.normal.w = -1.;
        v
    }));
}

/// A quad lit by the sun on its front (counter-clockwise seen from there), or on both sides when
/// it is thin cloth.
fn lit_face(points: [Vec3; 4], color: Color, cloth: bool) {
    let mut normal = (points[1] - points[0]).cross(points[3] - points[0]).normalize_or_zero();
    if cloth && normal.dot(SUN) < 0. {
        normal = -normal;
    }
    quad(points.map(|p| {
        let mut v = Vertex::new2(p, Vec2::ZERO, color);
        v.normal = normal.extend(0.);
        v
    }));
}

/// A box lit by the sun on each face (`draw_cube` gives its faces no normals, so they would
/// all be one flat colour).
fn solid(center: Vec3, size: Vec3, color: Color) {
    let h = size * 0.5;
    for (n, u, v) in [(Vec3::X, Vec3::Y, Vec3::Z), (Vec3::Y, Vec3::Z, Vec3::X), (Vec3::Z, Vec3::X, Vec3::Y)] {
        for n in [n, -n] {
            let (u, v) = if n.max_element() > 0. { (u, v) } else { (v, u) };
            let c = center + n * h;
            lit_face([c - u * h - v * h, c + u * h - v * h, c + u * h + v * h, c - u * h + v * h], color, false);
        }
    }
}

fn quad(v: [Vertex; 4]) {
    unsafe {
        let gl = get_internal_gl().quad_gl;
        gl.texture(None);
        gl.draw_mode(DrawMode::Triangles);
        gl.geometry(&v, &[0, 1, 2, 0, 2, 3]);
    }
}

fn strip(map: &Map, a: NodeId, b: NodeId, width: f32, lift: f32, color: Color) {
    let a = point(map, a).truncate();
    let b = point(map, b).truncate();
    let side = (b - a).normalize_or_zero().perp() * width;
    for i in 0..4 {
        let x = a.lerp(b, i as f32 / 4.);
        let y = a.lerp(b, (i + 1) as f32 / 4.);
        let edges = |p: Vec2| {
            let wear = (p.x * 0.57 + p.y * 0.84).sin() * 0.045 + (p.y * 1.74).cos() * 0.04;
            [p - side * (1. + wear), p + side * (1. - wear)]
        };
        let [xl, xr] = edges(x);
        let [yl, yr] = edges(y);
        face([xl, xr, yr, yl].map(|p| grounded(map, p, lift)), color);
    }
}

fn patch(map: &Map, p: Vec2, r: f32, lift: f32, color: Color) {
    for i in 0..8 {
        let rim = |j| p + Vec2::from_angle(j as f32 * std::f32::consts::TAU / 8.) * r;
        face([p, rim(i), rim(i + 1), p].map(|q| grounded(map, q, lift)), color);
    }
}

fn outline(map: &Map, n: NodeId, color: Color) {
    let p = point(map, n).truncate();
    for i in 0..6 {
        let d = |j| Vec2::from_angle((j as f32 + 0.5) * std::f32::consts::TAU / 6.);
        face(
            [p + d(i) * 5.6, p + d(i + 1) * 5.6, p + d(i + 1) * 5.2, p + d(i) * 5.2].map(|q| grounded(map, q, 0.24)),
            color,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The walk's light is the bake's sun turned with the models, so a model's faces are lit
    /// in first person as on its sprite.
    #[test]
    fn the_sun_turns_with_the_models() {
        let turned = Vec2::from_angle(MODEL_YAW).rotate(live3d::SUN.truncate()).extend(live3d::SUN.z);
        assert!(turned.distance(SUN) < 1e-4, "{turned} != {SUN}");
    }

    /// The model's +x front points southwest and +y southeast, so its fronts face south (towards
    /// a viewer looking north, as the map does) and the flag lies off the +y front.
    #[test]
    fn models_face_the_way_they_do_on_the_map() {
        let turn = Vec2::from_angle(MODEL_YAW);
        let (x, y) = (turn.rotate(Vec2::X), turn.rotate(Vec2::Y));
        assert!(x.x < 0. && x.y < 0., "+x is not southwest: {x}");
        assert!(y.x > 0. && y.y < 0., "+y is not southeast: {y}");
        let flag = Vec2::from_angle(-std::f32::consts::FRAC_PI_3);
        assert!(flag.dot(y) > flag.dot(x), "the flag is off the wrong front");
    }
}
