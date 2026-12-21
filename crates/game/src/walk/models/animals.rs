//! Source sculpts for the eye-level animal atlas. +X is the nose, Z is height.
//! The herd and walker units, footfalls and rack plane all live here.
#[cfg(test)]
mod bake;

use super::Animal;
use crate::{live3d::Geo, pixfolk};
use macroquad::prelude::*;
use vox::Mat::{self, *};
use vox::nature::{DONKEY_LOAD_Z, GRAZE, WALK_FRAMES};

// Keep the parts of the sculpt separate for painting. In particular the
// sprite artist needs to know which leg is on the far side of the body.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Leg { front: bool, left: bool },
    Body,
    Head,
    Muzzle,
    Eye,
    Nostril,
    Ear,
    Antler,
    Mane,
    Tail,
    Blanket,
    Tack,
}

#[derive(Default)]
struct Sculpt {
    geo: Geo,
    parts: Vec<Part>,
}

pub(super) fn animal_mesh(animal: Animal, frame: usize) -> Geo {
    sculpt(animal, frame).geo
}

fn sculpt(animal: Animal, frame: usize) -> Sculpt {
    let mut model = Sculpt::default();
    let step = [1., 0., -1., 0.][frame % WALK_FRAMES];
    match animal {
        Animal::Deer { stag } => deer(
            &mut model,
            if frame == GRAZE { 0. } else { step },
            stag,
            frame == GRAZE,
        ),
        Animal::Pig { .. } => pig(&mut model, step),
        Animal::Donkey { .. } | Animal::PackDonkey => {
            donkey(&mut model, step);
            if animal == Animal::PackDonkey {
                saddle(&mut model);
            }
        }
    }
    if animal.size() < 1. {
        for v in &mut model.geo.vertices {
            v.position *= animal.size();
        }
    }
    model
}

// Keep the neutral sculpt palette for inspection. The atlas painter takes
// its shading from the normals and adds the pixel-scale features separately.
fn paint(material: Mat) -> Vec3 {
    Vec3::from_array(pixfolk::walk_albedo((material, None)).map(f32::from))
}

fn face<const N: usize>(g: &mut Geo, color: Vec3, points: [Vec3; N]) {
    let normal = (points[2] - points[0])
        .cross(points[N - 1] - points[1])
        .normalize();
    let [r, green, b] = color.to_array().map(|c| c as u8);
    let base = g.vertices.len() as u32;
    g.vertices.extend(points.map(|position| Vertex {
        position,
        normal: normal.extend(0.),
        color: [r, green, b, 255],
        uv: Vec2::ZERO,
    }));
    for i in 1..N as u32 - 1 {
        g.indices.extend([base, base + i, base + i + 1]);
    }
}

// Cross sections run counter-clockwise looking from the far end of the loft.
// A broad plane on each side and a clipped corner keep the chunky silhouette.
fn oct(c: Vec3, u: Vec3, v: Vec3) -> [Vec3; 8] {
    let (a, b) = (u * 0.47, v * 0.4);
    [
        c - a - v,
        c + a - v,
        c + u - b,
        c + u + b,
        c + a + v,
        c - a + v,
        c - u + b,
        c - u - b,
    ]
}

fn loft<const N: usize>(g: &mut Geo, rings: &[[Vec3; N]], color: impl Fn(usize, usize) -> Vec3) {
    let mut start = rings[0];
    start.reverse();
    face(g, color(0, N / 4), start);
    for (i, pair) in rings.windows(2).enumerate() {
        let (a, b) = (&pair[0], &pair[1]);
        for j in 0..N {
            let k = (j + 1) % N;
            face(g, color(i, j), [a[j], a[k], b[k], b[j]]);
        }
    }
    face(g, color(rings.len() - 2, N / 4), rings[rings.len() - 1]);
}

/// From rump to breast (or poll to nose): distance, half-width, belly and back.
fn section(x: f32, w: f32, bottom: f32, top: f32) -> [Vec3; 8] {
    oct(
        vec3(x, 0., (top + bottom) * 0.5),
        Vec3::Y * w,
        Vec3::Z * ((top - bottom) * 0.5),
    )
}

