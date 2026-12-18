//! The tower-house headquarters (`hq=tower`; the spired castle is the default): a stone tower
//! house on the Z-plan of the old border castles. A square keep with two round towers on
//! diagonally opposite corners, so from the game's corner-on view one tower stands at each side
//! and the keep between them, as in the painting it replaces. The painting stands its towers
//! beside a gate that faces the viewer, which no real plan allows; here the gate is in the
//! keep's front wall, between the towers' feet.
//!
//! The keep is crowned by battlements on corbels. Set back behind them on the wall walk stands a
//! half-timbered hall under a red gable roof. The towers are corbelled out under red conical roofs,
//! each with the owner's banner. The hall's hearth smokes all the time. It keeps the settlement's
//! wares: crates, sacks and barrels wait by the gate.
use super::kit::{self, Frame, Gable, Hole, Slot, WALL};
use super::{Emit, Geo, Mat, Model, Rng};
use macroquad::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

// The keep, in model units around the node.
const X0: f32 = -6.4;
const X1: f32 = 5.8;
const Y0: f32 = -6.4;
const Y1: f32 = 5.8;
/// Top of the keep's stone walls, where the wall walk and the battlements start.
const STONE: f32 = 7.6;
/// How far the hall stands back from the keep's faces, behind the wall walk.
const INSET: f32 = 1.5;
const HALL_EAVE: f32 = 11.6;
/// The round towers: radius, wall top, cone height.
const TOWER_R: f32 = 2.9;
const TOWER_TOP: f32 = 13.0;
const CONE_H: f32 = 6.2;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x4E0D);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let front = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let side = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);

    // The keep: the gate in the front between the towers' feet, small windows and a slit in the
    // side.
    let (gate_u, gate_z, gate_w, gate_h) = (5.3, 0.75, 3.4, 5.3);
    let gate_hole = kit::arched_hole(gate_u, gate_z, gate_w, gate_h);
    let slit = Hole {
        u: (1.9, 2.4),
        z: (2.2, 4.4),
    };
    let low = Hole {
        u: (4.0, 5.8),
        z: (2.6, 4.6),
    };
    let high = [
        Hole {
            u: (1.5, 3.1),
            z: (4.9, 6.3),
        },
        Hole {
            u: (6.2, 7.8),
            z: (4.9, 6.3),
        },
    ];
    // The shield over the gate, kept clear of the corbels.
    let shield_at = (gate_u + gate_w * 0.5, STONE - 0.95);
    let badge = Hole {
        u: (shield_at.0 - 0.8, shield_at.0 + 0.8),
        z: (shield_at.1 - 0.9, STONE),
    };
    let side_holes = vec![slit, low, high[0], high[1]];
    // The back two walls, which the map never shows: high windows, and a postern at the rear.
    let back_holes = kit::back_wall(wide, high[0].z, None);
    let rear_holes = kit::back_wall(deep, high[0].z, Some(0.0));
    for (f, len, holes, extra) in [
        (&front, wide, vec![gate_hole], vec![badge]),
        (&side, deep, side_holes, vec![]),
        (&back, wide, back_holes.clone(), vec![]),
        (&rear, deep, rear_holes.clone(), vec![]),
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
        // Corbels keep clear of the openings with their frames and sills, and of the shield.
        let keep: Vec<Hole> = holes
            .iter()
            .map(|h| Hole {
                u: (h.u.0 - 0.5, h.u.1 + 0.5),
                z: (h.z.0, h.z.1 + 0.5),
            })
            .chain(extra)
            .collect();
        kit::battlements(
            &mut g,
            &mut rng,
            f,
            len,
            STONE,
            0.45,
            0.9,
            &keep,
            Mat::Limestone,
        );
    }
    gate(&mut g, &mut rng, &front, gate_u, gate_z, gate_w, gate_h);
    kit::dress(&mut g, &mut rng, &back, &back_holes, false);
    kit::dress(&mut g, &mut rng, &rear, &rear_holes, false);
    kit::steps(
        &mut g,
        &mut rng,
        &front,
        gate_u - 0.7,
        gate_u + gate_w + 0.7,
        2,
        gate_z * 0.5,
        0.85,
    );
    side.boxed(&mut g, Mat::Void, 1.0, slit.u, slit.z, (-0.45, -0.35), 0.0);
    side.boxed(
        &mut g,
        Mat::Limestone,
        1.0,
        (slit.u.0 - 0.3, slit.u.1 + 0.3),
        (slit.z.1, slit.z.1 + 0.4),
        (-0.2, 0.18),
        kit::BEVEL,
    );
    kit::window(
        &mut g,
        &mut rng,
        &side,
        low.u.0,
        low.z.0,
        low.u.1 - low.u.0,
        low.z.1 - low.z.0,
    );
    for h in high {
        kit::casement(&mut g, &side, h.u.0, h.z.0, h.u.1 - h.u.0, h.z.1 - h.z.0);
    }
    // A shield with the owner's colours over the gate.
    shield(&mut g, front.at(shield_at.0, shield_at.1, 0.0), Vec3::X);

    // The wall walk: flagstones inside the parapet, round the hall.
    kit::block(
        &mut g,
        Mat::Limestone,
        0.9,
        vec3(X0 + 0.1, Y0 + 0.1, STONE - 0.2),
        vec3(X1 - 0.1, Y1 - 0.1, STONE),
        0.0,
    );

    // The hall on the keep: plaster and oak framing, set back behind the battlements.
    let (hx0, hx1, hy0, hy1) = (X0 + INSET, X1 - INSET, Y0 + INSET, Y1 - INSET);
    let (hd, hw) = (hx1 - hx0, hy1 - hy0);
    let hfront = Frame::new(vec3(hx1, hy0, 0.0), Vec3::Y, Vec3::X);
    let hside = Frame::new(vec3(hx1, hy1, 0.0), -Vec3::X, Vec3::Y);
    let hback = Frame::new(vec3(hx0, hy1, 0.0), -Vec3::Y, -Vec3::X);
    let hrear = Frame::new(vec3(hx0, hy0, 0.0), Vec3::X, -Vec3::Y);
    let hz = (STONE, HALL_EAVE - 0.5);
    let fw = [
        Hole {
            u: (2.9, 4.5),
            z: (9.1, 10.6),
        },
        Hole {
            u: (5.8, 7.4),
            z: (9.1, 10.6),
        },
    ];
    let sw = [
        Hole {
            u: (1.2, 2.8),
            z: (9.1, 10.6),
        },
        Hole {
            u: (4.2, 5.8),
            z: (9.1, 10.6),
        },
    ];
    let hbw = kit::back_wall(hw, fw[0].z, None);
    let hrw = kit::back_wall(hd, fw[0].z, None);
    for (f, len, holes) in [
        (&hfront, hw, fw.to_vec()),
        (&hside, hd, sw.to_vec()),
        (&hback, hw, hbw.clone()),
        (&hrear, hd, hrw.clone()),
    ] {
        kit::plaster(&mut g, &mut rng, f, len, hz, &holes);
        kit::half_timber(&mut g, &mut rng, f, len, hz, &holes);
        f.boxed(
            &mut g,
            Mat::Oak,
            kit::jitter(&mut rng, 0.04),
            (-0.05, len + 0.05),
            (HALL_EAVE - 0.55, HALL_EAVE),
            (-WALL, 0.14),
            kit::BEVEL,
        );
    }
    for (f, holes) in [
        (&hfront, &fw[..]),
        (&hside, &sw[..]),
        (&hback, &hbw[..]),
        (&hrear, &hrw[..]),
    ] {
        for w in holes.iter() {
            kit::casement(&mut g, f, w.u.0, w.z.0, w.u.1 - w.u.0, w.z.1 - w.z.0);
        }
    }
    let roof = Gable {
        centre: vec2((hx0 + hx1) * 0.5, (hy0 + hy1) * 0.5),
        ridge: Vec3::X,
        half_len: hd * 0.5,
        half_span: hw * 0.5,
        eave: HALL_EAVE,
        tile: Mat::Tile,
    };
    roof.build(&mut g, &mut rng);
    roof.gable_end(&mut g, &mut rng, 1.0);
    roof.gable_end(&mut g, &mut rng, -1.0);
    let ridge = roof.ridge_z();
    let smoke = kit::chimney(
        &mut g,
        &mut rng,
        vec2(hx0 + 1.6, hy0 + 1.4),
        ridge - 2.4,
        ridge + 1.4,
        1.9,
        Mat::Limestone,
    );

    // The two towers on opposite corners. Their windows look out where the keep leaves them
    // free, front and back (the tower on the right is the left one mirrored across the view).
    let left = [
        (
            Slot {
                a: 0.4,
                w: 0.5,
                z: (2.2, 4.4),
            },
            false,
        ),
        (
            Slot {
                a: -0.05,
                w: 1.2,
                z: (8.4, 10.0),
            },
            true,
        ),
        (
            Slot {
                a: 0.95,
                w: 0.5,
                z: (11.1, 12.9),
            },
            false,
        ),
        // Slits out of the back, which the walk sees.
        (
            Slot {
                a: -1.3,
                w: 0.5,
                z: (5.4, 7.4),
            },
            false,
        ),
        (
            Slot {
                a: -1.95,
                w: 0.5,
                z: (10.6, 12.4),
            },
            false,
        ),
    ];
    for (c, flip) in [(vec3(X1, Y0, 0.0), false), (vec3(X0, Y1, 0.0), true)] {
        let slots: Vec<(Slot, bool)> = left
            .iter()
            .map(|&(s, arched)| {
                (
                    if flip {
                        Slot {
                            a: FRAC_PI_2 - s.a,
                            ..s
                        }
                    } else {
                        s
                    },
                    arched,
                )
            })
            .collect();
        tower(&mut g, &mut rng, c, &slots);
    }

    // Wares waiting by the gate, a flagged path to the steps, shrubs at the towers' feet.
    let path = front.at(gate_u + gate_w * 0.5, 0.0, 0.0);
    for k in 0..4 {
        let x = path.x + 1.7 + k as f32 * 0.95;
        for j in -1..=1 {
            if (k + j) % 4 == 3 && j != 0 {
                continue;
            }
            let y = path.y + j as f32 * 1.0 + rng.range(-0.12, 0.12);
            kit::block(
                &mut g,
                Mat::Limestone,
                kit::jitter(&mut rng, 0.07),
                vec3(x - 0.42, y - 0.45, 0.0),
                vec3(x + 0.42, y + 0.45, 0.14),
                0.08,
            );
        }
    }
    kit::crate_box(
        &mut g,
        &mut rng,
        vec3(X1 + 1.6, Y1 + 0.9, 0.0),
        vec3(1.0, 0.15, 0.0),
        2.1,
    );
    kit::crate_box(
        &mut g,
        &mut rng,
        vec3(X1 + 1.7, Y1 + 0.9, 2.1),
        vec3(1.0, -0.2, 0.0),
        1.8,
    );
    kit::sack(&mut g, &mut rng, vec3(X1 + 3.3, Y1 + 1.5, 0.0), 0.9, 1.8);
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(X1 + 1.3, Y0 + gate_u - 2.2, 0.0),
        0.95,
        2.3,
        Mat::Plank,
    );
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(X1 + 2.8, Y0 + gate_u - 1.9, 0.0),
        0.85,
        2.0,
        Mat::Plank,
    );
    kit::bush(&mut g, &mut rng, vec3(X1 + 2.6, Y0 - 1.0, 0.0), 1.0);
    kit::bush(&mut g, &mut rng, vec3(X0 - 1.2, Y1 + 2.4, 0.0), 1.1);

    Model {
        geo: g,
        emitters: vec![(Emit::Smoke, smoke)],
        ..Default::default()
    }
}

