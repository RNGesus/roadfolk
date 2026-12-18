//! The farm: a farmstead round a yard. A big timber barn stands along the back left under a
//! thatched roof, its wagon doors open on the hay inside and a hoist over the loft door. The
//! farmhouse stands along the back right, half-timbered on a stone footing under thatch. A plot
//! of ripe wheat fills the left corner.
//!
//! What it shows follows what it does (sows and reaps grain): standing wheat behind a fence, a
//! cart loaded with sheaves, stooks drying in the front corner, a stack of hay bales, hay in the barn, and
//! sacks of threshed grain by the house door. The thatch is a roof colour no other building
//! has, so the farm reads at once; the painting's mossy green roof did not.
use super::kit::{self, DOOR_H, DOOR_W, Frame, Gable, Hole, WALL};
use super::{Geo, Mat, Model, Rng};
use macroquad::prelude::*;
use std::f32::consts::TAU;

// The barn, in model units around the node: its ridge runs along x, its doors face +y.
const B0: Vec2 = vec2(-9.0, -9.2);
const B1: Vec2 = vec2(1.8, -3.0);
const BARN_EAVE: f32 = 7.0;
// The farmhouse: its ridge runs along y, its door faces +x (the yard).
const H0: Vec2 = vec2(-9.0, -0.6);
const H1: Vec2 = vec2(-3.4, 8.6);
const HOUSE_EAVE: f32 = 7.0;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0xFA2C);
    let lamp = barn(&mut g, &mut rng);
    house(&mut g, &mut rng);

    // Ripe wheat in the left corner, fenced from the yard.
    kit::block(
        &mut g,
        Mat::Soil,
        1.0,
        vec3(3.3, -10.2, 0.0),
        vec3(10.2, -3.1, 0.12),
        0.05,
    );
    wheat(&mut g, &mut rng, vec2(3.6, -9.9), vec2(9.9, -3.4));
    kit::fence(
        &mut g,
        &mut rng,
        vec3(2.8, -2.7, 0.0),
        vec3(10.4, -2.7, 0.0),
        1.5,
    );
    kit::fence(
        &mut g,
        &mut rng,
        vec3(2.8, -10.3, 0.0),
        vec3(2.8, -2.7, 0.0),
        1.5,
    );

    // The yard: a cart of sheaves, stooks in the front corner, a stack of bales by the house.
    cart(
        &mut g,
        &mut rng,
        vec3(4.4, 2.4, 0.0),
        vec3(1.0, 0.35, 0.0).normalize(),
    );
    for (x, y) in [(8.6, 7.8), (6.4, 9.4), (9.6, 4.8)] {
        stook(&mut g, &mut rng, vec3(x, y, 0.0));
    }
    bale_stack(&mut g, &mut rng, vec3(-1.4, 7.4, 0.0));
    kit::sack(&mut g, &mut rng, vec3(H1.x + 1.2, 0.9, 0.0), 0.95, 1.9);
    kit::sack(&mut g, &mut rng, vec3(H1.x + 1.0, -0.3, 0.0), 0.9, 1.8);
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(H1.x + 1.1, H1.y - 0.9, 0.0),
        1.0,
        2.4,
        Mat::Water,
    );
    kit::shrub(&mut g, &mut rng, vec3(H0.x + 0.9, H1.y + 1.0, 0.0), 1.1);

    Model {
        geo: g,
        emitters: vec![],
        spin: None,
        lamp: Some(lamp),
        ..Default::default()
    }
}

