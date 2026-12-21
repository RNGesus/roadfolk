//! Fitted stone, as the headquarters lays it: every block is a whole stone that runs back into
//! the wall, and only its exposed face gets a chamfer and a narrow bed of pointing. Blocks meet
//! in tight joints on one plane. Loose blocks standing proud by different amounts over dark
//! gaps read as plates stuck on a wall.
use super::kit::{self, Frame, Hole, WALL};
use super::{Geo, Mat, Rng};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

/// How a stone is dressed. Each block leaves half the joint (`joint`) at its edge.
pub(super) struct Cut {
    pub joint: f32,
    pub chamfer: f32,
    /// The pointing's shade of the stone, or of one stone throughout.
    pub pointing: f32,
    pub bed: Option<Mat>,
    /// How far wear takes the edges back, unevenly from corner to corner. The castle's are true.
    pub rough: f32,
}

/// The houses' stone. The edges are broader than the castle's, whose stones are drawn 1.8× as big.
const HOUSE: Cut = Cut {
    joint: 0.02,
    chamfer: 0.06,
    pointing: 0.72,
    bed: None,
    rough: 0.042,
};
/// How deep the pointing lies behind the faces of a wall's or a shaft's stones: behind their
/// worn edges altogether. Any nearer and its corner shows through the corner of a block as a
/// dark seam, and its face covers part of the edges.
const RECESS: f32 = 0.115;
/// How far the face of a wall's stones stands out of its plan, and an arch's.
const PROUD: f32 = 0.09;
const ARCH_PROUD: f32 = 0.18;
/// The length of a header, the end of a corner stone that shows on the next wall. Two make a
/// stretcher.
const RETURN: f32 = 0.8;
/// The shortest stone worth cutting. A run leaves none shorter beside a corner or an opening.
const LEAST: f32 = 0.45;

impl Cut {
    /// How far the edges at one corner of a block are worn back along three axes. A few corners
    /// are knocked off.
    fn wear(&self, rng: &mut Rng) -> Vec3 {
        let deep = self.rough * if rng.f() < 0.08 { 1.9 } else { 1.0 };
        vec3(rng.f(), rng.f(), rng.f()) * deep
    }
}

/// A whole block of stone from `o` along three perpendicular edges, hewn by hand unless it is
/// the castle's: its edges are worn back unevenly. Its faces stay flat and in their planes: one
/// set back even a little is shaded by its neighbours, and reads as a loose plate again.
fn hewn(g: &mut Geo, rng: &mut Rng, mat: Mat, shade: f32, o: Vec3, edges: [Vec3; 3]) {
    let first = g.vertices.len();
    let [a, b, c] = edges;
    kit::cuboid(g, mat, shade, o, a, b, c, HOUSE.chamfer);
    if mat == Mat::Ashlar {
        return;
    }
    let centre = o + (a + b + c) * 0.5;
    let axes = edges.map(|e| (e.normalize(), e.length() * 0.5));
    let wear: [Vec3; 8] = std::array::from_fn(|_| HOUSE.wear(rng));
    // The face each corner lies on.
    let mut faces = Vec::new();
    for v in &mut g.vertices[first..] {
        let from = v.position - centre;
        let corner = axes
            .iter()
            .rev()
            .fold(0, |k, (e, _)| k * 2 + usize::from(from.dot(*e) > 0.0));
        for ((e, half), back) in axes.into_iter().zip(wear[corner].to_array()) {
            let at = from.dot(e);
            // A corner of the face across this axis stays in it.
            if at.abs() < half - 1e-3 {
                v.position -= e * at.signum() * back.min(half * 0.4);
            } else {
                faces.push(e * at.signum());
            }
        }
    }
    // The worn edges lean: light each as it lies, but round the upright ones off from face to
    // face. Lit by itself, the corner of a slab stays bright where both of its faces lie in the
    // shade of a ledge, and the strip parts them. `Geo::face` gives every one its own corners,
    // four to a side or an edge and three to a corner of the box.
    let mut at = first;
    while at < g.vertices.len() {
        let n = g.vertices[at].normal;
        let len = g.vertices[at..]
            .iter()
            .take(4)
            .take_while(|v| v.normal == n)
            .count();
        let p = |k: usize| g.vertices[at + k].position;
        let across = if len == 4 { p(3) - p(1) } else { p(2) - p(1) };
        let lean = (p(2) - p(0)).cross(across).normalize_or_zero();
        let lean = if lean.dot(n.truncate()) < 0.0 {
            -lean
        } else {
            lean
        };
        let upright = len == 3 || lean.z.abs() < 0.35;
        for (k, v) in g.vertices[at..at + len].iter_mut().enumerate() {
            let n = if upright { faces[at - first + k] } else { lean };
            v.normal = n.extend(v.normal.w);
        }
        at += len;
    }
}

