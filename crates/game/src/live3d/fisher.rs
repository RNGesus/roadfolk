//! The fisher's hut: a half-timbered cottage under a mossy roof, its gable to the front-left
//! opening onto a plank landing stage on posts, as in the painting it replaces. The painting
//! stands it over water; the building's node is on land, so here the landing stands on the
//! bank, and the boat is hauled up on log rollers beside it.
//!
//! What it shows follows what it does (catches fish): fish drying on a rack at the end of the
//! landing, a net hung out on the wall, the boat with its oars, and barrels for the catch.
use super::kit::{self, DOOR_H, DOOR_W, Frame, Gable, Hole, WALL};
use super::{Geo, Mat, Model, Rng};
use macroquad::prelude::*;
use std::f32::consts::PI;

// The cottage, in model units around the node: the ridge runs along x, the gable faces +x.
const X0: f32 = -6.2;
const X1: f32 = 0.8;
const Y0: f32 = -6.0;
const Y1: f32 = 1.6;
const EAVE: f32 = 7.0;
/// The landing's deck height and its front edge.
const DECK: f32 = 0.9;
const DX: f32 = 5.8;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0xF15A);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let front = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let side = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);

    let (door_u, door_z) = (4.2, DECK);
    let door = Hole {
        u: (door_u - 0.32, door_u + DOOR_W + 0.32),
        z: (0.0, door_z + DOOR_H + 0.42),
    };
    let window = Hole {
        u: (1.0, 2.9),
        z: (3.0, 4.8),
    };
    let side_window = Hole {
        u: (3.6, 5.2),
        z: (3.2, 4.7),
    };
    let footing = 1.6;
    // The back two walls, which the map never shows: the walk goes round.
    let back_holes = kit::back_wall(wide, (3.0, 4.8), None);
    let rear_holes = kit::back_wall(deep, (3.0, 4.8), Some(0.3));
    for (f, len, holes) in [
        (&front, wide, vec![window, door]),
        (&side, deep, vec![side_window]),
        (&back, wide, back_holes.clone()),
        (&rear, deep, rear_holes.clone()),
    ] {
        kit::masonry(
            &mut g,
            &mut rng,
            f,
            len,
            (0.0, footing),
            &holes,
            Mat::Limestone,
        );
        kit::plaster(&mut g, &mut rng, f, len, (footing, EAVE - 0.5), &holes);
        kit::half_timber(&mut g, &mut rng, f, len, (footing, EAVE - 0.5), &holes);
        f.boxed(
            &mut g,
            Mat::Oak,
            kit::jitter(&mut rng, 0.04),
            (-0.05, len + 0.05),
            (EAVE - 0.55, EAVE),
            (-WALL, 0.14),
            kit::BEVEL,
        );
    }
    kit::dress(&mut g, &mut rng, &back, &back_holes, false);
    kit::dress(&mut g, &mut rng, &rear, &rear_holes, false);
    kit::casement(
        &mut g,
        &front,
        window.u.0,
        window.z.0,
        window.u.1 - window.u.0,
        window.z.1 - window.z.0,
    );
    kit::casement(
        &mut g,
        &side,
        side_window.u.0,
        side_window.z.0,
        side_window.u.1 - side_window.u.0,
        side_window.z.1 - side_window.z.0,
    );
    kit::door(&mut g, &mut rng, &front, door_u, door_z, DOOR_W, DOOR_H);

    let roof = Gable {
        centre: vec2((X0 + X1) * 0.5, (Y0 + Y1) * 0.5),
        ridge: Vec3::X,
        half_len: deep * 0.5,
        half_span: wide * 0.5,
        eave: EAVE,
        tile: Mat::Moss,
    };
    roof.build(&mut g, &mut rng);
    roof.gable_end(&mut g, &mut rng, 1.0);
    roof.gable_end(&mut g, &mut rng, -1.0);

    // The landing: planks across joists on stout posts, running out from the gable, with a
    // step down at its side.
    let (dy0, dy1) = (Y0 - 0.2, Y1 + 0.4);
    for (x, y) in [
        (X1 + 0.4, dy0 + 0.4),
        (DX - 0.4, dy0 + 0.4),
        (DX - 0.4, dy1 - 0.4),
        (X1 + 0.4, dy1 - 0.4),
        (DX - 0.4, (dy0 + dy1) * 0.5),
    ] {
        kit::rod(
            &mut g,
            Mat::Oak,
            Mat::Endgrain,
            kit::jitter(&mut rng, 0.05),
            vec3(x, y, 0.0),
            vec3(x, y, DECK + 0.7),
            0.38,
            8,
        );
    }
    let boards = ((DX - X1) / 0.95).round() as usize;
    let bw = (DX - X1) / boards as f32;
    for i in 0..boards {
        let x = X1 + i as f32 * bw;
        let shade = kit::jitter(&mut rng, 0.09);
        kit::block(
            &mut g,
            Mat::Plank,
            shade,
            vec3(x + 0.04, dy0, DECK - 0.3),
            vec3(x + bw - 0.04, dy1, DECK),
            0.06,
        );
    }
    kit::block(
        &mut g,
        Mat::Oak,
        0.9,
        vec3(X1, dy0 - 0.1, DECK - 0.7),
        vec3(DX, dy0 + 0.3, DECK - 0.3),
        0.05,
    );
    kit::block(
        &mut g,
        Mat::Oak,
        0.9,
        vec3(X1, dy1 - 0.3, DECK - 0.7),
        vec3(DX, dy1 + 0.1, DECK - 0.3),
        0.05,
    );

    // Barrels for the catch on the landing, and the drying rack at its end with the fish.
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(X1 + 1.6, Y0 + 1.3, DECK),
        0.85,
        1.9,
        Mat::Plank,
    );
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(X1 + 2.7, dy1 - 1.0, DECK),
        0.8,
        1.7,
        Mat::Water,
    );
    let rack = vec3(DX - 0.5, dy0 + 0.6, DECK);
    kit::block(
        &mut g,
        Mat::Oak,
        1.0,
        rack - vec3(0.25, 0.25, 0.0),
        rack + vec3(0.25, 0.25, 4.6),
        kit::BEVEL,
    );
    let arm = rack + vec3(0.0, 0.0, 4.2);
    kit::block(
        &mut g,
        Mat::Oak,
        0.95,
        arm - vec3(0.25, 0.0, 0.0),
        arm + vec3(0.25, 2.6, 0.45),
        kit::BEVEL,
    );
    kit::strut(
        &mut g,
        Mat::Oak,
        rack + vec3(0.0, 0.2, 3.0),
        arm + vec3(0.0, 1.1, 0.0),
        Vec3::X,
        0.3,
    );
    for k in 0..3 {
        let p = arm + vec3(0.0, 0.8 + k as f32 * 0.72, 0.0);
        kit::rope(&mut g, Mat::Sack, p, p - Vec3::Z * 0.45, 0.04);
        fish(&mut g, p - Vec3::Z * 0.4, 1.3 + 0.1 * (k % 2) as f32);
    }

    // The net hung out to dry on the long wall.
    net(&mut g, &side, (0.4, 3.2), 5.6, 2.8);

    // The boat hauled up on the bank beside the landing, its keel on two log rollers laid
    // across its path (low, so it reads as drawn up out of the water, not set on a stand), its
    // oars across it.
    let boat_at = vec3(-1.6, 4.4, 0.0);
    for x in [-2.0, 2.1] {
        let t = boat_at + Vec3::X * x;
        kit::log(
            &mut g,
            &mut rng,
            t + vec3(0.0, -1.25, 0.26),
            t + vec3(0.1, 1.25, 0.26),
            0.26,
        );
    }
    boat(&mut g, &mut rng, boat_at + Vec3::Z * 0.58, 8.2, 2.5);

    kit::shrub(&mut g, &mut rng, vec3(X0 + 0.6, Y1 + 1.2, 0.0), 1.5);

    Model {
        geo: g,
        emitters: vec![],
        spin: None,
        lamp: None,
        ..Default::default()
    }
}

