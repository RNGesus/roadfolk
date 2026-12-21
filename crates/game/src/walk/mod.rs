//! Ground-level view of the live simulation. The ordinary toolbar and Game::click
//! handle all edits. Only movement, picking and rendering depend on the camera.
mod contact;
mod ground;
#[cfg(not(target_arch = "wasm32"))]
mod lineup;
mod occlusion;
pub(crate) use occlusion::Trace as BuildingLightTrace;
mod gpu;
mod models;
pub(crate) mod portals;
mod regions;
mod ruins;
mod scene;
mod shade;
mod smoke;
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) mod steering;
mod yards;
use crate::Game;
use ground::{STEP, point, surface};
#[cfg(not(target_arch = "wasm32"))]
pub use lineup::{animal_turntables, lineup, nature_lineup, ruin_lineup};
use macroquad::prelude::*;
pub(crate) use ruins::map_turn;
use sim::{Map, NodeId, Object, Regions, Terrain, World};
pub use smoke::{dig_smoke, smoke};

/// The live pens of a pig farm or donkey breeder in herd units, and its flag in them, as
/// `herds` wants them (the map view takes both from the baked sprite).
pub(super) fn herd_ground(donkey: bool) -> (&'static [crate::live3d::Pen], Vec2) {
    use std::sync::OnceLock;
    static PENS: OnceLock<[Vec<crate::live3d::Pen>; 2]> = OnceLock::new();
    let u = crate::live3d::animals::HERD_UNIT;
    let pens = PENS.get_or_init(|| {
        [
            &crate::live3d::pigfarm::PENS[..],
            &crate::live3d::donkeys::PENS[..],
        ]
        .map(|pens| {
            pens.iter()
                .map(|p| crate::live3d::Pen {
                    lo: p.lo.map(|c| c / u),
                    hi: p.hi.map(|c| c / u),
                    gate: p.gate.map(|g| g.map(|c| c / u)),
                })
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
                    let boulders = geo
                        .vertices
                        .iter()
                        .filter(|v| v.position.z > 1.)
                        .map(|v| v.position.truncate().length());
                    let top = geo.vertices.iter().map(|v| v.position.z).fold(0., f32::max);
                    (radius.min(boulders.fold(0., f32::max)), height.max(top))
                })
            })
            .map(|(radius, height)| (radius * scene::NATURE_SCALE, height * scene::NATURE_SCALE))
            .collect()
    });
    extents[nature::stone_size(amount).min(extents.len() - 1)]
}

pub(super) const EYE: f32 = 4.1;
const REACH: f32 = 6. * STEP;
/// The walker finds a ruin on coming within this many steps of its footprint (node distance)...
pub const FIND_NEAR: u32 = 3;
/// ...or on looking at it: the centre of the view rests on its stones within this many steps.
pub const FIND_SIGHT: f32 = 12.;
/// How close the walker's eye may come to a wall, trunk or rock.
const BODY: f32 = 0.9;
/// Walls may reach this far past a building's footprint (eaves, steps, props: the size rules in
/// docs/live3d-style.md allow 0.3 low down).
const WALL_REACH: f32 = 0.3;

pub struct Walk {
    pos: Vec2,
    /// The spot the walk first faced, which `circle` walks round.
    focus: Vec2,
    yaw: f32,
    pitch: f32,
    drag: Option<(Vec2, Vec2, bool)>,
    scene: Scene,
    region_notice: regions::Notice,
    /// The notice for the ruin found last, while it fades.
    found_notice: Option<regions::Found>,
    travel_from: Option<sim::Portal>,
    arrived: Option<f64>,
}

/// The meshes of a walk, kept by the game between walks so toggling back is instant.
pub use scene::Scene;

