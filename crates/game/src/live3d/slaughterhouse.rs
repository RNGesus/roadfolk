//! The slaughterhouse: a stone butchery with a half-timbered gable under a tiled roof, its gable
//! to the front-left with a wide arched opening, a domed stone smokehouse against its long side
//! and a butcher's sign, as in the painting it replaces.
//!
//! What it shows follows what it does (turns pigs into meat): hams hanging in the opening, a
//! fire smoking more in the smokehouse, a block with a cleaver and a cut of meat out front, and
//! a barrel of brine.
use super::kit::{self, Frame, Gable, WALL};
use super::{Emit, Geo, Mat, Model, Rng};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

// The house, in model units around the node: the ridge runs along x, the gable faces +x.
const X0: f32 = -6.8;
const X1: f32 = 3.4;
const Y0: f32 = -7.2;
const Y1: f32 = 1.4;
const EAVE: f32 = 7.0;
const STONE: f32 = 3.8;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x51A6);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let front = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let side = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);

    let (arch_u, arch_z, arch_w, arch_h) = (2.2, 0.8, 4.2, 4.6);
    let arch = kit::arched_hole(arch_u, arch_z, arch_w, arch_h);
    // The back two walls, which the map never shows: the walk goes round.
    let back_holes = kit::back_wall(wide, (4.2, 6.0), None);
    let rear_holes = kit::back_wall(deep, (4.2, 6.0), Some(0.3));
    for (f, len, holes) in [
        (&front, wide, vec![arch]),
        (&side, deep, vec![]),
        (&back, wide, back_holes.clone()),
        (&rear, deep, rear_holes.clone()),
    ] {
        kit::masonry(
            &mut g,
            &mut rng,
            f,
            len,
            (0.0, STONE),
            &holes,
            Mat::Limestone,
        );
        kit::quoins(
            &mut g,
            &mut rng,
            f,
            len,
            (0.0, STONE),
            &holes,
            Mat::Limestone,
        );
        kit::plaster(&mut g, &mut rng, f, len, (STONE, EAVE - 0.5), &holes);
        kit::half_timber(&mut g, &mut rng, f, len, (STONE, EAVE - 0.5), &holes);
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
    kit::dress(&mut g, &mut rng, &back, &back_holes, true);
    kit::dress(&mut g, &mut rng, &rear, &rear_holes, true);
    kit::arched_opening(
        &mut g,
        &mut rng,
        &front,
        arch_u,
        arch_z,
        arch_w,
        arch_h,
        2.6,
        Mat::Limestone,
    );
    kit::steps(
        &mut g,
        &mut rng,
        &front,
        arch_u - 0.6,
        arch_u + arch_w + 0.6,
        2,
        arch_z * 0.5,
        0.75,
    );
    // Hams hanging from a rail across the opening.
    let rail_z = arch_z + arch_h - 1.5;
    front.boxed(
        &mut g,
        Mat::Oak,
        0.9,
        (arch_u + 0.1, arch_u + arch_w - 0.1),
        (rail_z, rail_z + 0.3),
        (-0.75, -0.45),
        0.05,
    );
    for k in 0..3 {
        let u = arch_u + 0.95 + k as f32 * 1.15;
        let hook = front.at(u, rail_z, -0.6);
        kit::rope(&mut g, Mat::Iron, hook, hook - Vec3::Z * 0.5, 0.05);
        ham(
            &mut g,
            &mut rng,
            hook - Vec3::Z * 0.45,
            2.0 + 0.2 * (k % 2) as f32,
        );
    }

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
    let smoke = kit::chimney(
        &mut g,
        &mut rng,
        vec2(X0 + 2.6, Y1 - 2.0),
        ridge - 2.6,
        ridge + 1.4,
        2.1,
        Mat::Limestone,
    );

    // The smokehouse against the long wall, its fire mouth to the front.
    let (fire, puff) = smokehouse(&mut g, &mut rng, vec3(0.4, Y1 + 3.3, 0.0));

    // The butcher's sign off the long wall by the corner, as painted, where it leaves the hams
    // in view: a cleaver on its board.
    let sign = kit::sign(
        &mut g,
        &mut rng,
        vec3(X1 - 0.5, Y1 + 0.1, 6.6),
        Vec3::Y,
        2.6,
        1.7,
    );
    for (face, n) in [sign, kit::sign_back(sign)] {
        let along = Vec3::Z.cross(n).normalize();
        // A deep blade with a bellied edge and a nicked top corner, its handle to the right.
        let blade = [
            (-0.95, -0.28),
            (-0.6, -0.5),
            (-0.1, -0.56),
            (0.2, -0.46),
            (0.2, 0.36),
            (-0.72, 0.42),
            (-0.95, 0.2),
        ];
        let at = face - n * 0.02;
        kit::plate(&mut g, Mat::Steel, 1.0, at, (along, Vec3::Z), &blade, 0.1);
        // The ground edge, brighter than the flat.
        let edge = [
            (-0.95, -0.28),
            (-0.6, -0.5),
            (-0.1, -0.56),
            (0.2, -0.46),
            (0.2, -0.28),
            (-0.1, -0.36),
            (-0.6, -0.3),
        ];
        kit::plate(
            &mut g,
            Mat::Steel,
            1.35,
            at - Vec3::Z * 0.4,
            (along, Vec3::Z),
            &edge.map(|(a, b)| (a, b + 0.4)),
            0.12,
        );
        kit::cuboid(
            &mut g,
            Mat::Endgrain,
            1.0,
            face + along * 0.2 + Vec3::Z * 0.04,
            along * 0.78,
            Vec3::Z * 0.27,
            n * 0.14,
            0.04,
        );
    }

    // The block with a cleaver and a cut of meat, a barrel of brine beside it.
    let block = vec3(X1 + 2.4, Y0 + 1.8, 0.0);
    kit::bench(&mut g, &mut rng, block, Vec3::Y, 2.8, 1.8, 1.9);
    kit::cuboid(
        &mut g,
        Mat::Meat,
        1.0,
        block + vec3(-0.4, -0.9, 1.9),
        Vec3::Y * 1.0,
        Vec3::X * 0.8,
        Vec3::Z * 0.35,
        0.12,
    );
    kit::cuboid(
        &mut g,
        Mat::Bone,
        1.0,
        block + vec3(-0.35, -0.95, 2.0),
        Vec3::Y * 0.12,
        Vec3::X * 0.7,
        Vec3::Z * 0.22,
        0.04,
    );
    kit::cuboid(
        &mut g,
        Mat::Steel,
        1.0,
        block + vec3(-0.2, 0.3, 1.9),
        Vec3::Y * 0.9,
        Vec3::X * 0.6,
        Vec3::Z * 0.06,
        0.02,
    );
    kit::rod(
        &mut g,
        Mat::DarkWood,
        Mat::DarkWood,
        1.0,
        block + vec3(0.1, 1.2, 1.98),
        block + vec3(0.1, 2.0, 1.98),
        0.1,
        5,
    );
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(X1 + 2.0, Y0 + 4.6, 0.0),
        0.9,
        2.1,
        Mat::Water,
    );
    kit::shrub(&mut g, &mut rng, vec3(X0 + 0.8, Y1 + 1.3, 0.0), 1.4);
    kit::shrub(&mut g, &mut rng, vec3(X1 + 0.6, Y0 + 0.5, 0.0), 1.0);

    Model {
        geo: g,
        emitters: vec![
            (Emit::Smoke, smoke),
            (Emit::Smoke, puff),
            (Emit::Glow, fire),
        ],
        ..Default::default()
    }
}

