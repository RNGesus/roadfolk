//! One clock and sun path for the map, the walk and the building portraits.
use crate::live3d::SUN;
use macroquad::prelude::*;

pub const DAY: u64 = sim::TICKS_PER_SECOND as u64 * 60 * 8;
pub const SAMPLES: usize = 17;

/// Age, stable noise offset, presence and work rhythm. Only residents who
/// are actually indoors light the room. Field hands come and go.
pub fn condition(world: &sim::World, b: &sim::Building) -> Vec4 {
    if !b.is_active() {
        return Vec4::ZERO;
    }
    let inside = b.staffed
        && b.worker
            .is_none_or(|i| world.workers[i as usize].state == sim::WorkerState::Inside);
    appearance(world.tick, b.completed_at, b.node, inside, b.work_timer > 0)
}

pub fn appearance(tick: u64, built: u64, node: u32, inside: bool, busy: bool) -> Vec4 {
    let age = (tick.saturating_sub(built) as f32 / (DAY * 3) as f32)
        .min(1.)
        .sqrt();
    let seed = crate::hash01(node) * 32.;
    let phase = (tick % 120) as f32 * std::f32::consts::TAU / 120. + seed;
    let motion = if busy {
        (phase * 3.).sin()
    } else {
        phase.sin() * 0.24
    };
    vec4(age, seed, if inside { 1. } else { 0. }, motion)
}

/// The sun crosses the roofs from east to west. Limit the length of sunset shadows
/// in a dense settlement and fade direct light out before returning across the sky.
fn direction(hour: f32) -> Vec3 {
    let noon = SUN.truncate() / SUN.z;
    let across = vec2(-noon.y, noon.x).normalize();
    (noon + across * (hour * 1.24)).extend(1.).normalize()
}

pub fn directions() -> [Vec3; SAMPLES] {
    std::array::from_fn(|i| direction(i as f32 / 8. - 1.))
}

#[derive(Clone, Copy)]
pub struct Light {
    pub sun: Vec3,
    /// Shadow sample index, direct light, golden light, night.
    pub phase: Vec4,
}

impl Light {
    pub fn at(tick: u64) -> Self {
        let t = (tick % DAY) as f32 / DAY as f32 * std::f32::consts::TAU;
        let elevation = t.cos();
        let direct = ((elevation + 0.36) / 0.72).clamp(0., 1.);
        let night = 1. - ((elevation + 0.7) / 0.86).clamp(0., 1.);
        let warmth = (1. - elevation.abs() * 1.7).max(0.);
        let hour = -t.sin();
        Self {
            sun: direction(hour),
            phase: vec4((hour + 1.) * 8., direct, warmth, night),
        }
    }

    pub fn world_sun(self, yaw: f32) -> Vec3 {
        Vec2::from_angle(yaw)
            .rotate(self.sun.truncate())
            .extend(self.sun.z)
    }

    /// The isometric projection of the ground offset per unit of screen height.
    pub fn shadow(self) -> Vec2 {
        let s = self.sun;
        vec2(s.x - s.y, -0.5 * (s.x + s.y)) / (s.z * 1.5_f32.sqrt())
    }

    pub fn sky(self, noon: Color, sunset: Color, night: Color) -> Color {
        let rgb = |c: Color| vec3(c.r, c.g, c.b);
        let c = rgb(noon)
            .lerp(rgb(sunset), self.phase.z)
            .lerp(rgb(night), self.phase.w);
        Color::new(c.x, c.y, c.z, 1.)
    }
}

// Four consecutive projections share the RGBA channels of each tile. The
// last tile also holds contact shade. No rebaking when a day advances.
const SIDE: usize = 144;
const WIDTH: usize = SIDE * 5;

pub struct Shade {
    pub texture: Texture2D,
    pub half: f32,
}

pub fn project(p: Vec3, sun: Vec3) -> Vec2 {
    p.truncate() - sun.truncate() * (p.z / sun.z)
}

/// Rasterize the projections in batches so an interactive walk can share
/// the work across frames. The map bake uses the same steps to completion.
pub struct ShadeBake {
    half: f32,
    pixels: Vec<u8>,
    plane: Vec<f32>,
    layer: usize,
    triangle: usize,
}

impl ShadeBake {
    pub fn new(geo: &crate::live3d::Geo) -> Self {
        let suns = directions();
        // Projection is affine in hour, so the two ends bound the whole path.
        let half = geo
            .vertices
            .iter()
            .flat_map(|v| {
                let p = v.position;
                [
                    p.truncate(),
                    project(p, suns[0]),
                    project(p, suns[SAMPLES - 1]),
                ]
            })
            .map(|q| q.abs().max_element())
            .fold(0., f32::max)
            + 2.;
        Self {
            half,
            pixels: vec![0; WIDTH * SIDE * 4],
            plane: vec![0.; SIDE * SIDE],
            layer: 0,
            triangle: 0,
        }
    }