/// As the body turns into the neck, follow both the brisket and the spine.
/// Building them in a single skin avoids a seam across the shoulders.
fn bend(x: f32, z: f32, back_x: f32, back_z: f32, width: f32) -> [Vec3; 8] {
    let a = vec3(x, 0., z);
    let b = vec3(back_x, 0., back_z);
    oct((a + b) * 0.5, Vec3::Y * width, (b - a) * 0.5)
}

fn coat(hair: Vec3, belly: Vec3, side: usize) -> Vec3 {
    match side {
        0 => belly,
        1 | 7 => hair.lerp(belly, 0.38),
        4 => hair * 0.92,
        _ => hair,
    }
}

/// A lock of hair, antler or tail. Keep the same side axis at each joint
/// to prevent the square section rolling as the path bends.
fn taper<const N: usize>(
    g: &mut Geo,
    across: Vec3,
    path: [(Vec3, f32); N],
    color: Vec3,
    tip: Vec3,
) {
    let rings: [_; N] = std::array::from_fn(|i| {
        let (p, r) = path[i];
        let axis = path[(i + 1).min(N - 1)].0 - path[i.saturating_sub(1)].0;
        let v = axis.cross(across).normalize() * r;
        let u = v.cross(axis).normalize() * r;
        [p - u - v, p + u - v, p + u + v, p - u + v]
    });
    loft(g, &rings, |i, _| if i == N - 2 { tip } else { color });
}

/// A cupped ear: folded rim, shadowed hollow, and a ridge down the back.
fn ear(g: &mut Geo, root: Vec3, tip: Vec3, width: f32, hair: Vec3, lining: Vec3, tilt: f32) {
    let d = tip - root;
    let u = d.cross(vec3(1., root.y.signum() * 0.72, tilt)).normalize() * width;
    let n = u.cross(d).normalize();
    let a = root + d * 0.32;
    let b = root + d * 0.63;
    let rim = [root, a + u * 0.89, b + u, tip, b - u, a - u * 0.89];
    let mid = root + d * 0.5;
    let inner = rim.map(|p| mid + (p - mid) * 0.71 - n * 0.022);
    for j in 0..6 {
        let k = (j + 1) % 6;
        let edge = if j == 2 || j == 3 { hair * 0.69 } else { hair };
        face(g, edge, [rim[j], rim[k], inner[k], inner[j]]);
        face(g, lining, [inner[j], inner[k], mid - n * 0.105]);
        face(g, edge, [rim[k], rim[j], mid - n * 0.22]);
    }
}

/// A dark eye or nostril sunk into a sloping cheek. The upper corner of
/// the eye catches a single pale glint.
fn mark(g: &mut Geo, at: Vec3, normal: Vec3, radius: Vec2, eye: bool) {
    let n = normal.normalize();
    let right = Vec3::Z.cross(n).normalize();
    let u = right * radius.x;
    let v = n.cross(right) * radius.y;
    let dark = paint(Dark) * if eye { 0.64 } else { 1.15 };
    // Make the catchlight one facet of the eye so it never separates from
    // the surface in profile or flickers against it at a distance.
    let c = at + n * if eye { 0.054 } else { 0.032 };
    let rim = oct(c, u * 0.97, v * 0.97);
    for j in 0..8 {
        face(g, dark, [rim[(j + 1) % 8], rim[j], at - n * 0.15]);
    }
    if !eye {
        face(g, dark, rim);
        return;
    }
    let p = c + v * 0.34 - u * normal.y.signum() * 0.25;
    let (a, b) = (u * 0.21, v * 0.20);
    let glint = [p - a - b, p + a - b, p + a + b, p - a + b];
    face(g, paint(Plaster) * 1.3, glint);
    for j in 0..4 {
        let k = (j + 1) % 4;
        face(g, dark, [rim[2 * j], rim[2 * j + 1], glint[k], glint[j]]);
        face(g, dark, [rim[2 * j + 1], rim[2 * k], glint[k]]);
    }
}

