//! The headquarters arch and the smaller ruin portals. Local x spans the road, y runs through it.
//! Both faces carry the same jewel. The opening itself is empty, even during cooldown.
use super::{Geo, MAP_SCALE, Mat, Rng, face_to, harbour_block, harbour_tint, kit, prism_bevel};
use crate::live3d::Model;
use macroquad::prelude::*;
use std::f32::consts::PI;

pub mod oval;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PortalArt {
    Arch,
    Dormant,
    Oval,
}

impl PortalArt {
    pub fn geometry(self, ground: impl Fn(Vec2) -> f32) -> Geo {
        // Keep tufts and paving from stretching the shadow across a cliff.
        // Generated heights span (31 - 2) * 1.3 plus 1.3 for the water bed.
        let ground = |p| ground(p).clamp(-40., 40.);
        match self {
            Self::Arch => model(ground),
            Self::Dormant | Self::Oval => oval::model(self == Self::Oval, ground),
        }
    }
}

const SPRING: f32 = 7.4;
const OCHRE: Vec3 = vec3(1.24, 1.14, 1.16);

/// Cut the stones like the harbour masonry. The shrine's flecked brownstone,
/// tinted ochre here, keeps some reflected light in the deep joints.
fn stone(g: &mut Geo, shade: f32, rings: &[(Vec2, Vec2, f32, Vec2, f32)]) {
    let first = g.vertices.len();
    harbour_block(g, Mat::Brownstone, shade, rings, 0.8);
    harbour_tint(g, first, OCHRE);
}

/// Build each wedge upright, wider at its head, then swing it into place.
fn arch(g: &mut Geo, rng: &mut Rng) {
    for i in 0..9 {
        let key = i == 4;
        let (lo, hi, depth, cut, shade) = if key {
            (8.55, 15.18, 2.26, 0.28, 1.08)
        } else {
            (
                9.42,
                rng.range(13.10, 13.62),
                rng.range(1.96, 2.10),
                rng.range(0.16, 0.27),
                rng.range(0.91, 1.05),
            )
        };
        let rake = vec2(rng.range(-0.06, 0.06), rng.range(-0.05, 0.05));
        let ring = |r: f32, inset: f32, tilt| {
            let width = r * (PI / 18.).tan() + if key { (r - 11.) * 0.08 } else { 0. };
            (
                Vec2::ZERO,
                vec2(width, depth) - inset,
                r,
                tilt,
                0.17 + inset * 0.32,
            )
        };
        let first = g.vertices.len();
        stone(
            g,
            shade,
            &[
                ring(lo, cut, Vec2::ZERO),
                ring(lo + cut, 0., Vec2::ZERO),
                ring(hi - cut, 0., rake),
                ring(hi, cut, rake),
            ],
        );
        let angle = PI * (i as f32 + 0.5) / 9.;
        let rotate = Quat::from_rotation_y(PI * 0.5 - angle);
        for v in &mut g.vertices[first..] {
            // Bow the exposed crown. Leave the key's lower edge straight.
            let p = v.position;
            let bow = if key {
                0.035 * (p.z - lo) / (hi - lo)
            } else {
                0.5 / p.z
            };
            v.position = Vec3::Z * SPRING + rotate * (p - Vec3::Z * (bow * p.x * p.x));
            let n = v.normal.truncate();
            let bent = n + Vec3::X * (2. * bow * p.x * n.z);
            v.normal = (rotate * bent.normalize()).extend(v.normal.w);
        }
    }
}

