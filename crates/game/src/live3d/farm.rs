//! The farm: a half-timbered farmhouse on a stone footing under a mossy roof, its gable to the
//! front-right with the door, beside a stand of ripe wheat, as in the painting it replaces.
//!
//! What it shows follows what it does (sows and reaps grain): standing wheat by the house,
//! sheaves stooked to dry at the front, sacks of threshed grain by the door and a water barrel.
use super::kit::{self, Frame, Gable, Hole, DOOR_H, DOOR_W, WALL};
use super::{Geo, Mat, Model, Rng};
use macroquad::prelude::*;
use std::f32::consts::TAU;

// The house, in model units around the node: the ridge runs along y, the gable faces +y.
const X0: f32 = -9.6;
const X1: f32 = 1.4;
const Y0: f32 = -0.6;
const Y1: f32 = 9.2;
const EAVE: f32 = 7.6;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0xFA2B);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let long = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let gable = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);

    let windows = [Hole { u: (1.6, 3.6), z: (3.0, 5.0) }, Hole { u: (6.4, 8.4), z: (3.0, 5.0) }];
    let (door_u, door_z) = (2.4, 0.9);
    let door = Hole { u: (door_u - 0.32, door_u + DOOR_W + 0.32), z: (0.0, door_z + DOOR_H + 0.42) };
    let gable_window = Hole { u: (6.6, 8.4), z: (3.2, 4.9) };
    let footing = 2.0;
    for (f, len, holes) in [(&long, wide, windows.to_vec()), (&gable, deep, vec![door, gable_window]), (&back, wide, vec![]), (&rear, deep, vec![])] {
        kit::masonry(&mut g, &mut rng, f, len, (0.0, footing), &holes, Mat::Limestone);
        kit::plaster(&mut g, &mut rng, f, len, (footing, EAVE - 0.5), &holes);
        kit::half_timber(&mut g, &mut rng, f, len, (footing, EAVE - 0.5), &holes);
        f.boxed(&mut g, Mat::Oak, kit::jitter(&mut rng, 0.04), (-0.05, len + 0.05), (EAVE - 0.55, EAVE), (-WALL, 0.14), kit::BEVEL);
    }
    for w in windows {
        kit::window(&mut g, &mut rng, &long, w.u.0, w.z.0, w.u.1 - w.u.0, w.z.1 - w.z.0);
    }
    kit::casement(&mut g, &gable, gable_window.u.0, gable_window.z.0, gable_window.u.1 - gable_window.u.0, gable_window.z.1 - gable_window.z.0);
    kit::door(&mut g, &mut rng, &gable, door_u, door_z, DOOR_W, DOOR_H);
    kit::steps(&mut g, &mut rng, &gable, door_u - 0.6, door_u + DOOR_W + 0.6, 2, door_z * 0.5, 0.8);

    let roof = Gable {
        centre: vec2((X0 + X1) * 0.5, (Y0 + Y1) * 0.5),
        ridge: Vec3::Y,
        half_len: wide * 0.5,
        half_span: deep * 0.5,
        eave: EAVE,
        tile: Mat::Moss,
    };
    roof.build(&mut g, &mut rng);
    roof.gable_end(&mut g, &mut rng, 1.0);
    roof.gable_end(&mut g, &mut rng, -1.0);
    let ridge = roof.ridge_z();
    kit::chimney(&mut g, &mut rng, vec2((X0 + X1) * 0.5 - 1.4, Y0 + 2.2), ridge - 2.5, ridge + 1.5, 2.1, Mat::Limestone);

    // Standing wheat in its plot beside the house, a low wattle edge round it.
    wheat(&mut g, &mut rng, vec2(-9.6, -9.6), vec2(6.2, -1.8));

    // Sheaves stooked at the front, grain sacks and a water barrel by the door.
    for (x, y) in [(8.0, -0.4), (8.6, 2.4), (6.6, 1.0)] {
        stook(&mut g, &mut rng, vec3(x, y, 0.0));
    }
    kit::sack(&mut g, &mut rng, vec3(X1 + 1.3, Y1 + 0.8, 0.0), 0.95, 1.9);
    kit::sack(&mut g, &mut rng, vec3(X1 + 1.6, Y1 - 1.0, 0.0), 0.9, 1.8);
    kit::barrel(&mut g, &mut rng, vec3(-5.6, Y1 + 0.9, 0.0), 1.0, 2.4, Mat::Water);
    kit::shrub(&mut g, &mut rng, vec3(X0 + 0.6, Y1 + 0.6, 0.0), 1.1);

    Model { geo: g, emitters: vec![], spin: None, lamp: None, ..Default::default() }
}

