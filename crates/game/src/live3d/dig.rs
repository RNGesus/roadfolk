//! A single buried pavement. Only the cut in the earth moves as the dig advances.
use super::{Geo, Mat, kit};
use macroquad::prelude::*;
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_4};

const SOIL: f32 = 0.92;
const POST: f32 = 5.1;
const RIGHT: Vec3 = vec3(-FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0);
const FRONT: Vec3 = vec3(FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0);

pub(super) fn model() -> super::Model {
    // All poses share one map shadow and occlusion bake. Leave the entire floor
    // exposed for that bake, and omit anything which could shadow a bare post.
    let floor = SOIL - crate::tune::get("dig.depth");
    let geo = site(3, false, false, floor);
    let poses = (1..=sim::DigTier::ALL.len() as u8)
        .flat_map(|tier| (0..crate::digs::STAGES).map(move |stage| build(tier, stage, floor)))
        .collect();
    super::Model { geo, poses, ..Default::default() }
}

fn site(exposed: u8, working: bool, shored: bool, floor: f32) -> Geo {
    let mut g = Geo::default();
    pavement(&mut g, floor);
    earth(&mut g, exposed, working);
    fence(&mut g, shored);
    g
}

fn build(tier: u8, stage: usize, floor: f32) -> Geo {
    let exposed = if stage < 2 { tier - 1 } else { tier };
    let mut g = site(exposed, stage == 2, stage != 0 || tier > 1, floor);
    match stage {
        1 => deliveries(&mut g),
        2 => ladder(&mut g, if tier == 3 { floor } else { SOIL }),
        3 => sign(&mut g),
        _ => {}
    }
    g
}

fn pavement(g: &mut Geo, floor: f32) {
    // Only the top face, so no pale slab edge can appear around the outside of the site.
    g.next_part();
    // The walk traces light at vertices. Sampling only the four buried corners
    // would leave the exposed centre in deep shade, even in full sun.
    for i in -6..6 {
        for j in -6..6 {
            let o = vec2(i as f32, j as f32);
            let tile = [o, o + Vec2::X, o + Vec2::ONE, o + Vec2::Y];
            g.face(Mat::Limestone, 1.105, Vec3::Z, &tile.map(|p| p.extend(floor)), &tile);
        }
    }
    sun(g, Vec3::Z * (floor + 0.02), RIGHT, -FRONT, 5.52);

    // Two faults in the stone meet the sun on the right, one at the back
    // and one branching towards the front. Both stay put as the pit widens.
    let mut fissure = |path: &[(f32, f32)], width: f32| {
        let edge = |(x, y)| RIGHT * x + FRONT * y + Vec3::Z * (floor + 0.045);
        g.next_part();
        for pair in path.windows(2) {
            let (a, b) = (edge(pair[0]), edge(pair[1]));
            let p = [a, b, b + RIGHT * width, a + RIGHT * width];
            g.face(Mat::Soil, 0.75, Vec3::Z, &p, &p.map(|v| v.truncate()));
        }
    };
    fissure(&[(3.7, -3.4), (3.4, -2.94), (3., -2.73), (3.06, -2.46), (2.31, -1.85), (2., -1.12),
        (2.36, -0.75), (1.72, -0.33)], 0.1);
    fissure(&[(1.74, 0.27), (2.43, 0.83), (2.37, 1.31), (3.31, 1.98), (3.42, 2.52), (4.22, 3.09)], 0.085);
    fissure(&[(2.37, 1.31), (2.15, 1.58), (2.24, 2.12), (2.02, 2.48)], 0.055);
}

fn sun(g: &mut Geo, centre: Vec3, u: Vec3, v: Vec3, r: f32) {
    let normal = u.cross(v);
    g.next_part();
    for i in 0..8 {
        let (s, c) = (i as f32 * FRAC_PI_4).sin_cos();
        let axis = (u * c + v * s) * r;
        let width = (v * c - u * s) * (r * 0.102);
        let root = centre + axis * 0.29;
        let p = [root - width, centre + axis, root + width];
        g.face(Mat::Ochre, 1.01, normal, &p, &p.map(|q| vec2(q.dot(u), q.dot(v))));
    }
    kit::disc(g, Mat::Ochre, 1.11, centre + normal * 0.02, normal, r * 0.316, 24);
}

// Sections across the diamond: distance right, rear and front edges of the cut.
// The final section on each dig is still covered while the ladder is out.
const RAY: &[(f32, f32, f32)] = &[
    (-6.25, -0.25, 1.4),
    (-5.7, -1.05, 2.1),
    (-4.2, -2.05, 3.6),
    (-3.65, -2.15, 4.01),
    (-3.34, -2.15, 4.09),
    (-3.11, -2.11, 3.94),
    (-2.88, -2.05, 3.57),
    (-2.62, -1.92, 3.15),
    (-2.31, -1.68, 2.88),
    (-1.98, -1.23, 2.43),
    (-1.77, -0.54, 1.88),
    (-1.71, 0.32, 1.32),
];
const HUB: &[(f32, f32, f32)] = &[
    (-6.25, -0.25, 1.4),
    (-5.7, -1.12, 2.2),
    (-4.2, -2.55, 3.8),
    (-3., -3.55, 4.85),
    (-1.8, -3.9, 5.85),
    (-0.5, -3.72, 6.97),
    (0., -3.55, 7.12),
    (0.46, -3.33, 6.94),
    (0.93, -3.05, 6.18),
    (1.17, -2.73, 5.28),
    (1.34, -2.28, 3.59),
    (1.52, -1.83, 2.1),
    (1.81, -1.13, 1.54),
    (1.99, -0.49, 1.07),
    (2.06, 0.18, 0.78),
];
const FULL: &[(f32, f32, f32)] = &[
    (-6.25, -0.4, 1.6),
    (-5.7, -1.2, 2.35),
    (0., -6.9, 8.05),
    (4.45, -2.45, 3.6),
    (5.7, -1.2, 2.35),
    (6.25, -0.4, 1.6),
];

