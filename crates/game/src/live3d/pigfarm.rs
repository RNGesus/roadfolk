//! The pig farm: an open-fronted sty under a mossy roof at the back, two muddy pens fenced in
//! front of it, and hay stacked beside, as in the painting it replaces. The painting's pens are
//! cramped; these fill the footprint, so the game's live pigs (see `herds`) have room to root
//! about. The pens are empty here: the game puts the pigs in.
//!
//! What it shows follows what it does (raises pigs on grain and water): straw in the sty, a
//! feed trough and a water trough in the pens, and hay bales stacked by the sty.
use super::kit::{self, Frame, Gable, WALL};
use super::{Geo, Mat, Model, Pen, Rng};
use macroquad::prelude::*;

// The sty, in model units around the node: the ridge runs along y, open to +x.
const X0: f32 = -7.0;
const X1: f32 = -0.3;
const Y0: f32 = -7.5;
const Y1: f32 = 1.4;
/// Low, as the painting's squat sty: just over the keeper's head.
const EAVE: f32 = 6.6;
/// The pens: in front of the sty (the back pen) and in front of the hay (the front pen, whose
/// gate opens towards the flag).
const PX0: f32 = 0.4;
const EDGE: f32 = 7.4;
const SPLIT: f32 = 0.0;

const GATE: (f32, f32) = (3.4, 6.3);
pub const PENS: [Pen; 2] = [
    Pen {
        lo: [PX0 + 0.5, -EDGE + 2.0],
        hi: [EDGE - 0.6, SPLIT - 0.6],
        gate: None,
    },
    Pen {
        lo: [PX0 + 1.8, SPLIT + 0.6],
        hi: [EDGE - 0.6, EDGE - 0.6],
        gate: Some([EDGE + 0.3, (GATE.0 + GATE.1) * 0.5]),
    },
];

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x9165);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let side = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);
    let footing = 0.9;
    // The back two walls, which the map never shows: the walk goes round.
    let back_holes = kit::back_wall(wide, (3.0, 4.8), None);
    let rear_holes = kit::back_wall(deep, (3.0, 4.8), None);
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
        kit::half_timber(&mut g, &mut rng, f, len, (footing, EAVE - 0.5), &holes);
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
    for (f, holes) in [(&back, &back_holes), (&rear, &rear_holes)] {
        for hole in holes {
            kit::shed_window(&mut g, &mut rng, f, hole);
        }
    }
    // The open front: corner posts and an eave beam.
    // A hair proud of the walls' ends, so the two don't flicker.
    for y in [Y0 + 0.45, Y1 - 0.45] {
        kit::post(&mut g, &mut rng, vec3(X1 - 0.41, y, 0.0), EAVE - 0.5, 0.9);
    }
    kit::block(
        &mut g,
        Mat::Oak,
        0.95,
        vec3(X1 - 0.95, Y0, EAVE - 0.6),
        vec3(X1 + 0.05, Y1, EAVE),
        kit::BEVEL,
    );
    let roof = Gable {
        centre: vec2((X0 + X1) * 0.5, (Y0 + Y1) * 0.5),
        ridge: Vec3::Y,
        half_len: wide * 0.5,
        half_span: deep * 0.5,
        eave: EAVE,
        tile: Mat::Moss,
    };
    roof.build(&mut g, &mut rng);
    roof.gable_end(&mut g, &mut rng, 1.0);
    roof.gable_end(&mut g, &mut rng, -1.0);
    // Straw bedding in the sty, heaped at the back.
    kit::block(
        &mut g,
        Mat::Hay,
        1.25,
        vec3(X0 + WALL, Y0 + WALL, 0.0),
        vec3(X1, Y1 - WALL, 0.25),
        0.0,
    );
    // Clear of the walls (a wider heap came out through the plinth) and forward, where the map's
    // camera sees it under the low eave.
    kit::straw_heap(&mut g, vec3(X1 - 2.6, Y0 + 3.2, 0.2), 2.2, 1.9, 1.7);

    // The pens: mud inside a post-and-rail fence, split by a fence across the middle, a gap in
    // the front fence for the pigs to leave by.
    // Laid as a grid of small faces, not one big box top: the walk traces the sun and sky at the
    // corners, and one face's corners all sit in the fences' shade, which darkened the whole pen.
    let (lo, hi) = (vec2(PX0, -EDGE + 0.2), vec2(EDGE - 0.2, EDGE - 0.2));
    let (nx, ny) = (
        ((hi.x - lo.x) / 1.2).ceil() as usize,
        ((hi.y - lo.y) / 1.2).ceil() as usize,
    );
    g.one_part(|g| {
        for i in 0..nx {
            for j in 0..ny {
                let at = |a: usize, b: usize| {
                    (lo + (hi - lo) * vec2(a as f32 / nx as f32, b as f32 / ny as f32)).extend(0.08)
                };
                let ps = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                g.face(Mat::Mud, 1.0, Vec3::Z, &ps, &ps.map(|p| p.truncate()));
            }
        }
    });
    // Wallows churned darker in it, ragged and fading out into the pen's mud, not stamped
    // round puddles.
    let mut churn = Rng::new(0x3A11);
    for (c, r) in [
        (vec2(2.6, -3.4), 2.0f32),
        (vec2(4.4, 3.9), 1.6),
        (vec2(1.4, -1.2), 1.1),
    ] {
        kit::wallow(&mut g, &mut churn, c.extend(0.09), r);
    }
    let h = 1.7;
    // Wide enough for a grown pig (about 1.9 across) to pass between the posts.
    let gate = GATE;
    kit::fence(
        &mut g,
        &mut rng,
        vec3(PX0, -EDGE, 0.0),
        vec3(EDGE, -EDGE, 0.0),
        h,
    );
    kit::fence(
        &mut g,
        &mut rng,
        vec3(EDGE, -EDGE, 0.0),
        vec3(EDGE, gate.0, 0.0),
        h,
    );
    kit::fence(
        &mut g,
        &mut rng,
        vec3(EDGE, gate.1, 0.0),
        vec3(EDGE, EDGE, 0.0),
        h,
    );
    kit::fence(
        &mut g,
        &mut rng,
        vec3(PX0, EDGE, 0.0),
        vec3(EDGE, EDGE, 0.0),
        h,
    );
    kit::fence(
        &mut g,
        &mut rng,
        vec3(PX0, SPLIT, 0.0),
        vec3(EDGE, SPLIT, 0.0),
        h,
    );
    kit::fence(
        &mut g,
        &mut rng,
        vec3(PX0, SPLIT, 0.0),
        vec3(PX0, EDGE, 0.0),
        h,
    );
    kit::fence(
        &mut g,
        &mut rng,
        vec3(X1, -EDGE, 0.0),
        vec3(PX0, -EDGE, 0.0),
        h,
    );

    // Feed and water troughs along the back fences, out of the pigs' way.
    kit::trough(
        &mut g,
        &mut rng,
        vec3(PX0 + 0.9, 3.6, 0.0),
        Vec3::Y,
        3.6,
        1.2,
        0.8,
        Mat::Hay,
    );
    kit::trough(
        &mut g,
        &mut rng,
        vec3(3.0, -EDGE + 0.9, 0.0),
        Vec3::X,
        3.4,
        1.1,
        0.75,
        Mat::Water,
    );

    // Hay stacked by the sty.
    let d = Vec3::X;
    for (x, y, z) in [
        (-5.8, 3.3, 0.0),
        (-5.8, 5.8, 0.0),
        (-3.4, 4.5, 0.0),
        (-5.8, 4.55, 1.5),
        (-3.2, 6.6, 0.0),
    ] {
        kit::hay_bale(
            &mut g,
            &mut rng,
            vec3(x, y, z),
            if (x + y) as i32 % 2 == 0 { d } else { Vec3::Y },
            vec3(2.4, 1.5, 1.5),
        );
    }
    kit::bush(&mut g, &mut rng, vec3(-6.4, 6.6, 0.0), 1.3);

    Model {
        geo: g,
        pens: PENS.to_vec(),
        ..Default::default()
    }
}
