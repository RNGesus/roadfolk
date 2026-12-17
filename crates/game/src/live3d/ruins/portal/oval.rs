//! The ruin end of a portal. A cut stone in the paving kindles an upright loop.
use super::{face_to, harbour_block, harbour_tint, Geo, Mat};
use macroquad::prelude::*;
use std::f32::consts::TAU;

const CORNERS: [Vec2; 4] = [vec2(1., 1.), vec2(-1., 1.), vec2(-1., -1.), vec2(1., -1.)];

/// Paint the light across an individual cut, preserving its sharp edge against
/// the next one. Rune colours get another ~20% of brightness in the shader.
fn facet<const N: usize>(g: &mut Geo, mat: Mat, corners: [(Vec3, Vec3); N]) {
    let points = corners.map(|(p, _)| p);
    let n = (points[1] - points[0]).cross(points[N - 1] - points[0]).normalize();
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
    let table = CORNERS.map(|p| (p * 0.34).extend(2.11));
    let girdle = CORNERS.map(|p| (p * 1.18).extend(1.16));
    let (dark, teal, mint, glint) = if active {
        (vec3(3., 40., 48.), vec3(5., 121., 117.), vec3(23., 212., 189.), vec3(179., 247., 229.))
    } else {
        (vec3(20., 52., 60.), vec3(46., 127., 129.), vec3(75., 179., 169.), vec3(167., 242., 219.))
    };
    g.one_part(|g| {
        for (i, tone) in [0.78, 1.05, 0.68, 0.94].into_iter().enumerate() {
            let j = (i + 1) % 4;
            let (a, b) = (girdle[i], girdle[j]);
            let mid = ((a + b).truncate() * 0.54).extend(a.z);
            let low = |v: Vec3| v - Vec3::Z * 0.08;
            let foot = |v: Vec3| (v.truncate() * 0.72).extend(0.52);
            for (u, v) in [(a, mid), (mid, b)] {
                let base = dark * 0.52;
                let top = teal * (0.55 * tone);
                facet(g, gem, [(foot(u), base), (foot(v), base), (low(v), top), (low(u), top)]);
                facet(g, gem, [(low(u), teal * tone), (low(v), teal * tone), (v, mint * tone), (u, mint * tone)]);
            }
            let shoulder = |v: Vec3| (v.truncate() * 1.19).extend(2.05);
            let (l, r) = (shoulder(table[i]), shoulder(table[j]));
            let flash = glint * tone;
            let edge = a.lerp(mid, 0.085);
            facet(g, gem, [(a, flash), (edge, mint * tone), (l, flash)]);
            facet(g, gem, [(edge, mint * tone), (mid, dark), (l, teal * tone)]);
            facet(g, gem, [(l, dark * tone), (mid, teal * tone), (r, teal * 0.64)]);
            facet(g, gem, [(mid, dark * tone), (b, teal * tone), (r, mint * tone)]);
            facet(g, gem, [(l, flash), (r, mint * tone), (table[j], flash), (table[i], flash)]);
        }
        let top = if active { mint } else { teal };
        facet(g, gem, table.map(|v| (v, top * (0.9 + v.x * 0.5))));
    });
}

fn paving(g: &mut Geo, active: bool) {
    // Lay the nine flags square first. A slightly raised stone picks out each corner.
    let courses = [(-2.95, 0.85), (0., 2.10), (2.95, 0.85)];
    for (i, (x, w)) in courses.into_iter().enumerate() {
        for (j, (y, d)) in courses.into_iter().enumerate() {
            let (top, tone) = match (i == 1, j == 1) {
                (true, true) => (0.51, 0.90),
                (false, false) => (0.65, 1.055),
                _ => (0.55, if i < j { 1.01 } else { 0.97 }),
            };
            let at = |inset, z| (vec2(x, y), vec2(w, d) - Vec2::splat(inset), z, Vec2::ZERO, 0.18);
            let first = g.vertices.len();
            harbour_block(g, Mat::Rock, tone, &[at(0.01, -0.84), at(0.01, top - 0.13), at(0.13, top)], 0.76);
            harbour_tint(g, first, vec3(1.03, 0.97, 0.94));
            for v in &mut g.vertices[first..] {
                let p = v.position.truncate();
                // Nick the exposed bevel of each long flag, moving its shared
                // corners together so the top still meets the side.
                let (across, along) = if i == 1 { (p.y, p.x) } else { (p.x, p.y) };
                if (i == 1) != (j == 1) && across.abs() > 3.6 && v.position.z > 0.5 {
                    let wear = (1. - (along - 0.67 * across.signum()).abs() / 0.71).max(0.);
                    v.position.z -= wear * 0.11;
                    v.position -= (p * (wear * 0.043)).extend(0.);
                }
                if v.normal.z < 0.1 {
                    for channel in &mut v.color[..3] {
                        *channel = (*channel as f32 * 0.84) as u8;
                    }
                }
            }
        }
    }

    // The small plate lives entirely in the stone's contact shadow. Paint
    // the reflected light from the socket out to the warm stone at the brass.
    g.one_part(|g| {
        let inner = if active { vec3(29., 133., 119.) } else { vec3(78., 66., 61.) };
        for i in 0..4 {
            let (a, b) = (CORNERS[i], CORNERS[(i + 1) % 4]);
            let outer = vec3(124., 107., 92.) * (1. + a.x * 0.06);
            let rim = |p: Vec2| ((p * 1.83).extend(0.56), outer);
            let socket = |p: Vec2| ((p * 1.04).extend(0.54), inner);
            facet(g, Mat::RuneCyan, [rim(a), rim(b), socket(b), socket(a)]);
        }
    });

    // The brass rises a little above the stone, the setting dips towards the gem.
    for (mat, profile, tint) in [
        (Mat::Gold, [(2.20, 0.55), (2.13, 0.64), (1.87, 0.64), (1.83, 0.56)], vec3(0.88, 0.9, 2.1)),
        (Mat::Iron, [(1.04, 0.54), (1.01, 0.57), (0.96, 0.57), (0.78, 0.52)], vec3(1.13, 1.22, 1.19)),
    ] {
        g.one_part(|g| {
            let first = g.vertices.len();
            for i in 0..4 {
                let (a, b) = (CORNERS[i], CORNERS[(i + 1) % 4]);
                for band in profile.windows(2) {
                    let [(r, h), (s, z)] = [band[0], band[1]];
                    let q = [(a * r).extend(h), (b * r).extend(h), (b * s).extend(z), (a * s).extend(z)];
                    let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize();
                    face_to(g, mat, 1., n, &q);
                }
            }
            harbour_tint(g, first, tint);
        });
    }
    crystal(g, active);
}

