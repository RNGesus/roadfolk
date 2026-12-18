//! The well: a round wall of big stone blocks under a little tiled roof on two oak posts, with
//! a windlass and a bucket on its rope, as in the painting it replaces.
//!
//! What it shows follows what it does (draws water): water down the shaft, the rope wound on the
//! windlass with its crank, and the bucket hanging over the shaft. It fills its footprint, as
//! the painted well does: the old modelled well looked small beside it.
use super::kit::{self, Gable};
use super::{Geo, Mat, Model, Rng};
use macroquad::prelude::*;
use std::f32::consts::TAU;

/// The shaft's centre, the wall's outer radius and its height.
const C: Vec2 = Vec2::new(0.4, 0.0);
const R: f32 = 2.9;
const WALL_H: f32 = 3.5;
/// Height of the roof's eave beams.
const EAVE: f32 = 9.05;

/// Five bucket heights, played down and back up once per batch of water.
const STEPS: usize = 4;
pub fn model() -> Model {
    let mut m = build(0.);
    m.poses = (0..=STEPS)
        .map(|i| build(i as f32 / STEPS as f32).geo)
        .collect();
    m
}

pub fn phase(remaining: u32) -> f32 {
    let sim::Job::Produce { ticks, .. } = sim::BuildingKind::Well.spec().job else {
        unreachable!()
    };
    let t = remaining as f32 / ticks as f32;
    let step = (STEPS as f32 * (0.5 - 0.5 * (TAU * t).cos())).round();
    (step + 0.5) / (STEPS + 1) as f32
}