pub(super) fn quad(g: &mut Geo, mat: Mat, shade: f32, p: [Vec3; 4]) {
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

/// A stone with a quadrilateral face, `depth` deep. Each corner has its own direction into the
/// wall so the ends of the stones in a drum are radial. A false edge is an internal facet
/// of the same block, with neither a joint nor an end face.
#[allow(clippy::too_many_arguments)]
pub(super) fn stone(
    g: &mut Geo,
    cut: &Cut,
    mat: Mat,
    shade: f32,
    face: [Vec3; 4],
    inward: [Vec3; 4],
    depth: f32,
    edge: [bool; 4],
) {
    let &Cut { joint, chamfer, .. } = cut;
    let mut worn = kit::own_stream(face[0] + face[2]);
    // Two facets of a block share the corners between them, so those stay true.
    let wear: [Vec2; 4] = std::array::from_fn(|i| {
        let own = edge[i] && edge[(i + 3) % 4];
        if own {
            cut.wear(&mut worn).truncate()
        } else {
            Vec2::ZERO
        }
    });
    // From a corner towards the next, never so far on a small stone that its edges cross.
    let along = |i: usize, to: usize, by: f32| {
        let side = face[to] - face[i];
        side.normalize() * by.min(side.length() * 0.45)
    };
    let ring = |depth: f32, inset: f32, wear: [Vec2; 4]| -> [Vec3; 4] {
        std::array::from_fn(|i| {
            let prev = (i + 3) % 4;
            let next = (i + 1) % 4;
            let mut p = face[i] + inward[i] * depth;
            if edge[prev] {
                p += along(i, next, inset + wear[i].x);
            }
            if edge[i] {
                p += along(i, prev, inset + wear[i].y);
            }
            p
        })
    };
    let even = [Vec2::ZERO; 4];
    let back = ring(depth, 0.0, even);
    let bed = ring(chamfer, 0.0, even);
    let rim = ring(chamfer, joint, even);
    let front = ring(0.0, joint + chamfer, wear);
    quad(g, mat, shade, front);
    quad(g, mat, shade, [back[3], back[2], back[1], back[0]]);
    for (i, &end) in edge.iter().enumerate() {
        if end {
            let j = (i + 1) % 4;
            quad(g, mat, shade, [back[i], back[j], bed[j], bed[i]]);
            let pointing = cut.bed.unwrap_or(mat);
            quad(g, pointing, cut.pointing, [bed[i], bed[j], rim[j], rim[i]]);
            quad(g, mat, shade, [rim[i], rim[j], front[j], front[i]]);
        }
    }
}

/// One stretch of wall: where it stands, its length and its openings.
pub type Wall<'a> = (&'a Frame, f32, Vec<Hole>);

/// The beds between the courses of stone in the band `z`.
fn beds(z: (f32, f32)) -> Vec<f32> {
    let rows = ((z.1 - z.0) / kit::COURSE).round().max(1.0) as usize;
    (0..=rows)
        .map(|k| z.0 + (z.1 - z.0) * k as f32 / rows as f32)
        .collect()
}

/// The openings of a wall that cut into the course `z`.
fn cutting(holes: &[Hole], z: (f32, f32)) -> Vec<Hole> {
    let mut cut: Vec<Hole> = holes
        .iter()
        .filter(|h| h.z.0 < z.1 - 0.03 && h.z.1 > z.0 + 0.03)
        .copied()
        .collect();
    cut.sort_by(|a, b| a.u.0.total_cmp(&b.u.0));
    cut
}

/// Whether wall `a` ends where wall `b` starts, at an outside corner.
fn meet(a: &Wall, b: &Wall) -> bool {
    a.0.at(a.1, 0.0, 0.0).distance(b.0.o) < 0.01 && a.0.u.dot(b.0.n) > 0.99
}

/// How far from its start (or its end) a wall is free of openings in the course `z`.
fn clear((_, len, holes): &Wall, at_end: bool, z: (f32, f32)) -> f32 {
    cutting(holes, z).iter().fold(*len, |d, h| {
        d.min(if at_end { len - h.u.1 } else { h.u.0 }).max(0.0)
    })
}

/// How much of a wall the neighbour's header takes up at its start (or its end): a
/// [`RETURN`], the whole pier where an opening leaves less than a stone beside it, or half of a
/// short wall.
fn header(wall: &Wall, at_end: bool, z: (f32, f32)) -> f32 {
    let room = clear(wall, at_end, z);
    if room == wall.1 && room < 2.0 * RETURN + LEAST {
        // Too short for a stone between the headers of both its ends: they share it.
        room * 0.5
    } else if room < RETURN + LEAST {
        room
    } else {
        RETURN
    }
}

