//! The storehouse: a stone warehouse with a half-timbered upper storey under a honey-tiled gable
//! roof, its gable to the front-left with a wide arched doorway, and a stone chimney at the
//! back, as in the painting it replaces.
//!
//! What it shows follows what it does (keeps wares until they are wanted): sacks heaped in the
//! open doorway, more sacks waiting by the steps, and crates stacked along the long wall.
use super::kit::{self, Frame, Gable, WALL};
use super::{Geo, Mat, Model, Rng};
use macroquad::prelude::*;

// The house, in model units around the node: the ridge runs along x, the gable faces +x.
const X0: f32 = -6.6;
const X1: f32 = 4.6;
const Y0: f32 = -6.2;
const Y1: f32 = 4.2;
const EAVE: f32 = 7.4;
/// The stone ground floor; half-timbering above it.
const STONE: f32 = 4.3;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x5702);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let front = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let side = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);

    // The gable front: a small shuttered window, then the wide doorway up two steps.
    let (door_u, door_z, door_w, door_h) = (5.2, 0.7, 3.6, 4.9);
    let door = kit::arched_hole(door_u, door_z, door_w, door_h);
    let window = kit::Hole {
        u: (1.5, 3.3),
        z: (2.4, 4.2),
    };
    let small = kit::Hole {
        u: (4.6, 6.4),
        z: (5.1, 6.4),
    };
    // The back two walls, which the map never shows: the walk goes round.
    let back_holes = kit::back_wall(wide, (2.4, 4.2), Some(0.3));
    let rear_holes = kit::back_wall(deep, (2.4, 4.2), None);
    for (f, len, holes) in [
        (&front, wide, vec![window, door]),
        (&side, deep, vec![small]),
        (&back, wide, back_holes.clone()),
        (&rear, deep, rear_holes.clone()),
    ] {
        kit::masonry(
            &mut g,
            &mut rng,
            f,
            len,
            (0.0, STONE),
            &holes,
            Mat::Limestone,
        );
        kit::quoins(
            &mut g,
            &mut rng,
            f,
            len,
            (0.0, STONE),
            &holes,
            Mat::Limestone,
        );
        kit::plaster(&mut g, &mut rng, f, len, (STONE, EAVE - 0.5), &holes);
        kit::half_timber(&mut g, &mut rng, f, len, (STONE, EAVE - 0.5), &holes);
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
        &front,
        window.u.0,
        window.z.0,
        window.u.1 - window.u.0,
        window.z.1 - window.z.0,
    );
    kit::casement(
        &mut g,
        &side,
        small.u.0,
        small.z.0,
        small.u.1 - small.u.0,
        small.z.1 - small.z.0,
    );
    kit::arched_opening(
        &mut g,
        &mut rng,
        &front,
        door_u,
        door_z,
        door_w,
        door_h,
        3.4,
        Mat::Limestone,
    );
    kit::steps(
        &mut g,
        &mut rng,
        &front,
        door_u - 0.5,
        door_u + door_w + 0.5,
        2,
        door_z * 0.5,
        0.75,
    );

    let roof = Gable {
        centre: vec2((X0 + X1) * 0.5, (Y0 + Y1) * 0.5),
        ridge: Vec3::X,
        half_len: deep * 0.5,
        half_span: wide * 0.5,
        eave: EAVE,
        tile: Mat::Ochre,
    };
    roof.build(&mut g, &mut rng);
    roof.gable_end(&mut g, &mut rng, 1.0);
    roof.gable_end(&mut g, &mut rng, -1.0);
    let ridge = roof.ridge_z();
    kit::chimney(
        &mut g,
        &mut rng,
        vec2(X0 + 2.2, Y1 - 2.4),
        ridge - 2.8,
        ridge + 1.6,
        2.2,
        Mat::Limestone,
    );

    // Sacks heaped inside the doorway, more waiting by the steps.
    let inside = |u: f32, d: f32| front.at(door_u + u, door_z, -d);
    kit::sack(&mut g, &mut rng, inside(0.9, 1.6), 0.95, 1.9);
    kit::sack(&mut g, &mut rng, inside(2.6, 1.9), 1.0, 2.0);
    kit::sack(&mut g, &mut rng, inside(1.8, 2.6) + Vec3::Z * 0.1, 0.9, 1.8);
    kit::sack(&mut g, &mut rng, vec3(X1 + 1.5, Y0 + 1.2, 0.0), 1.0, 1.9);
    kit::sack(&mut g, &mut rng, vec3(X1 + 2.0, Y0 + 2.8, 0.0), 0.9, 1.7);

    // Crates stacked along the long wall.
    kit::crate_box(&mut g, &mut rng, vec3(2.4, Y1 + 1.5, 0.0), Vec3::X, 2.6);
    kit::crate_box(
        &mut g,
        &mut rng,
        vec3(-0.5, Y1 + 1.5, 0.0),
        vec3(1.0, 0.08, 0.0),
        2.5,
    );
    kit::crate_box(
        &mut g,
        &mut rng,
        vec3(1.0, Y1 + 1.4, 2.6),
        vec3(1.0, -0.1, 0.0),
        2.3,
    );
    // The small one at the stack's far end, clear of the steps (by the front corner it stood in
    // front of them).
    kit::crate_box(
        &mut g,
        &mut rng,
        vec3(-3.1, Y1 + 1.3, 0.0),
        vec3(1.0, 0.3, 0.0),
        2.0,
    );

    kit::shrub(&mut g, &mut rng, vec3(X0 + 1.0, Y1 + 1.6, 0.0), 1.8);
    kit::shrub(&mut g, &mut rng, vec3(X1 + 0.9, Y0 - 0.2, 0.0), 1.3);

    Model {
        geo: g,
        emitters: vec![],
        spin: None,
        lamp: None,
        ..Default::default()
    }
}
