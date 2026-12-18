//! The mint: a sober house of dressed limestone under an ochre roof, a columned portico with a
//! stone pediment before its gable to the front-left, and a tall arched window in its long
//! side, as in the painting it replaces.
//!
//! What it shows follows what it does (strikes coins from gold and coal). The identity is the
//! coining press, made big and set in the open portico where the painting has it: a fly press
//! with a bronze arch frame, a tall screw and a long arm with heavy iron balls that swings across
//! the front and strikes while the mint works ([`PRESS_FRAMES`] baked poses). Around it are a
//! big gold coin hanging from the portico's corner, a chest heaped with coins, a table with
//! scales and coin stacks, a crate of coal, and the furnace's smoke over the roof.
use super::kit::{self, DOOR_H, DOOR_W, Frame, Gable, Hole, WALL};
use super::{Emit, Geo, Mat, Model, Rng};
use macroquad::prelude::*;

// The house, in model units around the node: the ridge runs along x, the gable faces +x.
const X0: f32 = -7.5;
const X1: f32 = 1.0;
const Y0: f32 = -6.8;
const Y1: f32 = 3.4;
const EAVE: f32 = 8.4;
/// The portico: how far it stands out from the gable, and its entablature height.
const PORCH: f32 = 3.2;
const ENTAB: f32 = 6.8;

/// Poses of the press through one stroke: the arm swings round and the screw drives the die
/// down onto the blank, then the arm swings back.
pub const PRESS_FRAMES: usize = 6;
/// The arm's swing (radians from across the front) and how high the screw rides, per pose.
const SWING: [f32; PRESS_FRAMES] = [-0.75, -0.45, -0.05, 0.3, 0.15, -0.35];
const LIFT: [f32; PRESS_FRAMES] = [0.55, 0.4, 0.14, 0.0, 0.05, 0.32];

/// The mint, its press striking through [`PRESS_FRAMES`] poses.
pub fn model() -> Model {
    let mut m = build(0);
    m.poses = (0..PRESS_FRAMES).map(|f| build(f).geo).collect();
    m
}