/// The diagonal pairs reach together. A standing animal uses the same planted
/// feet as the passing frames, with its hocks still bent.
fn legs(model: &mut Sculpt, animal: Animal, step: f32, hair: Vec3) {
    let Sculpt { geo: g, parts } = model;
    let (back, front, span, stride, height, width) = match animal {
        Animal::Deer { .. } => (-1.5, 1.5, 0.55, 0.9, 3.95, 0.85),
        Animal::Pig { .. } => (-1.4, 1., 0.55, 0.45, 1.45, 0.87),
        _ => (-1.5, 1., 0.50, 0.8, 3.17, 1.06),
    };
    let hoof = paint(Dark) * 1.35;
    for (x, dir) in [(back, -1.), (front, 1.)] {
        for s in [-1., 1.] {
            let swing = s * dir * step * stride;
            let y = span * s;
            let ring = |dx: f32, z: f32, rx: f32, ry: f32| {
                let p = vec3(x + dx, y, z * height);
                let a = Vec3::X * (rx * width);
                let b = Vec3::Y * (ry * width);
                [
                    p - a - b * 0.64,
                    p + a * 0.55 - b,
                    p + a - b * 0.52,
                    p + a + b * 0.52,
                    p + a * 0.55 + b,
                    p - a + b * 0.64,
                ]
            };
            let shoe = ring(swing + 0.07, 0., 0.35, 0.28);
            let top = ring(swing, 0.095, 0.245, 0.235);
            if matches!(animal, Animal::Pig { .. }) {
                loft(
                    g,
                    &[
                        shoe,
                        ring(swing, 0.20, 0.25, 0.24),
                        ring(swing * 0.6, 0.49, 0.26, 0.24),
                        ring(-dir * 0.09, 0.83, 0.37, 0.27),
                        ring(-dir * 0.08, 1.13, 0.34, 0.23),
                    ],
                    |i, _| if i == 0 { hoof } else { hair * 0.91 },
                );
            } else {
                let hind = dir < 0.;
                let hock = if hind { -0.25 } else { 0.08 };
                let knee = if hind { 0.31 } else { -0.19 };
                loft(
                    g,
                    &[
                        shoe,
                        top,
                        ring(swing * 0.95 - 0.085, 0.16, 0.17, 0.17),
                        ring(swing * 0.61 + hock, 0.45, 0.22, 0.20),
                        ring(
                            swing * 0.30 + knee,
                            0.70,
                            if hind { 0.37 } else { 0.26 },
                            0.28,
                        ),
                        ring(
                            if hind { 0. } else { -0.12 },
                            0.89,
                            if hind { 0.68 } else { 0.40 },
                            if hind { 0.39 } else { 0.31 },
                        ),
                        ring(-dir * 0.17, 1.05, 0.34, 0.21),
                    ],
                    |i, _| match i {
                        0 => hoof,
                        1 => hair * 0.54,
                        2 => hair * 0.83,
                        _ => hair,
                    },
                );
            }
            parts.resize(
                g.vertices.len(),
                Part::Leg {
                    front: dir > 0.,
                    left: s > 0.,
                },
            );
        }
    }
}

