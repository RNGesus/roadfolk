//! The donkey breeder: a half-timbered stable under a mossy roof at the back, an open tiled
//! shelter against its gable over the hay, and a big fenced paddock filling the front of the
//! footprint, as in the painting it replaces. The painting is small and cramped; the paddock
//! here gives the game's live donkeys (see `herds`) room to walk. It is empty: the game puts the
//! donkeys in.
//!
//! What it shows follows what it does (raises donkeys on grain and water): hay under the
//! shelter, a water trough and a manger in the paddock, sacks of grain by the stable door.
use super::kit::{self, DOOR_H, DOOR_W, Frame, Gable, Hole, WALL};
use super::{Geo, Mat, Model, Pen, Rng};
use macroquad::prelude::*;

// The stable, in model units around the node: the ridge runs along y, the gable faces +y.
const X0: f32 = -7.0;
const X1: f32 = -1.4;
const Y0: f32 = -7.4;
const Y1: f32 = 0.6;
const EAVE: f32 = 6.8;
/// The paddock's back fence, and the fence splitting it.
const PX0: f32 = -0.6;
const EDGE: f32 = 7.4;
const SPLIT: f32 = 0.0;

const GATE: (f32, f32) = (1.8, 4.9);
pub const PENS: [Pen; 2] = [
    // Long enough along y for a grown donkey to walk a few steps (`herds::walk_room`): its
    // muzzle may reach between the rails.
    Pen {
        lo: [PX0 + 2.0, -EDGE + 0.4],
        hi: [EDGE - 0.7, SPLIT - 0.4],
        gate: None,
    },
    Pen {
        lo: [PX0 + 2.0, SPLIT + 0.4],
        hi: [EDGE - 0.7, EDGE - 0.4],
        gate: Some([(GATE.0 + GATE.1) * 0.5, EDGE + 0.3]),
    },
];

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0xD0E7);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let long = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let gable = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);

    let window = Hole {
        u: (1.4, 3.2),
        z: (3.0, 4.8),
    };
    // The door stops short of the corner post (the opening must leave it clear).
    let (door_u, door_z) = (4.3, 0.0);
    let door = Hole {
        u: (door_u - 0.32, door_u + DOOR_W + 0.6),
        z: (0.0, DOOR_H + 0.42),
    };
    let footing = 1.4;
    // The back two walls, which the map never shows: the walk goes round.
    let back_holes = kit::back_wall(wide, (3.0, 4.8), Some(0.0));
    let rear_holes = kit::back_wall(deep, (3.0, 4.8), None);
    for (f, len, holes) in [
        (&long, wide, vec![window, door]),
        (&gable, deep, vec![]),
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
    kit::dress(&mut g, &mut rng, &back, &back_holes, true);
    kit::dress(&mut g, &mut rng, &rear, &rear_holes, true);
    kit::window(
        &mut g,
        &mut rng,
        &long,
        window.u.0,
        window.z.0,
        window.u.1 - window.u.0,
        window.z.1 - window.z.0,
    );
    // A stable door in two leaves, the top one open.
    kit::door(
        &mut g,
        &mut rng,
        &long,
        door_u,
        door_z,
        DOOR_W + 0.3,
        DOOR_H,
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

    // The shelter against the gable: a tiled lean-to on posts over the hay.
    let (reach, pitch) = (4.6, 0.4);
    let top = vec3((X0 + X1) * 0.5, Y1, EAVE - 0.5);
    kit::lean_to(
        &mut g,
        &mut rng,
        Mat::Tile,
        top,
        Vec3::X,
        deep * 0.5 - 0.2,
        Vec3::Y,
        pitch,
        reach,
    );
    let py = Y1 + reach - 0.5;
    let under = top.z - (py - Y1) * pitch.tan() - 0.2;
    for x in [X0 + 0.7, X1 - 0.5] {
        kit::post(&mut g, &mut rng, vec3(x, py, 0.0), under - 0.5, 0.85);
    }
    kit::block(
        &mut g,
        Mat::Oak,
        0.95,
        vec3(X0 + 0.25, py - 0.45, under - 0.65),
        vec3(X1 - 0.05, py + 0.45, under),
        kit::BEVEL,
    );
    for (x, y, z, along) in [
        (-5.6, 2.2, 0.0, true),
        (-3.2, 2.2, 0.0, true),
        (-4.4, 2.2, 1.5, true),
        (-5.8, 4.2, 0.0, false),
    ] {
        kit::hay_bale(
            &mut g,
            &mut rng,
            vec3(x, y, z),
            if along { Vec3::X } else { Vec3::Y },
            vec3(2.3, 1.5, 1.5),
        );
    }
    kit::lathe(
        &mut g,
        Mat::Hay,
        0.95,
        vec3(-3.0, 4.4, 0.0),
        Vec3::Z,
        &[(1.6, 0.0), (1.2, 0.7), (0.5, 1.1), (0.0, 1.2)],
        12,
    );
    kit::sack(&mut g, &mut rng, vec3(X1 + 0.9, Y0 + 0.9, 0.0), 0.9, 1.8);

    // The paddock: packed earth inside a post-and-rail fence, a fence splitting off the back
    // pen, a gap in the front fence towards the flag.
    kit::block(
        &mut g,
        Mat::Soil,
        1.08,
        vec3(PX0, -EDGE + 0.2, 0.0),
        vec3(EDGE - 0.2, EDGE - 0.2, 0.06),
        0.0,
    );
    let h = 2.0;
    // Wide enough for a grown donkey (about 2.0 across) to pass between the posts.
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
        vec3(EDGE, EDGE, 0.0),
        h,
    );
    kit::fence(
        &mut g,
        &mut rng,
        vec3(PX0, EDGE, 0.0),
        vec3(gate.0, EDGE, 0.0),
        h,
    );
    kit::fence(
        &mut g,
        &mut rng,
        vec3(gate.1, EDGE, 0.0),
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
        vec3(PX0, -EDGE, 0.0),
        vec3(PX0, EDGE, 0.0),
        h,
    );
    kit::trough(
        &mut g,
        &mut rng,
        vec3(PX0 + 1.0, -4.2, 0.0),
        Vec3::Y,
        3.6,
        1.2,
        0.9,
        Mat::Water,
    );
    kit::trough(
        &mut g,
        &mut rng,
        vec3(PX0 + 1.0, 3.0, 0.0),
        Vec3::Y,
        3.2,
        1.2,
        1.0,
        Mat::Hay,
    );

    Model {
        geo: g,
        pens: PENS.to_vec(),
        ..Default::default()
    }
}
