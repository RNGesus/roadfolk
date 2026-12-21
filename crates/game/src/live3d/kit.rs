//! The shared parts every live building is assembled from. Sizes are in model units
//! (1 unit = [`super::UNIT`] world pixels); the standard ones are the constants below, so doors,
//! courses and tiles keep the same size from building to building.
use super::{Geo, Mat, Rng};
use macroquad::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// A door's height to the crown of its arch (a carrier is about 7.5 units tall; the paintings
/// draw doors a little under a person's height and houses tall around them).
pub const DOOR_H: f32 = 5.2;
pub const DOOR_W: f32 = 2.6;
/// Height of one course of stone blocks: big, chunky blocks, about eight to a wall.
pub const COURSE: f32 = 0.9;
/// Height of the stone plinth under plastered walls.
pub const PLINTH: f32 = 2.7;
/// Eave height of a one-storey house.
pub const EAVE: f32 = 8.0;
/// Roof pitch.
pub const PITCH: f32 = 0.58;
/// How far eaves and gables reach past the walls.
pub const OVERHANG: f32 = 1.1;
/// Roof tiles: width across the roof, length down the slope (the part showing), thickness, and
/// how much each one arches across its width.
pub const TILE_W: f32 = 1.85;
pub const TILE_STEP: f32 = 1.55;
pub const TILE_T: f32 = 0.75;
pub const TILE_ARCH: f32 = 0.07;
/// Thickness of structural timber (posts, beams, frames).
pub const BEAM: f32 = 0.5;
/// Wall thickness.
pub const WALL: f32 = 0.5;
/// Spacing of the posts in half-timbering.
pub const PANEL: f32 = 2.6;
/// Edge bevel of stone blocks and timber: wide enough to catch the light as a highlight.
pub const BEVEL: f32 = 0.16;

// ------------------------------------------------------------------ primitives

/// A box from `o` along three perpendicular edges `a`, `b`, `c`, its edges chamfered by `bevel`.
#[allow(clippy::too_many_arguments)]
pub fn cuboid(g: &mut Geo, mat: Mat, shade: f32, o: Vec3, a: Vec3, b: Vec3, c: Vec3, bevel: f32) {
    cuboid_where(g, mat, shade, o, [a, b, c], [bevel; 8], |_| true);
}

fn cuboid_where(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    o: Vec3,
    [a, b, c]: [Vec3; 3],
    bevel: [f32; 8],
    keep: impl Fn(Vec3) -> bool,
) {
    g.next_part();
    let axes = [a, b, c];
    let len = axes.map(|v| v.length());
    if len.iter().any(|&l| l < 1e-4) {
        return;
    }
    let unit = [a / len[0], b / len[1], c / len[2]];
    let half = len.map(|l| l * 0.5);
    let centre = o + (a + b + c) * 0.5;
    let limit = half[0].min(half[1]).min(half[2]) * 0.45;
    let bevel = bevel.map(|b| b.clamp(0., limit));
    let long = (0..3).max_by(|&i, &j| len[i].total_cmp(&len[j])).unwrap();
    let uv_of = |n: Vec3, ps: &[Vec3]| -> Vec<Vec2> {
        let mut u = unit[long];
        if u.dot(n).abs() > 0.9 {
            u = unit[(long + 1) % 3];
        }
        let v = n.cross(u).normalize_or_zero();
        ps.iter().map(|p| vec2(p.dot(u), p.dot(v))).collect()
    };
    // The point of corner `s` (signs per axis) that lies on the face of axis `k`.
    let on = |k: usize, s: [f32; 3]| -> Vec3 {
        let [x, y, z] = s.map(|v| usize::from(v > 0.));
        let e = bevel[x + 2 * y + 4 * z];
        let mut p = centre;
        for i in 0..3 {
            let reach = if i == k { half[i] } else { half[i] - e };
            p += unit[i] * s[i] * reach;
        }
        p
    };
    let put = |g: &mut Geo, n: Vec3, ps: &[Vec3]| {
        if keep(n) {
            let uv = uv_of(n, ps);
            g.face(mat, shade, n, ps, &uv);
        }
    };
    for k in 0..3 {
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        for sk in [-1.0, 1.0] {
            let corner = |si: f32, sj: f32| {
                let mut s = [0.0; 3];
                s[k] = sk;
                s[i] = si;
                s[j] = sj;
                on(k, s)
            };
            put(
                g,
                unit[k] * sk,
                &[
                    corner(-1., -1.),
                    corner(1., -1.),
                    corner(1., 1.),
                    corner(-1., 1.),
                ],
            );
        }
    }
    if bevel.iter().all(|&b| b <= 1e-4) {
        return;
    }
    // Chamfers along the 12 edges, and a small triangle at each of the 8 corners.
    for k in 0..3 {
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        for si in [-1.0f32, 1.0] {
            for sj in [-1.0f32, 1.0] {
                let s = |sk: f32| {
                    let mut s = [0.0; 3];
                    s[i] = si;
                    s[j] = sj;
                    s[k] = sk;
                    s
                };
                let n = (unit[i] * si + unit[j] * sj).normalize();
                put(
                    g,
                    n,
                    &[on(i, s(-1.)), on(i, s(1.)), on(j, s(1.)), on(j, s(-1.))],
                );
            }
        }
    }
    for sx in [-1.0f32, 1.0] {
        for sy in [-1.0f32, 1.0] {
            for sz in [-1.0f32, 1.0] {
                let s = [sx, sy, sz];
                let n = (unit[0] * sx + unit[1] * sy + unit[2] * sz).normalize();
                put(g, n, &[on(0, s), on(1, s), on(2, s)]);
            }
        }
    }
}

/// An axis-aligned box between two corners.
pub fn block(g: &mut Geo, mat: Mat, shade: f32, lo: Vec3, hi: Vec3, bevel: f32) {
    let d = hi - lo;
    cuboid(
        g,
        mat,
        shade,
        lo,
        Vec3::X * d.x,
        Vec3::Y * d.y,
        Vec3::Z * d.z,
        bevel,
    );
}

/// A surface of revolution around `axis` (unit) through `base`: `profile` is (radius, height)
/// pairs from bottom to top, smooth-shaded. `ring` picks the swept angle, from `ref_dir`.
pub fn lathe(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    base: Vec3,
    axis: Vec3,
    profile: &[(f32, f32)],
    segments: usize,
) {
    lathe_arc(g, mat, shade, base, axis, profile, segments, 0.0, TAU);
}

#[allow(clippy::too_many_arguments)]
pub fn lathe_arc(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    base: Vec3,
    axis: Vec3,
    profile: &[(f32, f32)],
    segments: usize,
    from: f32,
    to: f32,
) {
    g.next_part();
    let axis = axis.normalize();
    let e1 = if axis.z.abs() > 0.9 {
        Vec3::X
    } else {
        Vec3::Z.cross(axis).normalize()
    };
    let e1 = (e1 - axis * e1.dot(axis)).normalize();
    let e2 = axis.cross(e1);
    let dir = |t: f32| e1 * t.cos() + e2 * t.sin();
    let m = profile.len();
    let normal_at = |i: usize, d: Vec3| {
        let (r0, h0) = profile[i.saturating_sub(1)];
        let (r1, h1) = profile[(i + 1).min(m - 1)];
        let (dr, dh) = (r1 - r0, h1 - h0);
        (d * dh - axis * dr).normalize_or_zero()
    };
    for s in 0..segments {
        let (t0, t1) = (
            from + (to - from) * s as f32 / segments as f32,
            from + (to - from) * (s + 1) as f32 / segments as f32,
        );
        let (d0, d1) = (dir(t0), dir(t1));
        for i in 0..m - 1 {
            let (ra, ha) = profile[i];
            let (rb, hb) = profile[i + 1];
            let p = [
                base + axis * ha + d0 * ra,
                base + axis * ha + d1 * ra,
                base + axis * hb + d1 * rb,
                base + axis * hb + d0 * rb,
            ];
            let n = [
                normal_at(i, d0),
                normal_at(i, d1),
                normal_at(i + 1, d1),
                normal_at(i + 1, d0),
            ];
            let uv = [
                vec2(t0 * ra.max(0.3), ha),
                vec2(t1 * ra.max(0.3), ha),
                vec2(t1 * rb.max(0.3), hb),
                vec2(t0 * rb.max(0.3), hb),
            ];
            g.smooth(mat, shade, &n, &p, &uv);
        }
    }
}

/// A flat board cut to `outline` (corners as (along `u`, along `v`) from `at`, counter-clockwise
/// seen from its front, every one in sight of `at`), `thick` towards `u` × `v`.
pub fn plate(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    at: Vec3,
    (u, v): (Vec3, Vec3),
    outline: &[(f32, f32)],
    thick: f32,
) {
    let n = u.cross(v);
    let uv = |p: Vec3| vec2((p - at).dot(v), (p - at).dot(u));
    let c = at + n * thick;
    g.one_part(|g| {
        for (i, &(a, b)) in outline.iter().enumerate() {
            let (a1, b1) = outline[(i + 1) % outline.len()];
            let (p, q) = (c + u * a + v * b, c + u * a1 + v * b1);
            g.face(mat, shade, n, &[c, p, q], &[uv(c), uv(p), uv(q)]);
            let side = [p - n * thick, q - n * thick, q, p];
            let away = (q - p).cross(n).normalize_or_zero();
            g.face(mat, shade, away, &side, &side.map(uv));
        }
    });
}

/// A flat disc facing `n`.
pub fn disc(g: &mut Geo, mat: Mat, shade: f32, centre: Vec3, n: Vec3, r: f32, segments: usize) {
    g.next_part();
    let n = n.normalize();
    let e1 = if n.z.abs() > 0.9 {
        Vec3::X
    } else {
        Vec3::Z.cross(n).normalize()
    };
    let e2 = n.cross(e1);
    for s in 0..segments {
        let (a, b) = (
            s as f32 / segments as f32 * TAU,
            (s + 1) as f32 / segments as f32 * TAU,
        );
        let p = [
            centre,
            centre + (e1 * a.cos() + e2 * a.sin()) * r,
            centre + (e1 * b.cos() + e2 * b.sin()) * r,
        ];
        // End grain is drawn round the log's own heart: its coordinates run from the centre (0)
        // to the rim (1). Other materials keep world-scaled grain.
        let uv: Vec<Vec2> = if mat == Mat::Endgrain {
            p.iter()
                .map(|q| vec2((*q - centre).dot(e1), (*q - centre).dot(e2)) / r)
                .collect()
        } else {
            p.iter().map(|q| vec2(q.dot(e1), q.dot(e2))).collect()
        };
        g.face(mat, shade, n, &p, &uv);
    }
}

/// A wallow of churned [`Mat::Soil`] lying flat at `centre` in a pen's [`Mat::Mud`], about `r`
/// across: a ragged outline, wettest and darkest in the middle, its rim fading out into the mud
/// round it (the outer ring takes the mud's own colour), so it has no hard edge. One part.
pub fn wallow(g: &mut Geo, rng: &mut Rng, centre: Vec3, r: f32) {
    let n = 18;
    let turn = rng.range(0.0, TAU);
    let stretch = rng.range(1.0, 1.35);
    // A ragged radius, each point eased towards its neighbours so the edge wanders, not spikes.
    let raw: Vec<f32> = (0..n).map(|_| rng.range(0.72, 1.18)).collect();
    let edge: Vec<Vec2> = (0..n)
        .map(|i| {
            let k = (raw[(i + n - 1) % n] + raw[i] * 2.0 + raw[(i + 1) % n]) * 0.25;
            let a = i as f32 / n as f32 * TAU;
            Vec2::from_angle(turn).rotate(vec2(a.cos() * stretch, a.sin())) * r * k
        })
        .collect();
    let ring =
        |f: f32| -> Vec<Vec3> { edge.iter().map(|&p| centre + (p * f).extend(0.0)).collect() };
    let bands = [
        (ring(0.0), 0.78),
        (ring(0.5), 0.84),
        (ring(1.0), 0.95),
        (ring(1.45), 1.0),
    ];
    let mud = Mat::Mud.rgb();
    g.one_part(|g| {
        for w in bands.windows(2) {
            let ((lo, a), (hi, b)) = (&w[0], &w[1]);
            for i in 0..n {
                let k = (i + 1) % n;
                let first = g.vertices.len();
                let ps = [lo[i], lo[k], hi[k], hi[i]];
                let uv = ps.map(|p| p.truncate());
                g.smooth(Mat::Soil, 1.0, &[Vec3::Z; 4], &ps, &uv);
                // Each corner in its band's shade; the outermost in the mud's colour.
                let last = std::ptr::eq(hi, &bands[3].0);
                for (j, v) in g.vertices[first..].iter_mut().enumerate() {
                    let shade = if j < 2 { *a } else { *b };
                    if j >= 2 && last {
                        v.color[..3].copy_from_slice(&mud);
                    } else {
                        for c in &mut v.color[..3] {
                            *c = (*c as f32 * shade).min(255.0) as u8;
                        }
                    }
                }
            }
        }
    });
}

/// Grass and the odd flower where a building meets the ground, as the paintings tuck green round
/// the foot of every wall, crate and rock: laid once a model is built, from its own geometry.
/// Free ground beside anything standing (stone, timber, plaster or tile reaching down to the
/// ground) gets a tuft now and then; ground already covered (floors, steps, paths, bushes), the
/// ground in front of a doorway (see [`Geo::walls`]) and the edge of the footprint (`half`) stay
/// clear. Returns where to plant (each spot with the way out from what it grows against), for
/// [`plant_greenery`].
pub fn foot_greenery(g: &Geo, seed: u64, half: f32, scale: f32) -> Vec<(Vec2, Vec2)> {
    const CELL: f32 = 0.4;
    let n = ((half + 1.0) * 2.0 / CELL).ceil() as usize;
    let cell_of = |p: Vec2| -> Option<(usize, usize)> {
        let q = (p + Vec2::splat(half + 1.0)) / CELL;
        (q.x >= 0.0 && q.y >= 0.0 && (q.x as usize) < n && (q.y as usize) < n)
            .then_some((q.x as usize, q.y as usize))
    };
    let centre_of =
        |i: usize, j: usize| vec2(i as f32 + 0.5, j as f32 + 0.5) * CELL - Vec2::splat(half + 1.0);
    // Covered: anything low over the ground. Standing: an upright face of a hard material that
    // comes down to the ground.
    let mut covered = vec![false; n * n];
    let mut blocked = vec![false; n * n];
    let mut standing = vec![false; n * n];
    // Standing ground cells of a wall or crag (taller than a barrel or a crate).
    let mut tall = vec![false; n * n];
    for t in g.indices.as_chunks::<3>().0 {
        let v = t.map(|k| &g.vertices[k as usize]);
        let p = v.map(|v| v.position);
        let lo = p[0].z.min(p[1].z).min(p[2].z);
        if lo > 1.0 {
            continue;
        }
        let grain = v[0].normal.w as i32;
        let hi = p[0].z.max(p[1].z).max(p[2].z);
        let upright =
            v[0].normal.z.abs() < 0.4 && (1..=4).contains(&grain) && lo < 0.35 && hi > 0.45;
        // Lying flat on the ground (a floor, a path, a pen's mud): grass keeps off it, but it
        // doesn't shut the ground beyond it in.
        let flat = p[0].z.max(p[1].z).max(p[2].z) < 0.3 && v[0].normal.z > 0.9;
        let reach = (p[1] - p[0])
            .length()
            .max((p[2] - p[0]).length())
            .max((p[2] - p[1]).length());
        let steps = ((reach / (CELL * 0.5)).ceil() as usize).clamp(1, 120);
        for a in 0..=steps {
            for b in 0..=steps - a {
                let (u, w) = (a as f32 / steps as f32, b as f32 / steps as f32);
                let q = p[0] + (p[1] - p[0]) * u + (p[2] - p[0]) * w;
                if q.z > 1.0 {
                    continue;
                }
                if let Some((i, j)) = cell_of(q.truncate()) {
                    covered[i * n + j] = true;
                    blocked[i * n + j] |= !flat;
                    if upright && q.z < 0.5 {
                        standing[i * n + j] = true;
                        tall[i * n + j] |= hi > 1.6;
                    }
                }
            }
        }
    }
    // The ground in front of each doorway, and a little inside it.
    let doors: Vec<(Vec2, Vec2, Vec2)> = g
        .walls
        .iter()
        .filter(|w| w.hole && w.zs.0 < 0.8 * scale)
        .map(|w| {
            let out = w.u.cross(Vec3::Z).truncate().normalize_or_zero();
            (
                w.o.truncate() + w.u.truncate() * w.us.0,
                w.o.truncate() + w.u.truncate() * w.us.1,
                out,
            )
        })
        .collect();
    let by_door = |p: Vec2| {
        doors.iter().any(|&(a, b, out)| {
            let along = (b - a).normalize_or_zero();
            let t = (p - a).dot(along);
            let d = (p - a).dot(out);
            t > -1.0 && t < (b - a).length() + 1.0 && d > -0.8 && d < 2.6
        })
    };
    // Only the ground outside: cells reached from the edge without crossing anything standing
    // (so never the ground of a room or a yard shut in by walls).
    let mut outside = vec![false; n * n];
    let mut queue: Vec<(usize, usize)> = (0..n)
        .flat_map(|k| [(k, 0), (k, n - 1), (0, k), (n - 1, k)])
        .collect();
    while let Some((i, j)) = queue.pop() {
        if outside[i * n + j] || blocked[i * n + j] {
            continue;
        }
        outside[i * n + j] = true;
        if i > 0 {
            queue.push((i - 1, j));
        }
        if j > 0 {
            queue.push((i, j - 1));
        }
        if i + 1 < n {
            queue.push((i + 1, j));
        }
        if j + 1 < n {
            queue.push((i, j + 1));
        }
    }
    let mut rng = Rng::new(seed);
    let mut spots: Vec<(Vec2, Vec2, bool)> = Vec::new();
    for i in 1..n - 1 {
        for j in 1..n - 1 {
            if !outside[i * n + j] || covered[i * n + j] {
                continue;
            }
            let c = centre_of(i, j);
            if c.x.abs().max(c.y.abs()) > half + 0.4 || by_door(c) {
                continue;
            }
            // Away from the standing neighbours.
            let mut away = Vec2::ZERO;
            let mut by_tall = false;
            for (di, dj) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                let k = (i as i32 + di) as usize * n + (j as i32 + dj) as usize;
                if standing[k] {
                    away -= vec2(di as f32, dj as f32);
                    by_tall |= tall[k];
                }
            }
            if away != Vec2::ZERO {
                spots.push((c, away.normalize(), by_tall));
            }
        }
    }
    // Sparse and uneven: a shuffled walk along the candidates, each kept clear of the last.
    for k in (1..spots.len()).rev() {
        spots.swap(k, (rng.f() * (k + 1) as f32) as usize % (k + 1));
    }
    let mut placed: Vec<(Vec2, Vec2)> = Vec::new();
    for (c, away, by_tall) in spots {
        // Mostly along walls and crags; a barrel or a crate only now and then, so the grass
        // doesn't crowd the props.
        let keep = if by_tall { 0.65 } else { 0.3 };
        if rng.f() > keep || placed.iter().any(|(q, _)| q.distance(c) < 1.5) {
            continue;
        }
        placed.push((c, away));
    }
    placed
}

/// Lays the grass [`foot_greenery`] picked, from its own random stream (`seed`), so every pose
/// of a model gets the same. Nothing reaches past the footprint's low-reach limit (`half` + 0.3).
pub fn plant_greenery(g: &mut Geo, spots: &[(Vec2, Vec2)], seed: u64, half: f32) {
    let bound = half + 0.25;
    let mut rng = Rng::new(seed ^ 0x7F4A);
    for &(c, away) in spots {
        let at = c + away * 0.05;
        if rng.f() < 0.12 {
            // Now and then a bigger clump, as the paintings' corners have.
            let h = rng.range(0.9, 1.25);
            tuft(g, &mut rng, (at + away * 0.3).extend(0.0), h, bound);
            tuft(
                g,
                &mut rng,
                (at + away * 0.5 + vec2(-away.y, away.x) * 0.5).extend(0.0),
                h * 0.7,
                bound,
            );
            continue;
        }
        let h = rng.range(0.7, 1.05);
        tuft(g, &mut rng, at.extend(0.0), h, bound);
        if rng.f() < 0.55 {
            let side = vec2(-away.y, away.x) * rng.range(-0.7, 0.7) + away * 0.4;
            let h = rng.range(0.45, 0.7);
            tuft(g, &mut rng, (at + side).extend(0.0), h, bound);
        }
        if rng.f() < 0.16 {
            let at = at + away * 0.35;
            // A flower's head spreads 0.4 round its stalk.
            if at.x.abs().max(at.y.abs()) + 0.5 < bound {
                flower(g, &mut rng, at.extend(0.0));
            }
        }
    }
}

/// A tuft of grass blades about `h` tall, splayed out from `at`. Each blade one flat kite (four
/// corners), not a [`leaf`]'s folded eight faces: a building's foot carries dozens of tufts, and
/// the walk traces sky and sun at every corner. No blade reaches past `bound` (on x or y): one
/// that would is cut shorter, as if cropped, so the model keeps to its footprint.
pub fn tuft(g: &mut Geo, rng: &mut Rng, at: Vec3, h: f32, bound: f32) {
    let k = rng.range(8.0, 14.0) as usize;
    let turn = rng.range(0.0, TAU);
    // Each tuft its own green, some fresher, some duller, and its own droop.
    let tone = rng.range(0.84, 1.04);
    let droop = rng.range(0.04, 0.24);
    g.one_part(|g| {
        for i in 0..k {
            let a = turn + i as f32 * 2.399 + rng.range(-0.25, 0.25);
            let d = Vec2::from_angle(a);
            let lean = rng.range(0.6, 1.25);
            let mut len = h * rng.range(0.7, 1.15);
            let dir = (d * lean).extend(1.0).normalize();
            let side = d.perp().extend(0.0) * 0.19;
            let base = (at + (d * 0.08).extend(0.0)).clamp(
                Vec3::new(-bound, -bound, f32::MIN),
                Vec3::new(bound, bound, f32::MAX),
            );
            // Bowed out a little past half way, so the blade arches. Each corner is `base` plus
            // `len` times one of these.
            let reach = [
                dir * 0.45 + (d * 0.08).extend(0.0) - side,
                dir + (d * 0.22).extend(-droop),
                dir * 0.45 + (d * 0.08).extend(0.0) + side,
            ];
            for w in reach {
                for (b, w) in [(base.x, w.x), (base.y, w.y)] {
                    if w.abs() > 1e-4 {
                        len = len.min(((bound - b * w.signum()) / w.abs()).max(0.0));
                    }
                }
            }
            if len < h * 0.25 {
                continue;
            }
            let ps = [
                base,
                base + reach[0] * len,
                base + reach[1] * len,
                base + reach[2] * len,
            ];
            let mut n = (side * len).cross(ps[2] - base).normalize_or_zero();
            if n.z < 0.0 {
                n = -n;
            }
            // Lighter than a bush's leaves, so a tuft reads as the meadow's grass growing up the wall.
            let shade = tone * jitter(rng, 0.1) * if i % 2 == 0 { 0.96 } else { 1.1 };
            g.face(
                Mat::Leaf,
                shade,
                n,
                &ps,
                &ps.map(|q| vec2(q.x + q.z, q.y - q.z)),
            );
        }
    });
}

