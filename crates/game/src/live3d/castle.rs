//! The headquarters is a spired castle inspired by the early settlement games.
//! The walls are pale dressed stone, and slender round turrets carry tall red cones.
//!
//! It is meant to look as if it grew over centuries rather than being drawn on a grid. A tall
//! hall under a steep red gable stands in the middle. Blocks of different heights crowd round
//! it: a low battlemented wing to the left, a middling one to the right, and a tall square tower
//! at the back with a turret rising from its roof. No two round towers match:
//! - the tallest and thinnest rises behind the hall;
//! - a stout one holds the left corner;
//! - a shorter one stands at the right;
//! - a slim one is engaged in the hall's back corner;
//! - a small turret is corbelled out high on the right wing.
//!
//! The gate faces the viewer in a small gatehouse under its own gable, flanked by two short
//! turrets with little cones.
mod ashlar;

use super::kit::{self, Frame, Gable, Hole, WALL};
use super::{Emit, Geo, Mat, Model, Rng};
use ashlar::End::Join;
use macroquad::prelude::*;
use std::f32::consts::PI;

const STONE: Mat = Mat::Ashlar;
/// The hall in the middle, and its eave.
const HALL: (Vec2, Vec2) = (vec2(-4.4, -3.6), vec2(2.6, 2.6));
const HALL_EAVE: f32 = 11.6;
/// The gatehouse before the hall's front, and its eave.
const GATE: (Vec2, Vec2) = (vec2(2.6, -2.6), vec2(6.8, 1.6));
const GATE_EAVE: f32 = 7.0;
const BARTIZAN: Vec3 = vec3(-1.7, 7.1, 0.0);

/// A round tower: where it stands, its radius, its wall, its cone, how far the cone's eave
/// reaches past the wall and the tiles' scale, and a banner pole (if any).
struct Tower {
    c: Vec3,
    r: f32,
    z: (f32, f32),
    cone: f32,
    over: f32,
    scale: f32,
    flag: Option<f32>,
    // Sill course and bearing in degrees from +x. Face out of the wing where
    // the foot of a tower is engaged in it.
    windows: &'static [(usize, i32)],
}

// The towers, no two alike.
const TOWERS: &[Tower] = &[
    // The tallest and slimmest, behind the hall.
    Tower {
        c: vec3(-6.6, -2.0, 0.0),
        r: 1.25,
        z: (0.0, 24.0),
        cone: 7.0,
        over: 0.45,
        scale: 0.42,
        flag: Some(1.1),
        windows: &[
            (3, 18),
            (5, 245),
            (7, 70),
            (9, 195),
            (11, 105),
            (13, 230),
            (15, 18),
            (17, 245),
            (19, 70),
            (21, 195),
            (23, 40),
        ],
    },
    // A stout one at the left corner.
    Tower {
        c: vec3(4.4, -8.0, 0.0),
        r: 1.6,
        z: (0.0, 19.0),
        cone: 5.8,
        over: 0.45,
        scale: 0.45,
        flag: Some(1.3),
        windows: &[
            (3, 55),
            (5, -70),
            (8, 40),
            (11, 230),
            (13, 18),
            (15, 245),
            (18, 70),
        ],
    },
    // A shorter one at the right.
    Tower {
        c: vec3(-7.6, 6.9, 0.0),
        r: 1.45,
        z: (0.0, 15.6),
        cone: 5.0,
        over: 0.5,
        scale: 0.45,
        flag: Some(1.3),
        windows: &[(3, 40), (5, 180), (7, 30), (9, 195), (11, 70), (13, 230)],
    },
    // A slim one engaged in the hall's back corner, rising well over its roof.
    Tower {
        c: vec3(HALL.0.x, HALL.1.y, 0.0),
        r: 1.05,
        z: (0.0, 20.6),
        cone: 5.0,
        over: 0.4,
        scale: 0.4,
        flag: None,
        windows: &[
            (3, 220),
            (8, 230),
            (14, 120),
            (16, 230),
            (18, 18),
            (20, 245),
        ],
    },
    // A small turret rising from the back tower's roof.
    Tower {
        c: vec3(-6.0, -6.0, 0.0),
        r: 0.8,
        z: (17.0, 20.2),
        cone: 3.6,
        over: 0.35,
        scale: 0.36,
        flag: None,
        windows: &[],
    },
    // The gate's two short turrets.
    Tower {
        c: vec3(GATE.1.x + 0.2, GATE.0.y - 0.45, 0.0),
        r: 0.8,
        z: (0.0, 8.6),
        cone: 3.0,
        over: 0.35,
        scale: 0.36,
        flag: None,
        windows: &[(3, 40), (5, 220)],
    },
    Tower {
        c: vec3(GATE.1.x + 0.2, GATE.1.y + 0.45, 0.0),
        r: 0.8,
        z: (0.0, 8.0),
        cone: 2.8,
        over: 0.35,
        scale: 0.36,
        flag: None,
        windows: &[(3, 20), (5, 140)],
    },
    // The bartizan on the right wing.
    Tower {
        c: BARTIZAN,
        r: 0.75,
        z: (8.2, 13.2),
        cone: 3.2,
        over: 0.35,
        scale: 0.36,
        flag: None,
        windows: &[(2, 45)],
    },
];