/// A fish hanging head down from `at`, `len` long, its flat side to the camera.
fn fish(g: &mut Geo, at: Vec3, len: f32) {
    let profile = [
        (0.0, 0.0),
        (0.22, 0.15),
        (0.32, len * 0.4),
        (0.18, len * 0.78),
        (0.05, len * 0.86),
    ];
    let first = g.vertices.len();
    kit::lathe(g, Mat::Fish, 1.0, at - Vec3::Z * len, Vec3::Z, &profile, 10);
    // Flatten across the body (the fish's sides face ±x, towards the camera's left).
    for v in &mut g.vertices[first..] {
        v.position.y = at.y + (v.position.y - at.y) * 0.45;
    }
    // The tail fin at the top, where it hangs from.
    g.next_part();
    let top = at - Vec3::Z * (len * 0.14);
    let pts = [
        top,
        top + vec3(0.0, -0.32, 0.22),
        top + vec3(0.0, 0.32, 0.22),
    ];
    for n in [Vec3::X, -Vec3::X] {
        g.face(Mat::Fish, 0.85, n, &pts, &[vec2(0.0, 0.0); 3]);
    }
}

/// A fishing net hanging from pegs on wall `f` along `u`, its top at `z`, sagging `drop` deep:
/// a coarse mesh of cords, its bottom gathered into a curve.
fn net(g: &mut Geo, f: &Frame, u: (f32, f32), z: f32, drop: f32) {
    let (cols, rows) = (6, 5);
    let at = |i: usize, j: usize| {
        let s = i as f32 / cols as f32;
        let t = j as f32 / rows as f32;
        // The bottom hangs in a curve; the middle bellies out from the wall.
        let depth = drop * t * (0.75 + 0.25 * (s * PI).sin());
        f.at(
            u.0 + (u.1 - u.0) * (s + (0.5 - s) * t * 0.3),
            z - depth,
            0.2 + 0.35 * (s * PI).sin() * t,
        )
    };
    for j in 0..=rows {
        for i in 0..cols {
            kit::rope(g, Mat::Wicker, at(i, j), at(i + 1, j), 0.05);
        }
    }
    for i in 0..=cols {
        for j in 0..rows {
            kit::rope(g, Mat::Wicker, at(i, j), at(i, j + 1), 0.05);
        }
    }
    // The cork line along the top, on its pegs.
    f.boxed(
        g,
        Mat::Oak,
        0.9,
        (u.0 - 0.2, u.1 + 0.2),
        (z - 0.05, z + 0.3),
        (0.0, 0.25),
        0.05,
    );
}