/// A small meadow flower at `at`: a stalk, a flat star of five pale petals round a yellow eye.
/// Flat pieces, a few corners each, like [`tuft`]'s blades.
pub fn flower(g: &mut Geo, rng: &mut Rng, at: Vec3) {
    let h = rng.range(0.6, 0.9);
    let turn = rng.range(0.0, TAU);
    let lean = Vec2::from_angle(turn) * 0.12;
    let head = at + lean.extend(h);
    g.one_part(|g| {
        let side = Vec2::from_angle(turn).perp().extend(0.0) * 0.05;
        let stalk = [at - side, at + side, head + side * 0.6, head - side * 0.6];
        let n = side.cross(head - at).normalize_or_zero();
        g.face(Mat::Leaf, 0.8, n, &stalk, &stalk.map(|q| q.truncate()));
        let star: Vec<Vec3> = (0..10)
            .map(|k| {
                let a = turn + k as f32 / 10.0 * TAU;
                head + Vec2::from_angle(a).extend(0.0) * if k % 2 == 0 { 0.36 } else { 0.14 }
                    + Vec3::Z * 0.02
            })
            .collect();
        let fan: Vec<Vec3> = std::iter::once(head + Vec3::Z * 0.03)
            .chain(star.iter().copied())
            .chain([star[0]])
            .collect();
        g.face(
            Mat::Plaster,
            1.12,
            Vec3::Z,
            &fan,
            &fan.iter().map(|q| q.truncate()).collect::<Vec<_>>(),
        );
        let eye: Vec<Vec3> = (0..5)
            .map(|k| {
                head + Vec2::from_angle(turn + k as f32 / 5.0 * TAU).extend(0.0) * 0.11
                    + Vec3::Z * 0.06
            })
            .collect();
        g.face(
            Mat::Ochre,
            1.0,
            Vec3::Z,
            &eye,
            &eye.iter().map(|q| q.truncate()).collect::<Vec<_>>(),
        );
    });
}

/// A log or post: a cylinder from `a` to `b` with `side` bark and `ends` on its caps.
#[allow(clippy::too_many_arguments)]
pub fn rod(
    g: &mut Geo,
    side: Mat,
    ends: Mat,
    shade: f32,
    a: Vec3,
    b: Vec3,
    r: f32,
    segments: usize,
) {
    let axis = b - a;
    lathe(
        g,
        side,
        shade,
        a,
        axis,
        &[(r, 0.0), (r, axis.length())],
        segments,
    );
    disc(g, ends, shade, a, -axis, r, segments);
    disc(g, ends, shade, b, axis, r, segments);
}

/// Darkens the vertices from `first` on where a tile tucks under the course above (its first
/// fifth along `along`), leaving the rest of it at full colour.
/// Moss and ochre tiles as painted: never one flat colour over the roof. Each tile leans to a
/// darker or a sunnier tint by a broad patch across the roof (so the tints gather in drifts, as
/// the shrine's moss does) and a little by itself, a few moss tiles show the old brown tile
/// through, and each is speckled across its face. Without a random draw, so the model's stream,
/// and all laid after the roof, stay as they were.
fn mottle(g: &mut Geo, first: usize, tile: Mat, o: Vec3) {
    let (dark, mid, sunny, bare): ([f32; 3], [f32; 3], [f32; 3], [f32; 3]) = match tile {
        Mat::Moss => (
            [78.0, 102.0, 38.0],
            [116.0, 136.0, 48.0],
            [170.0, 176.0, 70.0],
            [126.0, 112.0, 68.0],
        ),
        Mat::Ochre => (
            [196.0, 120.0, 46.0],
            [214.0, 156.0, 62.0],
            [234.0, 198.0, 112.0],
            [176.0, 128.0, 74.0],
        ),
        _ => return,
    };
    let hash = |p: Vec3, k: f32| {
        ((p.x * 12.9898 + p.y * 78.233 + p.z * 37.719 + k).sin() * 43758.547)
            .fract()
            .abs()
    };
    let drift = 0.5
        + 0.5
            * ((o.x * 0.33 + o.y * 0.21 + 1.3).sin() * (o.y * 0.37 - o.x * 0.13 + o.z * 0.4).cos());
    let t = (drift * 0.65 + hash(o, 0.0) * 0.35).clamp(0.0, 1.0);
    let (to, k) = if hash(o, 5.0) < if tile == Mat::Moss { 0.12 } else { 0.0 } {
        (bare, 0.55)
    } else if t < 0.4 {
        (dark, 0.35 + (0.4 - t) / 0.4 * 0.6)
    } else if t > 0.68 {
        (sunny, (t - 0.68) / 0.32 * 0.7)
    } else {
        (mid, 0.45)
    };
    for v in &mut g.vertices[first..] {
        let speck = 0.9 + 0.16 * hash((v.position * 3.0).floor(), 2.0);
        for (c, to) in v.color.iter_mut().zip(to).take(3) {
            *c = ((*c as f32 + (to - *c as f32) * k) * speck).clamp(0.0, 255.0) as u8;
        }
    }
}

fn tuck(g: &mut Geo, first: usize, o: Vec3, along: Vec3, len: f32) {
    for v in &mut g.vertices[first..] {
        let t = ((v.position - o).dot(along) / len).clamp(0.0, 1.0);
        let k = 0.6 + 0.42 * smoothstep(0.0, 0.22, t);
        for c in v.color.iter_mut().take(3) {
            *c = (*c as f32 * k).min(255.0) as u8;
        }
    }
}

/// Shade jitter for one piece, so courses and tiles never look stamped.
pub fn jitter(rng: &mut Rng, amount: f32) -> f32 {
    1.0 + rng.range(-amount, amount)
}

// ------------------------------------------------------------------ walls

/// A wall face: `o` is its bottom left corner on the outside as seen from outside, `u` runs to
/// the right along it, `n` points out of the building.
#[derive(Clone, Copy)]
pub struct Frame {
    pub o: Vec3,
    pub u: Vec3,
    pub n: Vec3,
}

impl Frame {
    pub fn new(o: Vec3, u: Vec3, n: Vec3) -> Frame {
        Frame {
            o,
            u: u.normalize(),
            n: n.normalize(),
        }
    }
    /// The point `u` along, `z` up and `d` out of the wall.
    pub fn at(&self, u: f32, z: f32, d: f32) -> Vec3 {
        self.o + self.u * u + Vec3::Z * z + self.n * d
    }
    /// Hand-cut corners wear unevenly. Keep the beds and returns square
    /// so adjacent blocks still fit. Use a local stream to leave props alone.
    pub fn limestone(&self, g: &mut Geo, shade: f32, u: (f32, f32), z: (f32, f32), d: (f32, f32)) {
        let o = self.at(u.0, z.0, d.0);
        let mut cut = own_stream(o);
        let bevel = std::array::from_fn(|_| 0.038 + 0.057 * cut.f().powi(2));
        cuboid_where(
            g,
            Mat::Limestone,
            shade * jitter(&mut cut, 0.065),
            o,
            [
                self.u * (u.1 - u.0),
                Vec3::Z * (z.1 - z.0),
                self.n * (d.1 - d.0),
            ],
            bevel,
            |_| true,
        );
    }

    /// A box spanning `u0..u1`, `z0..z1` and `d0..d1` (negative depth is inside the wall).
    #[allow(clippy::too_many_arguments)]
    pub fn boxed(
        &self,
        g: &mut Geo,
        mat: Mat,
        shade: f32,
        u: (f32, f32),
        z: (f32, f32),
        d: (f32, f32),
        bevel: f32,
    ) {
        cuboid(
            g,
            mat,
            shade,
            self.at(u.0, z.0, d.0),
            self.u * (u.1 - u.0),
            Vec3::Z * (z.1 - z.0),
            self.n * (d.1 - d.0),
            bevel,
        );
    }
}

/// A rectangular opening in a wall, `u0..u1` along it and `z0..z1` up.
#[derive(Clone, Copy)]
pub struct Hole {
    pub u: (f32, f32),
    pub z: (f32, f32),
}

/// The parts of the band `z0..z1` of a wall `len` long that no hole covers, as (u, z) rectangles.
fn solid(len: f32, z0: f32, z1: f32, holes: &[Hole]) -> Vec<((f32, f32), (f32, f32))> {
    let mut cuts = vec![0.0, len];
    for h in holes {
        cuts.extend([h.u.0.clamp(0.0, len), h.u.1.clamp(0.0, len)]);
    }
    cuts.sort_by(f32::total_cmp);
    cuts.dedup();
    let mut out = Vec::new();
    for w in cuts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if b - a < 1e-3 {
            continue;
        }
        let mid = (a + b) * 0.5;
        let mut spans = vec![(z0, z1)];
        for h in holes.iter().filter(|h| h.u.0 < mid && mid < h.u.1) {
            spans = spans
                .into_iter()
                .flat_map(|(s, e)| {
                    let mut keep = Vec::new();
                    if h.z.0 > s {
                        keep.push((s, h.z.0.min(e)));
                    }
                    if h.z.1 < e {
                        keep.push((h.z.1.max(s), e));
                    }
                    keep
                })
                .filter(|(s, e)| e - s > 1e-3)
                .collect();
        }
        out.extend(spans.into_iter().map(|z| ((a, b), z)));
    }
    out
}

/// A plastered wall band with holes.
pub fn plaster(g: &mut Geo, rng: &mut Rng, f: &Frame, len: f32, z: (f32, f32), holes: &[Hole]) {
    plaster_with_light_samples(g, rng, f, len, z, holes, f32::INFINITY);
}

/// Divide the exposed plaster face so vertex lighting can sample the open wall
/// between the shadows at its edges. The interior and window jambs stay solid.
pub fn plaster_with_light_samples(
    g: &mut Geo,
    rng: &mut Rng,
    f: &Frame,
    len: f32,
    z: (f32, f32),
    holes: &[Hole],
    spacing: f32,
) {
    let shade = jitter(rng, 0.015);
    g.one_part(|g| {
        for ((u0, u1), (z0, z1)) in solid(len, z.0, z.1, holes) {
            let width = u1 - u0;
            let height = z1 - z0;
            let cols = (width / spacing).ceil().max(1.0) as usize;
            let rows = (height / spacing).ceil().max(1.0) as usize;
            if cols == 1 && rows == 1 {
                f.boxed(
                    g,
                    Mat::Plaster,
                    shade,
                    (u0, u1),
                    (z0, z1),
                    (-WALL, 0.0),
                    0.0,
                );
                continue;
            }
            cuboid_where(
                g,
                Mat::Plaster,
                shade,
                f.at(u0, z0, -WALL),
                [f.u * width, Vec3::Z * height, f.n * WALL],
                [0.; 8],
                |n| n.dot(f.n) < 0.99,
            );
            for col in 0..cols {
                for row in 0..rows {
                    let left = u0 + width * col as f32 / cols as f32;
                    let right = u0 + width * (col + 1) as f32 / cols as f32;
                    let bottom = z0 + height * row as f32 / rows as f32;
                    let top = z0 + height * (row + 1) as f32 / rows as f32;
                    let uv = [
                        vec2(left, bottom),
                        vec2(right, bottom),
                        vec2(right, top),
                        vec2(left, top),
                    ];
                    g.face(
                        Mat::Plaster,
                        shade,
                        f.n,
                        &uv.map(|p| f.at(p.x, p.y, 0.0)),
                        &uv,
                    );
                }
            }
        }
    });
}

/// A wall band of coursed stone blocks over a mortar core, with holes. Blocks stand a little
/// proud of the core and vary in length and shade.
pub fn masonry(
    g: &mut Geo,
    rng: &mut Rng,
    f: &Frame,
    len: f32,
    z: (f32, f32),
    holes: &[Hole],
    mat: Mat,
) {
    for h in holes {
        g.mark(f, h.u, h.z, true, "opening");
    }
    g.one_part(|g| {
        for (u, zz) in solid(len, z.0, z.1, holes) {
            f.boxed(g, Mat::Mortar, 1.0, u, zz, (-WALL, -0.06), 0.0);
        }
    });
    let courses = ((z.1 - z.0) / COURSE).round().max(1.0) as usize;
    let ch = (z.1 - z.0) / courses as f32;
    for c in 0..courses {
        let (c0, c1) = (z.0 + c as f32 * ch, z.0 + (c + 1) as f32 * ch);
        let band = solid(len, c0 + 0.01, c1 - 0.01, holes);
        for ((u0, u1), (b0, b1)) in band {
            // Whole courses only: skip slivers left above or below a hole.
            if b1 - b0 < ch * 0.5 {
                continue;
            }
            let mut u = u0;
            // Stagger alternate courses.
            let mut first = if c % 2 == 0 {
                rng.range(0.6, 1.0)
            } else {
                rng.range(1.1, 1.5)
            };
            while u < u1 - 0.05 {
                let mut l = first.min(u1 - u);
                first = rng.range(1.0, 1.7);
                if u1 - (u + l) < 0.5 {
                    l = u1 - u;
                }
                let proud = rng.range(0.02, 0.09);
                // The band's own height: a course cut by the sill or head of an opening stops
                // at it.
                let (us, zs) = (
                    (u + 0.04, u + l - 0.04),
                    (b0.max(c0 + 0.04), b1.min(c1 - 0.04)),
                );
                f.boxed(g, mat, jitter(rng, 0.06), us, zs, (-0.1, proud), BEVEL);
                g.mark(f, us, zs, false, "course");
                u += l;
            }
        }
    }
}

/// Dressed corner stones up both ends of a wall face from `z.0` to `z.1`, alternately long and
/// short so they interlock with the next wall's (whose start meets this wall's end).
pub fn quoins(
    g: &mut Geo,
    rng: &mut Rng,
    f: &Frame,
    len: f32,
    z: (f32, f32),
    holes: &[Hole],
    mat: Mat,
) {
    let courses = ((z.1 - z.0) / (COURSE * 1.15)).round().max(1.0) as usize;
    let ch = (z.1 - z.0) / courses as f32;
    for c in 0..courses {
        let (c0, c1) = (z.0 + c as f32 * ch + 0.04, z.0 + (c + 1) as f32 * ch - 0.04);
        let long = c % 2 == 0;
        let (a, b) = (if long { 1.7 } else { 1.0 }, if long { 1.0 } else { 1.7 });
        // A stone stops short of an opening beside the corner, or is left out if none fits.
        let beside = holes.iter().filter(|h| h.z.0 < c1 && h.z.1 > c0);
        let a = beside
            .clone()
            .filter(|h| h.u.0 < a + 0.04)
            .fold(a, |a, h| a.min(h.u.0 - 0.04));
        let b0 = beside
            .filter(|h| h.u.1 > len - b - 0.04)
            .fold(len - b, |b0, h| b0.max(h.u.1 + 0.04));
        if a > 0.2 {
            f.boxed(
                g,
                mat,
                jitter(rng, 0.06),
                (-0.16, a),
                (c0, c1),
                (-0.2, 0.16),
                BEVEL,
            );
            g.mark(f, (-0.16, a), (c0, c1), false, "quoin");
        }
        if len - b0 > 0.2 {
            f.boxed(
                g,
                mat,
                jitter(rng, 0.06),
                (b0, len + 0.12),
                (c0, c1),
                (-0.2, 0.14),
                BEVEL,
            );
            g.mark(f, (b0, len + 0.12), (c0, c1), false, "quoin");
        }
    }
}

/// Oak half-timbering over a plastered storey `z.0..z.1`: a sill beam and a wall plate, corner
/// posts, posts about every [`PANEL`] that keep clear of the openings, and a diagonal brace in
/// every panel without an opening (alternating direction).
pub fn half_timber(g: &mut Geo, rng: &mut Rng, f: &Frame, len: f32, z: (f32, f32), holes: &[Hole]) {
    let d = (-0.1, 0.16);
    let (lo, hi) = (z.0 + 0.36, z.1 - 0.4);
    // The sill beam and the wall plate run the wall's length, broken where an opening rises
    // through them.
    for (b0, b1, what) in [(z.0, lo, "sill beam"), (hi, z.1, "wall plate")] {
        let mut cuts: Vec<(f32, f32)> = holes
            .iter()
            .filter(|h| h.z.0 < b1 && h.z.1 > b0)
            .map(|h| h.u)
            .collect();
        cuts.sort_by(|p, q| p.0.total_cmp(&q.0));
        let mut u = 0.0;
        for (c0, c1) in cuts.into_iter().chain([(len, len)]) {
            if c0 - u > 0.3 {
                f.boxed(g, Mat::Oak, jitter(rng, 0.04), (u, c0), (b0, b1), d, BEVEL);
                g.mark(f, (u, c0), (b0, b1), false, what);
            }
            u = u.max(c1);
        }
    }
    let clear = |u: f32| {
        holes
            .iter()
            .all(|h| h.z.1 < lo || u + BEAM < h.u.0 - 0.45 || u > h.u.1 + 0.45)
    };
    let mut posts = vec![0.0, len - BEAM];
    let n = (len / PANEL).round().max(1.0) as usize;
    for k in 1..n {
        let u = len * k as f32 / n as f32 - BEAM * 0.5;
        if clear(u) {
            posts.push(u);
        }
    }
    posts.sort_by(f32::total_cmp);
    for &u in &posts {
        f.boxed(
            g,
            Mat::Oak,
            jitter(rng, 0.05),
            (u, u + BEAM),
            (lo, hi),
            d,
            BEVEL,
        );
        g.mark(f, (u, u + BEAM), (lo, hi), false, "post");
    }
    for h in holes {
        g.mark(f, h.u, h.z, true, "opening");
    }
    for (i, w) in posts.windows(2).enumerate() {
        let (a, b) = (w[0] + BEAM, w[1]);
        let open = holes.iter().any(|h| h.u.1 > a && h.u.0 < b && h.z.1 > lo);
        if b - a < 1.0 || open {
            continue;
        }
        let (from, to) = if i % 2 == 0 {
            (a + 0.15, b - 0.15)
        } else {
            (b - 0.15, a + 0.15)
        };
        strut(
            g,
            Mat::Oak,
            f.at(from, lo, 0.16),
            f.at(to, hi, 0.16),
            f.n,
            0.36,
        );
    }
}

// ------------------------------------------------------------------ roofs

/// A gable roof: the ridge runs along `ridge` (unit, horizontal) through `centre` at the walls'
/// mid-line; walls stand `half_span` either side of it and `half_len` along it, eaves at `eave`.
/// Lays rows of `tile` over a dark underlay, a ridge cap and barge boards. Returns the ridge
/// height.
pub struct Gable {
    pub centre: Vec2,
    pub ridge: Vec3,
    pub half_len: f32,
    pub half_span: f32,
    pub eave: f32,
    pub tile: Mat,
}

impl Gable {
    pub fn rise(&self) -> f32 {
        self.half_span * PITCH.tan()
    }
    pub fn ridge_z(&self) -> f32 {
        self.eave + self.rise()
    }
    fn across(&self) -> Vec3 {
        Vec3::Z.cross(self.ridge).normalize()
    }

    pub fn build(&self, g: &mut Geo, rng: &mut Rng) {
        self.build_with_overhang(g, rng, OVERHANG);
    }

    /// Smaller tiles on a short roof, keeping the same ridge, pitch and eaves.
    pub fn build_fine(&self, g: &mut Geo, rng: &mut Rng, scale: f32) {
        let first = g.vertices.len();
        let pivot = self.centre.extend(self.eave);
        #[cfg(test)]
        let prior = g.roof_max_z;
        Gable {
            half_span: self.half_span / scale,
            half_len: self.half_len / scale,
            ..*self
        }
        .build_with_overhang(g, rng, OVERHANG / scale);
        for v in &mut g.vertices[first..] {
            v.position = pivot + (v.position - pivot) * scale;
        }
        #[cfg(test)]
        {
            g.roof_max_z = g.vertices[first..]
                .iter()
                .fold(prior, |z, v| z.max(v.position.z));
        }
    }

    fn build_with_overhang(&self, g: &mut Geo, rng: &mut Rng, overhang: f32) {
        let r = self.ridge.normalize();
        let s = self.across();
        let c = self.centre.extend(0.0);
        let top = c + Vec3::Z * self.ridge_z();
        let len = self.half_len + overhang * 0.7;
        let reach = self.half_span + overhang;
        let slope_len = reach / PITCH.cos();
        for side in [-1.0f32, 1.0] {
            let down = (s * side * PITCH.cos() - Vec3::Z * PITCH.sin()).normalize();
            slope(g, rng, self.tile, top, r, len, down, slope_len);
        }
        // Ridge cap: a row of rounded rolls astride a tiled or slate ridge; on moss, a row of the
        // same chunky slabs laid flat along it.
        if self.tile == Mat::Thatch {
            thatch_ridge(g, rng, top, r, len);
            return;
        }
        // A ridge board under the rolls, so no light shows between them and the tiles' tops when
        // the roof is seen from below, as in first person.
        cuboid(
            g,
            Mat::DarkWood,
            0.8,
            top - s * 0.6 - r * len,
            r * len * 2.0,
            s * 1.2,
            Vec3::Z * (TILE_T + 0.2),
            0.0,
        );
        let caps = (len * 2.0 / TILE_W).ceil() as usize;
        for k in 0..caps {
            let a0 = -len + k as f32 * TILE_W;
            let a1 = (a0 + TILE_W).min(len);
            let base = top + r * a0 + Vec3::Z * (TILE_T + 0.15);
            if self.tile != Mat::Moss {
                let cap = if self.tile == Mat::Tile {
                    Mat::TileRidge
                } else {
                    self.tile
                };
                // Each roll a little wider at one end, so it laps over the next and its round end shows.
                let first = g.vertices.len();
                lathe_arc(
                    g,
                    cap,
                    jitter(rng, 0.06),
                    base,
                    r,
                    &[
                        (0.0, 0.0),
                        (0.78, 0.02),
                        (0.7, a1 - a0 - 0.1),
                        (0.66, a1 - a0 + 0.08),
                        (0.0, a1 - a0 + 0.08),
                    ],
                    10,
                    0.0,
                    PI,
                );
                // The same shine as the tiles, as a stripe along the side of the roll the sun faces.
                let sun = super::SUN.normalize();
                for v in &mut g.vertices[first..] {
                    let k = 0.5 * smoothstep(0.8, 0.97, v.normal.truncate().dot(sun));
                    for (c, s) in [255.0f32, 228.0, 184.0].into_iter().enumerate() {
                        v.color[c] = (v.color[c] as f32 + (s - v.color[c] as f32) * k) as u8;
                    }
                }
            } else {
                let w = 0.95;
                let first = g.vertices.len();
                cuboid(
                    g,
                    self.tile,
                    jitter(rng, 0.07) * 1.05,
                    base - s * w - Vec3::Z * 0.55 + r * 0.04,
                    s * w * 2.0,
                    r * (a1 - a0 - 0.08),
                    Vec3::Z * (TILE_T + 0.35),
                    BEVEL,
                );
                mottle(g, first, self.tile, base);
            }
        }
    }

    /// Fills the triangle under the roof at one gable end (`end` = ±1 along the ridge) with
    /// plaster and an oak truss, standing on the wall top.
    pub fn gable_end(&self, g: &mut Geo, rng: &mut Rng, end: f32) {
        let r = self.ridge.normalize() * end;
        let s = self.across();
        let base = self.centre.extend(0.0) + r * self.half_len + Vec3::Z * self.eave;
        let hs = self.half_span;
        let rise = self.rise();
        // Plaster triangle as thin steps (each a box), so it shades like the walls.
        let steps = 10;
        g.one_part(|g| {
            for i in 0..steps {
                let z0 = rise * i as f32 / steps as f32;
                let z1 = rise * (i + 1) as f32 / steps as f32;
                let w = hs * (1.0 - (i as f32 + 0.5) / steps as f32);
                cuboid(
                    g,
                    Mat::Plaster,
                    jitter(rng, 0.01),
                    base - s * w + Vec3::Z * z0 - r * WALL,
                    s * w * 2.0,
                    Vec3::Z * (z1 - z0),
                    r * WALL,
                    0.0,
                );
            }
        });
        // Tie beam, king post and two braces, standing a little proud of the plaster.
        let out = r * 0.12;
        cuboid(
            g,
            Mat::Oak,
            0.95,
            base - s * (hs + 0.1) - Vec3::Z * 0.1 + out - r * 0.3,
            s * (hs + 0.1) * 2.0,
            Vec3::Z * BEAM,
            r * 0.3,
            BEVEL,
        );
        cuboid(
            g,
            Mat::Oak,
            0.95,
            // Down into the tie beam, whose top is a little under BEAM.
            base - s * BEAM * 0.5 + Vec3::Z * (BEAM - 0.25) + out - r * 0.3,
            s * BEAM,
            Vec3::Z * (rise - BEAM + 0.25),
            r * 0.3,
            BEVEL,
        );
        for side in [-1.0f32, 1.0] {
            let foot = base + s * side * hs * 0.62 + Vec3::Z * BEAM;
            let head = base + s * side * BEAM * 0.5 + Vec3::Z * (rise * 0.62);
            strut(g, Mat::Oak, foot + out, head + out, r, 0.32);
        }
    }
}