fn build(depth: f32) -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x3E11);
    let c = C.extend(0.0);

    // The wall: four courses of big blocks round the shaft, staggered, then a coping of flat
    // stones a little wider.
    let (n, courses, thick) = (10, 4, 0.9);
    let ch = (WALL_H - 0.35) / courses as f32;
    for k in 0..courses {
        for i in 0..n {
            let a = (i as f32 + if k % 2 == 0 { 0.0 } else { 0.5 }) / n as f32 * TAU;
            let radial = vec3(a.cos(), a.sin(), 0.0);
            let tangent = vec3(-a.sin(), a.cos(), 0.0);
            let len = TAU * (R - thick * 0.5) / n as f32 - 0.1;
            let o =
                c + radial * (R - thick) - tangent * (len * 0.5) + Vec3::Z * (k as f32 * ch + 0.02);
            kit::cuboid(
                &mut g,
                Mat::Rock,
                kit::jitter(&mut rng, 0.07) * 1.06,
                o,
                tangent * len,
                radial * thick,
                Vec3::Z * (ch - 0.06),
                kit::BEVEL,
            );
        }
    }
    let m = 9;
    for i in 0..m {
        let a = (i as f32 + 0.25) / m as f32 * TAU;
        let radial = vec3(a.cos(), a.sin(), 0.0);
        let tangent = vec3(-a.sin(), a.cos(), 0.0);
        let len = TAU * (R - 0.5) / m as f32 - 0.08;
        let o = c + radial * (R - thick - 0.12) - tangent * (len * 0.5) + Vec3::Z * (WALL_H - 0.37);
        kit::cuboid(
            &mut g,
            Mat::Rock,
            kit::jitter(&mut rng, 0.05) * 1.12,
            o,
            tangent * len,
            radial * (thick + 0.3),
            Vec3::Z * 0.4,
            kit::BEVEL,
        );
    }
    // The shaft: dark stone going down to the water.
    // Keep the lining just inside the flat block faces. Run its profile downwards
    // so the normals face into the shaft and receive light from the opening.
    let inner = R - thick - 0.05;
    // The recessed bed of mortar closes the joints between the rectangular blocks.
    kit::lathe(
        &mut g,
        Mat::Mortar,
        0.77,
        c,
        Vec3::Z,
        &[
            (R - 0.32, 0.03),
            (R - 0.32, WALL_H - 0.24),
            (inner, WALL_H - 0.24),
        ],
        32,
    );
    kit::lathe(
        &mut g,
        Mat::Mortar,
        0.55,
        c,
        Vec3::Z,
        &[(inner, WALL_H - 0.24), (inner, 0.5)],
        32,
    );
    kit::disc(
        &mut g,
        Mat::Water,
        0.9,
        c + Vec3::Z * (WALL_H - 1.4),
        Vec3::Z,
        inner + 0.05,
        22,
    );

    // Two oak posts on stone pads either side of the shaft, carrying the roof frame.
    let py = R + 0.45;
    for y in [-py, py] {
        kit::post(&mut g, &mut rng, vec3(C.x, y, 0.0), EAVE, 0.85);
    }
    // Tie beams across the post tops and wall plates under the eaves.
    let span = 1.68;
    for y in [-py, py] {
        kit::block(
            &mut g,
            Mat::Oak,
            0.95,
            vec3(C.x - span, y - 0.3, EAVE - 0.55),
            vec3(C.x + span, y + 0.3, EAVE),
            kit::BEVEL,
        );
        for s in [-1.0f32, 1.0] {
            let foot = vec3(C.x + s * 0.4, y, EAVE - 2.2);
            kit::strut(
                &mut g,
                Mat::Oak,
                foot,
                vec3(C.x + s * 1.9, y, EAVE - 0.5),
                Vec3::Y * y.signum(),
                0.36,
            );
        }
    }
    for x in [C.x - span + 0.3, C.x + span - 0.3] {
        kit::block(
            &mut g,
            Mat::Oak,
            0.95,
            vec3(x - 0.3, -py - 0.5, EAVE),
            vec3(x + 0.3, py + 0.5, EAVE + 0.45),
            kit::BEVEL,
        );
    }
    let roof = Gable {
        centre: C,
        ridge: Vec3::Y,
        half_len: py + 0.4,
        half_span: span,
        eave: EAVE + 0.4,
        tile: Mat::Tile,
    };
    roof.build(&mut g, &mut rng);
    // An open truss at each end: a king post and two rafters showing under the tiles.
    let ridge = roof.ridge_z();
    for y in [-py, py] {
        kit::block(
            &mut g,
            Mat::Oak,
            0.9,
            vec3(C.x - 0.25, y - 0.25, EAVE),
            vec3(C.x + 0.25, y + 0.25, ridge - 0.2),
            kit::BEVEL,
        );
    }

    // The windlass: a log axle between the posts, the rope wound round its middle, a crank on
    // the right-hand post.
    let axle_z = 6.8;
    let (a0, a1) = (vec3(C.x, -py + 0.5, axle_z), vec3(C.x, py + 0.2, axle_z));
    kit::rod(&mut g, Mat::Bark, Mat::Endgrain, 1.0, a0, a1, 0.5, 12);
    for i in -3..=3 {
        let start = vec3(C.x, i as f32 * 0.22, axle_z);
        kit::lathe(
            &mut g,
            Mat::Sack,
            1.12,
            start,
            Vec3::Y,
            &[(0.53, -0.12), (0.72, -0.06), (0.72, 0.06), (0.53, 0.12)],
            12,
        );
    }
    let crank = vec3(C.x, py + 0.65, axle_z);
    kit::rod(&mut g, Mat::Iron, Mat::Iron, 1.0, a1, crank, 0.14, 6);
    // Pay out one drum radius of rope per radian of the crank.
    let drop = depth * 1.98;
    let turn = drop / 0.72;
    let grip = crank + vec3(-turn.sin(), 0., -turn.cos()) * 1.28;
    kit::rod(&mut g, Mat::Iron, Mat::Iron, 1.0, crank, grip, 0.15, 6);
    kit::rod(
        &mut g,
        Mat::Plank,
        Mat::Plank,
        1.0,
        grip,
        grip + Vec3::Y * 0.88,
        0.20,
        8,
    );

    // The bucket hangs from the outer turn of rope and dips just below the water.
    let bucket = vec3(C.x + 0.72, 0.0, WALL_H + 0.38 - drop);
    kit::rope(
        &mut g,
        Mat::Sack,
        vec3(bucket.x, 0.0, axle_z),
        bucket + Vec3::Z * 1.72,
        0.12,
    );
    kit::barrel(&mut g, &mut rng, bucket, 0.84, 1.24, Mat::Water);
    let handle: Vec<Vec3> = (0..=6)
        .map(|i| {
            let t = i as f32 / 6.0 * std::f32::consts::PI;
            bucket + vec3(0.0, -0.84 * t.cos(), 1.1 + 0.66 * t.sin())
        })
        .collect();
    for w in handle.windows(2) {
        kit::rod(&mut g, Mat::Iron, Mat::Iron, 1.0, w[0], w[1], 0.09, 6);
    }

    // Field stones, bushes and flowers round the foot, as painted.
    kit::stone(
        &mut g,
        &mut rng,
        Mat::Rock,
        vec3(4.9, -3.8, 0.0),
        vec3(1.4, 1.2, 0.85),
        0.4,
    );
    kit::stone(
        &mut g,
        &mut rng,
        Mat::Rock,
        vec3(3.6, 5.2, 0.0),
        vec3(1.3, 1.1, 0.75),
        -0.3,
    );
    kit::bush(&mut g, &mut rng, vec3(-3.0, 4.6, 0.0), 2.0);
    kit::bush(&mut g, &mut rng, vec3(-2.6, -4.6, 0.0), 1.8);
    for (x, y, size) in [
        (4.24, 2.12, 1.35),
        (3.7, 3.98, 1.0),
        (3.85, -3.25, 1.3),
        (3.65, -1.88, 0.73),
        (-2.0, 3.6, 1.5),
        (-1.6, -3.9, 1.26),
        (-3.3, -1.3, 0.9),
    ] {
        kit::verge(&mut g, &mut rng, vec2(x, y), size);
    }
    for (x, y) in [(4.0, 1.6), (-3.8, 3.2), (3.2, -4.6), (-1.6, -5.4)] {
        flower(&mut g, vec3(x, y, 0.0));
    }

    Model {
        geo: g,
        emitters: vec![],
        spin: None,
        lamp: None,
        ..Default::default()
    }
}