/// A thread of turquoise along each lip of a stone lining. Slope the
/// return back into the arch so it clears the chamfers on the stone faces.
fn inlay(g: &mut Geo, feet: [f32; 2]) {
    let mut path = vec![(Vec2::X, feet[0])];
    for i in 0..=36 {
        path.push((Vec2::from_angle(PI * i as f32 / 36.), SPRING));
    }
    path.push((Vec2::NEG_X, feet[1]));
    g.one_part(|g| {
        for pair in path.windows(2) {
            let at = |i: usize, radius, depth| {
                let (d, z) = pair[i];
                vec3(d.x * radius, depth, z + d.y * radius)
            };
            let mid = (pair[0].0 + pair[1].0).normalize();
            let inward = vec3(-mid.x, 0., -mid.y);
            for side in [-1., 1.] {
                let front = Vec3::Y * side;
                for (mat, tone, n, r0, y0, r1, y1) in [
                    (Mat::Brownstone, 0.89, inward, 8.76, 0., 8.76, 1.48),
                    (
                        Mat::RuneCyan,
                        0.87,
                        (inward + front).normalize(),
                        8.76,
                        1.48,
                        9.10,
                        1.70,
                    ),
                    (
                        Mat::Brownstone,
                        0.9,
                        (front + inward * 0.6).normalize(),
                        9.10,
                        1.70,
                        9.96,
                        1.18,
                    ),
                ] {
                    let first = g.vertices.len();
                    face_to(
                        g,
                        mat,
                        tone,
                        n,
                        &[
                            at(0, r0, side * y0),
                            at(0, r1, side * y1),
                            at(1, r1, side * y1),
                            at(1, r0, side * y0),
                        ],
                    );
                    if matches!(mat, Mat::Brownstone) {
                        harbour_tint(g, first, OCHRE);
                    }
                }
            }
        }
    });
}

pub fn model(ground: impl Fn(Vec2) -> f32) -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(52);
    let mut feet = [0.; 2];
    for (i, side) in [1., -1.].into_iter().enumerate() {
        let x = 11.45 * side;
        let c = vec2(x, 0.);
        let foot = ground(c).clamp(-2., 1.65);
        feet[i] = foot + 1.35;
        // Splay the base into the slope and vary the bottom course to meet it.
        let ring = |r, z| (c, Vec2::splat(r), z, Vec2::ZERO, 0.18);
        stone(
            &mut g,
            0.99,
            &[
                ring(2.85, foot - 3.),
                ring(2.85, foot + 0.46),
                ring(2.43, foot + 1.84),
                ring(2.22, foot + 1.99),
            ],
        );
        let joint = 3.65 + foot * 0.58;
        let tilt = vec2(side * 0.06, -0.035);
        for (lo, hi, w, bevel, tone, bottom, top) in [
            (foot + 1.97, joint, 2.10, 0.15, 0.96, Vec2::ZERO, tilt),
            (joint, 5.38, 2.08, 0.17, 1.01, tilt, Vec2::ZERO),
            (6.18, SPRING, 2.45, 0.16, 1.08, Vec2::ZERO, Vec2::ZERO),
        ] {
            let course = |r: f32, z, slope| {
                let shift = (w - 2.12_f32).max(0.) * side;
                (c + Vec2::X * shift, Vec2::splat(r), z, slope, 0.16)
            };
            stone(
                &mut g,
                tone,
                &[
                    course(w - bevel, lo, bottom),
                    course(w, lo + bevel, bottom),
                    course(w, hi - bevel, top),
                    course(w - bevel, hi, top),
                ],
            );
        }
        harbour_block(
            &mut g,
            Mat::Gold,
            0.99,
            &[
                ring(2.09, 5.38),
                ring(2.21, 5.50),
                ring(2.21, 6.06),
                ring(2.09, 6.18),
            ],
            0.86,
        );
        for y in [-1., 1.] {
            for (dx, dy, h) in [(0.45, 2.87, 2.05), (1.62, 2.85, 2.45), (2.78, 1.45, 2.35)] {
                let p = vec2(x + side * dx, y * dy);
                let first = g.vertices.len();
                kit::tuft(&mut g, &mut rng, p.extend(ground(p) - 0.04), h, 15.);
                // Stand the grass up along the plinth within the shallow footprint.
                for v in &mut g.vertices[first..] {
                    v.position.y = p.y + (v.position.y - p.y) * 0.7;
                }
                harbour_tint(&mut g, first, vec3(1.05, 1.35, 1.15));
            }
        }
    }
    arch(&mut g, &mut rng);
    inlay(&mut g, feet);

    let diamond = [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X];
    let centre = vec2(0., 18.97);
    let frame = diamond.map(|p| centre + p * vec2(1.77, 2.54));
    let first = g.vertices.len();
    prism_bevel(&mut g, Mat::Gold, 1., &frame, (4.98, 0.), &[], 0.15);
    for v in &mut g.vertices[first..] {
        v.position.y += 2.49;
    }
    for side in [-1., 1.] {
        let rim = diamond.map(|p| {
            let q = centre + p * vec2(1.40, 2.00);
            vec3(q.x, side * 2.48, q.y)
        });
        let tip = vec3(-0.2, side * 3.04, 18.98);
        g.one_part(|g| {
            for (i, tone) in [0.83, 0.58, 0.98, 1.45].into_iter().enumerate() {
                let (a, b) = (rim[i], rim[(i + 1) % 4]);
                let n = (a - tip).cross(b - tip).normalize() * side;
                face_to(g, Mat::RuneCyan, tone, n, &[a, b, tip]);
            }
        });
    }
    g
}