/// One tiled roof slope hanging from the line through `top` along `r` (`len` either way), and
/// running `slope_len` down `down` (unit, down the slope and outwards): dark boards, courses of
/// [`pantile`]s in columns from verge to verge (the same tile throughout), barge boards down
/// both verges and a fascia under the eave.
#[allow(clippy::too_many_arguments)]
pub fn slope(
    g: &mut Geo,
    rng: &mut Rng,
    tile: Mat,
    top: Vec3,
    r: Vec3,
    len: f32,
    down: Vec3,
    slope_len: f32,
) {
    let r = r.normalize();
    let mut up = r.cross(down).normalize();
    if up.z < 0.0 {
        up = -up;
    }
    let out = vec3(down.x, down.y, 0.0).normalize_or_zero();
    if tile == Mat::Thatch {
        thatch(g, rng, top, r, len, down, up, slope_len);
        return;
    }
    // Underlay: dark boards the tiles lie on, ending inside the barge boards. Flush with their
    // outer faces, the two flickered as a dotted line down every verge.
    let bed = len - 0.1;
    cuboid(
        g,
        Mat::DarkWood,
        0.8,
        top - r * bed - up * 0.12,
        r * bed * 2.0,
        down * slope_len,
        up * 0.12,
        0.0,
    );
    // Courses from the ridge down; each overlaps the one below, its front edge lifted over it.
    let rows = (slope_len / TILE_STEP).ceil() as usize;
    let count = ((len * 2.0) / TILE_W).round().max(1.0) as usize;
    let tw = len * 2.0 / count as f32;
    for row in 0..rows {
        let start = (slope_len - (row as f32 + 1.0) * TILE_STEP).max(0.0);
        let l = (slope_len - row as f32 * TILE_STEP - start).min(TILE_STEP + 0.45);
        // Let neighbouring courses slip a little. Both tiles sharing a joint
        // use the same offset, so the narrow gap stays constant at the verges.
        let seam = |k: usize| {
            let offset = if k == 0 || k == count {
                0.
            } else {
                let t = (k as f32 * 2.73 + row as f32 * 3.81 + len).sin();
                tw * (0.052 * t + if row.is_multiple_of(2) { -0.07 } else { 0.07 })
            };
            -len + k as f32 * tw + offset
        };
        for k in 0..count {
            let a0 = seam(k);
            let tilt = 0.3 + rng.range(-0.045, 0.045);
            let along = (down * tilt.cos() + up * tilt.sin()).normalize();
            let mut thick = r.cross(along).normalize();
            if thick.dot(up) < 0.0 {
                thick = -thick;
            }
            let o = top + down * start + r * (a0 + 0.04) + up * 0.02;
            let shade = jitter(rng, 0.12) * if row == rows - 1 { 0.92 } else { 1.0 };
            let first = g.vertices.len();
            pantile(
                g,
                tile,
                shade,
                o,
                r,
                along,
                thick,
                (seam(k + 1) - a0 - 0.12, l),
                TILE_T,
                TILE_ARCH,
            );
            // Darker only where the tile tucks under the course above, so every course reads and
            // the exposed top stays flat and matte, as painted.
            tuck(g, first, o, along, l);
            mottle(g, first, tile, o);
        }
    }
    // Barge boards along both verges.
    for end in [-1.0f32, 1.0] {
        let o = top + r * (end * len) - r * if end > 0.0 { 0.3 } else { 0.0 } - up * 0.3;
        cuboid(
            g,
            Mat::Oak,
            0.95,
            o,
            r * 0.3,
            down * slope_len,
            up * 0.8,
            0.08,
        );
    }
    // Fascia under the eave.
    let eave_pt = top + down * slope_len;
    cuboid(
        g,
        Mat::Oak,
        0.85,
        eave_pt - r * len - Vec3::Z * 0.5,
        r * len * 2.0,
        out * 0.14,
        Vec3::Z * 0.5,
        0.03,
    );
}

/// Thatch on one roof slope (see [`slope`]): thick courses of straw laid in bundles of uneven
/// width, each course lapping the one below with a rounded, ragged front, on a dark straw bed.
/// The eave course is the thickest and hangs out past the rest, as thatch is cut.
#[allow(clippy::too_many_arguments)]
fn thatch(
    g: &mut Geo,
    rng: &mut Rng,
    top: Vec3,
    r: Vec3,
    len: f32,
    down: Vec3,
    up: Vec3,
    slope_len: f32,
) {
    let len = len + 0.25;
    cuboid(
        g,
        Mat::Thatch,
        0.62,
        top - r * len - up * 0.2,
        r * len * 2.0,
        down * slope_len,
        up * 0.3,
        0.0,
    );
    let step = TILE_STEP * 0.8;
    let rows = (slope_len / step).ceil() as usize;
    for row in 0..rows {
        let eave = row + 1 == rows;
        let start = (slope_len - (row as f32 + 1.0) * step).max(0.0);
        let l = slope_len - row as f32 * step - start + if eave { 0.55 } else { 0.5 };
        let t = if eave { 1.15 } else { 0.85 };
        let mut a = -len - rng.range(0.0, 0.6);
        while a < len - 0.05 {
            let w = rng.range(0.9, 1.6).min(len - a);
            let a0 = a.max(-len);
            a += w;
            let tilt = 0.2 + rng.range(-0.04, 0.04);
            let along = (down * tilt.cos() + up * tilt.sin()).normalize();
            let thick = {
                let n = r.cross(along).normalize();
                if n.dot(up) < 0.0 { -n } else { n }
            };
            let o = top + down * start + r * a0 - up * 0.05;
            let reach = l + rng.range(-0.18, 0.12);
            let first = g.vertices.len();
            cuboid(
                g,
                Mat::Thatch,
                jitter(rng, 0.1),
                o,
                r * (a - a0 + 0.05),
                along * reach,
                thick * t,
                0.34,
            );
            tuck(g, first, o, along, reach);
        }
    }
}

/// The ridge of a thatched roof: a thick rounded roll of straw along `r` through `top`, pinned
/// down with crossed hazel spars.
fn thatch_ridge(g: &mut Geo, rng: &mut Rng, top: Vec3, r: Vec3, len: f32) {
    let base = top + Vec3::Z * 0.45 - r * (len + 0.3);
    lathe_arc(
        g,
        Mat::Thatch,
        jitter(rng, 0.04) * 1.04,
        base,
        r,
        &[
            (0.0, 0.0),
            (1.05, 0.0),
            (1.05, (len + 0.3) * 2.0),
            (0.0, (len + 0.3) * 2.0),
        ],
        12,
        0.0,
        PI,
    );
    let s = Vec3::Z.cross(r).normalize();
    let n = ((len * 2.0) / 1.3).round() as usize;
    for k in 0..=n {
        let a = -len + k as f32 * (len * 2.0 / n as f32);
        for side in [-1.0f32, 1.0] {
            let p = top + r * a + Vec3::Z * 0.45;
            let lo = p + s * side * 0.95 - Vec3::Z * 0.2;
            let hi = p + s * side * 0.55 + Vec3::Z * 0.82;
            rod(
                g,
                Mat::DarkWood,
                Mat::DarkWood,
                1.0,
                lo - r * 0.35,
                hi + r * 0.35,
                0.06,
                4,
            );
        }
    }
}

/// A lean-to roof against a wall: hangs from the line through `top` along `r` (`len` either
/// way), sloping `out` (horizontal) at `pitch` until it reaches `reach` out from the wall, with
/// a header beam against the wall under its top. Returns the height of its eave.
#[allow(clippy::too_many_arguments)]
pub fn lean_to(
    g: &mut Geo,
    rng: &mut Rng,
    tile: Mat,
    top: Vec3,
    r: Vec3,
    len: f32,
    out: Vec3,
    pitch: f32,
    reach: f32,
) -> f32 {
    let out = vec3(out.x, out.y, 0.0).normalize();
    let down = (out * pitch.cos() - Vec3::Z * pitch.sin()).normalize();
    let slope_len = reach / pitch.cos();
    slope(g, rng, tile, top, r, len, down, slope_len);
    let r = r.normalize();
    cuboid(
        g,
        Mat::Oak,
        0.9,
        top - r * len - Vec3::Z * 0.75 - out * 0.1,
        r * len * 2.0,
        out * 0.5,
        Vec3::Z * 0.55,
        BEVEL,
    );
    top.z - reach * pitch.tan()
}

/// A hipped roof over a square: four slopes of `tile` at `pitch` rising from eaves `half` out
/// from `centre` (walls plus overhang) at height `eave` to a point, each course of tiles
/// narrowing with the slope, over a dark underlay, with rolls down the four hips and a fascia
/// round the eave. Returns the apex.
pub fn hip_roof(
    g: &mut Geo,
    rng: &mut Rng,
    tile: Mat,
    centre: Vec2,
    half: f32,
    eave: f32,
    pitch: f32,
) -> Vec3 {
    let rise = half * pitch.tan();
    let apex = centre.extend(eave + rise);
    let slope_len = half / pitch.cos();
    // Underlay: a dark pyramid just under the tiles.
    lathe_arc(
        g,
        Mat::DarkWood,
        0.8,
        centre.extend(eave - 0.1),
        Vec3::Z,
        &[
            (0.0, 0.0),
            (half * std::f32::consts::SQRT_2, 0.0),
            (0.0, rise),
        ],
        4,
        PI * 0.25,
        PI * 2.25,
    );
    for side in 0..4 {
        let out = round(side as f32 * FRAC_PI_2);
        let r = Vec3::Z.cross(out);
        let down = (out * pitch.cos() - Vec3::Z * pitch.sin()).normalize();
        let up = {
            let n = r.cross(down).normalize();
            if n.z < 0.0 { -n } else { n }
        };
        let rows = (slope_len / TILE_STEP).ceil() as usize;
        for row in 0..rows {
            let start = (slope_len - (row as f32 + 1.0) * TILE_STEP).max(0.0);
            let l = (slope_len - row as f32 * TILE_STEP - start).min(TILE_STEP + 0.45);
            // The course is as wide as the slope where its tiles' fronts lie, so it reaches the
            // hips; the hip rolls cover the ends.
            let hw = (start + l) * pitch.cos();
            let count = ((hw * 2.0) / TILE_W).round().max(1.0) as usize;
            let tw = hw * 2.0 / count as f32;
            for k in 0..count {
                let a0 = -hw + k as f32 * tw;
                let tilt = 0.3 + rng.range(-0.03, 0.03);
                let along = (down * tilt.cos() + up * tilt.sin()).normalize();
                let mut thick = r.cross(along).normalize();
                if thick.dot(up) < 0.0 {
                    thick = -thick;
                }
                let o = apex + down * start + r * (a0 + 0.04) + up * 0.02;
                let shade = jitter(rng, 0.12) * if row == rows - 1 { 0.92 } else { 1.0 };
                let first = g.vertices.len();
                pantile(
                    g,
                    tile,
                    shade,
                    o,
                    r,
                    along,
                    thick,
                    (tw - 0.12, l),
                    TILE_T,
                    TILE_ARCH,
                );
                tuck(g, first, o, along, l);
                mottle(g, first, tile, o);
            }
        }
        // Fascia under the eave.
        let eave_mid = apex + down * slope_len;
        cuboid(
            g,
            Mat::Oak,
            0.85,
            eave_mid - r * half - Vec3::Z * 0.5,
            r * half * 2.0,
            out * 0.14,
            Vec3::Z * 0.5,
            0.03,
        );
        // A roll of ridge tiles down the hip to the next side's corner.
        let corner = eave_mid + r * half;
        let hip = corner - apex;
        let n = (hip.length() / TILE_W).ceil() as usize;
        let cap = if tile == Mat::Tile {
            Mat::TileRidge
        } else {
            tile
        };
        for k in 0..n {
            let base = apex + hip * (k as f32 / n as f32) + Vec3::Z * (TILE_T + 0.1);
            let seg = hip.length() / n as f32;
            lathe_arc(
                g,
                cap,
                jitter(rng, 0.06),
                base,
                hip.normalize(),
                &[
                    (0.0, 0.0),
                    (0.7, 0.02),
                    (0.62, seg - 0.1),
                    (0.58, seg + 0.08),
                    (0.0, seg + 0.08),
                ],
                10,
                0.0,
                TAU,
            );
        }
    }
    apex
}

/// One chunky roof tile from `o`: a thick slab `size.0` across (unit `across`), `size.1` down
/// the slope (unit `along`) and `t` thick (along `up`), nearly flat on top (`arch` of crown),
/// its sides and front edge rounded by a small bevel, its front a straight face that stands
/// proud of the course below.
#[allow(clippy::too_many_arguments)]
pub fn pantile(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    o: Vec3,
    across: Vec3,
    along: Vec3,
    up: Vec3,
    size: (f32, f32),
    t: f32,
    arch: f32,
) {
    g.next_part();
    let first = g.vertices.len();
    let (w, l) = size;
    let b = (t * 0.28).min(w * 0.2);
    let edge = |e: [f32; 3]| {
        [0.0, b * 0.08, b * 0.3, b * 0.65, b]
            .iter()
            .map(|k| e[0] + e[1] * k)
            .chain([e[2]])
            .collect::<Vec<f32>>()
    };
    // Samples across: bevel, middle, bevel; down the slope: the back, then the front bevel.
    let mut xs = edge([0.0, 1.0, w * 0.5]);
    let mut right = edge([w, -1.0, w * 0.5]);
    right.reverse();
    xs.extend(right.into_iter().skip(1));
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
    let mut ys = vec![0.0, (l - b) * 0.2, (l - b) * 0.6];
    let mut front = edge([l, -1.0, l - b]);
    front.reverse();
    ys.extend(front.into_iter().skip(1));
    ys.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
    // Height of the top: a quarter round within `b` of the sides and front, a faint crown.
    let h = |x: f32, y: f32| {
        let d = x.min(w - x).min(l - y).clamp(0.0, b);
        let round = (b * b - (b - d) * (b - d)).max(0.0).sqrt();
        let u = x / w * 2.0 - 1.0;
        t - b + round + arch * (1.0 - u * u)
    };
    let at = |x: f32, y: f32, z: f32| o + across * x + along * y + up * z;
    let normal = |x: f32, y: f32| {
        let e = 0.004;
        let (x0, x1) = ((x - e).max(0.0), (x + e).min(w));
        let (y0, y1) = ((y - e).max(0.0), (y + e).min(l));
        let hx = (h(x1, y) - h(x0, y)) / (x1 - x0);
        let hy = (h(x, y1) - h(x, y0)) / (y1 - y0);
        (up - across * hx.clamp(-8.0, 8.0) - along * hy.clamp(-8.0, 8.0)).normalize()
    };
    for j in 0..ys.len() - 1 {
        let (y0, y1) = (ys[j], ys[j + 1]);
        for i in 0..xs.len() - 1 {
            let (x0, x1) = (xs[i], xs[i + 1]);
            g.smooth(
                mat,
                shade,
                &[
                    normal(x0, y0),
                    normal(x1, y0),
                    normal(x1, y1),
                    normal(x0, y1),
                ],
                &[
                    at(x0, y0, h(x0, y0)),
                    at(x1, y0, h(x1, y0)),
                    at(x1, y1, h(x1, y1)),
                    at(x0, y1, h(x0, y1)),
                ],
                &[vec2(x0, y0), vec2(x1, y0), vec2(x1, y1), vec2(x0, y1)],
            );
        }
        for (x, side) in [(0.0, -across), (w, across)] {
            g.face(
                mat,
                shade,
                side,
                &[
                    at(x, y0, 0.0),
                    at(x, y1, 0.0),
                    at(x, y1, h(x, y1)),
                    at(x, y0, h(x, y0)),
                ],
                &[vec2(y0, 0.0), vec2(y1, 0.0), vec2(y1, t), vec2(y0, t)],
            );
        }
    }
    for i in 0..xs.len() - 1 {
        let (x0, x1) = (xs[i], xs[i + 1]);
        // The thick front edge, and the hidden back.
        g.face(
            mat,
            shade,
            along,
            &[
                at(x0, l, 0.0),
                at(x0, l, h(x0, l)),
                at(x1, l, h(x1, l)),
                at(x1, l, 0.0),
            ],
            &[vec2(x0, 0.0), vec2(x0, t), vec2(x1, t), vec2(x1, 0.0)],
        );
        g.face(
            mat,
            shade,
            -along,
            &[
                at(x0, 0.0, 0.0),
                at(x1, 0.0, 0.0),
                at(x1, 0.0, h(x1, 0.0)),
                at(x0, 0.0, h(x0, 0.0)),
            ],
            &[vec2(x0, 0.0); 4],
        );
    }
    g.face(
        mat,
        shade,
        -up,
        &[
            at(0.0, 0.0, 0.0),
            at(0.0, l, 0.0),
            at(w, l, 0.0),
            at(w, 0.0, 0.0),
        ],
        &[vec2(0.0, 0.0); 4],
    );
    // Moss and ochre are matte: a cream shine over them reads as glazed plastic.
    let shine = match mat {
        Mat::Moss => 0.18,
        Mat::Ochre => 0.3,
        _ => 0.45,
    };
    edge_shine(g, first, o, (across, along, up), (w, l, t), b, shine);
}

