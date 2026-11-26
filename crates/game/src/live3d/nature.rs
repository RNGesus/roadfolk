//! Trees, stone heaps and grain fields for the illustrated style, modelled with the kit so they
//! stand among the live buildings in the same light and ink (docs/live3d-style.md).
//!
//! - **Oaks**: a flared trunk on spreading roots that forks into the crown, and a crown of leafy
//!   clumps, each a rosette of broad pointed leaves (`kit::leaf_in`) round a dark heart, so the
//!   crown reads as lumps of leaves with light tops, as oak.png's does, and never as balls.
//! - **Firs**: tiers of drooping sprays of needles round a dark cone, narrowing to a spire.
//! - **Stone heaps**: mounds of big bevelled blocks in courses (`kit::outcrop`), smaller as they
//!   are quarried.
//! - **Grain**: a ploughed bed (drawn flat under roads, as the modelled styles' soil) and the
//!   plants in five stages, from the first green blades to golden stalks bowed by heavy ears.
//!
//! The game picks a model by [`tree`], [`stones`] and [`field`], and scales trees and stones as it
//! scaled their paintings (growth, a little size per node, stones left).
use super::kit::{self, jitter};
use super::{Geo, Mat, Model, Rng};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

/// Grown oaks and firs: a few shapes each, picked per node.
pub const OAKS: usize = 3;
pub const PINES: usize = 3;
/// Stone heaps: shapes, and sizes as they are quarried down (see [`stone_size`]).
pub const STONE_SHAPES: usize = 2;
pub const STONE_SIZES: usize = 3;
/// Grain growth stages, as the modelled styles have them.
pub const FIELD_STAGES: usize = vox::props::FIELD_STAGES;
/// A tree younger than this (of its time to grow up) is drawn from the young model.
pub const YOUNG_UNTIL: f32 = 0.4;
/// How big a young tree's model is against a grown one's; the game grows it from about half
/// of that to all of it while young.
pub const YOUNG_SIZE: f32 = 0.5;

/// Every nature model, in the order the indices below count them: oaks, a young oak, firs, a
/// young fir, stone heaps (shape by shape, small to big), the field's soil, then the field's
/// stages.
pub fn models() -> Vec<Model> {
    let mut out = Vec::new();
    out.extend((0..OAKS).map(oak));
    out.push(young_oak());
    out.extend((0..PINES).map(fir));
    out.push(young_fir());
    for shape in 0..STONE_SHAPES {
        out.extend((0..STONE_SIZES).map(|size| stone_heap(shape, size)));
    }
    out.push(soil());
    out.extend((0..FIELD_STAGES).map(field_plants));
    out
}

/// The index of a tree: `variant` picks one of the grown shapes (any number, wrapped).
pub fn tree(pine: bool, variant: usize, young: bool) -> usize {
    let (base, n) = if pine { (OAKS + 1, PINES) } else { (0, OAKS) };
    base + if young { n } else { variant % n }
}

/// The index of a stone heap of `shape` (wrapped) and size (see [`stone_size`]).
pub fn stones(shape: usize, size: usize) -> usize {
    OAKS + PINES + 2 + (shape % STONE_SHAPES) * STONE_SIZES + size.min(STONE_SIZES - 1)
}

/// The index of the ploughed soil under every field.
pub const SOIL: usize = OAKS + PINES + 2 + STONE_SHAPES * STONE_SIZES;

/// The index of the plants of a field at `stage` (see [`field_stage`]).
pub fn field(stage: usize) -> usize {
    SOIL + 1 + stage.min(FIELD_STAGES - 1)
}

/// The stage of a field `growth` (0..1) of the way to ripe (1 and over is ripe), as the
/// modelled styles pick theirs: four growing stages, and ripe only when it is ready to reap.
pub fn field_stage(growth: f32) -> usize {
    if growth >= 1.0 { FIELD_STAGES - 1 } else { ((growth.max(0.0) * (FIELD_STAGES - 1) as f32) as usize).min(FIELD_STAGES - 2) }
}

