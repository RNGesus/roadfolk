//! The pigs and donkeys the game keeps in the pig farm's pens and the donkey breeder's paddock
//! (see `herds`), modelled with the kit so they stand in the live models' pens in the same
//! light and ink: plump pink pigs on short legs, grey donkeys with pale bellies and muzzles,
//! dark manes and long ears, and their young a size smaller.
//!
//! Each is baked in the four facings the game picks from (see `figures::facing`) and the four
//! frames of its walk; `herds` moves them in units of the voxel animals they share sizes with
//! ([`HERD_UNIT`] model units each).
use super::kit;
use super::{Geo, Mat, Model};
use macroquad::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// Model units per unit of `herds` (the voxel animals' unit): one voxel unit is 4 baked pixels
/// across at 2.75 per world pixel, one model unit [`super::UNIT`] world pixels along a diagonal.
pub const HERD_UNIT: f32 = (4.0 / 2.75) / (super::UNIT * std::f32::consts::FRAC_1_SQRT_2);

/// Frames of a walk, as the voxel animals: the legs swung forward, passing, back, passing.
pub const WALK_FRAMES: usize = 4;

/// How much smaller than grown a young one is.
const YOUNG: f32 = 0.6;

/// Every animal: pig, piglet, donkey, foal (`donkey as usize * 2 + young as usize`), each in the
/// four facings (0: towards the screen's lower right, 1: lower left, 2: upper left, 3: upper
/// right). The model itself stands with its legs together, which is also the walk's passing
/// frame (1 and 3); its poses are only the two that differ, legs swung forward (frame 0) and
/// back (frame 2). See [`pose_of`].
pub fn models() -> Vec<Model> {
    let mut out = Vec::new();
    for donkey in [false, true] {
        for young in [false, true] {
            for facing in 0..4 {
                let pose = |frame: usize| placed(animal(donkey, young, frame), facing);
                out.push(Model {
                    geo: pose(1),
                    poses: vec![pose(0), pose(2)],
                    ..Default::default()
                });
            }
        }
    }
    out
}

/// Which baked pose shows frame `frame` of the walk: `Some` index into the model's poses, or
/// `None` for the model itself (standing, the same as passing).
pub fn pose_of(frame: usize) -> Option<usize> {
    match frame % WALK_FRAMES {
        0 => Some(0),
        2 => Some(1),
        _ => None,
    }
}

fn animal(donkey: bool, young: bool, frame: usize) -> Geo {
    let mut g = Geo::default();
    let stride = [1.0, 0.0, -1.0, 0.0][frame % 4];
    if donkey {
        build_donkey(&mut g, stride)
    } else {
        build_pig(&mut g, stride)
    }
    if young {
        for v in &mut g.vertices {
            v.position *= YOUNG;
        }
    }
    g
}

/// Turns an animal built facing +x to `facing`, and scales it from herd units to model units.
fn placed(mut g: Geo, facing: usize) -> Geo {
    // Screen lower right is model +y, lower left +x, upper left -y, upper right -x.
    let angle = [FRAC_PI_2, 0.0, -FRAC_PI_2, PI][facing];
    let q = Quat::from_rotation_z(angle);
    for v in &mut g.vertices {
        v.position = q * v.position * HERD_UNIT;
        v.normal = (q * v.normal.truncate()).extend(v.normal.w);
    }
    g
}

/// An ellipsoid of `mat` round `c` with radii `r`.
fn blob(g: &mut Geo, mat: Mat, shade: f32, c: Vec3, r: Vec3) {
    let start = g.vertices.len();
    let profile: Vec<(f32, f32)> = (0..=8)
        .map(|i| {
            let a = -FRAC_PI_2 + PI * i as f32 / 8.0;
            (a.cos(), 1.0 + a.sin())
        })
        .collect();
    kit::lathe(g, mat, shade, c - Vec3::Z, Vec3::Z, &profile, 12);
    for v in &mut g.vertices[start..] {
        v.position = c + (v.position - c) * r;
        v.normal = (v.normal.truncate() / r)
            .normalize_or_zero()
            .extend(v.normal.w);
    }
}

fn limb(g: &mut Geo, mat: Mat, a: Vec3, b: Vec3, r: f32) {
    kit::rod(g, mat, mat, 1.0, a, b, r, 6);
}