/// The painted tile's shine: a thin pale band along the crest of each rounded edge (the front and
/// both sides), brightest on the edges turned to the sun, over an otherwise matte top.
fn edge_shine(
    g: &mut Geo,
    first: usize,
    o: Vec3,
    axes: (Vec3, Vec3, Vec3),
    size: (f32, f32, f32),
    b: f32,
    strength: f32,
) {
    const SHINE: [f32; 3] = [255.0, 228.0, 184.0];
    let (across, along, up) = axes;
    let (w, l, t) = size;
    let sun = super::SUN.normalize();
    for v in &mut g.vertices[first..] {
        let p = v.position - o;
        let (x, y, z) = (p.dot(across), p.dot(along), p.dot(up));
        if z < t - b - 0.01 {
            continue;
        }
        let d = x.min(w - x).min(l - y);
        let band = smoothstep(0.0, 0.3 * b, d) * (1.0 - smoothstep(0.5 * b, b, d));
        let facing = 0.35 + 0.65 * v.normal.truncate().dot(sun).clamp(0.0, 1.0);
        let k = strength * band * facing;
        for (c, shine) in v.color.iter_mut().zip(SHINE) {
            *c = (*c as f32 + (shine - *c as f32) * k) as u8;
        }
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A square timber between two points, `face` its outward direction.
pub fn strut(g: &mut Geo, mat: Mat, a: Vec3, b: Vec3, face: Vec3, w: f32) {
    let d = b - a;
    let side = d.cross(face).normalize() * w;
    cuboid(
        g,
        mat,
        0.95,
        a - side * 0.5 - face * 0.3,
        d,
        side,
        face * 0.3,
        BEVEL * 0.6,
    );
}

// ------------------------------------------------------------------ openings

/// A plank door in an opening `u0..u0+w` from `z0`, recessed into the wall, with an oak frame
/// and iron straps.
pub fn door(g: &mut Geo, rng: &mut Rng, f: &Frame, u0: f32, z0: f32, w: f32, h: f32) {
    let planks = 4;
    let pw = w / planks as f32;
    for i in 0..planks {
        let a = u0 + i as f32 * pw;
        f.boxed(
            g,
            Mat::Plank,
            jitter(rng, 0.07),
            (a + 0.03, a + pw - 0.03),
            (z0, z0 + h),
            // Every other board stands a little proud, so each has an edge to catch the light.
            (-0.42, if i % 2 == 0 { -0.27 } else { -0.22 }),
            0.05,
        );
    }
    for zz in [z0 + 0.6, z0 + h - 1.1] {
        strap(g, f, (u0 + 0.1, u0 + w - 0.4), zz, -0.22);
    }
    ring_pull(g, f, u0 + w - 0.42, z0 + h * 0.48, -0.22);
    frame(g, f, u0, z0, w, h, true);
}

/// A forged strap hinge across a door's boards from the jamb at `u.0` to its point at `u.1`,
/// foot at `z`, lying on the boards at depth `d`: a tapering bar with three nail heads.
fn strap(g: &mut Geo, f: &Frame, u: (f32, f32), z: f32, d: f32) {
    let (len, high, thick) = (u.1 - u.0, 0.34, 0.08);
    let mid = z + high * 0.5;
    // Its outline from the jamb round the point: broad at the pin, narrowing to a spear tip.
    let shape = [
        (0.0, -0.5),
        (0.8, -0.28),
        (0.84, -0.5),
        (1.0, 0.0),
        (0.84, 0.5),
        (0.8, 0.28),
        (0.0, 0.5),
    ]
    .map(|(a, b)| (u.0 + len * a, mid + high * b));
    g.one_part(|g| {
        let bar = [shape[0], shape[1], shape[5], shape[6]];
        let tip = [shape[2], shape[3], shape[4]];
        for face in [&bar[..], &tip[..]] {
            let p: Vec<Vec3> = face.iter().map(|&(a, b)| f.at(a, b, d + thick)).collect();
            g.face(Mat::Iron, 1.25, f.n, &p, &vec![Vec2::ZERO; p.len()]);
        }
        for i in 0..shape.len() {
            let ((a0, b0), (a1, b1)) = (shape[i], shape[(i + 1) % shape.len()]);
            let n = (f.u * (b1 - b0) - Vec3::Z * (a1 - a0)).normalize();
            let p = [
                f.at(a0, b0, d - 0.04),
                f.at(a1, b1, d - 0.04),
                f.at(a1, b1, d + thick),
                f.at(a0, b0, d + thick),
            ];
            g.face(Mat::Iron, 1.0, n, &p, &[Vec2::ZERO; 4]);
        }
    });
    for t in [0.1, 0.38, 0.66] {
        let a = u.0 + len * t;
        f.boxed(
            g,
            Mat::Iron,
            1.7,
            (a - 0.055, a + 0.055),
            (mid - 0.055, mid + 0.055),
            (d + thick, d + thick + 0.05),
            0.0,
        );
    }
}

/// An iron ring hanging from its plate at `u`, `z` on a door whose boards face out at depth `d`.
fn ring_pull(g: &mut Geo, f: &Frame, u: f32, z: f32, d: f32) {
    f.boxed(
        g,
        Mat::Iron,
        1.0,
        (u - 0.1, u + 0.1),
        (z, z + 0.4),
        (d - 0.05, d + 0.05),
        0.0,
    );
    lathe(
        g,
        Mat::Iron,
        1.5,
        f.at(u, z + 0.02, d + 0.05),
        f.n,
        &[(0.2, 0.0), (0.2, 0.08), (0.11, 0.08), (0.11, 0.0)],
        10,
    );
}

/// The hole an [`arched_door`] at `u0`, `z0`, `w` wide and `h` to its crown needs in the wall
/// (the door, its oak jambs and its arch ring).
pub fn arched_hole(u0: f32, z0: f32, w: f32, h: f32) -> Hole {
    Hole {
        u: (u0 - ARCH_RING, u0 + w + ARCH_RING),
        z: (z0, z0 + h + ARCH_RING),
    }
}

const ARCH_RING: f32 = 0.55;

/// A round-headed plank door: planks cut to the arch, iron straps and a ring pull, oak jambs
/// and an arch of oak voussoirs standing a little proud, the stone filled in above the
/// shoulders. Leave [`arched_hole`] open in the wall.
pub fn arched_door(g: &mut Geo, rng: &mut Rng, f: &Frame, u0: f32, z0: f32, w: f32, h: f32) {
    let r = w * 0.5;
    let uc = u0 + r;
    let spring = z0 + h - r;
    let crown = |u: f32| spring + (r * r - (u - uc) * (u - uc)).max(0.0).sqrt();
    f.boxed(
        g,
        Mat::Void,
        1.0,
        (u0, u0 + w),
        (z0, spring + r),
        (-0.5, -0.46),
        0.0,
    );
    let planks = 4;
    let pw = w / planks as f32;
    for i in 0..planks {
        let a = u0 + i as f32 * pw;
        let top = crown(a + pw * 0.5) - 0.04;
        f.boxed(
            g,
            Mat::Plank,
            jitter(rng, 0.08),
            (a + 0.03, a + pw - 0.03),
            (z0, top),
            (-0.42, -0.28),
            0.04,
        );
    }
    for zz in [z0 + 0.7, spring - 0.3] {
        strap(g, f, (u0 + 0.1, u0 + w - 0.4), zz, -0.28);
    }
    ring_pull(g, f, u0 + w - 0.45, z0 + h * 0.42, -0.28);
    arch_ring(g, rng, f, u0, z0, w, h, Mat::Oak);
}

/// Jambs, voussoirs of `mat` and stone over the shoulders round an arched opening (see
/// [`arched_hole`]).
#[allow(clippy::too_many_arguments)]
pub fn arch_ring(
    g: &mut Geo,
    rng: &mut Rng,
    f: &Frame,
    u0: f32,
    z0: f32,
    w: f32,
    h: f32,
    mat: Mat,
) {
    let r = w * 0.5;
    let uc = u0 + r;
    let spring = z0 + h - r;
    let ring = ARCH_RING;
    // Jambs up to the springing line, then the voussoirs.
    for (a, b) in [(u0 - ring, u0), (u0 + w, u0 + w + ring)] {
        f.boxed(
            g,
            mat,
            jitter(rng, 0.05),
            (a, b),
            (z0, spring),
            (-WALL, 0.16),
            BEVEL,
        );
    }
    let pieces = 7;
    for i in 0..pieces {
        let (a0, a1) = (
            i as f32 / pieces as f32 * PI,
            (i + 1) as f32 / pieces as f32 * PI,
        );
        let mid = (a0 + a1) * 0.5;
        let radial = f.u * mid.cos() + Vec3::Z * mid.sin();
        let tangent = -f.u * mid.sin() + Vec3::Z * mid.cos();
        let len = (a1 - a0) * (r + ring * 0.5) - 0.06;
        let o = f.at(uc, spring, -WALL) + radial * r - tangent * (len * 0.5);
        cuboid(
            g,
            mat,
            jitter(rng, 0.06),
            o,
            tangent * len,
            radial * ring,
            f.n * (WALL + 0.16),
            BEVEL,
        );
    }
    // Stone over the shoulders, between the arch and the square hole.
    let outer = r + ring;
    for (corner, from, to) in [(u0 - ring, FRAC_PI_2, PI), (u0 + w + ring, 0.0, FRAC_PI_2)] {
        g.next_part();
        let c = f.at(corner, spring + outer, 0.02);
        let steps = 6;
        for k in 0..steps {
            let (t0, t1) = (
                from + (to - from) * k as f32 / steps as f32,
                from + (to - from) * (k + 1) as f32 / steps as f32,
            );
            let p0 = f.at(uc + outer * t0.cos(), spring + outer * t0.sin(), 0.02);
            let p1 = f.at(uc + outer * t1.cos(), spring + outer * t1.sin(), 0.02);
            g.face(
                Mat::Limestone,
                0.97,
                f.n,
                &[c, p0, p1],
                &[vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0)],
            );
        }
    }
}

/// A plank pent roof on the wall from `u0` to `u1`, hung at `z` and reaching `depth` out while
/// dropping `drop`, on a header beam and two brackets.
pub fn awning(g: &mut Geo, rng: &mut Rng, f: &Frame, u: (f32, f32), z: f32, depth: f32, drop: f32) {
    let dir = (f.n * depth - Vec3::Z * drop).normalize();
    let len = (depth * depth + drop * drop).sqrt();
    let mut thick = f.u.cross(dir).normalize();
    if thick.z < 0.0 {
        thick = -thick;
    }
    f.boxed(
        g,
        Mat::Oak,
        0.95,
        (u.0 - 0.1, u.1 + 0.1),
        (z - 0.45, z),
        (0.0, 0.3),
        BEVEL,
    );
    let n = ((u.1 - u.0) / 0.6).round().max(1.0) as usize;
    let pw = (u.1 - u.0) / n as f32;
    for i in 0..n {
        let a = u.0 + i as f32 * pw;
        let out = rng.range(-0.08, 0.08);
        cuboid(
            g,
            Mat::Plank,
            jitter(rng, 0.08),
            f.at(a + 0.025, z, 0.15),
            f.u * (pw - 0.05),
            dir * (len + out),
            thick * 0.16,
            0.05,
        );
    }
    for uu in [u.0 + 0.25, u.1 - 0.45] {
        strut(
            g,
            Mat::Oak,
            f.at(uu + 0.1, z - 1.6, 0.25),
            f.at(uu + 0.1, z - drop * 0.75, depth * 0.75),
            f.u,
            0.22,
        );
    }
}

/// An oak frame round an opening: two posts and a lintel, standing proud of the wall.
pub fn frame(g: &mut Geo, f: &Frame, u0: f32, z0: f32, w: f32, h: f32, to_ground: bool) {
    let t = 0.32;
    // The wall is cut to the opening: the frame stands a hair inside it, or its inner faces and
    // the wall's cut edges lie in one plane and flicker.
    let lap = 0.03;
    let zb = if to_ground { z0 } else { z0 - t };
    f.boxed(
        g,
        Mat::Oak,
        0.95,
        (u0 - t, u0 + lap),
        (zb, z0 + h),
        (-0.45, 0.12),
        BEVEL,
    );
    f.boxed(
        g,
        Mat::Oak,
        0.95,
        (u0 + w - lap, u0 + w + t),
        (zb, z0 + h),
        (-0.45, 0.12),
        BEVEL,
    );
    f.boxed(
        g,
        Mat::Oak,
        1.0,
        (u0 - t - 0.15, u0 + w + t + 0.15),
        (z0 + h - lap, z0 + h + 0.42),
        (-0.45, 0.18),
        BEVEL,
    );
}

/// A resident's feet and the direction they look out of the building.
#[derive(Clone, Copy)]
pub struct Station {
    pub at: Vec3,
    pub outward: Vec3,
}

/// Recess the room behind the wall. The shelf, crock and books sit behind
/// the resident so they move in parallax as the walker passes the sill.
pub fn room(g: &mut Geo, f: &Frame, u: f32, z: f32, w: f32, h: f32) {
    let (end, top) = (u + w, z + h);
    f.boxed(g, Mat::Interior, 1., (u, end), (z, top), (-1.84, -1.76), 0.);
    for side in [u, end] {
        f.boxed(
            g,
            Mat::Interior,
            0.68,
            (side - 0.04, side + 0.04),
            (z, top),
            (-1.84, -0.36),
            0.,
        );
    }
    for level in [z, top] {
        f.boxed(
            g,
            Mat::Interior,
            0.55,
            (u, end),
            (level - 0.06, level + 0.06),
            (-1.84, -0.33),
            0.,
        );
    }
    if w < 1.35 || h < 1.3 {
        return;
    }
    let level = z + h * 0.32;
    f.boxed(
        g,
        Mat::Plank,
        1.2,
        (u, end),
        (level - 0.11, level),
        (-1.77, -1.27),
        0.025,
    );
    for (i, mat) in [Mat::Red, Mat::Sack, Mat::Banner].into_iter().enumerate() {
        let start = end - 0.19 * (i + 1) as f32;
        f.boxed(
            g,
            mat,
            1.3,
            (start, start + 0.16),
            (level, level + [0.50, 0.42, 0.55][i]),
            (-1.69, -1.33),
            0.015,
        );
    }
    lathe(
        g,
        Mat::Copper,
        1.2,
        f.at(u + 0.31, level, -1.51),
        Vec3::Z,
        &[(0.14, 0.), (0.22, 0.18), (0.10, 0.36), (0.13, 0.41)],
        8,
    );
    stand_at(g, f, u, top, w);
}

/// Stand the resident at a window `w` wide from `u` whose top is at `top`: a street-facing
/// window before any other, the face to one side of the mullion.
fn stand_at(g: &mut Geo, f: &Frame, u: f32, top: f32, w: f32) {
    if g.station
        .is_none_or(|s| f.n.dot(super::VIEW) > s.outward.dot(super::VIEW))
    {
        let at = f.at(u + 0.63 * w, (top - 4.92).max(0.06), -0.48);
        g.station = Some(Station { at, outward: f.n });
    }
}

/// A window with a mullion cross, a stone sill and open shutters.
pub fn window(g: &mut Geo, rng: &mut Rng, f: &Frame, u0: f32, z0: f32, w: f32, h: f32) {
    casement(g, f, u0, z0, w, h);
    shutters(g, rng, f, u0, z0, w, h);
}

/// A recessed room with an oak frame and a stone sill (no shutters).
pub fn casement(g: &mut Geo, f: &Frame, u0: f32, z0: f32, w: f32, h: f32) {
    room(g, f, u0, z0, w, h);
    sash(g, f, u0, z0, w, h);
}

/// A window in the wall of an open shed, whose inside is in view: no [`room`] behind it, which
/// would stand in the shed as a box. The frame shows from within as well.
pub fn shed_window(g: &mut Geo, rng: &mut Rng, f: &Frame, hole: &Hole) {
    let (u0, z0) = (hole.u.0, hole.z.0);
    let (w, h) = (hole.u.1 - u0, hole.z.1 - z0);
    stand_at(g, f, u0, hole.z.1, w);
    sash(g, f, u0, z0, w, h);
    shutters(g, rng, f, u0, z0, w, h);
}

/// The mullion cross, oak frame and stone sill of a window.
fn sash(g: &mut Geo, f: &Frame, u0: f32, z0: f32, w: f32, h: f32) {
    let m = 0.16;
    f.boxed(
        g,
        Mat::Oak,
        0.9,
        (u0 + w * 0.5 - m * 0.5, u0 + w * 0.5 + m * 0.5),
        (z0, z0 + h),
        (-0.4, -0.2),
        0.0,
    );
    f.boxed(
        g,
        Mat::Oak,
        0.9,
        (u0, u0 + w),
        (z0 + h * 0.55 - m * 0.5, z0 + h * 0.55 + m * 0.5),
        (-0.4, -0.2),
        0.0,
    );
    frame(g, f, u0, z0, w, h, false);
    f.boxed(
        g,
        Mat::Limestone,
        1.0,
        (u0 - 0.45, u0 + w + 0.45),
        (z0 - 0.5, z0 - 0.2),
        (-0.3, 0.35),
        BEVEL,
    );
}

/// Two plank shutters swung open against the wall either side of an opening.
pub fn shutters(g: &mut Geo, rng: &mut Rng, f: &Frame, u0: f32, z0: f32, w: f32, h: f32) {
    let sw = w * 0.5;
    for (a, b) in [
        (u0 - 0.32 - sw, u0 - 0.36),
        (u0 + w + 0.36, u0 + w + 0.32 + sw),
    ] {
        let boards = 3;
        let bw = (b - a) / boards as f32;
        for i in 0..boards {
            let x = a + i as f32 * bw;
            f.boxed(
                g,
                Mat::Plank,
                jitter(rng, 0.06),
                (x + 0.02, x + bw - 0.02),
                (z0 + 0.05, z0 + h - 0.05),
                (0.1, 0.24),
                0.03,
            );
        }
        f.boxed(
            g,
            Mat::Plank,
            0.85,
            (a, b),
            (z0 + h * 0.2, z0 + h * 0.2 + 0.18),
            (0.24, 0.32),
            0.0,
        );
        f.boxed(
            g,
            Mat::Plank,
            0.85,
            (a, b),
            (z0 + h * 0.75, z0 + h * 0.75 + 0.18),
            (0.24, 0.32),
            0.0,
        );
    }
}

/// Stone steps up to a door threshold at `rise * n`, in front of `u0..u1`.
#[allow(clippy::too_many_arguments)]
pub fn steps(
    g: &mut Geo,
    rng: &mut Rng,
    f: &Frame,
    u0: f32,
    u1: f32,
    n: usize,
    rise: f32,
    run: f32,
) {
    // Each tread is laid from a few big dressed blocks, well rounded, so the flight reads as
    // heavy stone at gameplay zoom.
    for i in 0..n {
        let depth = run * (n - i) as f32;
        let (z0, z1) = (rise * i as f32, rise * (i + 1) as f32);
        let mut u = u0;
        let mut first = rng.range(0.4, 0.6);
        while u < u1 - 0.05 {
            let mut l = ((u1 - u0) * first).min(u1 - u);
            first = 1.0;
            if u1 - (u + l) < 1.2 {
                l = u1 - u;
            }
            let lift = rng.range(-0.03, 0.03);
            let out = rng.range(-0.05, 0.05);
            f.boxed(
                g,
                Mat::Limestone,
                1.06 * jitter(rng, 0.07),
                (u + 0.04, u + l - 0.04),
                (z0 + 0.02, z1 + lift),
                (-0.1, depth + out),
                BEVEL * 2.4,
            );
            u += l;
        }
    }
}

/// Openings for a wall the map never shows: the walk goes round every building, and a blank
/// back reads as a stage flat. Windows in the band `z` (use the front windows' band, so the
/// house reads the same all round), as many as fit along `len` with their shutters and a pier
/// between, and with `door` (its threshold) a door in the middle in place of the windows nearest
/// it. Lay the walls with these holes, then [`dress`] them.
pub fn back_wall(len: f32, z: (f32, f32), door: Option<f32>) -> Vec<Hole> {
    let w = ((z.1 - z.0) * 0.8).clamp(1.5, 2.2);
    // A window, its two shutters swung open, and a pier.
    let pitch = w * 2.0 + 1.6;
    let n = ((len - 1.0) / pitch).floor().clamp(0.0, 3.0) as usize;
    let mid = len * 0.5;
    let mut holes: Vec<Hole> = (0..n)
        .map(|i| len * (i as f32 + 0.5) / n as f32)
        .filter(|c| door.is_none() || (c - mid).abs() >= DOOR_W * 0.5 + w + 1.0)
        .map(|c| Hole {
            u: (c - w * 0.5, c + w * 0.5),
            z,
        })
        .collect();
    if let Some(floor) = door {
        holes.push(Hole {
            u: (mid - DOOR_W * 0.5, mid + DOOR_W * 0.5),
            z: (floor, floor + DOOR_H),
        });
    }
    holes
}

/// Fills the holes of [`back_wall`] on `f`: doors (holes as tall as one) over a sill stone,
/// windows with their shutters, or bare casements without (`shutters`). Back doors open low,
/// to a store room: walls stand too near the footprint's edge for a flight of steps.
pub fn dress(g: &mut Geo, rng: &mut Rng, f: &Frame, holes: &[Hole], shutters: bool) {
    for h in holes {
        let (w, tall) = (h.u.1 - h.u.0, h.z.1 - h.z.0);
        if tall >= DOOR_H - 0.01 {
            door(g, rng, f, h.u.0, h.z.0, w, tall);
            if h.z.0 > 0.05 {
                f.boxed(
                    g,
                    Mat::Limestone,
                    jitter(rng, 0.05),
                    (h.u.0 - 0.3, h.u.1 + 0.3),
                    (0.0, h.z.0),
                    (-0.5, 0.28),
                    BEVEL,
                );
            }
        } else if shutters {
            window(g, rng, f, h.u.0, h.z.0, w, tall);
        } else {
            casement(g, f, h.u.0, h.z.0, w, tall);
        }
    }
}

/// A random stream of its own for one part, seeded by where it stands: a part can gain detail
/// without shifting what the model draws after it.
pub(super) fn own_stream(at: Vec3) -> Rng {
    let mix = |v: f32| (v * 64.0).round() as i64 as u64;
    Rng::new(
        mix(at.x)
            .wrapping_mul(0x9E37_79B1)
            .wrapping_add(mix(at.y).wrapping_mul(0x85EB_CA77))
            .wrapping_add(mix(at.z).wrapping_mul(0xC2B2_AE3D))
            .wrapping_add(17),
    )
}

/// The long pair of runs owns both corners. The short pair fits between
/// their returns. Turn the bond a quarter turn on the next bed.
#[allow(clippy::too_many_arguments)]
fn shaft_course(
    g: &mut Geo,
    rng: &mut Rng,
    mat: Mat,
    tone: f32,
    at: Vec2,
    (half, deep): (f32, f32),
    (z0, z1): (f32, f32),
    turned: bool,
) {
    for n in [Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y] {
        let u = Vec3::Z.cross(n);
        let full = (n.x != 0.) == turned;
        let reach = if full { half } else { half - deep };
        let count = (2. * reach / 1.25).round().max(1.) as usize;
        let pitch = 2. * reach / count as f32;
        let f = Frame::new(at.extend(0.) + n * half, u, n);
        for i in 0..count {
            let a = -reach + pitch * i as f32;
            let shade = tone * jitter(rng, 0.06);
            let u = (a + 0.012, a + pitch - 0.012);
            if mat == Mat::Limestone {
                f.limestone(g, shade, u, (z0, z1), (-deep, 0.));
            } else {
                f.boxed(g, mat, shade, u, (z0, z1), (-deep, 0.), 0.045);
            }
        }
    }
}

/// A square stone chimney from `z0` to `z1` around `at`, `w` wide: bonded courses of small
/// blocks round a mortar core, under an overhanging rim of blocks with a sooty hollow in it.
/// Returns the middle of its mouth (where smoke comes out).
pub fn chimney(g: &mut Geo, rng: &mut Rng, at: Vec2, z0: f32, z1: f32, w: f32, mat: Mat) -> Vec3 {
    g.roof_top(|g| {
        let h = w * 0.5;
        let own = &mut own_stream(at.extend(z0));
        let (core, dark) = if mat == Mat::Limestone {
            (Mat::Mortar, 1.25)
        } else {
            (mat, 0.68)
        };
        block(
            g,
            core,
            dark,
            vec3(at.x - h + 0.06, at.y - h + 0.06, z0),
            vec3(at.x + h - 0.06, at.y + h - 0.06, z1),
            0.0,
        );
        let courses = ((z1 - z0) / (COURSE * 0.9)).round().max(1.0) as usize;
        let ch = (z1 - z0) / courses as f32;
        for c in 0..courses {
            let z = z0 + c as f32 * ch;
            let tone = jitter(rng, 0.06);
            let size = (h, w * 0.3);
            let rows = (z + 0.012, z + ch - 0.012);
            shaft_course(g, own, mat, tone, at, size, rows, c % 2 == 1);
        }
        let mouth = h - 0.3;
        let cap = h + 0.2;
        let rim = (z1, z1 + 0.37);
        shaft_course(
            g,
            own,
            mat,
            1.02,
            at,
            (cap, cap - mouth),
            rim,
            courses % 2 == 1,
        );
        block(
            g,
            Mat::Void,
            1.0,
            vec3(at.x - mouth - 0.1, at.y - mouth - 0.1, z1 - 0.05),
            vec3(at.x + mouth + 0.1, at.y + mouth + 0.1, z1 + 0.05),
            0.0,
        );
        vec3(at.x, at.y, z1 + 0.4)
    })
}

// ------------------------------------------------------------------ props

/// A barrel on the ground at `at`: oak staves, iron hoops, and `top` (planks or water).
pub fn barrel(g: &mut Geo, rng: &mut Rng, at: Vec3, r: f32, h: f32, top: Mat) {
    cask(g, rng, at, Vec3::Z, r, h, top);
}

/// A barrel `h` long from `at` (the middle of one end) along `axis`: upright as [`barrel`], or
/// laid on its side in a rack with its end towards the camera. `top` fills the far end; the near
/// end shows its boards.
pub fn cask(g: &mut Geo, rng: &mut Rng, at: Vec3, axis: Vec3, r: f32, h: f32, top: Mat) {
    let axis = axis.normalize();
    let bulge = |t: f32| r * (0.85 + 0.15 * (t * PI).sin());
    let profile = [0., 0.22, 0.5, 0.78, 1.].map(|t| (bulge(t), h * t));
    // The walk has no ink pass. Give the twelve staves narrow dark joints that
    // follow the bulge all the way from head to head, including between hoops.
    let pitch = TAU / 12.;
    for i in 0..12 {
        let start = i as f32 * pitch;
        let shade = jitter(rng, 0.085) * 0.79;
        g.one_part(|g| {
            lathe_arc(
                g,
                Mat::Bark,
                0.93,
                at,
                axis,
                &profile,
                1,
                start,
                start + 0.032,
            );
            lathe_arc(
                g,
                Mat::Plank,
                shade,
                at,
                axis,
                &profile,
                2,
                start + 0.032,
                start + pitch,
            );
        });
    }

    // Broad forged bands with rolled edges and a narrow binding on each rim.
    let band = (0.115 * h).min(0.31 * r);
    for t in [0.17, 0.83] {
        let z = h * t;
        let low = bulge(t - 0.5 * band / h);
        let high = bulge(t + 0.5 * band / h);
        lathe(
            g,
            Mat::Iron,
            1.18,
            at + axis * z,
            axis,
            &[
                (low - 0.03 * r, -0.5 * band),
                (low + 0.055 * r, -0.42 * band),
                (high + 0.055 * r, 0.42 * band),
                (high - 0.03 * r, 0.5 * band),
            ],
            32,
        );
    }
    for (end, inward, fill) in [(at + axis * h, -axis, top), (at, axis, Mat::Plank)] {
        let inset = (r * 0.12).min(h * 0.08);
        lathe(
            g,
            Mat::Iron,
            1.02,
            end,
            inward,
            &[
                (0.78 * r, inset),
                (0.78 * r, 0.),
                (0.89 * r, 0.),
                (0.91 * r, inset * 0.65),
                (0.84 * r, inset),
            ],
            32,
        );
        disc(g, fill, 1., end + inward * inset, -inward, r * 0.80, 32);
    }
}

/// A full flour sack sitting at `at`: a slumped, lumpy body, the neck gathered and tied with
/// cord, the cloth above the tie flaring into a ruffle.
pub fn sack(g: &mut Geo, rng: &mut Rng, at: Vec3, r: f32, h: f32) {
    let profile = [
        (0.0, 0.0),
        (r * 0.95, 0.02),
        (r * 1.06, h * 0.12),
        (r * 1.0, h * 0.3),
        (r * 0.84, h * 0.5),
        (r * 0.58, h * 0.68),
        (r * 0.3, h * 0.79),
        (r * 0.28, h * 0.84),
        (r * 0.52, h * 0.9),
        (r * 0.68, h * 0.97),
        (r * 0.5, h * 1.0),
        (0.0, h * 0.94),
    ];
    let lean = vec3(rng.range(-0.08, 0.08), rng.range(-0.08, 0.08), 1.0);
    let first = g.vertices.len();
    lathe(g, Mat::Sack, jitter(rng, 0.04), at, lean, &profile, 18);
    // Lumps: push the cloth in and out round the sack, more on the belly than at the neck.
    let (k, phase) = (rng.range(2.5, 3.5).round(), rng.range(0.0, TAU));
    for v in &mut g.vertices[first..] {
        let d = v.position - at;
        let a = d.y.atan2(d.x);
        let belly = (1.0 - ((d.z / h) - 0.35).abs() * 2.0).clamp(0.0, 1.0);
        let gather = (1.0 - ((d.z / h) - 0.93).abs() * 9.0).clamp(0.0, 1.0);
        let s = 1.0 + 0.1 * belly * (a * k + phase).sin() + 0.22 * gather * (a * 9.0 + phase).sin();
        // Slumped: the top sags to one side.
        let sag = (d.z / h).powi(2) * 0.18 * r;
        // The leaning base settles flat on the ground.
        v.position = at
            + vec3(
                d.x * s + sag * phase.cos(),
                d.y * s + sag * phase.sin(),
                d.z.max(0.0),
            );
    }
    let neck = at
        + lean.normalize() * h * 0.79
        + vec3(phase.cos(), phase.sin(), 0.0) * (0.79f32.powi(2) * 0.18 * r);
    lathe(
        g,
        Mat::Bark,
        1.0,
        neck,
        lean,
        &[(r * 0.34, 0.0), (r * 0.34, h * 0.06)],
        12,
    );
}

/// A loaf lying along `dir` (horizontal).
pub fn loaf(g: &mut Geo, rng: &mut Rng, mat: Mat, at: Vec3, dir: Vec3, len: f32, r: f32) {
    let profile: Vec<(f32, f32)> = (0..=6)
        .map(|i| {
            let t = i as f32 / 6.0;
            (r * (t * PI).sin().max(0.0).powf(0.6), len * t)
        })
        .collect();
    let start = at - dir.normalize() * len * 0.5 + Vec3::Z * r * 0.75;
    // Squash: build it round, then flatten its underside by sinking it.
    lathe_arc(
        g,
        mat,
        jitter(rng, 0.06),
        start,
        dir,
        &profile,
        10,
        0.0,
        TAU,
    );
}

/// A shallow wicker basket at `at` heaped with loaves.
pub fn bread_basket(g: &mut Geo, rng: &mut Rng, at: Vec3, r: f32) {
    let h = r * 0.85;
    // Woven sides in bands, a thick rolled rim.
    let bands = 4;
    for b in 0..bands {
        let (t0, t1) = (b as f32 / bands as f32, (b + 1) as f32 / bands as f32);
        let rad = |t: f32| r * (0.8 + 0.18 * t);
        lathe(
            g,
            Mat::Wicker,
            if b % 2 == 0 { 1.0 } else { 0.88 },
            at,
            Vec3::Z,
            &[
                (rad(t0) + 0.04, h * t0),
                (rad((t0 + t1) * 0.5) + 0.07, h * (t0 + t1) * 0.5),
                (rad(t1) + 0.04, h * t1),
            ],
            18,
        );
    }
    lathe(
        g,
        Mat::Wicker,
        1.05,
        at,
        Vec3::Z,
        &[
            (r * 0.86, h - 0.05),
            (r * 1.06, h - 0.1),
            (r * 1.1, h + 0.05),
            (r * 0.98, h + 0.14),
            (r * 0.86, h + 0.05),
        ],
        18,
    );
    disc(
        g,
        Mat::Wicker,
        0.6,
        at + Vec3::Z * (h * 0.7),
        Vec3::Z,
        r * 0.9,
        18,
    );
    // Heaped loaves: a ring of them leaning out, two more on top.
    let ring = 6;
    for i in 0..ring {
        let a = i as f32 / ring as f32 * TAU + rng.range(-0.15, 0.15);
        let p = at + vec3(a.cos(), a.sin(), 0.0) * r * 0.5 + Vec3::Z * (h * 0.82);
        let dir = vec3(-a.sin(), a.cos(), rng.range(-0.1, 0.1)).normalize();
        loaf(g, rng, Mat::Bread, p, dir, r * 0.85, r * 0.28);
    }
    loaf(
        g,
        rng,
        Mat::Bread,
        at + vec3(0.1, -0.15, 0.0) * r + Vec3::Z * (h * 1.15),
        vec3(1.0, 0.4, 0.0).normalize(),
        r * 0.9,
        r * 0.3,
    );
    loaf(
        g,
        rng,
        Mat::Bread,
        at + vec3(-0.15, 0.25, 0.0) * r + Vec3::Z * (h * 1.1),
        vec3(-0.3, 1.0, 0.0).normalize(),
        r * 0.85,
        r * 0.28,
    );
}

/// Logs stacked lengthwise along `dir` (horizontal), `rows` high, `per_row` in the bottom row.
#[allow(clippy::too_many_arguments)]
pub fn woodpile(
    g: &mut Geo,
    rng: &mut Rng,
    at: Vec3,
    dir: Vec3,
    across: Vec3,
    len: f32,
    r: f32,
    per_row: usize,
    rows: usize,
) {
    for row in 0..rows {
        let n = per_row - row;
        for i in 0..n {
            let off = (i as f32 - (n as f32 - 1.0) * 0.5) * r * 2.0;
            let z = r + row as f32 * r * 1.72;
            let p = at + across * off + Vec3::Z * z + dir * rng.range(-0.15, 0.15);
            let rr = r * rng.range(0.88, 1.0);
            rod(
                g,
                Mat::Bark,
                Mat::Endgrain,
                jitter(rng, 0.06),
                p - dir * len * 0.5,
                p + dir * len * 0.5,
                rr,
                14,
            );
        }
    }
}

// ------------------------------------------------------------------ woodland and workshop

/// A wall band of upright boards nailed over a dark core, with holes: the plank walls of the
/// woodland trades. Boards are about a unit wide on one grid along the wall, so they line up
/// across an opening.
pub fn boards(
    g: &mut Geo,
    rng: &mut Rng,
    f: &Frame,
    len: f32,
    z: (f32, f32),
    holes: &[Hole],
    mat: Mat,
) {
    g.one_part(|g| {
        for (u, zz) in solid(len, z.0, z.1, holes) {
            f.boxed(g, Mat::DarkWood, 0.7, u, zz, (-WALL, -0.12), 0.0);
        }
    });
    let n = (len / 0.95).round().max(1.0) as usize;
    let bw = len / n as f32;
    let shades: Vec<f32> = (0..n).map(|_| jitter(rng, 0.1)).collect();
    let proud: Vec<f32> = (0..n).map(|_| rng.range(0.0, 0.07)).collect();
    for ((u0, u1), zz) in solid(len, z.0, z.1, holes) {
        for i in 0..n {
            let (a, b) = ((i as f32 * bw).max(u0), ((i + 1) as f32 * bw).min(u1));
            if b - a < 0.12 {
                continue;
            }
            f.boxed(
                g,
                mat,
                shades[i],
                (a + 0.04, b - 0.04),
                zz,
                (-0.14, proud[i]),
                0.07,
            );
        }
    }
}

/// A square oak post standing on a dressed stone pad, from the ground to `h`.
pub fn post(g: &mut Geo, rng: &mut Rng, at: Vec3, h: f32, w: f32) {
    let p = w * 0.75 + 0.2;
    block(
        g,
        Mat::Limestone,
        jitter(rng, 0.06),
        at - vec3(p, p, 0.0),
        at + vec3(p, p, 0.55),
        BEVEL * 1.5,
    );
    block(
        g,
        Mat::Oak,
        jitter(rng, 0.05),
        at + vec3(-w * 0.5, -w * 0.5, 0.55),
        at + vec3(w * 0.5, w * 0.5, h),
        BEVEL,
    );
}

/// A log from `a` to `b`: bark round, fresh end grain at both ends.
pub fn log(g: &mut Geo, rng: &mut Rng, a: Vec3, b: Vec3, r: f32) {
    rod(g, Mat::Bark, Mat::Endgrain, jitter(rng, 0.06), a, b, r, 14);
}

/// One broad pointed leaf from `base` along `dir`, `len` long and `w` wide, folded up along its
/// midrib so the two halves catch the light differently.
pub fn leaf(g: &mut Geo, shade: f32, base: Vec3, dir: Vec3, len: f32, w: f32) {
    leaf_in(g, Mat::Leaf, shade, base, dir, len, w);
}

/// A [`leaf`] of `mat`: an oak's leaves, a pine's sprays of needles, a blade of grain.
pub fn leaf_in(g: &mut Geo, mat: Mat, shade: f32, base: Vec3, dir: Vec3, len: f32, w: f32) {
    g.next_part();
    let d = dir.normalize();
    let s = d.cross(Vec3::Z).try_normalize().unwrap_or(Vec3::X);
    let up = s.cross(d).normalize();
    let tip = base + d * len;
    let mid = base + d * len * 0.45 + up * w * 0.18;
    let (l, r) = (
        base + d * len * 0.42 + s * w * 0.5,
        base + d * len * 0.42 - s * w * 0.5,
    );
    let under = base + d * len * 0.45 - up * w * 0.05;
    let mut tri = |p: [Vec3; 3], toward: Vec3, k: f32| {
        let mut n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let p = if n.dot(toward) < 0.0 {
            n = -n;
            [p[0], p[2], p[1]]
        } else {
            p
        };
        let uv: Vec<Vec2> = p.iter().map(|q| vec2(q.x + q.z, q.y - q.z)).collect();
        g.face(mat, shade * k, n, &p, &uv);
    };
    tri([base, l, mid], up + s, 1.04);
    tri([mid, l, tip], up + s, 1.04);
    tri([base, mid, r], up - s, 0.92);
    tri([mid, tip, r], up - s, 0.92);
    tri([base, r, under], -up, 0.7);
    tri([base, under, l], -up, 0.7);
    tri([under, r, tip], -up, 0.7);
    tri([under, tip, l], -up, 0.7);
}

/// A young tree `h` tall: a straight stem with plump leaves in turned pairs up its upper
/// half and a tuft at the tip, as a nursery sapling grows.
pub fn sapling(g: &mut Geo, rng: &mut Rng, at: Vec3, h: f32) {
    let top = at + vec3(rng.range(-0.08, 0.08), rng.range(-0.08, 0.08), h * 0.86);
    rod(g, Mat::Bark, Mat::Bark, 1.0, at, top, 0.13, 6);
    let tiers = 4;
    let mut a = rng.range(0.0, TAU);
    for i in 0..tiers {
        let t = i as f32 / (tiers - 1) as f32;
        let z = at + (top - at) * (0.5 + 0.42 * t);
        let len = h * (0.37 - 0.09 * t);
        for side in [-1.0f32, 1.0] {
            let out = vec3(a.cos(), a.sin(), 0.0) * side;
            let shade = jitter(rng, 0.08);
            let rise = 0.55 + 0.25 * t;
            // Held up to the light, the face turned to the sky.
            let face = Vec3::Z - out * rise * 0.6;
            broad_leaf(
                g,
                shade * 1.12,
                z,
                out + Vec3::Z * rise,
                face,
                len,
                len * 0.8,
            );
        }
        a += PI * 0.5 + rng.range(-0.35, 0.35);
    }
    for i in 0..3 {
        let b = a + i as f32 / 3.0 * TAU;
        let shade = jitter(rng, 0.08);
        let out = vec3(b.cos(), b.sin(), 0.0);
        broad_leaf(
            g,
            shade * 1.12,
            top,
            out * 0.45 + Vec3::Z,
            Vec3::Z * 0.45 - out,
            h * 0.24,
            h * 0.2,
        );
    }
}

/// A pine `h` tall at `at`, its lowest boughs reaching `r`: a short trunk under five tiers of
/// thick drooping boughs, as hunter.png paints it. Each bough swells to a rounded tip that hangs
/// clear of its neighbours, over a shaded underside.
pub fn pine(g: &mut Geo, rng: &mut Rng, at: Vec3, h: f32, r: f32) {
    rod(
        g,
        Mat::Bark,
        Mat::Bark,
        1.0,
        at,
        at + Vec3::Z * h * 0.3,
        r * 0.16,
        7,
    );
    // The boughs draw from a stream of their own, so the model's takes what it always did.
    let own = &mut own_stream(at);
    let tiers = 5;
    for i in 0..tiers {
        let t = i as f32 / (tiers - 1) as f32;
        let shade = jitter(rng, 0.05) * (0.84 + 0.2 * t);
        let turn = rng.range(0.0, TAU);
        let n = [9, 8, 7, 6, 5][i];
        let reach = r * (1.0 - 0.66 * t);
        let foot = at + Vec3::Z * h * (0.12 + 0.6 * t);
        let tall = h * (0.3 - 0.02 * t);
        for k in 0..n {
            let a = turn + (k as f32 + own.range(-0.1, 0.1)) / n as f32 * TAU;
            let far = reach * own.range(0.9, 1.0);
            let hang = tall * own.range(-0.03, 0.05);
            bough(
                g,
                jitter(own, 0.06) * shade,
                foot + Vec3::Z * hang,
                a,
                PI / n as f32,
                far,
                tall,
            );
        }
    }
}

/// One bough of a [`pine`]'s tier: a thick lobe from the trunk `tall` above `foot` down to its
/// rounded tip `reach` out at angle `a`, `half` (radians) to either side of its spine.
fn bough(g: &mut Geo, shade: f32, foot: Vec3, a: f32, half: f32, reach: f32, tall: f32) {
    // Along it: how far out, how high, how wide against its share of the ring, and its tone.
    const RUN: [(f32, f32, f32, f32); 5] = [
        (0.03, 1.0, 1.0, 0.62),
        (0.34, 0.56, 1.06, 0.78),
        (0.66, 0.24, 1.0, 0.94),
        (0.9, 0.07, 0.74, 1.12),
        (1.0, 0.0, 0.3, 1.2),
    ];
    let spot = |i: usize, side: f32| {
        let (out, up, wide, _) = RUN[i];
        let turn = a + side * half * wide;
        // The spine stands above the bough's edges, more towards the tip.
        let crest = if side == 0.0 { reach * 0.1 * out } else { 0.0 };
        foot + vec3(turn.cos(), turn.sin(), 0.0) * reach * out + Vec3::Z * (tall * up + crest)
    };
    let drop = Vec3::Z * reach * 0.14;
    let outward = vec3(a.cos(), a.sin(), 0.35);
    g.next_part();
    let mut put = |tone: f32, p: &[Vec3], toward: Vec3| {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let mut p = p.to_vec();
        let n = if n.dot(toward) < 0.0 {
            p.reverse();
            -n
        } else {
            n
        };
        g.face(Mat::Pine, shade * tone, n, &p, &vec![Vec2::ZERO; p.len()]);
    };
    for i in 0..RUN.len() - 1 {
        let tone = (RUN[i].3 + RUN[i + 1].3) * 0.5;
        for side in [-1.0f32, 1.0] {
            let lit = tone * if side > 0.0 { 1.04 } else { 0.96 };
            put(
                lit,
                &[
                    spot(i, 0.0),
                    spot(i, side),
                    spot(i + 1, side),
                    spot(i + 1, 0.0),
                ],
                outward,
            );
            // The bough's thickness below its edge.
            if i > 0 {
                let turn = a + side * PI * 0.5;
                let (p, q) = (spot(i, side), spot(i + 1, side));
                let away = vec3(turn.cos(), turn.sin(), 0.0) + outward * 0.3;
                put(tone * 0.7, &[p, q, q - drop, p - drop], away);
            }
        }
    }
    let tip = RUN.len() - 1;
    let (l, m, e) = (spot(tip, -1.0), spot(tip, 0.0), spot(tip, 1.0));
    put(1.0, &[l, m, e, e - drop, l - drop], outward);
    let mut under = vec![foot + Vec3::Z * tall * 0.12];
    under.extend((1..=tip).map(|i| spot(i, -1.0) - drop));
    under.extend((1..=tip).rev().map(|i| spot(i, 1.0) - drop));
    for k in 1..under.len() - 1 {
        put(0.42, &[under[0], under[k], under[k + 1]], -Vec3::Z);
    }
}

/// A plank box of soil `w` square and `h` high at `at`, with a sapling `tree` tall in it.
pub fn planter(g: &mut Geo, rng: &mut Rng, at: Vec3, w: f32, h: f32, tree: f32) {
    let hw = w * 0.5;
    let t = 0.24;
    let rows = 2;
    for k in 0..rows {
        let (z0, z1) = (h * k as f32 / rows as f32, h * (k + 1) as f32 / rows as f32);
        for (o, a, b) in [
            (vec3(-hw, -hw, 0.0), Vec3::X * w, Vec3::Y * t),
            (vec3(-hw, hw - t, 0.0), Vec3::X * w, Vec3::Y * t),
            (
                vec3(-hw, -hw + t, 0.0),
                Vec3::X * t,
                Vec3::Y * (w - 2.0 * t),
            ),
            (
                vec3(hw - t, -hw + t, 0.0),
                Vec3::X * t,
                Vec3::Y * (w - 2.0 * t),
            ),
        ] {
            let shade = jitter(rng, 0.08);
            cuboid(
                g,
                Mat::Plank,
                shade,
                at + o + Vec3::Z * (z0 + 0.02),
                a,
                b,
                Vec3::Z * (z1 - z0 - 0.04),
                0.07,
            );
        }
    }
    block(
        g,
        Mat::Soil,
        1.0,
        at - vec3(hw - t, hw - t, 0.0),
        at + vec3(hw - t, hw - t, h - 0.15),
        0.0,
    );
    sapling(g, rng, at + Vec3::Z * (h - 0.15), tree);
}

/// A chopping block (a short round of trunk) at `at`, `r` across and `h` high, with an axe
/// left bitten into the middle of its top, the handle reaching out towards `lean` (horizontal).
pub fn chopping_block(g: &mut Geo, rng: &mut Rng, at: Vec3, r: f32, h: f32, lean: Vec3) {
    rod(
        g,
        Mat::Bark,
        Mat::Endgrain,
        jitter(rng, 0.05),
        at,
        at + Vec3::Z * h,
        r,
        12,
    );
    let lean = vec3(lean.x, lean.y, 0.0).normalize();
    axe(g, at + Vec3::Z * h - lean * r * 0.15, lean, 0.6);
}

/// An axe left where its last swing stopped: the edge of the blade bitten into the wood at
/// `bite` (a point on the surface), the handle reaching out towards `lean` (horizontal, unit)
/// and up at `rise` radians, square to the blade, as a swung axe sticks.
pub fn axe(g: &mut Geo, bite: Vec3, lean: Vec3, rise: f32) {
    let handle = lean * rise.cos() + Vec3::Z * rise.sin();
    // From the eye of the head down to its edge: square to the handle, into the wood.
    let down = lean * rise.sin() - Vec3::Z * rise.cos();
    let side = handle.cross(down).normalize();
    // The head: a steel wedge, thick and narrow at the eye, thin and flaring at the edge, which
    // is buried 0.5 deep so only its upper part shows above the wood.
    let (eye, edge) = (bite - down * 0.75, bite + down * 0.5);
    let corners = |c: Vec3, along: f32, thick: f32| {
        [
            c - handle * along - side * thick,
            c + handle * along - side * thick,
            c + handle * along + side * thick,
            c - handle * along + side * thick,
        ]
    };
    let back = corners(eye, 0.34, 0.19);
    let front = corners(edge, 0.6, 0.04);
    let mid = (eye + edge) * 0.5;
    g.next_part();
    let mut quad = |p: [Vec3; 4]| {
        let mut n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let centre = (p[0] + p[1] + p[2] + p[3]) * 0.25;
        let p = if n.dot(centre - mid) < 0.0 {
            n = -n;
            [p[0], p[3], p[2], p[1]]
        } else {
            p
        };
        let uv: Vec<Vec2> = p.iter().map(|q| vec2(q.dot(handle), q.dot(down))).collect();
        g.face(Mat::Steel, 1.0, n, &p, &uv);
    };
    quad(back);
    quad(front);
    for i in 0..4 {
        let j = (i + 1) % 4;
        quad([back[i], back[j], front[j], front[i]]);
    }
    // The handle through the eye, a short stub showing behind it, the long end reaching out.
    rod(
        g,
        Mat::Plank,
        Mat::Plank,
        0.95,
        eye - handle * 0.45,
        eye + handle * 2.7,
        0.15,
        8,
    );
}

/// A circular saw blade of radius `r` round `c`, turning about `axis`: a thin steel disc with
/// `teeth` hooked teeth, a darker ring and an iron hub. Returns its vertices (to turn them).
pub fn saw_blade(g: &mut Geo, c: Vec3, axis: Vec3, r: f32, teeth: usize) -> std::ops::Range<usize> {
    let first = g.vertices.len();
    let n = axis.normalize();
    let e1 = if n.z.abs() > 0.9 {
        Vec3::X
    } else {
        Vec3::Z.cross(n).normalize()
    };
    let e2 = n.cross(e1);
    let t = 0.1;
    let at = |a: f32, rr: f32, side: f32| c + (e1 * a.cos() + e2 * a.sin()) * rr + n * (t * side);
    let mut rim = Vec::new();
    for k in 0..teeth {
        let a = k as f32 / teeth as f32 * TAU;
        let da = TAU / teeth as f32;
        rim.push((a, r));
        rim.push((a + da * 0.72, r + 0.34));
        rim.push((a + da * 0.78, r));
    }
    let m = rim.len();
    g.one_part(|g| {
        for side in [-1.0f32, 1.0] {
            for i in 0..m {
                let (a0, r0) = rim[i];
                let (a1, r1) = rim[(i + 1) % m];
                let pts = if side > 0.0 {
                    [c + n * t, at(a0, r0, side), at(a1, r1, side)]
                } else {
                    [c - n * t, at(a1, r1, side), at(a0, r0, side)]
                };
                g.face(
                    Mat::Steel,
                    1.0,
                    n * side,
                    &pts,
                    &[vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0)],
                );
            }
        }
        for i in 0..m {
            let (a0, r0) = rim[i];
            let (a1, r1) = rim[(i + 1) % m];
            let p = [
                at(a0, r0, -1.0),
                at(a1, r1, -1.0),
                at(a1, r1, 1.0),
                at(a0, r0, 1.0),
            ];
            let out = (p[1] - p[0]).cross(n).normalize_or_zero();
            g.face(Mat::Steel, 0.85, out, &p, &[vec2(0.0, 0.0); 4]);
        }
    });
    // A darker ring halfway out (closed on both faces) and the round hub. Both repeat every tooth (their segments divide
    // the tooth pitch), so a spin that loops after one tooth never shows a jump.
    lathe(
        g,
        Mat::Iron,
        0.95,
        c - n * (t + 0.02),
        n,
        &[
            (r * 0.66, 0.0),
            (r * 0.66, 2.0 * t + 0.04),
            (r * 0.52, 2.0 * t + 0.04),
            (r * 0.52, 0.0),
            (r * 0.66, 0.0),
        ],
        teeth * 2,
    );
    lathe(
        g,
        Mat::Iron,
        1.0,
        c - n * 0.35,
        n,
        &[(0.0, 0.0), (0.5, 0.0), (0.5, 0.7), (0.0, 0.7)],
        teeth,
    );
    first..g.vertices.len()
}