/// The heap size for a pile with `amount` stones left (1 to 8): one mound, two, or all three.
pub fn stone_size(amount: u8) -> usize {
    match amount {
        0..=2 => 0,
        3..=5 => 1,
        _ => 2,
    }
}

// ------------------------------------------------------------------ trees

/// The shape of a broadleaf tree: the trunk up to its fork, its girth at breast height, and the
/// crown (an egg round `centre` high, `rx` across and `rz` up and down) built of `clumps`
/// rosettes of leaves `leaf` long.
struct Crown {
    fork: f32,
    girth: f32,
    centre: f32,
    rx: f32,
    rz: f32,
    leaf: f32,
    clumps: usize,
    roots: bool,
}

fn oak(variant: usize) -> Model {
    let mut rng = Rng::new(101 + variant as u64 * 17);
    let crown = match variant % OAKS {
        0 => Crown { fork: 3.3, girth: 0.82, centre: 7.6, rx: 5.0, rz: 3.4, leaf: 1.5, clumps: 24, roots: true },
        1 => Crown { fork: 3.0, girth: 0.88, centre: 7.2, rx: 5.3, rz: 3.1, leaf: 1.55, clumps: 25, roots: true },
        _ => Crown { fork: 3.6, girth: 0.78, centre: 8.0, rx: 4.7, rz: 3.8, leaf: 1.45, clumps: 23, roots: true },
    };
    let mut g = Geo::default();
    broadleaf(&mut g, &mut rng, &crown);
    Model { geo: g, ..Default::default() }
}

/// A young oak, [`YOUNG_SIZE`] of a grown one: a slim stem and a small crown of a few clumps.
fn young_oak() -> Model {
    let mut rng = Rng::new(131);
    let k = YOUNG_SIZE / 0.85;
    let crown = Crown { fork: 3.4 * k, girth: 0.3, centre: 7.4 * k, rx: 3.7 * k, rz: 2.9 * k, leaf: 1.35 * k, clumps: 9, roots: false };
    let mut g = Geo::default();
    broadleaf(&mut g, &mut rng, &crown);
    Model { geo: g, ..Default::default() }
}

fn broadleaf(g: &mut Geo, rng: &mut Rng, c: &Crown) {
    // The trunk: flared at the foot, a little thicker again where it forks.
    let r = c.girth;
    let trunk = [(r * 1.55, 0.0), (r * 1.15, c.fork * 0.1), (r, c.fork * 0.32), (r * 0.9, c.fork * 0.75), (r * 1.0, c.fork)];
    // The orange-brown of oak.png's trunk: the oak timber, not the grey-brown bark of logs.
    kit::lathe(g, Mat::Oak, 1.12, Vec3::ZERO, Vec3::Z, &trunk, 8);
    if c.roots {
        // Spreading roots: tapering into the ground round the foot.
        let a0 = rng.range(0.0, TAU);
        for i in 0..5 {
            let a = a0 + i as f32 / 5.0 * TAU + rng.range(-0.3, 0.3);
            let d = vec3(a.cos(), a.sin(), 0.0);
            let from = d * r * 0.55 + Vec3::Z * (r * 0.9);
            let to = d * r * rng.range(2.1, 2.7) + Vec3::Z * 0.07;
            let len = (to - from).length();
            kit::lathe(g, Mat::Oak, 1.08 * jitter(rng, 0.06), from, to - from, &[(r * 0.5, 0.0), (r * 0.3, len * 0.5), (0.05, len)], 6);
        }
    }
    // Clumps over the crown's shell, spread evenly (a spiral), none hanging below its lower
    // third, plus one on top.
    let golden = PI * (3.0 - 5f32.sqrt());
    let centre = Vec3::Z * c.centre;
    let mut clumps = vec![centre + Vec3::Z * c.rz * 0.72];
    let n = c.clumps - 1;
    for i in 0..n {
        let t = (i as f32 + 0.5) / n as f32;
        let dz = 0.82 - 1.4 * t;
        let ring = (1.0 - dz * dz).max(0.0).sqrt();
        let a = i as f32 * golden + rng.range(-0.2, 0.2);
        let k = rng.range(0.66, 0.78);
        clumps.push(centre + vec3(a.cos() * ring * c.rx * k, a.sin() * ring * c.rx * k, dz * c.rz * k));
    }
    // Boughs from the fork into the lower clumps, so the crown sits on its trunk.
    let fork = Vec3::Z * c.fork;
    let mut low: Vec<Vec3> = clumps.clone();
    low.sort_by(|a, b| a.z.total_cmp(&b.z));
    for p in low.iter().take(4) {
        let to = fork + (*p - fork) * 0.8;
        let len = (to - fork).length();
        kit::lathe(g, Mat::Oak, 0.9 * jitter(rng, 0.06), fork - Vec3::Z * 0.3, to - fork + Vec3::Z * 0.3, &[(r * 0.62, 0.0), (r * 0.3, len)], 6);
    }
    let (zlo, zhi) = (c.centre - c.rz, c.centre + c.rz);
    for p in clumps {
        // Higher clumps catch more light, as the paintings' crowns go yellow on top.
        let lift = ((p.z - zlo) / (zhi - zlo)).clamp(0.0, 1.0);
        let out = ((p - centre) / vec3(c.rx, c.rx, c.rz)).normalize_or_zero();
        let len = c.leaf * rng.range(0.92, 1.08);
        clump(g, rng, p, (out + Vec3::Z * 0.6).normalize(), len, 0.88 + 0.24 * lift);
    }
}

