//! The hunter's lodge: a plank cabin on a stone footing under a tiled gable roof, its gable to the
//! front-left with the door and a pair of antlers mounted on a shield high in the gable, and a
//! stone chimney, as in the painting it replaces.
//!
//! What it shows follows what it does (hunts game for meat): a great pair of antlers over the
//! door, a pelt stretched to dry on a frame, the bow and a quiver of arrows leaning by the door,
//! the pine wood it hunts in behind, and a lantern for coming home after dark.
use super::kit::{self, DOOR_H, DOOR_W, Frame, Gable, Hole, WALL};
use super::{Emit, Geo, Mat, Model, Rng, sweep};
use macroquad::prelude::*;
use std::f32::consts::PI;

// The cabin, in model units around the node: the ridge runs along x, the gable faces +x.
const X0: f32 = -6.0;
const X1: f32 = 2.4;
const Y0: f32 = -5.4;
const Y1: f32 = 3.0;
const EAVE: f32 = 6.6;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x4E27);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let front = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let side = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);

    let (door_u, door_z) = (4.6, 0.7);
    let door = Hole {
        u: (door_u - 0.32, door_u + DOOR_W + 0.32),
        z: (0.0, door_z + DOOR_H + 0.42),
    };
    let window = Hole {
        u: (1.2, 3.0),
        z: (2.8, 4.6),
    };
    let footing = 1.1;
    // The back two walls, which the map never shows: the walk goes round.
    let back_holes = kit::back_wall(wide, (2.8, 4.6), None);
    let rear_holes = kit::back_wall(deep, (2.8, 4.6), Some(0.0));
    for (f, len, holes) in [
        (&front, wide, vec![window, door]),
        (&side, deep, vec![]),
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
        kit::boards(
            &mut g,
            &mut rng,
            f,
            len,
            (footing, EAVE - 0.5),
            &holes,
            Mat::Plank,
        );
        // Corner posts and a wall plate.
        for u in [-0.05, len - 0.55] {
            f.boxed(
                &mut g,
                Mat::Oak,
                kit::jitter(&mut rng, 0.05),
                (u, u + 0.6),
                (footing, EAVE - 0.5),
                (-WALL, 0.22),
                kit::BEVEL,
            );
        }
        f.boxed(
            &mut g,
            Mat::Oak,
            kit::jitter(&mut rng, 0.04),
            (-0.05, len + 0.05),
            (EAVE - 0.55, EAVE),
            (-WALL, 0.2),
            kit::BEVEL,
        );
    }
    kit::dress(&mut g, &mut rng, &back, &back_holes, true);
    kit::dress(&mut g, &mut rng, &rear, &rear_holes, true);
    kit::window(
        &mut g,
        &mut rng,
        &front,
        window.u.0,
        window.z.0,
        window.u.1 - window.u.0,
        window.z.1 - window.z.0,
    );
    kit::door(&mut g, &mut rng, &front, door_u, door_z, DOOR_W, DOOR_H);
    kit::steps(
        &mut g,
        &mut rng,
        &front,
        door_u - 0.6,
        door_u + DOOR_W + 0.6,
        1,
        door_z,
        0.9,
    );

    let roof = Gable {
        centre: vec2((X0 + X1) * 0.5, (Y0 + Y1) * 0.5),
        ridge: Vec3::X,
        half_len: deep * 0.5,
        half_span: wide * 0.5,
        eave: EAVE,
        tile: Mat::Tile,
    };
    roof.build(&mut g, &mut rng);
    // Plank gables, like the walls.
    for (f, end) in [(&front, 1.0f32), (&back, -1.0)] {
        let rise = roof.rise();
        let n = (wide / 0.95).round() as usize;
        let bw = wide / n as f32;
        for i in 0..n {
            let mid = (i as f32 + 0.5) * bw;
            let h = rise * (1.0 - ((mid - wide * 0.5).abs() / (wide * 0.5))) - 0.1;
            if h > 0.2 {
                f.boxed(
                    &mut g,
                    Mat::Plank,
                    kit::jitter(&mut rng, 0.09),
                    (i as f32 * bw + 0.04, (i + 1) as f32 * bw - 0.04),
                    (EAVE, EAVE + h),
                    (-WALL, 0.05),
                    0.06,
                );
            }
        }
        let _ = end;
    }
    let ridge = roof.ridge_z();
    let smoke = kit::chimney(
        &mut g,
        &mut rng,
        vec2(X0 + 2.0, Y1 - 1.4),
        ridge - 2.4,
        ridge + 1.5,
        2.0,
        Mat::Limestone,
    );

    // The trophy: a great pair of antlers on an oak shield high in the gable, over the door.
    // It stands out past the roof's overhang on a bracket, so the eaves don't hide it.
    let plaque = front.at(wide * 0.5, EAVE + 1.0, 1.0);
    kit::block(
        &mut g,
        Mat::Oak,
        0.9,
        front.at(wide * 0.5 - 0.3, EAVE + 0.4, 0.0),
        front.at(wide * 0.5 + 0.3, EAVE + 1.4, 1.05),
        kit::BEVEL,
    );
    shield(&mut g, plaque);
    let skull = plaque + vec3(0.36, 0.0, 0.42);
    stag_skull(&mut g, skull);
    for s in [-1.0f32, 1.0] {
        antler(&mut g, skull + vec3(0.2, s * 0.22, 0.42), s, 2.1);
    }

    // A pelt stretched to dry on a frame of poles against the long wall, the bow and a quiver of
    // arrows leaning by the door, a lantern on the corner, a pine behind.
    pelt(&mut g, &mut rng, &side, 1.0, 5.0);
    bow(
        &mut g,
        // Leaning on the corner post, clear of the window's sill.
        vec3(X1 + 0.85, Y0 + 0.25, 0.12),
        vec3(X1 + 0.42, Y0 + 0.3, 5.0),
    );
    quiver(&mut g, &mut rng, vec3(X1 + 0.8, Y1 - 0.5, 0.12));
    let flame = kit::lantern(&mut g, front.at(-0.2, 5.6, 0.2), Vec3::X);
    kit::pine(&mut g, &mut rng, vec3(X0 + 1.0, Y1 + 2.05, 0.0), 12.4, 1.7);

    kit::stone(
        &mut g,
        &mut rng,
        Mat::Rock,
        vec3(X1 + 2.6, Y0 + 0.6, 0.0),
        vec3(1.3, 1.1, 0.75),
        0.3,
    );
    kit::bush(&mut g, &mut rng, vec3(X1 + 2.5, Y1 + 2.0, 0.0), 1.6);
    kit::bush(&mut g, &mut rng, vec3(X0 + 1.4, Y0 + 0.1, 0.0), 1.3);

    Model {
        geo: g,
        emitters: vec![(Emit::Smoke, smoke)],
        spin: None,
        lamp: Some((flame + vec3(0.8, 0.0, 0.0), 0.8)),
        ..Default::default()
    }
    .with_glow(flame)
}