    pub fn step(&mut self, geo: &crate::live3d::Geo) -> bool {
        let i = self.layer;
        let contact = i == SAMPLES;
        let sun = if contact { Vec3::Z } else { directions()[i] };
        let scale = SIDE as f32 / (2. * self.half);
        let triangles = geo.indices.as_chunks::<3>().0;
        let end = (self.triangle + 2048).min(triangles.len());
        for tri in &triangles[self.triangle..end] {
            let p = tri.map(|k| geo.vertices[k as usize].position);
            if !contact || p.iter().all(|v| v.z <= 1.25) {
                fill(
                    &mut self.plane,
                    p.map(|v| (project(v, sun) + self.half) * scale),
                );
            }
        }
        self.triangle = end;
        if end < triangles.len() {
            return false;
        }
        let softness = if contact {
            0.38
        } else {
            0.24 + 0.30 * (1. - sun.z)
        };
        blur(&mut self.plane, (scale * softness).round() as usize);
        for (j, value) in self.plane.iter().enumerate() {
            let index = j / SIDE * WIDTH + i / 4 * SIDE + j % SIDE;
            self.pixels[4 * index + i % 4] = (value * 255.) as u8;
        }
        self.plane.fill(0.);
        self.triangle = 0;
        self.layer += 1;
        contact
    }

    pub fn upload(self) -> Shade {
        debug_assert_eq!(self.layer, SAMPLES + 1);
        let texture = Texture2D::from_rgba8(WIDTH as u16, SIDE as u16, &self.pixels);
        texture.set_filter(FilterMode::Linear);
        Shade {
            texture,
            half: self.half,
        }
    }
}

// Scanline union, so overlapping roof tiles never darken the shadow twice.
fn fill(buffer: &mut [f32], [a, b, c]: [Vec2; 3]) {
    let row = |y: f32| (y + 0.5).floor() as usize;
    for y in row(a.y.min(b.y).min(c.y))..row(a.y.max(b.y).max(c.y)) {
        let mid = y as f32 + 0.5;
        let (mut lo, mut hi) = (SIDE as f32, 0.0f32);
        for (u, v) in [(a, b), (b, c), (c, a)] {
            if (u.y < mid) != (v.y < mid) {
                let x = u.x + (mid - u.y) * (v.x - u.x) / (v.y - u.y);
                lo = lo.min(x);
                hi = hi.max(x);
            }
        }
        if lo < hi {
            buffer[y * SIDE + row(lo)..y * SIDE + row(hi)].fill(1.);
        }
    }
}

// Two separable box passes approximate a soft penumbra. Transpose on each pass.
fn blur(buffer: &mut [f32], radius: usize) {
    let radius = radius.max(1);
    let mut temp = vec![0.; buffer.len()];
    for _ in 0..4 {
        for (y, row) in buffer.as_chunks::<SIDE>().0.iter().enumerate() {
            let mut sum = row[..radius].iter().sum::<f32>();
            for x in 0..SIDE {
                if x + radius < SIDE {
                    sum += row[x + radius];
                }
                if x > radius {
                    sum -= row[x - radius - 1];
                }
                temp[x * SIDE + y] = sum / (2 * radius + 1) as f32;
            }
        }
        buffer.copy_from_slice(&temp);
    }
}

impl Shade {
    pub fn new(geo: &crate::live3d::Geo) -> Self {
        let mut bake = ShadeBake::new(geo);
        while !bake.step(geo) {}
        bake.upload()
    }

    pub fn map(&self, node: Vec2, zoom: f32, material: &Material) {
        let k = self.half * zoom * crate::live3d::UNIT * std::f32::consts::SQRT_2;
        let vertices = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y].map(|uv| {
            let p = node + vec2(uv.y - uv.x, (uv.x + uv.y - 1.) * 0.5) * k;
            Vertex::new2(p.extend(0.), uv, WHITE)
        });
        gl_use_material(material);
        unsafe {
            let gl = get_internal_gl().quad_gl;
            gl.texture(Some(&self.texture));
            gl.draw_mode(DrawMode::Triangles);
            gl.geometry(&vertices, &[0, 1, 2, 0, 2, 3]);
        }
        gl_use_default_material();
    }
}