fn earth(g: &mut Geo, exposed: u8, working: bool) {
    let half = super::footprint_half(sim::Size::Small);
    let extent = half / FRAC_1_SQRT_2;
    let at = |x, y| RIGHT * x + FRONT * y + Vec3::Z * SOIL;
    let back = |x: f32| at(x, x.abs() - extent);
    let front = |x: f32| at(x, extent - x.abs());
    let top = |g: &mut Geo, p: [Vec3; 4]| {
        g.face(Mat::Soil, 1.1, Vec3::Z, &p, &p.map(|v| v.truncate()));
    };
    // Trace the rim with the soil on the right, so the left normal faces the air.
    let wall = |g: &mut Geo, a: Vec3, b: Vec3| {
        let p = [a, b, b.with_z(0.), a.with_z(0.)];
        g.face(Mat::Soil, 1., Vec3::Z.cross(b - a), &p, &p.map(|v| v.truncate()));
    };
    g.one_part(|g| {
        let corners = [back(0.), back(extent), front(0.), back(-extent)];
        for i in 0..4 {
            wall(g, corners[i], corners[(i + 1) % 4]);
        }
        let cut = match exposed {
            1 => RAY,
            2 => HUB,
            3 => FULL,
            _ => {
                top(g, [corners[0], corners[3], corners[2], corners[1]]);
                return;
            }
        };
        let cut = if working {
            &cut[..match exposed { 1 => 5, 2 => 8, _ => 4 }]
        } else {
            cut
        };
        for pair in cut.windows(2) {
            let (x, a, b) = pair[0];
            let (y, c, d) = pair[1];
            top(g, [back(x), at(x, a), at(y, c), back(y)]);
            top(g, [at(x, b), front(x), front(y), at(y, d)]);
            wall(g, at(y, c), at(x, a));
            wall(g, at(x, b), at(y, d));
        }
        let (left, a, b) = cut[0];
        let (right, c, d) = cut[cut.len() - 1];
        wall(g, at(left, a), at(left, b));
        wall(g, at(right, d), at(right, c));
        // Close the uncut soil out to the two side corners.
        if right < 0. {
            top(g, [back(right), front(right), front(0.), back(0.)]);
        }
        let end = right.max(0.);
        for p in [[back(left), back(-extent), front(left)], [back(end), front(end), back(extent)]] {
            g.face(Mat::Soil, 1.1, Vec3::Z, &p, &p.map(|v| v.truncate()));
        }
    });
}

fn fence(g: &mut Geo, shored: bool) {
    let joint = vec3(-POST, -POST, SOIL);
    let span = POST * 2.;
    let reach = vec3(0.61, 0.61, 0.);
    for base in [joint, joint + Vec3::X * span, joint + Vec3::Y * span] {
        kit::block(g, Mat::Plank, 0.94, base - reach, base + reach + Vec3::Z * 5.95, 0.);
    }
    for (along, inside) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::X)] {
        let cord = |t: f32| joint + along * (span * t) + Vec3::Z * (4.85 - 2.7 * t * (1. - t));
        g.one_part(|g| {
            for i in 0..6 {
                kit::rope(g, Mat::Wicker, cord(i as f32 / 6.), cord((i + 1) as f32 / 6.), 0.18);
            }
        });
        if shored {
            for z in [0., 1.44] {
                let start = joint + along * 0.6 - inside * 0.25 + Vec3::Z * z;
                kit::cuboid(g, Mat::Plank, 0.91, start, along * (span - 1.2), inside * 0.5, Vec3::Z * 1.34, 0.);
            }
        }
    }
}

fn deliveries(g: &mut Geo) {
    for h in [0., 0.37, 0.74] {
        let base = vec3(-3.95, 1.1, SOIL + h);
        kit::block(g, Mat::Plank, 1., base, base + vec3(1.45, 3.9, 0.37), 0.);
    }
}

fn ladder(g: &mut Geo, base_z: f32) {
    let foot = vec3(-3.25, 1.5, base_z);
    let rise = vec3(-1.9, 0., 4.2 - foot.z);
    let side = Vec3::Y * 0.23;
    let thickness = side.cross(rise.normalize());
    for y in [-0.82, 0.82] {
        kit::cuboid(g, Mat::Oak, 1., foot + Vec3::Y * y, rise, side, thickness, 0.);
    }
    for i in 1..=4 {
        let base = foot + rise * (i as f32 / 5.) - Vec3::Y * 0.65;
        kit::cuboid(g, Mat::Plank, 1., base, rise.normalize() * 0.22, Vec3::Y * 1.77, thickness, 0.);
    }
}

fn sign(g: &mut Geo) {
    let centre = vec3(-POST, POST, SOIL + 3.1) + FRONT * 0.82;
    let corner = centre - RIGHT - Vec3::Z * 0.91;
    kit::cuboid(g, Mat::Oak, 0.8, corner, RIGHT * 2., Vec3::Z * 1.82, FRONT * 0.23, 0.);
    sun(g, centre + FRONT * 0.25, RIGHT, Vec3::Z, 0.8);
}