/// Coursed stone in the band `z` of `walls`, laid as one job. Where one wall ends at the start
/// of another, whole blocks turn the corner, the two walls taking turns to own it. The courses
/// between them bond and stop at the openings.
pub fn masonry(g: &mut Geo, rng: &mut Rng, walls: &[Wall], z: (f32, f32), mat: Mat) {
    let beds = beds(z);
    for wall in walls {
        let (f, len, holes) = wall;
        for h in holes {
            g.mark(f, h.u, h.z, true, "opening");
        }
        // Pointing just behind the faces, on the core of the wall. It is laid course by course:
        // the walk lights corners, and those of a whole wall lie in the dark under its eaves.
        let face = PROUD - RECESS;
        let before = walls.iter().find(|w| meet(w, wall));
        let after = walls.iter().find(|w| meet(wall, w));
        let short = |next: Option<&Wall>| if next.is_some() { RECESS - PROUD } else { 0.0 };
        let (first, last) = (short(before), len - short(after));
        g.one_part(|g| {
            for zz in beds.windows(2) {
                for (u, zz) in kit::solid(*len, zz[0], zz[1], holes) {
                    let u = (u.0.max(first), u.1.min(last));
                    if u.0 >= u.1 {
                        continue;
                    }
                    f.boxed(g, mat, HOUSE.pointing, u, zz, (-WALL, face), 0.0);
                }
            }
        });
        for (row, zz) in beds.windows(2).enumerate() {
            let zz = (zz[0], zz[1]);
            // Walls run along x or y, so of two that meet one owns the corner.
            let owner = (row % 2 == 0) == (f.u.x.abs() > 0.5);
            // Lay `u` as whole stones, bonded over `full`, its end stones as deep as given.
            let mut run = |u: (f32, f32), full: (f32, f32), z: (f32, f32), ends: (f32, f32)| {
                if u.1 - u.0 < 0.05 {
                    return;
                }
                let count = ((full.1 - full.0) / (2.0 * RETURN)).round().max(1.0);
                let pitch = (full.1 - full.0) / count;
                let shift = if owner { 0.0 } else { 0.5 };
                let mut cuts = vec![u.0];
                for k in 0..=count as usize {
                    // Cut by hand: the joints wander a little off the bond.
                    let at = full.0 + (k as f32 + shift) * pitch + rng.range(-0.08, 0.08);
                    if at > cuts[cuts.len() - 1] + LEAST && at < u.1 - LEAST {
                        cuts.push(at);
                    }
                }
                cuts.push(u.1);
                let last = cuts.len() - 2;
                for (k, w) in cuts.windows(2).enumerate() {
                    let left = if k == 0 { ends.0 } else { WALL };
                    let right = if k == last { ends.1 } else { WALL };
                    // A header stops at an opening close to the corner on the other wall.
                    let deep = if left.min(right) < WALL {
                        left.min(right)
                    } else {
                        left.max(right)
                    };
                    let j = HOUSE.joint;
                    // The joint of a thin strip over an opening leaves most of it.
                    let bed = j.min((z.1 - z.0) * 0.15);
                    // A slab that turns the corner is whole: no joint there.
                    let left = if w[0] < 0.0 { w[0] } else { w[0] + j };
                    let right = if w[1] > *len { w[1] } else { w[1] - j };
                    let (us, zs) = ((left, right), (z.0 + bed, z.1 - bed));
                    let shade = kit::jitter(rng, 0.07);
                    let deep = deep - j;
                    let edges = [
                        f.u * (us.1 - us.0),
                        Vec3::Z * (zs.1 - zs.0),
                        f.n * (deep + PROUD),
                    ];
                    hewn(g, rng, mat, shade, f.at(us.0, zs.0, -deep), edges);
                    g.mark(f, us, zs, false, "course");
                }
            };
            // The corner a neighbour shares: where this wall's stones start in this course, how
            // deep the first one reaches (the header it shows on the neighbour), and where the
            // bond is measured from.
            let corner = |next: Option<&Wall>, at_end: bool| match next {
                None => (0.0, WALL, 0.0),
                Some(w) if owner => (-PROUD, header(w, !at_end, zz), -PROUD),
                Some(_) => (header(wall, at_end, zz), WALL, -PROUD),
            };
            let (mut from, mut deep, mut bond) = corner(before, false);
            let (end, end_deep, end_bond) = corner(after, true);
            for h in cutting(holes, zz) {
                run((from, h.u.0), (bond, h.u.0), zz, (deep, WALL));
                (from, deep, bond) = (h.u.1, WALL, h.u.1);
                // What the opening leaves of its own courses, under its sill and over its head.
                for part in [(zz.0, h.z.0), (h.z.1, zz.1)] {
                    if part.1 - part.0 > 0.03 {
                        run(h.u, h.u, part, (WALL, WALL));
                    }
                }
            }
            run(
                (from, len - end),
                (bond, len - end_bond),
                zz,
                (deep, end_deep),
            );
        }
    }
}

