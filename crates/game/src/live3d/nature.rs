//! Trees, stone heaps and grain fields for the illustrated style, modelled with the kit so they
//! stand among the live buildings in the same light and ink (docs/live3d-style.md).
//!
//! - **Oaks**: a short thick trunk on a flared foot of roots under a rounded crown of bevelled
//!   leaf cubes in clumps, dark olive underneath to yellow-green on top, as oak.png's.
//! - **Firs**: a short trunk under stepped tiers of deep green leaf cubes narrowing into a
//!   rounded cone, as pine.png's.
//! - **Stone heaps**: two or three big sandstone boulders with softly rounded edges and cracks,
//!   losing boulders, smallest first, as they are quarried.
//! - **Grain**: a ploughed bed (drawn flat under roads, as the modelled styles' soil) and the
//!   plants in five stages, from the first green blades to a full, golden ripe field.
//!
//! Each species has [`OAKS`] or [`PINES`] grown crowns, built once and picked per node, and one
//! young tree.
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
    // The game shades nature from its sprites' silhouettes, as it does the paintings.
    for m in &mut out {
        m.silhouette_shadow = true;
    }
    out
}

/// The index of a tree: `variant` picks one of the grown shapes (any number, wrapped).
pub fn tree(pine: bool, variant: usize, young: bool) -> usize {
    let (base, n) = if pine { (OAKS + 1, PINES) } else { (0, OAKS) };
    base + if young { n } else { variant % n }
}

