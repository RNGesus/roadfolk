//! The ruin end of a portal. A cut stone in the paving kindles an upright loop.
use super::super::tower_rim;
use super::{Geo, Mat, Rng};
use macroquad::prelude::*;
use std::f32::consts::TAU;

const CORNERS: [Vec2; 4] = [vec2(1., 1.), vec2(-1., 1.), vec2(-1., -1.), vec2(1., -1.)];

/// Paint the light across an individual cut, preserving its sharp edge against
/// the next one. Rune colours get another ~20% of brightness in the shader.
fn facet<const N: usize>(g: &mut Geo, mat: Mat, corners: [(Vec3, Vec3); N]) {
    let points = corners.map(|(p, _)| p);
    let n = (points[1] - points[0])
        .cross(points[N - 1] - points[0])
        .normalize();
    let first = g.vertices.len();
    g.face(mat, 1., n, &points, &[Vec2::ZERO; N]);
    for (v, (_, rgb)) in g.vertices[first..].iter_mut().zip(corners) {
        v.color[..3].copy_from_slice(&rgb.to_array().map(|c| c as u8));
    }
}

/// A raised diamond. Light catches the bevel round the flat table and
/// a narrow sliver down each corner, leaving the deep cuts between dark.
fn crystal(g: &mut Geo, active: bool) {
    let gem = if active { Mat::RuneCyan } else { Mat::Water };
    let table = CORNERS.map(|p| (p * 0.40).extend(1.83));
    let girdle = CORNERS.map(|p| (p * 1.02).extend(1.12));
    let (dark, teal, mint, glint) = if active {
        (
            vec3(3., 40., 48.),
            vec3(5., 121., 117.),
            vec3(23., 212., 189.),
            vec3(179., 247., 229.),
        )
    } else {
        (
            vec3(25., 59., 66.),
            vec3(56., 139., 142.),
            vec3(98., 195., 186.),
            vec3(191., 250., 234.),
        )
    };
    g.one_part(|g| {
        for (i, tone) in [0.78, 1.05, 0.68, 0.94].into_iter().enumerate() {
            let j = (i + 1) % 4;
            let (a, b) = (girdle[i], girdle[j]);
            let mid = ((a + b).truncate() * 0.52).extend(a.z);
            let low = |v: Vec3| v - Vec3::Z * 0.05;
            let foot = |v: Vec3| (v.truncate() * 0.75).extend(0.52);
            for (u, v) in [(a, mid), (mid, b)] {
                // Paint the bounce from the plate into the downward cuts.
                // With only sky lighting these faces go black in the socket.
                let base = dark * 0.66;
                let top = teal * (0.55 * tone);
                facet(
                    g,
                    Mat::RuneCyan,
                    [(foot(u), base), (foot(v), base), (low(v), top)],
                );
                facet(
                    g,
                    Mat::RuneCyan,
                    [(foot(u), dark), (low(v), top * 0.7), (low(u), top * 1.2)],
                );
                facet(
                    g,
                    gem,
                    [
                        (low(u), teal * tone),
                        (low(v), teal * tone),
                        (v, mint * tone),
                        (u, mint * tone),
                    ],
                );
            }
            let shoulder = |v: Vec3| (v.truncate() * 1.12).extend(1.79);
            let (l, r) = (shoulder(table[i]), shoulder(table[j]));
            let flash = glint * tone;
            let edge = a.lerp(mid, 0.11);
            // A shallow star facet just below the table splits the broad face.
            let star = ((l + r) * 0.5).lerp(mid, 0.32) + Vec3::Z * 0.065;
            facet(g, gem, [(a, flash), (edge, mint * tone), (l, flash)]);
            facet(g, gem, [(edge, mint * tone), (mid, dark), (l, teal * tone)]);
            facet(g, gem, [(l, dark * tone), (mid, teal * tone), (star, dark)]);
            facet(g, gem, [(star, teal * tone), (mid, dark), (r, teal * 0.64)]);
            facet(g, gem, [(l, teal), (star, mint * tone), (r, teal * tone)]);
            facet(
                g,
                gem,
                [(mid, dark * tone), (b, teal * tone), (r, mint * tone)],
            );
            facet(
                g,
                gem,
                [
                    (l, flash),
                    (r, mint * tone),
                    (table[j], flash),
                    (table[i], flash),
                ],
            );
        }
        let top = if active { mint } else { teal.lerp(mint, 0.29) };
        facet(g, gem, table.map(|v| (v, top * (0.9 + v.x * 0.5))));
    });
}