/// Dressed corner stones on plastered `walls` over the band `z`: one whole stone to a course,
/// its long side on one wall and its end on the other, turned about from course to course.
pub fn quoins(g: &mut Geo, rng: &mut Rng, walls: &[Wall], z: (f32, f32), mat: Mat) {
    let courses = ((z.1 - z.0) / (kit::COURSE * 1.15)).round().max(1.0) as usize;
    let ch = (z.1 - z.0) / courses as f32;
    let proud = PROUD + 0.05;
    for a in walls {
        let Some(b) = walls.iter().find(|b| meet(a, b)) else {
            continue;
        };
        let at = b.0.o;
        let block = |(la, lb): (f32, f32), z: (f32, f32), out: f32| {
            let o = at - b.0.n * la - a.0.n * lb + Vec3::Z * z.0;
            let (along, across) = (b.0.n * (la + out), a.0.n * (lb + out));
            (o, [along, across, Vec3::Z * (z.1 - z.0)])
        };
        // The bed they lie on shows between them.
        let bed = |w, end| (RETURN - 0.1f32).min(clear(w, end, z) - 0.04);
        let (o, [x, y, up]) = block((bed(a, true), bed(b, false)), z, 0.02);
        kit::cuboid(g, mat, HOUSE.pointing, o, x, y, up, 0.0);
        for c in 0..courses {
            let zz = (z.0 + c as f32 * ch, z.0 + (c + 1) as f32 * ch);
            let zs = (zz.0 + HOUSE.joint, zz.1 - HOUSE.joint);
            let reach = |w, end, long: bool| {
                let l = if long { 2.0 * RETURN } else { RETURN };
                l.min(clear(w, end, zz) - 0.04)
            };
            let (la, lb) = (reach(a, true, c % 2 == 1), reach(b, false, c % 2 == 0));
            if la.min(lb) < 0.2 {
                continue;
            }
            let (o, edges) = block((la, lb), zs, proud);
            let shade = kit::jitter(rng, 0.07);
            hewn(g, rng, mat, shade, o, edges);
            g.mark(a.0, (a.1 - la, a.1 + proud), zs, false, "quoin");
            g.mark(b.0, (-proud, lb), zs, false, "quoin");
        }
    }
}

/// The dressed surround of a round-headed opening `w` wide and `h` to its crown at `u0`, `z0`:
/// jambs `ring` broad and tapered arch stones of `mat`, meeting on radial cuts all the way
/// through the reveal. Over the shoulders the wall's own courses, laid by [`masonry`] from the
/// ground up to `stone_top`, are cut to the arch, and plaster fills the rest (`None`: the arch
/// stands free).
#[allow(clippy::too_many_arguments)]
pub fn arch(
    g: &mut Geo,
    rng: &mut Rng,
    f: &Frame,
    (u0, z0, w, h): (f32, f32, f32, f32),
    ring: f32,
    mat: Mat,
    depth: f32,
    stone_top: Option<f32>,
) {
    let r = w * 0.5;
    let outer = r + ring;
    let (mid, spring, top) = (u0 + r, z0 + h - r, z0 + h + ring);
    let timber = matches!(mat, Mat::Oak);
    let at = |u: f32, z: f32, d: f32| f.at(mid + u, z, d);
    let cut = Cut {
        rough: if timber { 0.0 } else { HOUSE.rough },
        ..HOUSE
    };
    let mut lay = |g: &mut Geo, mat, tone, face: [Vec3; 4]| {
        g.next_part();
        let shade = kit::jitter(rng, tone);
        stone(g, &cut, mat, shade, face, [-f.n; 4], depth, [true; 4]);
    };
    let jambs = if timber {
        1
    } else {
        beds((z0, spring)).len() - 1
    };
    for (a, b) in [(-outer, -r), (r, outer)] {
        for k in 0..jambs {
            let level = |k: usize| z0 + (spring - z0) * k as f32 / jambs as f32;
            let (lo, hi) = (level(k), level(k + 1));
            let mut face = [(a, lo), (b, lo), (b, hi), (a, hi)];
            if timber {
                // The grain runs along the first side.
                face.rotate_left(1);
            }
            lay(g, mat, 0.07, face.map(|(u, z)| at(u, z, ARCH_PROUD)));
        }
    }
    // An odd number, so one is the keystone.
    let pieces = ((PI * (r + ring * 0.5) / 1.6).floor() as usize * 2 + 1).max(5);
    let arc = |i: usize, radius: f32| {
        let a = Vec2::from_angle(i as f32 * PI / pieces as f32) * radius;
        at(a.x, spring + a.y, ARCH_PROUD)
    };
    for i in 0..pieces {
        let face = [arc(i, r), arc(i, outer), arc(i + 1, outer), arc(i + 1, r)];
        lay(g, mat, 0.07, face);
    }
    let Some(stone_top) = stone_top else {
        return;
    };
    // The cut ends of the courses tuck in behind the arch stones.
    let behind = r + ring * 0.5;
    let edge = |z: f32| (behind * behind - (z - spring).powi(2)).max(0.0).sqrt();
    let shoulders = |lo: f32, hi: f32, d: f32| {
        [
            [(-outer, lo), (-edge(lo), lo), (-edge(hi), hi), (-outer, hi)],
            [(edge(lo), lo), (outer, lo), (outer, hi), (edge(hi), hi)],
        ]
        .map(|face| face.map(|(u, z)| at(u, z, d)))
    };
    let coursed = stone_top.min(top);
    let mut levels = vec![spring];
    if coursed > spring + 0.15 {
        let beds = beds((0.0, stone_top));
        levels.extend(
            beds.iter()
                .filter(|&&z| z > spring + 0.3 && z < coursed - 0.3),
        );
        levels.push(coursed);
        for z in levels.windows(2) {
            for face in shoulders(z[0], z[1], PROUD) {
                lay(g, Mat::Limestone, 0.05, face);
            }
        }
    }
    let plaster = levels[levels.len() - 1];
    if plaster < top - 0.1 {
        // It carries on the plaster beside it: the same part, so that the map draws no ink
        // between them, in the same tone.
        g.next_part();
        let first = g.vertices.len();
        let corner = at(-outer, top, 0.0);
        let away = |v: &Vertex| v.position.distance_squared(corner);
        let beside = g
            .vertices
            .iter()
            .filter(|v| {
                v.normal.w == Mat::Plaster.grain() as u8 as f32
                    && v.normal.truncate().dot(f.n) > 0.99
                    && (v.position - f.o).dot(f.n).abs() < 1e-3
            })
            .min_by(|a, b| away(a).total_cmp(&away(b)));
        let colour = beside.map(|v| v.color);
        let steps = 5;
        let level = |k: usize| plaster + (top - plaster) * k as f32 / steps as f32;
        for k in 0..steps {
            for face in shoulders(level(k), level(k + 1), 0.0) {
                quad(g, Mat::Plaster, 1.0, face);
            }
        }
        if let Some(colour) = colour {
            for v in &mut g.vertices[first..] {
                v.color = colour;
            }
        }
    }
}