/// One clump of an oak's crown: broad pointed leaves laid over a rounded heart like shingles,
/// in rings round `out` (the way the clump faces), each leaf pointing away from the crest. So
/// the clump reads as a lump of leaves with a lit top and leaf tips round its edge, not as a
/// burst of spikes. One part, so the ink runs round the clump, not round every leaf.
fn clump(g: &mut Geo, rng: &mut Rng, at: Vec3, out: Vec3, len: f32, light: f32) {
    let (e1, e2) = basis(out);
    let heart = len * 0.62;
    g.one_part(|g| {
        let profile: Vec<(f32, f32)> = (0..=4).map(|i| {
            let a = -PI * 0.5 + PI * i as f32 / 4.0;
            (heart * a.cos(), heart * (1.0 + a.sin()))
        }).collect();
        kit::lathe(g, Mat::Foliage, 0.6 * light, at - Vec3::Z * heart, Vec3::Z, &profile, 6);
        let turn = rng.range(0.0, TAU);
        // (angle from the crest, leaves in the ring)
        for (ring, (polar, n)) in [(0.0f32, 1usize), (0.8, 5), (1.45, 8)].into_iter().enumerate() {
            for i in 0..n {
                let a = turn + (i as f32 + 0.5 * ring as f32) / n as f32 * TAU + rng.range(-0.2, 0.2);
                let polar = polar + rng.range(-0.12, 0.12);
                let side = e1 * a.cos() + e2 * a.sin();
                let radial = out * polar.cos() + side * polar.sin();
                let down = side * polar.cos() - out * polar.sin();
                let dir = radial * 0.5 + down * 0.86;
                let l = len * rng.range(0.88, 1.05);
                let shade = jitter(rng, 0.07) * light * (1.04 - 0.1 * ring as f32);
                kit::leaf_in(g, Mat::Foliage, shade, at + radial * heart * 0.62 - dir * l * 0.2, dir, l, l * 0.86);
            }
        }
    });
}

/// Two directions square to `n` and to each other.
fn basis(n: Vec3) -> (Vec3, Vec3) {
    let e1 = if n.z.abs() > 0.9 { Vec3::X } else { Vec3::Z.cross(n).normalize() };
    (e1, n.cross(e1).normalize())
}

/// A fir: a trunk under tiers of drooping sprays of needles, each tier a part of its own round a
/// dark cone, narrowing to a spire.
fn fir(variant: usize) -> Model {
    let mut rng = Rng::new(211 + variant as u64 * 23);
    let (h, r, tiers) = match variant % PINES {
        0 => (13.6, 4.0, 6),
        1 => (12.4, 4.3, 6),
        _ => (14.6, 3.7, 7),
    };
    let mut g = Geo::default();
    conifer(&mut g, &mut rng, h, r, tiers, 0.5);
    Model { geo: g, ..Default::default() }
}

