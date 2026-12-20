//! Cut stone for the castle. A block runs back into the wall. Only its exposed face
//! gets a chamfer and a narrow, recessed bed of pale pointing around the edge.
use super::{Frame, Geo, Hole, Mat, Rng, STONE, Tower, kit};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

/// Each block leaves half the joint at its edge.
const JOINT: f32 = 0.016;
const CHAMFER: f32 = 0.04;
const DEPTH: f32 = 0.56;
const PROUD: f32 = 0.09;
const RETURN: f32 = 0.80;

fn quad(g: &mut Geo, mat: Mat, shade: f32, p: [Vec3; 4]) {
    let u = (p[1] - p[0]).normalize();
    let n = u.cross(p[3] - p[0]).normalize();
    let v = n.cross(u);
    g.smooth(
        mat,
        shade,
        &[n; 4],
        &p,
        &p.map(|q| vec2(q.dot(u), q.dot(v))),
    );
}

/// A stone with a quadrilateral face. Each corner has its own direction into the wall
/// so the ends of the stones in a drum are radial. A false edge is an internal facet
/// of the same block, with neither a joint nor an end face.
fn stone(g: &mut Geo, mat: Mat, shade: f32, face: [Vec3; 4], inward: [Vec3; 4], edge: [bool; 4]) {
    let ring = |depth: f32, inset: f32| -> [Vec3; 4] {
        std::array::from_fn(|i| {
            let prev = (i + 3) % 4;
            let next = (i + 1) % 4;
            let mut p = face[i] + inward[i] * depth;
            if edge[prev] {
                p += (face[next] - face[i]).normalize() * inset;
            }
            if edge[i] {
                p += (face[prev] - face[i]).normalize() * inset;
            }
            p
        })
    };
    let back = ring(DEPTH, 0.0);
    let bed = ring(CHAMFER, 0.0);
    let rim = ring(CHAMFER, JOINT);
    let front = ring(0.0, JOINT + CHAMFER);
    quad(g, mat, shade, front);
    quad(g, mat, shade, [back[3], back[2], back[1], back[0]]);
    for (i, &end) in edge.iter().enumerate() {
        if end {
            let j = (i + 1) % 4;
            quad(g, mat, shade, [back[i], back[j], bed[j], bed[i]]);
            quad(g, STONE, 0.69, [bed[i], bed[j], rim[j], rim[i]]);
            quad(g, mat, shade, [rim[i], rim[j], front[j], front[i]]);
        }
    }
}

/// A fitted arch, occupying the entire opening including its two shoulders. The
/// jambs and tapered voussoirs meet on radial cuts all the way through the reveal.
pub(super) fn arch(g: &mut Geo, rng: &mut Rng, f: &Frame, h: Hole, w: f32, mat: Mat) {
    let pieces = if w > 2.0 {
        9
    } else if w > 0.8 {
        7
    } else {
        5
    };
    let mid = (h.u.0 + h.u.1) * 0.5;
    let outer = (h.u.1 - h.u.0) * 0.5;
    let r = w * 0.5;
    let spring = h.z.1 - outer;
    let at = |u, z| f.at(mid + u, z, 0.17);
    for (a, b) in [(-outer, -r), (r, outer)] {
        g.next_part();
        stone(
            g,
            mat,
            kit::jitter(rng, 0.045),
            [at(a, h.z.0), at(b, h.z.0), at(b, spring), at(a, spring)],
            [-f.n; 4],
            [true; 4],
        );
    }
    let arc = |i: usize, radius: f32| {
        let a = i as f32 * PI / pieces as f32;
        at(a.cos() * radius, spring + a.sin() * radius)
    };
    for i in 0..pieces {
        g.next_part();
        stone(
            g,
            mat,
            kit::jitter(rng, 0.055),
            [arc(i, r), arc(i, outer), arc(i + 1, outer), arc(i + 1, r)],
            [-f.n; 4],
            [true; 4],
        );
    }

    // The spandrels run from the exact facets of the arch to the bed
    // above. Close the sides too, where the head projects from a drum.
    let shoulder = |i| arc(i, outer) - f.n * (0.17 - PROUD);
    let top = |p: Vec3| vec3(p.x, p.y, f.o.z + h.z.1);
    let back = |p: Vec3| p - f.n * (DEPTH - 0.17 + PROUD);
    g.next_part();
    for i in 0..pieces {
        let (p, q) = (shoulder(i + 1), shoulder(i));
        quad(g, STONE, 0.98, [p, q, top(q), top(p)]);
    }
    let (a, b) = (shoulder(pieces), shoulder(0));
    quad(g, STONE, 0.98, [back(a), a, top(a), back(top(a))]);
    quad(g, STONE, 0.98, [b, back(b), back(top(b)), top(b)]);
    quad(g, STONE, 0.98, [top(a), top(b), back(top(b)), back(top(a))]);
}