fn deer(model: &mut Sculpt, step: f32, stag: bool, grazing: bool) {
    let hair = paint(Coat) * 1.12;
    let cream = paint(Plaster) * 1.04;
    legs(model, Animal::Deer { stag }, step, hair);
    let Sculpt { geo: g, parts } = model;
    let (neck, head, pitch) = if grazing {
        (
            [
                bend(1.32, 3.04, 1.28, 5.12, 0.96),
                bend(1.72, 3.17, 1.88, 5.01, 0.85),
                bend(1.90, 3.05, 2.52, 4.52, 0.68),
                bend(2.04, 2.78, 2.95, 3.82, 0.56),
                bend(2.17, 2.23, 3.05, 2.65, 0.48),
                bend(2.27, 1.52, 3.07, 1.67, 0.41),
            ],
            vec3(2.76, 0., 1.47),
            0.95,
        )
    } else {
        (
            [
                bend(1.28, 3.04, 0.78, 5.04, 0.97),
                bend(1.91, 3.24, 0.98, 5.11, 0.90),
                bend(2.16, 3.96, 1.10, 5.23, 0.79),
                bend(2.32, 4.84, 1.25, 5.48, 0.66),
                bend(2.48, 5.79, 1.42, 6.11, 0.50),
                bend(2.61, 6.80, 1.83, 6.99, 0.44),
            ],
            vec3(2.29, 0., 6.96),
            0.12,
        )
    };
    loft(
        g,
        &[
            section(-2.56, 0.60, 3.55, 4.67),
            section(-2.08, 0.90, 3.28, 4.94),
            section(-1.41, 1.01, 3.12, 5.13),
            section(-0.49, 0.93, 3.31, 4.98),
            section(0.52, 0.99, 3.09, 5.00),
            neck[0],
            neck[1],
            neck[2],
            neck[3],
            neck[4],
            neck[5],
        ],
        |i, j| match (i, j) {
            (0, 0..=3 | 5..=7) => cream * 1.14,
            (5..=7, 0..=1 | 7) => hair * 1.06,
            (8.., 1 | 7) => hair.lerp(cream, if i == 8 { 0.19 } else { 0.42 }),
            (7.., 4) => hair * 0.84,
            _ => coat(hair, cream, j),
        },
    );
    parts.resize(g.vertices.len(), Part::Body);
    // The white flag on the rump, with a darker top to the raised tail.
    loft(
        g,
        &[
            section(-2.89, 0.17, 4.84, 5.09),
            section(-2.56, 0.31, 4.36, 4.92),
            section(-2.33, 0.25, 4.31, 4.76),
        ],
        |_, j| {
            if (3..=5).contains(&j) {
                hair * 0.88
            } else {
                cream
            }
        },
    );
    parts.resize(g.vertices.len(), Part::Tail);

    let start = g.vertices.len();
    loft(
        g,
        &[
            section(-0.60, 0.39, -0.29, 0.36),
            section(-0.21, 0.63, -0.59, 0.72),
            section(0.30, 0.64, -0.56, 0.63),
            section(0.79, 0.43, -0.49, 0.26),
            section(1.23, 0.34, -0.41, 0.10),
        ],
        |_, j| coat(hair, cream, j),
    );
    parts.resize(g.vertices.len(), Part::Head);
    let nose = paint(Dark);
    loft(
        g,
        &[
            section(1.00, 0.33, -0.23, 0.215),
            section(1.24, 0.35, -0.32, 0.16),
            section(1.45, 0.25, -0.26, 0.06),
        ],
        |_, j| if j == 4 { nose * 1.43 } else { nose },
    );
    parts.resize(g.vertices.len(), Part::Muzzle);
    for s in [-1., 1.] {
        mark(
            g,
            vec3(0.47, 0.56 * s, 0.12),
            vec3(0.54, s, 0.14),
            vec2(0.163, 0.18),
            true,
        );
        parts.resize(g.vertices.len(), Part::Eye);
        ear(
            g,
            vec3(-0.29, s * 0.33, 0.35),
            if grazing {
                vec3(-1.09, s * 1.40, 0.73 + s * 0.16)
            } else {
                vec3(-0.58, s * 1.49, 1.04 + s * 0.09)
            },
            0.34,
            hair,
            cream * 0.98,
            if grazing { 1.41 } else { 0. },
        );
        parts.resize(g.vertices.len(), Part::Ear);
        if stag {
            // Brow tine first, a swept main beam and an open fork at the crown.
            let p = |x, y, z| vec3(x, s * y, z);
            let wood = paint(Bark).lerp(paint(Canvas), 0.34);
            let polish = paint(Canvas) * 1.08;
            let brow = p(0.06, 0.53, 1.09);
            let fork = p(-0.38, 1.03, 1.55);
            taper(
                g,
                Vec3::Y,
                [
                    (p(-0.02, 0.32, 0.47), 0.148),
                    (brow, 0.126),
                    (fork, 0.105),
                    (p(-0.81, 1.55, 1.94), 0.078),
                    (p(-0.87, 1.67, 2.37 + s * 0.07), 0.022),
                ],
                wood,
                polish,
            );
            taper(
                g,
                Vec3::Y,
                [
                    (brow, 0.109),
                    (p(0.43, 0.48, 1.35), 0.08),
                    (p(0.57, 0.35, 1.69), 0.024),
                ],
                wood,
                polish,
            );
            taper(
                g,
                Vec3::Y,
                [
                    (fork, 0.092),
                    (p(-0.12, 1.02, 1.89), 0.077),
                    (p(-0.05, 0.91, 2.25 - s * 0.08), 0.025),
                ],
                wood,
                polish,
            );
            parts.resize(g.vertices.len(), Part::Antler);
        }
    }
    pose_head(g, start, head, pitch);
}