fn build(frame: usize) -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x3171);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let front = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let side = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);

    let door_u = (wide - DOOR_W) * 0.5;
    let door = kit::arched_hole(door_u, 0.6, DOOR_W, DOOR_H);
    let (win_u, win_z, win_w, win_h) = (2.4, 1.8, 3.0, 4.6);
    let tall = kit::arched_hole(win_u, win_z, win_w, win_h);
    let small = Hole {
        u: (6.2, 7.4),
        z: (3.4, 5.0),
    };
    // The back two walls, which the map never shows: the walk goes round.
    let back_holes = kit::back_wall(wide, (3.4, 5.4), None);
    let rear_holes = kit::back_wall(deep, (3.4, 5.4), Some(0.6));
    for (f, len, holes) in [
        (&front, wide, vec![door]),
        (&side, deep, vec![tall, small]),
        (&back, wide, back_holes.clone()),
        (&rear, deep, rear_holes.clone()),
    ] {
        kit::masonry(
            &mut g,
            &mut rng,
            f,
            len,
            (0.0, EAVE - 0.5),
            &holes,
            Mat::Limestone,
        );
        kit::quoins(
            &mut g,
            &mut rng,
            f,
            len,
            (0.0, EAVE - 0.55),
            &holes,
            Mat::Limestone,
        );
        // A dressed cornice instead of an oak plate.
        f.boxed(
            &mut g,
            Mat::Limestone,
            1.05,
            (-0.15, len + 0.15),
            (EAVE - 0.55, EAVE),
            (-WALL, 0.3),
            kit::BEVEL,
        );
    }
    kit::dress(&mut g, &mut rng, &back, &back_holes, false);
    kit::dress(&mut g, &mut rng, &rear, &rear_holes, false);
    kit::arched_door(&mut g, &mut rng, &front, door_u, 0.6, DOOR_W, DOOR_H);
    lattice_window(&mut g, &mut rng, &side, win_u, win_z, win_w, win_h);
    kit::casement(
        &mut g,
        &side,
        small.u.0,
        small.z.0,
        small.u.1 - small.u.0,
        small.z.1 - small.z.0,
    );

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
    let smoke = kit::chimney(
        &mut g,
        &mut rng,
        vec2(X0 + 2.2, Y0 + 2.0),
        ridge - 2.8,
        ridge + 1.4,
        2.0,
        Mat::Limestone,
    );

    portico(&mut g, &mut rng);
    let porch_mid = vec2(X1 + PORCH * 0.5, (Y0 + Y1) * 0.5);

    // The press stands out in the open before the portico, where nothing hides it from above;
    // a chest of struck coins waits in the portico behind it.
    let press_at = vec3(X1 + PORCH + 1.9, porch_mid.y + 2.6, 0.6);
    press(&mut g, press_at, frame);
    coin_chest(&mut g, &mut rng, vec3(X1 + 1.6, Y0 + 1.6, 0.6));

    // The table with scales and stacks of coins, a crate of coal along the long wall.
    let table = vec3(X1 + PORCH - 0.4, Y1 + 2.2, 0.0);
    kit::bench(&mut g, &mut rng, table, Vec3::Y, 3.0, 1.9, 2.0);
    scales(&mut g, table + vec3(0.0, -0.7, 2.0));
    for (dx, dy, n) in [
        (-0.4, 0.5, 5usize),
        (0.3, 0.6, 3),
        (0.0, 1.1, 4),
        (0.45, 0.05, 2),
    ] {
        for k in 0..n {
            let c = table + vec3(dx + 0.03 * (k % 2) as f32, dy, 2.0 + k as f32 * 0.12);
            kit::lathe(
                &mut g,
                Mat::Gold,
                1.0,
                c,
                Vec3::Z,
                &[(0.0, 0.0), (0.24, 0.0), (0.24, 0.11), (0.0, 0.11)],
                10,
            );
        }
    }
    let coal = vec3(X0 + 3.6, Y1 + 1.5, 0.0);
    kit::crate_box(&mut g, &mut rng, coal, Vec3::X, 1.7);
    for k in 0..4 {
        let a = k as f32 * 1.7;
        kit::stone(
            &mut g,
            &mut rng,
            Mat::Coal,
            coal + vec3(a.cos() * 0.3, a.sin() * 0.3, 1.68),
            Vec3::splat(0.48),
            a,
        );
    }

    // The sign: a big gold coin hanging from the portico's front corner, turned to the street.
    coin_sign(
        &mut g,
        &mut rng,
        vec3(X1 + PORCH - 0.7, Y0 + 0.2 + 0.8, ENTAB - 0.1),
    );
    kit::shrub(&mut g, &mut rng, vec3(X0 + 0.8, Y1 + 1.4, 0.0), 1.4);
    kit::shrub(&mut g, &mut rng, vec3(X1 + PORCH + 1.6, Y0 + 0.2, 0.0), 1.0);

    let lamp = Some((vec3(X1 + 0.9, porch_mid.y, ENTAB - 1.2), 0.8));
    Model {
        geo: g,
        emitters: vec![(Emit::Smoke, smoke)],
        lamp,
        ..Default::default()
    }
}

