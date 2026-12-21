//! The iron smelter: a squat stone furnace drawing in over stepped shoulders to a tall stack, its
//! arched mouth raised on steps to the front and roaring with fire, a tiled stone hall behind it, and a coal shed leaning against the hall to the left, as in
//! the painting it replaces.
//!
//! What it shows follows what it does (smelts iron ore with coal): coal heaped in the shed, ore
//! piled by the furnace mouth, the fire roaring in it, and finished iron bars stacked by the
//! barrels.
use super::ashlar::{
    self,
    End::{Corner, Join},
};
use super::kit::{self, Frame, Gable, Hole, WALL};
use super::{Emit, Geo, Mat, Model, Rng};
use macroquad::prelude::*;
use std::f32::consts::TAU;

// The hall, in model units around the node: the ridge runs along y.
const X0: f32 = -7.2;
const X1: f32 = -1.6;
const Y0: f32 = -7.0;
const Y1: f32 = 7.0;
const EAVE: f32 = 6.6;
// The furnace in front of the hall.
const FX0: f32 = -1.8;
const FX1: f32 = 3.4;
const FY0: f32 = -0.6;
const FY1: f32 = 5.0;
const FH: f32 = 6.6;

/// How many poses the fire licks through, shown in turn as the furnace burns.
pub const FIRE_FRAMES: usize = 4;

/// The smelter, its fire licking through [`FIRE_FRAMES`] poses.
pub fn model() -> Model {
    let mut m = build(0);
    m.poses = (0..FIRE_FRAMES).map(|f| build(f).geo).collect();
    m
}