trait WithGlow {
    fn with_glow(self, at: Vec3) -> Self;
}

impl WithGlow for Model {
    fn with_glow(mut self, at: Vec3) -> Model {
        self.emitters.push((Emit::Glow, at));
        self
    }
}

/// The oak shield the trophy hangs on, its face to +x: square shoulders curving in to a point,
/// a paler board inside a dark raised rim.
fn shield(g: &mut Geo, at: Vec3) {
    let outline = [
        (0.0, -1.75),
        (0.62, -1.2),
        (1.08, -0.45),
        (1.22, 0.35),
        (1.12, 1.05),
        (0.5, 0.92),
        (0.0, 1.12),
        (-0.5, 0.92),
        (-1.12, 1.05),
        (-1.22, 0.35),
        (-1.08, -0.45),
        (-0.62, -1.2),
    ];
    for (mat, shade, k, depth) in [(Mat::Oak, 0.8, 1.0, 0.26), (Mat::Plank, 1.05, 0.8, 0.34)] {
        let rim = outline.map(|(y, z)| (y * k, z * k));
        kit::plate(g, mat, shade, at, (Vec3::Y, Vec3::Z), &rim, depth);
    }
}

/// A stag's bare skull on the shield, facing +x: a broad brow narrowing down a long nose, with
/// dark eye sockets and nostrils.
fn stag_skull(g: &mut Geo, at: Vec3) {
    const SKULL: f32 = 0.8;
    // Brow to muzzle, down and a little out.
    let sections: Vec<sweep::Section> = [
        (0.0, 0.75, 0.3, 0.22),
        (0.16, 0.5, 0.52, 0.36),
        (0.24, 0.1, 0.56, 0.4),
        (0.34, -0.4, 0.36, 0.33),
        (0.42, -0.95, 0.25, 0.26),
        (0.44, -1.3, 0.27, 0.22),
        (0.4, -1.45, 0.17, 0.12),
    ]
    .into_iter()
    .map(|(x, z, wide, deep)| sweep::Section {
        centre: at + vec3(x, 0.0, z) * SKULL,
        half: vec2(wide, deep) * SKULL,
        cut: 0.45 * f32::min(wide, deep) * SKULL,
        roll: 0.0,
    })
    .collect();
    sweep::twisted_bevel_sweep(g, Mat::Bone, 1.0, Vec3::Y, &sections);
    for s in [-1.0f32, 1.0] {
        kit::ball(
            g,
            Mat::Void,
            1.0,
            at + vec3(0.44, s * 0.4, 0.0) * SKULL,
            0.17 * SKULL,
            1.1,
        );
        kit::ball(
            g,
            Mat::Void,
            1.0,
            at + vec3(0.6, s * 0.11, -1.22) * SKULL,
            0.08 * SKULL,
            1.4,
        );
    }
}