fn pose_head(g: &mut Geo, start: usize, base: Vec3, pitch: f32) {
    let q = Quat::from_rotation_y(pitch);
    for v in &mut g.vertices[start..] {
        v.position = base + q * v.position;
        v.normal = (q * v.normal.truncate()).extend(v.normal.w);
    }
}

fn pig(model: &mut Sculpt, step: f32) {
    let pink = paint(Pig) * 1.10;
    let rose = pink.lerp(paint(Banner), 0.52);
    let belly = pink.lerp(paint(Plaster), 0.37);
    legs(model, Animal::Pig { young: false }, step, pink);
    let Sculpt { geo: g, parts } = model;
    loft(
        g,
        &[
            section(-2.20, 0.52, 1.31, 2.09),
            section(-1.85, 0.92, 0.93, 2.47),
            section(-1.26, 1.06, 0.80, 2.63),
            section(-0.15, 1.09, 0.69, 2.65),
            section(0.76, 1.03, 0.77, 2.48),
            // The dip at the shoulder leads into the cheeks.
            section(1.28, 0.85, 1.08, 2.38),
            section(1.66, 0.84, 1.12, 2.57),
            section(1.98, 0.77, 1.11, 2.50),
            section(2.40, 0.54, 1.23, 2.13),
            section(2.56, 0.33, 1.39, 1.93),
        ],
        |_, j| coat(pink, belly, j),
    );
    parts.resize(g.vertices.len(), Part::Body);
    loft(
        g,
        &[
            section(2.29, 0.40, 1.37, 1.95),
            section(2.69, 0.45, 1.32, 2.05),
            section(2.81, 0.39, 1.41, 2.00),
        ],
        |i, j| {
            if i == 0 && j == 0 {
                rose * 0.68
            } else if i == 0 {
                pink * 0.86
            } else {
                rose * 1.14
            }
        },
    );
    parts.resize(g.vertices.len(), Part::Muzzle);
    for s in [-1., 1.] {
        mark(
            g,
            vec3(2.80, s * 0.18, 1.70),
            Vec3::X,
            vec2(0.068, 0.112),
            false,
        );
        parts.resize(g.vertices.len(), Part::Nostril);
        mark(
            g,
            vec3(2.21, s * 0.62, 1.98),
            vec3(0.72, s, 0.29),
            vec2(0.123, 0.148),
            true,
        );
        parts.resize(g.vertices.len(), Part::Eye);
        ear(
            g,
            vec3(1.54, s * 0.46, 2.25),
            vec3(1.83 + s * 0.12, s * 0.95, 2.92 + s * 0.03),
            0.35,
            pink,
            rose,
            0.16,
        );
        parts.resize(g.vertices.len(), Part::Ear);
    }
    // A real loop, visible from behind as well as over the rump.
    let p = |x: f32, z| vec3(x, (-x - 2.10) * (1.09 + step * 0.16), z);
    taper(
        g,
        Vec3::Y,
        [
            (p(-2.07, 1.94), 0.087),
            (p(-2.39, 2.03), 0.074),
            (p(-2.58, 2.31), 0.071),
            (p(-2.48, 2.53), 0.067),
            (p(-2.27, 2.46), 0.061),
            (p(-2.29, 2.24), 0.057),
            (p(-2.52, 2.19), 0.041),
        ],
        pink * 0.93,
        rose,
    );
    parts.resize(g.vertices.len(), Part::Tail);
}

