//! Sweep a convex section along an open path. Each sweep is one ink part.
use super::{Geo, Mat};
use macroquad::prelude::*;

/// Rectangle centred on the path, with a straight chamfer at each corner.
pub fn bevel(half: Vec2, cut: f32) -> [Vec2; 8] {
    assert!(half.is_finite() && cut > 0.0 && cut < half.min_element());
    let (x, y) = (half.x, half.y);
    [
        vec2(x, y - cut),
        vec2(x - cut, y),
        vec2(cut - x, y),
        vec2(-x, y - cut),
        vec2(-x, cut - y),
        vec2(cut - x, -y),
        vec2(x - cut, -y),
        vec2(x, cut - y),
    ]
}

/// One bevelled cross-section along a transported sweep: centre on the path,
/// axial roll in radians, half-extents `(along across, along tangent × across)`
/// and corner chamfer cut.
#[derive(Clone, Copy)]
pub struct Section {
    pub centre: Vec3,
    pub roll: f32,
    pub half: Vec2,
    pub cut: f32,
}

/// Each sample gives the centre and absolute roll in radians. Transport the unrolled
/// frame by the shortest turn between tangents, starting with local X along `across`
/// projected onto the first section. Use a strictly convex CCW profile. Sample bends
/// and roll finely enough that adjacent sections don't fold through one another.
#[allow(dead_code)]
pub fn twisted_sweep(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    profile: &[Vec2],
    across: Vec3,
    path: &[(Vec3, f32)],
) {
    assert!(profile.len() >= 3 && path.len() >= 2);
    let centres: Vec<_> = path.iter().map(|&(c, _)| c).collect();
    let (directions, frames) = transport(&centres, across);
    let mut rings = Vec::with_capacity(path.len());
    let mut distance = 0.0;
    for (i, (&(centre, roll), &(tangent, x))) in path.iter().zip(&frames).enumerate() {
        assert!(roll.is_finite());
        if i > 0 {
            distance += centre.distance(path[i - 1].0);
        }
        let u = Quat::from_axis_angle(tangent, roll) * x;
        let v = tangent.cross(u);
        let ring: Vec<_> = profile.iter().map(|p| centre + p.x * u + p.y * v).collect();
        rings.push((ring, distance));
    }
    emit_sweep(
        g,
        mat,
        shade,
        &directions,
        &frames,
        &rings,
        profile,
        profile,
        false,
    );
}

/// Sweep a varying chamfered rectangle along an open path using parallel transport
/// and smooth interior strip normals (keeping crisp joint bevels at both end segments).
#[allow(dead_code)]
pub fn twisted_bevel_sweep(g: &mut Geo, mat: Mat, shade: f32, across: Vec3, sections: &[Section]) {
    assert!(sections.len() >= 2);
    let centres: Vec<_> = sections.iter().map(|s| s.centre).collect();
    let (directions, frames) = transport(&centres, across);
    let mut rings = Vec::with_capacity(sections.len());
    let mut distance = 0.0;
    let mut first_uv = [Vec2::ZERO; 8];
    let mut last_uv = [Vec2::ZERO; 8];
    for (i, (&sec, &(tangent, x))) in sections.iter().zip(&frames).enumerate() {
        assert!(sec.roll.is_finite());
        if i > 0 {
            distance += sec.centre.distance(sections[i - 1].centre);
        }
        let prof = bevel(sec.half, sec.cut);
        if i == 0 {
            first_uv = prof;
        }
        if i + 1 == sections.len() {
            last_uv = prof;
        }
        let u = Quat::from_axis_angle(tangent, sec.roll) * x;
        let v = tangent.cross(u);
        let ring: Vec<_> = prof
            .iter()
            .map(|p| sec.centre + p.x * u + p.y * v)
            .collect();
        rings.push((ring, distance));
    }
    emit_sweep(
        g,
        mat,
        shade,
        &directions,
        &frames,
        &rings,
        &first_uv,
        &last_uv,
        sections.len() >= 4,
    );
}