/// One course of whole blocks round the rectangle `lo..hi`, `deep` thick: each side's row runs
/// over one corner, over the other when `turned`, so courses laid in turn bond.
#[allow(clippy::too_many_arguments)]
pub fn course(
    g: &mut Geo,
    rng: &mut Rng,
    mat: Mat,
    tone: f32,
    (lo, hi): (Vec2, Vec2),
    z: (f32, f32),
    deep: f32,
    turned: bool,
) {
    let (mid, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
    let j = HOUSE.joint;
    for n in [Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y] {
        let u = Vec3::Z.cross(n);
        let (out, along) = (n.truncate().dot(half).abs(), u.truncate().dot(half).abs());
        let row = along * 2.0 - deep;
        let start = if turned { deep } else { 0.0 } - along;
        let count = (row / 1.75).round().max(1.0) as usize;
        let l = row / count as f32;
        for k in 0..count {
            // The slab that turns the corner is whole: no joint there.
            let from = if k == 0 && !turned { 0.0 } else { j };
            let to = if k + 1 == count && turned { 0.0 } else { j };
            let at = u * (start + k as f32 * l + from) + n * (out - deep + j);
            let edges = [
                u * (l - from - to),
                n * (deep - j),
                Vec3::Z * (z.1 - z.0 - 2.0 * j),
            ];
            let shade = tone * kit::jitter(rng, 0.07);
            hewn(g, rng, mat, shade, mid.extend(z.0 + j) + at, edges);
        }
    }
}

/// The pointing behind one [`course`], filling the rectangle it encloses. Laid course by course:
/// as in [`masonry`], so that its corners are lit.
pub fn core(g: &mut Geo, mat: Mat, (lo, hi): (Vec2, Vec2), z: (f32, f32)) {
    let (lo, hi) = (lo + RECESS, hi - RECESS);
    kit::block(g, mat, HOUSE.pointing, lo.extend(z.0), hi.extend(z.1), 0.0);
}

/// A coping of `count` whole slabs round an upright axis at `at`, from the inner to the outer
/// radius `r`: each tapers towards the axis, with its joints open across the top as well.
pub fn coping(
    g: &mut Geo,
    rng: &mut Rng,
    (mat, tone): (Mat, f32),
    at: Vec3,
    r: (f32, f32),
    z: (f32, f32),
    count: usize,
) {
    let half = PI * r.1 / count as f32 - HOUSE.joint;
    for k in 0..count {
        let first = g.vertices.len();
        let shade = tone * kit::jitter(rng, 0.07);
        let edges = [
            Vec3::X * 2.0 * half,
            Vec3::Y * (r.1 - r.0),
            Vec3::Z * (z.1 - z.0),
        ];
        hewn(g, rng, mat, shade, vec3(-half, r.0, z.0), edges);
        // Bend the block round the axis: what lay along x turns with the angle.
        let turn = TAU * k as f32 / count as f32;
        for v in &mut g.vertices[first..] {
            let bend = Quat::from_rotation_z(turn - v.position.x / r.1);
            v.position = at + bend * vec3(0.0, v.position.y, v.position.z);
            v.normal = (bend * v.normal.truncate()).extend(v.normal.w);
        }
    }
}

/// Rings of whole stones round an upright axis at `at`, `depth` deep: ring `k` holds `counts[k]`
/// stones between the beds `k` and `k + 1`, each a radius and a height. Every stone tapers
/// towards the axis at the height `aim`, or towards the axis at its own height below that, so a
/// drum and the dome it carries are fitted alike. `gap` is half the width of an opening towards
/// +x at a height (0: none), to which the stones beside it are cut.
#[allow(clippy::too_many_arguments)]
pub fn rings(
    g: &mut Geo,
    rng: &mut Rng,
    (mat, tone): (Mat, f32),
    at: Vec3,
    beds: &[(f32, f32)],
    counts: &[usize],
    depth: f32,
    aim: f32,
    gap: impl Fn(f32) -> f32,
) {
    for (row, (bed, &count)) in beds.windows(2).zip(counts).enumerate() {
        let open = |(r, z): (f32, f32)| (gap(z) / r).min(1.0).asin();
        let (lo, hi) = (open(bed[0]), open(bed[1]));
        let pitch = TAU / count as f32;
        let shift = (row % 2) as f32 * 0.5;
        // The angles of the joints, at the foot and the top of the ring. Only the cuts beside
        // the opening lean.
        let wide = lo.max(hi);
        let mut cuts: Vec<(f32, f32)> = (0..=count)
            .map(|k| (k as f32 + shift) * pitch)
            .filter(|&a| wide == 0.0 || (a > wide + pitch * 0.4 && a < TAU - wide - pitch * 0.4))
            .map(|a| (a, a))
            .collect();
        if wide > 0.0 {
            cuts.insert(0, (lo, hi));
            cuts.push((TAU - lo, TAU - hi));
        }
        for cut in cuts.windows(2) {
            let (a, b) = (cut[0], cut[1]);
            let facets = ((b.0 - a.0).max(b.1 - a.1) / (pitch * 0.5))
                .round()
                .max(1.0) as usize;
            let shade = tone * kit::jitter(rng, 0.08);
            g.next_part();
            for k in 0..facets {
                let point = |k: usize, (r, z): (f32, f32), a: f32, b: f32| {
                    let angle = a + (b - a) * k as f32 / facets as f32;
                    at + kit::round(angle) * r + Vec3::Z * z
                };
                let face = [
                    point(k, bed[0], a.0, b.0),
                    point(k + 1, bed[0], a.0, b.0),
                    point(k + 1, bed[1], a.1, b.1),
                    point(k, bed[1], a.1, b.1),
                ];
                let inward = face.map(|p| {
                    let axis = vec3(at.x, at.y, p.z.min(at.z + aim));
                    (axis - p).normalize()
                });
                let edge = [true, k + 1 == facets, true, k == 0];
                let first = g.vertices.len();
                stone(g, &HOUSE, mat, shade, face, inward, depth, edge);
                // Light the facets of a stone as one round face. Flat, they meet in a crease.
                let middle = (face[0] + face[1] + face[2] + face[3]) * 0.25 - at;
                for (i, v) in g.vertices[first..].iter_mut().enumerate() {
                    let out = (v.position - at).truncate();
                    let n = if i < 4 {
                        // The face comes first. Cut to an opening it is not quite flat, so take
                        // the slope of the ring.
                        let slope = vec2(bed[1].1 - bed[0].1, bed[0].0 - bed[1].0);
                        (out.normalize() * slope.x).extend(slope.y).normalize()
                    } else {
                        let turn = middle.truncate().angle_between(out);
                        Quat::from_rotation_z(turn) * v.normal.truncate()
                    };
                    v.normal = n.extend(v.normal.w);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two walls of a house with a door close to the corner they share.
    fn corner() -> [Frame; 2] {
        let front = Frame::new(Vec3::ZERO, Vec3::Y, Vec3::X);
        let side = Frame::new(front.at(6.0, 0.0, 0.0), -Vec3::X, Vec3::Y);
        [front, side]
    }

    /// In every course the stones and the neighbour's header cover the wall from end to end,
    /// leaving only the opening, with no sliver among them.
    #[test]
    fn whole_stones_fill_each_course_up_to_the_corner_and_the_opening() {
        let [front, side] = corner();
        let door = Hole {
            u: (2.0, 5.3),
            z: (0.0, 2.7),
        };
        let walls = [(&front, 6.0, vec![door]), (&side, 7.0, vec![])];
        let mut g = Geo::default();
        masonry(&mut g, &mut Rng::new(3), &walls, (0.0, 4.5), Mat::Limestone);
        for row in 0..5 {
            let z = (row as f32 + 0.5) * 0.9;
            let laid = |f: &Frame| {
                let mut us: Vec<(f32, f32)> = g
                    .walls
                    .iter()
                    .filter(|m| !m.hole && m.o == f.o && m.zs.0 < z && m.zs.1 > z)
                    .map(|m| m.us)
                    .collect();
                us.sort_by(|a, b| a.0.total_cmp(&b.0));
                us
            };
            let (a, b) = (laid(&front), laid(&side));
            // Exactly one of the two walls carries its stone out round the corner.
            let front_owns = a[a.len() - 1].1 > 6.0;
            assert_ne!(front_owns, b[0].0 < 0.0, "course {row}");
            let mut u = 0.0;
            for s in &a {
                assert!(
                    s.1 - s.0 > LEAST - 3.0 * HOUSE.joint,
                    "sliver {s:?} in course {row}"
                );
                if (u - door.u.0).abs() < 0.01 && row < 3 {
                    u = door.u.1;
                }
                assert!(
                    (s.0 - HOUSE.joint - u).abs() < 0.001,
                    "gap at {u} in course {row}"
                );
                u = s.1 + HOUSE.joint;
            }
            // The slab that turns the corner runs on without a joint.
            let u = if front_owns { u - HOUSE.joint } else { u };
            let rest = if front_owns {
                6.0 + PROUD
            } else {
                6.0 - header(&walls[0], true, (z, z + 0.1))
            };
            let rest = if !front_owns && row < 3 {
                door.u.0
            } else {
                rest
            };
            assert!(
                (u - rest).abs() < 0.001,
                "course {row} stops at {u}, not {rest}"
            );
        }
    }

    /// Vertices of stones of the wall `f` in front of its pointing.
    fn laid<'a>(g: &'a Geo, f: &'a Frame) -> impl Iterator<Item = Vec3> + 'a {
        let own = move |v: &&Vertex| (v.position - f.o).dot(f.n) > PROUD - 0.01;
        let along = move |v: &Vertex| v.position - f.o;
        g.vertices
            .iter()
            .filter(own)
            .map(along)
            .map(|p| vec3(p.dot(f.u), p.dot(f.n), p.z))
    }

    /// An opening closer to the corner than the wall is thick: the slab of the other wall that
    /// turns the corner stops at it, though only its own wall lists it.
    #[test]
    fn a_header_stays_out_of_an_opening_by_the_corner() {
        let [front, side] = corner();
        let door = Hole {
            u: (0.3, 2.0),
            z: (0.0, 1.8),
        };
        let walls = [(&front, 6.0, vec![]), (&side, 7.0, vec![door])];
        let mut g = Geo::default();
        masonry(&mut g, &mut Rng::new(3), &walls, (0.0, 4.5), Mat::Limestone);
        for p in laid(&g, &side) {
            let inside = p.x > door.u.0 + 0.001 && p.x < door.u.1 - 0.001 && p.z < door.z.1 - 0.001;
            assert!(!inside, "a stone in the door at {p}");
        }
    }

    /// The headers at the two ends of a short wall share it.
    #[test]
    fn the_headers_of_a_short_wall_do_not_overlap() {
        for len in [1.0, 1.4, 1.8] {
            let front = Frame::new(Vec3::ZERO, Vec3::Y, Vec3::X);
            let side = Frame::new(front.at(5.0, 0.0, 0.0), -Vec3::X, Vec3::Y);
            let back = Frame::new(side.at(len, 0.0, 0.0), -Vec3::Y, -Vec3::X);
            let walls = [
                (&front, 5.0, vec![]),
                (&side, len, vec![]),
                (&back, 5.0, vec![]),
            ];
            let mut g = Geo::default();
            masonry(&mut g, &mut Rng::new(3), &walls, (0.0, 1.8), Mat::Limestone);
            // Each stone covers a stretch of the short wall. In each course they add up to it.
            let mut parts = std::collections::BTreeMap::new();
            for v in &g.vertices {
                let p = v.position - side.o;
                if p.dot(side.n) > PROUD - 0.001 {
                    let e = parts.entry((v.color[3], (p.z / 0.9) as i32));
                    let (lo, hi) = e.or_insert((f32::MAX, f32::MIN));
                    (*lo, *hi) = (lo.min(p.dot(side.u)), hi.max(p.dot(side.u)));
                }
            }
            for row in 0..2 {
                let mut spans: Vec<_> = parts
                    .iter()
                    .filter(|((_, r), _)| *r == row)
                    .map(|(_, s)| *s)
                    .collect();
                spans.sort_by(|a, b| a.0.total_cmp(&b.0));
                assert!(!spans.is_empty());
                for w in spans.windows(2) {
                    assert!(
                        w[0].1 < w[1].0,
                        "stones overlap on a wall of {len}: {spans:?}"
                    );
                }
            }
        }
    }

    /// Whatever an opening leaves of a course over its head or under its sill is stone. Only
    /// the pointing shows where it is left out.
    #[test]
    fn a_thin_strip_over_an_opening_is_laid() {
        let [front, _] = corner();
        let window = Hole {
            u: (2.0, 4.0),
            z: (0.85, 1.73),
        };
        let mut g = Geo::default();
        let walls = [(&front, 6.0, vec![window])];
        masonry(&mut g, &mut Rng::new(3), &walls, (0.0, 2.7), Mat::Limestone);
        for (z0, z1) in [(1.73, 1.8), (0.0, 0.85)] {
            let over = |p: &Vec3| p.x > 2.0 && p.x < 4.0 && p.z > z0 && p.z < z1;
            assert!(
                laid(&g, &front).any(|p| over(&p)),
                "nothing laid in {z0}..{z1}"
            );
        }
    }

    /// However small it is cut, a stone keeps its face to the front.
    #[test]
    fn small_stones_do_not_turn_inside_out() {
        for k in 0..200 {
            let (w, h) = (0.12 + 0.004 * k as f32, 0.1 + 0.0013 * k as f32);
            let at = Vec3::splat(k as f32 * 0.37);
            let face = [Vec3::ZERO, Vec3::X * w, vec3(w, 0.0, h), Vec3::Z * h].map(|p| at + p);
            let mut g = Geo::default();
            let (mat, inward) = (Mat::Limestone, [Vec3::Y; 4]);
            stone(&mut g, &HOUSE, mat, 1.0, face, inward, 0.5, [true; 4]);
            let n = g.vertices[0].normal.truncate();
            assert!(n.dot(-Vec3::Y) > 0.99, "{w} by {h} faces {n}");
        }
    }

    /// Each corner of a shaft is one slab that reaches both faces, and the pointing keeps clear
    /// of its worn edge: showing there, it split the slab in two with a dark seam.
    #[test]
    fn one_whole_slab_turns_each_corner() {
        let half = 1.0;
        let plan = (Vec2::splat(-half), Vec2::splat(half));
        let worn = HOUSE.joint + HOUSE.chamfer + 1.9 * HOUSE.rough;
        for turned in [false, true] {
            let mut g = Geo::default();
            let (mut rng, mat) = (Rng::new(5), Mat::Limestone);
            course(&mut g, &mut rng, mat, 1.0, plan, (0.0, 0.8), 0.76, turned);
            for (sx, sy) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let near = |v: &&Vertex| {
                    let p = v.position * vec3(sx, sy, 1.0);
                    p.x.min(p.y) > half - worn - 1e-3
                };
                let slab: Vec<&Vertex> = g.vertices.iter().filter(near).collect();
                let part = slab[0].color[3];
                assert!(
                    slab.iter().all(|v| v.color[3] == part),
                    "a joint on the corner"
                );
                for axis in [Vec3::X * sx, Vec3::Y * sy] {
                    let out = slab
                        .iter()
                        .map(|v| v.position.dot(axis))
                        .fold(0.0, f32::max);
                    assert!((out - half).abs() < 1e-4, "the slab stops short: {out}");
                }
            }
        }
        let mut g = Geo::default();
        core(&mut g, Mat::Limestone, plan, (0.0, 0.8));
        // The most that wear at both of its edges can take off a corner.
        let cut = HOUSE.chamfer + 2.0 * 1.9 * HOUSE.rough;
        for v in &g.vertices {
            let from = half - v.position.truncate().abs();
            assert!(from.x + from.y > cut, "pointing shows at {}", v.position);
        }
    }

    /// Where two facets of a ring's stone meet, they are lit alike, so no crease shows.
    #[test]
    fn a_stone_in_a_ring_has_one_round_face() {
        let beds = [(2.0, 0.0), (2.0, 1.0), (1.6, 1.8)];
        let mut g = Geo::default();
        let (mut rng, mat) = (Rng::new(1), (Mat::Limestone, 1.0));
        let (at, counts) = (vec3(3.0, -2.0, 0.0), [9, 9]);
        rings(&mut g, &mut rng, mat, at, &beds, &counts, 0.5, 1.0, |_| 0.0);
        // Each of a stone's two facets has a front, a back and three quads to each outer edge.
        let quads = g.vertices.as_chunks::<4>().0;
        assert_eq!(quads.len(), 2 * 9 * 2 * 11);
        let fronts: Vec<_> = quads.iter().step_by(11).collect();
        for pair in fronts.as_chunks::<2>().0 {
            for (i, j) in [(1, 0), (2, 3)] {
                let (a, b) = (pair[0][i], pair[1][j]);
                assert!(a.position.distance(b.position) < 1e-4);
                let apart = a.normal.truncate().distance(b.normal.truncate());
                assert!(apart < 1e-3, "a crease at {}: {apart}", a.position);
            }
        }
    }

    /// The stones of a ring touch their neighbours all the way round, except at the opening.
    #[test]
    fn rings_close_and_leave_only_the_opening() {
        let beds = [(2.0, 0.0), (2.0, 1.0), (1.6, 1.8)];
        let width = |open: f32| {
            let mut g = Geo::default();
            let (mut rng, mat) = (Rng::new(1), (Mat::Limestone, 1.0));
            rings(
                &mut g,
                &mut rng,
                mat,
                Vec3::ZERO,
                &beds,
                &[9, 9],
                0.5,
                1.0,
                |_| open,
            );
            // The pointing at the foot of the first ring runs along the whole of its face.
            let foot = |p: Vec3| p.z == 0.0 && p.truncate().length() > 1.6;
            let mut around: Vec<f32> = g
                .vertices
                .iter()
                .filter(|v| foot(v.position))
                .map(|v| v.position.y.atan2(v.position.x).rem_euclid(TAU))
                .collect();
            around.sort_by(f32::total_cmp);
            let wrap = around[0] + TAU - around[around.len() - 1];
            around.windows(2).map(|w| w[1] - w[0]).fold(wrap, f32::max)
        };
        assert!(width(0.0) < TAU / 18.0 + 0.01);
        assert!((width(1.0) - 2.0 * 0.5f32.asin()).abs() < 0.01);
    }
}
