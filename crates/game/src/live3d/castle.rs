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
use super::kit::{self, Frame, Gable, Hole, Slot, WALL};
use super::{Emit, Geo, Mat, Model, Rng};
use macroquad::prelude::*;
use std::f32::consts::{FRAC_PI_4, PI};

const STONE: Mat = Mat::Ashlar;
/// The hall in the middle, and its eave.
const HALL: (Vec2, Vec2) = (vec2(-4.4, -3.6), vec2(2.6, 2.6));
const HALL_EAVE: f32 = 11.6;
/// The gatehouse before the hall's front, and its eave.
const GATE: (Vec2, Vec2) = (vec2(2.6, -2.6), vec2(6.8, 1.6));
const GATE_EAVE: f32 = 7.0;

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
}

pub fn model(large: bool) -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0xCA57);
    let slit = |u: f32, z: f32| Hole {
        u: (u, u + 0.5),
        z: (z, z + 1.9),
    };

    // The blocks round the hall, each its own height: a low wing to the left, a middling one to
    // the right, and a tall square tower at the back. Holes run front, side, back, rear.
    block(
        &mut g,
        &mut rng,
        vec2(-2.4, -9.2),
        vec2(4.0, -3.6),
        7.6,
        [vec![slit(2.4, 3.4)], vec![], vec![], vec![slit(2.6, 3.4)]],
        false,
    );
    block(
        &mut g,
        &mut rng,
        vec2(-8.4, 2.6),
        vec2(-2.2, 6.6),
        9.6,
        [
            vec![slit(1.6, 4.6)],
            vec![slit(2.0, 3.6), slit(5.0, 6.2)],
            vec![slit(1.7, 4.2)],
            vec![],
        ],
        false,
    );
    block(
        &mut g,
        &mut rng,
        vec2(-9.0, -9.0),
        vec2(-4.6, -4.6),
        17.0,
        [
            vec![slit(1.9, 9.0), slit(1.9, 13.4)],
            vec![slit(1.9, 5.0), slit(1.9, 11.0)],
            vec![slit(1.9, 7.0), slit(1.9, 12.4)],
            vec![slit(1.9, 4.0), slit(1.9, 10.0)],
        ],
        true,
    );
    let smoke = kit::chimney(&mut g, &mut rng, vec2(-6.8, 3.8), 9.4, 12.4, 1.3, STONE);

    // The hall: tall plain walls, arched windows in the gable end to the right, a steep red
    // roof with stone gables.
    hall(&mut g, &mut rng, large);

    // The gatehouse before the hall, the gate in its front under the owner's shield.
    gatehouse(&mut g, &mut rng, large);

    // The towers, no two alike.
    let face = FRAC_PI_4;
    let towers = [
        // The tallest and slimmest, behind the hall.
        Tower {
            c: vec3(-6.6, -2.0, 0.0),
            r: 1.25,
            z: (0.0, 24.0),
            cone: 7.0,
            over: 0.45,
            scale: 0.42,
            flag: Some(1.1),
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
        },
        Tower {
            c: vec3(GATE.1.x + 0.2, GATE.1.y + 0.45, 0.0),
            r: 0.8,
            z: (0.0, 8.0),
            cone: 2.8,
            over: 0.35,
            scale: 0.36,
            flag: None,
        },
    ];
    for (i, t) in towers.iter().enumerate() {
        // Slits up the faces that show, a few per tower and staggered round it.
        let lo = t.z.0 + 2.6;
        let mut slots = Vec::new();
        let mut z = lo;
        let mut k = 0;
        while z + 1.6 < t.z.1 - 1.0 {
            slots.push(Slot {
                a: face + [-0.5, 0.45, -0.1][(i + k) % 3],
                w: 0.45,
                z: (z, z + 1.6),
            });
            // And round the back, which the walk sees, between the front ones.
            if z + 3.4 < t.z.1 - 1.0 {
                slots.push(Slot {
                    a: face + PI + [0.4, -0.55, 0.1][(i + k) % 3],
                    w: 0.45,
                    z: (z + 1.8, z + 3.4),
                });
            }
            z += 3.6 + (i % 2) as f32 * 0.8;
            k += 1;
        }
        turret(&mut g, &mut rng, t, &slots);
    }
    // A bartizan corbelled out high on the right wing's front corner: it starts in mid-air on a
    // stepped stone cone.
    let bz = vec3(-1.7, 7.1, 0.0);
    kit::lathe(
        &mut g,
        STONE,
        0.95,
        bz + Vec3::Z * 7.0,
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
    let b = Tower {
        c: bz,
        r: 0.75,
        z: (8.2, 13.2),
        cone: 3.2,
        over: 0.35,
        scale: 0.36,
        flag: None,
    };
    turret(
        &mut g,
        &mut rng,
        &b,
        &[Slot {
            a: face,
            w: 0.4,
            z: (9.8, 11.2),
        }],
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

/// A battlemented stone block from `lo` to `hi`, `top` high: coursed walls with `holes` in its
/// front (+x), side (+y), back and rear faces, a flat roof inside the parapet, and quoins when
/// `quoined` (the tall tower).
fn block(
    g: &mut Geo,
    rng: &mut Rng,
    lo: Vec2,
    hi: Vec2,
    top: f32,
    holes: [Vec<Hole>; 4],
    quoined: bool,
) {
    let (deep, wide) = (hi.x - lo.x, hi.y - lo.y);
    let faces = [
        (Frame::new(vec3(hi.x, lo.y, 0.0), Vec3::Y, Vec3::X), wide),
        (Frame::new(vec3(hi.x, hi.y, 0.0), -Vec3::X, Vec3::Y), deep),
        (Frame::new(vec3(lo.x, hi.y, 0.0), -Vec3::Y, -Vec3::X), wide),
        (Frame::new(vec3(lo.x, lo.y, 0.0), Vec3::X, -Vec3::Y), deep),
    ];
    for ((f, len), holes) in faces.iter().zip(&holes) {
        kit::masonry(g, rng, f, *len, (0.0, top), holes, STONE);
        if quoined {
            kit::quoins(g, rng, f, *len, (0.0, top), holes, STONE);
        }
        let keep: Vec<Hole> = holes
            .iter()
            .map(|h| Hole {
                u: (h.u.0 - 0.4, h.u.1 + 0.4),
                z: (h.z.0, h.z.1 + 0.4),
            })
            .collect();
        kit::battlements(g, rng, f, *len, top, 0.35, 0.8, &keep, STONE);
        for h in holes {
            f.boxed(g, Mat::Interior, 1.0, h.u, h.z, (-0.45, -0.35), 0.0);
            f.boxed(
                g,
                STONE,
                1.0,
                (h.u.0 - 0.3, h.u.1 + 0.3),
                (h.z.1, h.z.1 + 0.4),
                (-0.2, 0.18),
                kit::BEVEL,
            );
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
    // Windows: two tall ones in the gable end, a small one high in the front over the gatehouse.
    let (ww, wh) = (1.1, 2.3);
    let side_w = [
        kit::arched_hole(1.9, 4.6, ww, wh),
        kit::arched_hole(4.2, 4.6, ww, wh),
        kit::arched_hole(1.9, 8.4, ww, wh),
        kit::arched_hole(4.2, 8.4, ww, wh),
    ];
    let front_w = [
        kit::arched_hole(0.3, 5.6, 0.7, 1.4),
        kit::arched_hole(2.6, 9.2, 0.9, 1.3),
    ];
    // Round the back, which the map never shows, the same tall windows on both floors.
    let tall = |len: f32| -> Vec<Hole> {
        kit::back_wall(len, (4.6, 4.6 + wh), None)
            .iter()
            .flat_map(|h| {
                let u = (h.u.0 + h.u.1 - ww) * 0.5;
                [
                    kit::arched_hole(u, 4.6, ww, wh),
                    kit::arched_hole(u, 8.4, ww, wh),
                ]
            })
            .collect()
    };
    let (back_w, rear_w) = (tall(wide), tall(deep));
    for (f, len, holes) in [
        (&front, wide, front_w.to_vec()),
        (&side, deep, side_w.to_vec()),
        (&back, wide, back_w.clone()),
        (&rear, deep, rear_w.clone()),
    ] {
        kit::masonry(g, rng, f, len, (0.0, HALL_EAVE - 0.5), &holes, STONE);
        kit::quoins(g, rng, f, len, (0.0, HALL_EAVE - 0.5), &holes, STONE);
        f.boxed(
            g,
            STONE,
            1.04,
            (-0.15, len + 0.15),
            (HALL_EAVE - 0.55, HALL_EAVE),
            (-WALL, 0.3),
            kit::BEVEL,
        );
    }
    for (f, holes, street) in [
        (&side, &side_w[..], true),
        (&back, &back_w[..], false),
        (&rear, &rear_w[..], false),
    ] {
        for (i, h) in holes.iter().enumerate() {
            // The street-facing lower window is wide enough for a resident
            // once the hall is enlarged. Leave that one open across the face.
            let occupied = large && street && i == 0;
            arched_window(g, rng, f, h.u.0 + 0.55, h.z.0, vec2(ww, wh), occupied);
        }
    }
    arched_window(g, rng, &front, 0.3, 5.6, vec2(0.7, 1.4), false);
    arched_window(g, rng, &front, 2.6, 9.2, vec2(0.9, 1.3), false);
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
        u: (1.4, 2.1),
        z: (4.4, 5.8),
    };
    for (f, len, holes) in [
        (&gf, gw, vec![gh]),
        (&gs, gd, vec![gwin]),
        (&gr, gd, vec![gwin]),
    ] {
        kit::masonry(g, rng, f, len, (0.0, GATE_EAVE - 0.5), &holes, STONE);
        kit::quoins(g, rng, f, len, (0.0, GATE_EAVE - 0.5), &holes, STONE);
        f.boxed(
            g,
            STONE,
            1.04,
            (-0.15, len + 0.15),
            (GATE_EAVE - 0.55, GATE_EAVE),
            (-WALL, 0.3),
            kit::BEVEL,
        );
    }
    for f in [&gs, &gr] {
        f.boxed(g, Mat::Interior, 1.0, gwin.u, gwin.z, (-0.45, -0.35), 0.0);
        f.boxed(
            g,
            STONE,
            1.0,
            (gwin.u.0 - 0.3, gwin.u.1 + 0.3),
            (gwin.z.1, gwin.z.1 + 0.4),
            (-0.2, 0.18),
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

/// A round tower: coursed pale stone with slit windows in `slots`, a corbelled course, a red
/// cone and maybe a banner.
fn turret(g: &mut Geo, rng: &mut Rng, t: &Tower, slots: &[Slot]) {
    kit::round_wall(g, rng, t.c, t.r, t.z, slots, STONE);
    for &s in slots {
        kit::round_window(g, rng, t.c, t.r, s, STONE, true);
    }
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
fn arched_window(
    g: &mut Geo,
    rng: &mut Rng,
    f: &Frame,
    u0: f32,
    z0: f32,
    size: Vec2,
    occupied: bool,
) {
    let (w, h) = (size.x, size.y);
    let r = w * 0.5;
    let spring = z0 + h - r;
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
    kit::arch_ring(g, rng, f, u0, z0, w, h, STONE);
    f.boxed(
        g,
        STONE,
        1.05,
        (u0 - 0.6, u0 + w + 0.6),
        (z0 - 0.35, z0),
        (-0.1, 0.35),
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
    kit::arch_ring(g, rng, f, u0, z0, w, h, Mat::Limestone);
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
