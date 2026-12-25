//! The dig beside a ruin: one buried pavement with a sun laid into it, uncovered further by each
//! of the three digs. Only the cut in the earth moves. The posts, the pavement and its crack stay
//! where they are. See docs/concepts/digs/README.md for the measurements.
//!
//! Twelve poses, four to a tier (`crate::digs::pose_phase`): pegs and string, timber and shoring,
//! the find, the sign. A new tier starts from the opening and the shoring of the one before.
use super::{Geo, Mat, Rng, kit};
use macroquad::prelude::*;
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_4, PI, SQRT_2, TAU};

/// The ground of the site, above the land round it.
const SOIL: f32 = 0.92;
/// The three posts stand this far out: one in the rear corner, one at the far end of each fence.
const POST: f32 = 5.1;
const POST_HALF: f32 = 0.64;
/// The site as the map sees it, on its corner. The cut is measured along these two.
const RIGHT: Vec3 = vec3(-FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0);
const FRONT: Vec3 = vec3(FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0);
/// Half the diagonal of the flat ground inside the site's rim.
const FLAT: f32 = 8.33;
/// The middle of the sun lies a little in front of the site's, clear of the bank on both sides.
const SUN: Vec2 = vec2(0., 0.4);

pub(super) fn model() -> super::Model {
    // All poses share one map shadow and occlusion bake. Leave the entire floor
    // exposed for that bake, and omit anything which could shadow a bare post.
    let floor = SOIL - crate::tune::get("dig.depth");
    let geo = site(
        Some(&Cut {
            sections: FULL,
            working: false,
        }),
        false,
        floor,
    );
    let poses = (1..=sim::DigTier::ALL.len() as u8)
        .flat_map(|tier| (0..crate::digs::STAGES).map(move |stage| build(tier, stage, floor)))
        .collect();
    super::Model {
        geo,
        poses,
        ..Default::default()
    }
}

fn build(tier: u8, stage: usize, floor: f32) -> Geo {
    let cut = |sections| {
        Some(Cut {
            sections,
            working: stage == 2,
        })
    };
    let cut = match if stage < 2 { tier - 1 } else { tier } {
        1 => cut(RAY),
        2 => cut(HUB),
        3 => cut(FULL),
        _ => None,
    };
    let mut g = site(cut.as_ref(), stage != 0 || tier > 1, floor);
    match stage {
        1 => deliveries(&mut g),
        2 => ladder(&mut g, floor),
        3 => sign(&mut g),
        _ => {}
    }
    g
}

fn site(cut: Option<&Cut>, shored: bool, floor: f32) -> Geo {
    let mut g = Geo::default();
    if let Some(cut) = cut {
        pavement(&mut g, cut, floor);
    }
    earth(&mut g, cut, floor);
    fence(&mut g, shored);
    // Grass on the rim behind the fences, thickest by the left post.
    for (x, y, blades, h) in [
        (5.1, -6.3, 12, 2.7),
        (4.3, -6.25, 7, 1.9),
        (-3.4, -6.2, 5, 1.5),
        (-6.2, -2.6, 5, 1.4),
    ] {
        grass(&mut g, vec3(x, y, 0.55), blades, h);
    }
    g
}

/// An upright tuft of broad blades, bowing out at their tips.
fn grass(g: &mut Geo, foot: Vec3, blades: usize, h: f32) {
    let bound = super::footprint_half(sim::Size::Small) + 0.1;
    let kept = |p: Vec3| {
        p.truncate()
            .clamp(Vec2::splat(-bound), Vec2::splat(bound))
            .extend(p.z)
    };
    g.one_part(|g| {
        for i in 0..blades {
            let own = |k: f32| hash(foot.truncate() + vec2(i as f32, k));
            let out = Vec2::from_angle(i as f32 * 2.4 + own(1.)).extend(0.);
            let h = h * (0.6 + 0.4 * own(2.));
            let side = out.truncate().perp().extend(0.) * 0.19;
            let base = foot + out * 0.12;
            let bend = base + out * h * 0.14 + Vec3::Z * h * 0.55;
            let tip = base + out * h * (0.34 + 0.2 * own(3.)) + Vec3::Z * h;
            let shade = 1.15 + 0.3 * own(4.);
            facet(
                g,
                Mat::Foliage,
                shade,
                Vec3::Z + out,
                &[base - side, base + side, bend + side, bend - side].map(kept),
            );
            facet(
                g,
                Mat::Foliage,
                shade * 1.12,
                Vec3::Z + out,
                &[bend - side, bend + side, tip].map(kept),
            );
        }
    });
}

/// Whatever `draw` adds, its colours multiplied by `by`.
fn tinted(g: &mut Geo, by: Vec3, draw: impl FnOnce(&mut Geo)) {
    let first = g.vertices.len();
    draw(g);
    for v in &mut g.vertices[first..] {
        for (c, by) in v.color.iter_mut().zip(by.to_array()) {
            *c = (*c as f32 * by).min(255.) as u8;
        }
    }
}

/// Sackcloth to the yellow of new hemp: the ropes, and the sun painted on the sign.
const HEMP: Vec3 = vec3(1.03, 0.85, 0.66);

/// Wears the corners of a square round: `p`, on or near one reaching `half` from the middle, drawn
/// in to a corner of radius `r`.
pub(crate) fn rounded(p: Vec2, half: f32, r: f32) -> Vec2 {
    let past = p.abs() - (half - r);
    if past.min_element() <= 0. {
        return p;
    }
    let reach = past.length().min(past.max_element());
    p.signum() * (Vec2::splat(half - r) + past.normalize() * reach)
}