/// A tapering horn along `path` (points and half-thickness), one smooth bent piece.
fn horn(g: &mut Geo, path: &[(Vec3, f32)]) {
    let sections: Vec<sweep::Section> = path
        .iter()
        .map(|&(centre, r)| sweep::Section {
            centre,
            half: Vec2::splat(r),
            cut: r * 0.55,
            roll: 0.0,
        })
        .collect();
    sweep::twisted_bevel_sweep(g, Mat::Bone, 1.0, Vec3::X, &sections);
}

/// One antler rising from `base` on the `side` (±1 along y) of the skull, `k` times the size of
/// a red deer's on the plaque: a beam sweeping out, up and back in, with a brow tine forward,
/// two standing up off it and a fork at the tip.
fn antler(g: &mut Geo, base: Vec3, side: f32, k: f32) {
    let beam = |t: f32| {
        base + vec3(
            0.75 * t,
            side * (0.12 + 2.3 * t - 0.95 * t * t),
            0.95 * t + 0.5 * t * t,
        ) * k
    };
    let thick = |t: f32| (0.155 - 0.11 * t) * k;
    let path: Vec<(Vec3, f32)> = (0..=8)
        .map(|i| i as f32 / 8.0)
        .map(|t| (beam(t), thick(t)))
        .collect();
    horn(g, &path);
    // The burr where it leaves the bone.
    kit::ball(
        g,
        Mat::Bone,
        0.88,
        base + vec3(0., side * 0.3, 0.02),
        0.34,
        0.6,
    );
    // They rise off the beam, not along it, so each shows against the roof from the map.
    for (t, len, out, lift) in [
        (0.1f32, 0.6f32, vec3(1.0, 0.1, 0.2), 0.5f32),
        (0.36, 0.75, vec3(0.15, -0.12, 1.0), 0.1),
        (0.6, 0.7, vec3(0.1, -0.05, 1.0), 0.1),
        (0.8, 0.5, vec3(0.05, 0.75, 0.5), 0.3),
    ] {
        let from = beam(t);
        let dir = vec3(out.x, out.y * side, out.z).normalize();
        let r = thick(t) * 0.82;
        let tine: Vec<(Vec3, f32)> = [0.0f32, 0.35, 0.7, 1.0]
            .into_iter()
            .map(|q| {
                let p = from + (dir * len * q + Vec3::Z * lift * len * q * q) * k;
                (p, r * (1.0 - 0.8 * q))
            })
            .collect();
        horn(g, &tine);
    }
}

