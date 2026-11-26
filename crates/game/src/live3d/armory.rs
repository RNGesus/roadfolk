//! The armory: a stone workshop with a half-timbered upper storey under a tiled roof, its gable
//! to the front-left with a wide open bay, and a shield hung out on a bracket, as in the
//! painting it replaces.
//!
//! What it shows follows what it does (forges swords and shields from iron and coal): helmets
//! on a shelf in the bay, a suit of armour on a stand and a rack of spears out front, coal in
//! a crate and the forge's smoke over the roof.
use super::kit::{self, Frame, Gable, Hole, WALL};
use super::{Geo, Mat, Model, Rng};
use macroquad::prelude::*;
use vox::shape::Emit;

// The house, in model units around the node: the ridge runs along x, the gable faces +x.
const X0: f32 = -7.2;
const X1: f32 = 2.6;
const Y0: f32 = -6.8;
const Y1: f32 = 1.6;
const EAVE: f32 = 7.4;
const STONE: f32 = 3.6;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0xA2A7);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let front = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let side = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);

    let (bay_u, bay_z, bay_w, bay_h) = (1.6, 0.6, 4.6, 4.4);
    let bay = kit::arched_hole(bay_u, bay_z, bay_w, bay_h);
    let window = Hole { u: (2.4, 4.4), z: (4.4, 6.2) };
    for (f, len, holes) in [(&front, wide, vec![bay]), (&side, deep, vec![window]), (&back, wide, vec![]), (&rear, deep, vec![])] {
        kit::masonry(&mut g, &mut rng, f, len, (0.0, STONE), &holes, Mat::Limestone);
        kit::quoins(&mut g, &mut rng, f, len, (0.0, STONE), Mat::Limestone);
        kit::plaster(&mut g, &mut rng, f, len, (STONE, EAVE - 0.5), &holes);
        kit::half_timber(&mut g, &mut rng, f, len, (STONE, EAVE - 0.5), &holes);
        f.boxed(&mut g, Mat::Oak, kit::jitter(&mut rng, 0.04), (-0.05, len + 0.05), (EAVE - 0.55, EAVE), (-WALL, 0.14), kit::BEVEL);
    }
    kit::window(&mut g, &mut rng, &side, window.u.0, window.z.0, window.u.1 - window.u.0, window.z.1 - window.z.0);
    kit::arched_opening(&mut g, &mut rng, &front, bay_u, bay_z, bay_w, bay_h, 2.6, Mat::Limestone);
    kit::steps(&mut g, &mut rng, &front, bay_u - 0.6, bay_u + bay_w + 0.6, 2, bay_z * 0.5, 0.75);

    // Helmets on a shelf across the back of the bay, a shield hung over them.
    let shelf_z = bay_z + 1.7;
    front.boxed(&mut g, Mat::Oak, 0.9, (bay_u + 0.1, bay_u + bay_w - 0.1), (shelf_z - 0.25, shelf_z), (-2.5, -1.7), 0.04);
    for k in 0..3 {
        let p = front.at(bay_u + 0.9 + k as f32 * 1.4, shelf_z, -2.1);
        helmet(&mut g, p, 0.55);
    }
    let shield_at = front.at(bay_u + bay_w * 0.5, shelf_z + 1.6, -2.45);
    shield(&mut g, shield_at, Vec3::X, 0.85);

    let roof = Gable {
        centre: vec2((X0 + X1) * 0.5, (Y0 + Y1) * 0.5),
        ridge: Vec3::X,
        half_len: deep * 0.5,
        half_span: wide * 0.5,
        eave: EAVE,
        tile: Mat::Tile,
    };
    roof.build(&mut g, &mut rng);
    roof.gable_end(&mut g, &mut rng, 1.0);
    roof.gable_end(&mut g, &mut rng, -1.0);
    let ridge = roof.ridge_z();
    let smoke = kit::chimney(&mut g, &mut rng, vec2(X0 + 2.4, Y0 + 2.4), ridge - 2.8, ridge + 1.6, 2.2, Mat::Limestone);

    // The sign: a red shield on a bracket off the gable corner.
    let (face, n) = kit::sign(&mut g, &mut rng, vec3(X1 + 0.1, Y1 - 0.5, 7.0), Vec3::X, 2.2, 1.8);
    shield(&mut g, face + n * 0.05, n, 0.6);

    // A suit of armour on its stand, a rack of spears, a crate of coal.
    armour_stand(&mut g, &mut rng, vec3(X1 + 2.4, Y0 + 0.6, 0.0));
    spear_rack(&mut g, &mut rng, vec3(X1 + 1.6, Y1 + 1.8, 0.0));
    kit::crate_box(&mut g, &mut rng, vec3(X1 + 4.2, Y1 - 1.4, 0.0), Vec3::X, 1.8);
    for k in 0..4 {
        let a = k as f32 * 1.7;
        let p = vec3(X1 + 4.2 + a.cos() * 0.35, Y1 - 1.4 + a.sin() * 0.35, 1.78);
        kit::stone(&mut g, &mut rng, Mat::Coal, p, Vec3::splat(0.5), a);
    }
    kit::barrel(&mut g, &mut rng, vec3(X1 + 4.4, Y1 + 1.2, 0.0), 0.95, 2.1, Mat::Water);
    kit::shrub(&mut g, &mut rng, vec3(X0 + 0.8, Y1 + 1.3, 0.0), 1.4);

    Model { geo: g, emitters: vec![(Emit::Smoke, smoke)], ..Default::default() }
}