/// A plot of ripe wheat from `lo` to `hi`: clumps of stalks with heavy ears nodding outwards,
/// taller in the middle, the edges a little ragged.
fn wheat(g: &mut Geo, rng: &mut Rng, lo: Vec2, hi: Vec2) {
    let step = 0.95;
    let (nx, ny) = (((hi.x - lo.x) / step) as usize, ((hi.y - lo.y) / step) as usize);
    for i in 0..nx {
        for j in 0..ny {
            let c = lo + vec2((i as f32 + 0.5) * step, (j as f32 + 0.5) * step) + vec2(rng.range(-0.25, 0.25), rng.range(-0.25, 0.25));
            let edge = ((c.x - lo.x).min(hi.x - c.x).min(c.y - lo.y).min(hi.y - c.y) / 2.0).clamp(0.0, 1.0);
            let h = 3.6 + 0.9 * edge + rng.range(-0.3, 0.3);
            clump(g, rng, c.extend(0.1), h);
        }
    }
}

/// One clump of wheat: three stalks from `at`, `h` tall, each with an ear.
fn clump(g: &mut Geo, rng: &mut Rng, at: Vec3, h: f32) {
    g.one_part(|g| {
        let a0 = rng.range(0.0, TAU);
        for k in 0..3 {
            let a = a0 + k as f32 * TAU / 3.0;
            let lean = vec3(a.cos(), a.sin(), 0.0) * rng.range(0.15, 0.35);
            let top = at + lean * h * 0.5 + Vec3::Z * h * rng.range(0.9, 1.0);
            kit::rod(g, Mat::Hay, Mat::Hay, 0.78, at, top - Vec3::Z * 0.2, 0.08, 4);
            // The ear: a plump spindle nodding over.
            let dir = (lean * 2.2 + Vec3::Z).normalize();
            let shade = kit::jitter(rng, 0.07);
            kit::lathe(g, Mat::Hay, shade, top - Vec3::Z * 0.25, dir, &[(0.12, 0.0), (0.3, 0.35), (0.3, 0.9), (0.12, 1.35), (0.0, 1.55)], 6);
        }
    });
}

/// A stook: sheaves of wheat stood together to dry, bound round the waist, ears up.
fn stook(g: &mut Geo, rng: &mut Rng, at: Vec3) {
    for k in 0..4 {
        let a = k as f32 * TAU / 4.0 + rng.range(-0.2, 0.2);
        let out = vec3(a.cos(), a.sin(), 0.0);
        let foot = at + out * 0.55 + Vec3::Z * 0.15;
        let axis = (Vec3::Z - out * 0.2).normalize();
        let shade = kit::jitter(rng, 0.06);
        kit::lathe(g, Mat::Hay, shade * 0.9, foot, axis, &[(0.0, 0.0), (0.62, 0.0), (0.5, 1.2), (0.36, 1.6), (0.48, 2.0), (0.7, 2.7), (0.45, 3.2), (0.0, 3.35)], 8);
        kit::lathe(g, Mat::Bark, 1.0, foot, axis, &[(0.4, 1.5), (0.4, 1.68)], 8);
    }
}
