//! The mint: a sober house of dressed limestone under an ochre roof, a columned portico with a
//! stone pediment before its gable to the front-left, and a tall arched window in its long
//! side, as in the painting it replaces.
//!
//! What it shows follows what it does (strikes coins from gold and coal): a screw press out
//! before the portico, a table with scales and stacks of gold coins, a crate of coal, a sign
//! with a gold coin, and the furnace's smoke over the roof.
use super::kit::{self, Frame, Gable, Hole, DOOR_H, DOOR_W, WALL};
use super::{Geo, Mat, Model, Rng};
use macroquad::prelude::*;
use vox::shape::Emit;

// The house, in model units around the node: the ridge runs along x, the gable faces +x.
const X0: f32 = -7.5;
const X1: f32 = 2.0;
const Y0: f32 = -6.8;
const Y1: f32 = 3.4;
const EAVE: f32 = 8.4;
/// The portico: how far it stands out from the gable, and its entablature height.
const PORCH: f32 = 3.8;
const ENTAB: f32 = 6.8;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x3171);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let front = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let side = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);

    let door_u = (wide - DOOR_W) * 0.5;
    let door = kit::arched_hole(door_u, 0.6, DOOR_W, DOOR_H);
    let (win_u, win_z, win_w, win_h) = (2.8, 1.8, 3.0, 4.6);
    let tall = kit::arched_hole(win_u, win_z, win_w, win_h);
    let small = Hole { u: (6.8, 8.0), z: (3.4, 5.0) };
    for (f, len, holes) in [(&front, wide, vec![door]), (&side, deep, vec![tall, small]), (&back, wide, vec![]), (&rear, deep, vec![])] {
        kit::masonry(&mut g, &mut rng, f, len, (0.0, EAVE - 0.5), &holes, Mat::Limestone);
        kit::quoins(&mut g, &mut rng, f, len, (0.0, EAVE - 0.55), &holes, Mat::Limestone);
        // A dressed cornice instead of an oak plate.
        f.boxed(&mut g, Mat::Limestone, 1.05, (-0.15, len + 0.15), (EAVE - 0.55, EAVE), (-WALL, 0.3), kit::BEVEL);
    }
    kit::arched_door(&mut g, &mut rng, &front, door_u, 0.6, DOOR_W, DOOR_H);
    lattice_window(&mut g, &mut rng, &side, win_u, win_z, win_w, win_h);
    kit::casement(&mut g, &side, small.u.0, small.z.0, small.u.1 - small.u.0, small.z.1 - small.z.0);

    let roof = Gable {
        centre: vec2((X0 + X1) * 0.5, (Y0 + Y1) * 0.5),
        ridge: Vec3::X,
        half_len: deep * 0.5,
        half_span: wide * 0.5,
        eave: EAVE,
        tile: Mat::Ochre,
    };
    roof.build(&mut g, &mut rng);
    roof.gable_end(&mut g, &mut rng, 1.0);
    roof.gable_end(&mut g, &mut rng, -1.0);
    let ridge = roof.ridge_z();
    let smoke = kit::chimney(&mut g, &mut rng, vec2(X0 + 2.2, Y0 + 2.0), ridge - 2.8, ridge + 1.4, 2.0, Mat::Limestone);

    portico(&mut g, &mut rng);
    let porch_mid = vec2(X1 + PORCH * 0.5, (Y0 + Y1) * 0.5);

    // The screw press stands out before the portico, the table of coins beside it.
    press(&mut g, &mut rng, vec3(X1 + PORCH + 0.9, porch_mid.y - 0.6, 0.0));
    let table = vec3(X1 + PORCH - 0.4, Y1 + 2.2, 0.0);
    kit::bench(&mut g, &mut rng, table, Vec3::Y, 3.0, 1.9, 2.0);
    scales(&mut g, table + vec3(0.0, -0.7, 2.0));
    for (dx, dy, n) in [(-0.4, 0.5, 5usize), (0.3, 0.6, 3), (0.0, 1.1, 4), (0.45, 0.05, 2)] {
        for k in 0..n {
            let c = table + vec3(dx + 0.03 * (k % 2) as f32, dy, 2.0 + k as f32 * 0.12);
            kit::lathe(&mut g, Mat::Gold, 1.0, c, Vec3::Z, &[(0.0, 0.0), (0.24, 0.0), (0.24, 0.11), (0.0, 0.11)], 10);
        }
    }
    kit::crate_box(&mut g, &mut rng, vec3(X1 + PORCH + 1.3, Y0 + 0.6, 0.0), Vec3::X, 1.7);
    for k in 0..4 {
        let a = k as f32 * 1.7;
        kit::stone(&mut g, &mut rng, Mat::Coal, vec3(X1 + PORCH + 1.3 + a.cos() * 0.3, Y0 + 0.6 + a.sin() * 0.3, 1.68), Vec3::splat(0.48), a);
    }

    // The sign: a gold coin on a bracket off the long wall.
    let (face, n) = kit::sign(&mut g, &mut rng, vec3(X0 + 1.4, Y1 + 0.1, 6.6), Vec3::Y, 2.0, 1.8);
    kit::lathe(&mut g, Mat::Gold, 1.0, face, n, &[(0.0, 0.0), (0.62, 0.0), (0.62, 0.12), (0.5, 0.16), (0.0, 0.16)], 16);
    kit::lathe(&mut g, Mat::Gold, 0.85, face + n * 0.16, n, &[(0.0, 0.0), (0.22, 0.0), (0.0, 0.06)], 8);
    kit::shrub(&mut g, &mut rng, vec3(X0 + 0.8, Y1 + 1.4, 0.0), 1.4);
    kit::shrub(&mut g, &mut rng, vec3(X1 + PORCH + 1.0, Y0 + 2.4, 0.0), 1.0);

    Model { geo: g, emitters: vec![(Emit::Smoke, smoke)], ..Default::default() }
}