/// A point of the site from its map coordinates (right, front).
fn at(p: Vec2, z: f32) -> Vec3 {
    RIGHT * p.x + FRONT * p.y + Vec3::Z * z
}

/// A flat face turned `towards`, whichever way round its corners come.
fn facet(g: &mut Geo, mat: Mat, shade: f32, towards: Vec3, points: &[Vec3]) {
    let mut p = points.to_vec();
    let mut n = (p[2] - p[0]).cross(p[p.len() - 1] - p[1]);
    if p.len() == 3 {
        n = (p[1] - p[0]).cross(p[2] - p[0]);
    }
    if n.length_squared() < 1e-9 {
        return;
    }
    if n.dot(towards) < 0. {
        p.reverse();
        n = -n;
    }
    let uv: Vec<_> = p.iter().map(|v| v.truncate()).collect();
    g.face(mat, shade, n.normalize(), &p, &uv);
}

/// Smooth noise in 0..1, a function of place alone, so what stays covered keeps its shape from
/// pose to pose.
fn noise(p: Vec2) -> f32 {
    let (i, f) = (p.floor(), p - p.floor());
    let f = f * f * (Vec2::splat(3.) - 2. * f);
    let lattice = |dx, dy| hash(i + vec2(dx, dy));
    let rear = lattice(0., 0.).lerp(lattice(1., 0.), f.x);
    let front = lattice(0., 1.).lerp(lattice(1., 1.), f.x);
    rear.lerp(front, f.y)
}

fn hash(p: Vec2) -> f32 {
    let key = (p.x * 8.).round() as i32 as u64 ^ ((p.y * 8.).round() as i32 as u64) << 32;
    Rng::new(key.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD16).f()
}

// ------------------------------------------------------------------ the cut

/// The ground is laid in columns this wide. Every opening ends on one.
const COLUMN: f32 = FLAT / 26.;

fn on_column(x: f32) -> f32 {
    (x / COLUMN).round() * COLUMN
}

/// Sections across the opening: distance right, then its rear and front edges.
struct Cut {
    sections: &'static [(f32, f32, f32)],
    /// Still being dug: its far end is covered yet.
    working: bool,
}

const RAY: &[(f32, f32, f32)] = &[
    (-6.25, -0.25, 1.4),
    (-5.7, -1.05, 2.1),
    (-4.2, -2.05, 3.6),
    (-3.34, -2.15, 4.09),
    (-2.88, -2.05, 3.7),
    (-2.45, -1.6, 3.5),
    (-2.05, -0.95, 3.),
    (-1.71, -0.1, 2.3),
];
const HUB: &[(f32, f32, f32)] = &[
    (-6.25, -0.25, 1.4),
    (-5.7, -1.12, 2.2),
    (-4.2, -2.55, 3.8),
    (-3., -3.55, 4.95),
    (-1.8, -3.9, 6.05),
    (-0.5, -3.72, 7.2),
    (0., -3.4, 7.3),
    (0.46, -2.85, 6.8),
    (0.85, -1.8, 6.1),
    (1.2, -0.5, 5.3),
    (1.55, 1.2, 4.4),
    (1.8, 2.4, 3.5),
];
const FULL: &[(f32, f32, f32)] = &[
    (-6.25, -0.2, 1.4),
    (-5.7, -0.7, 2.0),
    (0., -6.3, 7.65),
    (4.45, -1.95, 3.25),
    (5.7, -0.7, 2.0),
    (6.25, -0.2, 1.4),
];

impl Cut {
    fn ends(&self) -> (f32, f32) {
        let last = self.sections[self.sections.len() - 1].0;
        let short = match self.sections.len() {
            _ if !self.working => 0.,
            n if n == FULL.len() => 1.7,
            _ => 0.9,
        };
        (on_column(self.sections[0].0), on_column(last - short))
    }

    /// The rear and front edges at `x`, a little ragged.
    fn edges(&self, x: f32) -> (f32, f32) {
        let i = self.sections[1..self.sections.len() - 1].partition_point(|s| s.0 < x);
        let (s, e) = (self.sections[i], self.sections[i + 1]);
        let t = ((x - s.0) / (e.0 - s.0)).clamp(0., 1.);
        // No smaller opening reaches past the last one, whose light all poses share on the map.
        let whole = |k: f32| x.abs() - k;
        let mut rear = s.1.lerp(e.1, t).max(whole(6.3));
        let mut front = s.2.lerp(e.2, t).min(-whole(7.65));
        // Spade by spade: a row of bites, no two as deep.
        let bite = |side: f32| {
            let n = noise(vec2(x * 0.9, side));
            0.32 * (x * 4.1 + 5. * n).sin().abs() * n
        };
        rear += bite(3.);
        front -= bite(9.);
        // The face the crew is working at is dug out round, not sliced off.
        let round = 1.4;
        let left = (self.ends().1 - x) / round;
        if self.working && left < 1. {
            let wide = 0.22 + 0.78 * (1. - (1. - left).powi(2)).max(0.).sqrt();
            let mid = (rear + front) * 0.5;
            rear = mid + (rear - mid) * wide;
            front = mid + (front - mid) * wide;
        }
        (rear, front)
    }

    /// Whether `p` lies in the opening, or within `margin` of it.
    fn covers(&self, p: Vec2, margin: f32) -> bool {
        let (left, right) = self.ends();
        if p.x < left - margin || p.x > right + margin {
            return false;
        }
        let (rear, front) = self.edges(p.x.clamp(left, right));
        (rear - margin..front + margin).contains(&p.y)
    }
}

// ------------------------------------------------------------------ the pavement

