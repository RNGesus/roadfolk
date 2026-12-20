//! Roads drawn as packed earth instead of flat strokes: a soft verge where the grass is worn, a
//! darker crumbling edge, the dirt itself with a little give in its width, two wheel ruts with a
//! lighter worn strip between them, pebbles, and grass tufts along the edges. Busy roads (those
//! that got a donkey) are wider and gravelled; the footpaths from buildings to their flags are
//! narrow and rutless.
//!
//! Corners are rounded slightly, so the road still passes close to every node the carriers walk
//! through. Everything is seeded by the road's end nodes, so the details stay put frame to frame.

use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// From a building's door to its flag.
    Path,
    Road,
    /// A road with a donkey: wider and gravelled.
    Busy,
}

/// One road resampled into short steps, ready to draw (screen px).
struct Strip {
    nodes: Box<[Vec2]>,
    zoom: f32,
    pts: Vec<Vec2>,
    nrm: Vec<Vec2>,
    half: Vec<f32>,
    kind: Kind,
    seed: u32,
}

struct Palette {
    verge: Color,
    edge: Color,
    dirt: Color,
    worn: Color,
    rut: Color,
    gravel: Color,
    gravel_worn: Color,
    stone_light: Color,
    stone_dark: Color,
    tuft_dark: Color,
    tuft_light: Color,
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color::from_rgba(r, g, b, a)
}

/// Packed brown earth and grey gravel.
fn palette() -> Palette {
    Palette {
        verge: rgba(92, 86, 40, 80),
        edge: rgb(124, 96, 60),
        dirt: rgb(178, 148, 100),
        worn: rgba(204, 178, 132, 200),
        rut: rgba(138, 108, 70, 150),
        gravel: rgb(170, 158, 134),
        gravel_worn: rgba(194, 184, 160, 200),
        stone_light: rgb(216, 206, 184),
        stone_dark: rgb(98, 86, 70),
        tuft_dark: rgb(54, 100, 32),
        tuft_light: rgb(104, 156, 56),
    }
}

fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// 0..1 from `seed` and `i`.
fn h01(seed: u32, i: u32) -> f32 {
    (hash(seed ^ hash(i.wrapping_add(0x9e37_79b9))) >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth 1D value noise, 0..1, one bump per unit of `s`.
fn noise(seed: u32, s: f32) -> f32 {
    let i = s.floor();
    let f = s - i;
    let f = f * f * (3.0 - 2.0 * f);
    let (a, b) = (h01(seed, i as i32 as u32), h01(seed, i as i32 as u32 + 1));
    a + (b - a) * f
}

/// Chaikin corner cutting that keeps both ends: each pass replaces a corner by two points `cut`
/// of the way along its segments.
fn rounded(pts: &[Vec2], passes: usize, cut: f32) -> Vec<Vec2> {
    let mut v = pts.to_vec();
    for _ in 0..passes {
        if v.len() < 3 {
            break;
        }
        let mut out = vec![v[0]];
        for &[a, b] in v.array_windows() {
            out.push(a.lerp(b, cut));
            out.push(a.lerp(b, 1.0 - cut));
        }
        // Drop the cuts at the two ends, so the road still starts and ends on its flags.
        out.remove(1);
        out.pop();
        out.push(*v.last().unwrap());
        v = out;
    }
    v
}

impl Strip {
    /// A road through `nodes` (screen px), `z` screen px per world px. `seed` keeps its details put.
    fn new(nodes: &[Vec2], z: f32, kind: Kind, seed: u32) -> Strip {
        let line = rounded(nodes, 2, 0.22);
        // Resample every ~1.5 world px.
        let step = 1.5 * z;
        let mut pts = vec![line[0]];
        let mut carry = 0.0;
        for &[a, b] in line.array_windows() {
            let len = a.distance(b);
            let mut d = step - carry;
            while d < len {
                pts.push(a.lerp(b, d / len));
                d += step;
            }
            carry = len - (d - step);
        }
        if pts
            .last()
            .is_none_or(|p| p.distance(*line.last().unwrap()) > step * 0.3)
        {
            pts.push(*line.last().unwrap());
        }
        let n = pts.len();
        let nrm: Vec<Vec2> = (0..n)
            .map(|i| {
                let d = pts[(i + 1).min(n - 1)] - pts[i.saturating_sub(1)];
                vec2(-d.y, d.x).normalize_or_zero()
            })
            .collect();
        let base = match kind {
            Kind::Path => 1.6,
            Kind::Road => 2.6,
            Kind::Busy => 3.3,
        };
        // The width gives a little along the way, but not at the flags.
        let half = (0..n)
            .map(|i| {
                let s = i as f32 * 1.5;
                let ends = ((i.min(n - 1 - i)) as f32 / 3.0).min(1.0);
                base * z * (1.0 + 0.16 * (noise(seed, s / 7.0) - 0.5) * 2.0 * ends)
            })
            .collect();
        Strip {
            nodes: nodes.into(),
            zoom: z,
            pts,
            nrm,
            half,
            kind,
            seed,
        }
    }

    /// A band along the road from `off + lo·half` to `off + hi·half` across it (plus `pad` px).
    fn band(&self, lo: f32, hi: f32, pad: f32, c: Color) {
        let edge =
            |i: usize, k: f32| self.pts[i] + self.nrm[i] * (k * self.half[i] + k.signum() * pad);
        for i in 0..self.pts.len().saturating_sub(1) {
            let (a0, a1, b0, b1) = (edge(i, lo), edge(i, hi), edge(i + 1, lo), edge(i + 1, hi));
            draw_triangle(a0, a1, b1, c);
            draw_triangle(a0, b1, b0, c);
        }
    }

    /// A thin line `w` px wide at `k·half` across the road, broken where it fades out (wheels
    /// don't press evenly); `salt` gives each line its own gaps.
    fn rut(&self, k: f32, w: f32, c: Color, salt: u32) {
        for i in 0..self.pts.len().saturating_sub(1) {
            if noise(self.seed ^ salt, i as f32 / 5.0) < 0.38 {
                continue;
            }
            let a = self.pts[i] + self.nrm[i] * k * self.half[i];
            let b = self.pts[i + 1] + self.nrm[i + 1] * k * self.half[i + 1];
            let (na, nb) = (self.nrm[i] * w / 2.0, self.nrm[i + 1] * w / 2.0);
            draw_triangle(a - na, a + na, b + nb, c);
            draw_triangle(a - na, b + nb, b - nb, c);
        }
    }
}

/// Keep only the last frame's visible strips, in draw order. Comparing every input
/// also handles road splits, changed bends and donkey upgrades with a stationary camera.
#[derive(Default)]
pub struct Layer {
    strips: Vec<Strip>,
    path: Vec<Vec2>,
    flags: Vec<Vec2>,
}

impl Layer {
    pub fn prepare(
        &mut self,
        world: &sim::World,
        screen: &[Vec2],
        z: f32,
        on_screen: impl Fn(Vec2, f32) -> bool,
    ) {
        let at = |n: sim::NodeId| screen[n as usize];
        let mut count = 0;
        let mut add = |nodes: &[Vec2], kind, seed| {
            if let Some(strip) = self.strips.get_mut(count) {
                if strip.zoom != z
                    || strip.kind != kind
                    || strip.seed != seed
                    || strip.nodes.as_ref() != nodes
                {
                    *strip = Strip::new(nodes, z, kind, seed);
                }
            } else {
                self.strips.push(Strip::new(nodes, z, kind, seed));
            }
            count += 1;
        };
        for b in &world.buildings {
            if b.dig.is_some() {
                continue;
            }
            let (a, f) = (b.node, world.flags[b.flag as usize].node);
            let (from, flag) = (at(a), at(f));
            if on_screen(from, 60. * z) || on_screen(flag, 60. * z) {
                let seed = a.wrapping_mul(7919) ^ f;
                if b.kind == sim::BuildingKind::Mill {
                    add(
                        &crate::mill3d::Mill::approach(from, z, flag),
                        Kind::Path,
                        seed,
                    );
                } else {
                    add(&[from, flag], Kind::Path, seed);
                }
            }
        }
        for r in &world.roads {
            self.path.clear();
            self.path.extend(r.path.iter().copied().map(at));
            if self.path.iter().any(|&p| on_screen(p, 60. * z)) {
                let kind = if r.donkey.is_some() {
                    Kind::Busy
                } else {
                    Kind::Road
                };
                let (a, b) = (r.path[0], *r.path.last().unwrap());
                add(&self.path, kind, a.wrapping_mul(7919) ^ b.wrapping_mul(31));
            }
        }
        self.strips.truncate(count);
        self.flags.clear();
        self.flags.extend(
            world
                .flags
                .iter()
                .map(|f| at(f.node))
                .filter(|&p| on_screen(p, 20. * z)),
        );
    }

    pub fn draw(&self, z: f32) {
        draw(&self.strips, &self.flags, z);
    }
}

/// Draws all `roads` and a trodden patch round each flag in `flags` (screen px), layer by layer
/// so roads meeting at a flag merge instead of overlapping.
fn draw(roads: &[Strip], flags: &[Vec2], z: f32) {
    let pal = palette();
    let disc = |p: Vec2, r: f32, c: Color| draw_poly(p.x, p.y, 20, r, 0.0, c);
    // Worn grass, then the crumbling edge, then the earth.
    for r in roads {
        r.band(-1.0, 1.0, 1.6 * z, pal.verge);
    }
    for &f in flags {
        disc(f, 5.6 * z, pal.verge);
    }
    for r in roads {
        r.band(-1.0, 1.0, 0.55 * z, pal.edge);
    }
    for &f in flags {
        disc(f, 4.3 * z, pal.edge);
    }
    for r in roads {
        r.band(
            -1.0,
            1.0,
            0.0,
            if r.kind == Kind::Busy {
                pal.gravel
            } else {
                pal.dirt
            },
        );
    }
    for &f in flags {
        disc(f, 3.8 * z, pal.dirt);
    }
    // Ruts with the worn strip between them, then stones and grass.
    for r in roads {
        match r.kind {
            Kind::Path => r.band(-0.35, 0.35, 0.0, pal.worn),
            Kind::Road | Kind::Busy => {
                let worn = if r.kind == Kind::Busy {
                    pal.gravel_worn
                } else {
                    pal.worn
                };
                r.band(-0.3, 0.3, 0.0, worn);
                for (k, salt) in [(-0.5, 0x1234), (0.5, 0x8765)] {
                    r.rut(k, (0.45 * z).max(1.0), pal.rut, salt);
                }
            }
        }
    }
    for r in roads {
        details(r, z, &pal);
    }
}

/// Pebbles scattered on the road (many on gravel), and grass tufts along its edges.
fn details(r: &Strip, z: f32, pal: &Palette) {
    let (stones, tufts) = match r.kind {
        Kind::Path => (0.05, 0.16),
        Kind::Road => (0.12, 0.12),
        Kind::Busy => (0.55, 0.05),
    };
    let px = z.max(1.0);
    for i in 0..r.pts.len() {
        let (p, n, half) = (r.pts[i], r.nrm[i], r.half[i]);
        let i = i as u32;
        // Darker damp patches and lighter dry ones, so the earth is not one flat colour.
        if h01(r.seed ^ 0xa11, i) < 0.22 {
            let across = (h01(r.seed ^ 0xa11, i + 5000) - 0.5) * 1.2 * half;
            let q = p + n * across;
            let dark = h01(r.seed ^ 0xa11, i + 9000) < 0.6;
            let c = if dark {
                Color::new(0.0, 0.0, 0.0, 0.07)
            } else {
                Color::new(1.0, 1.0, 0.9, 0.08)
            };
            let rad = (0.9 + 1.1 * h01(r.seed ^ 0xa11, i + 13000)) * z;
            draw_ellipse(q.x, q.y, rad * 1.6, rad, 0.0, c);
        }
        if h01(r.seed, i * 3) < stones {
            let across = (h01(r.seed, i * 3 + 1) - 0.5) * 1.7 * half;
            let s = (0.45 + 0.5 * h01(r.seed, i * 3 + 2)) * px;
            let q = (p + n * across).round();
            // A stone lit from the upper left: its shadow, then its face.
            draw_rectangle(q.x, q.y + s * 0.4, s, s * 0.7, pal.stone_dark);
            draw_rectangle(q.x, q.y, s, s * 0.7, pal.stone_light);
        }
        if h01(r.seed ^ 0x51ed, i) < tufts {
            let side = if h01(r.seed ^ 0x51ed, i + 7777) < 0.5 {
                -1.0
            } else {
                1.0
            };
            let base = (p + n * side * (half + 0.4 * z)).round();
            let blades = 2 + (h01(r.seed, i + 999) * 2.0) as i32;
            for b in 0..blades {
                let x = base.x + (b as f32 - blades as f32 / 2.0) * 0.55 * px;
                let h = (1.1 + 0.9 * h01(r.seed, i * 5 + b as u32)) * z;
                let lean = (h01(r.seed, i * 7 + b as u32) - 0.5) * 0.8 * z;
                let c = if b % 2 == 0 {
                    pal.tuft_dark
                } else {
                    pal.tuft_light
                };
                draw_line(x, base.y, x + lean, base.y - h, (0.45 * z).max(1.0), c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_attached_dig_has_no_separate_footpath() {
        use sim::{BuildingKind, Command, World};

        let mut world = World::new(7);
        let ruin = world.map.node(36, 55);
        world.apply(Command::DiscoverRuin(ruin)).unwrap();
        let site = world.dig_spot(ruin).unwrap();
        let screen = Vec::from_fn(world.map.len(), |i| crate::node_world(&world.map, i as u32));
        let mut layer = Layer::default();
        layer.prepare(&world, &screen, 1., |_, _| true);
        let paths = layer.strips.len();
        world
            .apply(Command::PlaceBuilding(BuildingKind::DigSite, site))
            .unwrap();
        layer.prepare(&world, &screen, 1., |_, _| true);
        assert_eq!(layer.strips.len(), paths);
    }

    #[test]
    fn visible_strips_reuse_geometry_but_follow_bends_zoom_and_donkeys() {
        let mut world = sim::World::new(7);
        sim::scenario::build_demo_economy(&mut world);
        let mut screen = Vec::from_fn(world.map.len(), |i| crate::node_world(&world.map, i as u32));
        let shown = |_: Vec2, _: f32| true;
        let mut layer = Layer::default();
        let road = world.roads.iter().position(|r| r.path.len() > 2).unwrap();
        let slot = world.buildings.len() + road;
        layer.prepare(&world, &screen, 1., shown);
        let original = layer.strips[slot].pts.clone();
        let allocation = layer.strips[slot].pts.as_ptr();
        layer.prepare(&world, &screen, 1., shown);
        assert_eq!(layer.strips[slot].pts.as_ptr(), allocation);

        let middle = world.roads[road].path[1];
        screen[middle as usize].y += 8.;
        layer.prepare(&world, &screen, 1., shown);
        assert_ne!(layer.strips[slot].pts, original);
        world.roads[road].donkey = Some(0);
        layer.prepare(&world, &screen, 1., shown);
        assert_eq!(layer.strips[slot].half[0], 3.3);
        layer.prepare(&world, &screen, 2., shown);
        assert_eq!(layer.strips[slot].half[0], 6.6);
        layer.prepare(&world, &screen, 2., |_, _| false);
        assert!(layer.strips.is_empty() && layer.flags.is_empty());
    }
}
