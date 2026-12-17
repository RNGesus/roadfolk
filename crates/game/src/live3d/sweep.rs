//! Sweep a convex section along an open path. Each sweep is one ink part.
use super::{Geo, Mat};
use macroquad::prelude::*;

/// Rectangle centred on the path, with a straight chamfer at each corner.
pub fn bevel(half: Vec2, cut: f32) -> [Vec2; 8] {
    assert!(half.is_finite() && cut > 0.0 && cut < half.min_element());
    let (x, y) = (half.x, half.y);
    [
        vec2(x, y - cut), vec2(x - cut, y), vec2(cut - x, y), vec2(-x, y - cut),
        vec2(-x, cut - y), vec2(cut - x, -y), vec2(x - cut, -y), vec2(x, cut - y),
    ]
}

/// Each sample gives the centre and absolute roll in radians. Transport the unrolled
/// frame by the shortest turn between tangents, starting with local X along `across`
/// projected onto the first section. Use a strictly convex CCW profile. Sample bends
/// and roll finely enough that adjacent sections don't fold through one another.
pub fn twisted_sweep(g: &mut Geo, mat: Mat, shade: f32, profile: &[Vec2], across: Vec3, path: &[(Vec3, f32)]) {
    assert!(profile.len() >= 3 && path.len() >= 2);
    let directions: Vec<_> = path.windows(2).map(|w| (w[1].0 - w[0].0).try_normalize().expect("distinct centres")).collect();
    let mut tangent = directions[0];
    let mut x = tangent.cross(across).cross(tangent).try_normalize().expect("across parallel to path");
    let mut rings = Vec::with_capacity(path.len());
    let mut distance = 0.0;
    for (i, &(centre, roll)) in path.iter().enumerate() {
        assert!(roll.is_finite());
        if i > 0 {
            distance += centre.distance(path[i - 1].0);
            let next = match directions.get(i) {
                Some(&d) => (directions[i - 1] + d).try_normalize().expect("path doubles back"),
                None => directions[i - 1],
            };
            let transported = Quat::from_rotation_arc(tangent, next) * x;
            // Reproject after tiny turns that round to an identity rotation.
            x = next.cross(transported).cross(next).normalize();
            tangent = next;
        }
        let u = Quat::from_axis_angle(tangent, roll) * x;
        let v = tangent.cross(u);
        let ring: Vec<_> = profile.iter().map(|p| centre + p.x * u + p.y * v).collect();
        rings.push((ring, distance));
    }

    g.next_part();
    let (first, last) = (&rings[0].0, &rings[rings.len() - 1].0);
    let start: Vec<_> = first.iter().rev().copied().collect();
    let uv: Vec<_> = profile.iter().rev().copied().collect();
    g.face(mat, shade, -directions[0], &start, &uv);
    g.face(mat, shade, tangent, last, profile);
    // A twisted quad isn't planar. Use the two incident edges at each corner
    // for the normal so the diagonal doesn't draw a crease across the face.
    let mut s = 0.0;
    for i in 0..profile.len() {
        let j = (i + 1) % profile.len();
        let t = s + profile[i].distance(profile[j]);
        for ((a, d), (b, e)) in rings.iter().zip(rings.iter().skip(1)) {
            let p = [a[i], a[j], b[j], b[i]];
            let uv = [vec2(*d, s), vec2(*d, t), vec2(*e, t), vec2(*e, s)];
            let normals = [0, 1, 2, 3].map(|k| (p[(k + 1) % 4] - p[k]).cross(p[(k + 3) % 4] - p[k]));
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
        let path = [(Vec3::ZERO, 0.0), (3.0 * Vec3::Z, 0.6), (6.0 * Vec3::Z, FRAC_PI_2)];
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
        let path = [(Vec3::ZERO, 0.0), (5.0 * Vec3::Z, 0.0), (vec3(5.0, 0.0, 5.0), 0.0)];
        twisted_sweep(&mut g, Mat::Sandstone, 1.0, &p, Vec3::X, &path);
        // Turning from +Z to +X carries local X to -Z and preserves local Y.
        assert!(g.vertices[8].position.distance(vec3(5.0, 0.4, 4.0)) < 1e-5);
        assert_eq!(g.vertices[8].normal.truncate(), Vec3::X);
    }

    #[test]
    #[should_panic(expected = "distinct centres")]
    fn duplicate_centres_have_no_tangent() {
        let path = [(Vec3::ZERO, 0.0); 2];
        twisted_sweep(&mut Geo::default(), Mat::Sandstone, 1.0, &bevel(Vec2::ONE, 0.2), Vec3::X, &path);
    }

    #[test]
    fn bent_sweep_is_closed_and_one_part() {
        let g = sample(true, true);
        assert_eq!(g.indices.len() / 3, 16 * 8 * 2 + 2 * 6);
        for v in &g.vertices {
            assert!(v.position.is_finite() && v.uv.is_finite() && v.normal.truncate().is_normalized());
            assert_eq!(v.color[3], g.vertices[0].color[3]);
        }
        let mut edges = std::collections::HashMap::new();
        for tri in g.indices.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|i| g.vertices[tri[i] as usize]);
            assert!((b.position - a.position).cross(c.position - a.position).dot(a.normal.truncate()) > 0.0);
            let key = |v: Vertex| v.position.to_array().map(f32::to_bits);
            for edge in [(a, b), (b, c), (c, a)] {
                assert!(edges.insert((key(edge.0), key(edge.1)), ()).is_none());
            }
        }
        assert!(edges.keys().all(|&(a, b)| edges.contains_key(&(b, a))));
    }

    fn sample(chamfer: bool, twist: bool) -> Geo {
        let mut g = Geo::default();
        let p = bevel(vec2(2.4, 1.3), 0.42);
        let square = [vec2(2.4, 1.3), vec2(-2.4, 1.3), vec2(-2.4, -1.3), vec2(2.4, -1.3)];
        let path: Vec<_> = (0..=16).map(|i| {
            let t = i as f32 / 16.0;
            (vec3(3.0 * t * t, 1.5 * t, 12.0 * t), if twist { 2.2 * t } else { 0.0 })
        }).collect();
        twisted_sweep(&mut g, Mat::Sandstone, 1.0, if chamfer { &p } else { &square }, Vec3::X, &path);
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
                if v.iter().all(|p| p.position.z < floor) { continue; }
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
