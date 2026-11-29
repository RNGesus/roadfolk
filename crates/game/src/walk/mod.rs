//! Ground-level view of the live simulation. The ordinary toolbar and Game::click
//! handle all edits. Only movement, picking and rendering depend on the camera.
mod ground;
#[cfg(not(target_arch = "wasm32"))]
mod lineup;
mod models;
mod scene;
mod smoke;
use crate::Game;
use ground::{point, surface, STEP};
use macroquad::prelude::*;
use sim::{Map, NodeId, Object, Terrain, World};
pub use smoke::smoke;
#[cfg(not(target_arch = "wasm32"))]
pub use lineup::lineup;

/// The live pens of a pig farm or donkey breeder in herd units, and its flag in them, as
/// `herds` wants them (the map view takes both from the baked sprite).
pub(super) fn herd_ground(donkey: bool) -> (&'static [vox::shape::Pen], Vec2) {
    use std::sync::OnceLock;
    static PENS: OnceLock<[Vec<vox::shape::Pen>; 2]> = OnceLock::new();
    let u = crate::live3d::animals::HERD_UNIT;
    let pens = PENS.get_or_init(|| {
        [&crate::live3d::pigfarm::PENS[..], &crate::live3d::donkeys::PENS[..]].map(|pens| {
            pens.iter()
                .map(|p| vox::shape::Pen { lo: p.lo.map(|c| c / u), hi: p.hi.map(|c| c / u), gate: p.gate.map(|g| g.map(|c| c / u)) })
                .collect()
        })
    });
    // The flag is the southeast neighbour, one step away; turned into the model's frame.
    let flag = Vec2::from_angle(-std::f32::consts::FRAC_PI_3 - scene::MODEL_YAW) * STEP / u;
    (&pens[usize::from(donkey)], flag)
}

/// How far the boulders of a stone heap holding `amount` stand out from its node (the scree
/// round them can be walked on) and how tall it stands, in walk units: measured from the models
/// drawn, the narrowest of the shapes across and the tallest up.
fn rock_extent(amount: u8) -> (f32, f32) {
    use crate::live3d::nature;
    static EXTENTS: std::sync::OnceLock<Vec<(f32, f32)>> = std::sync::OnceLock::new();
    let extents = EXTENTS.get_or_init(|| {
        (0..nature::STONE_SIZES)
            .map(|size| {
                (0..nature::STONE_SHAPES).fold((f32::MAX, 0f32), |(radius, height), shape| {
                    let geo = nature::stone_heap(shape, size).geo;
                    let boulders = geo.vertices.iter().filter(|v| v.position.z > 1.).map(|v| v.position.truncate().length());
                    let top = geo.vertices.iter().map(|v| v.position.z).fold(0., f32::max);
                    (radius.min(boulders.fold(0., f32::max)), height.max(top))
                })
            })
            .map(|(radius, height)| (radius * scene::NATURE_SCALE, height * scene::NATURE_SCALE))
            .collect()
    });
    extents[nature::stone_size(amount).min(extents.len() - 1)]
}

const EYE: f32 = 4.1;
const REACH: f32 = 6. * STEP;
/// How close the walker's eye may come to a wall, trunk or rock.
const BODY: f32 = 0.9;
/// Walls may reach this far past a building's footprint (eaves, steps, props: the size rules in
/// docs/live3d-style.md allow 0.3 low down).
const WALL_REACH: f32 = 0.3;

pub struct Walk {
    pos: Vec2,
    yaw: f32,
    pitch: f32,
    drag: Option<(Vec2, Vec2, bool)>,
    scene: Scene,
}

/// The meshes of a walk, kept by the game between walks so toggling back is instant.
pub use scene::Scene;

