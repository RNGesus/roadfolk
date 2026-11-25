//! The toolmaker's workshop: a half-timbered shop under a slate gable roof, its gable to the
//! front-left standing open on two posts over a flagged floor, and a tall stone forge chimney at
//! the back, as in the painting it replaces.
//!
//! What it shows follows what it does (makes tools from iron and planks): the workbench with iron
//! bars and a hammer on it, tools hung on the back wall and the outside wall, a lantern for the
//! dark end of the shop, and the anvil and grindstone out front where the work is done.
use super::kit::{self, Frame, Gable, WALL};
use super::{Geo, Mat, Model, Rng};
use macroquad::prelude::*;
use vox::shape::Emit;

// The shop, in model units around the node: the ridge runs along x, the open gable faces +x.
const X0: f32 = -7.0;
const X1: f32 = 3.8;
const Y0: f32 = -6.4;
const Y1: f32 = 2.2;
const EAVE: f32 = 7.6;
// The partition at the back of the open bay; the store behind it is closed.
const XB: f32 = -0.4;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x7001);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let side = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);
    let footing = 1.3;
    for (f, len) in [(&side, deep), (&back, wide), (&rear, deep)] {
        kit::masonry(&mut g, &mut rng, f, len, (0.0, footing), &[], Mat::Limestone);
        kit::plaster(&mut g, &mut rng, f, len, (footing, EAVE - 0.5), &[]);
        kit::half_timber(&mut g, &mut rng, f, len, (footing, EAVE - 0.5), &[]);
        f.boxed(&mut g, Mat::Oak, kit::jitter(&mut rng, 0.04), (-0.05, len + 0.05), (EAVE - 0.55, EAVE), (-WALL, 0.14), kit::BEVEL);
    }
    // The partition closing the back of the open bay, and the bay's flagged floor.
    let partition = Frame::new(vec3(XB, Y0, 0.0), Vec3::Y, Vec3::X);
    kit::masonry(&mut g, &mut rng, &partition, wide, (0.0, footing), &[], Mat::Limestone);
    kit::plaster(&mut g, &mut rng, &partition, wide, (footing, EAVE - 0.5), &[]);
    kit::half_timber(&mut g, &mut rng, &partition, wide, (footing, EAVE - 0.5), &[]);
    let (fx0, fy0, fy1) = (XB, Y0 + WALL, Y1 - WALL);
    let (nx, ny) = (3, 5);
    let (sx, sy) = ((X1 - fx0) / nx as f32, (fy1 - fy0) / ny as f32);
    for i in 0..nx {
        for j in 0..ny {
            let o = vec3(fx0 + i as f32 * sx, fy0 + j as f32 * sy, 0.0);
            let shade = kit::jitter(&mut rng, 0.07);
            kit::block(&mut g, Mat::Limestone, shade, o + vec3(0.05, 0.05, 0.0), o + vec3(sx - 0.05, sy - 0.05, 0.22), 0.07);
        }
    }

    // The open gable: two stout posts on stone pads, braced into the tie beam under the gable.
    let w = 1.1;
    for (y, b) in [(Y0 + 0.55, 1.0f32), (Y1 - 0.55, -1.0)] {
        kit::post(&mut g, &mut rng, vec3(X1 - 0.55, y, 0.0), EAVE, w);
        let foot = vec3(X1 - 0.25, y + b * w * 0.5, EAVE - 2.3);
        kit::strut(&mut g, Mat::Oak, foot, foot + vec3(0.0, b * 1.9, 1.9), Vec3::X, 0.44);
    }
    let roof = Gable {
        centre: vec2((X0 + X1) * 0.5, (Y0 + Y1) * 0.5),
        ridge: Vec3::X,
        half_len: deep * 0.5,
        half_span: wide * 0.5,
        eave: EAVE,
        tile: Mat::Slate,
    };
    roof.build(&mut g, &mut rng);
    roof.gable_end(&mut g, &mut rng, 1.0);
    roof.gable_end(&mut g, &mut rng, -1.0);
    let ridge = roof.ridge_z();
    kit::chimney(&mut g, &mut rng, vec2(X0 + 1.8, Y0 + 1.9), ridge - 3.6, ridge + 1.6, 2.6, Mat::Limestone);

    // Inside: the workbench along the partition with the tools hung over it, iron bars and a
    // hammer on it, and the lantern on the side wall.
    let inner_back = Frame::new(vec3(XB, Y0 + WALL, 0.0), Vec3::Y, Vec3::X);
    let inner_rear = Frame::new(vec3(X0, Y0 + WALL, 0.0), Vec3::X, Vec3::Y);
    let (bu, bd, bh) = ((1.2, wide - 1.6), 2.0, 2.8);
    kit::workbench(&mut g, &mut rng, &inner_back, bu, bd, bh);
    kit::hanging_tools(&mut g, &mut rng, &inner_back, (bu.0 + 0.4, bu.1 - 0.4), 5.6);
    let top = bh + 0.22;
    for k in 0..3 {
        let o = inner_back.at(bu.0 + 0.8, top, 0.5 + k as f32 * 0.38);
        kit::cuboid(&mut g, Mat::Iron, kit::jitter(&mut rng, 0.06), o, Vec3::Y * 2.4, Vec3::X * 0.3, Vec3::Z * 0.26, 0.05);
    }
    kit::hammer(&mut g, inner_back.at(bu.1 - 2.6, top, 1.1), Vec3::Y, Vec3::X, 1.8);
    let flame = kit::lantern(&mut g, inner_rear.at(deep - 2.2, 6.2, 0.0), Vec3::Y);

    // Outside: finished tools hung on the long wall, the anvil and the grindstone out front.
    kit::hanging_tools(&mut g, &mut rng, &side, (1.8, 6.4), 5.4);
    let anvil = vec3(X1 + 2.4, Y0 + 2.6, 0.0);
    kit::anvil(&mut g, &mut rng, anvil, Vec3::Y);
    kit::grindstone(&mut g, &mut rng, vec3(X1 - 1.0, Y1 + 2.2, 0.0), Vec3::Y, 1.8);

    Model { geo: g, emitters: vec![(Emit::Sparks, anvil + Vec3::Z * 3.4), (Emit::Glow, flame)], spin: None }
}