/// A round tower at `c`: coursed stone with its windows, a corbelled course under a red tiled
/// cone, and a banner on the point.
fn tower(g: &mut Geo, rng: &mut Rng, c: Vec3, slots: &[(Slot, bool)]) {
    let holes: Vec<Slot> = slots.iter().map(|s| s.0).collect();
    kit::round_wall(g, rng, c, TOWER_R, (0.0, TOWER_TOP), &holes, Mat::Limestone);
    for &(s, arched) in slots {
        kit::round_window(g, rng, c, TOWER_R, s, Mat::Limestone, arched);
    }
    kit::corbel_ring(g, rng, c, TOWER_R, TOWER_TOP, 0.45, 0.5, Mat::Limestone);
    let eave = c + Vec3::Z * (TOWER_TOP + 0.55);
    let point = kit::cone_roof(g, rng, Mat::Tile, eave, TOWER_R + 1.2, CONE_H, 0.75);
    kit::banner(
        g,
        point - Vec3::Z * 0.2,
        2.2,
        vec3(-1.0, 1.0, 0.0),
        3.0,
        1.6,
    );
}

/// The gate: two leaves of oak planks under a round head, studded and strapped with iron, in a
/// ring of dressed voussoirs. Leave [`kit::arched_hole`] open in the wall.
pub(super) fn gate(g: &mut Geo, rng: &mut Rng, f: &Frame, u0: f32, z0: f32, w: f32, h: f32) {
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
pub(super) fn shield(g: &mut Geo, at: Vec3, n: Vec3) {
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