/// The portico before the gable: a stepped stone floor, four columns, an entablature and a
/// low stone pediment under its own ochre roof.
fn portico(g: &mut Geo, rng: &mut Rng) {
    let (x0, x1) = (X1, X1 + PORCH);
    let (y0, y1) = (Y0 + 0.2, Y1 - 0.2);
    for (k, inset) in [(0, 0.0f32), (1, 0.45)] {
        let z = k as f32 * 0.3;
        kit::block(
            g,
            Mat::Limestone,
            kit::jitter(rng, 0.04),
            vec3(x0, y0 + inset - 0.3, z),
            vec3(x1 + 0.3 - inset, y1 - inset + 0.3, z + 0.3),
            0.06,
        );
    }
    let floor = 0.6;
    // Two stout columns at the corners leave the front open on the press.
    for y in [y0 + 0.8, y1 - 0.8] {
        let at = vec3(x1 - 0.7, y, floor);
        kit::block(
            g,
            Mat::Limestone,
            1.0,
            at + vec3(-0.62, -0.62, 0.0),
            at + vec3(0.62, 0.62, 0.4),
            0.06,
        );
        kit::lathe(
            g,
            Mat::Limestone,
            kit::jitter(rng, 0.03),
            at + Vec3::Z * 0.4,
            Vec3::Z,
            &[(0.46, 0.0), (0.44, 2.4), (0.39, ENTAB - floor - 0.95)],
            12,
        );
        kit::lathe(
            g,
            Mat::Limestone,
            0.97,
            at + Vec3::Z * (ENTAB - floor - 0.95),
            Vec3::Z,
            &[(0.39, 0.0), (0.55, 0.3), (0.55, 0.45)],
            12,
        );
        kit::block(
            g,
            Mat::Limestone,
            1.0,
            at + vec3(-0.62, -0.62, ENTAB - floor - 0.5),
            at + vec3(0.62, 0.62, ENTAB - floor),
            0.06,
        );
    }
    // Entablature round the three open sides.
    kit::block(
        g,
        Mat::Limestone,
        1.02,
        vec3(x0, y0 - 0.1, ENTAB),
        vec3(x1, y0 + 0.8, ENTAB + 0.8),
        0.08,
    );
    kit::block(
        g,
        Mat::Limestone,
        1.02,
        vec3(x0, y1 - 0.8, ENTAB),
        vec3(x1, y1 + 0.1, ENTAB + 0.8),
        0.08,
    );
    kit::block(
        g,
        Mat::Limestone,
        1.02,
        vec3(x1 - 1.3, y0 - 0.1, ENTAB),
        vec3(x1 + 0.1, y1 + 0.1, ENTAB + 0.8),
        0.08,
    );
    kit::block(
        g,
        Mat::Limestone,
        0.9,
        vec3(x1 - 1.35, y0 - 0.15, ENTAB + 0.8),
        vec3(x1 + 0.2, y1 + 0.15, ENTAB + 1.0),
        0.05,
    );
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
    kit::stepped_gable(g, Mat::Limestone, base, Vec3::Y, Vec3::X, hs, rise, 0.6);
    kit::lathe(
        g,
        Mat::Gold,
        1.0,
        base + vec3(0.0, 0.0, rise * 0.36),
        Vec3::X,
        &[(0.0, 0.0), (0.42, 0.0), (0.42, 0.1), (0.0, 0.14)],
        12,
    );
}

/// A tall arched window of small leaded panes in `f` at `u0`, `z0`, `w` wide and `h` to its
/// crown: dark glass behind an iron lattice, a stone arch and sill.
fn lattice_window(g: &mut Geo, rng: &mut Rng, f: &Frame, u0: f32, z0: f32, w: f32, h: f32) {
    let r = w * 0.5;
    let spring = z0 + h - r;
    f.boxed(
        g,
        Mat::Void,
        1.0,
        (u0, u0 + w),
        (z0, spring + r),
        (-0.5, -0.4),
        0.0,
    );
    // The lattice: upright and level iron bars, the uprights rising into the arch.
    let bars = 4;
    for k in 1..bars {
        let u = u0 + w * k as f32 / bars as f32;
        let d = (u - u0 - r).abs();
        let top = spring + (r * r - d * d).max(0.0).sqrt() - 0.05;
        f.boxed(
            g,
            Mat::Iron,
            1.0,
            (u - 0.05, u + 0.05),
            (z0, top),
            (-0.42, -0.34),
            0.0,
        );
    }
    let rows = ((spring - z0) / (w / bars as f32)).round().max(1.0) as usize;
    for k in 1..=rows {
        let z = z0 + (spring - z0) * k as f32 / rows as f32;
        f.boxed(
            g,
            Mat::Iron,
            1.0,
            (u0, u0 + w),
            (z - 0.05, z + 0.05),
            (-0.42, -0.34),
            0.0,
        );
    }
    kit::arch_ring(g, rng, f, u0, z0, w, h, Mat::Limestone);
    f.boxed(
        g,
        Mat::Limestone,
        1.05,
        (u0 - 0.6, u0 + w + 0.6),
        (z0 - 0.35, z0),
        (-0.1, 0.35),
        kit::BEVEL,
    );
}