/// Fitted flagstones and the sun laid into them. Only the top, so no pale slab edge can show
/// round the outside of the site. One part: the joints and outlines are laid, not inked, and so
/// are the same in both views.
fn pavement(g: &mut Geo, cut: &Cut, floor: f32) {
    g.one_part(|g| {
        tinted(g, vec3(1.06, 1.05, 1.13), |g| flagstones(g, cut, floor));
        let gold = [(Mat::Wheat, 0.98), (Mat::Wheat, 0.87), (Mat::Ochre, 1.1)];
        let laid = Inlay {
            r: 4.9,
            line: 0.05,
            short: 0.86,
            broad: 0.13,
        };
        sun(g, at(SUN, floor + 0.02), RIGHT, -FRONT, laid, gold);
        // A fault runs through the stone and the sun on the right, and branches towards the
        // front.
        for (path, width) in [
            (
                &[
                    (1.74, 0.67),
                    (2.43, 1.23),
                    (2.37, 1.71),
                    (3.31, 2.38),
                    (3.42, 2.92),
                    (4.22, 3.49),
                ][..],
                0.13,
            ),
            (
                &[(2.37, 1.71), (2.15, 1.98), (2.24, 2.52), (2.02, 2.88)][..],
                0.1,
            ),
        ] {
            crack(g, path, width, floor + 0.1);
        }
    });
}

fn flagstones(g: &mut Geo, cut: &Cut, floor: f32) {
    const N: i32 = 3;
    const STEP: f32 = 2.15;
    const JOINT: f32 = 0.04;
    let heart = |i: i32, j: i32| {
        let shift = |k: f32| hash(vec2(i as f32 + k, j as f32)) - 0.5;
        // Staggered rows, so no joint runs through.
        let stagger = if j % 2 == 0 { 0.25 } else { -0.25 };
        vec2(
            i as f32 + stagger + 0.5 * shift(0.5),
            j as f32 + 0.42 * shift(0.25),
        ) * STEP
    };
    for i in -N - 1..=N + 1 {
        for j in -N..=N {
            let c = heart(i, j);
            // The stone is the ground nearer its heart than any other's.
            let wall = 5.95;
            let mut stone = vec![
                vec2(-wall, -wall),
                vec2(wall, -wall),
                vec2(wall, wall),
                vec2(-wall, wall),
            ];
            for (di, dj) in (-2..=2).flat_map(|a| (-2..=2).map(move |b| (a, b))) {
                if (di, dj) != (0, 0) {
                    let o = heart(i + di, j + dj);
                    stone = nearer(&stone, c, o);
                }
            }
            stone.dedup_by(|a, b| a.distance(*b) < 0.02);
            if stone.len() < 3 {
                continue;
            }
            let map = |p: Vec2| {
                let p = p.extend(0.);
                vec2(p.dot(RIGHT), p.dot(FRONT))
            };
            // Leave out what the soil hides.
            let n = stone.len();
            let seen = stone.iter().enumerate().any(|(k, &p)| {
                let next = stone[(k + 1) % n];
                [p, p.lerp(next, 0.5), p.lerp(c, 0.5)]
                    .iter()
                    .any(|&q| cut.covers(map(q), 0.1))
            });
            if !seen {
                continue;
            }
            let mid = stone.iter().sum::<Vec2>() / n as f32;
            let face: Vec<_> = stone
                .iter()
                .map(|&p| p + (mid - p).normalize_or_zero() * (JOINT * 1.25).min(p.distance(mid)))
                .collect();
            let tone = 1.04 + 0.07 * (hash(c) - 0.5);
            for k in 0..n {
                let l = (k + 1) % n;
                let up = |p: Vec2| p.extend(floor);
                facet(
                    g,
                    Mat::Limestone,
                    tone,
                    Vec3::Z,
                    &[mid, face[k], face[l]].map(up),
                );
                let joint = [face[k], stone[k], stone[l], face[l]].map(up);
                facet(g, Mat::Limestone, 0.78, Vec3::Z, &joint);
            }
        }
    }
}

/// The part of the convex `area` that lies nearer `a` than `b`.
fn nearer(area: &[Vec2], a: Vec2, b: Vec2) -> Vec<Vec2> {
    let (mid, away) = ((a + b) * 0.5, b - a);
    let side = |p: Vec2| (p - mid).dot(away);
    let mut kept = Vec::new();
    for (i, &p) in area.iter().enumerate() {
        let q = area[(i + 1) % area.len()];
        let (s, t) = (side(p), side(q));
        if s <= 0. {
            kept.push(p);
        }
        if (s < 0.) != (t < 0.) && s != t {
            kept.push(p.lerp(q, s / (s - t)));
        }
    }
    kept
}

/// The measures of a [`sun`]: its rays reach `r`, the slanting ones `short` of that, and are
/// `broad` of it to either side at the root. Each piece lies in a dark bed `line` wide.
struct Inlay {
    r: f32,
    line: f32,
    short: f32,
    broad: f32,
}