/// A trestle bench: a thick plank top `len` along `dir` and `w` across, `h` high on four splayed
/// legs.
pub fn bench(g: &mut Geo, rng: &mut Rng, at: Vec3, dir: Vec3, len: f32, w: f32, h: f32) {
    let d = vec3(dir.x, dir.y, 0.0).normalize();
    let s = Vec3::Z.cross(d);
    let top = 0.42;
    cuboid(
        g,
        Mat::Oak,
        jitter(rng, 0.05),
        at - d * len * 0.5 - s * w * 0.5 + Vec3::Z * (h - top),
        d * len,
        s * w,
        Vec3::Z * top,
        BEVEL,
    );
    for (a, b) in [(-1.0f32, -1.0f32), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
        let head = at + d * a * (len * 0.5 - 0.6) + s * b * (w * 0.5 - 0.35) + Vec3::Z * (h - top);
        let foot = vec3(head.x, head.y, at.z) + d * a * 0.25 + s * b * 0.3;
        strut(g, Mat::Oak, foot, head, s * b, 0.4);
    }
}

/// Sawn planks stacked `rows` high at `at`, each about `len` long along `dir`, `per_row` side
/// by side.
pub fn plank_stack(
    g: &mut Geo,
    rng: &mut Rng,
    at: Vec3,
    dir: Vec3,
    len: f32,
    per_row: usize,
    rows: usize,
) {
    let d = vec3(dir.x, dir.y, 0.0).normalize();
    let s = Vec3::Z.cross(d);
    let (pw, pt) = (1.0, 0.42);
    for row in 0..rows {
        // Square courses, each board a little off line, as a stack is built by hand.
        let n = per_row;
        for i in 0..n {
            let off = (i as f32 - (n as f32 - 1.0) * 0.5) * (pw + 0.06);
            let l = len - row as f32 * 0.2 + rng.range(-0.15, 0.15);
            let o = at - d * (l * 0.5)
                + d * rng.range(-0.12, 0.12)
                + s * (off - pw * 0.5)
                + Vec3::Z * (row as f32 * pt);
            let shade = jitter(rng, 0.1) * 1.05;
            cuboid(
                g,
                Mat::Plank,
                shade,
                o,
                d * l,
                s * pw,
                Vec3::Z * (pt - 0.02),
                0.08,
            );
        }
    }
}