/// A fly press (the screw press that struck coins) standing on its stone at `at`, in pose
/// `frame`: a heavy bronze arch, an iron screw through its crown driving a ram and the upper die
/// down onto a gold blank, and on the screw's head a long iron arm with a heavy ball on each
/// end, swung round to drive the screw. Bigger than life, so it reads at gameplay zoom.
fn press(g: &mut Geo, at: Vec3, frame: usize) {
    let (swing, lift) = (SWING[frame], LIFT[frame]);
    // The stone, the bronze frame on it: two flared uprights and a crown.
    kit::block(
        g,
        Mat::Limestone,
        0.95,
        at + vec3(-1.35, -1.6, -0.6),
        at + vec3(1.35, 1.6, 0.25),
        kit::BEVEL,
    );
    for y in [-1.0f32, 1.0] {
        kit::block(
            g,
            Mat::Copper,
            0.95,
            at + vec3(-0.75, y * 1.15 - 0.45, 0.25),
            at + vec3(0.75, y * 1.15 + 0.45, 0.75),
            kit::BEVEL,
        );
        kit::block(
            g,
            Mat::Copper,
            1.0,
            at + vec3(-0.42, y * 1.1 - 0.32, 0.75),
            at + vec3(0.42, y * 1.1 + 0.32, 4.1),
            kit::BEVEL,
        );
    }
    kit::block(
        g,
        Mat::Copper,
        1.02,
        at + vec3(-0.55, -1.6, 4.0),
        at + vec3(0.55, 1.6, 4.9),
        kit::BEVEL,
    );
    kit::lathe(
        g,
        Mat::Copper,
        1.0,
        at + Vec3::Z * 4.9,
        Vec3::Z,
        &[
            (0.0, 0.0),
            (0.75, 0.0),
            (0.7, 0.25),
            (0.45, 0.5),
            (0.0, 0.55),
        ],
        14,
    );
    // The bed die and the blank on it.
    kit::lathe(
        g,
        Mat::Steel,
        1.0,
        at + Vec3::Z * 0.25,
        Vec3::Z,
        &[(0.0, 0.0), (0.55, 0.0), (0.5, 0.75), (0.0, 0.75)],
        12,
    );
    kit::lathe(
        g,
        Mat::Gold,
        1.05,
        at + Vec3::Z * 1.0,
        Vec3::Z,
        &[(0.0, 0.0), (0.4, 0.0), (0.4, 0.1), (0.0, 0.12)],
        12,
    );
    // The ram between the uprights, its die above the blank; the screw rides above it.
    let ram = 1.35 + lift * 1.6;
    kit::lathe(
        g,
        Mat::Steel,
        1.0,
        at + Vec3::Z * ram,
        Vec3::Z,
        &[(0.0, 0.0), (0.42, 0.0), (0.46, 0.45), (0.0, 0.45)],
        12,
    );
    kit::block(
        g,
        Mat::Copper,
        0.9,
        at + vec3(-0.4, -0.78, ram + 0.45),
        at + vec3(0.4, 0.78, ram + 1.1),
        kit::BEVEL,
    );
    let top = 5.7 + lift;
    kit::rod(
        g,
        Mat::Iron,
        Mat::Iron,
        1.0,
        at + Vec3::Z * (ram + 1.1),
        at + Vec3::Z * top,
        0.26,
        10,
    );
    for k in 0..((top - ram - 1.4) / 0.42) as usize {
        let z = ram + 1.25 + k as f32 * 0.42;
        if (3.9..5.5).contains(&z) {
            continue;
        }
        kit::lathe(
            g,
            Mat::Iron,
            0.85,
            at + Vec3::Z * z,
            Vec3::Z,
            &[(0.26, 0.0), (0.34, 0.14), (0.26, 0.28)],
            10,
        );
    }
    // The arm across the screw's head, a heavy ball on each end.
    let head = at + Vec3::Z * top;
    kit::lathe(
        g,
        Mat::Iron,
        1.0,
        head - Vec3::Z * 0.25,
        Vec3::Z,
        &[(0.0, 0.0), (0.45, 0.0), (0.45, 0.55), (0.0, 0.6)],
        10,
    );
    let d = vec3(-swing.sin(), swing.cos(), 0.0);
    let reach = 2.4;
    kit::rod(
        g,
        Mat::Iron,
        Mat::Iron,
        1.0,
        head - d * reach,
        head + d * reach,
        0.13,
        8,
    );
    for e in [-1.0f32, 1.0] {
        let c = head + d * e * (reach + 0.35);
        kit::lathe(
            g,
            Mat::Iron,
            1.0,
            c - Vec3::Z * 0.55,
            Vec3::Z,
            &[
                (0.0, 0.0),
                (0.36, 0.08),
                (0.55, 0.35),
                (0.58, 0.55),
                (0.55, 0.75),
                (0.36, 1.02),
                (0.0, 1.1),
            ],
            12,
        );
    }
    // A rope on one ball, to haul the arm round.
    let ball = head + d * (reach + 0.35);
    kit::rope(
        g,
        Mat::Sack,
        ball - Vec3::Z * 0.3,
        ball + vec3(-0.5, 0.3, -2.4),
        0.06,
    );
}