/// The sun of the pavement and of the sign: eight rays and a disc. `lit` and `shaded` are the
/// flanks of a ray.
fn sun(
    g: &mut Geo,
    centre: Vec3,
    u: Vec3,
    v: Vec3,
    Inlay {
        r,
        line,
        short,
        broad,
    }: Inlay,
    [lit, shaded, disc]: [(Mat, f32); 3],
) {
    let normal = u.cross(v);
    // Lie flat over each other: nearly in the plane, yet far enough apart for a small depth buffer.
    let lift = normal * line * 0.25;
    let flat = |g: &mut Geo, mat, shade, p: &[Vec3]| {
        let uv: Vec<_> = p.iter().map(|q| vec2(q.dot(u), q.dot(v))).collect();
        g.face(mat, shade, normal, p, &uv);
    };
    for i in 0..8 {
        let (s, c) = (i as f32 * FRAC_PI_4).sin_cos();
        let long = r * if i % 2 == 0 { 1. } else { short };
        let (along, across) = (u * c + v * s, v * c - u * s);
        let ray = |grow: f32, up: Vec3| {
            let root = centre + up + along * (r * 0.27);
            let half = across * (r * broad + grow);
            [
                root - half,
                centre + up + along * (long + grow * 4.),
                root + half,
                root,
            ]
        };
        let [a, tip, b, _] = ray(line, Vec3::ZERO);
        flat(g, Mat::Soil, 0.8, &[a, tip, b]);
        // Cut to a ridge: one flank a shade deeper than the other.
        let [a, tip, b, root] = ray(0., lift);
        flat(g, lit.0, lit.1, &[a, tip, root]);
        flat(g, shaded.0, shaded.1, &[root, tip, b]);
    }
    kit::disc(
        g,
        Mat::Soil,
        0.8,
        centre + lift * 2.,
        normal,
        r * 0.316 + line,
        24,
    );
    kit::disc(g, disc.0, disc.1, centre + lift * 3., normal, r * 0.316, 24);
}

/// A crack along `path`, `width` across where it is widest and closing to nothing at its ends,
/// with a pale chipped lip on its near side.
fn crack(g: &mut Geo, path: &[(f32, f32)], width: f32, z: f32) {
    let n = path.len() - 1;
    let point = |i: usize| Vec2::from(path[i]);
    let open = |i: usize| width * (0.12 + 0.88 * (PI * (i as f32 + 0.3) / (n as f32 + 0.6)).sin());
    let across = |i: usize| {
        (point((i + 1).min(n)) - point(i.max(1) - 1))
            .normalize()
            .perp()
    };
    for i in 0..n {
        let edge = |i: usize, k: f32| at(point(i) + across(i) * open(i) * k, z);
        let strip = |a: f32, b: f32| [edge(i, a), edge(i + 1, a), edge(i + 1, b), edge(i, b)];
        facet(g, Mat::Soil, 0.5, Vec3::Z, &strip(-0.5, 0.5));
        let near = if across(i).y > 0. { 0.5 } else { -0.5 };
        facet(g, Mat::Limestone, 1.1, Vec3::Z, &strip(near, near * 1.8));
    }
}

// ------------------------------------------------------------------ the earth

/// How far the broken ground stands above or below its level: ridges thrown up by the spade,
/// running across the site, with crumbs on them.
fn swell(p: Vec2) -> f32 {
    0.15 * (ridge(p) - 0.42) + 0.07 * (noise(p * 2.9) - 0.5)
}

/// 1 along the crest of a ridge of earth, 0 in the hollow between two.
fn ridge(p: Vec2) -> f32 {
    let bend = vec2(noise(p * 0.45 + 21.), noise(p * 0.5 + 33.)) * 1.3;
    let n = noise(p * vec2(0.5, 1.35) + bend);
    (1. - (2. * n - 1.).abs() * 1.5).max(0.)
}

/// The soil, broken up by the spade: a patchwork of facets, no two quite the same brown.
fn soil(g: &mut Geo, shade: f32, towards: Vec3, points: &[Vec3]) {
    let c = points.iter().sum::<Vec3>() / points.len() as f32;
    let drift = noise(c.truncate() * 0.55 + 11.) - 0.5;
    let own = hash(c.truncate() + c.z) - 0.5;
    let shade = shade * (1. + 0.16 * drift + 0.14 * own);
    facet(g, Mat::Subsoil, shade, towards, points);
}

/// A piece of the broken ground, shaded from corner to corner so that its ridges run on over the
/// next. The terraces and the grit on it are the material's.
fn broken(g: &mut Geo, points: &[Vec3]) {
    let first = g.vertices.len();
    facet(g, Mat::Subsoil, 1., Vec3::Z, points);
    for v in &mut g.vertices[first..] {
        let q = v.position;
        let p = vec2(q.dot(RIGHT), q.dot(FRONT));
        let slope = |d: Vec2| (swell(p + d) - swell(p - d)) / 0.2;
        let (x, y) = (slope(Vec2::X * 0.1), slope(Vec2::Y * 0.1));
        // Leaning a little more than it does, so the low sun picks the ridges out on the map.
        let lean = (Vec3::Z - (RIGHT * x + FRONT * y) * 1.5).normalize();
        v.normal = lean.extend(v.normal.w);
        let tone = 0.86 + 0.12 * ridge(p) + 0.12 * (noise(p * 0.7 + 5.) - 0.5);
        for c in &mut v.color[..3] {
            *c = (*c as f32 * tone).min(255.) as u8;
        }
    }
}

fn earth(g: &mut Geo, cut: Option<&Cut>, floor: f32) {
    g.one_part(|g| {
        ground(g, cut, floor);
        if let Some(cut) = cut {
            crumbs(g, cut, floor);
        }
        clods(g, cut);
        // A few lumps on the rim, where the barrow was tipped.
        for (x, y, r) in [
            (-2.3, 6.5, 0.3),
            (-2.75, 6.05, 0.2),
            (-1.8, 6.95, 0.17),
            (3.9, 4.95, 0.27),
            (4.45, 4.35, 0.2),
            (7.7, 0.95, 0.24),
            (7.35, 1.4, 0.17),
            (-6.6, 2.2, 0.22),
            (-6.3, 2.6, 0.15),
        ] {
            clod(g, at(vec2(x, y), SOIL - 0.02), r);
        }
    });
}

