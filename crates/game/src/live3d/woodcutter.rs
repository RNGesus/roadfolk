//! The woodcutter's hut: a low half-timbered cabin under a mossy slab roof, its gable to the
//! front-right with the door, and the long front-left side opened into a log bay under the eave,
//! as in the painting it replaces.
//!
//! What it shows follows what it does (fells trees and brings in the logs): the felled logs
//! stacked end-on in the bay, and a chopping block with the axe bitten into it by the door.
use super::kit::{self, DOOR_H, DOOR_W, Frame, Gable, Hole, WALL};
use super::{Geo, Mat, Model, Rng};
use macroquad::prelude::*;

// The cabin, in model units around the node: the ridge runs along y, the gable faces +y.
const X0: f32 = -6.0;
const X1: f32 = 4.6;
const Y0: f32 = -6.0;
const Y1: f32 = 3.4;
// The back wall of the log bay along the front-left side.
const XW: f32 = 1.4;
// A hut: lower eaves than the kit default.
const EAVE: f32 = 7.0;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x3D0C);
    let (deep, long) = (X1 - X0, Y1 - Y0);
    let gable = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);
    // Its ends stop inside the end walls: flush with their outer faces, the boards' dark core
    // showed there as a slit down the plaster.
    let bay = Frame::new(vec3(XW, Y0 + 0.25, 0.0), Vec3::Y, Vec3::X);

    // The gable front: a plank door off-centre, over a low stone footing.
    let (door_u, door_z) = (5.2, 0.35);
    let door = Hole {
        u: (door_u - 0.32, door_u + DOOR_W + 0.32),
        z: (0.0, door_z + DOOR_H + 0.42),
    };
    let footing = 1.0;
    // The back two walls, which the map never shows: the walk goes round.
    let back_holes = kit::back_wall(long, (2.8, 4.6), None);
    let rear_holes = kit::back_wall(deep, (2.8, 4.6), Some(0.0));
    for (f, len, holes) in [
        (&gable, deep, vec![door]),
        (&back, long, back_holes.clone()),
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
    // The bay's back wall: rough boards, mostly hidden by the logs.
    kit::boards(
        &mut g,
        &mut rng,
        &bay,
        long - 0.5,
        (0.0, EAVE - 0.5),
        &[],
        Mat::Plank,
    );
    kit::door(&mut g, &mut rng, &gable, door_u, door_z, DOOR_W, DOOR_H);
    kit::steps(
        &mut g,
        &mut rng,
        &gable,
        door_u - 0.4,
        door_u + DOOR_W + 0.4,
        1,
        door_z,
        0.8,
    );

    // The bay's open side: stout corner posts on stone pads and an eave beam across them.
    for y in [Y0 + 0.5, Y1 - 0.5] {
        // A hair proud of the walls' ends, so the two don't flicker.
        kit::post(&mut g, &mut rng, vec3(X1 - 0.46, y, 0.0), EAVE - 0.5, 1.0);
    }
    kit::cuboid(
        &mut g,
        Mat::Oak,
        0.95,
        vec3(X1 - 1.0, Y0, EAVE - 0.6),
        Vec3::X * 1.05,
        Vec3::Y * long,
        Vec3::Z * 0.6,
        kit::BEVEL,
    );

    let roof = Gable {
        centre: vec2((X0 + X1) * 0.5, (Y0 + Y1) * 0.5),
        ridge: Vec3::Y,
        half_len: long * 0.5,
        half_span: deep * 0.5,
        eave: EAVE,
        tile: Mat::Moss,
    };
    roof.build(&mut g, &mut rng);
    roof.gable_end(&mut g, &mut rng, 1.0);
    roof.gable_end(&mut g, &mut rng, -1.0);

    // The felled trunks, cut to length and stacked end-on in the bay.
    let r = 1.35;
    kit::woodpile(
        &mut g,
        &mut rng,
        vec3((XW + X1) * 0.5 - 0.1, (Y0 + Y1) * 0.5, 0.0),
        Vec3::X,
        Vec3::Y,
        X1 - XW - 0.4,
        r,
        3,
        2,
    );

    // The chopping block by the door with the axe in it, and a round cut off a trunk.
    kit::chopping_block(
        &mut g,
        &mut rng,
        vec3(1.6, Y1 + 1.9, 0.0),
        1.3,
        1.5,
        vec3(-1.0, 0.4, 0.0),
    );
    kit::log(
        &mut g,
        &mut rng,
        vec3(3.9, Y1 + 2.5, 0.62),
        vec3(4.9, Y1 + 2.0, 0.62),
        0.62,
    );

    kit::chips(&mut g, &mut rng, vec2(3.42, 4.65), vec2(0.18, 1.0));
    kit::chips(&mut g, &mut rng, vec2(1.5, 6.05), vec2(1.64, 0.05));
    for (x, y, size) in [
        (5.45, -4.7, 1.18),
        (5.15, -3.1, 0.64),
        (5.45, 2.9, 0.95),
        (-5.2, 4.0, 1.26),
        (-3.9, 4.15, 0.6),
    ] {
        kit::verge(&mut g, &mut rng, vec2(x, y), size);
    }

    Model {
        geo: g,
        emitters: vec![],
        spin: None,
        lamp: None,
        ..Default::default()
    }
}
