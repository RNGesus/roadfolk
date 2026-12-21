//! Fitted masonry shared by the castle and the village buildings.
use super::kit::{self, Frame, Hole};
use super::{Geo, LightCourse, Mat, Rng};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

/// Each block leaves half the joint at its edge.
pub(super) const JOINT: f32 = 0.016;
const CHAMFER: f32 = 0.04;
pub(super) const DEPTH: f32 = 0.56;
pub(super) const PROUD: f32 = 0.09;
pub(super) const RETURN: f32 = 0.80;

/// Castle blocks have an even chamfer. Village stone has a hand-cut
/// edge and a depth matched to the wall, jamb or coping it belongs to.
#[derive(Clone, Copy)]
pub(super) enum Cut {
    Dressed,
    Rough(f32),
}

fn quad(g: &mut Geo, mat: Mat, shade: f32, p: [Vec3; 4]) {
    let u = (p[1] - p[0]).normalize();
    // A shoulder can have a reflex corner where it meets the arch.
    // Use both triangles for its outward normal.
    let n = (p[2] - p[0]).cross(p[3] - p[1]).normalize();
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
fn stone(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    face: [Vec3; 4],
    inward: [Vec3; 4],
    cut: Cut,
    edge: [bool; 4],
) -> [usize; 4] {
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
    let back = ring(
        match cut {
            Cut::Dressed => DEPTH,
            Cut::Rough(d) => d,
        },
        0.0,
    );
    let bed = ring(CHAMFER, 0.0);
    let rim = ring(CHAMFER, JOINT);
    let mut front = ring(0.0, JOINT + CHAMFER);
    // Keep the castle's dressed edges. On field stone and village limestone,
    // take a little more off individual corners, never the mating surfaces.
    if matches!(cut, Cut::Rough(_)) {
        for i in 0..4 {
            let prev = (i + 3) % 4;
            if edge[prev] && edge[i] {
                let mut cut = kit::own_stream(face[i]);
                // The outer corners of the last course taper to a narrow
                // strip at the flue. Leave room for the face beyond the bevel.
                let width = face[i]
                    .distance(face[(i + 1) % 4])
                    .min(face[i].distance(face[prev]));
                let room = (0.75 * width - JOINT - CHAMFER).max(0.);
                let wear = cut.range(0., 0.065).min(room);
                front[i] += (face[(i + 1) % 4] - face[i]).normalize() * wear
                    + (face[prev] - face[i]).normalize() * wear;
            }
        }
    }
    // A ring needs the front, back and both bed faces for smooth shading.
    // The returned indices are only used by ring blocks with both beds.
    let first = g.vertices.len();
    let mut faces = [first, first + 4, 0, 0];
    quad(g, mat, shade, front);
    quad(g, mat, shade, [back[3], back[2], back[1], back[0]]);
    for (i, &end) in edge.iter().enumerate() {
        if end {
            let j = (i + 1) % 4;
            if i == 0 || i == 2 {
                faces[2 + i / 2] = g.vertices.len();
            }
            quad(g, mat, shade, [back[i], back[j], bed[j], bed[i]]);
            // Only curved village stones span several facets. Light
            // their pointing and bevel from the two adjacent face corners.
            if matches!(cut, Cut::Rough(_)) && edge.contains(&false) {
                g.light_bevels
                    .push((g.vertices.len(), [first + i, first + j]));
            }
            quad(g, mat, 0.69, [bed[i], bed[j], rim[j], rim[i]]);
            quad(g, mat, shade, [rim[i], rim[j], front[j], front[i]]);
        }
    }
    faces
}

/// A doorway fits a rectangular opening. A projecting arch has exposed
/// outer curves and no square shoulders, as on the smokehouse.
pub(super) enum Arch {
    Wall(Cut),
    Projecting(f32),
}

pub(super) fn arch(g: &mut Geo, rng: &mut Rng, f: &Frame, h: Hole, w: f32, mat: Mat, arch: Arch) {
    let projecting = matches!(arch, Arch::Projecting(_));
    let cut = match arch {
        Arch::Wall(cut) => cut,
        Arch::Projecting(depth) => Cut::Rough(depth),
    };
    let village = matches!(cut, Cut::Rough(_));
    let pieces = if projecting || w > 2.0 {
        9
    } else if village || w > 0.8 {
        7
    } else {
        5
    };
    let mid = (h.u.0 + h.u.1) * 0.5;
    let outer = (h.u.1 - h.u.0) * 0.5;
    let r = w * 0.5;
    let spring = h.z.1 - outer;
    let at = |u, z| f.at(mid + u, z, if projecting { 0.32 } else { 0.17 });
    let rows = if projecting {
        2
    } else if village {
        ((spring - h.z.0) / kit::COURSE).round().max(1.) as usize
    } else {
        1
    };
    let bed = |i| h.z.0 + (spring - h.z.0) * i as f32 / rows as f32;
    for (a, b) in [(-outer, -r), (r, outer)] {
        for i in 0..rows {
            g.next_part();
            stone(
                g,
                mat,
                kit::jitter(rng, if village { 0.065 } else { 0.045 }),
                [
                    at(a, bed(i)),
                    at(b, bed(i)),
                    at(b, bed(i + 1)),
                    at(a, bed(i + 1)),
                ],
                [-f.n; 4],
                cut,
                [true; 4],
            );
        }
    }
    let arc = |i: usize, radius: f32| {
        let a = i as f32 * PI / pieces as f32;
        let (mut u, mut z) = (a.cos() * radius, a.sin() * radius);
        // Dress the outer ends against the jamb line and the upper stones
        // against the header bed. This leaves one cut shoulder either side.
        if village && !projecting && radius == outer {
            let end = i.min(pieces - i);
            if end == 1 {
                u = u.signum() * outer;
            }
            if end >= 3 {
                z = outer;
            }
        }
        at(u, spring + z)
    };
    for i in 0..pieces {
        g.next_part();
        stone(
            g,
            mat,
            kit::jitter(rng, 0.055),
            [arc(i, r), arc(i, outer), arc(i + 1, outer), arc(i + 1, r)],
            [-f.n; 4],
            cut,
            [true; 4],
        );
    }

    if projecting {
        return;
    }

    if let Cut::Rough(depth) = cut {
        for (start, step) in [(0, 1), (pieces as i32, -1)] {
            let p = |i: i32| arc((start + i * step) as usize, outer) - f.n * (0.17 - PROUD);
            let corner = p(1) + Vec3::Z * (f.o.z + h.z.1 - p(1).z);
            let mut face = [p(2), p(1), corner, p(3)];
            if step < 0 {
                face.swap(1, 3);
            }
            g.next_part();
            stone(
                g,
                mat,
                kit::jitter(rng, 0.065),
                face,
                [-f.n; 4],
                Cut::Rough(depth - 0.17 + PROUD),
                [true; 4],
            );
        }
        return;
    }
    // The spandrels run from the exact facets of the arch to the bed
    // above. Close the sides too, where the head projects from a drum.
    let shoulder = |i| arc(i, outer) - f.n * (0.17 - PROUD);
    let top = |p: Vec3| vec3(p.x, p.y, f.o.z + h.z.1);
    let back = |p: Vec3| p - f.n * (DEPTH - 0.17 + PROUD);
    g.next_part();
    for i in 0..pieces {
        let (p, q) = (shoulder(i + 1), shoulder(i));
        quad(g, mat, 0.98, [p, q, top(q), top(p)]);
    }
    let (a, b) = (shoulder(pieces), shoulder(0));
    quad(g, mat, 0.98, [back(a), a, top(a), back(top(a))]);
    quad(g, mat, 0.98, [b, back(b), back(top(b)), top(b)]);
    quad(g, mat, 0.98, [top(a), top(b), back(top(b)), back(top(a))]);
}

/// An outside corner interlocks with the next wall. At a window or an abutting
/// wall, both courses stop at the same cut instead.
#[derive(Clone, Copy)]
pub(super) enum End {
    Corner(f32),
    Join(f32),
}

impl End {
    pub(super) fn at(self, out: f32) -> f32 {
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
    mat: Mat,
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
            if mat == Mat::Limestone {
                // A recessed bed also closes the joints on the exposed
                // ends of the narrow furnace piers.
                f.boxed(
                    g,
                    mat,
                    0.72,
                    (left + 0.065, right - 0.065),
                    z,
                    (PROUD - RETURN, 0.01),
                    0.,
                );
            } else {
                let d = PROUD - CHAMFER - JOINT;
                let (a, b) = (start.at(-d), stop.at(d));
                g.next_part();
                quad(
                    g,
                    mat,
                    0.69,
                    [
                        f.at(a, z.0, d),
                        f.at(b, z.0, d),
                        f.at(b, z.1, d),
                        f.at(a, z.1, d),
                    ],
                );
            }
            // The same cut is shared by the stones on either side of a joint.
            let cut = |u: f32| {
                let margin = (u - left).min(right - u);
                if mat == Mat::Limestone && margin > RETURN + 0.01 {
                    u + kit::own_stream(f.at(u, z.0, 0.)).range(-0.15, 0.15)
                } else {
                    u
                }
            };
            bond([start, stop], offset, |a, b| {
                let quoin = (matches!(start, End::Corner(_)) && a == left)
                    || (matches!(stop, End::Corner(_)) && (b - right).abs() < 0.001);
                let shade = kit::jitter(rng, 0.05) * if quoin { 1.045 } else { 1.0 };
                let us = (cut(a) + JOINT, cut(b) - JOINT);
                let zs = (z.0 + JOINT, z.1 - JOINT);
                let depth = (PROUD - RETURN + JOINT, PROUD - JOINT);
                if mat == Mat::Limestone {
                    f.limestone(g, shade, us, zs, depth);
                } else {
                    f.boxed(g, mat, shade, us, zs, depth, CHAMFER);
                }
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

/// A ring of fitted stones. Each unit spans half a block, so we can
/// stagger joints without changing the polygon shared by adjacent beds.
pub(super) struct Ring {
    pub centre: Vec3,
    pub facets: i32,
    pub mat: Mat,
    pub cut: Cut,
}

impl Ring {
    pub fn angle(&self, unit: i32) -> f32 {
        TAU * unit.rem_euclid(self.facets) as f32 / self.facets as f32
    }

    /// Cut a village block on an arc. Two segments per half-stone keep the
    /// joints staggered and the rings in contact, even at a cut jamb.
    fn curved_block(
        &self,
        g: &mut Geo,
        shade: f32,
        units: std::ops::Range<i32>,
        [lo, hi]: [(f32, f32); 2],
        coping: bool,
        course: &mut Vec<[usize; 4]>,
    ) {
        let segments = units.len() * 2;
        let radial = |i: usize| {
            let k = units.start * 2 + i as i32;
            kit::round(TAU * k.rem_euclid(2 * self.facets) as f32 / (2 * self.facets) as f32)
        };
        let at = |n: Vec3, (r, z)| self.centre + n * r + Vec3::Z * z;
        let mut faces = [[0; 4]; 4];
        for (i, face) in faces[..segments].iter_mut().enumerate() {
            let (a, b) = (radial(i), radial(i + 1));
            let inward = if coping {
                [-Vec3::Z; 4]
            } else {
                [-a, -b, -b, -a]
            };
            *face = stone(
                g,
                self.mat,
                shade,
                [at(a, lo), at(b, lo), at(b, hi), at(a, hi)],
                inward,
                self.cut,
                [true, i + 1 == segments, true, i == 0],
            );
        }

        // Every point on the curved surface has the radial normal at that
        // angle, tilted by the slope of the course. The two sides of each
        // internal edge agree exactly. Leave the end cuts and bevels sharp.
        let (outer, inner) = if coping { (2, 3) } else { (0, 1) };
        let slope = if coping {
            Vec2::X
        } else {
            vec2(hi.1 - lo.1, lo.0 - hi.0).normalize()
        };
        for face in &faces[..segments] {
            for (k, sign) in [(outer, 1.), (inner, -1.)] {
                let first = face[k];
                for v in &mut g.vertices[first..first + 4] {
                    let radial = (v.position - self.centre).truncate().normalize();
                    let n = (radial * slope.x).extend(slope.y) * sign;
                    v.normal = n.extend(v.normal.w);
                }
            }
        }
        course.extend_from_slice(&faces[..segments]);
    }

    fn finish_course(g: &mut Geo, faces: &[[usize; 4]], closed: bool) {
        for (side, _) in faces[0].iter().enumerate() {
            let mut strip: Vec<_> = faces.iter().map(|quad| quad[side]).collect();
            // The upper bed winds in the opposite direction.
            if side == 3 {
                strip.reverse();
            }
            g.light_courses.push(LightCourse {
                closed,
                faces: strip,
            });
        }
    }

    pub(super) fn coping(&self, g: &mut Geo, rng: &mut Rng, z: f32, outer: f32, inner: f32) {
        let mut course = Vec::new();
        for i in (0..self.facets).step_by(2) {
            g.next_part();
            self.curved_block(
                g,
                kit::jitter(rng, 0.05) * 1.12,
                i..i + 2,
                [(outer, z), (inner, z)],
                true,
                &mut course,
            );
        }
        Self::finish_course(g, &course, true);
    }

    /// The two beds give (radius, height). Leave the indicated range of
    /// facets open, starting at its far jamb and wrapping past angle zero.
    pub fn course(
        &self,
        g: &mut Geo,
        rng: &mut Rng,
        row: usize,
        [lo, hi]: [(f32, f32); 2],
        opening: Option<std::ops::Range<i32>>,
    ) {
        let parity = (row % 2) as i32;
        let gap = opening.unwrap_or(parity..parity);
        let mut course = Vec::new();
        let mut start = gap.end;
        let stop = gap.start + self.facets;
        let at = |n: Vec3, (r, z)| self.centre + n * r + Vec3::Z * z;
        while start < stop {
            let end = (start + 2 - (start - parity).rem_euclid(2)).min(stop);
            let shade = kit::jitter(rng, if self.mat == Mat::Ashlar { 0.05 } else { 0.105 });
            g.next_part();
            if matches!(self.cut, Cut::Rough(_)) {
                self.curved_block(g, shade, start..end, [lo, hi], false, &mut course);
            } else {
                for unit in start..end {
                    let a = kit::round(self.angle(unit));
                    let b = kit::round(self.angle(unit + 1));
                    stone(
                        g,
                        self.mat,
                        shade,
                        [at(a, lo), at(b, lo), at(b, hi), at(a, hi)],
                        [-a, -b, -b, -a],
                        self.cut,
                        [true, unit + 1 == end, true, unit == start],
                    );
                }
            }
            start = end;
        }
        if !course.is_empty() {
            Self::finish_course(g, &course, gap.is_empty());
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::live3d::{slaughterhouse, well};

    #[test]
    fn curved_stone_faces_meet_smoothly_and_stay_outward_facing() {
        for geo in [well::model().geo, slaughterhouse::model().geo] {
            assert!(!geo.light_courses.is_empty());
            for course in &geo.light_courses {
                for (j, &i) in course.faces.iter().enumerate() {
                    let face = &geo.vertices[i..i + 4];
                    if j > 0 && geo.vertices[course.faces[j - 1]].color[3] == face[0].color[3] {
                        let prev = course.faces[j - 1];
                        let previous = &geo.vertices[prev..prev + 4];
                        let mut shared = 0;
                        for v in face {
                            if let Some(other) = previous.iter().find(|u| u.position == v.position)
                            {
                                assert!(
                                    v.normal.abs_diff_eq(other.normal, 1e-5),
                                    "crease at {:?}",
                                    v.position
                                );
                                shared += 1;
                            }
                        }
                        assert_eq!(shared, 2);
                    }
                    for j in [1, 2] {
                        let a = face[j].position - face[0].position;
                        let b = face[j + 1].position - face[0].position;
                        assert!(
                            a.cross(b).dot(face[0].normal.truncate()) > 0.,
                            "fold at {:?}",
                            face[0].position
                        );
                    }
                }
            }
        }
    }
}