/// The top of the soil in columns across the site, the bank down into the opening, and the rim
/// that falls to the land outside.
fn ground(g: &mut Geo, cut: Option<&Cut>, floor: f32) {
    // Rows to the rear of the opening, across it and in front of it.
    const BACK: usize = 8;
    const MID: usize = 6;
    const ROWS: usize = BACK * 2 + MID;
    let (left, right) = cut.map_or((-2., 2.), Cut::ends);
    // The same columns in every pose, so that the ground which stays is the same ground.
    let columns: Vec<f32> = (-26..=26).map(|i| i as f32 * COLUMN).collect();
    let open = |x: f32| cut.is_some() && (left..=right).contains(&x);
    let edges = |x: f32| {
        let ends = |x: f32| cut.map_or((-2., 2.), |c| c.edges(x));
        if (left..=right).contains(&x) {
            return ends(x);
        }
        // Beyond the opening its rows close towards the side corner.
        let end = if x < left { left } else { right };
        let t = (FLAT - x.abs()) / (FLAT - end.abs());
        let (a, b) = ends(end);
        (a * t, b * t)
    };
    let row = |x: f32, k: usize| -> Vec2 {
        let (a, b) = edges(x);
        let reach = FLAT - x.abs();
        // The last row before the edge is narrow: a lip that has begun to slump.
        let lip = |k: usize| {
            if k == 0 {
                0.
            } else {
                0.09 + 0.91 * (k as f32 / BACK as f32)
            }
        };
        let y = if k <= BACK {
            a + (-reach - a) * lip(BACK - k)
        } else if k <= BACK + MID {
            a + (b - a) * (k - BACK) as f32 / MID as f32
        } else {
            b + (reach - b) * lip(k - BACK - MID)
        };
        vec2(x, y)
    };
    let top = |x: f32, k: usize| {
        let p = row(x, k);
        let rim = open(x) && (BACK..=BACK + MID).contains(&k);
        at(p, SOIL + swell(p) - if rim { 0.09 } else { 0. })
    };
    for pair in columns.windows(2) {
        let (x, y) = (pair[0], pair[1]);
        for k in 0..ROWS {
            if (BACK..BACK + MID).contains(&k) && open((x + y) * 0.5) {
                continue;
            }
            let p = [top(x, k), top(y, k), top(y, k + 1), top(x, k + 1)];
            // A strip closing on the side corner is a triangle there.
            let p: &[Vec3] = if p[1].distance(p[2]) < 1e-3 {
                &p[..3]
            } else if p[0].distance(p[3]) < 1e-3 {
                &p[1..]
            } else {
                &p
            };
            broken(g, p);
        }
    }

    // The bank down to the pavement, once round the opening: cut steep under the lip, darker
    // and damper towards its foot, where the earth has run out over the stone.
    if cut.is_some() {
        let inside: Vec<_> = columns.iter().copied().filter(|&x| open(x)).collect();
        let mut rim: Vec<(f32, usize)> = inside.iter().map(|&x| (x, BACK)).collect();
        rim.extend((1..MID).map(|k| (right, BACK + k)));
        rim.extend(inside.iter().rev().map(|&x| (x, BACK + MID)));
        rim.extend((1..MID).rev().map(|k| (left, BACK + k)));
        let n = rim.len();
        let flat = |i: usize| row(rim[i % n].0, rim[i % n].1);
        let inward = |i: usize| {
            let along = (flat(i + 1) - flat(i + n - 1)).normalize_or_zero();
            vec2(-along.y, along.x)
        };
        let depth = SOIL - floor;
        let bank = |i: usize, ring: usize| {
            let i = i % n;
            let p = flat(i);
            let rag = hash(p + ring as f32) - 0.5;
            let (reach, z) = match ring {
                0 => return top(rim[i].0, rim[i].1),
                1 => (0.02 + 0.1 * rag, floor + depth * (0.5 + 0.2 * rag)),
                _ => (0.09 + 0.16 * rag, floor),
            };
            at(p + inward(i) * reach, z)
        };
        for i in 0..n {
            let j = (i + 1) % n;
            let towards = at((inward(i) + inward(j)) * 0.5, 0.35);
            // The marks of the blade, down the cut face.
            let rib = 0.8 + 0.4 * hash(flat(i) + 70.);
            for (ring, shade) in [(0, 0.78 * rib), (1, 0.52 * rib)] {
                let p = [
                    bank(i, ring),
                    bank(j, ring),
                    bank(j, ring + 1),
                    bank(i, ring + 1),
                ];
                soil(g, shade, towards, &p);
            }
        }
    }

    // The rim: a ledge of drier earth round the site, then its broken edge down to the land.
    let mut rim: Vec<Vec2> = columns.iter().map(|&x| row(x, 0)).collect();
    rim.extend(
        columns[1..columns.len() - 1]
            .iter()
            .rev()
            .map(|&x| row(x, ROWS)),
    );
    let n = rim.len();
    let edge = super::footprint_half(sim::Size::Small) * SQRT_2 - FLAT;
    let slope = |i: usize, ring: usize| {
        let p = rim[i % n];
        let rag = hash(p + 40. + ring as f32) - 0.5;
        // Square to the side it is on, straight out at a corner, which is worn round.
        let side = vec2(p.x.signum(), p.y.signum()) * 0.5;
        let out = if p.x.abs() < 0.26 {
            vec2(0., p.y.signum() * 0.8)
        } else if p.y.abs() < 0.26 {
            vec2(p.x.signum() * 0.8, 0.)
        } else {
            side
        };
        let (reach, z) = match ring {
            0 => (0., SOIL + swell(p)),
            1 => (
                0.62 + 0.42 * rag + 0.2 * (noise(p * 0.8 + 60.) - 0.5),
                SOIL - 0.13 + 0.2 * rag,
            ),
            2 => (0.84 + 0.2 * rag, SOIL * 0.5 + 0.3 * rag),
            _ => (0.93 + 0.14 * rag, 0.),
        };
        let q = at(p + out * edge * reach, z);
        let half = q.truncate().abs().max_element();
        let worn = rounded(q.truncate(), half, [0., 0.08, 0.16, 0.3][ring]);
        worn.extend(q.z)
    };
    tinted(g, vec3(1., 1.09, 1.08), |g| {
        for i in 0..n {
            let towards = at(rim[i] + rim[(i + 1) % n], 4.);
            for (ring, shade) in [(0, 1.42), (1, 1.2), (2, 0.95)] {
                let p = [
                    slope(i, ring),
                    slope(i + 1, ring),
                    slope(i + 1, ring + 1),
                    slope(i, ring + 1),
                ];
                let own = noise(rim[i] * 0.8 + 11.) - 0.5;
                facet(g, Mat::Subsoil, shade * (1. + 0.16 * own), towards, &p);
            }
        }
    });
}

