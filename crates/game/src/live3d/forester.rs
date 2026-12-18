//! The forester's lodge: a half-timbered cottage on a stone plinth under a tiled gable roof,
//! its gable to the front-left with a tiled porch on two posts over the door, and a stone
//! chimney at the back, as in the painting it replaces.
//!
//! What it shows follows what it does (raises young trees and plants them out): saplings
//! growing on in plank planters along the long side, and a water barrel by the porch to water
//! them.
use super::kit::{self, DOOR_H, DOOR_W, Frame, Gable, Hole, PLINTH, WALL};
use super::{Geo, Mat, Model, Rng};
use macroquad::prelude::*;

// The house, in model units around the node: the ridge runs along x.
const X0: f32 = -6.4;
const X1: f32 = 2.6;
const Y0: f32 = -4.6;
const Y1: f32 = 2.2;
// A cottage: lower eaves than the kit default, under a big roof as in the painting.
const EAVE_LOW: f32 = 7.0;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0xF0E5);
    let front = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let side = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);
    let (wide, deep) = (Y1 - Y0, X1 - X0);

    // The gable front: the door up two steps under the porch. The long side: a window.
    // The door a little left of the middle of the gable, as painted, so it shows between the
    // porch posts from the camera.
    let (door_u, door_z) = ((Y1 - Y0) * 0.42 - DOOR_W * 0.5, 0.8);
    let door = Hole {
        u: (door_u - 0.32, door_u + DOOR_W + 0.32),
        z: (door_z, door_z + DOOR_H + 0.42),
    };
    let window = Hole {
        u: (3.0, 6.0),
        z: (3.0, 5.8),
    };
    let plinth = PLINTH * 0.6;
    // The back two walls, which the map never shows: the walk goes round.
    let back_holes = kit::back_wall(wide, (3.0, 5.0), None);
    let rear_holes = kit::back_wall(deep, (3.0, 5.0), Some(0.3));
    for (f, len, holes) in [
        (&front, wide, vec![door]),
        (&side, deep, vec![window]),
        (&back, wide, back_holes.clone()),
        (&rear, deep, rear_holes.clone()),
    ] {
        kit::masonry(
            &mut g,
            &mut rng,
            f,
            len,
            (0.0, plinth),
            &holes,
            Mat::Limestone,
        );
        kit::plaster(&mut g, &mut rng, f, len, (plinth, EAVE_LOW - 0.5), &holes);
        kit::half_timber(&mut g, &mut rng, f, len, (plinth, EAVE_LOW - 0.5), &holes);
        f.boxed(
            &mut g,
            Mat::Oak,
            kit::jitter(&mut rng, 0.04),
            (-0.05, len + 0.05),
            (EAVE_LOW - 0.55, EAVE_LOW),
            (-WALL, 0.14),
            kit::BEVEL,
        );
    }
    kit::dress(&mut g, &mut rng, &back, &back_holes, true);
    kit::dress(&mut g, &mut rng, &rear, &rear_holes, true);
    kit::door(&mut g, &mut rng, &front, door_u, door_z, DOOR_W, DOOR_H);
    kit::steps(
        &mut g,
        &mut rng,
        &front,
        door_u - 0.6,
        door_u + DOOR_W + 0.6,
        2,
        door_z / 2.0,
        0.75,
    );
    kit::casement(
        &mut g,
        &side,
        window.u.0,
        window.z.0,
        window.u.1 - window.u.0,
        window.z.1 - window.z.0,
    );

    let roof = Gable {
        centre: vec2((X0 + X1) * 0.5, (Y0 + Y1) * 0.5),
        ridge: Vec3::X,
        half_len: deep * 0.5,
        half_span: wide * 0.5,
        eave: EAVE_LOW,
        tile: Mat::Tile,
    };
    roof.build(&mut g, &mut rng);
    roof.gable_end(&mut g, &mut rng, 1.0);
    roof.gable_end(&mut g, &mut rng, -1.0);
    let ridge = roof.ridge_z();
    kit::chimney(
        &mut g,
        &mut rng,
        vec2(X0 + 1.7, (Y0 + Y1) * 0.5 + 0.9),
        ridge - 2.0,
        ridge + 1.8,
        2.4,
        Mat::Limestone,
    );

    // The porch: a tiled lean-to off the gable over the door, on two posts and a beam. It is
    // shallow and set a little right of the door, so the right post (seen across the porch)
    // stands clear of the doorway.
    let mid = Y0 + door_u + DOOR_W * 0.5 + 0.6;
    let half = 2.9;
    let reach = 2.0;
    let pitch = 0.45;
    let top = vec3(X1, mid, 7.0);
    kit::lean_to(
        &mut g,
        &mut rng,
        Mat::Tile,
        top,
        Vec3::Y,
        half,
        Vec3::X,
        pitch,
        reach,
    );
    let px = X1 + reach - 0.45;
    let under = top.z - (px - X1) * pitch.tan() - 0.2;
    for y in [mid - half + 0.4, mid + half - 0.4] {
        kit::post(&mut g, &mut rng, vec3(px, y, 0.0), under - 0.45, 1.0);
    }
    kit::cuboid(
        &mut g,
        Mat::Oak,
        0.95,
        vec3(px - 0.4, mid - half + 0.05, under - 0.6),
        Vec3::X * 0.8,
        Vec3::Y * (half * 2.0 - 0.1),
        Vec3::Z * 0.65,
        kit::BEVEL,
    );

    // Water for the young trees by the porch, and the trees growing on along the long side.
    kit::barrel(&mut g, &mut rng, vec3(4.0, 3.1, 0.0), 1.0, 2.3, Mat::Water);
    for (i, x) in [-3.9f32, -1.4, 1.1].into_iter().enumerate() {
        let tree = 5.0 + 0.4 * (i % 2) as f32;
        kit::planter(&mut g, &mut rng, vec3(x, 4.0, 0.0), 2.2, 1.5, tree);
    }

    for (x, y, size) in [
        (-5.4, 4.25, 1.23),
        (-3.8, 5.65, 0.64),
        (2.65, 4.8, 0.95),
        (4.6, -4.35, 1.34),
        (5.5, -3.3, 0.63),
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
