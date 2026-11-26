//! The iron smelter: a squat stone furnace drawing in over stepped shoulders to a tall stack, its
//! arched mouth raised on steps to the front and roaring with fire, a tiled stone hall behind it, and an open coal shed on posts to the left, as in
//! the painting it replaces.
//!
//! What it shows follows what it does (smelts iron ore with coal): coal heaped in the shed, ore
//! piled by the furnace mouth, the fire roaring in it, and finished iron bars stacked by the
//! barrels.
use super::kit::{self, Frame, Gable, Hole, WALL};
use super::{Geo, Mat, Model, Rng};
use macroquad::prelude::*;
use vox::shape::Emit;

// The hall, in model units around the node: the ridge runs along y.
const X0: f32 = -7.2;
const X1: f32 = -1.6;
const Y0: f32 = -3.0;
const Y1: f32 = 7.0;
const EAVE: f32 = 6.6;
// The furnace in front of the hall.
const FX0: f32 = -1.8;
const FX1: f32 = 3.4;
const FY0: f32 = -0.6;
const FY1: f32 = 5.0;
const FH: f32 = 6.6;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x5E17);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let long = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let gable = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);
    let gwin = Hole { u: (1.6, 3.2), z: (2.8, 4.6) };
    for (f, len, holes) in [(&long, wide, vec![]), (&gable, deep, vec![gwin]), (&back, wide, vec![]), (&rear, deep, vec![])] {
        kit::masonry(&mut g, &mut rng, f, len, (0.0, EAVE - 0.5), &holes, Mat::Limestone);
        kit::quoins(&mut g, &mut rng, f, len, (0.0, EAVE - 0.55), Mat::Limestone);
        f.boxed(&mut g, Mat::Oak, kit::jitter(&mut rng, 0.04), (-0.05, len + 0.05), (EAVE - 0.55, EAVE), (-WALL, 0.14), kit::BEVEL);
    }
    kit::casement(&mut g, &gable, gwin.u.0, gwin.z.0, gwin.u.1 - gwin.u.0, gwin.z.1 - gwin.z.0);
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
        (Frame::new(vec3(FX1, FY1, 0.0), -Vec3::X, Vec3::Y), FX1 - FX0),
        (Frame::new(vec3(FX0, FY0, 0.0), Vec3::X, -Vec3::Y), FX1 - FX0),
    ];
    let (mu, mz, mw, mh) = (0.9, 1.2, 3.8, 4.0);
    let mouth = kit::arched_hole(mu, mz, mw, mh);
    for (i, (f, len)) in faces.iter().enumerate() {
        let holes = if i == 0 { vec![mouth] } else { vec![] };
        kit::masonry(&mut g, &mut rng, f, *len, (0.0, FH), &holes, Mat::Limestone);
        kit::quoins(&mut g, &mut rng, f, *len, (0.0, FH), Mat::Limestone);
    }
    // The top: a cornice, then two courses stepping in to the foot of the stack, as the painted
    // furnace's shoulders draw in to its chimney.
    kit::block(&mut g, Mat::Limestone, 0.95, vec3(FX0 - 0.2, FY0 - 0.25, FH), vec3(FX1 + 0.25, FY1 + 0.25, FH + 0.55), kit::BEVEL);
    for (k, inset) in [(0usize, 0.55f32), (1, 1.15)] {
        let z0 = FH + 0.55 + k as f32 * 0.75;
        let (fx0, fx1, fy0, fy1) = (FX0 + inset, FX1 - inset, FY0 + inset, FY1 - inset);
        let ring = [
            (Frame::new(vec3(fx1, fy0, z0), Vec3::Y, Vec3::X), fy1 - fy0),
            (Frame::new(vec3(fx1, fy1, z0), -Vec3::X, Vec3::Y), fx1 - fx0),
            (Frame::new(vec3(fx0, fy1, z0), -Vec3::Y, -Vec3::X), fy1 - fy0),
            (Frame::new(vec3(fx0, fy0, z0), Vec3::X, -Vec3::Y), fx1 - fx0),
        ];
        for (f, len) in &ring {
            kit::masonry(&mut g, &mut rng, f, *len, (0.0, 0.75), &[], Mat::Limestone);
        }
        kit::block(&mut g, Mat::Mortar, 0.6, vec3(fx0, fy0, z0), vec3(fx1, fy1, z0 + 0.72), 0.0);
    }
    // The mouth, raised on steps, the fire roaring in it: embers heaped on the hearth and the
    // back of the firebox glowing.
    let mouth_f = &faces[0].0;
    kit::arched_opening(&mut g, &mut rng, mouth_f, mu, mz, mw, mh, 2.2, Mat::Limestone);
    mouth_f.boxed(&mut g, Mat::Coal, 0.45, (mu, mu + mw), (mz, mz + mh), (-2.15, -2.05), 0.0);
    mouth_f.boxed(&mut g, Mat::Ember, 0.6, (mu + 0.5, mu + mw - 0.5), (mz, mz + 1.4), (-2.05, -1.95), 0.0);
    kit::steps(&mut g, &mut rng, mouth_f, mu - 0.7, mu + mw + 0.7, 3, mz / 3.0, 0.7);
    let fire = mouth_f.at(mu + mw * 0.5, mz + 0.1, -0.8);
    kit::lathe(&mut g, Mat::HotBread, 1.0, fire, Vec3::Z, &[(1.5, 0.0), (1.3, 0.3), (0.8, 0.55), (0.0, 0.65)], 12);
    // Tongues of flame licking up out of the embers.
    for (k, (du, h)) in [(-0.75f32, 2.0f32), (0.0, 3.0), (0.7, 2.4)].into_iter().enumerate() {
        let p = fire + mouth_f.u * du + mouth_f.n * (0.2 * (k % 2) as f32);
        kit::lathe(&mut g, Mat::HotBread, 1.15, p, Vec3::Z, &[(0.72, 0.0), (0.56, h * 0.4), (0.0, h)], 8);
        kit::lathe(&mut g, Mat::Ember, 0.95, p + mouth_f.n * 0.4, Vec3::Z, &[(0.44, 0.0), (0.33, h * 0.3), (0.0, h * 0.7)], 6);
    }
    for k in 0..6 {
        let a = k as f32 * 1.1;
        let p = fire + vec3(a.cos() * 0.8, a.sin() * 1.0, 0.1 + 0.1 * (k % 2) as f32);
        kit::stone(&mut g, &mut rng, Mat::Ember, p, Vec3::splat(0.45), a);
    }
    // Pokers and tongs leant by the mouth.
    for (u, lean) in [(mu + mw + 0.9, 0.5f32), (mu + mw + 1.4, 0.8)] {
        let foot = mouth_f.at(u, 0.05, 1.1);
        let top = mouth_f.at(u - lean, 3.6, 0.2);
        kit::rod(&mut g, Mat::Iron, Mat::Iron, 1.0, foot, top, 0.09, 5);
        kit::rod(&mut g, Mat::Iron, Mat::Iron, 1.0, foot, foot + (top - foot).normalize() * 0.6 + mouth_f.u * 0.3, 0.08, 4);
    }

    // The stack, rising from the stepped top in two stages, each capped like a chimney.
    let c = vec2((FX0 + FX1) * 0.5, (FY0 + FY1) * 0.5);
    kit::chimney(&mut g, &mut rng, c, FH + 1.9, 11.2, 3.0, Mat::Limestone);
    let top = kit::chimney(&mut g, &mut rng, c, 11.5, 15.4, 2.3, Mat::Limestone);

    // The coal shed: three plank walls under a tiled roof on posts, coal heaped inside.
    let (sx0, sx1, sy0, sy1) = (0.4, 7.2, -7.3, -2.6);
    let bin_h = 1.4;
    for (o, a, b) in [
        (vec3(sx0, sy0, 0.0), Vec3::Y * (sy1 - sy0), Vec3::X * 0.3),
        (vec3(sx0, sy0, 0.0), Vec3::X * (sx1 - sx0 - 0.8), Vec3::Y * 0.3),
        (vec3(sx0, sy1 - 0.3, 0.0), Vec3::X * (sx1 - sx0 - 0.8), Vec3::Y * 0.3),
    ] {
        let n = (a.length() / 0.95).round().max(1.0) as usize;
        for i in 0..n {
            let along = a / n as f32;
            let shade = kit::jitter(&mut rng, 0.09);
            kit::cuboid(&mut g, Mat::Plank, shade, o + along * i as f32 + along.normalize() * 0.03, along - along.normalize() * 0.06, b, Vec3::Z * bin_h, 0.05);
        }
    }
    let (rz, pitch, reach) = (5.6, 0.32, sx1 - sx0);
    let eave = kit::lean_to(&mut g, &mut rng, Mat::Tile, vec3(sx0, (sy0 + sy1) * 0.5, rz), Vec3::Y, (sy1 - sy0) * 0.5 + 0.3, Vec3::X, pitch, reach);
    for (x, h) in [(sx0 + 0.4, rz - 0.8), (sx1 - 0.6, eave - 0.3)] {
        for y in [sy0 + 0.4, sy1 - 0.4] {
            kit::block(&mut g, Mat::Oak, kit::jitter(&mut rng, 0.05), vec3(x - 0.3, y - 0.3, 0.0), vec3(x + 0.3, y + 0.3, h), kit::BEVEL);
        }
    }
    kit::block(&mut g, Mat::Oak, 0.95, vec3(sx1 - 1.0, sy0, eave - 0.8), vec3(sx1 - 0.2, sy1, eave - 0.25), kit::BEVEL);
    let heap = vec3((sx0 + sx1) * 0.5 - 0.6, (sy0 + sy1) * 0.5, 0.0);
    kit::lathe(&mut g, Mat::Coal, 1.0, heap, Vec3::Z, &[(2.5, 0.0), (2.2, 1.0), (1.4, 2.2), (0.4, 3.0), (0.0, 3.1)], 14);
    for k in 0..9 {
        let a = k as f32 * 2.4;
        let r = 0.6 + 1.6 * ((k % 3) as f32 / 2.0);
        let p = heap + vec3(a.cos() * r, a.sin() * r, (2.85 - r * 1.05).max(0.1));
        kit::stone(&mut g, &mut rng, Mat::Coal, p, Vec3::splat(0.55), a);
    }

    // Ore piled by the mouth, iron bars stacked beside barrels at the right.
    for k in 0..7 {
        let a = k as f32 * 2.2;
        let p = vec3(5.4 + a.cos() * 0.8, -0.8 + a.sin() * 0.9, if k == 6 { 0.5 } else { 0.0 });
        kit::stone(&mut g, &mut rng, Mat::Ore, p, vec3(0.75, 0.65, 0.55), a);
    }
    for row in 0..3 {
        for k in 0..(4 - row) {
            let o = vec3(4.4 + k as f32 * 0.55 + row as f32 * 0.27, 2.4, row as f32 * 0.32);
            kit::cuboid(&mut g, Mat::Iron, kit::jitter(&mut rng, 0.08) * 1.25, o, Vec3::X * 0.45, Vec3::Y * 1.8, Vec3::Z * 0.3, 0.06);
        }
    }
    kit::barrel(&mut g, &mut rng, vec3(5.4, 6.1, 0.0), 1.0, 2.2, Mat::Plank);
    kit::barrel(&mut g, &mut rng, vec3(3.2, 6.6, 0.0), 0.95, 2.1, Mat::Water);
    kit::bush(&mut g, &mut rng, vec3(X0 + 0.6, Y1 - 0.1, 0.0), 1.2);

    Model {
        geo: g,
        emitters: vec![(Emit::Soot, top), (Emit::Sparks, top), (Emit::Glow, top - Vec3::Z * 0.2), (Emit::Glow, fire + Vec3::Z * 0.6)],
        lamp: Some((fire + vec3(1.6, 0.0, 1.4), 1.2)),
        ..Default::default()
    }
}