/// Clods the spade left on the ground which is still to dig, clear of the timber stack.
fn clods(g: &mut Geo, cut: Option<&Cut>) {
    for i in 0..46 {
        let own = |k: f32| hash(vec2(i as f32 * 1.7, k + 80.));
        let p = (vec2(own(0.), own(1.)) * 2. - 1.) * FLAT;
        let q = at(p, 0.).truncate();
        let inside = p.x.abs() + p.y.abs() < FLAT - 0.7 && q.min_element() > -POST + 0.6;
        let stack = q.x < -1.6 && q.y > 0.4;
        if !inside || stack || cut.is_some_and(|c| c.covers(p, 0.45)) {
            continue;
        }
        clod(
            g,
            at(p, SOIL + swell(p) - 0.03),
            0.12 + 0.16 * own(2.) * own(2.),
        );
    }
}

/// Crumbs fallen from the bank onto the pavement at its foot.
fn crumbs(g: &mut Geo, cut: &Cut, floor: f32) {
    let (left, right) = cut.ends();
    // In step with the site, not the opening, so they stay as the pit widens.
    for i in 0..24 {
        let x = -6. + i as f32 * 0.52;
        let own = |k: f32| hash(vec2(x, k));
        if x < left + 0.6 || x > right - 1.3 || own(5.) < 0.84 {
            continue;
        }
        let p = vec2(x, cut.edges(x).0 + 0.3 + 0.55 * own(1.));
        clod(g, at(p, floor), 0.14 + 0.1 * own(2.));
    }
}

/// A lump of earth about `r` across, sitting at `p`: two rings of facets under a blunt top.
fn clod(g: &mut Geo, p: Vec3, r: f32) {
    const SIDES: usize = 6;
    let own = |k: f32| hash(p.truncate() + k);
    let ring = |k: usize, wide: f32, high: f32| {
        let k = k % SIDES;
        let a = (k as f32 + 0.5 * own(k as f32)) / SIDES as f32 * TAU;
        let wide = r * wide * (0.82 + 0.36 * own(k as f32 + 9.));
        p + vec3(a.cos() * wide, a.sin() * wide, r * high)
    };
    for k in 0..SIDES {
        let (a, b) = (ring(k, 1., 0.), ring(k + 1, 1., 0.));
        let (c, d) = (ring(k, 0.86, 0.5), ring(k + 1, 0.86, 0.5));
        let out = (a + b) * 0.5 - p + Vec3::Z * r * 0.4;
        soil(g, 1., out, &[a, b, d, c]);
        soil(g, 1.15, Vec3::Z, &[c, d, p + Vec3::Z * r * 0.82]);
    }
}

// ------------------------------------------------------------------ timber