/// Number the half-stones, so alternate beds start one half-stone further
/// round the circle. An opening spans two of these units, across two courses.
struct Drum {
    centre: Vec3,
    radius: f32,
    half_stones: i32,
    base: f32,
    rise: f32,
    rows: usize,
}

impl Drum {
    fn new(t: &Tower) -> Self {
        let rows = ((t.z.1 - t.z.0) / kit::COURSE).round() as usize;
        let radius = t.r + 0.12;
        Self {
            centre: t.c,
            radius,
            half_stones: 2 * (TAU * radius / 1.30).round().max(5.0) as i32,
            base: t.z.0,
            rise: (t.z.1 - t.z.0) / rows as f32,
            rows,
        }
    }

    fn unit(&self, degrees: i32) -> i32 {
        ((degrees as f32).to_radians() / self.angle(1)).round() as i32
    }

    fn angle(&self, unit: i32) -> f32 {
        TAU * unit.rem_euclid(self.half_stones) as f32 / self.half_stones as f32
    }

    fn level(&self, row: usize) -> f32 {
        self.base + self.rise * row as f32
    }

    /// Start just after the opening and end at its far jamb, even across angle zero.
    fn course(&self, row: usize, opening: Option<i32>, mut lay: impl FnMut(i32, i32)) {
        let parity = (row % 2) as i32;
        let mut start = opening.map_or(parity, |centre| centre + 1);
        let stop = start + self.half_stones - if opening.is_some() { 2 } else { 0 };
        while start < stop {
            let end = (start + 2 - (start - parity).rem_euclid(2)).min(stop);
            lay(start, end);
            start = end;
        }
    }

    fn block(&self, g: &mut Geo, row: usize, start: i32, end: i32, shade: f32) {
        g.next_part();
        for unit in start..end {
            let a = kit::round(self.angle(unit));
            let b = kit::round(self.angle(unit + 1));
            let at = |n: Vec3, row| self.centre + n * self.radius + Vec3::Z * self.level(row);
            stone(
                g,
                STONE,
                shade,
                [at(a, row), at(b, row), at(b, row + 1), at(a, row + 1)],
                [-a, -b, -b, -a],
                [true, unit + 1 == end, true, unit == start],
            );
        }
    }

    fn body(&self, g: &mut Geo, rng: &mut Rng, windows: &[(usize, i32)]) {
        for row in 0..self.rows {
            let opening = windows
                .iter()
                .find(|&&(sill, _)| (sill..sill + 2).contains(&row))
                .map(|&(_, degrees)| self.unit(degrees));
            self.course(row, opening, |a, b| {
                self.block(g, row, a, b, kit::jitter(rng, 0.05));
            });
        }
    }

    fn slit(&self, g: &mut Geo, rng: &mut Rng, row: usize, unit: i32) {
        let n = kit::round(self.angle(unit));
        let angle = self.angle(1);
        let half = self.radius * angle.sin();
        let f = Frame::new(
            self.centre + n * (self.radius * angle.cos()),
            Vec3::Z.cross(n),
            n,
        );
        let h = Hole {
            u: (-half, half),
            z: (self.level(row), self.level(row + 2)),
        };
        // The chord puts both sides of the arch on the ends of the radial blocks.
        let w = 0.46;
        f.boxed(
            g,
            Mat::Interior,
            0.76,
            (-w * 0.5, w * 0.5),
            h.z,
            (-0.34, -0.29),
            0.0,
        );
        arch(g, rng, &f, h, w, STONE);
        let sill = self.radius * (1.0 - angle.cos()) + 0.16;
        f.boxed(
            g,
            STONE,
            1.055,
            (-half - 0.07, half + 0.07),
            (h.z.0 - 0.29, h.z.0),
            (-0.32, sill),
            0.05,
        );
    }
}

pub(super) fn drum(g: &mut Geo, rng: &mut Rng, t: &Tower) {
    let drum = Drum::new(t);
    drum.body(g, rng, t.windows);
    for &(row, degrees) in t.windows {
        drum.slit(g, rng, row, drum.unit(degrees));
    }
}