fn donkey(model: &mut Sculpt, step: f32) {
    let grey = paint(Hide) * 1.14;
    let cream = paint(Plaster) * 0.98;
    let mane = paint(Dark) * 1.48;
    legs(model, Animal::Donkey { young: false }, step, grey);
    let Sculpt { geo: g, parts } = model;
    loft(
        g,
        &[
            section(-2.59, 0.54, 2.93, 3.90),
            section(-2.14, 0.92, 2.49, 4.27),
            section(-1.51, 1.06, 2.33, 4.38),
            section(-0.50, 1.11, 2.15, 4.23),
            section(0.32, 1.08, 2.20, 4.25),
            bend(1.09, 2.24, 0.69, 4.31, 1.00),
            bend(1.69, 2.51, 0.93, 4.37, 0.89),
            bend(1.98, 3.15, 1.06, 4.50, 0.79),
            bend(2.24, 3.94, 1.27, 4.86, 0.67),
            bend(2.52, 4.63, 1.76, 5.20, 0.46),
        ],
        |i, j| coat(grey, if i < 5 { cream } else { grey * 1.17 }, j),
    );

    parts.resize(g.vertices.len(), Part::Body);
    // A short, bristly mane along the crest of the neck.
    let crest = |x, z, w| {
        let c = vec3(x, 0., z);
        let y = Vec3::Y * w;
        let up = vec3(-0.35, 0., 0.23);
        [c - y, c + y, c + y * 0.79 + up, c - y * 0.79 + up]
    };
    loft(
        g,
        &[
            crest(1.06, 4.09, 0.16),
            crest(1.15, 4.53, 0.21),
            crest(1.36, 4.73, 0.19),
            crest(1.43, 5.04, 0.23),
            crest(1.85, 5.40, 0.18),
            crest(2.16, 5.36, 0.14),
        ],
        |_, j| if j == 2 { mane * 1.33 } else { mane },
    );

    parts.resize(g.vertices.len(), Part::Mane);
    let start = g.vertices.len();
    loft(
        g,
        &[
            section(-0.58, 0.40, -0.41, 0.37),
            section(-0.23, 0.62, -0.73, 0.64),
            section(0.30, 0.64, -0.59, 0.63),
            section(0.71, 0.48, -0.52, 0.37),
            section(1.10, 0.41, -0.47, 0.29),
        ],
        |_, j| coat(grey, grey * 1.26, j),
    );
    parts.resize(g.vertices.len(), Part::Head);
    loft(
        g,
        &[
            section(0.72, 0.45, -0.54, 0.16),
            section(1.02, 0.56, -0.56, 0.34),
            section(1.37, 0.52, -0.55, 0.29),
            section(1.52, 0.36, -0.39, 0.15),
        ],
        |_, j| if j == 0 { cream * 0.75 } else { cream },
    );
    parts.resize(g.vertices.len(), Part::Muzzle);
    for s in [-1., 1.] {
        mark(
            g,
            vec3(0.46, s * 0.57, 0.10),
            vec3(0.51, s, 0.18),
            vec2(0.153, 0.181),
            true,
        );
        parts.resize(g.vertices.len(), Part::Eye);
        mark(
            g,
            vec3(1.43, s * 0.43, 0.01),
            vec3(1., s, 0.20),
            vec2(0.094, 0.123),
            false,
        );
        parts.resize(g.vertices.len(), Part::Nostril);
        ear(
            g,
            vec3(-0.27, s * 0.31, 0.39),
            vec3(-1.03 + s * 0.16, s * 0.93, 1.63 + s * 0.06),
            0.31,
            grey * 0.82,
            paint(Pig) * 0.80,
            0.,
        );
        parts.resize(g.vertices.len(), Part::Ear);
    }
    taper(
        g,
        Vec3::Y,
        [
            (vec3(-0.34, 0., 0.53), 0.21),
            (vec3(0.13, 0., 0.71), 0.21),
            (vec3(0.46, 0.08, 0.41), 0.055),
        ],
        mane,
        mane,
    );
    parts.resize(g.vertices.len(), Part::Mane);
    pose_head(g, start, vec3(2.22, 0., 4.88), 0.29);
    taper(
        g,
        Vec3::Y,
        [
            (vec3(-2.35, 0., 3.81), 0.16),
            (vec3(-2.72, 0., 3.56), 0.126),
            (vec3(-2.85, 0.16 * step, 2.48), 0.084),
            (vec3(-2.97, 0.20 * step, 2.18), 0.17),
            (vec3(-3.01, 0.22 * step + 0.07, 1.73), 0.216),
            (vec3(-3.08, 0.26 * step + 0.14, 1.55), 0.105),
        ],
        mane,
        mane * 0.78,
    );
    parts.resize(g.vertices.len(), Part::Tail);
}