/// An anvil on a stump at `at`, its horn pointing along `dir`.
pub fn anvil(g: &mut Geo, rng: &mut Rng, at: Vec3, dir: Vec3) {
    let d = vec3(dir.x, dir.y, 0.0).normalize();
    let s = Vec3::Z.cross(d);
    let stump = 1.6;
    rod(
        g,
        Mat::Bark,
        Mat::Endgrain,
        jitter(rng, 0.05),
        at,
        at + Vec3::Z * stump,
        1.3,
        12,
    );
    let z = at + Vec3::Z * stump;
    // Foot, waist, face, then the horn tapering out in front: big enough to read at a glance.
    let k = 1.35;
    cuboid(
        g,
        Mat::Iron,
        0.95,
        z - (d * 0.8 + s * 0.6) * k,
        d * 1.6 * k,
        s * 1.2 * k,
        Vec3::Z * 0.32 * k,
        0.07,
    );
    cuboid(
        g,
        Mat::Iron,
        0.95,
        z - (d * 0.45 + s * 0.32) * k + Vec3::Z * 0.32 * k,
        d * 0.9 * k,
        s * 0.64 * k,
        Vec3::Z * 0.45 * k,
        0.05,
    );
    cuboid(
        g,
        Mat::Iron,
        1.1,
        z - (d * 1.0 + s * 0.48) * k + Vec3::Z * 0.77 * k,
        d * 2.0 * k,
        s * 0.96 * k,
        Vec3::Z * 0.48 * k,
        0.08,
    );
    lathe(
        g,
        Mat::Iron,
        1.1,
        z + (d * 1.0 + Vec3::Z * 1.01) * k,
        d,
        &[
            (0.0, 0.0),
            (0.3 * k, 0.0),
            (0.2 * k, 0.55 * k),
            (0.06 * k, 0.95 * k),
            (0.0, k),
        ],
        10,
    );
}

/// A grindstone at `at`: a stone wheel `r` across on an iron axle along `axis` (horizontal), in
/// an oak frame, with a crank and a trough of water under the wheel.
pub fn grindstone(g: &mut Geo, rng: &mut Rng, at: Vec3, axis: Vec3, r: f32) {
    let a = vec3(axis.x, axis.y, 0.0).normalize();
    let s = Vec3::Z.cross(a);
    let hub = at + Vec3::Z * (r + 0.75);
    let w = 0.6;
    // Trough under the wheel, with water in it.
    cuboid(
        g,
        Mat::Plank,
        jitter(rng, 0.06),
        at - s * (r * 0.8) - a * 0.65,
        s * (r * 1.6),
        a * 1.3,
        Vec3::Z * 0.6,
        0.06,
    );
    cuboid(
        g,
        Mat::Water,
        1.0,
        at - s * (r * 0.8 - 0.15) - a * 0.5 + Vec3::Z * 0.45,
        s * (r * 1.6 - 0.3),
        a * 1.0,
        Vec3::Z * 0.17,
        0.0,
    );
    // The wheel: a thick stone disc with a rounded rim.
    let shade = jitter(rng, 0.05) * 0.92;
    lathe(
        g,
        Mat::Limestone,
        shade,
        hub - a * (w * 0.5),
        a,
        &[
            (0.0, 0.0),
            (r - 0.1, 0.0),
            (r, 0.1),
            (r, w - 0.1),
            (r - 0.1, w),
            (0.0, w),
        ],
        22,
    );
    // Either face: a shallow ring cut round the bed, and the iron washer on the axle.
    for side in [-1.0f32, 1.0] {
        let face = hub + a * side * (w * 0.5);
        for (mat, tone, r0, r1, proud) in [
            (Mat::Limestone, shade * 0.74, r * 0.72, r * 0.78, 0.015),
            (Mat::Iron, 1.25, 0.0, r * 0.2, 0.09),
        ] {
            lathe(
                g,
                mat,
                tone,
                face,
                a * side,
                &[(r1 + 0.02, 0.0), (r1, proud), (r0, proud), (r0, 0.0)],
                20,
            );
        }
    }
    // The rim is worn darker and wet where the blades are held.
    lathe(
        g,
        Mat::Limestone,
        shade * 0.8,
        hub - a * (w * 0.24),
        a,
        &[
            (r - 0.01, 0.0),
            (r + 0.012, 0.03),
            (r + 0.012, w * 0.48 - 0.03),
            (r - 0.01, w * 0.48),
        ],
        22,
    );
    // Frame: an A-trestle either side, the axle and a crank.
    for side in [-1.0f32, 1.0] {
        let foot = at + a * side * (w * 0.5 + 0.45) + Vec3::Z * 0.18;
        for t in [-1.0f32, 1.0] {
            strut(
                g,
                Mat::Oak,
                foot + s * t * (r * 0.85),
                hub + a * side * (w * 0.5 + 0.45) - Vec3::Z * 0.1,
                a * side,
                0.34,
            );
        }
    }
    rod(
        g,
        Mat::Iron,
        Mat::Iron,
        1.0,
        hub - a * (w * 0.5 + 0.8),
        hub + a * (w * 0.5 + 1.1),
        0.13,
        6,
    );
    let crank = hub + a * (w * 0.5 + 1.0);
    cuboid(
        g,
        Mat::Iron,
        1.0,
        crank - s * 0.07 - a * 0.07,
        Vec3::Z * 0.85,
        s * 0.14,
        a * 0.14,
        0.0,
    );
    rod(
        g,
        Mat::DarkWood,
        Mat::DarkWood,
        1.0,
        crank + Vec3::Z * 0.8,
        crank + Vec3::Z * 0.8 + a * 0.65,
        0.11,
        6,
    );
}

/// A workbench against a wall: a thick plank top along `u` of `f`, `depth` out from the wall
/// and `h` high, on oak legs with a shelf.
pub fn workbench(g: &mut Geo, rng: &mut Rng, f: &Frame, u: (f32, f32), depth: f32, h: f32) {
    f.boxed(
        g,
        Mat::Oak,
        jitter(rng, 0.05),
        u,
        (h - 0.45, h),
        (0.0, depth),
        BEVEL,
    );
    for uu in [u.0 + 0.1, u.1 - 0.52] {
        for d in [0.15, depth - 0.55] {
            f.boxed(
                g,
                Mat::Oak,
                0.9,
                (uu, uu + 0.42),
                (0.0, h - 0.45),
                (d, d + 0.4),
                0.05,
            );
        }
    }
    f.boxed(
        g,
        Mat::Plank,
        0.85,
        (u.0 + 0.1, u.1 - 0.1),
        (0.7, 0.98),
        (0.15, depth - 0.15),
        0.05,
    );
}

/// A hammer, its handle from `a` along `dir` (`len` long), its head across `side`.
pub fn hammer(g: &mut Geo, a: Vec3, dir: Vec3, side: Vec3, len: f32) {
    let d = dir.normalize();
    let s = side.normalize();
    let t = d.cross(s).normalize();
    rod(g, Mat::Plank, Mat::Plank, 0.95, a, a + d * len, 0.11, 6);
    let head = a + d * (len - 0.1);
    cuboid(
        g,
        Mat::Steel,
        0.8,
        head - s * 0.5 - d * 0.22 - t * 0.22,
        s * 1.0,
        d * 0.46,
        t * 0.44,
        0.06,
    );
}

/// Tools hanging from a peg rail on a wall: hammers, a hand saw and tongs, along `u` of `f`,
/// the rail at height `z`.
pub fn hanging_tools(g: &mut Geo, rng: &mut Rng, f: &Frame, u: (f32, f32), z: f32) {
    f.boxed(g, Mat::Oak, 0.9, u, (z, z + 0.34), (0.0, 0.22), 0.05);
    let n = ((u.1 - u.0) / 1.0).floor().max(1.0) as usize;
    for i in 0..n {
        let x = u.0 + (i as f32 + 0.5) * (u.1 - u.0) / n as f32;
        let peg = f.at(x, z - 0.05, 0.34);
        match i % 4 {
            0 | 2 => {
                let len = 1.6 + rng.range(0.0, 0.3);
                hammer(g, peg - Vec3::Z * len, Vec3::Z, f.u, len);
            }
            1 => {
                // A hand saw: a steel blade tapering down from its wooden grip.
                let top = peg - Vec3::Z * 0.1;
                cuboid(
                    g,
                    Mat::Plank,
                    0.95,
                    top - f.u * 0.3 - Vec3::Z * 0.55 - f.n * 0.1,
                    f.u * 0.6,
                    Vec3::Z * 0.55,
                    f.n * 0.2,
                    0.05,
                );
                g.next_part();
                let b = [
                    top - f.u * 0.24 - Vec3::Z * 0.55,
                    top + f.u * 0.24 - Vec3::Z * 0.55,
                    top + f.u * 0.14 - Vec3::Z * 2.4,
                    top - f.u * 0.24 - Vec3::Z * 2.4,
                ];
                for (side, off) in [(1.0f32, 0.04f32), (-1.0, -0.02)] {
                    let p: Vec<Vec3> = b.iter().map(|p| *p + f.n * off).collect();
                    g.face(Mat::Steel, 1.0, f.n * side, &p, &[vec2(0.0, 0.0); 4]);
                }
            }
            _ => {
                // Tongs: two iron arms crossed at the rivet.
                let a = peg - Vec3::Z * 0.1;
                rod(
                    g,
                    Mat::Iron,
                    Mat::Iron,
                    1.0,
                    a + f.u * 0.22,
                    a - f.u * 0.28 - Vec3::Z * 2.1,
                    0.08,
                    5,
                );
                rod(
                    g,
                    Mat::Iron,
                    Mat::Iron,
                    1.0,
                    a - f.u * 0.22,
                    a + f.u * 0.28 - Vec3::Z * 2.1,
                    0.08,
                    5,
                );
            }
        }
    }
}

/// A lantern hanging from an iron bracket at `at` on a wall facing `out`: an iron cage round a
/// glowing flame. Returns the flame (for the glow emitter).
pub fn lantern(g: &mut Geo, at: Vec3, out: Vec3) -> Vec3 {
    let o = vec3(out.x, out.y, 0.0).normalize();
    let hang = at + o * 0.9;
    rod(g, Mat::Iron, Mat::Iron, 1.0, at, hang, 0.07, 5);
    let c = hang - Vec3::Z * 1.0;
    block(
        g,
        Mat::Lamp,
        1.0,
        c - vec3(0.32, 0.32, 0.42),
        c + vec3(0.32, 0.32, 0.42),
        0.0,
    );
    block(
        g,
        Mat::Iron,
        1.0,
        c + vec3(-0.42, -0.42, 0.42),
        c + vec3(0.42, 0.42, 0.62),
        0.05,
    );
    block(
        g,
        Mat::Iron,
        1.0,
        c + vec3(-0.38, -0.38, -0.58),
        c + vec3(0.38, 0.38, -0.42),
        0.04,
    );
    for (x, y) in [(-1.0f32, -1.0f32), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
        let p = c + vec3(x, y, 0.0) * 0.35;
        block(
            g,
            Mat::Iron,
            1.0,
            p - vec3(0.05, 0.05, 0.44),
            p + vec3(0.05, 0.05, 0.44),
            0.0,
        );
    }
    rod(
        g,
        Mat::Iron,
        Mat::Iron,
        1.0,
        c + Vec3::Z * 0.62,
        hang,
        0.05,
        4,
    );
    c
}

/// An open arched doorway (no door) at `u0`, `z0`, `w` wide and `h` to its crown, with jambs
/// and voussoirs of `mat`, into a dark recess `deep` into the building with a plank floor.
/// Leave [`arched_hole`] open in the wall; what is stored inside goes between the wall and
/// `deep`.
#[allow(clippy::too_many_arguments)]
pub fn arched_opening(
    g: &mut Geo,
    rng: &mut Rng,
    f: &Frame,
    u0: f32,
    z0: f32,
    w: f32,
    h: f32,
    deep: f32,
    mat: Mat,
) {
    let top = z0 + h;
    f.boxed(
        g,
        Mat::Void,
        1.0,
        (u0, u0 + w),
        (z0, top),
        (-deep - 0.1, -deep),
        0.0,
    );
    for (a, b) in [(u0 - 0.1, u0), (u0 + w, u0 + w + 0.1)] {
        f.boxed(
            g,
            Mat::DarkWood,
            0.6,
            (a, b),
            (z0, top),
            (-deep, -WALL),
            0.0,
        );
    }
    f.boxed(
        g,
        Mat::DarkWood,
        0.55,
        (u0, u0 + w),
        (top - 0.1, top),
        (-deep, -WALL),
        0.0,
    );
    f.boxed(
        g,
        Mat::Plank,
        0.7,
        (u0, u0 + w),
        (z0 - 0.1, z0),
        (-deep, 0.0),
        0.0,
    );
    super::ashlar::arch(
        g,
        rng,
        f,
        arched_hole(u0, z0, w, h),
        w,
        mat,
        super::ashlar::Arch::Wall(super::ashlar::Cut::Rough(WALL + 0.17)),
    );
}

// ------------------------------------------------------------------ yard, farm and mine

/// A rough field stone standing on the ground at `at` (its bottom centre): a box `size` turned
/// `turn` radians about the vertical and tipped a little, its edges well rounded.
pub fn stone(g: &mut Geo, rng: &mut Rng, mat: Mat, at: Vec3, size: Vec3, turn: f32) {
    let tip = vec3(rng.range(-0.05, 0.05), rng.range(-0.05, 0.05), 1.0).normalize();
    let a = vec3(turn.cos(), turn.sin(), 0.0);
    let a = (a - tip * a.dot(tip)).normalize();
    let b = tip.cross(a);
    // Lifted by as much as the tip lowers its corners, so it stays on the ground.
    let o = at - a * size.x * 0.5 - b * size.y * 0.5 + Vec3::Z * (size.x.max(size.y) * 0.05);
    let bevel = size.min_element() * 0.2;
    cuboid(
        g,
        mat,
        jitter(rng, 0.08),
        o,
        a * size.x,
        b * size.y,
        tip * size.z,
        bevel,
    );
}

/// Dressed stone for a quarry or a granite mine. Unlike a field stone, both
/// bearing faces are flat so a second course can sit directly on the first.
pub fn cut_stone(g: &mut Geo, rng: &mut Rng, at: Vec3, size: Vec3) {
    let dir = round(rng.range(-0.06, 0.06));
    let a = dir * size.x;
    let b = Vec3::Z.cross(dir) * size.y;
    cuboid(
        g,
        Mat::Rock,
        jitter(rng, 0.08),
        at - (a + b) * 0.5,
        a,
        b,
        Vec3::Z * size.z,
        size.min_element() * 0.12,
    );
}

/// One big block of an [`outcrop`]: its bottom centre, size, turn about the vertical and tip
/// off it, and whether its top is open to the sky (nothing laid on it).
#[derive(Clone, Copy)]
pub struct Boulder {
    pub at: Vec3,
    pub size: Vec3,
    pub turn: f32,
    pub tip: Vec2,
    pub open: bool,
}

impl Boulder {
    /// Its three edge directions (along its size).
    pub fn axes(&self) -> (Vec3, Vec3, Vec3) {
        let up = vec3(self.tip.x, self.tip.y, 1.0).normalize();
        let a = vec3(self.turn.cos(), self.turn.sin(), 0.0);
        let a = (a - up * a.dot(up)).normalize();
        (a, up.cross(a), up)
    }

    /// The middle of its top face.
    pub fn top(&self) -> Vec3 {
        let (_, _, up) = self.axes();
        self.at + up * self.size.z
    }

    /// Lays it in `mat` as broken rock, not a squared block: its corners cut back unevenly, each
    /// side broken into flat facets by a ring half way up, leaning in a little, the top tipped
    /// and rising to a blunt point, its edge worn back in a band between the sides' tone and the
    /// lighter top's, as the ruins' outcrops (`ruins::outcrop_rim`). One part.
    pub fn build(&self, g: &mut Geo, rng: &mut Rng, mat: Mat) {
        self.build_ledge(g, rng, mat, None, None);
    }

    /// Cut the side facing `dir` and both adjacent chamfers to fit the mineral.
    pub fn build_ledge(
        &self,
        g: &mut Geo,
        rng: &mut Rng,
        mat: Mat,
        vein: Option<(Vec3, Mat)>,
        moss: Option<Vec3>,
    ) {
        // One draw per rock, independent of how many facets or veins it has.
        let tone = jitter(rng, 0.11);
        let mut rng = Rng::new(
            (tone.to_bits() as u64)
                ^ ((self.at.x.to_bits() as u64) << 21)
                ^ ((self.at.y.to_bits() as u64) << 7)
                ^ self.at.z.to_bits() as u64,
        );
        let rng = &mut rng;
        let (a, b, up) = self.axes();
        let (hx, hy, h) = (self.size.x * 0.5, self.size.y * 0.5, self.size.z);
        let world = |p: Vec2, z: f32| {
            let mut q = self.at + a * p.x + b * p.y;
            // Ease the tilt out towards the foot of a ground-level slab. Even a low
            // slumped offcut sits flat without driving its waist through the soil.
            if self.at.z == 0.0 {
                q.z *= (z / h).min(1.0);
            }
            q + up * z
        };
        let small = hx.min(hy) * 2.0;
        let rough = small * 0.045;
        // The foot: a rectangle, each corner cut back by its own amount (a chamfer of 8 to 20 %
        // of the narrow side).
        let mut cut = || small * rng.range(0.08, 0.2);
        let (c0, c1, c2, c3) = (cut(), cut(), cut(), cut());
        let foot = [
            vec2(-hx + c0, -hy),
            vec2(hx - c1, -hy),
            vec2(hx, -hy + c1),
            vec2(hx, hy - c2),
            vec2(hx - c2, hy),
            vec2(-hx + c3, hy),
            vec2(-hx, hy - c3),
            vec2(-hx, -hy + c0),
        ];
        let n = foot.len();
        let slope = vec2(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)) * (h * 0.05 / hx.max(hy));
        let top = |p: Vec2| h * 0.97 + slope.dot(p);
        let ring = |rng: &mut Rng, f: f32| -> Vec<Vec2> {
            foot.iter()
                .map(|&p| {
                    p * (1.0 - BOULDER_TAPER * f)
                        + vec2(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)) * rough
                })
                .collect()
        };
        let mid_f = rng.range(0.4, 0.6);
        let r0 = foot.map(|p| world(p * 0.97, 0.0));
        let r1: Vec<Vec3> = ring(rng, mid_f)
            .into_iter()
            .map(|p| world(p, top(p) * mid_f + rng.range(-0.5, 0.5) * rough))
            .collect();
        let r2: Vec<Vec2> = ring(rng, 1.0);
        // The worn rim, deeper at one corner.
        let rim = small * 0.07;
        let chip = rng.range(0.0, n as f32) as usize;
        let depth: Vec<f32> = (0..n)
            .map(|i| {
                rim * if i == chip {
                    rng.range(1.6, 2.2)
                } else {
                    rng.range(0.6, 1.1)
                }
            })
            .collect();
        let outer: Vec<Vec3> = (0..n)
            .map(|i| world(r2[i], top(r2[i]) - depth[i] * 0.9))
            .collect();
        let inner2: Vec<Vec2> = (0..n)
            .map(|i| r2[i] - r2[i].normalize_or_zero() * depth[i])
            .collect();
        let inner: Vec<Vec3> = inner2.iter().map(|&p| world(p, top(p))).collect();
        let peak = inner2.iter().copied().sum::<Vec2>() / n as f32
            + vec2(rng.range(-0.2, 0.2) * hx, rng.range(-0.2, 0.2) * hy);
        let apex = world(peak, top(peak) + rough * rng.range(0.4, 1.2));
        let mid = self.at + up * (h * 0.45);
        let side = |dir: Vec3| {
            if a.dot(dir).abs() > b.dot(dir).abs() {
                if a.dot(dir) > 0.0 { 2 } else { 6 }
            } else if b.dot(dir) > 0.0 {
                4
            } else {
                0
            }
        };
        let seam = vein.map(|(dir, ore)| (side(dir), ore));
        let mut faces = Vec::new();
        for (lo, hi, rim) in [
            (&r0[..], &r1, false),
            (&r1, &outer, false),
            (&outer, &inner, true),
        ] {
            for i in 0..n {
                if !rim && seam.is_some_and(|(j, _)| (i + n + 1 - j) % n < 3) {
                    continue;
                }
                let k = (i + 1) % n;
                for t in [[lo[i], lo[k], hi[k]], [lo[i], hi[k], hi[i]]] {
                    let shade = if rim { 1.03 } else { 1.0 };
                    faces.push((t, mat, tone * shade * jitter(rng, 0.06)));
                }
            }
        }
        if let Some((j, ore)) = seam {
            let rings = [&r0[..], &r1, &outer];
            if ore == Mat::Coal {
                mineral_vein(&mut faces, rng, rings, j, (mat, tone), ore);
            } else {
                mineral_pockets(&mut faces, rng, rings, j, (mat, tone), ore);
            }
        }
        for i in 0..n {
            faces.push((
                [inner[i], inner[(i + 1) % n], apex],
                mat,
                tone * 1.06 * jitter(rng, 0.03),
            ));
        }
        // Slumped ledges can show their underside in the walk.
        if self.at.z > 0.0 {
            for i in 1..n - 1 {
                faces.push(([r0[0], r0[i + 1], r0[i]], mat, tone * 0.83));
            }
        }
        g.one_part(|g| {
            for &(t, material, shade) in &faces {
                let mut nrm = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                let centre = (t[0] + t[1] + t[2]) / 3.0;
                let t = if nrm.dot(centre - mid) < 0.0 {
                    nrm = -nrm;
                    [t[0], t[2], t[1]]
                } else {
                    t
                };
                let u = if a.dot(nrm).abs() > 0.9 { b } else { a };
                let v = nrm.cross(u).normalize_or_zero();
                let uv = t.map(|p| vec2(p.dot(u), p.dot(v)));
                g.face(material, shade, nrm, &t, &uv);
            }
        });
        if self.open
            && let Some(dir) = moss
        {
            let i = side(dir);
            ledge_moss(g, rng, [inner[i], inner[i + 1], apex]);
        }
    }
}