pub fn model(large: bool) -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0xCA57);

    // Arrow loops by course, on the four faces (+x, +y, -x, -y). Keep
    // them on the exposed stretches between the engaged towers and corners.
    block(
        &mut g,
        &mut rng,
        vec2(-2.4, -9.2),
        vec2(4.0, -3.6),
        7.6,
        [&[(3.6, 4)], &[], &[], &[(2.6, 4)]],
    );
    block(
        &mut g,
        &mut rng,
        vec2(-8.4, 2.6),
        vec2(-2.2, 6.6),
        9.6,
        [&[(1.6, 5)], &[(2.0, 4)], &[(1.85, 5)], &[]],
    );
    block(
        &mut g,
        &mut rng,
        vec2(-9.0, -9.0),
        vec2(-4.6, -4.6),
        17.0,
        [
            &[(1.9, 10), (1.9, 15)],
            &[(1.9, 6), (1.9, 12)],
            &[(1.9, 8), (1.9, 14)],
            &[(1.9, 4), (1.9, 11)],
        ],
    );
    let smoke = kit::chimney(&mut g, &mut rng, vec2(-6.8, 3.8), 9.4, 12.4, 1.3, STONE);

    // The hall: tall plain walls, arched windows in the gable end to the right, a steep red
    // roof with stone gables.
    hall(&mut g, &mut rng, large);

    // The gatehouse before the hall, the gate in its front under the owner's shield.
    gatehouse(&mut g, &mut rng, large);

    for t in TOWERS {
        turret(&mut g, &mut rng, t);
    }
    // A bartizan corbelled out high on the right wing's front corner: it starts in mid-air on a
    // stepped stone cone.
    kit::lathe(
        &mut g,
        STONE,
        0.95,
        BARTIZAN + Vec3::Z * 7.0,
        Vec3::Z,
        &[
            (0.0, 0.0),
            (0.3, 0.1),
            (0.55, 0.6),
            (0.68, 1.0),
            (0.75, 1.2),
            (0.0, 1.2),
        ],
        16,
    );
    kit::bush(&mut g, &mut rng, vec3(7.4, 3.4, 0.0), 1.0);
    kit::bush(&mut g, &mut rng, vec3(5.8, -4.8, 0.0), 0.9);
    kit::bush(&mut g, &mut rng, vec3(-0.6, 7.4, 0.0), 0.8);

    Model {
        geo: g,
        emitters: vec![(Emit::Smoke, smoke)],
        ..Default::default()
    }
}