/// A young fir, [`YOUNG_SIZE`] of a grown one.
fn young_fir() -> Model {
    let mut rng = Rng::new(241);
    let mut g = Geo::default();
    conifer(&mut g, &mut rng, 13.6 * YOUNG_SIZE, 4.0 * YOUNG_SIZE * 1.1, 4, 0.22);
    Model { geo: g, ..Default::default() }
}

fn conifer(g: &mut Geo, rng: &mut Rng, h: f32, r: f32, tiers: usize, girth: f32) {
    kit::lathe(g, Mat::Oak, 0.72, Vec3::ZERO, Vec3::Z, &[(girth * 1.45, 0.0), (girth * 1.05, h * 0.04), (girth, h * 0.12), (girth * 0.6, h * 0.55)], 7);
    for i in 0..tiers {
        let t = i as f32 / (tiers - 1) as f32;
        // The lowest tier leaves the trunk's foot in view, as pine.png does.
        let z0 = h * (0.2 + 0.6 * t);
        let rr = r * (1.0 - 0.74 * t);
        let tall = h * (0.22 - 0.07 * t);
        let light = 0.86 + 0.2 * t;
        let turn = rng.range(0.0, TAU);
        let n = (5.0 + 4.0 * (1.0 - t)).round() as usize;
        g.one_part(|g| {
            kit::lathe(g, Mat::Pine, 0.6 * light, Vec3::Z * z0, Vec3::Z, &[(rr * 0.62, 0.0), (rr * 0.3, tall * 0.55), (0.0, tall)], 8);
            for k in 0..n {
                let a = turn + k as f32 / n as f32 * TAU + rng.range(-0.12, 0.12);
                let d = vec3(a.cos(), a.sin(), 0.0);
                let base = Vec3::Z * (z0 + tall * 0.78) + d * rr * 0.08;
                let tip = Vec3::Z * (z0 - tall * 0.1) + d * rr * rng.range(0.95, 1.05);
                let len = (tip - base).length();
                kit::leaf_in(g, Mat::Pine, jitter(rng, 0.07) * light, base, tip - base, len, len * 0.82);
            }
        });
    }
    // The spire: a few sprays pointing up.
    let top = Vec3::Z * (h * 0.79 + h * 0.15);
    g.one_part(|g| {
        for k in 0..4 {
            let a = k as f32 / 4.0 * TAU + 0.4;
            let d = vec3(a.cos() * 0.3, a.sin() * 0.3, 1.0);
            kit::leaf_in(g, Mat::Pine, 1.04, top - Vec3::Z * h * 0.06, d, h * 0.1, h * 0.05);
        }
    });
}

// ------------------------------------------------------------------ stones

/// A heap of field stone: mounds of big bevelled blocks in courses, three when full, fewer as
/// it is quarried down (`size` 2, 1, 0), with a few loose stones round the foot.
fn stone_heap(shape: usize, size: usize) -> Model {
    let mut rng = Rng::new(307 + shape as u64 * 13 + size as u64 * 5);
    // (centre, radius, height) of each mound, the biggest first; the second shape mirrors the
    // first across the view and shifts it, so neighbouring heaps differ.
    let mut mounds = vec![(vec2(-1.0, -0.5), 2.9, 5.0), (vec2(1.4, -1.0), 2.1, 3.2), (vec2(0.6, 1.5), 1.9, 2.4)];
    if shape % STONE_SHAPES == 1 {
        for m in &mut mounds {
            m.0 = vec2(m.0.y, m.0.x) + vec2(0.2, -0.1);
        }
        mounds[0].2 = 4.4;
        mounds[1].2 = 3.6;
    }
    let keep = size.min(STONE_SIZES - 1) + 1;
    mounds.truncate(keep);
    if size == 0 {
        mounds[0].1 = 2.8;
        mounds[0].2 = 3.2;
    }
    let height = |p: Vec2| mounds.iter().map(|&(c, r, h)| h * (1.0 - ((p - c).length() / r).powi(2))).fold(0.0, f32::max);
    let lim = 3.3;
    let blocks = kit::outcrop(&mut rng, Vec2::splat(-lim), Vec2::splat(lim), 2.0, 1.9, height);
    let mut g = Geo::default();
    for b in &blocks {
        b.build(&mut g, &mut rng, Mat::Fieldstone);
    }
    // Loose stones at the foot, in front where they show.
    for i in 0..3 + size {
        let a = rng.range(-0.3, 1.9) + i as f32 * 0.9;
        let at = vec2(a.cos(), a.sin()) * rng.range(2.4, 2.9);
        if height(at) > 0.0 {
            continue;
        }
        let s = rng.range(0.45, 0.7);
        let turn = rng.range(0.0, PI);
        kit::stone(&mut g, &mut rng, Mat::Fieldstone, at.extend(0.0), vec3(s * 1.2, s, s * 0.7), turn);
    }
    Model { geo: g, ..Default::default() }
}