/// Sweep a rolled chamfered section scaled into the exact unrolled `(half.x, half.y)`
/// bounding envelope at every station, so side and front silhouettes stay flush at
/// every roll angle and masonry joint.
pub fn twisted_envelope_sweep(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    across: Vec3,
    sections: &[Section],
) {
    assert!(sections.len() >= 2);
    let centres: Vec<_> = sections.iter().map(|s| s.centre).collect();
    let (directions, frames) = transport(&centres, across);
    let mut rings = Vec::with_capacity(sections.len());
    let mut distance = 0.0;
    let mut first_uv = [Vec2::ZERO; 8];
    let mut last_uv = [Vec2::ZERO; 8];
    for (i, (&sec, &(tangent, x))) in sections.iter().zip(&frames).enumerate() {
        assert!(sec.roll.is_finite() && sec.half.is_finite() && sec.half.min_element() > 0.0);
        if i > 0 {
            distance += sec.centre.distance(sections[i - 1].centre);
        }
        let f = (sec.cut / sec.half.min_element()).clamp(0.05, 0.48);
        let unit = bevel(Vec2::ONE, f);
        let (sr, cr) = sec.roll.sin_cos();
        let ext = (cr.abs() + (1.0 - f) * sr.abs()).max((1.0 - f) * cr.abs() + sr.abs());
        let prof = unit.map(|p| {
            let rot = vec2(p.x * cr - p.y * sr, p.x * sr + p.y * cr) / ext;
            vec2(rot.x * sec.half.x, rot.y * sec.half.y)
        });
        if i == 0 {
            first_uv = prof;
        }
        if i + 1 == sections.len() {
            last_uv = prof;
        }
        let y = tangent.cross(x);
        let ring: Vec<_> = prof
            .iter()
            .map(|p| sec.centre + p.x * x + p.y * y)
            .collect();
        rings.push((ring, distance));
    }
    emit_sweep(
        g,
        mat,
        shade,
        &directions,
        &frames,
        &rings,
        &first_uv,
        &last_uv,
        sections.len() >= 4,
    );
}

fn transport(centres: &[Vec3], across: Vec3) -> (Vec<Vec3>, Vec<(Vec3, Vec3)>) {
    let directions: Vec<_> = centres
        .windows(2)
        .map(|w| (w[1] - w[0]).try_normalize().expect("distinct centres"))
        .collect();
    let mut tangent = directions[0];
    let mut x = tangent
        .cross(across)
        .cross(tangent)
        .try_normalize()
        .expect("across parallel to path");
    let mut frames = Vec::with_capacity(centres.len());
    for i in 0..centres.len() {
        if i > 0 {
            let next = match directions.get(i) {
                Some(&d) => (directions[i - 1] + d)
                    .try_normalize()
                    .expect("path doubles back"),
                None => directions[i - 1],
            };
            let transported = Quat::from_rotation_arc(tangent, next) * x;
            // Reproject after tiny turns that round to an identity rotation.
            x = next.cross(transported).cross(next).normalize();
            tangent = next;
        }
        frames.push((tangent, x));
    }
    (directions, frames)
}