/// The portico before the gable: a stepped stone floor, four columns, an entablature and a
/// low stone pediment under its own ochre roof.
fn portico(g: &mut Geo, rng: &mut Rng) {
    let (x0, x1) = (X1, X1 + PORCH);
    let (y0, y1) = (Y0 + 0.2, Y1 - 0.2);
    for (k, inset) in [(0, 0.0f32), (1, 0.45)] {
        let z = k as f32 * 0.3;
        kit::block(g, Mat::Limestone, kit::jitter(rng, 0.04), vec3(x0, y0 + inset - 0.3, z), vec3(x1 + 0.3 - inset, y1 - inset + 0.3, z + 0.3), 0.06);
    }
    let floor = 0.6;
    let cols = 4;
    for k in 0..cols {
        let y = y0 + 0.8 + k as f32 * (y1 - y0 - 1.6) / (cols - 1) as f32;
        let at = vec3(x1 - 0.7, y, floor);
        kit::block(g, Mat::Limestone, 1.0, at + vec3(-0.5, -0.5, 0.0), at + vec3(0.5, 0.5, 0.35), 0.06);
        kit::lathe(g, Mat::Limestone, kit::jitter(rng, 0.03), at + Vec3::Z * 0.35, Vec3::Z, &[(0.36, 0.0), (0.34, 2.4), (0.3, ENTAB - floor - 0.85)], 10);
        kit::block(g, Mat::Limestone, 1.0, at + vec3(-0.5, -0.5, ENTAB - floor - 0.5), at + vec3(0.5, 0.5, ENTAB - floor), 0.06);
    }
    // Entablature round the three open sides.
    kit::block(g, Mat::Limestone, 1.02, vec3(x0, y0 - 0.1, ENTAB), vec3(x1, y0 + 0.8, ENTAB + 0.8), 0.08);
    kit::block(g, Mat::Limestone, 1.02, vec3(x0, y1 - 0.8, ENTAB), vec3(x1, y1 + 0.1, ENTAB + 0.8), 0.08);
    kit::block(g, Mat::Limestone, 1.02, vec3(x1 - 1.3, y0 - 0.1, ENTAB), vec3(x1 + 0.1, y1 + 0.1, ENTAB + 0.8), 0.08);
    kit::block(g, Mat::Limestone, 0.9, vec3(x1 - 1.35, y0 - 0.15, ENTAB + 0.8), vec3(x1 + 0.2, y1 + 0.15, ENTAB + 1.0), 0.05);
    let roof = Gable {
        centre: vec2((x0 + x1) * 0.5 - 0.3, (y0 + y1) * 0.5),
        ridge: Vec3::X,
        half_len: PORCH * 0.5 + 0.3,
        half_span: (y1 - y0) * 0.5 - 0.5,
        eave: ENTAB + 1.0,
        tile: Mat::Ochre,
    };
    roof.build(g, rng);
    // The pediment: a stepped stone triangle with a raking cornice and a gold disc in it.
    let (hs, rise) = (roof.half_span, roof.rise());
    let base = vec3(x1 - 0.1, (y0 + y1) * 0.5, roof.eave);
    let steps = 8;
    for i in 0..steps {
        let z0 = rise * i as f32 / steps as f32;
        let z1 = rise * (i + 1) as f32 / steps as f32;
        let w = hs * (1.0 - (i as f32 + 0.5) / steps as f32);
        kit::block(g, Mat::Limestone, 0.97, base + vec3(-0.6, -w, z0), base + vec3(0.0, w, z1), 0.0);
    }
    kit::lathe(g, Mat::Gold, 1.0, base + vec3(0.0, 0.0, rise * 0.36), Vec3::X, &[(0.0, 0.0), (0.42, 0.0), (0.42, 0.1), (0.0, 0.14)], 12);
}