/// A rowing boat at `at` (the middle of its keel), `len` long along x and `beam` wide: plank
/// strakes, a darker inside, a gunwale, two thwarts and a pair of oars laid in it.
fn boat(g: &mut Geo, rng: &mut Rng, at: Vec3, len: f32, beam: f32) {
    let stations = 12;
    let strakes = 3;
    let depth = 1.3;
    // Half width at x along the hull (pointed at both ends, the bow a little sharper).
    let width = |t: f32| beam * 0.5 * (t * PI).sin().max(0.0).powf(0.6);
    let sheer = |t: f32| depth + 0.45 * (2.0 * t - 1.0).powi(2);
    let point = |t: f32, k: f32, side: f32| {
        // k = 0 at the keel, 1 at the gunwale.
        let x = -len * 0.5 + len * t;
        let w = width(t) * (k * PI * 0.5).sin().max(0.0).powf(0.7);
        at + vec3(x, side * w, sheer(t) * k - 0.1 * (1.0 - k))
    };
    for side in [-1.0f32, 1.0] {
        for s in 0..strakes {
            let (k0, k1) = (s as f32 / strakes as f32, (s + 1) as f32 / strakes as f32);
            let shade = kit::jitter(rng, 0.07) * if s % 2 == 0 { 0.95 } else { 1.05 };
            g.next_part();
            for i in 0..stations {
                let (t0, t1) = (i as f32 / stations as f32, (i + 1) as f32 / stations as f32);
                let p = [
                    point(t0, k0, side),
                    point(t1, k0, side),
                    point(t1, k1, side),
                    point(t0, k1, side),
                ];
                let mut n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or_zero();
                if n.y * side < 0.0 {
                    n = -n;
                }
                let uv: Vec<Vec2> = p.iter().map(|q| vec2(q.x, q.z)).collect();
                // Tarred below, bare planks above, the top strake painted.
                let mat = [Mat::DarkWood, Mat::Plank, Mat::Water][s.min(2)];
                g.face(mat, shade, n, &p, &uv);
                // The inside, darker.
                let inner: Vec<Vec3> = p.iter().map(|q| *q - Vec3::Y * side * 0.12).collect();
                g.face(Mat::Plank, shade * 0.62, -n, &inner, &uv);
            }
        }
    }
    // The gunwale along the sheer line.
    for side in [-1.0f32, 1.0] {
        for i in 0..stations {
            let (t0, t1) = (i as f32 / stations as f32, (i + 1) as f32 / stations as f32);
            kit::rod(
                g,
                Mat::Red,
                Mat::Red,
                0.95,
                point(t0, 1.0, side),
                point(t1, 1.0, side),
                0.16,
                5,
            );
        }
    }
    // Thwarts, and the oars laid across them.
    for t in [0.36, 0.64] {
        let w = width(t) * 0.92;
        let z = at.z + sheer(t) - 0.4;
        kit::block(
            g,
            Mat::Oak,
            0.95,
            vec3(at.x - len * 0.5 + len * t - 0.3, at.y - w, z),
            vec3(at.x - len * 0.5 + len * t + 0.3, at.y + w, z + 0.2),
            0.04,
        );
    }
    for s in [-0.35f32, 0.35] {
        let a = at + vec3(-len * 0.32, s, depth + 0.2);
        let b = at + vec3(len * 0.36, s * 1.4, depth + 0.35);
        kit::rod(g, Mat::Plank, Mat::Plank, 1.0, a, b, 0.1, 5);
        let blade = b - (b - a).normalize() * 0.2;
        kit::cuboid(
            g,
            Mat::Plank,
            1.0,
            blade,
            (b - a).normalize() * 1.3,
            Vec3::Y * 0.55,
            Vec3::Z * 0.08,
            0.03,
        );
    }
}