// ------------------------------------------------------------------ grain

/// Half the side of a field's square bed, in model units: its diamond is about as wide as the
/// painted field (23 world pixels).
pub const FIELD_HALF: f32 = 3.25;
/// Rows of plants, and plants per row.
const ROWS: usize = 9;
const ROW_GAP: f32 = 0.68;
/// Height of the ridges the plants grow on.
const RIDGE: f32 = 0.26;

/// The ploughed bed under a field: dark earth with a ridge along every row, the furrows between
/// them in shade. Drawn flat on the ground under roads.
fn soil() -> Model {
    let mut rng = Rng::new(401);
    let mut g = Geo::default();
    let h = FIELD_HALF;
    kit::block(&mut g, Mat::Mud, 0.8, vec3(-h, -h, 0.0), vec3(h, h, 0.1), 0.08);
    for k in 0..ROWS {
        let y = row_y(k);
        kit::block(&mut g, Mat::Mud, jitter(&mut rng, 0.06), vec3(-h + 0.2, y - 0.23, 0.0), vec3(h - 0.2, y + 0.23, RIDGE), 0.1);
    }
    Model { geo: g, ..Default::default() }
}

fn row_y(k: usize) -> f32 {
    (k as f32 - (ROWS - 1) as f32 * 0.5) * ROW_GAP
}