fn saddle(model: &mut Sculpt) {
    let Sculpt { geo: g, parts } = model;
    use crate::live3d::{Mat as M, kit};
    let cloth = paint(Banner).lerp(paint(Bark), 0.18);
    let trim = paint(Gold);
    let leather = paint(Bark) * 0.81;
    // Fold the cloth over the ribs. Leave the underside open to the cinch.
    let band = |y, z, dy, dz| {
        let c = vec3(-0.19, y, z);
        let u = -Vec3::X * 1.12;
        let v = vec3(0., dy, dz);
        [c - u - v, c + u - v, c + u + v, c - u + v]
    };
    loft(
        g,
        &[
            band(-1.22, 2.77, -0.09, 0.),
            band(-1.21, 2.91, -0.09, 0.),
            band(-1.17, 3.8, -0.09, 0.02),
            band(-0.70, 4.32, -0.055, 0.07),
            band(0., 4.39, 0., 0.09),
            band(0.70, 4.32, 0.055, 0.07),
            band(1.17, 3.8, 0.09, 0.02),
            band(1.21, 2.91, 0.09, 0.),
            band(1.22, 2.77, 0.09, 0.),
        ],
        |i, j| {
            if i == 0 || i == 7 {
                trim
            } else if j == 0 {
                cloth * 0.68
            } else {
                cloth
            }
        },
    );

    parts.resize(g.vertices.len(), Part::Blanket);
    // Two pairs of angled struts carry the rack above the withers.
    for s in [-1., 1.] {
        for x in [-0.75, 0.65] {
            taper(
                g,
                Vec3::X,
                [
                    (vec3(x, s * 0.78, 4.22), 0.139),
                    (vec3(x, s * 0.43, 5.19), 0.136),
                ],
                leather,
                paint(Beam),
            );
        }
        let strap = |y, z, dy, dz| {
            let c = vec3(0.46, s * y, z);
            let u = Vec3::X * 0.13;
            let v = vec3(0., s * dy, dz) * s;
            [c - u - v, c + u - v, c + u + v, c - u + v]
        };
        loft(
            g,
            &[
                strap(0.28, 2.14, 0., -0.052),
                strap(1.09, 2.46, 0.036, -0.036),
                strap(1.33, 2.88, 0.055, 0.),
                strap(1.30, 3.84, 0.055, 0.01),
                strap(0.77, 4.43, 0.03, 0.05),
                strap(0.56, 4.39, 0., 0.052),
            ],
            |_, _| leather,
        );
        let buckle = vec3(0.46, s * 1.36, 3.36);
        let size = vec3(0.18, 0.052, 0.12);
        kit::block(g, M::Gold, 0.83, buckle - size, buckle + size, 0.);
        kit::block(
            g,
            M::Oak,
            0.85,
            vec3(-1.13, s * 0.52 - 0.11, 4.93),
            vec3(1.07, s * 0.52 + 0.11, 5.19),
            0.,
        );
    }
    // The bottom of the carried ware rests on this plane (see PixelFolk::pack_lift).
    kit::block(
        g,
        M::Plank,
        0.91,
        vec3(-1.09, -0.89, DONKEY_LOAD_Z - 0.25),
        vec3(1.06, 0.89, DONKEY_LOAD_Z),
        0.063,
    );
    parts.resize(g.vertices.len(), Part::Tack);
}