/// Sweep a rounded filament around the opening. The core is brightest
/// just inside the rim and where the two strands rise out of the crystal.
pub(super) fn loop_of_light(g: &mut Geo, thickness: f32) {
    const STEPS: usize = 64;
    let section = [
        (-0.19, 0., vec3(49., 171., 149.)),
        (-0.15, 0.10, vec3(165., 236., 213.)),
        (-0.10, 0.15, vec3(57., 181., 163.)),
        (0., 0.18, vec3(31., 129., 124.)),
        (0.14, 0.12, vec3(16., 88., 93.)),
        (0.20, 0., vec3(9., 53., 65.)),
        (0.14, -0.12, vec3(16., 88., 93.)),
        (0., -0.18, vec3(31., 129., 124.)),
        (-0.10, -0.15, vec3(57., 181., 163.)),
        (-0.15, -0.10, vec3(165., 236., 213.)),
    ];
    let slice = |i: usize| {
        let d = Vec2::from_angle(TAU * (i % STEPS) as f32 / STEPS as f32);
        let radii = vec2(2.82, 4.20);
        let centre = vec2(0., 5.15) + d * radii;
        // A shallow tilt keeps a sliver of the opening visible from the side.
        let bow = d.x * (0.23 + 0.07 * d.y);
        let spill = (-d.y).max(0.).powi(3);
        let outward = (d / radii).normalize();
        section.map(|(offset, y, rgb)| {
            let p = centre + outward * offset * thickness;
            let light = rgb * (0.83 + 0.17 * d.y.abs()) + vec3(44., 97., 79.) * spill;
            (vec3(p.x, bow + y * thickness, p.y), light)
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
    let slope = vec2(grade(vec2(5.3, 0.)), grade(vec2(0., 4.4)));
    let across = vec3(0.70, 0.58, slope.dot(vec2(0.70, 0.58)));
    let along = vec3(-0.70, 0.58, slope.dot(vec2(-0.70, 0.58)));
    let fit = Mat3::from_cols(across, along, Vec3::Z);
    let normals = fit.inverse().transpose();
    for v in &mut g.vertices {
        v.position = fit * v.position;
        v.normal = (normals * v.normal.truncate()).normalize().extend(v.normal.w);
    }
    g
}

pub fn model(active: bool, ground: impl Fn(Vec2) -> f32) -> Geo {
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
    fn flush_on_a_grade_and_open_through_the_middle() {
        for slope in [Vec2::ZERO, vec2(0.16, -0.11), vec2(-0.16, 0.11)] {
            let ground = |p: Vec2| slope.dot(p);
            for active in [false, true] {
                let g = model(active, ground);
                let (lo, hi) = g.bounds();
                assert!(lo.x >= -5.5 && hi.x <= 5.5 && lo.y >= -4.5 && hi.y <= 4.5);
                assert!(lo.z < -0.8);
                if active {
                    assert!((9.5..9.7).contains(&hi.z));
                } else {
                    assert!((2.0..2.3).contains(&hi.z));
                }
                for v in &g.vertices {
                    assert!(v.position.is_finite() && v.normal.is_finite());
                    if !active && v.position.truncate().length() > 1.7 {
                        assert!(v.position.z - ground(v.position.truncate()) < 0.85);
                    }
                }
                for tri in g.indices.as_chunks::<3>().0 {
                    let p = tri.map(|i| g.vertices[i as usize].position);
                    assert!(p.iter().all(|v| v.z <= 2.35) || p.iter().all(|v| v.z >= 7.7)
                        || p.iter().all(|v| v.x >= 1.7) || p.iter().all(|v| v.x <= -1.7));
                }
            }
        }
    }
}