/// An outside corner interlocks with the next wall. At a window or an abutting
/// wall, both courses stop at the same cut instead.
#[derive(Clone, Copy)]
pub(super) enum End {
    Corner(f32),
    Join(f32),
}

impl End {
    fn at(self, out: f32) -> f32 {
        match self {
            Self::Corner(u) => u + out,
            Self::Join(u) => u,
        }
    }
}

/// Divide the whole run first. The alternate course has half stones at the ends.
/// At a corner the adjoining wall's header already occupies that half.
fn bond(ends: [End; 2], offset: bool, mut lay: impl FnMut(f32, f32)) {
    let [left, right] = ends;
    let (a, b) = (left.at(-PROUD), right.at(PROUD));
    let count = ((b - a) / (2. * RETURN)).round().max(1.0) as usize;
    let pitch = (b - a) / count as f32;
    if !offset || b - a < 1.35 {
        for k in 0..count {
            lay(a + pitch * k as f32, a + pitch * (k + 1) as f32);
        }
        return;
    }
    let first = usize::from(matches!(left, End::Corner(_)));
    let last = count - usize::from(matches!(right, End::Corner(_)));
    let mut start = if first == 1 { a + RETURN } else { a };
    for k in first..=last {
        let end = if k < last {
            a + (k as f32 + 0.5) * pitch
        } else if last == count {
            b
        } else {
            b - RETURN
        };
        lay(start, end);
        start = end;
    }
}

/// All openings start and finish on a bed. Only cut courses between those two
/// levels, so the bond continues uninterrupted over a lintel and below a sill.
pub(super) fn wall(
    g: &mut Geo,
    rng: &mut Rng,
    f: &Frame,
    ends: [End; 2],
    levels: &[f32],
    holes: &[Hole],
) {
    for h in holes {
        g.mark(f, h.u, h.z, true, "opening");
    }
    for (row, zz) in levels.windows(2).enumerate() {
        let z = (zz[0], zz[1]);
        let offset = (row % 2 == 0) == (f.u.x.abs() > 0.5);
        let mut start = ends[0];
        let mut run = |start: End, stop: End| {
            let (left, right) = (start.at(-PROUD), stop.at(PROUD));
            if right - left < 0.001 {
                return;
            }
            // Recessed pointing just behind the chamfers. Wrap it around the
            // exposed ends of the headers as well.
            let d = PROUD - CHAMFER - JOINT;
            let (a, b) = (start.at(-d), stop.at(d));
            g.next_part();
            quad(
                g,
                STONE,
                0.69,
                [
                    f.at(a, z.0, d),
                    f.at(b, z.0, d),
                    f.at(b, z.1, d),
                    f.at(a, z.1, d),
                ],
            );
            bond([start, stop], offset, |a, b| {
                let quoin = (matches!(start, End::Corner(_)) && a == left)
                    || (matches!(stop, End::Corner(_)) && (b - right).abs() < 0.001);
                let shade = kit::jitter(rng, 0.05) * if quoin { 1.045 } else { 1.0 };
                let us = (a + JOINT, b - JOINT);
                let zs = (z.0 + JOINT, z.1 - JOINT);
                f.boxed(
                    g,
                    STONE,
                    shade,
                    us,
                    zs,
                    (PROUD - RETURN + JOINT, PROUD - JOINT),
                    CHAMFER,
                );
                g.mark(f, us, zs, false, if quoin { "quoin" } else { "course" });
            });
        };
        for h in holes.iter().filter(|h| h.z.0 < z.1 && h.z.1 > z.0) {
            run(start, End::Join(h.u.0));
            start = End::Join(h.u.1);
        }
        run(start, ends[1]);
    }
}

/// Arrow loop in the flat curtain wall. Light catches the deep sill and the
/// lintel carried past the reveal on both sides.
pub(super) fn loop_window(g: &mut Geo, f: &Frame, h: Hole) {
    let (a, b) = h.u;
    let (bottom, top) = (h.z.0 + 0.10, h.z.1 - 0.22);
    f.boxed(
        g,
        Mat::Interior,
        0.76,
        (a + 0.2, b - 0.2),
        (bottom, top),
        (-0.45, -0.35),
        0.0,
    );
    for u in [(a, a + 0.2), (b - 0.2, b)] {
        f.boxed(g, STONE, 1.02, u, (bottom, top), (-0.49, 0.11), 0.035);
    }
    f.boxed(
        g,
        STONE,
        1.05,
        (a - 0.06, b + 0.06),
        (h.z.0 - 0.14, bottom),
        (-0.50, 0.23),
        0.045,
    );
    f.boxed(
        g,
        STONE,
        1.03,
        (a - 0.09, b + 0.09),
        (top, h.z.1 + 0.10),
        (-0.50, 0.19),
        0.045,
    );
}