/// A pelt stretched on a frame of poles leaning against wall `f` at `u`, `h` tall: the skin
/// laced inside the frame, its four legs and neck splayed out to the poles.
fn pelt(g: &mut Geo, rng: &mut Rng, f: &Frame, u: f32, h: f32) {
    let w = 3.4;
    let foot = |uu: f32| f.at(uu, 0.15, 1.0);
    let top = |uu: f32| f.at(uu, h, 0.3);
    for uu in [u, u + w] {
        kit::rod(
            g,
            Mat::Bark,
            Mat::Bark,
            1.0,
            foot(uu),
            top(uu) + Vec3::Z * 0.5,
            0.15,
            6,
        );
    }
    for z in [0.5, h - 0.25] {
        let t = z / h;
        let a = foot(u - 0.35).lerp(top(u - 0.35), t);
        let b = foot(u + w + 0.35).lerp(top(u + w + 0.35), t);
        kit::rod(g, Mat::Bark, Mat::Bark, 1.0, a, b, 0.13, 6);
    }
    // The skin's outline round its middle, as (across 0..1, up 0..1): body, legs to the four
    // corners, the neck to the top.
    let outline = [
        (0.5, 0.97),
        (0.62, 0.86),
        (0.7, 0.8),
        (0.95, 0.92),
        (0.88, 0.7),
        (0.78, 0.6),
        (0.8, 0.4),
        (0.9, 0.28),
        (0.96, 0.08),
        (0.74, 0.18),
        (0.6, 0.08),
        (0.5, 0.03),
        (0.4, 0.08),
        (0.26, 0.18),
        (0.04, 0.08),
        (0.1, 0.28),
        (0.2, 0.4),
        (0.22, 0.6),
        (0.12, 0.7),
        (0.05, 0.92),
        (0.3, 0.8),
        (0.38, 0.86),
    ];
    let at = |s: f32, t: f32| {
        let uu = u + 0.1 + (w - 0.2) * s;
        foot(uu).lerp(top(uu), 0.1 + 0.85 * t) + f.n * 0.1
    };
    let normal = {
        let d = top(u) - foot(u);
        let n = d.cross(f.u).normalize();
        if n.dot(f.n) < 0.0 { -n } else { n }
    };
    // The hide has a body: it bellies off the frame in the middle, and its edge shows as the
    // pale cut skin. Cream at the belly's edge, darker towards the spine.
    let shade = kit::jitter(rng, 0.03);
    let belly = |s: f32, t: f32| {
        let d = vec2((s - 0.5) * 2.0, (t - 0.5) * 2.0).length().min(1.0);
        at(s, t) + normal * (0.12 + 0.3 * (1.0 - d * d))
    };
    let c = (0.5f32, 0.5f32);
    g.one_part(|g| {
        for k in 0..outline.len() {
            let (p, q) = (outline[k], outline[(k + 1) % outline.len()]);
            let inner = |v: (f32, f32), w: f32| (c.0 + (v.0 - c.0) * w, c.1 + (v.1 - c.1) * w);
            for (near, far, mat) in [
                (0.0f32, 0.4f32, Mat::Sack),
                (0.4, 0.8, Mat::Sack),
                (0.8, 1.0, Mat::Bone),
            ] {
                let ring = [inner(p, near), inner(p, far), inner(q, far), inner(q, near)];
                let mut points: Vec<Vec3> = ring.iter().map(|&(s, t)| belly(s, t)).collect();
                if near == 0.0 {
                    points.pop();
                }
                let n = (points[1] - points[0])
                    .cross(points[2] - points[0])
                    .normalize_or_zero();
                let n = if n.dot(normal) < 0.0 {
                    points.reverse();
                    -n
                } else {
                    n
                };
                let uv: Vec<Vec2> = points.iter().map(|v| vec2(v.dot(f.u), v.z)).collect();
                // Lit as one soft skin, only half following its facets.
                let soft = vec![(n + normal * 2.0).normalize(); points.len()];
                g.smooth(mat, shade, &soft, &points, &uv);
            }
            // The cut edge, and the skin's back for anyone looking along the wall.
            let (front, rear) = (
                [belly(p.0, p.1), belly(q.0, q.1)],
                [at(p.0, p.1), at(q.0, q.1)],
            );
            let mid = at(c.0, c.1);
            let mut edge = [rear[0], rear[1], front[1], front[0]];
            let n = (edge[1] - edge[0])
                .cross(edge[3] - edge[0])
                .normalize_or_zero();
            let n = if n.dot((rear[0] + rear[1]) * 0.5 - mid) < 0.0 {
                edge.reverse();
                -n
            } else {
                n
            };
            g.face(Mat::Bone, shade, n, &edge, &[Vec2::ZERO; 4]);
            g.face(
                Mat::Bone,
                shade * 0.8,
                -normal,
                &[mid, rear[1], rear[0]],
                &[Vec2::ZERO; 3],
            );
        }
    });
    // The darker spine down its middle, tapering at both ends.
    let spine = [
        (0.14, 0.02),
        (0.34, 0.05),
        (0.5, 0.06),
        (0.7, 0.05),
        (0.9, 0.02),
    ];
    g.one_part(|g| {
        for pair in spine.windows(2) {
            let ((t0, w0), (t1, w1)) = (pair[0], pair[1]);
            let p = [
                (0.5 - w0, t0),
                (0.5 + w0, t0),
                (0.5 + w1, t1),
                (0.5 - w1, t1),
            ]
            .map(|(s, t)| belly(s, t) + normal * 0.03);
            g.face(
                Mat::Bread,
                1.0,
                normal,
                &p,
                &p.map(|v| vec2(v.dot(f.u), v.z)),
            );
        }
    });
    // Lacing from the legs to the poles.
    for (s, t, uu, tt) in [
        (0.95, 0.92, 1.0, 0.95),
        (0.05, 0.92, 0.0, 0.95),
        (0.96, 0.08, 1.0, 0.05),
        (0.04, 0.08, 0.0, 0.05),
    ] {
        kit::rope(g, Mat::Bark, at(s, t), at(uu, tt) - normal * 0.05, 0.04);
    }
}