/// The barn: board walls with an oak frame on a low stone plinth, wagon doors swung open on the
/// hay inside, board gables with a loft door and a hoist beam. Returns its lamp (in the doors).
fn barn(g: &mut Geo, rng: &mut Rng) -> (Vec3, f32) {
    let (deep, wide) = (B1.x - B0.x, B1.y - B0.y);
    let long = Frame::new(vec3(B1.x, B1.y, 0.0), -Vec3::X, Vec3::Y);
    let gable = Frame::new(vec3(B1.x, B0.y, 0.0), Vec3::Y, Vec3::X);
    let back = Frame::new(vec3(B0.x, B0.y, 0.0), Vec3::X, -Vec3::Y);
    let rear = Frame::new(vec3(B0.x, B1.y, 0.0), -Vec3::Y, -Vec3::X);
    let (door_u, door_w, door_h) = (3.0, 4.6, 5.6);
    let doors = Hole {
        u: (door_u, door_u + door_w),
        z: (0.0, door_h),
    };
    let plinth = 1.2;
    // The back two walls, which the map never shows: the walk goes round. A barn has few
    // windows, unglazed and high, and a door to the fields.
    let back_holes = kit::back_wall(deep, (3.4, 4.9), Some(0.0));
    let rear_holes = kit::back_wall(wide, (3.4, 4.9), None);
    for (f, len, holes) in [
        (&long, deep, vec![doors]),
        (&gable, wide, vec![]),
        (&back, deep, back_holes.clone()),
        (&rear, wide, rear_holes.clone()),
    ] {
        kit::masonry(g, rng, f, len, (0.0, plinth), &holes, Mat::Limestone);
        kit::boards(
            g,
            rng,
            f,
            len,
            (plinth, BARN_EAVE - 0.5),
            &holes,
            Mat::Plank,
        );
        // Corner posts and a wall plate of oak.
        for u in [-0.1, len - 0.4] {
            f.boxed(
                g,
                Mat::Oak,
                kit::jitter(rng, 0.04),
                (u, u + 0.5),
                (plinth, BARN_EAVE - 0.5),
                (-0.1, 0.2),
                kit::BEVEL,
            );
            g.mark(
                f,
                (u, u + 0.5),
                (plinth, BARN_EAVE - 0.5),
                false,
                "corner post",
            );
        }
        f.boxed(
            g,
            Mat::Oak,
            kit::jitter(rng, 0.04),
            (-0.05, len + 0.05),
            (BARN_EAVE - 0.55, BARN_EAVE),
            (-WALL, 0.2),
            kit::BEVEL,
        );
    }
    kit::dress(g, rng, &back, &back_holes, false);
    kit::dress(g, rng, &rear, &rear_holes, false);
    // The wagon doors: an oak frame round the opening, the dark inside, the floor of beaten
    // earth, hay bales stacked just inside, and the two leaves swung back against the wall.
    long.boxed(g, Mat::Void, 1.0, doors.u, (0.0, door_h), (-3.2, -3.0), 0.0);
    long.boxed(g, Mat::Soil, 0.9, doors.u, (0.0, 0.05), (-3.2, 0.0), 0.0);
    kit::frame(g, &long, doors.u.0, 0.0, door_w, door_h, true);
    for (u, z, w) in [
        (0.4, 0.05, 1.9),
        (2.4, 0.05, 1.9),
        (1.2, 1.25, 2.0),
        (0.6, 2.45, 1.7),
    ] {
        let at = long.at(doors.u.0 + u + w * 0.5, z, -1.9);
        kit::hay_bale(g, rng, at, Vec3::X, vec3(w, 1.3, 1.15));
    }
    for (side, hinge) in [(-1.0f32, doors.u.0 - 0.32), (1.0, doors.u.1 + 0.32)] {
        let leaf = Frame::new(long.at(hinge, 0.0, 0.0), long.u * -side, long.n);
        let lw = door_w * 0.5;
        // Swung right round, flat to the wall beside the opening.
        for k in 0..3 {
            let a = k as f32 * lw / 3.0;
            leaf.boxed(
                g,
                Mat::Plank,
                kit::jitter(rng, 0.08) * 0.92,
                (a + 0.03, a + lw / 3.0 - 0.03),
                (0.15, door_h - 0.2),
                (0.22, 0.42),
                0.04,
            );
        }
        for zz in [0.9, door_h - 1.2] {
            leaf.boxed(
                g,
                Mat::Plank,
                0.85,
                (0.0, lw),
                (zz, zz + 0.34),
                (0.42, 0.56),
                0.04,
            );
        }
        kit::strut(
            g,
            Mat::Plank,
            leaf.at(0.15, 1.2, 0.5),
            leaf.at(lw - 0.2, door_h - 1.3, 0.5),
            leaf.n,
            0.3,
        );
    }
    let roof = Gable {
        centre: (B0 + B1) * 0.5,
        ridge: Vec3::X,
        half_len: deep * 0.5,
        half_span: wide * 0.5,
        eave: BARN_EAVE,
        tile: Mat::Thatch,
    };
    roof.build(g, rng);
    for end in [1.0, -1.0] {
        board_gable(g, rng, &roof, end);
    }
    // The loft door in the front gable, hay showing in it, and the hoist beam over it with a
    // rope and a sack on the hook.
    let mid = (B0.y + B1.y) * 0.5;
    let loft = Frame::new(vec3(B1.x, mid - 0.9, 0.0), Vec3::Y, Vec3::X);
    let lz = BARN_EAVE + 0.1;
    loft.boxed(
        g,
        Mat::Void,
        1.0,
        (0.0, 1.8),
        (lz, lz + 1.7),
        (-0.3, 0.12),
        0.0,
    );
    kit::hay_bale(
        g,
        rng,
        loft.at(0.9, lz, -0.2),
        Vec3::Y,
        vec3(1.5, 1.0, 0.75),
    );
    kit::frame(g, &loft, 0.0, lz, 1.8, 1.7, false);
    let beam = vec3(B1.x - 0.4, mid, roof.ridge_z() - 0.6);
    kit::block(
        g,
        Mat::Oak,
        0.95,
        beam - vec3(0.0, 0.28, 0.28),
        beam + vec3(2.0, 0.28, 0.28),
        kit::BEVEL,
    );
    let hook = beam + vec3(1.7, 0.0, -0.3);
    kit::rope(g, Mat::Sack, hook, hook - Vec3::Z * 2.2, 0.06);
    kit::sack(g, rng, hook - Vec3::Z * 4.0, 0.75, 1.6);
    (long.at((doors.u.0 + doors.u.1) * 0.5, 3.0, -1.0), 0.9)
}