/// A short split leading in from a broken lip. Narrow the dark seam to a point.
fn split(g: &mut Geo, p: Vec3, inward: Vec2, length: f32) {
    let along = inward.perp();
    let at = |u: f32, v: f32| p + (inward * (u * length) + along * v).extend(0.012);
    let dark = vec3(88., 74., 66.);
    let tip = vec3(143., 128., 112.);
    let a = at(0., 0.);
    let b = at(0., 0.075);
    let c = at(0.42, 0.15);
    let d = at(0.42, 0.19);
    let e = at(0.68, 0.07);
    let f = at(0.68, 0.10);
    facet(g, Mat::Lichen, [(a, dark), (c, dark), (d, dark), (b, dark)]);
    facet(g, Mat::Lichen, [(c, dark), (e, dark), (f, dark), (d, dark)]);
    facet(g, Mat::Lichen, [(e, dark), (at(1., 0.21), tip), (f, dark)]);
}

/// Each cut around the perimeter shares a foot, broken shoulder and upper
/// edge with the next cut. Keep the top flat all the way to the chipped lip.
fn flagstone(g: &mut Geo, rng: &mut Rng, centre: Vec2, half: Vec2, top: f32, tone: f32) {
    let stone = vec3(136., 128., 115.) * tone;
    let corner = half.max_element() < 1.;
    let mut rim = Vec::new();
    for i in 0..4 {
        let a = CORNERS[i];
        let b = CORNERS[(i + 1) % 4];
        let out = (a + b) * 0.5;
        let along = out.perp();
        let end = half.dot(along.abs());
        let long = end > 2.;
        let exposed = centre.dot(out) > 2.;
        let cuts = if long { 10 } else { 4 };
        let nick = if long {
            [4, 5, 6, 4][i]
        } else {
            1 + (rng.f() * 3.) as usize
        };
        let left = rng.range(0.065, 0.09) - end;
        let right = end - rng.range(0.065, 0.09);
        for j in 0..=cuts {
            let t = j as f32 / cuts as f32;
            let chip = if exposed && j == nick {
                rng.range(0.11, 0.18)
            } else {
                0.
            };
            let edge =
                centre + out * (half.dot(out.abs()) - 0.006) + along * (left + (right - left) * t);
            let foot = edge.extend(-0.02);
            let bevel = rng.range(0.05, 0.08) * if corner { 1.35 } else { 1. };
            let shoulder = (edge - out * (chip * 0.54)).extend(top - bevel - chip * 0.7);
            let lip = (edge - out * (rng.range(0.045, 0.065) + chip) - along * ((t - 0.5) * 0.09))
                .extend(top);
            rim.push([foot, shoulder, lip]);
            if chip > 0. && long && i != 2 {
                split(g, lip, -out, rng.range(0.62, 1.08));
            }
        }
    }

    for i in 0..rim.len() {
        let [a, b, c] = rim[i];
        let [d, e, f] = rim[(i + 1) % rim.len()];
        // A shaded foot separates each flag from the pale sand. The
        // exposed corners still catch a line of light at eye level.
        let side = stone * vec3(1.06, 1.03, 0.98) * rng.range(0.87, 0.96);
        let shoulder = side * if corner { 1.16 } else { 1. };
        facet(
            g,
            Mat::Brownstone,
            [
                (a, side * 0.63),
                (d, side * 0.63),
                (e, shoulder),
                (b, shoulder),
            ],
        );
        // Warmer planes face the sun on the left. Fresh breaks catch it
        // in a thin pale line which fades back into the weathered surface.
        let sun = ((c.x - c.y) * 0.18 + 0.38).clamp(0., 1.);
        let warm = stone * vec3(1.29, 1.19, 0.98);
        let edge = stone.lerp(warm, sun) * rng.range(1.04, 1.13);
        facet(
            g,
            Mat::Brownstone,
            [(b, shoulder), (e, shoulder), (f, edge), (c, edge)],
        );
        let first = g.vertices.len();
        // Leave the cap darker within its bevel so it keeps its shape
        // when seen through the crystal's halo.
        let cap = stone * if corner { 0.80 } else { 1. };
        let face = stone.lerp(warm, 0.48 * sun) * if corner { 0.91 } else { 1. };
        facet(
            g,
            Mat::Brownstone,
            [(centre.extend(top), cap), (c, face), (f, face)],
        );
        tower_rim(g, first, c, f);
        let bottom = stone * 0.6;
        facet(
            g,
            Mat::Brownstone,
            [(centre.extend(a.z), bottom), (d, bottom), (a, bottom)],
        );
    }
}