impl Walk {
    #[cfg(target_arch = "wasm32")]
    pub fn pose(&self) -> (Vec2, f32, f32) {
        (self.pos, self.yaw, self.pitch)
    }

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
            .min_by(|(_, a), (_, b)| {
                a.distance_squared(game.view.cam)
                    .total_cmp(&b.distance_squared(game.view.cam))
            })
            .map_or(hq, |(n, _)| n as NodeId);
        // Stand square to the passage on the courtyard diameter when
        // entering the walk directly on the shrine.
        let shrine = world
            .ruins
            .at(focus)
            .filter(|r| r.node == focus && r.kind == sim::RuinKind::Shrine);
        let (preferred, look_at, pitch) = if focus == hq {
            // The new flag is two steps out. Keep it close enough to work
            // from spawn while framing the taller spires above it.
            if world.hq_size() == sim::Size::Castle {
                (home + (gate - home) * 2.0, home, 0.29)
            } else {
                (home + (gate - home) * 2.3, home, 0.23)
            }
        } else if let Some(ruin) = shrine {
            let (base, yaw) = ruins::place(map, ruin);
            let gate =
                base.truncate() + Vec2::from_angle(yaw).rotate(crate::live3d::ruins::shrine_gate());
            (gate - Vec2::Y * 3.8 * STEP, gate, 16f32.to_radians())
        } else {
            let at = point(map, focus).truncate();
            (at - Vec2::Y * 2.2 * STEP, at, -0.04)
        };
        let roads: std::collections::HashSet<NodeId> = world
            .roads
            .iter()
            .flat_map(|r| r.path.iter().copied())
            .collect();
        let spawn = (0..map.len() as NodeId)
            .filter(|&n| {
                matches!(map.object[n as usize], Object::None | Object::Field { .. })
                    && Self::obstruction(world, point(map, n).truncate()) <= 0.
            })
            .min_by(|&a, &b| {
                // Off the roads if it can, so carriers don't walk through the camera.
                let cost = |n| {
                    point(map, n).truncate().distance(preferred)
                        + if roads.contains(&n) { STEP } else { 0. }
                };
                cost(a).total_cmp(&cost(b))
            })
            .unwrap_or(world.flags[world.hq_flag() as usize].node);
        // Snapping to a hex moves the camera off axis. Keep the usual
        // fallback if the exact approach is occupied or crosses a road.
        let (spawn, pos) = match surface(map, preferred) {
            Some((n, _))
                if shrine.is_some()
                    && !roads.contains(&n)
                    && Self::obstruction(world, preferred) <= 0. =>
            {
                (n, preferred)
            }
            _ => (spawn, point(map, spawn).truncate()),
        };
        let scene = scene
            .filter(|s| s.fits(world))
            .unwrap_or_else(|| Scene::new(world, &game.regions));
        let region_notice = regions::Notice::new(game.regions.at(spawn));
        Self {
            pos,
            focus: look_at,
            yaw: (look_at - pos).to_angle(),
            pitch,
            drag: None,
            scene,
            region_notice,
            found_notice: None,
            travel_from: None,
            arrived: None,
        }
    }

    /// Walks round the spot first faced by `angle` radians (counter-clockwise seen from above),
    /// still facing it: π looks at it from behind. `steps` nodes away from it if given, else as
    /// far as before; steps out further if that spot is taken. False, staying put, if there is
    /// no room out there (off the map, in water).
    pub fn circle(&mut self, world: &World, angle: f32, steps: Option<f32>) -> bool {
        let arm = Vec2::from_angle(angle).rotate(self.pos - self.focus);
        let arm = steps.map_or(arm, |s| arm.normalize_or_zero() * s * STEP);
        let Some(p) = (0..12)
            .map(|i| self.focus + arm * (1. + i as f32 * 0.25))
            .find(|&p| Self::obstruction(world, p) <= 0.)
        else {
            return false;
        };
        self.pos = p;
        self.yaw = (self.focus - p).to_angle();
        true
    }

    /// Tilts the view up by `angle` radians (down if negative) from level.
    pub fn look_up(&mut self, angle: f32) {
        self.pitch = angle.clamp(-1.4, 1.3);
    }

    /// Steps out of the walk, handing back its meshes for the next one.
    pub fn leave(self) -> Scene {
        self.scene
    }

    /// How far `p` is inside something the walker can't stand in (buildings, trunks, rocks), or
    /// a large number in water and off the map; 0 or less where it is free.
    fn obstruction(world: &World, p: Vec2) -> f32 {
        let map = &world.map;
        let Some((n, _)) = surface(map, p) else {
            return 1e6;
        };
        if !map.is_interior(n)
            || map.terrain[n as usize] == Terrain::Water
            || ground::water(map, p).is_some()
        {
            return 1e6;
        }
        let center = point(map, n).truncate();
        let mut depth = match map.object[n as usize] {
            Object::Tree { .. } => 1.2 + BODY * 0.5 - p.distance(center),
            Object::Rock { amount } => rock_extent(amount).0 + BODY * 0.5 - p.distance(center),
            _ => 0f32,
        };
        for ruin in world.ruins.all() {
            if point(map, ruin.node).truncate().distance(p) > ruins::reach(ruin.kind) + STEP {
                continue;
            }
            for (c, r) in ruins::colliders(map, ruin) {
                depth = depth.max(r + BODY * 0.5 - p.distance(c));
            }
        }
        for b in &world.buildings {
            let base = point(map, b.node).truncate();
            let half = crate::live3d::footprint_half(b.size_on(map)) + WALL_REACH + BODY;
            if base.distance_squared(p) < 2. * half * half {
                let local = Vec2::from_angle(-scene::MODEL_YAW).rotate(p - base);
                depth = depth.max(half - local.x.abs().max(local.y.abs()));
            }
        }
        depth
    }

    /// Whether the segment `a`–`b` comes within the guard of a building's or a ruin's walls,
    /// as [`Walk::obstruction`] tests them; elsewhere only trunks, rocks and water block.
    #[cfg(any(target_arch = "wasm32", test))]
    fn walls_near(world: &World, a: Vec2, b: Vec2) -> bool {
        let map = &world.map;
        let line = b - a;
        let distance = |p: Vec2| {
            p.distance(
                a + line * ((p - a).dot(line) / line.length_squared().max(1e-6)).clamp(0., 1.),
            )
        };
        world.ruins.all().iter().any(|r| {
            distance(point(map, r.node).truncate()) <= ruins::reach(r.kind) + STEP
                && ruins::colliders(map, r).any(|(c, radius)| distance(c) < radius + BODY * 0.5)
        }) || world.buildings.iter().any(|b| {
            let half = crate::live3d::footprint_half(b.size_on(map)) + WALL_REACH + BODY;
            distance(point(map, b.node).truncate()) < std::f32::consts::SQRT_2 * half
        })
    }

    pub fn node(&self, map: &Map) -> NodeId {
        surface(map, self.pos).expect("walker on terrain").0
    }

    /// Straight-line distance (in map steps) and relative facing direction from the walker to
    /// `target`.
    pub fn bearing_to(&self, map: &Map, target: NodeId) -> (u32, &'static str) {
        let delta = point(map, target).truncate() - self.pos;
        let steps = (delta.length() / STEP).round() as u32;
        if steps == 0 {
            return (0, "here");
        }
        let fwd = delta.dot(self.forward());
        let right = delta.dot(self.right());
        let angle = right.atan2(fwd);
        let oct = ((angle / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8);
        let dir = match oct {
            0 => "ahead",
            1 => "ahead-right",
            2 => "right",
            3 => "behind-right",
            4 => "behind",
            5 => "behind-left",
            6 => "left",
            _ => "ahead-left",
        };
        (steps, dir)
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

    /// Project all tile centres once per observation using the renderer's camera.
    /// Non-finite pairs mark clipped points in the private buffer shared with the page.
    pub(super) fn screen_positions(&self, map: &Map) -> Vec<Vec2> {
        let project = self.projector(map);
        (0..map.len() as NodeId)
            .map(|n| project(point(map, n)))
            .collect()
    }

    /// Screen pixels of a world point through the renderer's camera; NaN when clipped.
    pub(super) fn projector(&self, map: &Map) -> impl Fn(Vec3) -> Vec2 + use<> {
        let matrix = self.camera(map).matrix();
        let size = vec2(screen_width(), screen_height());
        move |p| {
            let clip = matrix * p.extend(1.);
            if clip.w <= 0. || clip.truncate().abs().max_element() > clip.w {
                return Vec2::NAN;
            }
            let ndc = clip.truncate().truncate() / clip.w;
            vec2(ndc.x + 1., 1. - ndc.y) * 0.5 * size
        }
    }

    /// Walks by `delta`, sliding along whatever is in the way. Something that appeared on the
    /// walker (a planted tree, a building placed underfoot) never traps it: any step that leads
    /// out of it is allowed.
    fn move_by(&mut self, world: &World, delta: Vec2) {
        self.pos = Self::slide(world, self.pos, delta);
    }

    /// Where a walker at `pos` ends up after [`Walk::move_by`].
    fn slide(world: &World, mut pos: Vec2, delta: Vec2) -> Vec2 {
        for step in [vec2(delta.x, 0.), vec2(0., delta.y)] {
            let p = pos + step;
            let here = Self::obstruction(world, pos);
            let there = Self::obstruction(world, p);
            if there <= 0. || (there < here && there < 1e5) {
                pos = p;
            }
        }
        pos
    }

    pub fn input(
        &mut self,
        world: &World,
        regions: &Regions,
        mouse: Vec2,
        dt: f32,
        over_ui: bool,
    ) -> bool {
        let axis = |plus, minus| is_key_down(plus) as i32 as f32 - is_key_down(minus) as i32 as f32;
        let dt = dt.min(0.08);
        self.yaw -= axis(KeyCode::Right, KeyCode::Left) * dt * 1.7;
        self.pitch += axis(KeyCode::Up, KeyCode::Down) * dt * 1.4;
        if is_mouse_button_pressed(MouseButton::Right) && !over_ui {
            self.drag = Some((mouse, mouse, false));
        } else if !is_mouse_button_down(MouseButton::Right)
            && !is_mouse_button_released(MouseButton::Right)
        {
            // Released while the walk wasn't listening (in the menu, say): no looking about
            // with a free cursor.
            self.drag = None;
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
        let dir = self.forward() * axis(KeyCode::W, KeyCode::S)
            + self.right() * axis(KeyCode::D, KeyCode::A);
        let speed = if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) {
            29.
        } else {
            16.
        };
        self.move_by(world, dir.normalize_or_zero() * dt * speed);
        if let Some(face) = ground::face(&world.map, self.pos) {
            self.region_notice.update(regions, face, dt);
        }
        if let Some(found) = &mut self.found_notice {
            found.elapsed += dt;
        }
        is_mouse_button_released(MouseButton::Right)
            && self.drag.take().is_some_and(|(_, _, moved)| !moved)
    }

    pub fn pick(&self, world: &World, mouse: Vec2) -> Option<NodeId> {
        let cam = self.camera(&world.map);
        let f = (cam.target - cam.position).normalize();
        let r = self.right().extend(0.);
        let ndc = vec2(
            2. * mouse.x / screen_width() - 1.,
            1. - 2. * mouse.y / screen_height(),
        );
        let dir = (f
            + (r * ndc.x * screen_width() / screen_height() + r.cross(f) * ndc.y)
                * (cam.fovy * 0.5).tan())
        .normalize();
        self.hit(world, cam.position, dir)
    }

    fn hit(&self, world: &World, origin: Vec3, dir: Vec3) -> Option<NodeId> {
        self.hit_within(world, origin, dir, REACH)
    }

    /// What a ray from `origin` along `dir` meets first within `reach` (walk units): a building,
    /// a ruin's stones (its centre node), a flag, tree or rock, or the ground or water.
    fn hit_within(&self, world: &World, origin: Vec3, dir: Vec3, reach: f32) -> Option<NodeId> {
        let map = &world.map;
        // Buildings within reach, as boxes the size of their drawn models: the footprint square
        // turned as the model is, up to the model's top (towers and spires included).
        let turn = Vec2::from_angle(-scene::MODEL_YAW);
        let boxes: Vec<(Vec3, f32, f32, NodeId)> = world
            .buildings
            .iter()
            .filter_map(|b| {
                let half = crate::live3d::footprint_half(b.size_on(map)) + WALL_REACH;
                let near =
                    point(map, b.node).truncate().distance(origin.truncate()) < reach + 2. * half;
                near.then(|| {
                    (
                        scene::base(map, b),
                        half,
                        scene::drawn_height(self.scene.building_height(b.kind), b),
                        b.node,
                    )
                })
            })
            .collect();
        // Ruins within reach, as their colliders up to a good height.
        let stones: Vec<(Vec2, f32, f32, NodeId)> = world
            .ruins
            .all()
            .iter()
            .filter(|r| {
                point(map, r.node).truncate().distance(origin.truncate())
                    < reach + ruins::reach(r.kind)
            })
            .flat_map(|r| {
                let z = point(map, r.node).z + 30.;
                ruins::colliders(map, r).map(move |(c, radius)| (c, radius, z, r.node))
            })
            .collect();
        let mut distance = 0.25;
        while distance <= reach {
            let p = origin + dir * distance;
            let (n, z) = surface(map, p.truncate())?;
            if let Some(&(.., node)) = stones
                .iter()
                .find(|&&(c, r, top, _)| p.truncate().distance(c) < r && p.z < top)
            {
                return Some(node);
            }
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
            // The ground, or the water over it.
            let z = ground::water(map, p.truncate()).map_or(z, |level| level.max(z));
            if p.z <= z || hit {
                return Some(n);
            }
            distance += 0.35;
        }
        None
    }

    /// A ruin not yet in `world.found` that the walker sees now: one whose footprint is within
    /// [`FIND_NEAR`] steps of the walker's node, or whose stones the centre of the view rests on
    /// within [`FIND_SIGHT`] steps (the ground, trees and buildings in front hide it). Its centre.
    pub fn sighted_ruin(&self, world: &World) -> Option<NodeId> {
        let map = &world.map;
        let here = self.node(map);
        let mut unfound = world
            .ruins
            .all()
            .iter()
            .filter(|r| !world.found.contains(&r.node))
            .peekable();
        unfound.peek()?;
        let mut in_sight = false;
        for r in unfound {
            if r.footprint.iter().any(|&f| map.dist(here, f) <= FIND_NEAR) {
                return Some(r.node);
            }
            in_sight |= point(map, r.node).truncate().distance(self.pos)
                < FIND_SIGHT * STEP + ruins::reach(r.kind);
        }
        if !in_sight {
            return None;
        }
        let cam = self.camera(map);
        let n = self.hit_within(
            world,
            cam.position,
            (cam.target - cam.position).normalize(),
            FIND_SIGHT * STEP,
        )?;
        world
            .ruins
            .at(n)
            .map(|r| r.node)
            .filter(|r| !world.found.contains(r))
    }

    /// Show that the ruin centred on `ruin` was just found.
    pub fn show_found(&mut self, ruin: NodeId) {
        self.found_notice = Some(regions::Found::new(ruin));
    }

    /// The ruin whose found notice is on screen, while it is.
    pub fn found_notice(&self) -> Option<NodeId> {
        self.found_notice.as_ref().and_then(regions::Found::shown)
    }

    pub fn draw(&mut self, game: &mut Game) {
        // Baking and offscreen passes may switch cameras, so finish them first.
        game.art.prepare_frame(game.view.z());
        let cam = self.camera(&game.world.map);
        self.scene.draw(game, &cam, self.right(), self.forward());
    }

    /// The region whose name the notice shows now, if any (for `?agent`).
    #[cfg(target_arch = "wasm32")]
    pub fn region_notice(&self) -> Option<sim::RegionId> {
        self.region_notice.shown()
    }

    pub fn draw_region_notice(&self, world: &World, regions: &Regions, ui: f32) {
        self.region_notice.draw(regions, ui);
        if let Some(found) = &self.found_notice {
            found.draw(world, ui);
        }
    }

    pub fn build_clear_here(&self, world: &World, kind: sim::BuildingKind, n: NodeId) -> bool {
        Self::build_clear(world, kind, n, self.pos)
    }

    /// Whether `kind` can go up on `n` without the walker at `pos` standing in it: neither on
    /// its footprint's nodes nor inside the walls it will be kept out of once it stands.
    pub(super) fn build_clear(
        world: &World,
        kind: sim::BuildingKind,
        n: NodeId,
        pos: Vec2,
    ) -> bool {
        let Some((here, _)) = surface(&world.map, pos) else {
            return false;
        };
        let half = crate::live3d::footprint_half(kind.size()) + WALL_REACH + BODY;
        let local =
            Vec2::from_angle(-scene::MODEL_YAW).rotate(pos - point(&world.map, n).truncate());
        here != n
            && !world.footprint(kind.size(), n).contains(&here)
            && local.x.abs().max(local.y.abs()) >= half
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::BuildingKind;

    #[test]
    fn castle_blocks_the_inner_ring_and_leaves_the_roads_clear() {
        let world = World::new(7);
        let map = &world.map;
        let hq = world.buildings[world.hq as usize].node;
        let at = |n| point(map, n).truncate();
        for n in map.neighbors(hq) {
            assert!(Walk::obstruction(&world, at(n)) > 0.);
        }
        // Check the whole segment between each pair of neighbouring road
        // tiles, including the diagonals past the castle's corners.
        for n in world
            .nodes_within(hq, 2)
            .into_iter()
            .filter(|&n| map.dist(hq, n) == 2)
        {
            for next in map.neighbors(n).filter(|&m| map.dist(hq, m) == 2) {
                for step in 0..=16 {
                    let p = at(n).lerp(at(next), step as f32 / 16.);
                    assert!(Walk::obstruction(&world, p) <= 0., "blocked at {p}");
                }
            }
        }
    }

    /// Standing on the next node east, but within the walls a sawmill on this one would have:
    /// the preview must not offer it, or the walker would end up inside.
    #[test]
    fn no_building_goes_up_round_the_walker() {
        let world = World::new(7);
        let map = &world.map;
        let site = (0..map.len() as NodeId)
            .find(|&n| world.can_place(BuildingKind::Sawmill, n))
            .expect("a site");
        let at = point(map, site).truncate();
        let inside = at + vec2(10., 0.);
        assert_ne!(
            surface(map, inside).unwrap().0,
            site,
            "the walker stands on the neighbour's node"
        );
        assert!(
            Walk::obstruction(
                &{
                    let mut w = World::new(7);
                    w.apply(sim::Command::PlaceBuilding(BuildingKind::Sawmill, site))
                        .unwrap();
                    w
                },
                inside
            ) > 0.,
            "the sawmill's walls reach the walker"
        );
        assert!(!Walk::build_clear(
            &world,
            BuildingKind::Sawmill,
            site,
            inside
        ));
        let away = [vec2(3., 0.), vec2(-3., 0.), vec2(0., 3.), vec2(0., -3.)]
            .map(|d| at + d * STEP)
            .into_iter()
            .find(|&p| surface(map, p).is_some())
            .unwrap();
        assert!(Walk::build_clear(&world, BuildingKind::Sawmill, site, away));
    }

    /// Along a shore the walker stops where the water is drawn, and a pick lands on it.
    #[test]
    fn the_shore_is_where_the_water_is_drawn() {
        let world = World::new(7);
        let map = &world.map;
        let wet = |n: NodeId| map.terrain[n as usize] == Terrain::Water;
        let (land, sea) = (0..map.len() as NodeId)
            .filter(|&n| !wet(n) && map.is_interior(n))
            .find_map(|n| {
                map.neighbors(n)
                    .find(|&m| wet(m) && map.height[m as usize] == map.height[n as usize])
                    .map(|m| (n, m))
            })
            .expect("a level shore");
        let (a, b) = (point(map, land), point(map, sea));
        let mut last_dry = 0.;
        for k in 0..=40 {
            let t = k as f32 / 40.;
            let p = a.truncate().lerp(b.truncate(), t);
            let drowned = ground::water(map, p).is_some();
            if !drowned {
                last_dry = t;
            }
            assert_eq!(
                Walk::obstruction(&world, p) >= 1e5,
                drowned || surface(map, p).unwrap().0 == sea,
                "at {t}"
            );
        }
        // The bank meets the water about a fifth of the way out, well before the midpoint where
        // the nearest node turns to water.
        assert!((0.1..0.35).contains(&last_dry), "dry to {last_dry}");
    }
}