/// A wing or square tower under a battlemented flat roof.
fn block(g: &mut Geo, rng: &mut Rng, lo: Vec2, hi: Vec2, top: f32, slits: [&[(f32, usize)]; 4]) {
    let count = (top / kit::COURSE).round() as usize;
    let levels: Vec<_> = (0..=count).map(|k| top * k as f32 / count as f32).collect();
    let (deep, wide) = (hi.x - lo.x, hi.y - lo.y);
    let faces = [
        (Frame::new(vec3(hi.x, lo.y, 0.0), Vec3::Y, Vec3::X), wide),
        (Frame::new(vec3(hi.x, hi.y, 0.0), -Vec3::X, Vec3::Y), deep),
        (Frame::new(vec3(lo.x, hi.y, 0.0), -Vec3::Y, -Vec3::X), wide),
        (Frame::new(vec3(lo.x, lo.y, 0.0), Vec3::X, -Vec3::Y), deep),
    ];
    for ((f, len), slots) in faces.iter().zip(slits) {
        let holes: Vec<_> = slots
            .iter()
            .map(|&(u, row)| Hole {
                u: (u - 0.2, u + 0.7),
                z: (levels[row], levels[row + 2]),
            })
            .collect();
        ashlar::wall(g, rng, f, ashlar::ends(f, *len), &levels, &holes);
        ashlar::battlements(g, rng, f, *len, top, &holes);
        for h in holes {
            ashlar::loop_window(g, f, h);
        }
    }
    kit::block(
        g,
        STONE,
        0.88,
        vec3(lo.x + 0.1, lo.y + 0.1, top - 0.2),
        vec3(hi.x - 0.1, hi.y - 0.1, top),
        0.0,
    );
}

/// Lay twice as many tiles in each direction on the enlarged castle. Build
/// around the eave so the ridge and stone gables still meet at the same pitch.
fn tiled_roof(g: &mut Geo, rng: &mut Rng, roof: &Gable, large: bool) {
    if !large {
        return roof.build(g, rng);
    }
    let first = g.vertices.len();
    let pivot = roof.centre.extend(roof.eave);
    Gable {
        half_span: roof.half_span * 2.0,
        half_len: roof.half_len * 2.0,
        ..*roof
    }
    .build(g, rng);
    for v in &mut g.vertices[first..] {
        v.position = pivot + (v.position - pivot) * 0.5;
    }
}