/// The model that draws a tree on a node that picks `variant`, `growth` (0..1) of the way to
/// grown, and how much bigger than a grown tree's to draw it at that growth, given each model's
/// height on screen (`top`, see [`super::top`]; `None` while it isn't baked). A young model is
/// drawn as tall as its grown tree would be, so the tree doesn't jump when it swaps models.
/// `None` while the models it needs aren't baked.
pub fn tree_model(pine: bool, variant: usize, growth: f32, top: impl Fn(usize) -> Option<f32>) -> Option<(usize, f32)> {
    let grown = tree(pine, variant, false);
    let grown_top = top(grown)?;
    if growth >= YOUNG_UNTIL {
        return Some((grown, 1.0));
    }
    let young = tree(pine, variant, true);
    Some((young, grown_top / top(young)?))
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

/// Colours of the painted crowns: oak.png goes from dark olive underneath to yellow-green on
/// top, pine.png from deep to mid green.
const OAK_UNDER: Vec3 = Vec3::new(68.0, 98.0, 20.0);
const OAK_TOP: Vec3 = Vec3::new(192.0, 186.0, 38.0);
const FIR_UNDER: Vec3 = Vec3::new(40.0, 98.0, 50.0);
const FIR_TOP: Vec3 = Vec3::new(106.0, 166.0, 74.0);

/// The shape of an oak, as oak.png draws it: a short thick trunk on a flared foot of roots, and
/// a big rounded crown (centred `centre` high, `rx` across and `rz` up and down) of clusters of
/// bevelled leaf cubes `cube` on a side.
struct OakShape {
    seed: u64,
    girth: f32,
    centre: f32,
    rx: f32,
    rz: f32,
    cube: f32,
    roots: bool,
}

fn oak(variant: usize) -> Model {
    let shape = match variant % OAKS {
        0 => OakShape { seed: 101, girth: 1.0, centre: 8.5, rx: 4.9, rz: 3.9, cube: 1.2, roots: true },
        1 => OakShape { seed: 118, girth: 1.05, centre: 8.2, rx: 5.1, rz: 3.6, cube: 1.22, roots: true },
        _ => OakShape { seed: 135, girth: 0.95, centre: 8.8, rx: 4.65, rz: 4.1, cube: 1.18, roots: true },
    };
    broadleaf(&shape)
}

/// A young oak, [`YOUNG_SIZE`] of a grown one: a slim stem under a small crown of the same cubes.
fn young_oak() -> Model {
    broadleaf(&OakShape { seed: 151, girth: 0.42, centre: 4.5, rx: 2.6, rz: 2.05, cube: 0.66, roots: false })
}

fn broadleaf(o: &OakShape) -> Model {
    let mut rng = Rng::new(o.seed);
    let mut g = Geo::default();
    let r = o.girth;
    let top = o.centre - o.rz * 0.3;
    // The trunk: thick and short, flaring into its roots, as oak.png's.
    let trunk = [(r * 1.75, 0.0), (r * 1.3, 0.35), (r * 1.08, 0.9), (r, 1.8), (r * 0.92, top)];
    kit::lathe(&mut g, Mat::Trunk, 1.0, Vec3::ZERO, Vec3::Z, &trunk, 10);
    if o.roots {
        let a0 = rng.range(0.0, TAU);
        for i in 0..5 {
            let a = a0 + i as f32 / 5.0 * TAU + rng.range(-0.3, 0.3);
            let d = vec3(a.cos(), a.sin(), 0.0);
            let from = d * r * 0.55 + Vec3::Z * (r * 1.3);
            let to = d * r * rng.range(1.9, 2.2) + Vec3::Z * 0.1;
            let len = (to - from).length();
            kit::lathe(&mut g, Mat::Trunk, 0.96 * jitter(&mut rng, 0.05), from, to - from, &[(r * 0.62, 0.0), (r * 0.5, len * 0.45), (r * 0.3, len * 0.85), (r * 0.12, len)], 7);
        }
    }
    // Two boughs forking into the crown, where its underside shows them.
    let fork = Vec3::Z * (o.centre - o.rz * 0.75);
    for k in [-1.0f32, 1.0] {
        let a = rng.range(0.0, 0.5) + if k > 0.0 { 0.3 } else { 1.9 };
        let to = Vec3::Z * o.centre + vec3(a.cos(), a.sin(), 0.0) * o.rx * 0.45;
        let len = (to - fork).length();
        kit::lathe(&mut g, Mat::Trunk, 0.92, fork - Vec3::Z * r, to - fork + Vec3::Z * r, &[(r * 0.6, 0.0), (r * 0.32, len)], 6);
    }
    cube_crown(&mut g, &mut rng, Vec3::Z * o.centre, o.rx, o.rz, o.cube, (OAK_UNDER, OAK_TOP));
    Model { geo: g, ..Default::default() }
}

/// Sets the colour of the vertices from `from` on (keeping their part).
fn paint(g: &mut Geo, from: usize, rgb: Vec3) {
    let c = rgb.clamp(Vec3::ZERO, Vec3::splat(255.0));
    for v in &mut g.vertices[from..] {
        v.color[0] = c.x as u8;
        v.color[1] = c.y as u8;
        v.color[2] = c.z as u8;
    }
}

/// A leaf cube from `lo` to `hi`, its own part (so ink runs round it, unless inside
/// [`Geo::one_part`]): its top `rgb`, its sides going to `side`, as the painted leaf cubes are
/// lit yellow on top and greener down their sides.
fn leaf_cube(g: &mut Geo, lo: Vec3, hi: Vec3, rgb: Vec3, side: Vec3, bevel: f32) {
    let from = g.vertices.len();
    kit::front_block(g, Mat::Foliage, 1.0, lo, hi, (hi.x - lo.x) * bevel);
    paint(g, from, rgb);
    let side = side.clamp(Vec3::ZERO, Vec3::splat(255.0));
    for v in &mut g.vertices[from..] {
        let up = v.normal.z.clamp(0.0, 1.0);
        let c = side.lerp(Vec3::new(v.color[0] as f32, v.color[1] as f32, v.color[2] as f32), up * up);
        v.color[0] = c.x as u8;
        v.color[1] = c.y as u8;
        v.color[2] = c.z as u8;
    }
}

/// A rounded crown of leaf blocks, as the paintings build theirs: blocks of eight small rounded
/// cubes (two by two by two, `s` on a side, one part, so only their grooves show inside a
/// block) heaped over an egg round `centre`, `rx` across and `rz` up and down, on a dark heart
/// that fills what shows between them. The blocks sit where an even spiral over the egg puts
/// them, each shifted a little, so the crown is round like the painted one and every tree is its
/// own, never a grid. Each block is coloured by how high it is and how much it faces up, from
/// `under` to `top`, its sides greener than its top. Blocks round the far side and cubes turned
/// into the crown (never seen) are left out.
fn cube_crown(g: &mut Geo, rng: &mut Rng, centre: Vec3, rx: f32, rz: f32, s: f32, (under, top): (Vec3, Vec3)) {
    let block = s * 2.0;
    let (hx, hz) = (rx - block * 0.6, rz - block * 0.6);
    let from = g.vertices.len();
    g.one_part(|g| {
        let profile: Vec<(f32, f32)> = (0..=6).map(|i| {
            let a = -PI * 0.5 + PI * i as f32 / 6.0;
            (hx * a.cos(), hz * (1.0 + a.sin()))
        }).collect();
        kit::lathe(g, Mat::Foliage, 1.0, centre - Vec3::Z * hz, Vec3::Z, &profile, 10);
    });
    paint(g, from, under * 0.75);
    let view = vec3(1.0, 1.0, 0.8).normalize();
    // Enough blocks to cover the egg the blocks' middles lie on.
    let (a, c) = (rx - block * 0.5, rz - block * 0.5);
    let area = 4.0 * PI * ((a * a * a * a + 2.0 * a * a * c * c) / 3.0).sqrt();
    let n = (area / (block * block) * 1.0).round() as usize;
    let golden = PI * (3.0 - 5f32.sqrt());
    let turn = rng.range(0.0, TAU);
    for i in 0..n {
        let dz = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
        let ring = (1.0 - dz * dz).max(0.0).sqrt();
        let ang = turn + i as f32 * golden + rng.range(-0.15, 0.15);
        let dir = vec3(ang.cos() * ring, ang.sin() * ring, dz);
        if dir.dot(view) < -0.4 {
            continue;
        }
        let on = vec3(dir.x * rx, dir.y * rx, dir.z * rz);
        let normal = vec3(on.x / (rx * rx), on.y / (rx * rx), on.z / (rz * rz)).normalize();
        let c = centre + on - normal * block * rng.range(0.45, 0.55) + vec3(rng.range(-0.08, 0.08), rng.range(-0.08, 0.08), rng.range(-0.08, 0.08)) * block;
        let high = ((c.z - (centre.z - rz)) / (2.0 * rz)).clamp(0.0, 1.0);
        let t = (0.5 * high + 0.5 * (normal.z * 0.5 + 0.5)).clamp(0.0, 1.0).powf(1.2);
        let rgb = under.lerp(top, t) * jitter(rng, 0.05);
        g.one_part(|g| {
            for q in 0..8 {
                let o = vec3(if q & 1 == 0 { -1.0 } else { 1.0 }, if q & 2 == 0 { -1.0 } else { 1.0 }, if q & 4 == 0 { -1.0 } else { 1.0 });
                // Cubes turned into the crown, or away from the camera behind the block: hidden.
                if o.normalize().dot(normal) < -0.25 || (o.x < 0.0 && o.y < 0.0 && o.z < 0.0) {
                    continue;
                }
                let m = s * rng.range(0.96, 1.02);
                let at = c + o * (s * 0.5 + 0.01);
                let rgb = rgb * jitter(rng, 0.025);
                leaf_cube(g, at - Vec3::splat(m * 0.5), at + Vec3::splat(m * 0.5), rgb, rgb.lerp(under, 0.4), 0.1);
            }
        });
    }
}

/// Two directions square to `n` and to each other.
fn basis(n: Vec3) -> (Vec3, Vec3) {
    let e1 = if n.z.abs() > 0.9 { Vec3::X } else { Vec3::Z.cross(n).normalize() };
    (e1, n.cross(e1).normalize())
}

/// A fir as pine.png draws it: a short thick trunk under tiers of leaf cubes, each tier a wide
/// ring of cubes stepping up to a narrower ring and a heart, the tiers narrowing into a rounded
/// cone with a cube on top.
fn fir(variant: usize) -> Model {
    let mut rng = Rng::new(211 + variant as u64 * 23);
    let (h, r, tiers) = match variant % PINES {
        0 => (14.2, 4.0, 5),
        1 => (13.2, 4.3, 5),
        _ => (14.8, 3.7, 6),
    };
    let mut g = Geo::default();
    conifer(&mut g, &mut rng, h, r, tiers, 0.95, 1.1);
    Model { geo: g, ..Default::default() }
}

/// A young fir, [`YOUNG_SIZE`] of a grown one.
fn young_fir() -> Model {
    let mut rng = Rng::new(241);
    let mut g = Geo::default();
    conifer(&mut g, &mut rng, 14.2 * YOUNG_SIZE, 4.0 * YOUNG_SIZE * 1.15, 3, 0.3, 0.72);
    Model { geo: g, ..Default::default() }
}

fn conifer(g: &mut Geo, rng: &mut Rng, h: f32, r: f32, tiers: usize, girth: f32, s: f32) {
    // The trunk shows under the lowest tier, as pine.png's: short, thick and flared.
    let z0 = h * 0.24;
    let trunk = [(girth * 1.9, 0.0), (girth * 1.35, 0.3), (girth * 1.1, 0.9), (girth, z0 + s), (girth * 0.7, h * 0.6)];
    kit::lathe(g, Mat::Trunk, 1.0, Vec3::ZERO, Vec3::Z, &trunk, 8);
    let a0 = rng.range(0.0, TAU);
    for i in 0..4 {
        let a = a0 + i as f32 / 4.0 * TAU;
        let d = vec3(a.cos(), a.sin(), 0.0);
        let from = d * girth * 0.5 + Vec3::Z * (girth * 1.4);
        let to = d * girth * 2.1 + Vec3::Z * 0.08;
        let len = (to - from).length();
        kit::lathe(g, Mat::Trunk, 0.92, from, to - from, &[(girth * 0.6, 0.0), (girth * 0.4, len * 0.6), (girth * 0.12, len)], 6);
    }
    // The tiers' dark heart, so no light shows between their cubes.
    let ztop = h - s * 2.3;
    let from = g.vertices.len();
    g.one_part(|g| {
        kit::lathe(g, Mat::Pine, 1.0, Vec3::Z * z0, Vec3::Z, &[(r * 0.5, 0.0), (r * 0.25, (ztop - z0) * 0.7), (s * 0.3, ztop - z0 + s * 0.5)], 8);
    });
    paint(g, from, FIR_UNDER * 0.6);
    let colour = |q: Vec3, lift: f32, rng: &mut Rng| {
        let t = (0.55 * (q.z / h) + 0.45 * lift).clamp(0.0, 1.0);
        FIR_UNDER.lerp(FIR_TOP, t) * jitter(rng, 0.05)
    };
    let cube = |g: &mut Geo, q: Vec3, m: f32, rgb: Vec3| leaf_cube(g, q - Vec3::splat(m * 0.5), q + Vec3::splat(m * 0.5), rgb, rgb.lerp(FIR_UNDER, 0.4), 0.2);
    for i in 0..tiers {
        let t = i as f32 / (tiers - 1) as f32;
        let zb = z0 + (ztop - z0) * t;
        let big = r * (1.0 - 0.72 * t);
        let turn = rng.range(0.0, TAU);
        // A flat tier, as pine.png's: rings from its wide rim inwards, each a little higher.
        let outer = (big - s * 0.5).max(0.0);
        let steps = (outer / (s * 0.95)).ceil() as usize;
        for k in 0..=steps {
            let rad = outer * (1.0 - k as f32 / steps.max(1) as f32);
            if k > 1 && rad < s * 0.45 && i + 1 < tiers {
                // The heart of a tier under another: hidden.
                continue;
            }
            let up = s * 0.24 * k as f32;
            let lift = if k == 0 { 0.2 } else { 0.7 };
            let n = if rad < s * 0.45 { 1 } else { ((TAU * rad / s).round() as usize).max(3) };
            let turn = turn + k as f32 * 0.5;
            for j in 0..n {
                let a = turn + j as f32 / n as f32 * TAU;
                let m = s * rng.range(0.94, 1.04);
                let q = vec3(a.cos() * rad, a.sin() * rad, zb + up + m * 0.5 + rng.range(-0.05, 0.05) * s);
                let rgb = colour(q, lift, rng);
                cube(g, q, m, rgb);
            }
        }
    }
    // The top: four cubes and one on them.
    let zt = ztop + s * 1.1;
    let m = s * 0.8;
    for q in 0..4 {
        let o = vec3(if q & 1 == 0 { -0.5 } else { 0.5 }, if q & 2 == 0 { -0.5 } else { 0.5 }, 0.0) * m;
        let rgb = colour(Vec3::Z * zt, 0.8, rng);
        cube(g, o + Vec3::Z * (zt + m * 0.5), m * 0.98, rgb);
    }
    let rgb = colour(Vec3::Z * h, 1.0, rng);
    cube(g, Vec3::Z * (zt + m * 1.45), m * 0.9, rgb);
}

// ------------------------------------------------------------------ stones

/// A heap of field stone as stones.png draws it: two or three big boulders of warm sandstone
/// with softly rounded edges, each split by cracks into four columns, the biggest tall at the
/// back. Quarried down it loses its boulders (`size` 2, 1, 0).
fn stone_heap(shape: usize, size: usize) -> Model {
    // Seeded by the shape alone and built biggest first, so a heap quarried down keeps the
    // boulders it has left as they were.
    let mut rng = Rng::new(307 + shape as u64 * 13);
    // (centre, half size, height), the biggest first.
    let mut rocks = vec![(vec2(-1.55, -0.85), vec2(2.1, 2.0), 4.5), (vec2(1.8, -1.8), vec2(1.75, 1.7), 2.8), (vec2(0.3, 2.35), vec2(1.5, 1.45), 2.3)];
    if shape % STONE_SHAPES == 1 {
        // The other shape: mirrored across the view, the boulders a little different.
        for r in &mut rocks {
            r.0 = vec2(r.0.y, r.0.x);
            r.1 = vec2(r.1.y, r.1.x);
        }
        rocks[0].2 = 4.0;
        rocks[1].2 = 3.1;
        rocks[2].2 = 2.1;
    }
    rocks.truncate(size.min(STONE_SIZES - 1) + 1);
    let mut g = Geo::default();
    for &(c, half, h) in &rocks {
        boulder(&mut g, &mut rng, c, half, h);
    }
    Model { geo: g, ..Default::default() }
}

/// One boulder round `c`, `half` across and `h` high, as stones.png's: a chunky block with
/// softly rounded edges, its sides leaning in a little, split by two cracks a little off its
/// middle into four columns (each its own part, so the cracks are inked). Only a column's
/// corner on the boulder's outside is rounded; along the cracks the columns meet flush.
fn boulder(g: &mut Geo, rng: &mut Rng, c: Vec2, half: Vec2, h: f32) {
    let split = c + vec2(rng.range(-0.25, 0.25) * half.x, rng.range(-0.25, 0.25) * half.y);
    let lean = h * 0.06;
    for i in 0..2 {
        for j in 0..2 {
            let (x0, x1) = if i == 0 { (c.x - half.x, split.x) } else { (split.x, c.x + half.x) };
            let (y0, y1) = if j == 0 { (c.y - half.y, split.y) } else { (split.y, c.y + half.y) };
            // The back column is the boulder's full height, the others a little lower.
            let hc = if i + j == 0 { h } else { h * rng.range(0.86, 0.97) };
            // Which of the column's corners (lo.x lo.y, hi.x lo.y, hi.x hi.y, lo.x hi.y) is the
            // boulder's outer corner; the corners on its outer sides round a little.
            let outer_x = |x_hi: bool| (i == 1) == x_hi;
            let outer_y = |y_hi: bool| (j == 1) == y_hi;
            let corner = |x_hi: bool, y_hi: bool, r: f32| match (outer_x(x_hi), outer_y(y_hi)) {
                (true, true) => r,
                (true, false) | (false, true) => r * 0.3,
                _ => 0.12,
            };
            let ring = |f: f32, round: f32, r: f32| {
                let out = lean * f + round;
                let crack = 0.03 + round * 0.5;
                let lo = vec2(x0 + if i == 0 { out } else { crack }, y0 + if j == 0 { out } else { crack });
                let hi = vec2(x1 - if i == 1 { out } else { crack }, y1 - if j == 1 { out } else { crack });
                (lo, hi, [corner(false, false, r), corner(true, false, r), corner(true, true, r), corner(false, true, r)], hc * f)
            };
            let rings = [ring(0.0, 0.0, 0.35), ring(0.55, 0.0, 0.38), ring(1.0 - 0.22 / hc, 0.0, 0.4), ring(1.0 - 0.06 / hc, 0.08, 0.42), ring(1.0, 0.2, 0.44)];
            loft(g, Mat::Fieldstone, jitter(rng, 0.04), &rings);
        }
    }
}

/// A column of rock: rings of a rectangle (`lo`, `hi`) with each corner cut by its own chamfer
/// (lo.x lo.y, hi.x lo.y, hi.x hi.y, lo.x hi.y), at rising heights, joined by flat faces and
/// capped on top. One part.
fn loft(g: &mut Geo, mat: Mat, shade: f32, rings: &[(Vec2, Vec2, [f32; 4], f32)]) {
    g.next_part();
    let points = |&(lo, hi, cut, z): &(Vec2, Vec2, [f32; 4], f32)| -> [Vec3; 8] {
        let most = ((hi.x - lo.x) * 0.45).min((hi.y - lo.y) * 0.45).max(0.0);
        let [a, b, c, d] = cut.map(|k| k.clamp(0.0, most).max(0.001));
        [
            vec3(lo.x + a, lo.y, z),
            vec3(hi.x - b, lo.y, z),
            vec3(hi.x, lo.y + b, z),
            vec3(hi.x, hi.y - c, z),
            vec3(hi.x - c, hi.y, z),
            vec3(lo.x + d, hi.y, z),
            vec3(lo.x, hi.y - d, z),
            vec3(lo.x, lo.y + a, z),
        ]
    };
    for w in rings.windows(2) {
        let (a, b) = (points(&w[0]), points(&w[1]));
        for i in 0..8 {
            let k = (i + 1) % 8;
            let q = [a[i], a[k], b[k], b[i]];
            let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or_zero();
            let along = (q[1] - q[0]).normalize_or_zero();
            let uv: Vec<Vec2> = q.iter().map(|p| vec2(p.dot(along), p.z)).collect();
            g.face(mat, shade, n, &q, &uv);
        }
    }
    let cap = points(rings.last().expect("a column has rings"));
    let uv: Vec<Vec2> = cap.iter().map(|p| p.truncate()).collect();
    g.face(mat, shade, Vec3::Z, &cap, &uv);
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
/// Ripe grain: rows and spacing, packed tighter than the growing stages.
const RIPE_ROWS: usize = 10;
const RIPE_GAP: f32 = 0.68;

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
    // Ripe grain stands packed as tight as wheat.png's, over a floor of straw, so no soil shows.
    let (rows, gap) = if stage == FIELD_STAGES - 1 { (RIPE_ROWS, RIPE_GAP) } else { (ROWS, ROW_GAP) };
    let place = |k: usize| (k as f32 - (rows - 1) as f32 * 0.5) * gap;
    if stage == FIELD_STAGES - 1 {
        let h = FIELD_HALF;
        // A sheaf-high mass of straw inside the outer rows, so no soil or shade shows
        // between the stalks.
        kit::block(&mut g, Mat::Wheat, 0.68, vec3(-h + 0.3, -h + 0.3, 0.0), vec3(h - 0.3, h - 0.3, 1.5), 0.1);
    }
    for k in 0..rows {
        for j in 0..rows {
            let x = place(j) + rng.range(-0.06, 0.06) + if k % 2 == 1 { gap * 0.18 } else { -gap * 0.18 };
            let at = vec3(x, place(k) + rng.range(-0.06, 0.06), RIDGE - 0.04);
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
                // Ripe: golden straw, each stalk crowned by a fat ear standing nearly upright,
                // as wheat.png's.
                _ => {
                    let h = rng.range(2.5, 2.9);
                    let a = -0.95 + rng.range(-0.6, 0.6);
                    let lean = vec3(a.cos(), a.sin(), 0.0) * rng.range(0.04, 0.14);
                    let top = at + lean * 1.5 + Vec3::Z * h;
                    stalk(&mut g, Mat::Wheat, 0.9, at, top, 0.2);
                    let shade = jitter(&mut rng, 0.06);
                    ear(&mut g, Mat::Wheat, shade, top - Vec3::Z * 0.15, lean + Vec3::Z, 2.0, 0.4);
                    // The rows along the sides in view droop a second ear outwards, so those
                    // sides are ears from top to bottom, as the painting's are.
                    let out = vec3((j + 1 == rows) as u8 as f32, (k + 1 == rows) as u8 as f32, 0.0);
                    if out != Vec3::ZERO {
                        let low = at - out * 0.2 + Vec3::Z * rng.range(0.45, 0.75);
                        ear(&mut g, Mat::Wheat, shade * 0.95, low, out * 0.2 + Vec3::Z, 1.7, 0.38);
                    }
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
            let reach = if i < stones(0, 0) { 6.4 } else if i < SOIL { 4.0 } else { FIELD_HALF + 0.5 };
            assert!(lo.x > -reach && lo.y > -reach && hi.x < reach && hi.y < reach, "nature model {i} spreads too far: {lo} .. {hi}");
            assert!(hi.z < 16.0, "nature model {i} is too tall: {}", hi.z);
            assert!(g.vertices.len() < 16_000, "nature model {i} has {} vertices", g.vertices.len());
        }
    }

    /// A heap shrinks as it is quarried: fewer stones never pick a bigger heap, and a smaller
    /// heap is the bigger one with boulders taken away, the rest left as they were.
    #[test]
    fn heaps_shrink_as_they_are_quarried() {
        assert_eq!(stone_size(1), 0);
        assert_eq!(stone_size(8), STONE_SIZES - 1);
        for amount in 1..8u8 {
            assert!(stone_size(amount) <= stone_size(amount + 1), "{amount} stones pick a bigger heap than {}", amount + 1);
        }
        let ms = models();
        for shape in 0..STONE_SHAPES {
            for size in 1..STONE_SIZES {
                let (small, big) = (&ms[stones(shape, size - 1)].geo.vertices, &ms[stones(shape, size)].geo.vertices);
                assert!(small.len() < big.len(), "heap {shape}/{size} is no bigger than the size below");
                let kept = small.iter().zip(big.iter()).all(|(a, b)| a.position == b.position);
                assert!(kept, "heap {shape}: quarrying from size {size} changes the boulders left");
            }
        }
    }

    /// A tree is as tall on screen just before it swaps from the young model to the grown one as
    /// just after, for every grown variant (measured as the game draws them: projected height
    /// times the scale [`tree_model`] gives).
    #[test]
    fn trees_dont_jump_when_they_grow_up() {
        let ms = models();
        let top = |i: usize| Some(super::super::top(&ms[i].geo));
        for pine in [false, true] {
            for v in 0..3 {
                let drawn = |growth: f32| {
                    let (i, k) = tree_model(pine, v, growth, top).expect("every model has a height");
                    // The game's growth scale (`tree_scale`): continuous through the swap.
                    top(i).unwrap() * k * (0.3 + 0.7 * growth)
                };
                let (before, after) = (drawn(YOUNG_UNTIL - 1e-4), drawn(YOUNG_UNTIL));
                assert!((before / after - 1.0).abs() < 0.01, "pine {pine} variant {v}: {before} world px young, {after} grown");
                assert!(drawn(0.0) < drawn(0.2) && drawn(0.2) < before, "pine {pine} variant {v} doesn't grow while young");
            }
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