/// The plants of a field at growth `stage`, standing in rows on the soil's ridges.
fn field_plants(stage: usize) -> Model {
    let mut rng = Rng::new(503 + stage as u64);
    let mut g = Geo::default();
    let golden = PI * (3.0 - 5f32.sqrt());
    for k in 0..ROWS {
        for j in 0..ROWS {
            let x = row_y(j) + rng.range(-0.08, 0.08) + if k % 2 == 1 { 0.12 } else { -0.12 };
            let at = vec3(x, row_y(k) + rng.range(-0.08, 0.08), RIDGE - 0.04);
            let turn = rng.range(0.0, TAU);
            let blade = |g: &mut Geo, rng: &mut Rng, mat: Mat, i: usize, from: Vec3, len: f32, w: f32, rise: f32| {
                let a = turn + i as f32 * golden;
                let mut dir = vec3(a.cos(), a.sin(), rise);
                // Blades at the edge turn back over the bed rather than over the grass.
                let tip = from + dir.normalize() * len;
                if tip.x.abs() > FIELD_HALF + 0.3 {
                    dir.x = -dir.x;
                }
                if tip.y.abs() > FIELD_HALF + 0.3 {
                    dir.y = -dir.y;
                }
                kit::leaf_in(g, mat, jitter(rng, 0.08), from, dir, len, w);
            };
            match stage {
                // Sown: the first pair of green tips.
                0 => {
                    for i in 0..2 {
                        blade(&mut g, &mut rng, Mat::Shoot, i, at, 0.55, 0.16, 2.6);
                    }
                }
                // Sprouting: a tuft of blades.
                1 => {
                    for i in 0..3 {
                        blade(&mut g, &mut rng, Mat::Shoot, i, at, 1.0, 0.24, 1.6);
                    }
                }
                // Young: a green stalk in a sheaf of long arching blades.
                2 => {
                    let h = rng.range(1.5, 1.8);
                    stalk(&mut g, Mat::Shoot, 0.95, at, at + Vec3::Z * h, 0.07);
                    for i in 0..3 {
                        blade(&mut g, &mut rng, Mat::Shoot, i, at + Vec3::Z * (0.2 + 0.3 * i as f32), 1.35, 0.28, 1.4);
                    }
                }
                // Tall: green stalks with slim upright ears turning straw-yellow.
                3 => {
                    let top = at + vec3(rng.range(-0.1, 0.1), rng.range(-0.1, 0.1), rng.range(2.8, 3.2));
                    stalk(&mut g, Mat::Shoot, 1.0, at, top, 0.075);
                    for i in 0..2 {
                        blade(&mut g, &mut rng, Mat::Shoot, i, at + Vec3::Z * (0.6 + 0.7 * i as f32), 1.5, 0.24, 0.7);
                    }
                    let shade = jitter(&mut rng, 0.06) * 0.9;
                    ear(&mut g, Mat::Hay, shade, top, Vec3::Z, 1.25, 0.22);
                }
                // Ripe: golden straw, each stalk bowed by a fat ear.
                _ => {
                    let h = rng.range(2.5, 2.9);
                    // The ears all bow the same way, a little apart, as a field does in the wind.
                    let a = -0.95 + rng.range(-0.45, 0.45);
                    let lean = vec3(a.cos(), a.sin(), 0.0);
                    let top = at + lean * 0.2 + Vec3::Z * h;
                    stalk(&mut g, Mat::Wheat, 0.82, at, top, 0.1);
                    blade(&mut g, &mut rng, Mat::Wheat, 0, at + Vec3::Z * 1.1, 1.3, 0.22, 0.4);
                    let shade = jitter(&mut rng, 0.07);
                    ear(&mut g, Mat::Wheat, shade, top - lean * 0.05, lean * 0.45 + Vec3::Z, 1.6, 0.36);
                }
            }
        }
    }
    Model { geo: g, fine: true, ..Default::default() }
}

/// A straight stalk from `a` to `b`.
fn stalk(g: &mut Geo, mat: Mat, shade: f32, a: Vec3, b: Vec3, r: f32) {
    let len = (b - a).length();
    kit::lathe(g, mat, shade, a, b - a, &[(r, 0.0), (r * 0.75, len)], 4);
}

