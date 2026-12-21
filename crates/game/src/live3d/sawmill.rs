//! The sawmill: an open-fronted timber shed under a tiled gable roof, its gable to the front-left
//! standing open on two posts, a lower tiled lean-to along the front-right side, and a stone
//! chimney at the back, as in the painting it replaces.
//!
//! What it shows follows what it does (saws logs into planks): a log on the saw bench running
//! into the big circular blade, which turns while the mill works (the one moving part, baked as a
//! few frames), and the sawn planks stacked outside by the lean-to.
use super::kit::{self, Frame, Gable, WALL};
use super::{Emit, Geo, Mat, Model, Rng, Spin};
use macroquad::prelude::*;
use std::f32::consts::TAU;

// The shed, in model units around the node: the ridge runs along x, the open gable faces +x.
const X0: f32 = -7.2;
const X1: f32 = 4.6;
const Y0: f32 = -7.2;
const Y1: f32 = 0.2;
const EAVE: f32 = 7.6;
const TEETH: usize = 18;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x5A3B);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let side = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);
    let footing = 1.2;
    // The back two walls, which the map never shows: the walk goes round.
    let back_holes = kit::back_wall(wide, (3.0, 4.8), None);
    let rear_holes = kit::back_wall(deep, (3.0, 4.8), Some(0.0));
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
    kit::dress(&mut g, &mut rng, &back, &back_holes, true);
    kit::dress(&mut g, &mut rng, &rear, &rear_holes, true);

    // The open gable: two stout posts on stone pads, braced into the tie beam under the gable.
    let w = 1.0;
    for (y, b) in [(Y0 + 0.5, 1.0f32), (Y1 - 0.5, -1.0)] {
        // A hair proud of the walls' ends, so the two don't flicker.
        kit::post(&mut g, &mut rng, vec3(X1 - 0.46, y, 0.0), EAVE, w);
        let foot = vec3(X1 - 0.2, y + b * w * 0.5, EAVE - 2.4);
        kit::strut(
            &mut g,
            Mat::Oak,
            foot,
            foot + vec3(0.0, b * 2.0, 2.0),
            Vec3::X,
            0.42,
        );
    }
    let roof = Gable {
        centre: vec2((X0 + X1) * 0.5, (Y0 + Y1) * 0.5),
        ridge: Vec3::X,
        half_len: deep * 0.5,
        half_span: wide * 0.5,
        eave: EAVE,
        tile: Mat::Tile,
    };
    roof.build(&mut g, &mut rng);
    roof.gable_end(&mut g, &mut rng, 1.0);
    roof.gable_end(&mut g, &mut rng, -1.0);
    let ridge = roof.ridge_z();
    let smoke = kit::chimney(
        &mut g,
        &mut rng,
        vec2(X0 + 2.2, Y1 - 1.7),
        ridge - 2.6,
        ridge + 1.4,
        2.2,
        Mat::Limestone,
    );

    // The lean-to along the front-right side, on posts, over the barrel.
    let (lx0, lx1) = (X0 + 0.6, X1 - 1.0);
    let half = (lx1 - lx0) * 0.5;
    let (reach, pitch) = (4.6, 0.42);
    let top = vec3((lx0 + lx1) * 0.5, Y1, EAVE - 0.9);
    kit::lean_to(
        &mut g,
        &mut rng,
        Mat::Tile,
        top,
        Vec3::X,
        half,
        Vec3::Y,
        pitch,
        reach,
    );
    let py = Y1 + reach - 0.5;
    let under = top.z - (py - Y1) * pitch.tan() - 0.2;
    for x in [lx0 + 0.5, lx1 - 0.5] {
        kit::post(&mut g, &mut rng, vec3(x, py, 0.0), under - 0.5, 0.9);
    }
    kit::cuboid(
        &mut g,
        Mat::Oak,
        0.95,
        vec3(lx0 + 0.05, py - 0.45, under - 0.65),
        Vec3::X * (half * 2.0 - 0.1),
        Vec3::Y * 0.9,
        Vec3::Z * 0.65,
        kit::BEVEL,
    );
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(lx0 + 1.8, Y1 + 3.0, 0.0),
        1.05,
        2.3,
        Mat::Water,
    );

    // The saw bench in the open gable, the blade standing up through its slot, and a log on the
    // bench running into the blade.
    let (bx, bh) = (X1 + 0.5, 1.8);
    let mid = (Y0 + Y1) * 0.5;
    kit::bench(
        &mut g,
        &mut rng,
        vec3(bx, mid, 0.0),
        Vec3::Y,
        wide - 0.6,
        2.0,
        bh,
    );
    let (by, r) = (mid - 1.2, 2.5);
    let centre = vec3(bx - 0.2, by, bh + 1.15);
    // Turning so the teeth come down onto the log's end at the front, as a saw cuts.
    let blade = kit::saw_blade(&mut g, centre, -Vec3::X, r, TEETH);
    let log_r = 0.85;
    // The log is barked before it goes on the bench: pale fresh wood.
    kit::rod(
        &mut g,
        Mat::Plank,
        Mat::Endgrain,
        1.05,
        vec3(bx, by + r * 0.55, bh + log_r),
        vec3(bx, mid + 2.9, bh + log_r),
        log_r,
        10,
    );
    let dust = vec3(bx + 0.3, by + r * 0.6, bh + log_r * 1.6);

    // The sawn planks, stacked outside the lean-to to go out on the road.
    kit::plank_stack(
        &mut g,
        &mut rng,
        vec3(X1 + 1.0, Y1 + 2.4, 0.0),
        Vec3::X,
        3.6,
        3,
        5,
    );
    kit::plank_stack(
        &mut g,
        &mut rng,
        vec3(X1 + 1.6, Y1 + 5.0, 0.0),
        Vec3::X,
        3.2,
        2,
        3,
    );

    g.station = Some(kit::Station {
        at: vec3(bx - 1.46, mid + 1.16, 0.16),
        outward: Vec3::X,
    });
    let spin = Spin {
        vertices: blade,
        centre,
        axis: -Vec3::X,
        cycle: TAU / TEETH as f32,
    };
    kit::chips(&mut g, &mut rng, vec2(6.7, -4.1), vec2(0.24, 1.8));
    kit::verge(&mut g, &mut rng, vec2(-6.3, 5.2), 1.38);
    kit::verge(&mut g, &mut rng, vec2(-4.75, 5.1), 0.76);
    kit::verge(&mut g, &mut rng, vec2(6.45, -6.75), 0.9);

    Model {
        geo: g,
        emitters: vec![(Emit::Smoke, smoke), (Emit::Dust, dust)],
        spin: Some(spin),
        lamp: None,
        ..Default::default()
    }
}