/// A tall arched window of small leaded panes in `f` at `u0`, `z0`, `w` wide and `h` to its
/// crown: dark glass behind an iron lattice, a stone arch and sill.
fn lattice_window(g: &mut Geo, rng: &mut Rng, f: &Frame, u0: f32, z0: f32, w: f32, h: f32) {
    let r = w * 0.5;
    let spring = z0 + h - r;
    f.boxed(g, Mat::Void, 1.0, (u0, u0 + w), (z0, spring + r), (-0.5, -0.4), 0.0);
    // The lattice: upright and level iron bars, the uprights rising into the arch.
    let bars = 4;
    for k in 1..bars {
        let u = u0 + w * k as f32 / bars as f32;
        let d = (u - u0 - r).abs();
        let top = spring + (r * r - d * d).max(0.0).sqrt() - 0.05;
        f.boxed(g, Mat::Iron, 1.0, (u - 0.05, u + 0.05), (z0, top), (-0.42, -0.34), 0.0);
    }
    let rows = ((spring - z0) / (w / bars as f32)).round().max(1.0) as usize;
    for k in 1..=rows {
        let z = z0 + (spring - z0) * k as f32 / rows as f32;
        f.boxed(g, Mat::Iron, 1.0, (u0, u0 + w), (z - 0.05, z + 0.05), (-0.42, -0.34), 0.0);
    }
    kit::arch_ring(g, rng, f, u0, z0, w, h, Mat::Limestone);
    f.boxed(g, Mat::Limestone, 1.05, (u0 - 0.6, u0 + w + 0.6), (z0 - 0.35, z0), (-0.1, 0.35), kit::BEVEL);
}

/// A coin press at `at` (its foot centre): a heavy oak frame, an iron screw down through its
/// head and a long iron bar through the screw's top, balls on its ends.
fn press(g: &mut Geo, rng: &mut Rng, at: Vec3) {
    let s = 1.0;
    kit::block(g, Mat::Limestone, 0.9, at + vec3(-1.2, -1.0, 0.0), at + vec3(1.2, 1.0, 0.7), kit::BEVEL);
    for y in [-s, s] {
        kit::block(g, Mat::Oak, kit::jitter(rng, 0.05), at + vec3(-0.35, y - 0.3, 0.7), at + vec3(0.35, y + 0.3, 3.6), kit::BEVEL);
    }
    kit::block(g, Mat::Oak, 0.95, at + vec3(-0.45, -s - 0.5, 3.4), at + vec3(0.45, s + 0.5, 4.2), kit::BEVEL);
    kit::block(g, Mat::Iron, 1.0, at + vec3(-0.5, -0.5, 0.7), at + vec3(0.5, 0.5, 1.2), 0.05);
    kit::rod(g, Mat::Iron, Mat::Iron, 1.0, at + Vec3::Z * 1.4, at + Vec3::Z * 5.0, 0.2, 8);
    for k in 0..6 {
        let z = 1.8 + k as f32 * 0.45;
        kit::lathe(g, Mat::Iron, 0.8, at + Vec3::Z * z, Vec3::Z, &[(0.22, 0.0), (0.28, 0.1), (0.22, 0.2)], 8);
    }
    kit::block(g, Mat::Steel, 1.0, at + vec3(-0.35, -0.35, 1.2), at + vec3(0.35, 0.35, 1.5), 0.04);
    let bar = at + Vec3::Z * 4.8;
    let d = vec3(0.35, 1.0, 0.0).normalize();
    kit::rod(g, Mat::Iron, Mat::Iron, 1.0, bar - d * 2.2, bar + d * 2.2, 0.1, 6);
    for e in [-1.0f32, 1.0] {
        kit::lathe(g, Mat::Iron, 1.0, bar + d * e * 2.2 - Vec3::Z * 0.3, Vec3::Z, &[(0.0, 0.0), (0.24, 0.08), (0.3, 0.3), (0.24, 0.52), (0.0, 0.6)], 8);
    }
}

/// A pair of balance scales standing at `at`: a post, a beam and two gold pans on cords.
fn scales(g: &mut Geo, at: Vec3) {
    kit::lathe(g, Mat::Copper, 1.0, at, Vec3::Z, &[(0.0, 0.0), (0.4, 0.0), (0.3, 0.12), (0.0, 0.14)], 10);
    kit::rod(g, Mat::Copper, Mat::Copper, 1.0, at, at + Vec3::Z * 1.5, 0.07, 6);
    let d = Vec3::Y;
    kit::rod(g, Mat::Copper, Mat::Copper, 1.0, at + Vec3::Z * 1.5 - d * 0.75, at + Vec3::Z * 1.5 + d * 0.75, 0.05, 5);
    for e in [-1.0f32, 1.0] {
        let hang = at + Vec3::Z * 1.5 + d * e * 0.7;
        let pan = hang - Vec3::Z * (0.95 + 0.08 * e);
        for k in 0..3 {
            let a = k as f32 / 3.0 * std::f32::consts::TAU;
            kit::rope(g, Mat::Iron, hang, pan + vec3(a.cos(), a.sin(), 0.0) * 0.28, 0.02);
        }
        kit::lathe(g, Mat::Gold, 1.0, pan - Vec3::Z * 0.1, Vec3::Z, &[(0.0, 0.0), (0.2, 0.0), (0.32, 0.1), (0.3, 0.12)], 10);
    }
}