/// A chamfered timber from `o`, `a` long, `b` by `c` across. Unlike a [`kit::cuboid`] it has
/// points all along it: the walk traces its light there, and the corners of a board that is wedged
/// between two posts and the ground see hardly any.
fn timber(g: &mut Geo, mat: Mat, shade: f32, o: Vec3, [a, b, c]: [Vec3; 3], bevel: f32) {
    let (len, u) = (a.length(), a.normalize());
    let (hb, hc) = (b.length() * 0.5, c.length() * 0.5);
    let (v, w) = (b.normalize(), c.normalize());
    let steps = (len / 1.5).ceil() as usize;
    let start = o + (b + c) * 0.5;
    // Once round it: each face in two halves, then the chamfer to the next.
    let round = |i: usize, bevel: f32| -> Vec2 {
        let quarter = [vec2(1., 0.), vec2(0., 1.), vec2(-1., 0.), vec2(0., -1.)][i / 3 % 4];
        let (out, along) = (quarter * vec2(hb, hc), quarter.perp() * vec2(hb, hc));
        let room = along.length() - bevel;
        out + along.normalize() * room * (i % 3) as f32 - along.normalize() * room
    };
    let point = |i: usize, t: f32, inset: f32| {
        let q = round(i, bevel);
        // The ends are chamfered too.
        let q = q - q.signum() * q.abs().min(Vec2::splat(inset));
        start + u * t + v * q.x + w * q.y
    };
    let put = |g: &mut Geo, towards: Vec3, p: &[Vec3]| {
        let n = (p[2] - p[0]).cross(p[p.len() - 1] - p[1]);
        let n = if p.len() == 3 {
            (p[1] - p[0]).cross(p[2] - p[0])
        } else {
            n
        }
        .normalize_or_zero();
        let mut p = p.to_vec();
        let n = if n.dot(towards) < 0. {
            p.reverse();
            -n
        } else {
            n
        };
        let across = if n.dot(u).abs() > 0.9 { v } else { n.cross(u) };
        let grain = if n.dot(u).abs() > 0.9 { w } else { u };
        let uv: Vec<_> = p
            .iter()
            .map(|q| vec2(q.dot(grain), q.dot(across)))
            .collect();
        g.face(mat, shade, n, &p, &uv);
    };
    g.next_part();
    let first = g.vertices.len();
    for i in 0..12 {
        let j = (i + 1) % 12;
        let q = (round(i, bevel) + round(j, bevel)) * 0.5;
        let out = v * q.x / hb + w * q.y / hc;
        for k in 0..steps {
            let at = |k: usize| bevel + (len - bevel * 2.) * k as f32 / steps as f32;
            let (s, t) = (at(k), at(k + 1));
            put(
                g,
                out,
                &[
                    point(i, s, 0.),
                    point(i, t, 0.),
                    point(j, t, 0.),
                    point(j, s, 0.),
                ],
            );
        }
        for (end, inner, outward) in [(0., bevel, -u), (len, len - bevel, u)] {
            let edge = [point(i, end, bevel), point(j, end, bevel)];
            let full = [point(j, inner, 0.), point(i, inner, 0.)];
            put(g, outward + out, &[edge[0], edge[1], full[0], full[1]]);
            put(g, outward, &[start + u * end, edge[0], edge[1]]);
        }
    }
    // Sawn fresh: paler and less orange than a house's weathered boards.
    for v in &mut g.vertices[first..] {
        for (c, by) in v.color.iter_mut().zip([1.02, 1.1, 1.28]) {
            *c = (*c as f32 * by).min(255.) as u8;
        }
    }
}

fn fence(g: &mut Geo, shored: bool) {
    let joint = vec3(-POST, -POST, SOIL);
    let span = POST * 2.;
    let reach = vec3(POST_HALF, POST_HALF, 0.);
    for base in [joint, joint + Vec3::X * span, joint + Vec3::Y * span] {
        let foot = base - Vec3::Z * 0.2;
        let sides = [
            Vec3::Z * 5.25,
            Vec3::X * POST_HALF * 2.,
            Vec3::Y * POST_HALF * 2.,
        ];
        timber(g, Mat::Plank, 1.04, foot - reach, sides, 0.1);
        // The head of the post, dipped in red paint.
        let head = vec3(0.05, 0.05, 0.);
        let (lo, hi) = (base - reach - head, base + reach + head);
        kit::block(
            g,
            Mat::TileRidge,
            0.82,
            lo + Vec3::Z * 4.98,
            hi + Vec3::Z * 5.95,
            0.16,
        );
        // The line is made fast below it with two turns round the post.
        g.next_part();
        for z in [4.42, 4.74] {
            let turn = |a: f32| {
                let (s, c) = a.sin_cos();
                let square = (POST_HALF + 0.03) / (c.powi(6) + s.powi(6)).powf(1. / 6.);
                base + vec3(c * square, s * square, z)
            };
            line(g, 32, 0.165, |t| turn(t * TAU));
        }
    }
    for (along, inside) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::X)] {
        let sag = |t: f32| joint + along * (span * t) + Vec3::Z * (4.62 - 3. * t * (1. - t));
        g.next_part();
        line(g, 60, 0.22, |t| sag(0.06 + 0.88 * t));
        if !shored {
            continue;
        }
        for (i, z) in [-0.16, 1.5].into_iter().enumerate() {
            let start = joint + along * 0.56 - inside * 0.25 + Vec3::Z * z;
            let (long, high) = (span - 1.12, if i == 0 { 1.55 } else { 1.38 });
            // The wall turned from the sun is of paler boards.
            let tone = 1. + 0.2 * along.x - 0.06 * hash(vec2(i as f32, along.x));
            let sides = [along * long, inside * 0.5, Vec3::Z * high];
            timber(g, Mat::Plank, tone, start, sides, 0.08);
            // A nail at each end, clenched at the back.
            for x in [0.46, long - 0.95] {
                let nail = start + along * x + Vec3::Z * (high - 0.69);
                stud(g, nail + inside * 0.5, inside, 0.15);
                stud(g, nail, -inside, 0.15);
            }
        }
        // A batten behind closes the gap between the two.
        let batten = joint + along * 0.56 - inside * 0.1 + Vec3::Z * 1.24;
        let sides = [along * (span - 1.12), inside * 0.2, Vec3::Z * 0.4];
        timber(g, Mat::Oak, 0.5, batten, sides, 0.02);
    }
}

/// The domed iron head of a nail driven in at `p`.
fn stud(g: &mut Geo, p: Vec3, out: Vec3, r: f32) {
    kit::lathe(
        g,
        Mat::Steel,
        0.72,
        p,
        out,
        &[(r, 0.), (r * 0.8, r * 0.45), (0.01, r * 0.62)],
        6,
    );
}