/// Fills a gable end of `roof` (`end` = ±1 along the ridge) with upright boards.
fn board_gable(g: &mut Geo, rng: &mut Rng, roof: &Gable, end: f32) {
    let r = roof.ridge.normalize() * end;
    let s = Vec3::Z.cross(roof.ridge.normalize());
    let base = roof.centre.extend(0.0) + r * roof.half_len + Vec3::Z * roof.eave;
    let (hs, rise) = (roof.half_span, roof.rise());
    g.one_part(|g| {
        kit::cuboid(
            g,
            Mat::DarkWood,
            0.7,
            base - s * hs - r * 0.5,
            s * hs * 2.0,
            r * 0.38,
            Vec3::Z * 0.05,
            0.0,
        )
    });
    let n = (hs * 2.0 / 0.95).round() as usize;
    let bw = hs * 2.0 / n as f32;
    for i in 0..n {
        let a = -hs + i as f32 * bw;
        let h = rise * (1.0 - (a + bw * 0.5).abs() / hs) - 0.1;
        if h < 0.2 {
            continue;
        }
        kit::cuboid(
            g,
            Mat::Plank,
            kit::jitter(rng, 0.1),
            base + s * (a + 0.04) - r * 0.36,
            s * (bw - 0.08),
            r * (0.36 + rng.range(0.0, 0.07)),
            Vec3::Z * h,
            0.07,
        );
    }
}