const COURSE_TOP: f32 = 0.08;

fn plinth(g: &mut Geo, active: bool) {
    // A continuous lower course shows through the joints and under the
    // chipped edges. The corner blocks stand proud of the long flags.
    super::kit::block(
        g,
        Mat::Brownstone,
        0.73,
        vec3(-3.79, -3.79, -0.84),
        vec3(3.79, 3.79, COURSE_TOP),
        0.,
    );
    let mut rng = Rng::new(52);
    let courses = [(-2.98, 0.88), (0., 2.10), (2.98, 0.88)];
    for (i, (x, w)) in courses.into_iter().enumerate() {
        for (j, (y, d)) in courses.into_iter().enumerate() {
            let (top, tone) = match (i == 1, j == 1) {
                (true, true) => (0.51, 0.90),
                (false, false) => (1.02, 1.01),
                _ => (0.64, if i < j { 1.01 } else { 0.97 }),
            };
            g.one_part(|g| flagstone(g, &mut rng, vec2(x, y), vec2(w, d), top, tone));
        }
    }

    // The small plate lives entirely in the stone's contact shadow. Paint
    // the reflected light from the socket out to the warm stone at the brass.
    g.one_part(|g| {
        let inner = if active {
            vec3(18., 170., 149.)
        } else {
            vec3(90., 79., 72.)
        };
        let brass = if active {
            vec3(89., 143., 127.)
        } else {
            vec3(124., 107., 92.)
        };
        for i in 0..4 {
            let (a, b) = (CORNERS[i], CORNERS[(i + 1) % 4]);
            // After the turn into a diamond, the two corners where x and y
            // differ sit under the feet of the oval and catch extra light.
            let spill = |p: Vec2| if active && p.x != p.y { 0.12 } else { 0. };
            let rim = |p: Vec2| {
                (
                    (p * 1.78).extend(0.56),
                    brass * (1. + p.x * 0.06 + spill(p) * 0.5),
                )
            };
            let socket = |p: Vec2| ((p * 0.92).extend(0.54), inner * (1. + spill(p)));
            facet(g, Mat::RuneCyan, [rim(a), rim(b), socket(b), socket(a)]);
        }
    });

    // A rubbed brass rim with darker returns on each side. Let the lip
    // dip at the occasional dent without opening a seam at either mitre.
    const LIP: f32 = 0.71;
    for (mat, profile, colour, cuts) in [
        (
            Mat::Gold,
            [(2.13, 0.51), (2.05, LIP), (1.84, LIP), (1.78, 0.56)],
            vec3(202., 159., 83.),
            9,
        ),
        (
            Mat::Iron,
            [(0.92, 0.54), (0.89, 0.57), (0.84, 0.57), (0.75, 0.52)],
            vec3(112., 105., 90.),
            1,
        ),
    ] {
        g.one_part(|g| {
            for i in 0..4 {
                let (a, b) = (CORNERS[i], CORNERS[(i + 1) % 4]);
                let section = |j| {
                    let p = a.lerp(b, j as f32 / cuts as f32);
                    let dent = if j == [5, 3, 7, 4][i] { 0.025 } else { 0. };
                    let shine = 1. + 0.1 * (p.x - p.y) - dent * 4.;
                    profile.map(|(r, z)| {
                        let lip = z == LIP;
                        let pos = (p * r).extend(if lip { z - dent } else { z });
                        let mut tint = colour * if lip { 1. } else { 0.73 };
                        if active && r <= 1.84 {
                            tint = tint.lerp(vec3(54., 192., 165.), if lip { 0.12 } else { 0.56 });
                        }
                        (pos, tint * shine)
                    })
                };
                for j in 0..cuts {
                    let (l, r) = (section(j), section(j + 1));
                    for k in 0..3 {
                        let face = [l[k], r[k], r[k + 1], l[k + 1]];
                        if active && mat == Mat::Gold && k == 2 {
                            // Catch the pool of light on the inward bevel.
                            // The strip is visible from across the jewel at eye level.
                            facet(
                                g,
                                Mat::RuneCyan,
                                face.map(|(p, rgb)| (p, rgb.lerp(vec3(16., 172., 154.), 0.78))),
                            );
                        } else {
                            facet(g, mat, face);
                        }
                    }
                }
            }
        });
    }
}