/// A plank chest at `at` (its foot centre) heaped with gold coins, its lid thrown back.
fn coin_chest(g: &mut Geo, rng: &mut Rng, at: Vec3) {
    let (w, d, h) = (1.9, 1.3, 1.0);
    kit::block(
        g,
        Mat::Plank,
        kit::jitter(rng, 0.05),
        at + vec3(-d * 0.5, -w * 0.5, 0.0),
        at + vec3(d * 0.5, w * 0.5, h),
        kit::BEVEL,
    );
    for y in [-w * 0.5 + 0.25, w * 0.5 - 0.35] {
        kit::block(
            g,
            Mat::Iron,
            1.0,
            at + vec3(-d * 0.5 - 0.04, y, 0.0),
            at + vec3(d * 0.5 + 0.04, y + 0.12, h + 0.02),
            0.02,
        );
    }
    // The lid, open against the back.
    kit::cuboid(
        g,
        Mat::Plank,
        0.9,
        at + vec3(-d * 0.5 - 0.05, -w * 0.5, h),
        Vec3::Y * w,
        vec3(-0.35, 0.0, 1.05),
        vec3(0.18, 0.0, 0.0),
        kit::BEVEL,
    );
    kit::ball(g, Mat::Gold, 1.0, at + vec3(0.0, 0.0, h - 0.05), 0.82, 0.42);
    for k in 0..9 {
        let a = k as f32 * 2.4;
        let r = 0.25 + 0.06 * k as f32;
        let c = at + vec3(a.cos() * r * 0.6, a.sin() * r, h + 0.2 + 0.18 * (1.0 - r));
        let n = vec3(rng.range(-0.4, 0.4), rng.range(-0.4, 0.4), 1.0).normalize();
        kit::lathe(
            g,
            Mat::Gold,
            kit::jitter(rng, 0.08),
            c,
            n,
            &[(0.0, 0.0), (0.26, 0.0), (0.26, 0.09), (0.0, 0.09)],
            10,
        );
    }
    // A few spilled before it.
    for (dx, dy) in [(1.0, 0.2), (0.85, -0.6)] {
        kit::lathe(
            g,
            Mat::Gold,
            1.0,
            at + vec3(dx, dy, 0.0),
            Vec3::Z,
            &[(0.0, 0.0), (0.26, 0.0), (0.26, 0.09), (0.0, 0.09)],
            10,
        );
    }
}