/// A wing can meet the hall and then an engaged tower at the same end.
/// Stop on the outside of the hall, with the final stone tucked into the
/// drum. The hall's own faces sit just outside its plan.
pub(super) fn ends(f: &Frame, len: f32) -> [End; 2] {
    let (lo, hi) = super::HALL;
    [(0., 1.), (len, -1.)].map(|(u, direction)| {
        let p = f.at(u, 0., PROUD).truncate();
        let mut end = End::Corner(u);
        if p.abs_diff_eq(p.clamp(lo, hi), 0.001) {
            let along = f.u.truncate() * direction;
            let reach = (lo - p).dot(along).max((hi - p).dot(along));
            end = End::Join(u + direction * reach);
        }
        let u = end.at(0.);
        let p = f.at(u, 0., PROUD).truncate();
        for t in super::TOWERS {
            if t.z.0 <= f.o.z && p.distance(t.c.truncate()) < t.r {
                let v = t.c.truncate() - p;
                let half = (t.r * t.r - v.dot(f.n.truncate()).powi(2)).sqrt();
                return End::Join(u + v.dot(f.u.truncate()) + direction * half);
            }
        }
        end
    })
}

/// Carry the parapet on corbels. One solid merlon straddles each corner,
/// shared with the next face. Leave the space taken up by a turret clear.
pub(super) fn battlements(
    g: &mut Geo,
    rng: &mut Rng,
    f: &Frame,
    len: f32,
    top: f32,
    holes: &[Hole],
) {
    let clear = |u: f32, z: f32, margin: f32| {
        let p = f.at(u, z, 0.).truncate();
        let (lo, hi) = super::HALL;
        p.distance(p.clamp(lo, hi)) > margin
            && super::TOWERS
                .iter()
                .all(|t| z < t.z.0 || p.distance(t.c.truncate()) > t.r + margin)
    };
    let n = (len / 1.25).round();
    for k in 0..n as usize {
        let u = (k as f32 + 0.5) * len / n;
        let us = (u - 0.28, u + 0.28);
        let zs = (top - 0.8, top);
        if !clear(u, top, 0.28)
            || holes
                .iter()
                .any(|h| h.u.0 < us.1 + 0.15 && h.u.1 > us.0 - 0.15 && h.z.1 > zs.0 - 0.15)
        {
            continue;
        }
        f.boxed(
            g,
            STONE,
            kit::jitter(rng, 0.05),
            us,
            zs,
            (-0.2, 0.35),
            kit::BEVEL,
        );
        g.mark(f, us, zs, false, "corbel");
    }

    let out = 0.28;
    let crown = Frame::new(f.at(-out, top, out), f.u, f.n);
    let length = len + out * 2.;
    wall(g, rng, &crown, ends(&crown, length), &[0., 0.8], &[]);

    let count = ((len + 0.7) / 2.1).round();
    for k in 0..count as usize {
        let centre = 0.11 + k as f32 * (len - 0.22) / count;
        if !clear(centre, top + 0.8, 0.35) {
            continue;
        }
        let half = if k == 0 { 0.44 } else { 0.55 };
        let (a, b) = (centre - half, centre + half);
        f.boxed(
            g,
            STONE,
            kit::jitter(rng, 0.055),
            (a, b),
            (top + 0.8, top + 1.85),
            (-0.55, 0.33),
            0.09,
        );
        f.boxed(
            g,
            STONE,
            0.97,
            (a - 0.08, b + 0.08),
            (top + 1.85, top + 2.1),
            (-0.63, 0.41),
            0.055,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tower_blocks_reach_both_jambs_and_leave_only_the_slit_open() {
        for t in super::super::TOWERS {
            let d = Drum::new(t);
            let mut g = Geo::default();
            d.body(&mut g, &mut Rng::new(1), t.windows);

            // Count the front facets in the mesh before the arches go in. Every
            // half-stone should be covered exactly once, including across angle zero.
            let step = d.angle(1);
            let face_radius = d.radius * (step * 0.5).cos();
            let inner = (d.radius - DEPTH) * (step * 0.5).cos();
            let mut faces = vec![vec![0; d.half_stones as usize]; d.rows];
            let mut backs = faces.clone();
            for tri in g.indices.as_chunks::<3>().0 {
                let v = &g.vertices[tri[0] as usize];
                let p = v.position - d.centre;
                let n = v.normal.truncate();
                if n.z.abs() > 0.001 {
                    continue;
                }
                let (out, counts) = if (p.dot(n) - face_radius).abs() < 0.001 {
                    (n, &mut faces)
                } else if (p.dot(n) + inner).abs() < 0.001 {
                    (-n, &mut backs)
                } else {
                    continue;
                };
                let unit = (out.y.atan2(out.x).rem_euclid(TAU) / step) as usize;
                let mid_z = tri
                    .map(|i| g.vertices[i as usize].position.z)
                    .iter()
                    .sum::<f32>()
                    / 3.;
                let row = ((mid_z - d.base) / d.rise) as usize;
                counts[row][unit] += 1;
            }
            let mut expected = vec![vec![2; d.half_stones as usize]; d.rows];
            for &(row, degrees) in t.windows {
                let centre = d.unit(degrees);
                for i in [centre - 1, centre] {
                    let index = i.rem_euclid(d.half_stones) as usize;
                    for band in &mut expected[row..row + 2] {
                        assert_eq!(band[index], 2, "overlapping slits at {:?}", t.c);
                        band[index] = 0;
                    }
                }
            }
            assert_eq!(faces, expected, "drum at {:?}", t.c);
            assert_eq!(backs, expected, "missing deep returns at {:?}", t.c);
        }
    }

    #[test]
    fn a_slit_cuts_only_its_own_courses() {
        let mut g = Geo::default();
        let f = Frame::new(Vec3::ZERO, Vec3::Y, Vec3::X);
        let slit = Hole {
            u: (2.1, 3.0),
            z: (0.9, 2.7),
        };
        let ends = [End::Join(0.), End::Join(6.4)];
        wall(
            &mut g,
            &mut Rng::new(2),
            &f,
            ends,
            &[0., 0.9, 1.8, 2.7, 3.6],
            &[slit],
        );
        let (lo, hi) = g.bounds();
        assert!(hi.x - lo.x > 0.7);
        for row in 0..4 {
            let z = (row as f32 + 0.5) * 0.9;
            let mut u = 0.;
            for mark in g
                .walls
                .iter()
                .filter(|m| !m.hole && m.zs.0 < z && m.zs.1 > z)
            {
                if (1..=2).contains(&row) {
                    assert!(mark.us.1 <= slit.u.0 || mark.us.0 >= slit.u.1);
                    if (u - slit.u.0).abs() < 0.001 {
                        u = slit.u.1;
                    }
                }
                assert!((mark.us.0 - JOINT - u).abs() < 0.001);
                assert!(mark.us.1 - mark.us.0 > 0.5);
                u = mark.us.1 + JOINT;
                if row == 0 || row == 3 {
                    let half = (u / 0.8).round();
                    assert!((u - 0.8 * half).abs() < 0.001);
                    if u < 6.39 {
                        assert_eq!(half as usize % 2, row % 2);
                    }
                }
            }
            assert!((u - 6.4).abs() < 0.001);
        }
    }

    #[test]
    fn adjacent_walls_take_turns_owning_the_corner_block() {
        let front = Frame::new(Vec3::ZERO, Vec3::Y, Vec3::X);
        let side = Frame::new(front.at(4.4, 0., 0.), -Vec3::X, Vec3::Y);
        let ends = [End::Corner(0.), End::Corner(4.4)];
        let mut g = Geo::default();
        for f in [front, side] {
            wall(&mut g, &mut Rng::new(1), &f, ends, &[0., 0.9, 1.8], &[]);
        }
        for (z, front_owns) in [(0.45, true), (1.35, false)] {
            let mut row = g.walls.iter().filter(|w| w.zs.0 < z && z < w.zs.1);
            let a = row.clone().rfind(|w| w.o == front.o).unwrap();
            let b = row.find(|w| w.o == side.o).unwrap();
            // From each nominal corner to the next joint along the exposed face.
            let x = 4.4 + PROUD - JOINT - a.us.1;
            let y = b.us.0 + PROUD - JOINT;
            assert!((x + y - RETURN).abs() < 0.001);
            assert_eq!(x.abs() < 0.001, front_owns);
        }
    }
}