impl Walk {
    /// Steps in where the map view was looking: before the headquarters' gate facing home, or
    /// south of the spot the map was centred on, facing north as the map does. `scene` is the
    /// one an earlier walk of this map left behind.
    pub fn enter(game: &Game, scene: Option<Scene>) -> Self {
        let world = &game.world;
        let map = &world.map;
        let hq = world.buildings[world.hq as usize].node;
        let home = point(map, hq).truncate();
        let gate = point(map, world.flags[world.hq_flag() as usize].node).truncate();
        let focus = game
            .node_pos
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| a.distance_squared(game.view.cam).total_cmp(&b.distance_squared(game.view.cam)))
            .map_or(hq, |(n, _)| n as NodeId);
        let (preferred, look_at) = if focus == hq {
            (home + (gate - home) * 2.3, home)
        } else {
            let at = point(map, focus).truncate();
            (at - Vec2::Y * 2.2 * STEP, at)
        };
        let roads: std::collections::HashSet<NodeId> = world.roads.iter().flat_map(|r| r.path.iter().copied()).collect();
        let spawn = (0..map.len() as NodeId)
            .filter(|&n| {
                matches!(map.object[n as usize], Object::None | Object::Field { .. })
                    && Self::obstruction(world, point(map, n).truncate()) <= 0.
            })
            .min_by(|&a, &b| {
                // Off the roads if it can, so carriers don't walk through the camera.
                let cost = |n| point(map, n).truncate().distance(preferred) + if roads.contains(&n) { STEP } else { 0. };
                cost(a).total_cmp(&cost(b))
            })
            .unwrap_or(world.flags[world.hq_flag() as usize].node);
        let pos = point(map, spawn).truncate();
        Self {
            pos,
            yaw: (look_at - pos).to_angle(),
            pitch: if focus == hq { 0.23 } else { -0.04 },
            drag: None,
            scene: scene.filter(|s| s.fits(map)).unwrap_or_else(|| Scene::new(map)),
        }
    }

    /// Where `kind`'s smoke and glows come from on its live model.
    pub fn emitters(&mut self, kind: sim::BuildingKind) -> &[(vox::shape::Emit, Vec3)] {
        self.scene.emitters(kind)
    }

    /// Steps out of the walk, handing back its meshes for the next one.
    pub fn leave(self) -> Scene {
        self.scene
    }

    /// How far `p` is inside something the walker can't stand in (buildings, trunks, rocks), or
    /// a large number in water and off the map; 0 or less where it is free.
    fn obstruction(world: &World, p: Vec2) -> f32 {
        let map = &world.map;
        let Some((n, _)) = surface(map, p) else { return 1e6 };
        if !map.is_interior(n) || map.terrain[n as usize] == Terrain::Water {
            return 1e6;
        }
        let center = point(map, n).truncate();
        let mut depth = match map.object[n as usize] {
            Object::Tree { .. } => 1.2 + BODY * 0.5 - p.distance(center),
            Object::Rock { amount } => rock_extent(amount).0 + BODY * 0.5 - p.distance(center),
            _ => 0f32,
        };
        for b in &world.buildings {
            let base = point(map, b.node).truncate();
            let half = crate::live3d::footprint_half(b.kind.size()) + WALL_REACH + BODY;
            if base.distance_squared(p) < 2. * half * half {
                let local = Vec2::from_angle(-scene::MODEL_YAW).rotate(p - base);
                depth = depth.max(half - local.x.abs().max(local.y.abs()));
            }
        }
        depth
    }

    pub fn node(&self, map: &Map) -> NodeId {
        surface(map, self.pos).expect("walker on terrain").0
    }

    fn forward(&self) -> Vec2 {
        Vec2::from_angle(self.yaw)
    }
    fn right(&self) -> Vec2 {
        -self.forward().perp()
    }

    fn camera(&self, map: &Map) -> Camera3D {
        let eye = self.pos.extend(surface(map, self.pos).unwrap().1 + EYE);
        let dir = (self.forward() * self.pitch.cos()).extend(self.pitch.sin());
        Camera3D {
            position: eye,
            target: eye + dir,
            up: Vec3::Z,
            fovy: 65f32.to_radians(),
            z_near: 0.18,
            z_far: 2000.,
            ..Default::default()
        }
    }

    /// Walks by `delta`, sliding along whatever is in the way. Something that appeared on the
    /// walker (a planted tree, a building placed underfoot) never traps it: any step that leads
    /// out of it is allowed.
    fn move_by(&mut self, world: &World, delta: Vec2) {
        for step in [vec2(delta.x, 0.), vec2(0., delta.y)] {
            let p = self.pos + step;
            let here = Self::obstruction(world, self.pos);
            let there = Self::obstruction(world, p);
            if there <= 0. || (there < here && there < 1e5) {
                self.pos = p;
            }
        }
    }

    pub fn input(&mut self, world: &World, mouse: Vec2, dt: f32, over_ui: bool) -> bool {
        let axis = |plus, minus| is_key_down(plus) as i32 as f32 - is_key_down(minus) as i32 as f32;
        let dt = dt.min(0.08);
        self.yaw -= axis(KeyCode::Right, KeyCode::Left) * dt * 1.7;
        self.pitch += axis(KeyCode::Up, KeyCode::Down) * dt * 1.4;
        if is_mouse_button_pressed(MouseButton::Right) && !over_ui {
            self.drag = Some((mouse, mouse, false));
        }
        if let Some((start, prev, moved)) = &mut self.drag {
            *moved |= mouse.distance(*start) > 3.;
            if *moved {
                let delta = (mouse - *prev) * 0.005;
                self.yaw -= delta.x;
                self.pitch -= delta.y;
            }
            *prev = mouse;
        }
        self.pitch = self.pitch.clamp(-1.4, 1.3);
        let dir = self.forward() * axis(KeyCode::W, KeyCode::S) + self.right() * axis(KeyCode::D, KeyCode::A);
        let speed = if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) {
            29.
        } else {
            16.
        };
        self.move_by(world, dir.normalize_or_zero() * dt * speed);
        is_mouse_button_released(MouseButton::Right) && self.drag.take().is_some_and(|(_, _, moved)| !moved)
    }

    pub fn pick(&self, world: &World, mouse: Vec2) -> Option<NodeId> {
        let cam = self.camera(&world.map);
        let f = (cam.target - cam.position).normalize();
        let r = self.right().extend(0.);
        let ndc = vec2(2. * mouse.x / screen_width() - 1., 1. - 2. * mouse.y / screen_height());
        let dir = (f + (r * ndc.x * screen_width() / screen_height() + r.cross(f) * ndc.y) * (cam.fovy * 0.5).tan()).normalize();
        self.hit(world, cam.position, dir)
    }

    fn hit(&self, world: &World, origin: Vec3, dir: Vec3) -> Option<NodeId> {
        let map = &world.map;
        // Buildings within reach, as boxes the size of their drawn models: the footprint square
        // turned as the model is, up to the model's top (towers and spires included).
        let turn = Vec2::from_angle(-scene::MODEL_YAW);
        let boxes: Vec<(Vec3, f32, f32, NodeId)> = world
            .buildings
            .iter()
            .filter_map(|b| {
                let base = scene::base(map, b);
                let half = crate::live3d::footprint_half(b.kind.size()) + WALL_REACH;
                (base.truncate().distance(origin.truncate()) < REACH + 2. * half)
                    .then(|| (base, half, self.scene.building_height(b.kind), b.node))
            })
            .collect();
        let mut distance = 0.25;
        while distance <= REACH {
            let p = origin + dir * distance;
            let (n, z) = surface(map, p.truncate())?;
            for &(base, half, height, node) in &boxes {
                let local = turn.rotate(p.truncate() - base.truncate());
                if local.x.abs().max(local.y.abs()) < half && p.z < base.z + height {
                    return Some(node);
                }
            }
            let center = point(map, n);
            let radial = p.truncate().distance(center.truncate());
            let hit = match map.object[n as usize] {
                Object::Flag(_) => radial < 1.6 && p.z < center.z + 4.4,
                Object::Tree { .. } => radial < 2. && p.z < center.z + 10.,
                Object::Rock { amount } => {
                    let (radius, height) = rock_extent(amount);
                    radial < radius && p.z < scene::sunk(map, center, radius).z + height
                }
                _ => false,
            };
            if p.z <= z || hit {
                return Some(n);
            }
            distance += 0.35;
        }
        None
    }

    pub fn draw(&mut self, game: &mut Game) {
        // Baking and offscreen passes may switch cameras, so finish them first.
        game.art.prepare_frame(game.view.z());
        let cam = self.camera(&game.world.map);
        self.scene.draw(game, &cam, self.right(), self.forward());
    }

    pub fn build_clear_here(&self, world: &World, kind: sim::BuildingKind, n: NodeId) -> bool {
        Self::build_clear(world, kind, n, self.pos)
    }

    pub(super) fn build_clear(world: &World, kind: sim::BuildingKind, n: NodeId, pos: Vec2) -> bool {
        let Some((here, _)) = surface(&world.map, pos) else { return false };
        here != n && !world.footprint(kind.size(), n).contains(&here)
    }
}