/// Cut through a side and its two chamfers, with broken stone between the pockets.
fn mineral_pockets(
    faces: &mut Vec<([Vec3; 3], Mat, f32)>,
    rng: &mut Rng,
    [foot, waist, rim]: [&[Vec3]; 3],
    edge: usize,
    (rock, tone): (Mat, f32),
    ore: Mat,
) {
    let gold = ore == Mat::Gold;
    let n = foot.len();
    let span = [(edge + n - 1) % n, edge, edge + 1, (edge + 2) % n];
    let mut bottom = span.map(|i| foot[i]);
    let mut top = span.map(|i| rim[i]);
    let mut ends = [waist[span[0]], waist[span[3]]];
    let normal = (bottom[2] - bottom[1])
        .cross(top[1] - bottom[1])
        .normalize();
    if rng.f() < 0.5 {
        bottom.reverse();
        top.reverse();
        ends.reverse();
    }
    let invert = rng.f() < 0.5;
    if invert {
        std::mem::swap(&mut bottom, &mut top);
    }

    // Each section runs from lip to lip. The two middle vertices form the
    // exposed facets. Rust sits below the surface, gold breaks the surface
    // a little higher up, clear of the shelf in front.
    let (width, centre, relief, slope) = if gold {
        (
            1.16,
            if invert { 0.42 } else { 0.58 },
            0.43,
            rng.range(-0.16, 0.11),
        )
    } else {
        let width = if rock == Mat::RustRock { 1.09 } else { 0.92 };
        (width, 0.5, -0.02, rng.range(-0.33, 0.22))
    };
    let mut section = |xs: [f32; 4], ys: [f32; 4], depths: [f32; 2]| -> [Vec3; 4] {
        std::array::from_fn(|i| {
            let mut u = xs[i];
            if u > 0.0 && u < 1.0 {
                u += rng.range(-0.022, 0.022);
            }
            let h = centre + (ys[i] - 0.5) * width + (u - 0.5) * slope + rng.range(-0.019, 0.019);
            let z = [0.0, depths[0], depths[1], 0.0][i];
            bottom[1].lerp(bottom[2], u).lerp(top[1].lerp(top[2], u), h) + normal * z
        })
    };
    // Across and up as fractions of the panel, relief in model units.
    let cuts = [
        section([0.; 4], [0.26, 0.38, 0.51, 0.61], [0.; 2]),
        section(
            [0.23, 0.18, 0.20, 0.19],
            [0.24, 0.33, 0.56, 0.65],
            [relief - 0.13, relief - 0.14],
        ),
        section(
            [0.42, 0.35, 0.44, 0.39],
            [0.20, 0.34, 0.52, 0.66],
            [relief * 0.68, relief],
        ),
        section(
            [0.60, 0.58, 0.61, 0.57],
            [0.28, 0.42, 0.60, 0.78],
            [-0.17, -0.17],
        ),
        section(
            [0.79, 0.75, 0.81, 0.79],
            [0.39, 0.49, 0.65, 0.73],
            [-0.10, relief * 0.44],
        ),
        section([1.; 4], [0.39, 0.50, 0.63, 0.74], [0.; 2]),
    ];

    // Keep every original perimeter edge whole. The lowest and highest
    // corners of the cut meet the full bottom and top edges respectively.
    let [l, r] = ends;
    for (row, [a, b, c, d]) in [(0, bottom), (3, top)] {
        let [p, q, s, t, u, v] = cuts.map(|col| col[row]);
        let (point, corner) = if row == 0 { (s, c) } else { (t, b) };
        for tri in [
            [a, b, l],
            [l, b, p],
            [p, b, q],
            [q, b, s],
            [point, b, c],
            [s, corner, t],
            [t, c, u],
            [u, c, v],
            [v, c, r],
            [r, c, d],
        ] {
            faces.push((tri, rock, tone * jitter(rng, 0.025)));
        }
    }

    // Cut the banks in the host stone. Give the small chip one darker
    // broken face of its own so it stays visible beside the larger pocket.
    let host = (rock, tone);
    let bank = (rock, tone * 0.93);
    let chip = if gold {
        (Mat::Sandstone, tone * 0.82)
    } else {
        (Mat::RustRock, tone * 0.88)
    };
    let dark = (ore, 0.80);
    let mid = (ore, 1.00);
    let light = (ore, 1.12);
    let glint = (ore, 1.26);
    let broad = rng.f() < 0.5;
    let mut face = |t, (mat, v)| {
        faces.push((t, mat, v * jitter(rng, 0.046)));
    };
    for (end, col) in [(l, cuts[0]), (r, cuts[5])] {
        for (pair, shade) in col.windows(2).zip([host, bank, host]) {
            face([end, pair[0], pair[1]], shade);
        }
    }

    // One pair of facets per interval up each section. Vary where the
    // stone interrupts the lode, keeping just one small face in full light.
    let edge = if gold { light } else { bank };
    let flank = if gold { mid } else { bank };
    let veins = if broad {
        [
            [[host, bank], [flank, edge], [host, bank]],
            [[bank, edge], [mid, light], [glint, bank]],
            [[bank, dark], [mid, dark], [bank, bank]],
            [[bank, host], [bank, flank], [bank, edge]],
            [[host, host], [light, chip], [bank, host]],
        ]
    } else {
        [
            [[bank, host], [flank, edge], [host, host]],
            [[bank, mid], [light, glint], [mid, bank]],
            [[host, bank], [dark, mid], [light, edge]],
            [[host, bank], [bank, flank], [bank, host]],
            [[bank, host], [chip, light], [edge, bank]],
        ]
    };
    for (pair, shades) in cuts.windows(2).zip(veins) {
        let (a, b) = (pair[0], pair[1]);
        for (i, [u, v]) in shades.into_iter().enumerate() {
            if a[i].distance_squared(b[i + 1]) < b[i].distance_squared(a[i + 1]) {
                face([a[i], b[i], b[i + 1]], u);
                face([a[i], b[i + 1], a[i + 1]], v);
            } else {
                face([a[i], b[i], a[i + 1]], u);
                face([b[i], b[i + 1], a[i + 1]], v);
            }
        }
    }
}

/// Split three contiguous rock panels around one tapering seam. The end points
/// are the original waist vertices, so the adjacent faces still meet exactly.
fn mineral_vein(
    faces: &mut Vec<([Vec3; 3], Mat, f32)>,
    rng: &mut Rng,
    [foot, waist, rim]: [&[Vec3]; 3],
    edge: usize,
    (rock, tone): (Mat, f32),
    ore: Mat,
) {
    let n = foot.len();
    let dip = rng.range(0.25, 0.59) * if rng.f() < 0.5 { -1.0 } else { 1.0 };
    let offset = rng.range(-0.25, 0.25);
    let branch = rng.range(2.0, 6.0) as usize;
    let width = rng.range(0.31, 0.62);
    let mut last: Option<[Vec3; 5]> = None;
    for k in 0..=8 {
        let i = (edge
            + match k {
                0 => n - 1,
                7 => 1,
                8 => 2,
                _ => 0,
            })
            % n;
        let j = (i + 1) % n;
        let t = if (2..7).contains(&k) {
            (k as f32 - 1.0 + rng.range(-0.38, 0.38)) / 6.0
        } else {
            0.0
        };
        let sample = |ring: &[Vec3]| ring[i].lerp(ring[j], t);
        let (base, mid, lip) = (sample(foot), sample(waist), sample(rim));
        let next = if k == 0 || k == 8 {
            [base, mid, mid, mid, lip]
        } else {
            let at = |u: f32| base.lerp(lip, 0.5 + 0.44 * u.clamp(-0.95, 0.95));
            let s = if k == 7 { 1.0 } else { t };
            let u = (dip * (2.0 * s - 1.0) + offset + rng.range(-0.12, 0.12)).clamp(-0.56, 0.56);
            let w = width * rng.range(0.43, 1.32) / base.distance(lip);
            let spur = if k == branch { 0.39 } else { 0.0 };
            // A narrow fork and a chipped ridge catching the light. The banks and
            // surrounding rock share vertices, with no underlying face to shine through.
            let normal = (foot[j] - foot[i]).cross(lip - base).normalize_or_zero();
            let ridge = at(u) + normal * rng.range(0.02, 0.13);
            [base, at(u - w - spur), ridge, at(u + w), lip]
        };
        if let Some(prev) = last {
            for (p, (mat, shade)) in [(rock, tone), (ore, 0.76), (ore, 1.02), (rock, tone)]
                .into_iter()
                .enumerate()
            {
                let [a, b, c, d] = [prev[p], next[p], next[p + 1], prev[p + 1]];
                let variation = if mat == rock { 0.025 } else { 0.12 };
                if b != c {
                    faces.push(([a, b, c], mat, shade * jitter(rng, variation)));
                }
                if a != d {
                    faces.push(([a, c, d], mat, shade * jitter(rng, variation)));
                }
            }
        }
        last = Some(next);
    }
}

/// Low clumps following a broken lip. Each is planted on the actual top triangle,
/// so a strongly tilted slab can't leave a patch hanging in space beside it.
fn ledge_moss(g: &mut Geo, rng: &mut Rng, [a, b, peak]: [Vec3; 3]) {
    let up = (b - a).cross(peak - a).normalize_or_zero();
    let width = a.distance(b).clamp(1.4, 2.6);
    let tone = rng.range(0.62, 0.75);
    for (t, inset, scale) in [
        (0.13, 0.25, 0.21),
        (0.39, 0.05, 0.30),
        (0.62, 0.33, 0.28),
        (0.83, 0.08, 0.18),
    ] {
        let at = a.lerp(b, t).lerp(peak, inset);
        let r = width * scale * jitter(rng, 0.16);
        lathe(
            g,
            Mat::Leaf,
            tone * jitter(rng, 0.12),
            at,
            up,
            &[
                (0.0, -r * 0.28),
                (r, -r * 0.02),
                (r * 0.83, r * 0.25),
                (0.0, r * 0.4),
            ],
            6,
        );
    }
}

/// How much a [`Boulder`]'s sides lean in, of its width, from its foot to its top.
const BOULDER_TAPER: f32 = 0.1;

/// A horizontal bed spans x, y and z. The last field gives one dressing per stone
/// along the longer horizontal axis, in increasing coordinate order. Each site
/// specifies its own cuts for the work and which faces carry mineral or moss.
type Bed<'a, T> = ([f32; 2], [f32; 2], [f32; 2], &'a [T]);

/// Split each bed into interlocking blocks. Break joints independently on every
/// course, keeping the big steps and the ends of the ledges where the artist put them.
pub fn outcrop<T: Copy>(rng: &mut Rng, beds: &[Bed<'_, T>]) -> Vec<(Boulder, T)> {
    const LAP: f32 = 0.26;
    let mut blocks = Vec::with_capacity(beds.iter().map(|(.., stones)| stones.len()).sum());
    for &([x0, x1], [y0, y1], [z0, z1], stones) in beds {
        let span = vec2(x1 - x0, y1 - y0);
        let along = usize::from(span.y > span.x);
        let across = 1 - along;
        let width = span[along] / stones.len() as f32;
        let mut start = 0.0;
        for (i, &dressing) in stones.iter().enumerate() {
            let last = i + 1 == stones.len();
            let end = if last {
                span[along]
            } else {
                (i as f32 + 1.0 + rng.range(-0.31, 0.31)) * width
            };
            // Sink neighbours into each other where their corners are chipped away.
            let mut lo = vec2(x0, y0);
            let mut hi = vec2(x1, y1);
            hi[along] = lo[along] + end + if last { 0.0 } else { LAP };
            lo[along] += start;
            start = end - LAP;
            lo[across] += rng.range(-0.32, 0.55);
            hi[across] += rng.range(-0.55, 0.32);
            let (bottom, tilt) = if z0 == 0.0 {
                (0.0, 0.3)
            } else {
                (z0 + rng.range(-0.27, 0.21), 1.0)
            };
            let b = Boulder {
                at: ((lo + hi) * 0.5).extend(bottom),
                size: (hi - lo).extend(z1 + rng.range(-0.34, 0.37) - bottom),
                turn: rng.range(-0.21, 0.21),
                tip: vec2(rng.range(-0.08, 0.08), rng.range(-0.08, 0.08)) * tilt,
                open: true,
            };
            blocks.push((b, dressing));
        }
    }
    // Test the top against higher courses. Ignore the small height offsets
    // between neighbours so they don't hide each other's moss.
    for i in 0..blocks.len() {
        let b = blocks[i].0;
        let t = b.top();
        blocks[i].0.open = !blocks.iter().any(|(o, _)| {
            if o.at.z <= b.at.z + 0.3 {
                return false;
            }
            let (x, y, up) = o.axes();
            let d = t - o.at;
            d.z < up.z * o.size.z
                && d.dot(x).abs() < 0.5 * o.size.x
                && d.dot(y).abs() < 0.5 * o.size.y
        });
    }
    blocks
}

/// A ball of `mat` round `c`, `r` across (squashed to `squash` of that in height).
pub fn ball(g: &mut Geo, mat: Mat, shade: f32, c: Vec3, r: f32, squash: f32) {
    let profile: Vec<(f32, f32)> = (0..=6)
        .map(|i| {
            let a = -FRAC_PI_2 + PI * i as f32 / 6.0;
            (r * a.cos(), r * squash * (1.0 + a.sin()))
        })
        .collect();
    lathe(
        g,
        mat,
        shade,
        c - Vec3::Z * (r * squash),
        Vec3::Z,
        &profile,
        10,
    );
}

/// A broad rounded leaf from `base` along `dir`, its face to `out`, creased along its midrib:
/// the leaf of a [`bush`] or a vine, blunter than [`leaf`].
pub fn broad_leaf(g: &mut Geo, shade: f32, base: Vec3, dir: Vec3, out: Vec3, len: f32, w: f32) {
    let d = dir.normalize();
    let s = d.cross(out).normalize_or_zero();
    let up = s.cross(d);
    let rib = |t: f32, lift: f32| base + d * len * t + up * w * lift;
    let side = |t: f32, k: f32| base + d * len * t + s * w * k;
    g.one_part(|g| {
        for k in [-1.0f32, 1.0] {
            // The half turned to the sun is a little paler than its fold.
            let tone = shade * if k > 0.0 { 1.05 } else { 0.92 };
            for p in [
                &[rib(0.0, 0.0), side(0.32, 0.46 * k), rib(0.36, 0.2)][..],
                &[
                    rib(0.36, 0.2),
                    side(0.32, 0.46 * k),
                    side(0.7, 0.4 * k),
                    rib(0.72, 0.16),
                ][..],
                &[rib(0.72, 0.16), side(0.7, 0.4 * k), rib(1.0, 0.0)][..],
            ] {
                let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                let mut p = p.to_vec();
                let n = if n.dot(up) < 0.0 {
                    p.reverse();
                    -n
                } else {
                    n
                };
                g.face(Mat::Leaf, tone, n, &p, &vec![Vec2::ZERO; p.len()]);
            }
        }
        let mut under = vec![
            rib(0.0, 0.0),
            side(0.32, 0.46),
            side(0.7, 0.4),
            rib(1.0, 0.0),
            side(0.7, -0.4),
            side(0.32, -0.46),
        ];
        let n = (under[1] - under[0]).cross(under[2] - under[0]);
        if n.dot(up) > 0.0 {
            under.reverse();
        }
        g.face(Mat::Leaf, shade * 0.6, -up, &under, &[Vec2::ZERO; 6]);
    });
}

/// A rounded bush at `at` (on the ground or a ledge), about `r` across: broad leaves shingled
/// over a dark heart, deep green at the foot and sunny on top, as the paintings tuck green
/// into the seams of rock and round the foot of walls.
pub fn bush(g: &mut Geo, rng: &mut Rng, at: Vec3, r: f32) {
    // As many draws as the clumps it once had, so what a model lays after it stays put.
    for _ in 0..52 {
        rng.f();
    }
    let rng = &mut own_stream(at);
    let high = r * 0.92;
    ball(g, Mat::Leaf, 0.48, at + Vec3::Z * r * 0.44, r * 0.68, 0.62);
    let n = 40;
    let turn = rng.range(0.0, TAU);
    let first = g.vertices.len();
    for i in 0..n {
        // From the foot up, so each row laps the one below.
        let t = (i as f32 + 0.5) / n as f32;
        let a = turn + i as f32 * 2.399_963 + rng.range(-0.15, 0.15);
        let flat = vec3(a.cos(), a.sin(), 0.0);
        let ring = (1.0 - t * t).sqrt();
        let out = (flat * ring + Vec3::Z * (t + 0.12)).normalize();
        // Lying down the dome with the tip lifted off it.
        let down = (flat * (t + 0.12) - Vec3::Z * ring).normalize();
        let dir = down * rng.range(0.6, 0.85) + out * rng.range(0.35, 0.6);
        let len = r * rng.range(0.44, 0.54);
        let base = at + flat * ring * r * 0.5 + Vec3::Z * (high * (0.24 + 0.58 * t));
        let tip = base.z + dir.normalize().z * len;
        // A leaf at the foot rests its tip on the ground.
        let base = base + Vec3::Z * (at.z + 0.04 - tip).max(0.0);
        broad_leaf(
            g,
            jitter(rng, 0.09) * (0.62 + 0.42 * t),
            base,
            dir,
            out,
            len,
            len * 0.95,
        );
    }
    // Leaves at the foot lie on the ground, never through it.
    for v in &mut g.vertices[first..] {
        v.position.z = v.position.z.max(at.z + 0.02);
    }
}

/// A cushion of moss on a rock top at `at`, about `r` across, spread along the edge that faces
/// `out` (flat, or zero for a patch on open ground) and spilling a little over it: a few broad,
/// low pads rather than [`bush`]'s ball of clumps, which on bare rock read as round heads.
pub fn moss(g: &mut Geo, rng: &mut Rng, at: Vec3, out: Vec3, r: f32) {
    let out = vec3(out.x, out.y, 0.0).normalize_or_zero();
    let along = if out == Vec3::ZERO {
        Vec3::X
    } else {
        vec3(-out.y, out.x, 0.0)
    };
    let across = if out == Vec3::ZERO { Vec3::Y } else { out };
    let tone = rng.range(0.62, 0.78);
    // On open ground a rounder patch, resting on the ground rather than sunk into it.
    let (reach, ground) = if out == Vec3::ZERO {
        (0.75, true)
    } else {
        (1.5, false)
    };
    for i in 0..7 {
        let u = (i as f32 / 6.0 - 0.5) * reach + rng.range(-0.15, 0.15);
        let v = rng.range(-0.35, 0.25);
        let k = rng.range(0.42, 0.56) * (1.0 - 0.35 * u.abs());
        let squash = rng.range(0.4, 0.5);
        let c = at
            + (along * u + across * v) * r
            + if ground {
                Vec3::Z * r * k * squash
            } else {
                Vec3::ZERO
            };
        ball(g, Mat::Leaf, tone * jitter(rng, 0.08), c, r * k, squash);
    }
    // A few pads hanging over the edge, a little down its face.
    if out != Vec3::ZERO {
        for _ in 0..rng.range(1.0, 3.99) as i32 {
            let u = rng.range(-0.5, 0.5);
            let c = at + along * u * r + out * r * 0.56 - Vec3::Z * r * rng.range(0.25, 0.45);
            ball(
                g,
                Mat::Leaf,
                tone * 0.9 * jitter(rng, 0.08),
                c,
                r * rng.range(0.26, 0.34),
                0.6,
            );
        }
    }
}

/// A low shrub of broad leaves round `at`, about `r` across.
pub fn shrub(g: &mut Geo, rng: &mut Rng, at: Vec3, r: f32) {
    let n = 11;
    for i in 0..n {
        let a = i as f32 * 2.399 + rng.range(-0.2, 0.2);
        let t = i as f32 / n as f32;
        let up = 0.35 + 0.9 * t;
        let dir = vec3(a.cos(), a.sin(), up);
        let base = at + vec3(a.cos(), a.sin(), 0.0) * r * 0.15 + Vec3::Z * (0.25 + r * 0.25 * t);
        let len = r * (1.0 - 0.35 * t);
        leaf(
            g,
            jitter(rng, 0.1) * (0.85 + 0.2 * t),
            base,
            dir,
            len,
            len * 0.62,
        );
    }
}

/// A post-and-rail fence from `a` to `b` (on the ground), `h` tall: square posts about every
/// 2.2 units with flat tops, and two plank rails.
pub fn fence(g: &mut Geo, rng: &mut Rng, a: Vec3, b: Vec3, h: f32) {
    let d = b - a;
    let len = d.length();
    let u = d / len;
    let s = Vec3::Z.cross(u);
    let n = (len / 2.2).round().max(1.0) as usize;
    let pw = 0.42;
    for i in 0..=n {
        let p = a + d * (i as f32 / n as f32);
        let ph = h + rng.range(-0.1, 0.12);
        cuboid(
            g,
            Mat::Oak,
            jitter(rng, 0.07),
            p - (u + s) * pw * 0.5,
            u * pw,
            s * pw,
            Vec3::Z * ph,
            0.08,
        );
    }
    for z in [h * 0.38, h * 0.78] {
        let k = rng.range(-0.04, 0.04);
        cuboid(
            g,
            Mat::Plank,
            jitter(rng, 0.06),
            a + s * (pw * 0.5) + Vec3::Z * (z + k) - u * 0.15,
            u * (len + 0.3),
            s * 0.16,
            Vec3::Z * 0.36,
            0.05,
        );
    }
}

/// A plank crate `w` on a side, sitting at `at` (bottom centre), turned to `dir`: boards
/// framed at the edges, a diagonal brace across each side.
pub fn crate_box(g: &mut Geo, rng: &mut Rng, at: Vec3, dir: Vec3, w: f32) {
    let a = vec3(dir.x, dir.y, 0.0).normalize();
    let b = Vec3::Z.cross(a);
    let o = at - (a + b) * (w * 0.5);
    cuboid(
        g,
        Mat::Plank,
        jitter(rng, 0.07),
        o + (a + b) * 0.08,
        a * (w - 0.16),
        b * (w - 0.16),
        Vec3::Z * (w - 0.04),
        0.04,
    );
    let t = 0.3;
    let shade = jitter(rng, 0.05) * 0.92;
    // Corner posts and rims top and bottom.
    for (p, q) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        let c = o + a * (p * (w - t)) + b * (q * (w - t));
        cuboid(g, Mat::Oak, shade, c, a * t, b * t, Vec3::Z * w, 0.05);
    }
    for z in [0.0, w - t] {
        for (start, along, side) in [
            (o, a, b),
            (o + b * (w - t), a, b),
            (o, b, a),
            (o + a * (w - t), b, a),
        ] {
            cuboid(
                g,
                Mat::Oak,
                shade,
                start + Vec3::Z * z + along * t,
                along * (w - 2.0 * t),
                side * t,
                Vec3::Z * t,
                0.05,
            );
        }
    }
    // A brace across each side, standing proud of the boards.
    for (start, along, out) in [(o, a, -b), (o + b * w, a, b), (o, b, -a), (o + a * w, b, a)] {
        let p0 = start + along * t + Vec3::Z * t + out * 0.04;
        let p1 = start + along * (w - t) + Vec3::Z * (w - t) + out * 0.04;
        strut(g, Mat::Oak, p0, p1, out, 0.26);
    }
}

/// A bale of hay or straw `size` (along `dir`, across, up) at `at` (bottom centre), tied with
/// two cords.
pub fn hay_bale(g: &mut Geo, rng: &mut Rng, at: Vec3, dir: Vec3, size: Vec3) {
    let a = vec3(dir.x, dir.y, 0.0).normalize();
    let b = Vec3::Z.cross(a);
    let o = at - a * size.x * 0.5 - b * size.y * 0.5;
    cuboid(
        g,
        Mat::Hay,
        jitter(rng, 0.06),
        o,
        a * size.x,
        b * size.y,
        Vec3::Z * size.z,
        0.22,
    );
    for t in [0.28, 0.72] {
        let c = o + a * (size.x * t - 0.08) - b * 0.04;
        cuboid(
            g,
            Mat::Bark,
            1.0,
            c - Vec3::Z * 0.03,
            a * 0.16,
            b * (size.y + 0.08),
            Vec3::Z * (size.z + 0.06),
            0.0,
        );
    }
    // Uneven wads of straw standing out of either end, past the bindings.
    let own = &mut own_stream(at);
    let wads = 4;
    for side in [-1.0f32, 1.0] {
        for i in 0..wads {
            let wide = size.y * own.range(0.66, 0.88);
            let slip = (size.y - wide) * own.range(-0.4, 0.4);
            let out = own.range(0.07, 0.15);
            let high = size.z * 0.82 / wads as f32;
            let end = at + a * side * (size.x * 0.5 - 0.1) + b * (slip - wide * 0.5);
            cuboid_where(
                g,
                Mat::Hay,
                jitter(own, 0.15),
                end + Vec3::Z * (size.z * 0.09 + high * i as f32 + 0.02),
                [a * side * (0.1 + out), b * wide, Vec3::Z * (high - 0.04)],
                [0.09; 8],
                |n| n.dot(a * side) > -0.5,
            );
        }
    }
}