/// A ham hanging from `at`: a plump pear of meat with a pale knuckle bone and a tie of cord.
fn ham(g: &mut Geo, rng: &mut Rng, at: Vec3, len: f32) {
    let shade = kit::jitter(rng, 0.06);
    kit::lathe(
        g,
        Mat::Meat,
        shade,
        at - Vec3::Z * len,
        Vec3::Z,
        &[
            (0.0, 0.0),
            (0.5, 0.15),
            (0.62, len * 0.35),
            (0.45, len * 0.7),
            (0.2, len * 0.88),
            (0.0, len * 0.9),
        ],
        10,
    );
    kit::rod(
        g,
        Mat::Bone,
        Mat::Bone,
        1.0,
        at - Vec3::Z * (len * 0.92),
        at,
        0.14,
        6,
    );
    kit::lathe(
        g,
        Mat::Sack,
        1.0,
        at - Vec3::Z * (len * 0.86),
        Vec3::Z,
        &[(0.24, 0.0), (0.24, 0.16)],
        8,
    );
}

/// A domed stone smokehouse at `at`: a ring of blocks, a dome of rough stone, an arched fire
/// mouth to the front glowing, a flue on top. Returns the fire (for the glow) and the flue's
/// mouth (for its smoke).
fn smokehouse(g: &mut Geo, rng: &mut Rng, at: Vec3) -> (Vec3, Vec3) {
    let r = 2.5;
    let base = 1.8;
    let n = 10;
    for k in 0..2 {
        for i in 0..n {
            let a = (i as f32 + 0.5 * k as f32) / n as f32 * TAU;
            let radial = vec3(a.cos(), a.sin(), 0.0);
            let tangent = vec3(-a.sin(), a.cos(), 0.0);
            let len = TAU * (r - 0.3) / n as f32 - 0.08;
            let o = at + radial * (r - 0.7) - tangent * (len * 0.5)
                + Vec3::Z * (k as f32 * base * 0.5 + 0.02);
            kit::cuboid(
                g,
                Mat::Limestone,
                kit::jitter(rng, 0.07),
                o,
                tangent * len,
                radial * 0.75,
                Vec3::Z * (base * 0.5 - 0.05),
                kit::BEVEL,
            );
        }
    }
    let dome: Vec<(f32, f32)> = (0..=8)
        .map(|i| {
            let s = i as f32 / 8.0 * PI * 0.5;
            ((r - 0.15) * s.cos(), base + 2.6 * s.sin())
        })
        .collect();
    // The fire mouth faces +x: leave the dome open there, up to the crown of its arch.
    let gap = 0.45;
    kit::lathe_arc(g, Mat::Mortar, 0.95, at, Vec3::Z, &dome, 24, gap, TAU - gap);
    let over: Vec<(f32, f32)> = (0..=6)
        .map(|i| {
            let s = 0.46 + i as f32 / 6.0 * (PI * 0.5 - 0.46);
            ((r - 0.15) * s.cos(), base + 2.6 * s.sin())
        })
        .collect();
    kit::lathe_arc(g, Mat::Mortar, 0.95, at, Vec3::Z, &over, 6, -gap, gap);
    // Rough stones laid over it in closing rings, each ring's joints over the last one's
    // stones; none across the mouth. A stream of their own keeps the rest of the house as it was.
    let mut stones = Rng::new(0x51A7);
    let rings = [(0.0f32, 0.36f32, 11), (0.36, 0.72, 10), (0.72, 1.06, 8)];
    for (k, (s0, s1, n)) in rings.into_iter().enumerate() {
        let s = (s0 + s1) * 0.5;
        let around = (r - 0.15) * s.cos();
        for i in 0..n {
            let a = (i as f32 + 0.5 * (k % 2) as f32) / n as f32 * TAU;
            let across = (a + PI).rem_euclid(TAU) - PI;
            if s0 < 0.6 && across.abs() < 0.78 {
                continue;
            }
            let flat = vec3(a.cos(), a.sin(), 0.0);
            let tangent = vec3(-a.sin(), a.cos(), 0.0);
            let up = (-flat * (r - 0.15) * s.sin() + Vec3::Z * 2.6 * s.cos()).normalize();
            let out = tangent.cross(up);
            let wide = TAU * around / n as f32 - 0.06;
            let tall = (s1 - s0) * 2.48 - 0.05;
            let c = at + flat * around + Vec3::Z * (base + 2.6 * s.sin());
            kit::cuboid(
                g,
                Mat::Limestone,
                kit::jitter(&mut stones, 0.08),
                c - tangent * (wide * 0.5) - up * (tall * 0.5) - out * 0.3,
                tangent * wide,
                up * tall,
                out * stones.range(0.42, 0.5),
                kit::BEVEL,
            );
        }
    }
    let m = Vec3::X;
    kit::lathe_arc(
        g,
        Mat::Void,
        1.0,
        at,
        Vec3::Z,
        &[(r - 0.5, 0.0), (r - 0.5, base + 1.2), (0.0, base + 2.0)],
        16,
        -gap,
        gap,
    );
    kit::block(
        g,
        Mat::Void,
        1.0,
        at + vec3(r - 1.2, -1.0, 0.1),
        at + vec3(r - 0.4, 1.0, base + 0.9),
        0.0,
    );
    // Glowing embers and logs in the mouth.
    let fire = at + m * (r - 0.8) + Vec3::Z * 0.4;
    kit::lathe(
        g,
        Mat::Ember,
        1.0,
        fire - Vec3::Z * 0.3,
        Vec3::Z,
        &[(0.9, 0.0), (0.5, 0.4), (0.0, 0.55)],
        10,
    );
    for s in [-0.4f32, 0.4] {
        kit::rod(
            g,
            Mat::Bark,
            Mat::Endgrain,
            0.7,
            fire + vec3(-0.5, s, 0.1),
            fire + vec3(0.5, -s * 0.5, 0.25),
            0.2,
            8,
        );
    }
    // A stone arch over the mouth.
    let pieces = 7;
    let (ar, ring) = (1.05, 0.55);
    let c = at + m * (r - 0.45) + Vec3::Z * base;
    for i in 0..pieces {
        let (a0, a1) = (
            i as f32 / pieces as f32 * PI,
            (i + 1) as f32 / pieces as f32 * PI,
        );
        let mid = (a0 + a1) * 0.5;
        let radial = Vec3::Y * mid.cos() + Vec3::Z * mid.sin();
        let tangent = -Vec3::Y * mid.sin() + Vec3::Z * mid.cos();
        let len = (a1 - a0) * (ar + ring * 0.5) - 0.06;
        kit::cuboid(
            g,
            Mat::Limestone,
            kit::jitter(rng, 0.06),
            c - m * 0.3 + radial * ar - tangent * (len * 0.5),
            m * 0.8,
            tangent * len,
            radial * ring,
            0.08,
        );
    }
    for s in [-1.0f32, 1.0] {
        let y = s * (ar + ring * 0.5);
        kit::block(
            g,
            Mat::Limestone,
            1.0,
            c + vec3(-0.3, y - ring * 0.5, -base + 0.1),
            c + vec3(0.5, y + ring * 0.5, 0.0),
            kit::BEVEL,
        );
    }
    let top = at + Vec3::Z * (base + 2.5);
    kit::lathe(
        g,
        Mat::Limestone,
        0.95,
        top,
        Vec3::Z,
        &[
            (0.75, 0.0),
            (0.6, 0.8),
            (0.72, 0.85),
            (0.72, 1.05),
            (0.45, 1.05),
            (0.45, 0.6),
        ],
        12,
    );
    kit::disc(g, Mat::Void, 1.0, top + Vec3::Z * 0.7, Vec3::Z, 0.45, 12);
    (fire + Vec3::Z * 0.3, top + Vec3::Z * 1.1)
}