fn build(frame: usize) -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x5E17);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let long = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let gable = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);
    let gwin = Hole {
        u: (1.6, 3.2),
        z: (2.8, 4.6),
    };
    // The back two walls, which the map never shows: the walk goes round.
    let back_holes = kit::back_wall(wide, (2.8, 4.6), None);
    let rear_holes = kit::back_wall(deep, (2.8, 4.6), None);
    for (f, len, holes) in [
        (&long, wide, vec![]),
        (&gable, deep, vec![gwin]),
        (&back, wide, back_holes.clone()),
        (&rear, deep, rear_holes.clone()),
    ] {
        ashlar::wall(
            &mut g,
            &mut rng,
            f,
            [Corner(0.), Corner(len)],
            &[0., 0.94, 1.87, 2.8, 3.7, 4.6, 5.35, EAVE - 0.5],
            &holes,
            Mat::Limestone,
        );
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
        &gable,
        gwin.u.0,
        gwin.z.0,
        gwin.u.1 - gwin.u.0,
        gwin.z.1 - gwin.z.0,
    );
    let roof = Gable {
        centre: vec2((X0 + X1) * 0.5, (Y0 + Y1) * 0.5),
        ridge: Vec3::Y,
        half_len: wide * 0.5,
        half_span: deep * 0.5,
        eave: EAVE,
        tile: Mat::Tile,
    };
    roof.build(&mut g, &mut rng);
    roof.gable_end(&mut g, &mut rng, 1.0);
    roof.gable_end(&mut g, &mut rng, -1.0);

    // The furnace: coursed stone with big corner stones, a stepped course on top, the arched
    // mouth in front.
    let faces = [
        (Frame::new(vec3(FX1, FY0, 0.0), Vec3::Y, Vec3::X), FY1 - FY0),
        (
            Frame::new(vec3(FX1, FY1, 0.0), -Vec3::X, Vec3::Y),
            FX1 - FX0,
        ),
        (
            Frame::new(vec3(FX0, FY0, 0.0), Vec3::X, -Vec3::Y),
            FX1 - FX0,
        ),
    ];
    let (mu, mz, mw, mh) = (0.9, 1.2, 3.8, 4.0);
    let mouth = kit::arched_hole(mu, mz, mw, mh);
    // The piers beside the fire are narrower than a header. Run them
    // through to the sides and start the flank walls behind their returns.
    let inset = ashlar::RETURN - ashlar::PROUD;
    let beds = [0., mz, 2.1, 3., 3.9, 4.8, mouth.z.1, FH];
    for (i, (f, len)) in faces.iter().enumerate() {
        let ends = match i {
            0 => [Join(-ashlar::PROUD), Join(*len + ashlar::PROUD)],
            1 => [Join(inset), Join(*len)],
            _ => [Join(0.), Join(*len - inset)],
        };
        let holes = if i == 0 {
            std::slice::from_ref(&mouth)
        } else {
            &[]
        };
        ashlar::wall(&mut g, &mut rng, f, ends, &beds, holes, Mat::Limestone);
    }
    // The top: a cornice, then two courses stepping in to the foot of the stack, as the painted
    // furnace's shoulders draw in to its chimney.
    kit::block(
        &mut g,
        Mat::Limestone,
        0.95,
        vec3(FX0 - 0.2, FY0 - 0.25, FH),
        vec3(FX1 + 0.25, FY1 + 0.25, FH + 0.55),
        kit::BEVEL,
    );
    for (k, inset) in [(0usize, 0.55f32), (1, 1.15)] {
        let z0 = FH + 0.55 + k as f32 * 0.75;
        let (fx0, fx1, fy0, fy1) = (FX0 + inset, FX1 - inset, FY0 + inset, FY1 - inset);
        // A solid bed of slabs leaves a stone ledge around the next step.
        let (nx, ny) = if k == 0 { (3, 3) } else { (2, 2) };
        let dx = (fx1 - fx0) / nx as f32;
        let dy = (fy1 - fy0) / ny as f32;
        for x in 0..nx {
            for y in 0..ny {
                let lo = vec3(fx0 + x as f32 * dx, fy0 + y as f32 * dy, z0);
                kit::block(
                    &mut g,
                    Mat::Limestone,
                    kit::jitter(&mut rng, 0.055),
                    lo,
                    lo + vec3(dx - 0.02, dy - 0.02, 0.75),
                    0.05,
                );
            }
        }
    }
    // The mouth, raised on steps, the fire roaring in it: embers heaped on the hearth and the
    // back of the firebox glowing.
    let mouth_f = &faces[0].0;
    kit::arched_opening(
        &mut g,
        &mut rng,
        mouth_f,
        mu,
        mz,
        mw,
        mh,
        2.2,
        Mat::Limestone,
    );
    // The firebox is lined with firebrick that the fire lights from inside (the lamp), a glowing
    // seam of embers along the back.
    mouth_f.boxed(
        &mut g,
        Mat::Ore,
        0.8,
        (mu, mu + mw),
        (mz, mz + mh),
        (-2.15, -2.05),
        0.0,
    );
    mouth_f.boxed(
        &mut g,
        Mat::Ember,
        0.6,
        (mu + 0.5, mu + mw - 0.5),
        (mz, mz + 1.0),
        (-2.05, -1.95),
        0.0,
    );
    kit::steps(
        &mut g,
        &mut rng,
        mouth_f,
        mu - 0.7,
        mu + mw + 0.7,
        3,
        mz / 3.0,
        0.7,
    );
    let fire_at = mouth_f.at(mu + mw * 0.5, mz, -1.45);
    fire(&mut g, &mut rng, mouth_f, fire_at, frame);
    // Pokers and tongs leant by the mouth.
    for (u, lean) in [(mu + mw + 0.9, 0.5f32), (mu + mw + 1.4, 0.8)] {
        let foot = mouth_f.at(u, 0.05, 1.1);
        let top = mouth_f.at(u - lean, 3.6, 0.2);
        kit::rod(&mut g, Mat::Iron, Mat::Iron, 1.0, foot, top, 0.09, 5);
        kit::rod(
            &mut g,
            Mat::Iron,
            Mat::Iron,
            1.0,
            foot,
            foot + (top - foot).normalize() * 0.6 + mouth_f.u * 0.3,
            0.08,
            4,
        );
    }

    // The stack, rising from the stepped top in two stages, each capped like a chimney.
    let c = vec2((FX0 + FX1) * 0.5, (FY0 + FY1) * 0.5);
    kit::chimney(&mut g, &mut rng, c, FH + 1.9, 11.2, 3.0, Mat::Limestone);
    let top = kit::chimney(&mut g, &mut rng, c, 11.5, 15.4, 2.3, Mat::Limestone);

    // The coal shed, built against the hall's long wall beside the furnace: two plank side
    // walls under a tiled lean-to hung from the wall, its front on posts, coal heaped inside.
    let (sx0, sx1, sy0, sy1) = (X1, 5.0, Y0, -1.2);
    let bin_h = 1.4;
    for (o, a, b) in [
        (
            vec3(sx0, sy0, 0.0),
            Vec3::X * (sx1 - sx0 - 0.8),
            Vec3::Y * 0.3,
        ),
        (
            vec3(sx0, sy1 - 0.3, 0.0),
            Vec3::X * (sx1 - sx0 - 0.8),
            Vec3::Y * 0.3,
        ),
    ] {
        let n = (a.length() / 0.95).round().max(1.0) as usize;
        for i in 0..n {
            let along = a / n as f32;
            let shade = kit::jitter(&mut rng, 0.09);
            kit::cuboid(
                &mut g,
                Mat::Plank,
                shade,
                o + along * i as f32 + along.normalize() * 0.03,
                along - along.normalize() * 0.06,
                b,
                Vec3::Z * bin_h,
                0.05,
            );
        }
    }
    // The roof stands high enough over the open front that the heap shows under it.
    let (rz, pitch, reach) = (EAVE - 0.6, 0.2, sx1 - sx0);
    let eave = kit::lean_to(
        &mut g,
        &mut rng,
        Mat::Tile,
        vec3(sx0, (sy0 + sy1) * 0.5, rz),
        Vec3::Y,
        (sy1 - sy0) * 0.5 + 0.3,
        Vec3::X,
        pitch,
        reach,
    );
    let x = sx1 - 0.6;
    for y in [sy0 + 0.4, sy1 - 0.4] {
        kit::block(
            &mut g,
            Mat::Oak,
            kit::jitter(&mut rng, 0.05),
            vec3(x - 0.3, y - 0.3, 0.0),
            vec3(x + 0.3, y + 0.3, eave - 0.3),
            kit::BEVEL,
        );
    }
    kit::block(
        &mut g,
        Mat::Oak,
        0.95,
        vec3(sx1 - 1.0, sy0, eave - 0.8),
        vec3(sx1 - 0.2, sy1, eave - 0.25),
        kit::BEVEL,
    );
    let heap = vec3((sx0 + sx1) * 0.5 + 0.3, (sy0 + sy1) * 0.5, 0.0);
    kit::lathe(
        &mut g,
        Mat::Coal,
        0.8,
        heap,
        Vec3::Z,
        &[(2.3, 0.0), (2.0, 0.9), (1.2, 2.0), (0.3, 2.7), (0.0, 2.8)],
        12,
    );
    // Big broken lumps all over it, so it is a heap of coal and not a dome. Their stream is
    // their own: the rest of the yard stays where it was.
    let mut lumps = Rng::new(0x5E17);
    let n = 34;
    for i in 0..n {
        let t = (i as f32 + 0.5) / n as f32;
        let a = i as f32 * 2.399_963;
        let r = 2.05 * (1.0 - t * t).sqrt();
        let size = vec3(
            lumps.range(0.6, 0.95),
            lumps.range(0.55, 0.85),
            lumps.range(0.5, 0.75),
        );
        let p = heap + vec3(a.cos() * r, a.sin() * r, 2.6 * t);
        let turn = lumps.range(0.0, TAU);
        kit::stone(&mut g, &mut lumps, Mat::Coal, p, size, turn);
    }
    for k in 0..9 {
        let a = k as f32 * 2.4;
        let r = 0.6 + 1.6 * ((k % 3) as f32 / 2.0);
        let p = heap + vec3(a.cos() * r, a.sin() * r, (2.85 - r * 1.05).max(0.1));
        kit::stone(&mut g, &mut rng, Mat::Coal, p, Vec3::splat(0.55), a);
    }
    // A few lumps spilled out of the open front.
    for k in 0..5 {
        let p = vec3(
            sx1 - 0.3 + (k % 2) as f32 * 0.5,
            sy0 + 1.2 + k as f32 * 0.7,
            0.2,
        );
        kit::stone(
            &mut g,
            &mut rng,
            Mat::Coal,
            p,
            Vec3::splat(0.5),
            k as f32 * 1.3,
        );
    }

    // Ore piled by the shed, iron bars stacked beside barrels at the right.
    for k in 0..7 {
        let a = k as f32 * 2.2;
        let p = vec3(
            6.3 + a.cos() * 0.75,
            -1.9 + a.sin() * 0.85,
            if k == 6 { 0.5 } else { 0.0 },
        );
        kit::stone(&mut g, &mut rng, Mat::Ore, p, vec3(0.75, 0.65, 0.55), a);
    }
    for row in 0..3 {
        for k in 0..(4 - row) {
            let o = vec3(
                4.4 + k as f32 * 0.55 + row as f32 * 0.27,
                2.4,
                row as f32 * 0.32,
            );
            kit::cuboid(
                &mut g,
                Mat::Iron,
                kit::jitter(&mut rng, 0.08) * 1.25,
                o,
                Vec3::X * 0.45,
                Vec3::Y * 1.8,
                Vec3::Z * 0.3,
                0.06,
            );
        }
    }
    kit::barrel(&mut g, &mut rng, vec3(5.4, 6.1, 0.0), 1.0, 2.2, Mat::Plank);
    kit::barrel(&mut g, &mut rng, vec3(3.2, 6.6, 0.0), 0.95, 2.1, Mat::Water);
    kit::bush(&mut g, &mut rng, vec3(X0 + 0.6, Y1 - 0.1, 0.0), 1.2);

    Model {
        geo: g,
        emitters: vec![
            (Emit::Soot, top),
            (Emit::Sparks, top),
            (Emit::Glow, top - Vec3::Z * 0.2),
            (Emit::Glow, fire_at + Vec3::Z * 0.6),
        ],
        lamp: Some((mouth_f.at(mu + mw * 0.5, mz + 1.4, -1.3), 1.3)),
        ..Default::default()
    }
}