/// One map symbol in the house camera, so even an east-west gateway shows its opening.
pub fn for_map(kind: PortalArt) -> Model {
    // The thin thread would be less than one pixel at map zoom. Give it
    // a broader stroke and turn the seal towards the house camera.
    let mut geo = match kind {
        PortalArt::Arch => model(|_| 0.),
        _ => {
            let mut g = oval::base(kind == PortalArt::Oval, |_| 0.);
            if kind == PortalArt::Oval {
                oval::loop_of_light(&mut g, 2.4);
            }
            let turn = Quat::from_rotation_z(-PI / 5.);
            for v in &mut g.vertices {
                v.position = turn * v.position;
                v.normal = (turn * v.normal.truncate()).extend(v.normal.w);
            }
            g
        }
    };
    for v in &mut geo.vertices {
        v.position *= MAP_SCALE;
        v.position.z = v.position.z.max(-0.2);
    }
    Model {
        geo,
        fine: kind != PortalArt::Arch,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_wide_passage_stays_open_on_a_slope() {
        for slope in [-0.16, 0., 0.16] {
            let g = model(|p| slope * p.x);
            let (lo, hi) = g.bounds();
            assert!(
                lo.x >= -15. && hi.x <= 15. && lo.y >= -5. && hi.y <= 5.,
                "portal bounds on slope {slope}: {lo:?} to {hi:?}"
            );
            assert!(lo.z < -1. && hi.z > 20.);
            for v in &g.vertices {
                assert!(v.position.is_finite() && v.normal.is_finite());
            }
            // Test triangles, not just vertices. A panel between the jambs would
            // have all its vertices on the jambs and still block the passage.
            for tri in g.indices.as_chunks::<3>().0 {
                let p = tri.map(|i| g.vertices[i as usize].position);
                assert!(
                    p.iter().all(|v| v.z >= 7.)
                        || p.iter().all(|v| v.x >= 8.5)
                        || p.iter().all(|v| v.x <= -8.5)
                );
            }
        }
    }

    #[test]
    fn map_lights_the_same_crystal_and_adds_an_oval() {
        let dormant = for_map(PortalArt::Dormant);
        let lit = for_map(PortalArt::Oval);
        assert!(dormant.fine && lit.fine);
        let slab = &dormant.geo.vertices;
        assert!(lit.geo.vertices.len() > slab.len());
        assert!(
            slab.iter()
                .zip(&lit.geo.vertices)
                .all(|(a, b)| a.position == b.position)
        );
        assert!(
            slab.iter()
                .zip(&lit.geo.vertices)
                .any(|(a, b)| a.color != b.color)
        );
        assert!(dormant.geo.bounds().1.z < 3. * MAP_SCALE);
        assert!(lit.geo.bounds().1.z > 9. * MAP_SCALE);
    }

    #[test]
    fn map_keeps_the_arch_and_trims_the_buried_stone() {
        let walk = model(|_| 0.);
        let map = for_map(PortalArt::Arch).geo;
        assert_eq!(map.indices, walk.indices);
        for (m, w) in map.vertices.iter().zip(&walk.vertices) {
            let p = w.position * MAP_SCALE;
            assert_eq!(m.position, p.truncate().extend(p.z.max(-0.2)));
        }
    }
}