/// A sheaf of wheat `h` tall standing at `at`: a fan of bound stalks, ears up. The alternating ridges and valleys carry through the tie.
pub fn sheaf(g: &mut Geo, rng: &mut Rng, at: Vec3, h: f32) {
    let turn = rng.range(0., TAU);
    let folds = 12;
    let profile = [
        (0.88, 0.),
        (0.84, 0.1),
        (0.49, 0.45),
        (0.49, 0.53),
        (0.76, 0.75),
    ];
    for i in 0..folds {
        let shade = jitter(rng, 0.065) * 1.22;
        for half in 0..2 {
            let ray = |j| {
                round(turn + TAU * j as f32 / (2 * folds) as f32)
                    * if j % 2 == 0 { 0.95 } else { 1. }
            };
            let (a, b) = (ray(2 * i + half), ray(2 * i + half + 1));
            for pair in profile.windows(2) {
                let p = |d: Vec3, (r, z): (f32, f32)| at + d * r + Vec3::Z * (z * h);
                let face = [p(a, pair[0]), p(b, pair[0]), p(b, pair[1]), p(a, pair[1])];
                let normal = (face[1] - face[0]).cross(face[3] - face[0]).normalize();
                g.face(Mat::Hay, shade, normal, &face, &[Vec2::ZERO; 4]);
            }
        }
    }
    let waist = at + Vec3::Z * (0.49 * h);
    for dz in [-0.12, 0.12] {
        lathe(
            g,
            Mat::Wicker,
            1.32,
            waist + Vec3::Z * dz,
            Vec3::Z,
            &[
                (0.45, -0.13),
                (0.56, -0.10),
                (0.61, 0.),
                (0.56, 0.10),
                (0.45, 0.13),
            ],
            12,
        );
    }
    // Two staggered rings of ears. Pairs of kernels splay to either side of the stem.
    for i in 0..12 {
        let inner = i >= 8;
        let dir = round(turn + TAU * i as f32 / if inner { 4. } else { 8. });
        let axis = (Vec3::Z + dir * if inner { 0.10 } else { 0.245 }).normalize();
        let base = at
            + dir * if inner { 0.12 } else { 0.48 }
            + Vec3::Z * (h * if inner { 0.70 } else { 0.63 });
        let len = h * rng.range(0.29, 0.35);
        let shade = jitter(rng, 0.055);
        lathe(
            g,
            Mat::Hay,
            shade * 0.92,
            base,
            axis,
            &[
                (0.14, 0.),
                (0.21, len * 0.44),
                (0.14, len * 0.83),
                (0., len),
            ],
            5,
        );
        let across = axis.cross(dir).normalize();
        for j in 0..6 {
            let side = if j % 2 == 0 { across } else { -across };
            let foot = base + axis * (len * (0.14 + 0.10 * j as f32)) + dir * 0.105;
            let peak = foot + axis * 0.34 + side * 0.24;
            let mid = foot.lerp(peak, 0.5);
            let edge = (peak - foot).cross(dir).normalize() * 0.123;
            let face = [foot, mid + edge, peak, mid - edge];
            let crest = mid + dir * 0.11;
            for k in 0..4 {
                let (a, b) = (face[k], face[(k + 1) % 4]);
                let normal =
                    ((b - a).cross(crest - a).normalize() + dir * 1.6 + Vec3::Z * 0.45).normalize();
                g.face(
                    Mat::Hay,
                    shade * 1.2,
                    normal,
                    &[a, b, crest],
                    &[Vec2::ZERO; 3],
                );
            }
        }
    }
}

/// A loose heap of straw at `at`, `r` across and `h` high: stiff wads shingled down a mound,
/// ends sticking out at the foot. `tone` brightens one that lies in a shed's shade.
pub fn straw_heap(g: &mut Geo, at: Vec3, r: f32, h: f32, tone: f32) {
    let rng = &mut own_stream(at);
    lathe(
        g,
        Mat::Hay,
        0.62 * tone,
        at,
        Vec3::Z,
        &[
            (r * 0.82, 0.0),
            (r * 0.66, h * 0.4),
            (r * 0.3, h * 0.78),
            (0.0, h * 0.86),
        ],
        10,
    );
    let n = 54;
    let turn = rng.range(0.0, TAU);
    for i in 0..n {
        // From the foot up, each row lapping the last.
        let t = (i as f32 + 0.5) / n as f32;
        let a = turn + i as f32 * 2.399_963 + rng.range(-0.2, 0.2);
        let flat = vec3(a.cos(), a.sin(), 0.0);
        let far = 1.0 - t;
        let base = at + flat * r * far * 0.5 + Vec3::Z * h * (0.4 + 0.58 * t);
        let tip = at
            + flat * r * (0.44 + 0.56 * far) * rng.range(0.86, 1.0)
            + vec3(-a.sin(), a.cos(), 0.0) * r * rng.range(-0.16, 0.16)
            + Vec3::Z * (h * (0.03 + 0.85 * t.powf(1.25)) + 0.06);
        let len = tip.distance(base);
        let shade = jitter(rng, 0.1) * (0.84 + 0.2 * t) * tone;
        leaf_in(g, Mat::Hay, shade, base, tip - base, len, r * 0.21);
    }
}

/// A plank trough `len` along `dir` and `w` across at `at` (bottom centre), `h` high, holding
/// `fill` (water, grain, feed).
#[allow(clippy::too_many_arguments)]
pub fn trough(
    g: &mut Geo,
    rng: &mut Rng,
    at: Vec3,
    dir: Vec3,
    len: f32,
    w: f32,
    h: f32,
    fill: Mat,
) {
    let a = vec3(dir.x, dir.y, 0.0).normalize();
    let b = Vec3::Z.cross(a);
    let o = at - a * len * 0.5 - b * w * 0.5;
    let t = 0.24;
    for (start, along, side, l) in [
        (o, a, b, len),
        (o + b * (w - t), a, b, len),
        (o + b * t, b, a, w - 2.0 * t),
        (o + b * t + a * (len - t), b, a, w - 2.0 * t),
    ] {
        cuboid(
            g,
            Mat::Plank,
            jitter(rng, 0.07),
            start,
            along * l,
            side * t,
            Vec3::Z * h,
            0.05,
        );
    }
    cuboid(
        g,
        fill,
        1.0,
        o + (a + b) * t,
        a * (len - 2.0 * t),
        b * (w - 2.0 * t),
        Vec3::Z * (h - 0.2),
        0.0,
    );
}

/// A shop sign hanging from an iron bracket at `at` on a wall, reaching `out` (horizontal): a
/// plank board `w` wide and `h` high on two short chains, its face square to the wall so the
/// camera sees it, framed on both faces. Returns the middle of the board's face turned to the
/// camera, and that face's normal (to put the trade's emblem on); the other face is
/// [`sign_back`] of it, for the walk, which sees both.
pub fn sign(g: &mut Geo, rng: &mut Rng, at: Vec3, out: Vec3, w: f32, h: f32) -> (Vec3, Vec3) {
    let o = vec3(out.x, out.y, 0.0).normalize();
    let reach = w + 0.9;
    rod(g, Mat::Iron, Mat::Iron, 1.0, at, at + o * reach, 0.1, 6);
    strut(
        g,
        Mat::Iron,
        at - Vec3::Z * 1.2,
        at + o * (reach * 0.55),
        Vec3::Z.cross(o),
        0.12,
    );
    let mut n = Vec3::Z.cross(o);
    if n.dot(super::VIEW) < 0.0 {
        n = -n;
    }
    let (a, b) = (at + o * 0.55, at + o * (0.55 + w));
    for p in [a + o * 0.25, b - o * 0.25] {
        rod(g, Mat::Iron, Mat::Iron, 1.0, p, p - Vec3::Z * 0.5, 0.05, 4);
    }
    let top = at - Vec3::Z * 0.5;
    cuboid(
        g,
        Mat::Plank,
        jitter(rng, 0.05),
        top - Vec3::Z * h - n * 0.12 + o * 0.55,
        o * w,
        n * 0.24,
        Vec3::Z * h,
        0.08,
    );
    // A darker frame round the face.
    let f = 0.18;
    for side in [0.1, -0.16] {
        for (u, z, du, dz) in [
            (0.0, 0.0, w, f),
            (0.0, h - f, w, f),
            (0.0, 0.0, f, h),
            (w - f, 0.0, f, h),
        ] {
            cuboid(
                g,
                Mat::DarkWood,
                1.0,
                top - Vec3::Z * h + o * (0.55 + u) + Vec3::Z * z + n * side,
                o * du,
                n * 0.06,
                Vec3::Z * dz,
                0.0,
            );
        }
    }
    (
        top + o * (0.55 + w * 0.5) - Vec3::Z * (h * 0.5) + n * 0.16,
        n,
    )
}

/// The middle and normal of the back face of a [`sign`] whose front face is `(face, n)`.
pub fn sign_back((face, n): (Vec3, Vec3)) -> (Vec3, Vec3) {
    (face - n * 0.32, -n)
}

/// A spoked wheel of radius `r` round `c` turning about `axis`: a thick rim, an iron tyre, a
/// hub and `spokes` spokes (a cart wheel, a winding wheel).
pub fn wheel(g: &mut Geo, rng: &mut Rng, c: Vec3, axis: Vec3, r: f32, w: f32, spokes: usize) {
    let n = axis.normalize();
    let rim = 0.3_f32.min(r * 0.25);
    let shade = jitter(rng, 0.05);
    lathe(
        g,
        Mat::Oak,
        shade,
        c - n * (w * 0.5),
        n,
        &[
            (r - rim, 0.0),
            (r, 0.0),
            (r, w),
            (r - rim, w),
            (r - rim, 0.0),
        ],
        24,
    );
    lathe(
        g,
        Mat::Iron,
        1.0,
        c - n * (w * 0.5 + 0.02),
        n,
        &[
            (r - 0.02, 0.0),
            (r + 0.06, 0.0),
            (r + 0.06, w + 0.04),
            (r - 0.02, w + 0.04),
        ],
        24,
    );
    lathe(
        g,
        Mat::DarkWood,
        1.0,
        c - n * (w * 0.5 + 0.15),
        n,
        &[
            (0.0, 0.0),
            (r * 0.18 + 0.1, 0.0),
            (r * 0.18 + 0.1, w + 0.3),
            (0.0, w + 0.3),
        ],
        10,
    );
    let e1 = if n.z.abs() > 0.9 {
        Vec3::X
    } else {
        Vec3::Z.cross(n).normalize()
    };
    let e2 = n.cross(e1);
    for k in 0..spokes {
        let a = k as f32 / spokes as f32 * TAU + 0.3;
        let d = e1 * a.cos() + e2 * a.sin();
        rod(
            g,
            Mat::Oak,
            Mat::Oak,
            shade,
            c + d * (r * 0.15),
            c + d * (r - rim + 0.05),
            (w * 0.22).min(0.14),
            5,
        );
    }
}

/// A rope or chain from `a` to `b` (thin and dark).
pub fn rope(g: &mut Geo, mat: Mat, a: Vec3, b: Vec3, r: f32) {
    rod(g, mat, mat, 1.0, a, b, r, 4);
}

// ------------------------------------------------------------------ towers

/// The direction at angle `a` round a vertical axis (0 = +x, a quarter turn = +y).
pub fn round(a: f32) -> Vec3 {
    vec3(a.cos(), a.sin(), 0.0)
}

/// A ring of stone corbels round a tower of radius `r` at `c` (its foot), under a course that
/// steps out `out` from `z` to `z + h`: where a tower's roof or its battlements are carried
/// out over the wall.
#[allow(clippy::too_many_arguments)]
pub fn corbel_ring(
    g: &mut Geo,
    rng: &mut Rng,
    c: Vec3,
    r: f32,
    z: f32,
    out: f32,
    h: f32,
    mat: Mat,
) {
    let n = (TAU * r / 1.1).round().max(6.0) as usize;
    for k in 0..n {
        let a = (k as f32 + 0.5) / n as f32 * TAU;
        let d = round(a);
        let t = vec3(-d.y, d.x, 0.0);
        cuboid(
            g,
            mat,
            jitter(rng, 0.06),
            c + d * (r - 0.2) - t * 0.25 + Vec3::Z * (z - 0.75),
            t * 0.5,
            Vec3::Z * 0.75,
            d * (out + 0.2),
            BEVEL,
        );
    }
    g.one_part(|g| {
        lathe(
            g,
            mat,
            1.0,
            c + Vec3::Z * z,
            Vec3::Z,
            &[(r - 0.2, 0.0), (r + out, 0.0), (r + out, h), (r - 0.2, h)],
            28,
        )
    });
    lathe(
        g,
        mat,
        0.97,
        c + Vec3::Z * (z + h),
        Vec3::Z,
        &[(r + out + 0.05, 0.0), (r + out + 0.05, 0.12), (0.0, 0.12)],
        28,
    );
}

/// A conical roof of chunky tiles over a round tower: its eave a ring of radius `r` round `c`,
/// its point `h` above. Courses run round the cone, fewer tiles to a course towards the point,
/// each tile tucked under the course above, on dark boards, with a ridge-tile cap and an iron
/// finial on the point. Returns the point.
pub fn cone_roof(
    g: &mut Geo,
    rng: &mut Rng,
    tile: Mat,
    c: Vec3,
    r: f32,
    h: f32,
    scale: f32,
) -> Vec3 {
    let apex = c + Vec3::Z * h;
    let slant = (r * r + h * h).sqrt();
    lathe(
        g,
        Mat::DarkWood,
        0.8,
        c - Vec3::Z * 0.1,
        Vec3::Z,
        &[(r - 0.05, 0.0), (0.0, h - 0.1)],
        24,
    );
    let step = TILE_STEP * scale;
    let rows = (slant / step).ceil() as usize;
    for row in 0..rows {
        let s0 = (slant - (row as f32 + 1.0) * step).max(slant * 0.12);
        let s1 = slant - row as f32 * step;
        if s1 <= s0 + 0.1 {
            continue;
        }
        let l = (s1 - s0 + 0.4).min(step + 0.45);
        let rr = r * s1 / slant;
        let count = ((TAU * rr) / (TILE_W * scale)).round().max(5.0) as usize;
        let tw = TAU * rr / count as f32;
        let turn = rng.f() * TAU;
        for k in 0..count {
            let a = turn + k as f32 / count as f32 * TAU;
            let d = round(a);
            let across = vec3(-d.y, d.x, 0.0);
            let down = (d * r - Vec3::Z * h) / slant;
            let up = across.cross(down).normalize();
            let up = if up.z < 0.0 { -up } else { up };
            let tilt = 0.26 + rng.range(-0.03, 0.03);
            let along = (down * tilt.cos() + up * tilt.sin()).normalize();
            let thick = {
                let t = across.cross(along).normalize();
                if t.dot(up) < 0.0 { -t } else { t }
            };
            let o = apex + down * (s1 - l) - across * (tw * 0.5) + up * 0.02;
            let shade = jitter(rng, 0.12) * if row == 0 { 0.92 } else { 1.0 };
            let first = g.vertices.len();
            pantile(
                g,
                tile,
                shade,
                o,
                across,
                along,
                thick,
                (tw - 0.1 * scale, l),
                TILE_T * scale,
                TILE_ARCH,
            );
            tuck(g, first, o, along, l);
            mottle(g, first, tile, o);
        }
    }
    // A cap of ridge tile over the point, and an iron finial.
    let cap = if tile == Mat::Tile {
        Mat::TileRidge
    } else {
        tile
    };
    let cr = r * 0.2;
    lathe(
        g,
        cap,
        0.95,
        apex - Vec3::Z * (h * 0.2 + 0.1),
        Vec3::Z,
        &[
            (0.0, -0.05),
            (cr + 0.35, 0.0),
            (cr * 0.4 + 0.25, h * 0.2 + 0.3),
            (0.18, h * 0.2 + 0.6),
            (0.0, h * 0.2 + 0.7),
        ],
        12,
    );
    apex + Vec3::Z * 0.6
}

/// A gable end filled with stepped courses of `mat` (stone, not plaster and oak): the triangle
/// under a roof of half span `hs` and `rise`, its foot centred on `base`, across `s`, `depth`
/// deep behind it along `-r`. One part, so no ink runs between the steps.
#[allow(clippy::too_many_arguments)]
pub fn stepped_gable(
    g: &mut Geo,
    mat: Mat,
    base: Vec3,
    s: Vec3,
    r: Vec3,
    hs: f32,
    rise: f32,
    depth: f32,
) {
    let steps = 8;
    g.one_part(|g| {
        for i in 0..steps {
            let z0 = rise * i as f32 / steps as f32;
            let z1 = rise * (i + 1) as f32 / steps as f32;
            let w = hs * (1.0 - (i as f32 + 0.5) / steps as f32);
            cuboid(
                g,
                mat,
                0.97,
                base - s * w - r * depth + Vec3::Z * z0,
                s * w * 2.0,
                r * depth,
                Vec3::Z * (z1 - z0),
                0.0,
            );
        }
    });
}

/// A flag pole from `at` up `h`, a gilt knob on top, and a banner `w` long and `fh` deep
/// streaming along `dir` (horizontal) in waves (`Mat::Banner`, the owner's blue).
pub fn banner(g: &mut Geo, at: Vec3, h: f32, dir: Vec3, w: f32, fh: f32) {
    banner_mat(g, Mat::Banner, at, h, dir, w, fh);
}

/// Like [`banner`], using `mat` for the flag cloth (e.g. `Mat::Red` for a crimson pennant).
pub fn banner_mat(g: &mut Geo, mat: Mat, at: Vec3, h: f32, dir: Vec3, w: f32, fh: f32) {
    g.roof_top(|g| {
        rod(g, Mat::Oak, Mat::Oak, 1.0, at, at + Vec3::Z * h, 0.16, 6);
        lathe(
            g,
            Mat::Gold,
            1.0,
            at + Vec3::Z * h,
            Vec3::Z,
            &[
                (0.0, 0.0),
                (0.24, 0.05),
                (0.28, 0.2),
                (0.2, 0.36),
                (0.0, 0.42),
            ],
            8,
        );
        let d = vec3(dir.x, dir.y, 0.0).normalize();
        let side = Vec3::Z.cross(d);
        let top = at + Vec3::Z * (h - 0.15);
        let n = 6;
        g.one_part(|g| {
            for k in 0..n {
                let (t0, t1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
                let wave = |t: f32| side * ((t * 5.0).sin() * 0.28 * t) - Vec3::Z * (t * t * 0.35);
                // The fly end is cut in a swallowtail: the last piece loses its middle.
                let taper = |t: f32| 1.0 - 0.18 * t;
                let (a0, a1) = (top + d * (w * t0) + wave(t0), top + d * (w * t1) + wave(t1));
                let (h0, h1) = (fh * taper(t0), fh * taper(t1));
                let nn = (a1 - a0).cross(Vec3::Z).normalize();
                if k + 1 < n {
                    for s in [1.0f32, -1.0] {
                        g.face(
                            mat,
                            1.0,
                            nn * s,
                            &[
                                a0 + nn * 0.05 * s,
                                a1 + nn * 0.05 * s,
                                a1 - Vec3::Z * h1 + nn * 0.05 * s,
                                a0 - Vec3::Z * h0 + nn * 0.05 * s,
                            ],
                            &[
                                vec2(0.0, 0.0),
                                vec2(1.0, 0.0),
                                vec2(1.0, 1.0),
                                vec2(0.0, 1.0),
                            ],
                        );
                    }
                } else {
                    for s in [1.0f32, -1.0] {
                        let o = nn * 0.05 * s;
                        let m0 = a0 - Vec3::Z * (h0 * 0.5);
                        let m1 = (a0 + a1) * 0.5 - Vec3::Z * (h0 * 0.5);
                        g.face(
                            mat,
                            1.0,
                            nn * s,
                            &[a0 + o, a1 + o, m1 + o, m0 + o],
                            &[vec2(0.0, 0.0); 4],
                        );
                        g.face(
                            mat,
                            1.0,
                            nn * s,
                            &[m0 + o, m1 + o, a1 - Vec3::Z * h1 + o, a0 - Vec3::Z * h0 + o],
                            &[vec2(0.0, 0.0); 4],
                        );
                    }
                }
            }
        });
    });
}

/// Low plants growing between a few stones. Each cluster has a darker skirt of
/// broad leaves and a lighter upright centre. Keep doorways and work paths clear.
pub fn verge(g: &mut Geo, rng: &mut Rng, at: Vec2, size: f32) {
    for i in 0..3 {
        let angle = i as f32 * 2.4 + rng.range(-0.3, 0.3);
        let d = Vec2::from_angle(angle);
        let r = size * rng.range(0.35, 0.7);
        stone(
            g,
            rng,
            Mat::Rock,
            (at + d * size * 0.55).extend(0.),
            vec3(1., 0.72, 0.46) * r,
            angle,
        );
    }
    for i in 0..12 {
        let a = i as f32 * 2.4 + rng.range(-0.18, 0.18);
        let d = Vec2::from_angle(a);
        let t = i as f32 / 11.;
        let dir = d.extend(0.32 + t * 1.65);
        let len = size * rng.range(0.64, 1.04);
        let base = (at + d * size * 0.12).extend(0.08);
        leaf(g, 0.69 + 0.4 * t, base, dir, len, size * (0.54 - t * 0.22));
    }
}

/// A fan of pale splinters and bark where wood is cut.
pub fn chips(g: &mut Geo, rng: &mut Rng, at: Vec2, along: Vec2) {
    for i in 0..10 {
        let d = Vec2::from_angle(rng.range(0., TAU));
        let p = at + along * rng.range(-1., 1.) + d * rng.range(0.1, 0.45);
        let size = rng.range(0.3, 0.68);
        let mat = if i % 3 == 0 { Mat::Bark } else { Mat::Plank };
        stone(
            g,
            rng,
            mat,
            p.extend(0.04),
            vec3(size, size * 0.44, 0.16),
            d.y.atan2(d.x),
        );
    }
}

/// Require a separating axis from the box for each triangle. A vertex-only test
/// misses a face spanning an opening or passing through the middle of a timber.
#[cfg(test)]
pub(super) fn clears(g: &Geo, lo: Vec3, hi: Vec3) -> bool {
    g.indices.as_chunks::<3>().0.iter().all(|tri| {
        (0..3).any(|axis| {
            let coord = |&i: &u32| g.vertices[i as usize].position[axis];
            tri.iter().all(|i| coord(i) < lo[axis]) || tri.iter().all(|i| coord(i) > hi[axis])
        })
    })
}

#[cfg(test)]
mod masonry_tests {
    use super::*;
    use crate::live3d::ashlar::{Cut, Ring};

    /// Each edge belongs to two triangles of the same stone, even where
    /// adjacent stones touch or where a block turns across two facets.
    fn assert_closed_blocks(g: &Geo) {
        let mut edges = std::collections::HashMap::new();
        for tri in g.indices.as_chunks::<3>().0 {
            let part = g.vertices[tri[0] as usize].color[3];
            let points = tri.map(|i| g.vertices[i as usize].position.to_array().map(f32::to_bits));
            for i in 0..3 {
                let mut pair = [points[i], points[(i + 1) % 3]];
                pair.sort_unstable();
                *edges.entry((part, pair)).or_insert(0) += 1;
            }
        }
        assert!(!edges.is_empty());
        for ((part, _), n) in edges {
            assert_eq!(n, 2, "open or overlapping faces on block {part}");
        }
    }

    #[test]
    fn chimney_and_radial_blocks_have_complete_sides() {
        let mut rng = Rng::new(1);
        for row in 0..2 {
            let mut shaft = Geo::default();
            shaft_course(
                &mut shaft,
                &mut rng,
                Mat::Limestone,
                1.,
                Vec2::ZERO,
                (1.05, 0.63),
                (0., 0.8),
                row == 1,
            );
            assert_closed_blocks(&shaft);

            let mut dome = Geo::default();
            let ring = Ring {
                centre: Vec3::ZERO,
                facets: 24,
                mat: Mat::Limestone,
                cut: Cut::Rough(0.56),
            };
            ring.course(
                &mut dome,
                &mut rng,
                row,
                [(2.5, 1.72), (2.38, 2.6)],
                Some(-2..2),
            );
            assert_closed_blocks(&dome);
            assert!(clears(&dome, vec3(1., -0.85, 1.8), vec3(2.6, 0.85, 2.5)));
        }
    }
}