/// A round iron helmet sitting on `at` (bottom centre), `r` in radius, with a nose guard.
fn helmet(g: &mut Geo, at: Vec3, r: f32) {
    let dome: Vec<(f32, f32)> = (0..=6).map(|i| {
        let a = i as f32 / 6.0 * std::f32::consts::FRAC_PI_2;
        (r * a.cos(), r * 0.15 + r * 1.05 * a.sin())
    }).collect();
    kit::lathe(g, Mat::Steel, 1.0, at, Vec3::Z, &dome, 14);
    kit::lathe(g, Mat::Iron, 1.0, at, Vec3::Z, &[(r * 1.08, 0.0), (r * 1.08, r * 0.22), (r * 0.98, r * 0.22)], 14);
    kit::block(g, Mat::Iron, 1.0, at + vec3(r * 0.9, -0.06, -r * 0.4), at + vec3(r * 1.06, 0.06, r * 0.4), 0.0);
}

/// A kite shield facing `n` with its middle at `at`, `s` across its upper half: red, with an
/// iron rim and a gold boss.
fn shield(g: &mut Geo, at: Vec3, n: Vec3, s: f32) {
    let n = n.normalize();
    let side = Vec3::Z.cross(n).normalize();
    // The face as a stack of thin slabs, wide at the top and narrowing to a point.
    let rows = 6;
    for i in 0..rows {
        let t = i as f32 / rows as f32;
        let w = s * if t < 0.45 { 1.0 } else { 1.0 - (t - 0.45) / 0.55 * 0.85 };
        let z0 = s * 0.9 - t * s * 2.2;
        let h = s * 2.2 / rows as f32;
        let o = at - side * w + Vec3::Z * (z0 - h);
        kit::cuboid(g, Mat::Iron, 1.0, o - side * 0.1 - n * 0.02, side * (2.0 * w + 0.2), n * 0.12, Vec3::Z * (h + 0.02), 0.0);
        kit::cuboid(g, Mat::Red, 1.0, o, side * (2.0 * w), n * 0.16, Vec3::Z * h, 0.0);
    }
    kit::cuboid(g, Mat::Ochre, 1.0, at - side * 0.06 + Vec3::Z * (-s * 1.2), side * 0.12, n * 0.2, Vec3::Z * s * 2.0, 0.0);
    kit::cuboid(g, Mat::Ochre, 1.0, at - side * s * 0.9 + Vec3::Z * (s * 0.2), side * s * 1.8, n * 0.2, Vec3::Z * 0.12, 0.0);
    kit::lathe(g, Mat::Gold, 1.0, at + Vec3::Z * (s * 0.25) + n * 0.16, n, &[(s * 0.28, 0.0), (s * 0.2, 0.12), (0.0, 0.2)], 10);
}

/// A suit of armour on a wooden cross-stand at `at`: a mail coat, a breastplate, a helmet.
fn armour_stand(g: &mut Geo, rng: &mut Rng, at: Vec3) {
    kit::block(g, Mat::Oak, kit::jitter(rng, 0.05), at + vec3(-0.9, -0.2, 0.0), at + vec3(0.9, 0.2, 0.3), 0.06);
    kit::block(g, Mat::Oak, kit::jitter(rng, 0.05), at + vec3(-0.2, -0.9, 0.0), at + vec3(0.2, 0.9, 0.3), 0.06);
    kit::block(g, Mat::Oak, 0.95, at + vec3(-0.14, -0.14, 0.3), at + vec3(0.14, 0.14, 3.0), 0.0);
    // The mail coat hangs from the shoulders, flaring a little at the hem.
    kit::lathe(g, Mat::Steel, 0.78, at + Vec3::Z * 1.3, Vec3::Z, &[(0.0, 0.0), (0.78, 0.0), (0.66, 0.6), (0.62, 1.4), (0.78, 2.1), (0.4, 2.3), (0.0, 2.3)], 12);
    kit::lathe(g, Mat::Steel, 1.0, at + Vec3::Z * 2.3, Vec3::Z, &[(0.0, 0.0), (0.7, 0.0), (0.74, 0.6), (0.6, 1.1), (0.0, 1.15)], 12);
    for s in [-1.0f32, 1.0] {
        kit::lathe(g, Mat::Steel, 1.0, at + vec3(0.0, s * 0.85, 3.05), Vec3::Z, &[(0.0, 0.0), (0.34, 0.0), (0.3, 0.3), (0.0, 0.42)], 8);
    }
    helmet(g, at + Vec3::Z * 3.5, 0.5);
}

/// A rack of spears at `at`: two trestle posts and a rail, the spears leaning against it with
/// their iron heads up.
fn spear_rack(g: &mut Geo, rng: &mut Rng, at: Vec3) {
    let len = 3.6;
    for x in [-len * 0.5, len * 0.5] {
        kit::post(g, rng, at + vec3(x, 0.0, 0.0), 2.6, 0.4);
    }
    kit::block(g, Mat::Oak, 0.95, at + vec3(-len * 0.5 - 0.2, -0.2, 2.3), at + vec3(len * 0.5 + 0.2, 0.2, 2.6), kit::BEVEL);
    for k in 0..5 {
        let x = -len * 0.5 + 0.45 + k as f32 * (len - 0.9) / 4.0;
        let foot = at + vec3(x + 0.15, -0.9, 0.0);
        let head = at + vec3(x - 0.05, 0.35, 4.2 + 0.2 * (k % 2) as f32);
        kit::rod(g, Mat::Oak, Mat::Oak, kit::jitter(rng, 0.06), foot, head, 0.08, 5);
        let d = (head - foot).normalize();
        kit::lathe(g, Mat::Steel, 1.0, head, d, &[(0.16, 0.0), (0.2, 0.15), (0.0, 0.7)], 6);
    }
}