/// An ear of grain from `base` along `dir`, `len` long and `r` thick: rings of four kernels,
/// each ring turned half a kernel from the one below, so their faces make the chevrons of a
/// painted ear; fattest a little below the middle and pointed at the tip. One part.
fn ear(g: &mut Geo, mat: Mat, shade: f32, base: Vec3, dir: Vec3, len: f32, r: f32) {
    let d = dir.normalize();
    let (e1, e2) = basis(d);
    let rings = 5;
    let ring = |k: usize| -> [Vec3; 4] {
        let t = k as f32 / (rings + 1) as f32;
        let w = r * (t * (1.0 - t) * 4.0).clamp(0.0, 1.0).sqrt() * (1.0 - 0.25 * t);
        let off = if k % 2 == 1 { PI * 0.25 } else { 0.0 };
        std::array::from_fn(|i| {
            let a = off + i as f32 * PI * 0.5;
            base + d * (len * t) + (e1 * a.cos() + e2 * a.sin()) * w
        })
    };
    let tip = base + d * len;
    let axis_at = |p: Vec3| base + d * (p - base).dot(d);
    g.one_part(|g| {
        let mut tri = |p: [Vec3; 3], k: f32| {
            let c = (p[0] + p[1] + p[2]) / 3.0;
            let mut n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
            let p = if n.dot(c - axis_at(c)) < 0.0 {
                n = -n;
                [p[0], p[2], p[1]]
            } else {
                p
            };
            let uv: Vec<Vec2> = p.iter().map(|q| vec2(q.dot(e1), q.dot(d))).collect();
            g.face(mat, shade * k, n, &p, &uv);
        };
        let first = ring(1);
        for i in 0..4 {
            tri([base, first[i], first[(i + 1) % 4]], 0.9);
        }
        for k in 1..rings {
            let (lo, hi) = (ring(k), ring(k + 1));
            // `hi` is turned an eighth further than `lo` (or back), so each kernel of one ring
            // sits between two of the other.
            let (lo, hi) = if k % 2 == 1 { (hi, lo) } else { (lo, hi) };
            for i in 0..4 {
                tri([lo[i], lo[(i + 1) % 4], hi[i]], 1.0);
                tri([hi[i], lo[(i + 1) % 4], hi[(i + 1) % 4]], 1.08);
            }
        }
        let last = ring(rings);
        for i in 0..4 {
            tri([last[i], last[(i + 1) % 4], tip], 1.0);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_indices_count_every_model() {
        let n = models().len();
        assert_eq!(field(FIELD_STAGES - 1), n - 1);
        assert_eq!(stones(STONE_SHAPES - 1, STONE_SIZES - 1) + 1, SOIL);
        assert_eq!(tree(true, 0, true) + 1, stones(0, 0));
        assert_eq!(tree(false, 0, true) + 1, tree(true, 0, false));
        assert_eq!(field_stage(0.0), 0);
        assert_eq!(field_stage(0.99), FIELD_STAGES - 2);
        assert_eq!(field_stage(1.0), FIELD_STAGES - 1);
    }

    /// Nature stays on its node, above ground, finite and cheap to bake.
    #[test]
    fn nature_keeps_to_its_node() {
        for (i, m) in models().iter().enumerate() {
            let g = &m.geo;
            assert!(!g.vertices.is_empty(), "nature model {i} is empty");
            assert!(g.vertices.iter().all(|v| v.position.is_finite() && v.normal.is_finite()), "nature model {i} has vertices that are not finite");
            let (lo, hi) = g.bounds();
            assert!(lo.z > -0.05, "nature model {i} reaches below ground: {lo}");
            // A tree's crown may reach over its neighbours' ground a little, as the paintings'
            // do; heaps keep to their bed, and a field's leaves hang over its edge at most a
            // little.
            let reach = if i < stones(0, 0) { 6.4 } else { FIELD_HALF + 0.5 };
            assert!(lo.x > -reach && lo.y > -reach && hi.x < reach && hi.y < reach, "nature model {i} spreads too far: {lo} .. {hi}");
            assert!(hi.z < 16.0, "nature model {i} is too tall: {}", hi.z);
            assert!(g.vertices.len() < 16_000, "nature model {i} has {} vertices", g.vertices.len());
        }
    }

    /// The young trees are about [`YOUNG_SIZE`] of the grown ones, so a tree doesn't jump when
    /// it changes model; grown trees keep near the paintings' size (oak 25, pine 20 world
    /// pixels across).
    #[test]
    fn trees_grow_smoothly_and_match_the_paintings() {
        let ms = models();
        let across = |i: usize| {
            // Width on screen in world pixels: along the screen's x, model (y - x) / sqrt 2.
            let xs = ms[i].geo.vertices.iter().map(|v| (v.position.y - v.position.x) * std::f32::consts::FRAC_1_SQRT_2 * super::super::UNIT);
            let (lo, hi) = xs.fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
            hi - lo
        };
        let tall = |i: usize| ms[i].geo.bounds().1.z;
        for pine in [false, true] {
            let grown = tall(tree(pine, 0, false));
            let young = tall(tree(pine, 0, true));
            assert!((young / grown - YOUNG_SIZE).abs() < 0.12, "pine {pine}: young {young} against grown {grown}");
            let want = if pine { 20.0 } else { 25.0 };
            for v in 0..3 {
                let w = across(tree(pine, v, false));
                assert!((w - want).abs() < want * 0.15, "pine {pine} variant {v} is {w} world px across, the painting {want}");
            }
        }
    }
}