/// The farmhouse: half-timbered on a stone footing, its door and windows on the yard.
fn house(g: &mut Geo, rng: &mut Rng) {
    let (deep, wide) = (H1.x - H0.x, H1.y - H0.y);
    let long = Frame::new(vec3(H1.x, H0.y, 0.0), Vec3::Y, Vec3::X);
    let gable = Frame::new(vec3(H1.x, H1.y, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(H0.x, H1.y, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(H0.x, H0.y, 0.0), Vec3::X, -Vec3::Y);
    let windows = [
        Hole {
            u: (0.9, 2.7),
            z: (3.0, 4.8),
        },
        Hole {
            u: (6.8, 8.6),
            z: (3.0, 4.8),
        },
    ];
    let (door_u, door_z) = (3.9, 0.9);
    let door = Hole {
        u: (door_u - 0.32, door_u + DOOR_W + 0.32),
        z: (0.0, door_z + DOOR_H + 0.42),
    };
    let gable_window = Hole {
        u: (2.2, 3.8),
        z: (3.2, 4.9),
    };
    let footing = 2.0;
    let mut long_holes = windows.to_vec();
    long_holes.push(door);
    // The back two walls, which the map never shows: the walk goes round.
    let back_holes = kit::back_wall(wide, (3.0, 4.8), None);
    let rear_holes = kit::back_wall(deep, (3.0, 4.8), Some(0.3));
    for (f, len, holes) in [
        (&long, wide, long_holes),
        (&gable, deep, vec![gable_window]),
        (&back, wide, back_holes.clone()),
        (&rear, deep, rear_holes.clone()),
    ] {
        kit::masonry(g, rng, f, len, (0.0, footing), &holes, Mat::Limestone);
        kit::plaster(g, rng, f, len, (footing, HOUSE_EAVE - 0.5), &holes);
        kit::half_timber(g, rng, f, len, (footing, HOUSE_EAVE - 0.5), &holes);
        f.boxed(
            g,
            Mat::Oak,
            kit::jitter(rng, 0.04),
            (-0.05, len + 0.05),
            (HOUSE_EAVE - 0.55, HOUSE_EAVE),
            (-WALL, 0.14),
            kit::BEVEL,
        );
    }
    kit::dress(g, rng, &back, &back_holes, true);
    kit::dress(g, rng, &rear, &rear_holes, true);
    for w in windows {
        kit::window(g, rng, &long, w.u.0, w.z.0, w.u.1 - w.u.0, w.z.1 - w.z.0);
    }
    kit::casement(
        g,
        &gable,
        gable_window.u.0,
        gable_window.z.0,
        gable_window.u.1 - gable_window.u.0,
        gable_window.z.1 - gable_window.z.0,
    );
    kit::door(g, rng, &long, door_u, door_z, DOOR_W, DOOR_H);
    kit::steps(
        g,
        rng,
        &long,
        door_u - 0.6,
        door_u + DOOR_W + 0.6,
        2,
        door_z * 0.5,
        0.8,
    );
    let roof = Gable {
        centre: (H0 + H1) * 0.5,
        ridge: Vec3::Y,
        half_len: wide * 0.5,
        half_span: deep * 0.5,
        eave: HOUSE_EAVE,
        tile: Mat::Thatch,
    };
    roof.build(g, rng);
    roof.gable_end(g, rng, 1.0);
    roof.gable_end(g, rng, -1.0);
    let ridge = roof.ridge_z();
    kit::chimney(
        g,
        rng,
        vec2((H0.x + H1.x) * 0.5, H0.y + 2.4),
        ridge - 2.5,
        ridge + 1.8,
        2.0,
        Mat::Limestone,
    );
}

/// A two-wheeled farm cart at `at` (the middle of its axle on the ground) facing `dir`: a plank
/// bed with low sides on two spoked wheels, shafts resting on the ground, loaded with sheaves.
fn cart(g: &mut Geo, rng: &mut Rng, at: Vec3, dir: Vec3) {
    let a = dir.normalize();
    let b = Vec3::Z.cross(a);
    let (r, bed) = (1.35, 1.6);
    for side in [-1.0f32, 1.0] {
        kit::wheel(
            g,
            rng,
            at + b * side * 1.45 + Vec3::Z * (r + 0.08),
            b,
            r,
            0.3,
            8,
        );
    }
    let o = at + Vec3::Z * bed;
    kit::cuboid(
        g,
        Mat::Plank,
        kit::jitter(rng, 0.05),
        o - a * 2.2 - b * 1.2,
        a * 4.2,
        b * 2.4,
        Vec3::Z * 0.3,
        0.06,
    );
    for side in [-1.0f32, 1.0] {
        kit::cuboid(
            g,
            Mat::Plank,
            0.9,
            o - a * 2.2 + b * (side * 1.2 - if side > 0.0 { 0.2 } else { 0.0 }),
            a * 4.2,
            b * 0.2,
            Vec3::Z * 0.9,
            0.05,
        );
        // Shafts down to the ground in front.
        let s0 = o + a * 1.6 + b * side * 0.8;
        kit::rod(
            g,
            Mat::Oak,
            Mat::Oak,
            1.0,
            s0,
            at + a * 4.6 + b * side * 0.7 + Vec3::Z * 0.15,
            0.13,
            5,
        );
    }
    // Sheaves heaped in the bed, ears out over the sides.
    for (u, v, z, lay) in [
        (-1.3, -0.45, 0.3, 1.0),
        (-1.3, 0.45, 0.3, -1.0),
        (0.0, -0.45, 0.3, 1.0),
        (0.0, 0.45, 0.3, -1.0),
        (1.2, 0.0, 0.3, 1.0),
        (-0.6, 0.0, 0.95, -1.0),
        (0.6, 0.0, 0.95, 1.0),
    ] {
        let c = o + a * u + b * v + Vec3::Z * z;
        let axis = (b * lay + Vec3::Z * 0.15).normalize();
        let foot = c - axis * 1.3;
        kit::lathe(
            g,
            Mat::Hay,
            kit::jitter(rng, 0.07),
            foot,
            axis,
            &[
                (0.0, 0.0),
                (0.42, 0.0),
                (0.36, 1.1),
                (0.28, 1.4),
                (0.42, 1.8),
                (0.55, 2.4),
                (0.3, 2.75),
                (0.0, 2.85),
            ],
            8,
        );
        kit::lathe(
            g,
            Mat::Bark,
            1.0,
            foot,
            axis,
            &[(0.31, 1.25), (0.31, 1.42)],
            8,
        );
    }
}

/// A stack of hay bales at `at` (its foot centre), laid crosswise in shrinking layers so it
/// stands as a stepped pyramid; the top bale a little askew.
fn bale_stack(g: &mut Geo, rng: &mut Rng, at: Vec3) {
    let (w, len, h) = (1.25, 2.3, 1.05);
    for (layer, n) in [3usize, 2, 1].into_iter().enumerate() {
        for k in 0..n {
            let x = (k as f32 - (n as f32 - 1.0) * 0.5) * (w + 0.04) + rng.range(-0.05, 0.05);
            let c = at
                + vec3(
                    x,
                    rng.range(-0.1, 0.1) - layer as f32 * 0.15,
                    layer as f32 * h,
                );
            let dir = if layer == 2 {
                vec3(0.25, 1.0, 0.0)
            } else {
                Vec3::Y
            };
            kit::hay_bale(g, rng, c, dir, vec3(len, w, h));
        }
    }
}

/// A plot of ripe wheat from `lo` to `hi`: clumps of stalks with heavy ears nodding outwards,
/// taller in the middle, the edges a little ragged.
fn wheat(g: &mut Geo, rng: &mut Rng, lo: Vec2, hi: Vec2) {
    let step = 0.78;
    let (nx, ny) = (
        ((hi.x - lo.x) / step) as usize,
        ((hi.y - lo.y) / step) as usize,
    );
    for i in 0..nx {
        for j in 0..ny {
            let c = lo
                + vec2((i as f32 + 0.5) * step, (j as f32 + 0.5) * step)
                + vec2(rng.range(-0.25, 0.25), rng.range(-0.25, 0.25));
            let edge = ((c.x - lo.x).min(hi.x - c.x).min(c.y - lo.y).min(hi.y - c.y) / 2.0)
                .clamp(0.0, 1.0);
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
            kit::rod(
                g,
                Mat::Hay,
                Mat::Hay,
                0.78,
                at,
                top - Vec3::Z * 0.2,
                0.08,
                4,
            );
            // The ear: a plump spindle nodding over.
            let dir = (lean * 2.2 + Vec3::Z).normalize();
            let shade = kit::jitter(rng, 0.07);
            kit::lathe(
                g,
                Mat::Hay,
                shade,
                top - Vec3::Z * 0.25,
                dir,
                &[
                    (0.12, 0.0),
                    (0.3, 0.35),
                    (0.3, 0.9),
                    (0.12, 1.35),
                    (0.0, 1.55),
                ],
                6,
            );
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
        kit::lathe(
            g,
            Mat::Hay,
            shade * 0.9,
            foot,
            axis,
            &[
                (0.0, 0.0),
                (0.62, 0.0),
                (0.5, 1.2),
                (0.36, 1.6),
                (0.48, 2.0),
                (0.7, 2.7),
                (0.45, 3.2),
                (0.0, 3.35),
            ],
            8,
        );
        kit::lathe(g, Mat::Bark, 1.0, foot, axis, &[(0.4, 1.5), (0.4, 1.68)], 8);
    }
}