/// The fire on the hearth at `hearth`, in the mouth `f` looks out of: a bed of coal glowing
/// through, and tongues of flame, each red-orange outside, orange within and yellow-white at
/// its heart, leaning a little towards the mouth. `frame` (0..[`FIRE_FRAMES`]) sets how they lick.
fn fire(g: &mut Geo, rng: &mut Rng, f: &Frame, hearth: Vec3, frame: usize) {
    kit::lathe(
        g,
        Mat::Ember,
        0.7,
        hearth,
        Vec3::Z,
        &[(1.35, 0.0), (1.2, 0.2), (0.7, 0.38), (0.0, 0.45)],
        14,
    );
    for k in 0..12 {
        let a = k as f32 * 2.4;
        let r = 0.4 + 1.2 * ((k % 4) as f32 / 3.0);
        let p =
            hearth + f.u * (a.cos() * r) + f.n * (a.sin() * r * 0.6) + Vec3::Z * (0.4 - r * 0.2);
        let mat = if k % 4 == 0 { Mat::Coal } else { Mat::Ember };
        kit::stone(g, rng, mat, p, Vec3::splat(0.42), a);
    }
    g.one_part(|g| {
        // A white-hot heart low in the fire, the brightest thing on the map.
        let heart = [(1.15, 0.0), (1.25, 0.35), (0.9, 0.85), (0.0, 1.2)];
        kit::lathe(
            g,
            Mat::Blaze,
            1.0,
            hearth + f.n * 0.3 + Vec3::Z * 0.25,
            Vec3::Z,
            &heart,
            12,
        );
        for (i, (du, h)) in [
            (-1.3f32, 1.9f32),
            (-0.65, 2.8),
            (0.0, 3.5),
            (0.65, 2.7),
            (1.3, 2.0),
        ]
        .into_iter()
        .enumerate()
        {
            // Each tongue rises and falls and sways a little from frame to frame.
            let w = ((i * 7 + frame * 3) % 5) as f32 / 4.0;
            let h = h * (0.82 + 0.36 * w);
            let sway = (((i + frame) % 3) as f32 - 1.0) * 0.16;
            let axis = (Vec3::Z + f.u * sway + f.n * 0.1).normalize();
            let base = hearth + f.u * du + Vec3::Z * 0.3;
            for (mat, shade, k, out) in [
                (Mat::Flame, 1.0, 1.0, 0.0),
                (Mat::Ember, 0.85, 0.74, 0.24),
                (Mat::Blaze, 1.0, 0.5, 0.42),
            ] {
                let (r, h) = (0.72 * k, h * (0.55 + 0.45 * k));
                let profile = [
                    (r * 0.85, 0.0),
                    (r, h * 0.25),
                    (r * 0.8, h * 0.5),
                    (r * 0.42, h * 0.76),
                    (0.0, h),
                ];
                kit::lathe(g, mat, shade, base + f.n * out, axis, &profile, 10);
            }
        }
    });
}