/// A daisy on a short stem at `at`.
fn flower(g: &mut Geo, at: Vec3) {
    kit::rod(
        g,
        Mat::Leaf,
        Mat::Leaf,
        0.8,
        at,
        at + Vec3::Z * 0.9,
        0.06,
        4,
    );
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU;
        let p = at + Vec3::Z * 0.9 + vec3(a.cos(), a.sin(), 0.0) * 0.22;
        kit::ball(g, Mat::Plaster, 1.1, p, 0.17, 0.5);
    }
    kit::ball(g, Mat::Ochre, 1.0, at + Vec3::Z * 0.95, 0.12, 0.8);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_descends_to_the_water_and_returns_to_rest() {
        let sim::Job::Produce { ticks, .. } = sim::BuildingKind::Well.spec().job else {
            unreachable!()
        };
        let m = model();
        let frame = |remaining| (phase(remaining) * m.poses.len() as f32) as usize;
        assert_eq!(frame(0), 0);
        assert_eq!(frame(ticks), 0);
        assert_eq!(frame(ticks / 2), STEPS);
        for t in 0..ticks / 2 {
            assert_eq!(frame(t), frame(ticks - t));
            assert!(frame(t + 1) >= frame(t) && frame(t + 1) <= frame(t) + 1);
        }
        let water = |geo: &Geo| {
            geo.vertices
                .iter()
                .filter(|v| v.color[..3] == Mat::Water.rgb())
                .map(|v| v.position.z)
                .fold(0., f32::max)
        };
        assert!(water(&m.poses[0]) > WALL_H);
        assert!(water(&m.poses[STEPS]) < WALL_H);
    }
}
