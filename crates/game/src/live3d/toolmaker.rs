//! The toolmaker's workshop: a broad half-timbered shop under a slate gable roof, its gable to
//! the front-left standing wide open on two stout posts over a flagged floor, and a tall stone
//! forge chimney at the back-left, as in the painting it replaces (`metalworks.png`).
//!
//! What it shows follows what it does (makes tools from iron and planks): a workbench in the bay
//! with iron bars, tongs and a hammer on it, a rack of tools on the back wall, a lantern lighting
//! the bay, finished tools hung on the outside wall, and the anvil and grindstone out front.
use super::kit::{self, Frame, Gable, WALL};
use super::{Emit, Geo, Mat, Model, Rng};
use macroquad::prelude::*;

// The shop, in model units around the node: the ridge runs along x, the open gable faces +x.
// It fills its footprint as painted, but the open bay is only the front of it: a partition at
// `XB` closes off the forge room under the chimney, so the bay stays shallow enough for the
// camera to see its back wall under the gable's tie beam.
const X0: f32 = -5.6;
const X1: f32 = 3.0;
const XB: f32 = -1.4;
const Y0: f32 = -6.6;
const Y1: f32 = 5.4;
const EAVE: f32 = 7.0;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x7001);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let side = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);
    // A stone footing to about waist height (it shows inside the bay too), plaster and oak above.
    let footing = 2.2;
    // The back two walls, which the map never shows: the walk goes round.
    let back_holes = kit::back_wall(wide, (3.2, 5.0), None);
    let rear_holes = kit::back_wall(deep, (3.2, 5.0), Some(0.3));
    for (f, len, holes) in [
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
        kit::plaster(&mut g, &mut rng, f, len, (footing, EAVE - 0.5), &holes);
        // The long wall is plain plaster between its corner posts, as painted, so the finished
        // tools hung on it read.
        if !std::ptr::eq(f, &side) {
            kit::half_timber(&mut g, &mut rng, f, len, (footing, EAVE - 0.5), &holes);
        }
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
    kit::dress(&mut g, &mut rng, &back, &back_holes, true);
    kit::dress(&mut g, &mut rng, &rear, &rear_holes, true);
    // An oak post up the back corner of the long wall, where its plaster stops.
    side.boxed(
        &mut g,
        Mat::Oak,
        kit::jitter(&mut rng, 0.04),
        (deep - 0.75, deep + 0.05),
        (footing, EAVE - 0.5),
        (-WALL, 0.2),
        kit::BEVEL,
    );
    // Big corner stones at the back, as painted.
    for y in [Y0, Y1] {
        let shade = kit::jitter(&mut rng, 0.06);
        kit::block(
            &mut g,
            Mat::Limestone,
            shade,
            vec3(X0 - 0.5, y - 0.8, 0.0),
            vec3(X0 + 0.9, y + 0.8, 1.3),
            kit::BEVEL * 1.5,
        );
    }

    // The partition closing off the forge room: stone below, plaster above, like the walls.
    let partition = Frame::new(vec3(XB, Y0 + WALL, 0.0), Vec3::Y, Vec3::X);
    let inside = wide - 2.0 * WALL;
    kit::masonry(
        &mut g,
        &mut rng,
        &partition,
        inside,
        (0.0, footing),
        &[],
        Mat::Limestone,
    );
    kit::plaster(&mut g, &mut rng, &partition, inside, (footing, EAVE), &[]);

    // The flagged floor of the bay, running out a little past the posts.
    let (fx0, fx1, fy0, fy1) = (XB, X1 + 1.0, Y0 + WALL, Y1 - WALL);
    let (nx, ny) = (4, 6);
    let (sx, sy) = ((fx1 - fx0) / nx as f32, (fy1 - fy0) / ny as f32);
    for i in 0..nx {
        for j in 0..ny {
            let o = vec3(fx0 + i as f32 * sx, fy0 + j as f32 * sy, 0.0);
            let shade = kit::jitter(&mut rng, 0.08);
            kit::block(
                &mut g,
                Mat::Limestone,
                shade,
                o + vec3(0.06, 0.06, 0.0),
                o + vec3(sx - 0.06, sy - 0.06, 0.24),
                0.08,
            );
        }
    }

    // The open gable: two stout posts on stone pads with block capitals, braced into the tie
    // beam under the gable.
    let w = 1.25;
    for (y, b) in [(Y0 + 0.65, 1.0f32), (Y1 - 0.65, -1.0)] {
        // A hair proud of the walls' ends, so the two don't flicker.
        kit::post(&mut g, &mut rng, vec3(X1 - 0.61, y, 0.0), EAVE - 0.7, w);
        let c = vec3(X1 - 0.65, y, EAVE - 0.75);
        kit::block(
            &mut g,
            Mat::Oak,
            1.0,
            c - vec3(0.85, 0.85, 0.0),
            c + vec3(0.85, 0.85, 0.7),
            kit::BEVEL,
        );
        let foot = vec3(X1 - 0.3, y + b * w * 0.5, EAVE - 2.9);
        kit::strut(
            &mut g,
            Mat::Oak,
            foot,
            foot + vec3(0.0, b * 2.2, 2.2),
            Vec3::X,
            0.5,
        );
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
    kit::chimney(
        &mut g,
        &mut rng,
        vec2(X0 + 1.3, Y0 + 2.0),
        ridge - 4.5,
        ridge + 1.2,
        2.7,
        Mat::Limestone,
    );

    // In the bay, along the back wall: the tool rack on the left and the workbench to its right
    // with the work on it, both low enough to show under the gable's tie beam (the camera looks
    // down past it onto only the lower few units of the back wall), and the lantern on the left
    // post lighting them.
    kit::hanging_tools(&mut g, &mut rng, &partition, (0.6, 3.8), 4.4);
    let bench_at = Frame::new(vec3(XB + 0.1, Y0 + WALL, 0.0), Vec3::Y, Vec3::X);
    let (bu, bd, bh) = ((4.0, 7.4), 1.6, 2.6);
    kit::workbench(&mut g, &mut rng, &bench_at, bu, bd, bh);
    g.station = Some(kit::Station {
        at: bench_at.at(5.5, 0.25, bd + 0.96),
        outward: -Vec3::X,
    });
    let top = bh + 0.22;
    // A bundle of iron bars (the iron coming in), a pair of tongs and a hammer.
    for k in 0..3 {
        let o = bench_at.at(
            bu.0 + 0.3,
            top + if k == 1 { 0.26 } else { 0.0 },
            0.5 + k as f32 * 0.34 - if k == 1 { 0.17 } else { 0.0 },
        );
        kit::cuboid(
            &mut g,
            Mat::Iron,
            kit::jitter(&mut rng, 0.08),
            o,
            Vec3::Y * 1.3,
            Vec3::X * 0.3,
            Vec3::Z * 0.26,
            0.05,
        );
    }
    let tongs = bench_at.at(bu.0 + 1.85, top + 0.1, 0.5);
    kit::rod(
        &mut g,
        Mat::Iron,
        Mat::Iron,
        1.0,
        tongs,
        tongs + vec3(0.5, 1.5, 0.0),
        0.1,
        5,
    );
    kit::rod(
        &mut g,
        Mat::Iron,
        Mat::Iron,
        1.0,
        tongs + vec3(0.5, 0.0, 0.0),
        tongs + vec3(0.0, 1.5, 0.0),
        0.1,
        5,
    );
    kit::hammer(
        &mut g,
        bench_at.at(bu.1 - 0.4, top + 0.12, 0.15),
        Vec3::X,
        -Vec3::Y,
        1.3,
    );
    let flame = kit::lantern(&mut g, vec3(X1 - 0.65, Y0 + 0.65 + w * 0.5, 5.0), Vec3::Y);

    // Outside: finished tools hung on the long wall, the anvil and the grindstone out front.
    kit::hanging_tools(&mut g, &mut rng, &side, (1.8, 6.4), 5.3);
    let anvil = vec3(X1 + 2.6, Y0 + 2.4, 0.0);
    kit::anvil(&mut g, &mut rng, anvil, Vec3::Y);
    kit::grindstone(
        &mut g,
        &mut rng,
        vec3(X1 + 2.0, Y1 - 0.9, 0.0),
        Vec3::Y,
        1.8,
    );

    Model {
        geo: g,
        emitters: vec![(Emit::Sparks, anvil + Vec3::Z * 3.4), (Emit::Glow, flame)],
        spin: None,
        lamp: Some((flame + Vec3::Y * 0.6, 1.5)),
        ..Default::default()
    }
}