/// A laid rope through `path` (0..1), its strands showing as a dark thread winding round it.
fn line(g: &mut Geo, steps: usize, r: f32, path: impl Fn(f32) -> Vec3) {
    const SIDES: usize = 8;
    let ring = |i: usize| {
        let t = i as f32 / steps as f32;
        let axis = (path((t + 0.02).min(1.)) - path((t - 0.02).max(0.))).normalize();
        let side = axis.cross(Vec3::Z).normalize();
        let up = side.cross(axis);
        let c = path(t);
        std::array::from_fn::<_, SIDES, _>(|k| {
            let (s, c2) = (k as f32 / SIDES as f32 * TAU).sin_cos();
            (c + (side * c2 + up * s) * r, side * c2 + up * s)
        })
    };
    let rings: Vec<_> = (0..=steps).map(ring).collect();
    for i in 0..steps {
        for k in 0..SIDES {
            let l = (k + 1) % SIDES;
            let corner = [rings[i][k], rings[i][l], rings[i + 1][l], rings[i + 1][k]];
            let (p, n) = (corner.map(|c| c.0), corner.map(|c| c.1));
            let shade = if (i + k) % 4 == 0 { 0.68 } else { 1.04 };
            let uv = p.map(|q| vec2(q.x + q.y, q.z));
            tinted(g, HEMP, |g| g.smooth(Mat::Sack, shade, &n, &p, &uv));
        }
    }
}

/// Timber for the shoring: boards on two bearers.
fn deliveries(g: &mut Geo) {
    let base = vec3(-3.85, 0.8, SOIL);
    for y in [0.5, 3.05] {
        let lo = base + vec3(-0.08, y, -0.12);
        kit::block(g, Mat::Oak, 0.9, lo, lo + vec3(1.72, 0.36, 0.38), 0.05);
    }
    for row in 0..3 {
        for col in 0..2 {
            let own = |k: f32| hash(vec2(row as f32 + k, col as f32 + 50.));
            let lo = base
                + vec3(
                    col as f32 * 0.79,
                    0.16 * (own(0.) - 0.5),
                    0.26 + row as f32 * 0.35,
                );
            let tone = 1.02 + 0.12 * (own(0.5) - 0.5);
            kit::block(g, Mat::Plank, tone, lo, lo + vec3(0.76, 3.9, 0.33), 0.06);
        }
    }
}

/// The way down: its feet on the pavement, its head against the left fence. All three openings
/// reach that far before their find shows.
fn ladder(g: &mut Geo, floor: f32) {
    let foot = vec3(2.7, -3.62, floor + 0.04);
    let rise = vec3(0., -1.05, 4.05 - floor);
    let side = Vec3::X * 0.22;
    let thickness = rise.normalize().cross(side.normalize()) * 0.2;
    for x in [-0.72, 0.72] {
        let rail = foot + Vec3::X * (x - 0.11);
        kit::cuboid(g, Mat::Oak, 1.08, rail, rise, side, thickness, 0.05);
    }
    for i in 1..=5 {
        let rung = foot + rise * (i as f32 / 5.7) + thickness * 0.5;
        let half = Vec3::X * 0.88;
        kit::rod(
            g,
            Mat::Plank,
            Mat::Endgrain,
            1.05,
            rung - half,
            rung + half,
            0.11,
            6,
        );
    }
}

/// The sun again, on a board fixed to the right-hand post once a dig is done.
fn sign(g: &mut Geo) {
    let centre = vec3(-POST, POST, SOIL + 3.1);
    let slab = |g: &mut Geo, mat, tone, size: Vec2, from: f32, to: f32| {
        let corner = centre - RIGHT * size.x + FRONT * from - Vec3::Z * size.y;
        let (wide, high) = (RIGHT * size.x * 2., Vec3::Z * size.y * 2.);
        kit::cuboid(g, mat, tone, corner, wide, high, FRONT * (to - from), 0.08);
    };
    // A cleat fills the corner between the post and the back of the board.
    slab(g, Mat::Oak, 0.86, vec2(0.74, 0.66), 0.12, 0.9);
    slab(g, Mat::Oak, 0.84, vec2(0.9, 0.9), 0.88, 1.1);
    for (x, z) in [(-0.7, -0.7), (0.7, -0.7), (-0.7, 0.7), (0.7, 0.7)] {
        stud(
            g,
            centre + RIGHT * x + Vec3::Z * z + FRONT * 1.1,
            FRONT,
            0.13,
        );
    }
    let paint = [(Mat::Sack, 1.14), (Mat::Sack, 1.04), (Mat::Sack, 1.1)];
    let cut = Inlay {
        r: 0.76,
        line: 0.025,
        short: 0.94,
        broad: 0.13,
    };
    g.one_part(|g| {
        tinted(g, vec3(1.08, 1.02, 0.88), |g| {
            sun(g, centre + FRONT * 1.115, RIGHT, Vec3::Z, cut, paint);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pose_keeps_to_the_site() {
        let half = crate::live3d::footprint_half(sim::Size::Small);
        for (i, pose) in model().poses.iter().enumerate() {
            let (lo, hi) = pose.bounds();
            assert!(lo.z > -0.05, "pose {i} reaches below ground: {lo}");
            assert!(
                lo.truncate().min_element() >= -half - 0.3
                    && hi.truncate().max_element() <= half + 0.3,
                "pose {i} is off its footprint: {lo} {hi}"
            );
        }
    }

    #[test]
    fn no_opening_undercuts_the_posts_or_the_rim() {
        for sections in [RAY, HUB, FULL] {
            for working in [false, true] {
                let cut = Cut { sections, working };
                let (left, right) = cut.ends();
                for i in 0..=100 {
                    let x = left.lerp(right, i as f32 / 100.);
                    let (rear, front) = cut.edges(x);
                    assert!(rear < front, "the opening is inside out at {x}");
                    assert!(front < FLAT - x.abs(), "the opening breaks the rim at {x}");
                    // The boards stand on the two rear sides, the posts at their ends.
                    let boards = (POST - 0.25) * SQRT_2;
                    assert!(
                        rear > x.abs() - boards,
                        "the opening undercuts the shoring at {x}"
                    );
                }
            }
        }
    }
}