#[allow(clippy::too_many_arguments)]
fn emit_sweep(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    directions: &[Vec3],
    frames: &[(Vec3, Vec3)],
    rings: &[(Vec<Vec3>, f32)],
    start_uv: &[Vec2],
    end_uv: &[Vec2],
    smooth_interior: bool,
) {
    g.next_part();
    let (first, last) = (&rings[0].0, &rings[rings.len() - 1].0);
    let start: Vec<_> = first.iter().rev().copied().collect();
    let uv: Vec<_> = start_uv.iter().rev().copied().collect();
    g.face(mat, shade, -directions[0], &start, &uv);
    g.face(mat, shade, frames[frames.len() - 1].0, last, end_uv);
    // A twisted quad isn't planar. Use the two incident edges at each corner
    // for the normal so the diagonal doesn't draw a crease across the face.
    // When `smooth_interior` is set, blend corner normals across interior rings
    // (1..segs-1) while keeping crisp seams at the start/end bevel collars.
    let segs = rings.len() - 1;
    let n = first.len();
    let mut s = 0.0;
    for i in 0..n {
        let j = (i + 1) % n;
        let t = s + start_uv[i].distance(start_uv[j]);
        let mut quads: Vec<([Vec3; 4], [Vec2; 4], [Vec3; 4])> = Vec::with_capacity(segs);
        for seg in 0..segs {
            let ((a, d), (b, e)) = (&rings[seg], &rings[seg + 1]);
            let p = [a[i], a[j], b[j], b[i]];
            let uv = [vec2(*d, s), vec2(*d, t), vec2(*e, t), vec2(*e, s)];
            let normals = [0, 1, 2, 3].map(|k| {
                (p[(k + 1) % 4] - p[k])
                    .cross(p[(k + 3) % 4] - p[k])
                    .normalize_or_zero()
            });
            quads.push((p, uv, normals));
        }
        for seg in 0..segs {
            let (p, uv, mut normals) = quads[seg];
            if smooth_interior && seg >= 1 && seg + 1 < segs {
                if seg > 1 {
                    normals[0] = (normals[0] + quads[seg - 1].2[3]).normalize_or_zero();
                    normals[1] = (normals[1] + quads[seg - 1].2[2]).normalize_or_zero();
                }
                if seg + 2 < segs {
                    normals[2] = (normals[2] + quads[seg + 1].2[1]).normalize_or_zero();
                    normals[3] = (normals[3] + quads[seg + 1].2[0]).normalize_or_zero();
                }
            }
            g.smooth(mat, shade, &normals, &p, &uv);
        }
        s = t;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn bevel_retains_extents_and_removes_four_triangles() {
        let half = vec2(2.0, 1.0);
        let p = bevel(half, 0.25);
        let area: f32 = (0..8).map(|i| p[i].perp_dot(p[(i + 1) % 8]) * 0.5).sum();
        assert_eq!(area, 8.0 - 2.0 * 0.25 * 0.25);
        assert!(p.iter().all(|v| v.x.abs() == half.x || v.y.abs() == half.y));
    }

    #[test]
    fn roll_is_absolute_and_caps_face_out() {
        let mut g = Geo::default();
        let p = bevel(vec2(2.0, 1.0), 0.25);
        let path = [
            (Vec3::ZERO, 0.0),
            (3.0 * Vec3::Z, 0.6),
            (6.0 * Vec3::Z, FRAC_PI_2),
        ];
        twisted_sweep(&mut g, Mat::Sandstone, 1.0, &p, Vec3::X, &path);
        let end = g.vertices[8];
        assert!((end.position - vec3(-0.75, 2.0, 6.0)).length() < 1e-5);
        assert_eq!(g.vertices[0].normal.z, -1.0);
        assert_eq!(end.normal.z, 1.0);
    }

    #[test]
    fn bend_carries_the_section_without_rolling_it() {
        let mut g = Geo::default();
        let p = bevel(vec2(1.0, 0.5), 0.1);
        let path = [
            (Vec3::ZERO, 0.0),
            (5.0 * Vec3::Z, 0.0),
            (vec3(5.0, 0.0, 5.0), 0.0),
        ];
        twisted_sweep(&mut g, Mat::Sandstone, 1.0, &p, Vec3::X, &path);
        // Turning from +Z to +X carries local X to -Z and preserves local Y.
        assert!(g.vertices[8].position.distance(vec3(5.0, 0.4, 4.0)) < 1e-5);
        assert_eq!(g.vertices[8].normal.truncate(), Vec3::X);
    }

    #[test]
    #[should_panic(expected = "distinct centres")]
    fn duplicate_centres_have_no_tangent() {
        let path = [(Vec3::ZERO, 0.0); 2];
        twisted_sweep(
            &mut Geo::default(),
            Mat::Sandstone,
            1.0,
            &bevel(Vec2::ONE, 0.2),
            Vec3::X,
            &path,
        );
    }

    #[test]
    fn bent_sweep_is_closed_and_one_part() {
        let g = sample(true, true);
        assert_eq!(g.indices.len() / 3, 16 * 8 * 2 + 2 * 6);
        for v in &g.vertices {
            assert!(
                v.position.is_finite() && v.uv.is_finite() && v.normal.truncate().is_normalized()
            );
            assert_eq!(v.color[3], g.vertices[0].color[3]);
        }
        let mut edges = std::collections::HashMap::new();
        for tri in g.indices.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|i| g.vertices[tri[i] as usize]);
            assert!(
                (b.position - a.position)
                    .cross(c.position - a.position)
                    .dot(a.normal.truncate())
                    > 0.0
            );
            let key = |v: Vertex| v.position.to_array().map(f32::to_bits);
            for edge in [(a, b), (b, c), (c, a)] {
                assert!(edges.insert((key(edge.0), key(edge.1)), ()).is_none());
            }
        }
        assert!(edges.keys().all(|&(a, b)| edges.contains_key(&(b, a))));
    }

    #[test]
    fn bevelled_twisted_sweep_is_closed_and_smooth_inside() {
        let mut g = Geo::default();
        let sections: Vec<_> = (0..=8)
            .map(|i| {
                let t = i as f32 / 8.0;
                let inset = if i == 0 || i == 8 { 0.25 } else { 0.0 };
                let half = vec2(2.6 - 0.2 * t - inset, 2.4 - inset);
                Section {
                    centre: vec3(
                        8.0 * (t * FRAC_PI_2).sin(),
                        0.0,
                        8.0 * (1.0 - (t * FRAC_PI_2).cos()),
                    ),
                    roll: -FRAC_PI_2 * t * t * (3.0 - 2.0 * t),
                    half,
                    cut: 0.35 * half.min_element(),
                }
            })
            .collect();
        twisted_bevel_sweep(&mut g, Mat::Sandstone, 1.0, Vec3::Y, &sections);
        assert_eq!(g.indices.len() / 3, 8 * 8 * 2 + 2 * 6);
        let mut edges = std::collections::HashMap::new();
        for tri in g.indices.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|i| g.vertices[tri[i] as usize]);
            assert!(
                (b.position - a.position)
                    .cross(c.position - a.position)
                    .dot(a.normal.truncate())
                    > 0.0
            );
            let key = |v: Vertex| v.position.to_array().map(f32::to_bits);
            for edge in [(a, b), (b, c), (c, a)] {
                assert!(edges.insert((key(edge.0), key(edge.1)), ()).is_none());
            }
        }
        assert!(edges.keys().all(|&(a, b)| edges.contains_key(&(b, a))));
    }

    #[test]
    fn envelope_twisted_sweep_holds_exact_bounds_at_every_roll() {
        let mut g = Geo::default();
        let half = vec2(2.8, 1.9);
        let sections: Vec<_> = (0..=8)
            .map(|i| {
                let t = i as f32 / 8.0;
                Section {
                    centre: vec3(0.0, 0.0, 12.0 * t),
                    roll: -FRAC_PI_2 * t,
                    half,
                    cut: 0.36 * half.min_element(),
                }
            })
            .collect();
        twisted_envelope_sweep(&mut g, Mat::Sandstone, 1.0, Vec3::Y, &sections);
        for v in &g.vertices {
            assert!(v.position.y.abs() <= half.x + 1e-4);
            assert!(v.position.x.abs() <= half.y + 1e-4);
        }
        // Mid-roll station (t = 0.5, z = 6) reaches both exact envelopes without pinching.
        let mid: Vec<_> = g
            .vertices
            .iter()
            .filter(|v| (v.position.z - 6.0).abs() < 1e-4)
            .collect();
        assert!(
            (mid.iter()
                .map(|v| v.position.y.abs())
                .fold(0.0f32, f32::max)
                - half.x)
                .abs()
                < 1e-4
        );
        assert!(
            (mid.iter()
                .map(|v| v.position.x.abs())
                .fold(0.0f32, f32::max)
                - half.y)
                .abs()
                < 1e-4
        );
    }

    fn sample(chamfer: bool, twist: bool) -> Geo {
        let mut g = Geo::default();
        let p = bevel(vec2(2.4, 1.3), 0.42);
        let square = [
            vec2(2.4, 1.3),
            vec2(-2.4, 1.3),
            vec2(-2.4, -1.3),
            vec2(2.4, -1.3),
        ];
        let path: Vec<_> = (0..=16)
            .map(|i| {
                let t = i as f32 / 16.0;
                (
                    vec3(3.0 * t * t, 1.5 * t, 12.0 * t),
                    if twist { 2.2 * t } else { 0.0 },
                )
            })
            .collect();
        twisted_sweep(
            &mut g,
            Mat::Sandstone,
            1.0,
            if chamfer { &p } else { &square },
            Vec3::X,
            &path,
        );
        g
    }

    // Offline comparison only. Send triangles out to Blender, never load a mesh into the game.
    #[test]
    #[ignore = "writes the Blender trial inputs to ROADFOLK_TRIAL"]
    fn export_trial() {
        use std::io::Write;
        let dir = std::path::PathBuf::from(std::env::var_os("ROADFOLK_TRIAL").unwrap());
        let write = |name: &str, g: &Geo, floor: f32| {
            let mut out = std::io::BufWriter::new(std::fs::File::create(dir.join(name)).unwrap());
            for tri in g.indices.as_chunks::<3>().0 {
                let v = [0, 1, 2].map(|i| &g.vertices[tri[i] as usize]);
                if v.iter().all(|p| p.position.z < floor) {
                    continue;
                }
                write!(out, "{}", v[0].color[3]).unwrap();
                for p in v {
                    let (a, n) = (p.position, p.normal);
                    write!(out, " {} {} {} {} {} {}", a.x, a.y, a.z, n.x, n.y, n.z).unwrap();
                }
                writeln!(out).unwrap();
            }
            out.flush().unwrap();
        };
        let model = super::super::ruins::model(sim::RuinKind::HarbourLight, 0);
        write("body.txt", &model.geo, 21.0);
        write("gem.txt", &model.floating[0].geo, 0.0);
        write("plain.txt", &sample(false, false), 0.0);
        write("bevel.txt", &sample(true, false), 0.0);
        write("twist.txt", &sample(true, true), 0.0);
    }
}
