//! The hunter's lodge: a plank cabin on a stone footing under a tiled gable roof, its gable to the
//! front-left with the door and a pair of antlers mounted on a shield high in the gable, and a
//! stone chimney, as in the painting it replaces.
//!
//! What it shows follows what it does (hunts game for meat): a great pair of antlers over the
//! door, a pelt stretched to dry on a frame, the bow and a quiver of arrows leaning by the door,
//! the pine wood it hunts in behind, and a lantern for coming home after dark.
use super::kit::{self, DOOR_H, DOOR_W, Frame, Gable, Hole, WALL};
use super::{Emit, Geo, Mat, Model, Rng};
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
    kit::lathe(
        &mut g,
        Mat::Oak,
        1.0,
        plaque,
        Vec3::X,
        &[
            (0.0, 0.0),
            (1.25, 0.0),
            (1.25, 0.28),
            (1.0, 0.42),
            (0.0, 0.42),
        ],
        16,
    );
    let skull = plaque + Vec3::X * 0.4;
    kit::lathe(
        &mut g,
        Mat::Bone,
        1.0,
        skull - Vec3::Z * 0.2,
        Vec3::X,
        &[(0.0, 0.0), (0.55, 0.05), (0.42, 0.65), (0.0, 0.8)],
        10,
    );
    for s in [-1.0f32, 1.0] {
        antler(&mut g, skull + vec3(0.4, s * 0.35, 0.35), s, 2.2);
    }

    // A pelt stretched to dry on a frame of poles against the long wall, the bow and a quiver of
    // arrows leaning by the door, a lantern on the corner, a pine behind.
    pelt(&mut g, &mut rng, &side, 1.0, 5.0);
    bow(
        &mut g,
        vec3(X1 + 0.35, Y0 + 0.5, 0.12),
        vec3(X1 + 0.75, Y0 + 1.4, 5.0),
    );
    quiver(&mut g, &mut rng, vec3(X1 + 0.8, Y1 - 0.5, 0.12));
    let flame = kit::lantern(&mut g, front.at(-0.2, 5.6, 0.2), Vec3::X);
    kit::pine(&mut g, &mut rng, vec3(X0 + 1.4, Y1 + 1.85, 0.0), 12.8, 1.85);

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

/// One antler rising from `base` on the `side` (±1 along y) of the skull, `k` times the size of
/// a red deer's on the plaque: a curved beam sweeping out and up, with four tines.
fn antler(g: &mut Geo, base: Vec3, side: f32, k: f32) {
    let pts: Vec<Vec3> = (0..=7)
        .map(|i| {
            let t = i as f32 / 7.0;
            base + vec3(
                0.25 * t,
                side * (0.3 + 1.2 * t - 0.2 * t * t),
                0.15 + 1.6 * t - 0.25 * t * t,
            ) * k
        })
        .collect();
    for (i, w) in pts.windows(2).enumerate() {
        kit::rod(
            g,
            Mat::Bone,
            Mat::Bone,
            1.0,
            w[0],
            w[1],
            (0.15 - 0.012 * i as f32) * k,
            6,
        );
    }
    for (i, len) in [(1usize, 0.7f32), (2, 0.85), (4, 0.9), (5, 0.75), (7, 0.6)] {
        let p = pts[i];
        let dir = if i == 7 {
            vec3(0.1, side * 0.4, 1.0)
        } else if i == 1 {
            vec3(1.0, side * 0.2, 0.5)
        } else {
            vec3(0.25, side * -0.25, 1.0)
        };
        kit::lathe(
            g,
            Mat::Bone,
            1.0,
            p,
            dir.normalize(),
            &[(0.1 * k, 0.0), (0.0, len * k)],
            5,
        );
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
    g.next_part();
    let c = at(0.5, 0.5);
    let shade = kit::jitter(rng, 0.03);
    g.one_part(|g| {
        for k in 0..outline.len() {
            let (s0, t0) = outline[k];
            let (s1, t1) = outline[(k + 1) % outline.len()];
            let q = [c, at(s1, t1), at(s0, t0)];
            let q = if (q[1] - q[0]).cross(q[2] - q[0]).dot(normal) < 0.0 {
                [c, at(s0, t0), at(s1, t1)]
            } else {
                q
            };
            let uv: Vec<Vec2> = q.iter().map(|v| vec2(v.dot(f.u), v.z)).collect();
            g.face(Mat::Bone, shade, normal, &q, &uv);
        }
    });
    // The darker spine down its middle.
    kit::cuboid(
        g,
        Mat::Sack,
        0.9,
        at(0.47, 0.15) + normal * 0.02,
        at(0.47, 0.9) - at(0.47, 0.15),
        f.u * 0.2,
        normal * 0.04,
        0.0,
    );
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