/// The hall: tall walls, arched windows in its gable end to the right, a steep red gable roof
/// (ridge along y) with stepped stone gables.
fn hall(g: &mut Geo, rng: &mut Rng, large: bool) {
    let (lo, hi) = HALL;
    let (deep, wide) = (hi.x - lo.x, hi.y - lo.y);
    let front = Frame::new(vec3(hi.x, lo.y, 0.0), Vec3::Y, Vec3::X);
    let side = Frame::new(vec3(hi.x, hi.y, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(lo.x, hi.y, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(lo.x, lo.y, 0.0), Vec3::X, -Vec3::Y);
    // Place the beds at the sills and crowns. The first light keeps its
    // original clear opening (1.1 by 2.3). The second fits against the wing.
    let beds = [
        0., 0.92, 1.84, 2.76, 3.68, 4.6, 5.52, 6.44, 7.35, 8.4, 9.32, 10.24, 11.15,
    ];
    let tall = |u| [Hole { u, z: (4.6, 7.35) }, Hole { u, z: (8.4, 11.15) }];
    let [lower, upper] = tall((1.45, 3.45));
    let [near_wing, above] = tall((3.45, 4.76));
    let side_w = [lower, near_wing, upper, above];
    let front_w = [
        Hole {
            u: (0.0, 1.0),
            z: (4.6, 6.44),
        },
        Hole {
            u: (2.20, 3.90),
            z: (9.32, 11.15),
        },
    ];
    let back_w = tall((wide * 0.5 - 1., wide * 0.5 + 1.));
    let rear_w = tall((deep * 0.5 - 1., deep * 0.5 + 1.));
    for (f, len, holes) in [
        (&front, wide, &front_w[..]),
        (&side, deep, &side_w[..]),
        (&back, wide, &back_w[..]),
        (&rear, deep, &rear_w[..]),
    ] {
        let ends = ashlar::ends(f, len);
        // The low wing meets the hall at this corner. Only the courses
        // above its roof turn the corner into the rear wall.
        let mut lower_ends = ends;
        if f.n == Vec3::X {
            lower_ends[0] = Join(0.);
        } else if f.n == -Vec3::Y {
            lower_ends[1] = Join(deep - WALL);
        }
        ashlar::wall(
            g,
            rng,
            f,
            lower_ends,
            &beds[..=8],
            &holes[..holes.len() / 2],
        );
        ashlar::wall(g, rng, f, ends, &beds[8..], &holes[holes.len() / 2..]);
        f.boxed(
            g,
            STONE,
            1.04,
            (-0.15, len + 0.15),
            (11.15, HALL_EAVE),
            (-WALL, 0.3),
            kit::BEVEL,
        );
    }
    for (i, &h) in side_w.iter().enumerate() {
        let width = if i % 2 == 0 { 1.1 } else { 0.67 };
        arched_window(g, rng, &side, h, width, large && i == 0);
    }
    for (f, windows) in [(&back, back_w), (&rear, rear_w)] {
        for h in windows {
            arched_window(g, rng, f, h, 1.1, false);
        }
    }
    arched_window(g, rng, &front, front_w[0], 0.48, false);
    arched_window(g, rng, &front, front_w[1], 0.9, false);
    let roof = Gable {
        centre: (lo + hi) * 0.5,
        ridge: Vec3::Y,
        half_len: wide * 0.5,
        half_span: deep * 0.5,
        eave: HALL_EAVE,
        tile: Mat::Tile,
    };
    tiled_roof(g, rng, &roof, large);
    for (end, y) in [(1.0f32, hi.y), (-1.0, lo.y)] {
        let base = vec3(roof.centre.x, y, roof.eave);
        kit::stepped_gable(
            g,
            STONE,
            base,
            Vec3::X,
            Vec3::Y * end,
            roof.half_span,
            roof.rise(),
            0.6,
        );
    }
    // A round window high in the gable to the right.
    let o = vec3(roof.centre.x, hi.y + 0.12, HALL_EAVE + roof.rise() * 0.35);
    kit::lathe(
        g,
        Mat::Void,
        1.0,
        o - Vec3::Y * 0.1,
        Vec3::Y,
        &[(0.0, 0.0), (0.55, 0.0), (0.55, 0.05), (0.0, 0.05)],
        14,
    );
    kit::lathe(
        g,
        STONE,
        1.0,
        o - Vec3::Y * 0.12,
        Vec3::Y,
        &[(0.55, 0.0), (0.85, 0.0), (0.85, 0.22), (0.55, 0.22)],
        14,
    );
}

/// The gatehouse before the hall: walls round three sides, the gate in its front under the
/// shield, and a red gable over it with a stepped stone front.
fn gatehouse(g: &mut Geo, rng: &mut Rng, large: bool) {
    let (lo, hi) = GATE;
    let (gd, gw) = (hi.x - lo.x, hi.y - lo.y);
    let gf = Frame::new(vec3(hi.x, lo.y, 0.0), Vec3::Y, Vec3::X);
    let gs = Frame::new(vec3(hi.x, hi.y, 0.0), -Vec3::X, Vec3::Y);
    let gr = Frame::new(vec3(lo.x, lo.y, 0.0), Vec3::X, -Vec3::Y);
    let (gate_u, gate_z, gate_w, gate_h) = (0.75, 0.7, 2.7, 4.6);
    let gh = kit::arched_hole(gate_u, gate_z, gate_w, gate_h);
    let gwin = Hole {
        u: (1.2, 2.3),
        z: (3.96, 5.8),
    };
    // A single gate arch spans between the turrets. Its shoulders finish
    // under the shield. The flanks return straight into the hall.
    ashlar::wall(
        g,
        rng,
        &gf,
        ashlar::ends(&gf, gw),
        &[0., gate_z, gh.z.1, 6.5],
        &[gh],
    );
    let beds = [0., 0.99, 1.98, 2.97, 3.96, 4.88, 5.8, 6.5];
    for f in [&gs, &gr] {
        ashlar::wall(g, rng, f, ashlar::ends(f, gd), &beds, &[gwin]);
        ashlar::loop_window(g, f, gwin);
    }
    for (f, len) in [(&gf, gw), (&gs, gd), (&gr, gd)] {
        f.boxed(
            g,
            STONE,
            1.04,
            (-0.15, len + 0.15),
            (GATE_EAVE - 0.5, GATE_EAVE),
            (-WALL, 0.3),
            kit::BEVEL,
        );
    }
    gate(g, rng, &gf, gate_u, gate_z, gate_w, gate_h);
    kit::steps(
        g,
        rng,
        &gf,
        gate_u - 0.5,
        gate_u + gate_w + 0.5,
        2,
        gate_z * 0.5,
        0.8,
    );
    shield(
        g,
        gf.at(gate_u + gate_w * 0.5, gate_z + gate_h + 1.0, 0.2),
        Vec3::X,
    );
    let roof = Gable {
        centre: vec2(lo.x + gd * 0.5 - 0.3, (lo.y + hi.y) * 0.5),
        ridge: Vec3::X,
        half_len: gd * 0.5 + 0.3,
        half_span: gw * 0.5,
        eave: GATE_EAVE,
        tile: Mat::Tile,
    };
    tiled_roof(g, rng, &roof, large);
    let base = vec3(roof.centre.x + roof.half_len, roof.centre.y, roof.eave);
    kit::stepped_gable(
        g,
        STONE,
        base,
        Vec3::Y,
        Vec3::X,
        roof.half_span,
        roof.rise(),
        0.6,
    );
}

/// A coursed drum with arched slits, a corbelled course, a red cone and maybe a banner.
fn turret(g: &mut Geo, rng: &mut Rng, t: &Tower) {
    ashlar::drum(g, rng, t);
    let c = vec3(t.c.x, t.c.y, 0.0);
    kit::corbel_ring(
        g,
        rng,
        c,
        t.r,
        t.z.1,
        (t.r * 0.2).clamp(0.2, 0.35),
        0.45,
        STONE,
    );
    let point = kit::cone_roof(
        g,
        rng,
        Mat::Tile,
        c + Vec3::Z * (t.z.1 + 0.5),
        t.r + t.over,
        t.cone,
        t.scale,
    );
    if let Some(h) = t.flag {
        kit::banner(
            g,
            point - Vec3::Z * 0.2,
            h,
            vec3(-1.0, 1.0, 0.0),
            2.0 + t.r * 0.2,
            1.1,
        );
    }
}

/// A tall window under a stone arch, open where the resident stands.
fn arched_window(g: &mut Geo, rng: &mut Rng, f: &Frame, opening: Hole, w: f32, occupied: bool) {
    let (a, b) = opening.u;
    let (u0, z0) = (a + ((b - a) - w) * 0.5, opening.z.0);
    let r = w * 0.5;
    let spring = opening.z.1 - (b - a) * 0.5;
    let h = spring + r - z0;
    kit::room(g, f, u0, z0, w, h);
    if occupied {
        // enlarge_hq scales the eye position and keeps the person their usual size.
        g.station = Some(kit::Station {
            at: f.at(u0 + r, z0 + h * 0.5 - crate::walk::EYE, -0.5),
            outward: f.n,
        });
    } else {
        f.boxed(
            g,
            Mat::DarkWood,
            1.0,
            (u0 + r - 0.07, u0 + r + 0.07),
            (z0, spring + r - 0.05),
            (-0.42, -0.34),
            0.0,
        );
    }
    ashlar::arch(g, rng, f, opening, w, STONE);
    f.boxed(
        g,
        STONE,
        1.05,
        opening.u,
        (z0 - 0.35, z0),
        (-0.5, 0.35),
        kit::BEVEL,
    );
}

/// The gate: two leaves of oak planks under a round head, studded and strapped with iron, in a
/// ring of dressed voussoirs. Leave [`kit::arched_hole`] open in the wall.
fn gate(g: &mut Geo, rng: &mut Rng, f: &Frame, u0: f32, z0: f32, w: f32, h: f32) {
    let r = w * 0.5;
    let uc = u0 + r;
    let spring = z0 + h - r;
    let crown = |u: f32| spring + (r * r - (u - uc) * (u - uc)).max(0.0).sqrt();
    f.boxed(
        g,
        Mat::Void,
        1.0,
        (u0, u0 + w),
        (z0, spring + r),
        (-0.5, -0.46),
        0.0,
    );
    let planks = 6;
    let pw = w / planks as f32;
    for i in 0..planks {
        let a = u0 + i as f32 * pw;
        let top = crown(a + pw * 0.5) - 0.04;
        let gap = if i == planks / 2 - 1 { 0.07 } else { 0.03 };
        f.boxed(
            g,
            Mat::Plank,
            kit::jitter(rng, 0.08) * 0.92,
            (a + 0.03, a + pw - gap),
            (z0, top),
            (-0.42, -0.28),
            0.04,
        );
    }
    for zz in [z0 + 0.8, z0 + 2.4, spring - 0.1] {
        for (a, b) in [(u0 + 0.12, uc - 0.08), (uc + 0.08, u0 + w - 0.12)] {
            f.boxed(
                g,
                Mat::Iron,
                1.0,
                (a, b),
                (zz, zz + 0.2),
                (-0.28, -0.2),
                0.03,
            );
            let n = 3;
            for k in 0..n {
                let u = a + 0.25 + (b - a - 0.5) * k as f32 / (n - 1) as f32;
                f.boxed(
                    g,
                    Mat::Iron,
                    1.1,
                    (u - 0.09, u + 0.09),
                    (zz + 0.01, zz + 0.19),
                    (-0.2, -0.13),
                    0.03,
                );
            }
        }
    }
    for u in [uc - 0.45, uc + 0.45] {
        kit::lathe(
            g,
            Mat::Iron,
            1.0,
            f.at(u, z0 + h * 0.42, -0.22),
            f.n,
            &[(0.2, 0.0), (0.2, 0.08), (0.13, 0.08), (0.13, 0.0)],
            10,
        );
    }
    ashlar::arch(g, rng, f, kit::arched_hole(u0, z0, w, h), w, Mat::Limestone);
}

/// A heater shield on the wall at `at` (its middle), facing `n`: the owner's blue with a gold
/// band across it, on a thick stone tablet.
fn shield(g: &mut Geo, at: Vec3, n: Vec3) {
    let t = Vec3::Z.cross(n).normalize();
    let (w, h) = (1.3, 1.5);
    let outline = |inset: f32| -> Vec<Vec3> {
        let (w, h) = (w - inset, h - inset);
        let mut ps = vec![
            at + t * (-w * 0.5) + Vec3::Z * (h * 0.5),
            at + t * (w * 0.5) + Vec3::Z * (h * 0.5),
        ];
        let steps = 6;
        for k in 0..=steps {
            let a = k as f32 / steps as f32 * PI * 0.5;
            ps.push(at + t * (w * 0.5 * a.cos()) + Vec3::Z * (h * 0.5 - h * a.sin()));
        }
        for k in 1..steps {
            let a = PI * 0.5 - k as f32 / steps as f32 * PI * 0.5;
            ps.push(at + t * (-w * 0.5 * a.cos()) + Vec3::Z * (h * 0.5 - h * a.sin()));
        }
        ps
    };
    // Each layer a slab: its face, and its edge round to the layer behind.
    for (inset, d0, d1, mat) in [
        (0.0, 0.0, 0.18, Mat::Limestone),
        (0.22, 0.18, 0.28, Mat::Banner),
    ] {
        g.next_part();
        let ps = outline(inset);
        let c = at + n * d1;
        for i in 0..ps.len() {
            let (a, b) = (ps[i], ps[(i + 1) % ps.len()]);
            g.face(
                mat,
                1.0,
                n,
                &[c, b + n * d1, a + n * d1],
                &[vec2(0.0, 0.0); 3],
            );
            let out = (b - a).cross(n).normalize_or_zero();
            let out = if out.dot(a - at) < 0.0 { -out } else { out };
            g.face(
                mat,
                0.92,
                out,
                &[a + n * d0, b + n * d0, b + n * d1, a + n * d1],
                &[vec2(0.0, 0.0); 4],
            );
        }
    }
    kit::cuboid(
        g,
        Mat::Gold,
        1.0,
        at + n * 0.27 - t * 0.5 + Vec3::Z * 0.05,
        t * 1.0,
        Vec3::Z * 0.28,
        n * 0.06,
        0.02,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_enlarged_lower_arch_has_a_resident() {
        assert!(model(false).geo.station.is_none());
        let station = model(true).geo.station.expect("open lower hall window");
        let eyes = station.at + Vec3::Z * crate::walk::EYE;
        assert!(eyes.abs_diff_eq(vec3(0.15, 2.1, 5.75), 1e-5));
        assert_eq!(station.outward, Vec3::Y);
    }
}