/// The mint's sign: a big gold coin hanging on two chains from an iron bracket that reaches out
/// to the street from `at` (high on the portico's front corner), its face to the viewer.
fn coin_sign(g: &mut Geo, rng: &mut Rng, at: Vec3) {
    let out = vec3(1.0, -1.0, 0.0).normalize();
    let reach = 2.2;
    kit::rod(g, Mat::Iron, Mat::Iron, 1.0, at, at + out * reach, 0.1, 6);
    kit::strut(
        g,
        Mat::Iron,
        at - Vec3::Z * 1.1 + out * 0.1,
        at + out * (reach * 0.6),
        Vec3::Z.cross(out),
        0.12,
    );
    let n = vec3(1.0, 1.0, 0.0).normalize();
    let r = 1.35;
    let c = at + out * (reach * 0.55) - Vec3::Z * (0.55 + r);
    for e in [-0.6f32, 0.6] {
        kit::rope(
            g,
            Mat::Iron,
            at + out * (reach * 0.55 + e),
            c + out * e * 0.9 + Vec3::Z * (r * 0.75),
            0.05,
        );
    }
    // A thick milled rim, a raised face with a crowned head in the middle, both sides gilt.
    kit::lathe(
        g,
        Mat::Gold,
        kit::jitter(rng, 0.03),
        c - n * 0.14,
        n,
        &[
            (0.0, 0.0),
            (r - 0.1, 0.0),
            (r, 0.06),
            (r, 0.22),
            (r - 0.1, 0.28),
            (0.0, 0.28),
        ],
        24,
    );
    // The face struck on both sides: the walk sees the back.
    for n in [n, -n] {
        kit::lathe(
            g,
            Mat::Gold,
            0.9,
            c + n * 0.12,
            n,
            &[
                (r - 0.3, 0.0),
                (r - 0.12, 0.02),
                (r - 0.12, 0.1),
                (r - 0.3, 0.12),
            ],
            24,
        );
        kit::lathe(
            g,
            Mat::Gold,
            0.94,
            c + n * 0.12 + Vec3::Z * 0.05,
            n,
            &[(0.0, 0.0), (0.42, 0.0), (0.38, 0.1), (0.0, 0.14)],
            14,
        );
        kit::cuboid(
            g,
            Mat::Gold,
            0.85,
            c + n * 0.14 - out * 0.32 + Vec3::Z * 0.45,
            out * 0.64,
            Vec3::Z * 0.22,
            n * 0.1,
            0.03,
        );
    }
}

/// A pair of balance scales standing at `at`: a post, a beam and two gold pans on cords.
fn scales(g: &mut Geo, at: Vec3) {
    kit::lathe(
        g,
        Mat::Copper,
        1.0,
        at,
        Vec3::Z,
        &[(0.0, 0.0), (0.4, 0.0), (0.3, 0.12), (0.0, 0.14)],
        10,
    );
    kit::rod(
        g,
        Mat::Copper,
        Mat::Copper,
        1.0,
        at,
        at + Vec3::Z * 1.5,
        0.07,
        6,
    );
    let d = Vec3::Y;
    kit::rod(
        g,
        Mat::Copper,
        Mat::Copper,
        1.0,
        at + Vec3::Z * 1.5 - d * 0.75,
        at + Vec3::Z * 1.5 + d * 0.75,
        0.05,
        5,
    );
    for e in [-1.0f32, 1.0] {
        let hang = at + Vec3::Z * 1.5 + d * e * 0.7;
        let pan = hang - Vec3::Z * (0.95 + 0.08 * e);
        for k in 0..3 {
            let a = k as f32 / 3.0 * std::f32::consts::TAU;
            kit::rope(
                g,
                Mat::Iron,
                hang,
                pan + vec3(a.cos(), a.sin(), 0.0) * 0.28,
                0.02,
            );
        }
        kit::lathe(
            g,
            Mat::Gold,
            1.0,
            pan - Vec3::Z * 0.1,
            Vec3::Z,
            &[(0.0, 0.0), (0.2, 0.0), (0.32, 0.1), (0.3, 0.12)],
            10,
        );
    }
}