fn paving(g: &mut Geo, active: bool) {
    plinth(g, active);
    crystal(g, active);
}

const RADII: Vec2 = vec2(2.83, 5.08);

/// Centreline shared by the bright core and its translucent fringe. The
/// bottom curves into the crown of the jewel and disappears inside it.
pub fn rim(angle: f32) -> Vec3 {
    let d = Vec2::from_angle(angle);
    let taper = 1. - 0.21 * (-d.y).max(0.).powi(16);
    vec3(RADII.x * d.x * taper, 0.21 * d.x, 6.02 + RADII.y * d.y)
}

/// Sweep a narrow mint thread with teal edges round the aperture. The
/// map needs a wider stroke to survive downsampling at normal zoom.
pub(super) fn loop_of_light(g: &mut Geo, thickness: f32) {
    const STEPS: usize = 96;
    let section = [
        (-0.145, 0., vec3(47., 164., 144.)),
        (-0.115, 0.06, vec3(116., 215., 190.)),
        (-0.086, 0.08, vec3(223., 249., 234.)),
        (-0.045, 0.10, vec3(135., 215., 187.)),
        (0.036, 0.11, vec3(22., 107., 102.)),
        (0.19, 0., vec3(4., 48., 58.)),
        (0.036, -0.11, vec3(22., 107., 102.)),
        (-0.045, -0.10, vec3(135., 215., 187.)),
        (-0.086, -0.08, vec3(223., 249., 234.)),
        (-0.115, -0.06, vec3(116., 215., 190.)),
    ];
    let slice = |i: usize| {
        let angle = TAU * (i % STEPS) as f32 / STEPS as f32;
        let centre = rim(angle);
        let d = Vec2::from_angle(angle);
        let spill = (-d.y).max(0.).powi(3);
        let outward = (d / RADII).normalize();
        section.map(|(offset, y, rgb)| {
            let p = centre + vec3(outward.x * offset, y, outward.y * offset) * thickness;
            let light = rgb * (0.88 + 0.12 * d.y.abs()) + vec3(52., 118., 94.) * spill;
            (p, light)
        })
    };
    g.one_part(|g| {
        for i in 0..STEPS {
            let (a, b) = (slice(i), slice(i + 1));
            for j in 0..section.len() {
                let k = (j + 1) % section.len();
                facet(g, Mat::RuneCyan, [a[j], b[j], b[k], a[k]]);
            }
        }
    });
}