pub const SAMPLE: &str = r#"
uniform sampler2D Texture;
uniform vec4 Day;
float layer(vec2 p, float i) {
    if (max(abs(p.x - 0.5), abs(p.y - 0.5)) >= 0.499) return 0.0;
    vec4 c = texture2D(Texture, vec2((p.x + floor(i * 0.25)) * 0.2, p.y));
    float channel = mod(i, 4.0);
    return channel < 1.5 ? (channel < 0.5 ? c.r : c.g) : (channel < 2.5 ? c.b : c.a);
}
float castShade(vec2 p) {
    float i = floor(Day.x);
    return mix(layer(p, i), layer(p, i + 1.0), fract(Day.x)) * Day.y;
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cliffs_keep_portal_shadows_local() {
        use crate::live3d::ruins::portal::PortalArt;

        // Alternate rows at the save limits. Halfway between rows the anchor
        // is at zero and the whole footprint lies on one linear slope.
        let mut map = sim::World::new(7).map;
        for (row, heights) in map.height.chunks_mut(map.w as usize).enumerate() {
            heights.fill(if row % 2 == 0 { 4096 } else { -4096 });
        }
        let rise = (map.height[0] - map.height[map.w as usize]) as f32 * 1.3;
        let row_spacing = 18. * 0.8660254;
        for kind in [PortalArt::Arch, PortalArt::Oval, PortalArt::Dormant] {
            let geo = kind.geometry(|p| p.y * rise / row_spacing);
            let half = ShadeBake::new(&geo).half;
            // Allow five 18-unit steps for the footprint and low-sun projection.
            assert!(half < 90., "{kind:?} shadow half-width {half}");
        }
    }

    #[test]
    fn only_a_staffed_building_with_its_worker_home_is_occupied() {
        let mut world = sim::World::new(7);
        sim::scenario::build_demo_economy(&mut world);
        for _ in 0..4000 {
            world.tick();
        }
        let b = world
            .buildings
            .iter()
            .find(|b| b.worker.is_some())
            .unwrap()
            .clone();
        let worker = b.worker.unwrap() as usize;
        world.workers[worker].state = sim::WorkerState::Inside;
        assert_eq!(condition(&world, &b).z, 1.);
        let mut unstaffed = b.clone();
        unstaffed.staffed = false;
        assert_eq!(condition(&world, &unstaffed).z, 0.);
        for state in [
            sim::WorkerState::GoingOut,
            sim::WorkerState::Working,
            sim::WorkerState::Returning,
        ] {
            world.workers[worker].state = state;
            assert_eq!(condition(&world, &b).z, 0.);
        }
    }

    #[test]
    fn weathering_starts_at_completion_and_stops_after_three_days() {
        let look = |tick| appearance(tick, DAY, 53, true, true);
        assert_eq!(look(DAY).x, 0.);
        assert!(look(2 * DAY).x > 0. && look(2 * DAY).x < look(3 * DAY).x);
        assert_eq!(look(4 * DAY).x, 1.);
        assert_eq!(look(u64::MAX).x, 1.);
        assert_eq!(look(DAY).y, look(4 * DAY).y);
        assert_ne!(look(DAY).y, appearance(DAY, DAY, 54, true, true).y);
    }

    #[test]
    fn daylight_wraps_and_shadows_change_sides() {
        let noon = Light::at(0);
        assert_eq!(noon.phase, Light::at(DAY).phase);
        assert!(noon.sun.distance(SUN.normalize()) < 1e-5);
        assert_eq!(Light::at(DAY / 2).phase.y, 0.);
        assert!(Light::at(DAY / 4).shadow().x * Light::at(3 * DAY / 4).shadow().x < 0.);
        for t in 0..DAY {
            let light = Light::at(t);
            assert!((0. ..=16.).contains(&light.phase.x));
            assert!(light.sun.z > 0.5);
        }
    }
    #[test]
    fn low_stones_touch_ground_and_a_high_canopy_casts_only_down_sun() {
        use crate::live3d::{Geo, Mat, kit};
        let mut geo = Geo::default();
        kit::block(
            &mut geo,
            Mat::Rock,
            1.,
            vec3(-1., -1., 0.),
            vec3(1., 1., 0.6),
            0.,
        );
        kit::block(
            &mut geo,
            Mat::Tile,
            1.,
            vec3(-1., -1., 8.),
            vec3(1., 1., 8.3),
            0.,
        );
        let mut bake = ShadeBake::new(&geo);
        for _ in 0..SAMPLES {
            assert!(!bake.step(&geo));
        }
        assert!(bake.step(&geo));
        let ShadeBake { half, pixels, .. } = bake;
        let sample = |at: Vec2| {
            let p = ((at / (half * 2.) + 0.5) * SIDE as f32).as_uvec2();
            let i = (p.y as usize * WIDTH + p.x as usize) * 4;
            (pixels[i + 4 * SIDE * 4 + 1], pixels[i + 2 * SIDE * 4])
        };
        let away = project(Vec3::Z * 8., SUN);
        assert_eq!(sample(Vec2::ZERO), (255, 255));
        assert_eq!(sample(away), (0, 255));
        assert_eq!(sample(-away), (0, 0));
        assert!((1..255).contains(&sample(Vec2::X).0));
    }
}