/// A pink pig facing +x, centred on the origin, its legs swung by `stride` (-1..1).
fn build_pig(g: &mut Geo, stride: f32) {
    let st = stride * 0.45;
    for (hx, y, swing) in [
        (-1.2, -0.55, st),
        (-1.2, 0.55, -st),
        (1.2, -0.55, -st),
        (1.2, 0.55, st),
    ] {
        let foot = vec3(hx + swing, y, 0.22);
        limb(g, Mat::Pig, vec3(hx, y, 1.1), foot, 0.32);
        blob(
            g,
            Mat::DarkWood,
            1.0,
            foot + vec3(0.05, 0.0, -0.04),
            vec3(0.3, 0.27, 0.18),
        );
    }
    blob(
        g,
        Mat::Pig,
        1.0,
        vec3(-0.2, 0.0, 1.55),
        vec3(2.0, 1.12, 1.0),
    );
    blob(
        g,
        Mat::Pig,
        0.85,
        vec3(-0.2, 0.0, 1.15),
        vec3(1.7, 0.9, 0.55),
    );
    blob(
        g,
        Mat::Pig,
        1.02,
        vec3(1.85, 0.0, 1.7),
        vec3(0.78, 0.78, 0.72),
    );
    // The snout, its flat pink disc to the front.
    kit::lathe(
        g,
        Mat::Pig,
        0.95,
        vec3(2.35, 0.0, 1.55),
        Vec3::X,
        &[(0.36, 0.0), (0.34, 0.45), (0.0, 0.47)],
        10,
    );
    for s in [-1.0f32, 1.0] {
        // Floppy ears tipped forward, small dark eyes.
        let base = vec3(1.6, s * 0.48, 2.25);
        kit::lathe(
            g,
            Mat::Pig,
            0.9,
            base,
            vec3(0.7, s * 0.3, 0.5),
            &[(0.0, 0.0), (0.26, 0.1), (0.2, 0.42), (0.0, 0.5)],
            6,
        );
        blob(
            g,
            Mat::Void,
            1.0,
            vec3(2.35, s * 0.34, 1.95),
            vec3(0.08, 0.08, 0.1),
        );
    }
    // A curl of a tail.
    let tail = [
        vec3(-2.15, 0.0, 1.8),
        vec3(-2.45, 0.1, 2.0),
        vec3(-2.45, -0.05, 2.25),
        vec3(-2.3, 0.0, 2.15),
    ];
    for w in tail.windows(2) {
        limb(g, Mat::Pig, w[0], w[1], 0.1);
    }
}

/// A grey donkey facing +x, centred on the origin, its legs swung by `stride` (-1..1).
fn build_donkey(g: &mut Geo, stride: f32) {
    let st = stride * 0.8;
    // Everything above the legs sits this much lower than on the voxel donkey: sturdier legs.
    let low = Vec3::Z * 0.45;
    for (hx, y, swing) in [
        (-1.3, -0.5, st),
        (-1.3, 0.5, -st),
        (1.2, -0.5, -st),
        (1.2, 0.5, st),
    ] {
        let foot = vec3(hx + swing, y, 0.35);
        limb(
            g,
            Mat::Donkey,
            vec3(hx, y, 2.5),
            vec3(hx + swing * 0.5, y, 1.3),
            0.42,
        );
        limb(g, Mat::Donkey, vec3(hx + swing * 0.5, y, 1.3), foot, 0.35);
        blob(
            g,
            Mat::DarkWood,
            1.0,
            foot + vec3(0.08, 0.0, -0.05),
            vec3(0.4, 0.34, 0.3),
        );
    }
    blob(
        g,
        Mat::Donkey,
        1.0,
        vec3(-0.1, 0.0, 3.3) - low,
        vec3(2.4, 1.18, 1.08),
    );
    blob(
        g,
        Mat::DonkeyPale,
        1.0,
        vec3(-0.1, 0.0, 2.75) - low,
        vec3(1.9, 0.92, 0.55),
    );
    // The neck with its dark mane, the head, a pale muzzle.
    limb(
        g,
        Mat::Donkey,
        vec3(1.6, 0.0, 3.7) - low,
        vec3(2.3, 0.0, 4.9) - low,
        0.62,
    );
    let mane = [
        vec3(1.35, 0.0, 4.3) - low,
        vec3(1.75, 0.0, 5.0) - low,
        vec3(2.1, 0.0, 5.5) - low,
    ];
    for w in mane.windows(2) {
        limb(g, Mat::DarkWood, w[0], w[1], 0.26);
    }
    blob(
        g,
        Mat::Donkey,
        1.02,
        vec3(2.75, 0.0, 4.85) - low,
        vec3(0.92, 0.58, 0.6),
    );
    blob(
        g,
        Mat::DonkeyPale,
        1.0,
        vec3(3.45, 0.0, 4.62) - low,
        vec3(0.45, 0.48, 0.44),
    );
    blob(
        g,
        Mat::Void,
        1.0,
        vec3(3.82, 0.0, 4.68) - low,
        vec3(0.08, 0.3, 0.1),
    );
    for s in [-1.0f32, 1.0] {
        // Long ears, dark tipped, and the eyes.
        let (a, b) = (
            vec3(2.3, s * 0.32, 5.3) - low,
            vec3(1.95, s * 0.75, 6.7) - low,
        );
        limb(g, Mat::Donkey, a, b, 0.22);
        blob(g, Mat::DarkWood, 1.0, b, vec3(0.18, 0.18, 0.28));
        blob(
            g,
            Mat::Void,
            1.0,
            vec3(3.05, s * 0.5, 5.05) - low,
            vec3(0.1, 0.08, 0.11),
        );
    }
    // The tail with its dark tuft.
    limb(
        g,
        Mat::Donkey,
        vec3(-2.45, 0.0, 3.6) - low,
        vec3(-2.8, 0.0, 2.2) - low,
        0.14,
    );
    blob(
        g,
        Mat::DarkWood,
        1.0,
        vec3(-2.85, 0.0, 2.0) - low,
        vec3(0.2, 0.2, 0.35),
    );
}