pub(super) fn base(active: bool, ground: impl Fn(Vec2) -> f32) -> Geo {
    let mut g = Geo::default();
    paving(&mut g, active);

    // Take one grade across the footprint so all the inlay stays flush. Turn
    // the square into a broad diamond and carry its normals through the shear.
    let grade = |p| (ground(p) - ground(-p)) / (2. * p.length());
    let slope = vec2(grade(vec2(5.3, 0.)), grade(vec2(0., 4.9)));
    let across = vec3(0.70, 0.64, slope.dot(vec2(0.70, 0.64)));
    let along = vec3(-0.70, 0.64, slope.dot(vec2(-0.70, 0.64)));
    let fit = Mat3::from_cols(across, along, Vec3::Z);
    let normals = fit.inverse().transpose();
    for v in &mut g.vertices {
        v.position = fit * v.position;
        v.normal = (normals * v.normal.truncate())
            .normalize()
            .extend(v.normal.w);
    }
    g
}

pub(super) fn model(active: bool, ground: impl Fn(Vec2) -> f32) -> Geo {
    let mut g = base(active, ground);
    if active {
        loop_of_light(&mut g, 1.);
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chips_do_not_fold_the_paving_back_on_itself() {
        let mut g = Geo::default();
        plinth(&mut g, false);
        for tri in g.indices.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|i| g.vertices[i as usize].position);
            // Above the lower course, the lips and tops must all face up.
            if a.z.min(b.z).min(c.z) > COURSE_TOP {
                assert!((b - a).cross(c - a).z > 0., "fold at {a:?}, {b:?}, {c:?}");
            }
        }
    }

    #[test]
    fn corners_and_crystal_rise_above_the_flags() {
        let mut g = Geo::default();
        plinth(&mut g, false);
        let height = |p: Vec2| {
            g.vertices
                .iter()
                .map(|v| v.position)
                .filter(|v| v.truncate().distance(p) < 0.5)
                .map(|v| v.z)
                .fold(0., f32::max)
        };
        let paving = height(vec2(3., 0.));
        assert!(paving > height(Vec2::ZERO));
        for corner in CORNERS {
            assert!(height(corner * 3.) > paving + 0.3);
        }
        crystal(&mut g, false);
        assert!(g.bounds().1.z >= paving + 1.15);
    }

    #[test]
    fn flush_on_a_grade_and_open_through_the_middle() {
        for slope in [Vec2::ZERO, vec2(0.16, -0.11), vec2(-0.16, 0.11)] {
            let ground = |p: Vec2| slope.dot(p);
            for active in [false, true] {
                let g = model(active, ground);
                let (lo, hi) = g.bounds();
                assert!(lo.x >= -5.5 && hi.x <= 5.5 && lo.y >= -5. && hi.y <= 5.);
                assert!(lo.z < -0.8);
                if active {
                    assert!((11.2..11.4).contains(&hi.z));
                } else {
                    assert!((1.8..2.0).contains(&hi.z));
                }
                for v in &g.vertices {
                    assert!(v.position.is_finite() && v.normal.is_finite());
                    if !active && v.position.truncate().length() > 1.7 {
                        assert!(v.position.z - ground(v.position.truncate()) < 1.05);
                    }
                }
                for tri in g.indices.as_chunks::<3>().0 {
                    let p = tri.map(|i| g.vertices[i as usize].position);
                    assert!(
                        p.iter().all(|v| v.z <= 2.35)
                            || p.iter().all(|v| v.z >= 7.7)
                            || p.iter().all(|v| v.x >= 1.7)
                            || p.iter().all(|v| v.x <= -1.7)
                    );
                }
            }
        }
    }
}