/// A longbow leaning from `foot` to `top`, strung, its belly bowed away from the wall.
fn bow(g: &mut Geo, foot: Vec3, top: Vec3) {
    let d = top - foot;
    let out = d.cross(Vec3::Y).normalize() * if d.cross(Vec3::Y).x < 0.0 { -1.0 } else { 1.0 };
    let pts: Vec<Vec3> = (0..=8)
        .map(|i| {
            let t = i as f32 / 8.0;
            foot + d * t + out * (0.6 * (t * PI).sin())
        })
        .collect();
    for w in pts.windows(2) {
        kit::rod(g, Mat::DarkWood, Mat::DarkWood, 1.0, w[0], w[1], 0.11, 5);
    }
    kit::rope(g, Mat::Bone, foot + d * 0.02, top - d * 0.02, 0.03);
}

/// A leather quiver of arrows standing at `at`.
fn quiver(g: &mut Geo, rng: &mut Rng, at: Vec3) {
    let lean = vec3(-0.2, -0.1, 1.0).normalize();
    kit::lathe(
        g,
        Mat::Bark,
        1.0,
        at,
        lean,
        &[(0.0, 0.0), (0.42, 0.0), (0.5, 2.2), (0.55, 2.3), (0.0, 2.3)],
        10,
    );
    for k in 0..5 {
        let a = k as f32 * 1.3;
        let base = at + lean * 2.2 + vec3(a.cos(), a.sin(), 0.0) * 0.25;
        let tip = base + (lean + vec3(rng.range(-0.08, 0.08), rng.range(-0.08, 0.08), 0.0)) * 1.1;
        kit::rod(g, Mat::Plank, Mat::Plank, 1.0, base, tip, 0.05, 4);
        kit::lathe(
            g,
            Mat::Red,
            1.0,
            tip - lean * 0.5,
            lean,
            &[(0.0, 0.0), (0.16, 0.1), (0.16, 0.5), (0.0, 0.55)],
            4,
        );
    }
}
