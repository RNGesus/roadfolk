//! The mines (coal, iron, gold, granite): a broad hill of split blocks with moss in
//! its seams, a heavy timber A-frame over the adit driven into its front with a short roof
//! running back into the rock, a lantern lit inside, rails running out to a loaded cart, pit
//! props leant by the mouth and a winding wheel on a headframe over the shaft on the hilltop, as
//! in the paintings they replace.
//!
//! The four share one model and differ in what they bring out: what the cart holds and what
//! shows in the rock (seams of coal, rust-red ore, glinting gold) — the granite mine cuts blocks
//! from its face, and has no shaft to wind.
use super::kit::{self, Gable};
use super::{Emit, Geo, Mat, Model, Rng};
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Deposit {
    Coal,
    Iron,
    Gold,
    Granite,
}

/// Where the adit's posts stand (its mouth), and the half width between them.
const MOUTH: f32 = 3.8;
const ADIT: f32 = 2.8;
/// How far right of the middle the adit is cut, towards the camera, so the hill to its left
/// rises beside it rather than in front of it.
const AY: f32 = 1.7;
/// Where the adit's roof runs back into the hill.
const BACK: f32 = 0.6;
/// Height of the posts.
const POST_H: f32 = 6.8;

impl Deposit {
    fn material(self) -> Mat {
        match self {
            Self::Iron => Mat::Ore,
            Self::Coal => Mat::Coal,
            Self::Gold => Mat::Gold,
            Self::Granite => Mat::Rock,
        }
    }

    fn seed(self) -> u64 {
        match self {
            Self::Coal => 0xC0A1,
            Self::Iron => 0x1205,
            Self::Gold => 0x601D,
            Self::Granite => 0x6A41,
        }
    }
}

/// Stepped shelves around the tunnel. Keep the two wings short of the spoil heap
/// and the timber rack. The winding gear stands on the unbroken crown between them.
fn hill(g: &mut Geo, deposit: Deposit) {
    #[derive(Clone, Copy)]
    enum Face {
        Bare,
        Moss(Vec3),
        Vein(Vec3),
        // Rich pockets oxidise the surrounding iron rock or expose gold.
        Pocket(Vec3),
    }
    use Face::*;

    let mut rng = Rng::new(deposit.seed());
    let (x, y) = (Vec3::X, Vec3::Y);
    let blocks = kit::outcrop(
        &mut rng,
        &[
            // Back. Break the long face with a taller corner and a lower shelf.
            (
                [-7.5, -3.8],
                [-7.3, 7.4],
                [0.0, 3.3],
                &[Bare, Bare, Vein(-x), Bare, Bare],
            ),
            ([-7.2, -3.7], [-7.5, 0.6], [2.4, 6.1], &[Bare, Vein(-x)]),
            (
                [-7.6, -3.9],
                [-0.5, 7.5],
                [2.6, 5.3],
                &[Bare, Bare, Moss(-x)],
            ),
            ([-7.4, -3.7], [-5.9, 0.1], [5.4, 8.2], &[Moss(-x), Bare]),
            ([-6.65, -3.9], [-0.7, 5.9], [4.6, 7.5], &[Pocket(-x), Bare]),
            // Solid heart up to the capstones bearing the headframe.
            ([-4.7, 0.1], [-5.2, 5.3], [0.0, 8.1], &[Bare; 2]),
            ([-6.3, -0.2], [-3.6, 0.4], [7.2, 10.8], &[Bare; 2]),
            ([-5.8, 0.0], [-0.5, 4.0], [7.2, 10.3], &[Moss(-x), Bare]),
            // Short shoulder behind the rack. Step down clear of the slate eaves.
            ([-4.7, 2.9], [4.9, 7.5], [0.0, 2.8], &[Bare; 3]),
            ([-4.9, 2.9], [4.9, 7.6], [2.1, 5.1], &[Bare, Bare, Vein(y)]),
            ([-5.4, -0.4], [4.6, 7.4], [4.0, 7.6], &[Moss(y), Bare]),
            ([-1.3, 2.0], [5.1, 7.1], [4.3, 6.4], &[Bare]),
            ([-5.1, -0.1], [3.2, 6.3], [6.9, 9.9], &[Moss(y), Pocket(y)]),
            // The long flank ends in two low, broad steps beside the cart.
            (
                [-4.7, 7.5],
                [-7.4, -4.2],
                [0.0, 2.9],
                &[Bare, Bare, Bare, Vein(x)],
            ),
            (
                [-4.9, 6.7],
                [-7.2, -4.3],
                [2.2, 4.5],
                &[Bare, Vein(-y), Bare, Moss(x)],
            ),
            (
                [-4.9, 3.9],
                [-7.3, -4.0],
                [3.7, 7.4],
                &[Bare, Moss(-y), Pocket(x)],
            ),
            (
                [-4.6, -0.1],
                [-5.7, -3.0],
                [6.4, 9.2],
                &[Pocket(-y), Moss(x)],
            ),
            ([-0.7, 2.9], [-5.0, -1.9], [0.0, 4.4], &[Bare; 2]),
            ([-0.8, 3.0], [-4.6, -2.0], [3.6, 6.6], &[Bare]),
        ],
    );
    for (b, face) in blocks {
        let rock = match deposit {
            Deposit::Coal => Mat::CoalRock,
            Deposit::Iron if matches!(face, Pocket(_)) => Mat::RustRock,
            _ => Mat::Rock,
        };
        let (vein, moss) = match face {
            Moss(dir) => (None, Some(dir)),
            Pocket(dir) if deposit != Deposit::Granite => (Some((dir, deposit.material())), None),
            // The low steps beside the cart and rack catch smaller flecks of
            // gold too. The rear stays quieter, with just its rich pockets.
            Vein(dir)
                if matches!(deposit, Deposit::Coal | Deposit::Iron)
                    || (deposit == Deposit::Gold && (dir == x || dir == y)) =>
            {
                (Some((dir, deposit.material())), None)
            }
            _ => (None, None),
        };
        b.build_ledge(g, &mut rng, rock, vein, moss);
        if deposit == Deposit::Gold && matches!(face, Pocket(_)) {
            // Reserve the old crystal cluster's draws (centre and four shards)
            // so the cuts and moss on every subsequent stone stay put.
            for _ in 0..(2 + 4 * 5) {
                rng.f();
            }
        }
    }
    kit::moss(g, &mut rng, vec3(7.3, -4.35, 0.0), Vec3::ZERO, 0.85);
}

/// Post bounds before moving the adit and its cart over to the cut.
fn portal_posts() -> [(Vec3, Vec3); 2] {
    [-ADIT - 0.45, ADIT + 0.45].map(|y| {
        (
            vec3(MOUTH - 0.5, y - 0.5, 0.0),
            vec3(MOUTH + 0.5, y + 0.5, POST_H),
        )
    })
}

pub fn model(deposit: Deposit) -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(deposit.seed());
    hill(&mut g, deposit);
    pit_props(&mut g);

    // The adit and all in front of it are built down the middle, then moved over to the cut.
    let start = g.vertices.len();
    // The adit: a dark tunnel into the hill, a timber set inside it, the floor trodden earth.
    kit::block(
        &mut g,
        Mat::Void,
        1.0,
        vec3(BACK - 1.0, -ADIT - 0.6, 0.0),
        vec3(BACK + 0.35, ADIT + 0.6, POST_H + 2.0),
        0.0,
    );
    kit::block(
        &mut g,
        Mat::Mud,
        0.6,
        vec3(BACK, -ADIT - 0.6, 0.0),
        vec3(MOUTH + 0.4, ADIT + 0.6, 0.08),
        0.0,
    );
    for side in [-1.0, 1.0] {
        let y = side * (ADIT + 0.36);
        kit::block(
            &mut g,
            Mat::DarkWood,
            0.76,
            vec3(BACK, y - 0.17, 0.0),
            vec3(MOUTH, y + 0.17, POST_H),
            0.03,
        );
    }
    let set = MOUTH - 2.4;
    for y in [-ADIT + 0.1, ADIT - 0.1] {
        kit::block(
            &mut g,
            Mat::Oak,
            0.55,
            vec3(set - 0.3, y - 0.3, 0.0),
            vec3(set + 0.3, y + 0.3, POST_H - 0.6),
            0.08,
        );
    }
    kit::block(
        &mut g,
        Mat::Oak,
        0.5,
        vec3(set - 0.35, -ADIT - 0.3, POST_H - 0.8),
        vec3(set + 0.35, ADIT + 0.3, POST_H - 0.2),
        0.08,
    );

    // The A-frame over the mouth: two stout posts and a lintel with corner braces, two heavy
    // rafters crossing over the apex, a collar and a king post, as painted.
    let roof_mat = Mat::Slate;
    let roof = Gable {
        centre: vec2((BACK + MOUTH) * 0.5, 0.0),
        ridge: Vec3::X,
        half_len: (MOUTH - BACK) * 0.5,
        half_span: ADIT + 0.9,
        eave: POST_H + 0.6,
        tile: roof_mat,
    };
    roof.build(&mut g, &mut rng);
    let apex = roof.ridge_z() + 0.9;
    let fx = MOUTH + 0.9;
    for (lo, hi) in portal_posts() {
        kit::block(
            &mut g,
            Mat::Oak,
            kit::jitter(&mut rng, 0.05),
            lo,
            hi,
            kit::BEVEL,
        );
        let y = (lo.y + hi.y) * 0.5;
        let inward = -y.signum();
        beam(
            &mut g,
            Mat::Oak,
            vec3(MOUTH + 0.3, y + inward * 0.35, POST_H - 1.6),
            vec3(MOUTH + 0.3, y + inward * 1.7, POST_H + 0.04),
            0.42,
        );
    }
    kit::block(
        &mut g,
        Mat::Oak,
        0.95,
        vec3(MOUTH - 0.45, -ADIT - 1.2, POST_H),
        vec3(MOUTH + 0.65, ADIT + 1.2, POST_H + 0.75),
        kit::BEVEL,
    );
    for s in [-1.0f32, 1.0] {
        let foot = vec3(fx, s * (ADIT + 1.6), POST_H + 0.3);
        let top = vec3(fx, 0.0, apex);
        let d = (top - foot).normalize();
        beam(&mut g, Mat::Oak, foot, top + d * 1.1, 0.85);
    }
    let collar = POST_H + 0.75 + (apex - POST_H - 0.75) * 0.45;
    let cw = (ADIT + 1.6) * (1.0 - (collar - POST_H - 0.3) / (apex - POST_H - 0.3));
    kit::block(
        &mut g,
        Mat::Oak,
        0.92,
        vec3(fx - 0.2, -cw, collar - 0.25),
        vec3(fx + 0.35, cw, collar + 0.3),
        kit::BEVEL,
    );
    kit::block(
        &mut g,
        Mat::Oak,
        0.9,
        vec3(fx - 0.25, -0.3, POST_H + 0.75),
        vec3(fx + 0.3, 0.3, apex - 0.4),
        kit::BEVEL,
    );
    kit::rod(
        &mut g,
        Mat::Bark,
        Mat::Endgrain,
        1.0,
        vec3(MOUTH - 0.6, 0.0, apex - 0.5),
        vec3(fx + 0.6, 0.0, apex - 0.5),
        0.45,
        12,
    );
    let flame = kit::lantern(
        &mut g,
        vec3(MOUTH - 0.4, -ADIT + 0.1, POST_H - 0.7),
        Vec3::Y,
    );

    track(&mut g, &mut rng);
    running_gear(&mut g);
    cart_body(&mut g, &mut rng);
    cart_load(&mut g, deposit);
    heap(&mut g, deposit);

    for v in &mut g.vertices[start..] {
        v.position.y += AY;
    }
    let flame = flame + Vec3::Y * AY;

    // A winding wheel on a headframe over the shaft on the hilltop (not for the granite mine,
    // which quarries its face).
    if deposit != Deposit::Granite {
        let (hx, top) = (-3.4, 15.8);
        for y in [-1.5, 1.5] {
            kit::block(
                &mut g,
                Mat::Oak,
                kit::jitter(&mut rng, 0.05),
                vec3(hx - 0.4, y - 0.4, 8.0),
                vec3(hx + 0.4, y + 0.4, top),
                kit::BEVEL,
            );
            beam(
                &mut g,
                Mat::Oak,
                vec3(hx + 3.0, y, 8.6),
                vec3(hx + 0.3, y, top - 1.2),
                0.5,
            );
        }
        kit::block(
            &mut g,
            Mat::Oak,
            0.95,
            vec3(hx - 0.5, -2.2, top - 0.1),
            vec3(hx + 0.5, 2.2, top + 0.6),
            kit::BEVEL,
        );
        kit::block(
            &mut g,
            Mat::Oak,
            0.9,
            vec3(hx - 0.45, -1.9, top - 5.2),
            vec3(hx + 0.45, 1.9, top - 4.6),
            kit::BEVEL,
        );
        let hub = vec3(hx, 0.0, top - 2.3);
        kit::wheel(&mut g, &mut rng, hub, Vec3::Y, 2.05, 0.45, 8);
        kit::rod(
            &mut g,
            Mat::Iron,
            Mat::Iron,
            1.0,
            hub - Vec3::Y * 1.6,
            hub + Vec3::Y * 1.6,
            0.13,
            6,
        );
        kit::rope(
            &mut g,
            Mat::Iron,
            hub + vec3(2.0, 0.0, 0.0),
            vec3(hx + 2.0, 0.0, 8.0),
            0.08,
        );
    }

    Model {
        geo: g,
        emitters: vec![(Emit::Glow, flame)],
        spin: None,
        lamp: Some((flame + vec3(0.6, 0.6, 0.0), 1.3)),
        ..Default::default()
    }
}

/// A square timber `w` thick from `a` to `b`, its faces square to the vertical plane through it.
fn beam(g: &mut Geo, mat: Mat, a: Vec3, b: Vec3, w: f32) {
    let d = b - a;
    let side = Vec3::Z.cross(d).normalize_or(Vec3::Y) * w;
    let up = d.cross(side).normalize() * w;
    kit::cuboid(
        g,
        mat,
        0.95,
        a - side * 0.5 - up * 0.5,
        d,
        side,
        up,
        kit::BEVEL,
    );
}

/// A trestle outside the right post. Each spare timber bears on the upper front
/// edge of its crossbar. Varying their run keeps the three feet and cut ends distinct.
fn pit_props(g: &mut Geo) {
    let (x, z, bevel) = (5.26, 3.52, 0.07);
    for y in [5.24, 7.45] {
        kit::block(
            g,
            Mat::Oak,
            0.89,
            vec3(x - 0.5, y - 0.21, 0.0),
            vec3(x - 0.08, y + 0.21, z - 0.4),
            bevel,
        );
    }
    kit::block(
        g,
        Mat::Oak,
        0.95,
        vec3(x - 0.56, 4.81, z - 0.44),
        vec3(x, 7.88, z),
        bevel,
    );
    for (y, slope, h, tone) in [
        (5.48, 0.51, 4.6, 1.01),
        (6.32, 0.45, 4.94, 0.88),
        (7.17, 0.41, 4.38, 1.08),
    ] {
        let foot = vec3(x + (z - bevel) * slope, y - 0.33, 0.0);
        kit::cuboid(
            g,
            Mat::Plank,
            tone,
            foot,
            vec3(-slope, 0.0, 1.0) * h,
            Vec3::Y * 0.66,
            vec3(1.0, 0.0, slope) * 0.48,
            0.06,
        );
    }
}

const GAUGE: f32 = 1.45; // centreline to either running surface
const RAIL_TOP: f32 = 0.42;
const WHEEL: f32 = 0.60;
const CART_X: f32 = 5.1;
const DECK: f32 = RAIL_TOP + 2.0 * WHEEL + 0.22;
const RIM: f32 = DECK + 1.68;

fn track(g: &mut Geo, rng: &mut Rng) {
    for k in 0..7 {
        let x = 1.46 + k as f32 * 1.04;
        kit::block(
            g,
            Mat::Oak,
            kit::jitter(rng, 0.08),
            vec3(x - 0.26, -GAUGE - 0.48, 0.0),
            vec3(x + 0.26, GAUGE + 0.48, 0.22),
            0.05,
        );
    }
    for y in [-GAUGE, GAUGE] {
        kit::block(
            g,
            Mat::Iron,
            1.2,
            vec3(BACK + 0.35, y - 0.13, 0.22),
            vec3(8.23, y + 0.13, RAIL_TOP),
            0.03,
        );
    }
}

/// Cast wheels with a raised tyre, recessed web and boss, outboard of the axle boxes.
fn running_gear(g: &mut Geo) {
    for x in [CART_X - 1.35, CART_X + 1.35] {
        let axle = vec3(x, 0.0, RAIL_TOP + WHEEL);
        kit::rod(
            g,
            Mat::Iron,
            Mat::Steel,
            0.94,
            axle - Vec3::Y * 1.78,
            axle + Vec3::Y * 1.78,
            0.13,
            8,
        );
        for side in [-1.0, 1.0] {
            let n = Vec3::Y * side;
            let bearing = axle + n * 0.94;
            kit::block(
                g,
                Mat::DarkWood,
                1.0,
                bearing - vec3(0.26, 0.19, 0.21),
                bearing + vec3(0.26, 0.19, WHEEL + 0.04),
                0.05,
            );
            let hub = axle + n * GAUGE;
            kit::lathe(
                g,
                Mat::Iron,
                1.25,
                hub,
                n,
                &[
                    (0.42, -0.17),
                    (WHEEL, -0.17),
                    (WHEEL, 0.17),
                    (0.42, 0.17),
                    (0.42, -0.17),
                ],
                12,
            );
            kit::lathe(
                g,
                Mat::Iron,
                0.74,
                hub,
                n,
                &[(0.16, -0.1), (0.43, -0.1), (0.43, 0.1), (0.16, 0.1)],
                12,
            );
            kit::lathe(
                g,
                Mat::Steel,
                0.7,
                hub,
                n,
                &[(0.2, -0.14), (0.24, 0.15), (0.19, 0.26), (0.12, 0.26)],
                8,
            );
        }
    }
}

/// An open tub. Each course of ironwork goes round the staves, with corner
/// straps fastening the two hoops. The bottom is the only full-width panel.
fn cart_body(g: &mut Geo, rng: &mut Rng) {
    let (l, w, thick) = (2.12, 1.64, 0.23);
    let centre = vec3(CART_X, 0.0, DECK);
    kit::block(
        g,
        Mat::DarkWood,
        0.9,
        centre - vec3(l, w, 0.2),
        centre + vec3(l, w, 0.0),
        0.04,
    );
    for (along, out, half, depth, count) in [
        (Vec3::X, Vec3::Y, l, w, 6),
        (Vec3::Y, Vec3::X, w - thick, l, 4),
    ] {
        for s in [-1.0, 1.0] {
            let n = out * s;
            let step = half * 2.0 / count as f32;
            let staves = g.vertices.len();
            for k in 0..count {
                let base = centre + n * (depth - thick) + along * (-half + step * k as f32);
                kit::cuboid(
                    g,
                    Mat::Plank,
                    kit::jitter(rng, 0.12),
                    base,
                    along * step,
                    n * thick,
                    Vec3::Z * (RIM - DECK),
                    0.046,
                );
            }
            // The scoured inside faces are dark even at the lip, where the sun
            // catches them. Leave the cut ends of each stave bright.
            for v in &mut g.vertices[staves..] {
                if v.normal.truncate().dot(n) < -0.5 {
                    v.color[..3].copy_from_slice(&Mat::DarkWood.rgb());
                }
            }
            let run = if along == Vec3::X { l + 0.08 } else { w };
            for z in [DECK - 0.1, RIM - 0.26] {
                kit::cuboid(
                    g,
                    Mat::Iron,
                    1.1,
                    vec3(CART_X, 0.0, z) + n * (depth - 0.02) - along * run,
                    along * run * 2.0,
                    n * 0.1,
                    Vec3::Z * 0.21,
                    0.02,
                );
            }
            for end in [-1.0, 1.0] {
                let strap = centre + n * (depth + 0.05) + along * ((run - 0.34) * end);
                kit::cuboid(
                    g,
                    Mat::Iron,
                    1.0,
                    strap - along * 0.12 - Vec3::Z * 0.1,
                    along * 0.24,
                    n * 0.1,
                    Vec3::Z * (RIM - DECK + 0.08),
                    0.02,
                );
                for h in [0.02, RIM - DECK - 0.16] {
                    kit::disc(
                        g,
                        Mat::Steel,
                        0.86,
                        strap + n * 0.11 + Vec3::Z * h,
                        n,
                        0.078,
                        6,
                    );
                }
            }
        }
    }
}

fn cart_load(g: &mut Geo, deposit: Deposit) {
    let rng = &mut Rng::new(deposit.seed());
    let centre = vec3(CART_X, 0.0, DECK);
    if deposit == Deposit::Granite {
        for (x, y, z, h) in [
            (-1.18, -0.62, 0.0, 1.52),
            (0.0, -0.62, 0.0, 1.52),
            (1.18, -0.62, 0.0, 1.52),
            (-1.18, 0.62, 0.0, 1.52),
            (0.0, 0.62, 0.0, 1.52),
            (1.18, 0.62, 0.0, 1.52),
            (-1.19, -0.62, 1.52, 1.1),
            (0.01, -0.62, 1.52, 1.05),
            (1.18, -0.62, 1.52, 0.94),
            (-0.85, 0.58, 1.52, 1.05),
            (0.42, 0.62, 1.52, 0.97),
        ] {
            let o = centre + vec3(x, y, z);
            kit::block(
                g,
                Mat::Rock,
                kit::jitter(rng, 0.08),
                o - vec3(0.57, 0.56, 0.0),
                o + vec3(0.57, 0.56, h),
                0.12,
            );
        }
        return;
    }
    // A bed of fines below the lip, then larger pieces piled up through the opening.
    // Leave the inside faces and a little dark space in the corners visible.
    let mat = deposit.material();
    let z = RIM - 0.52;
    kit::block(
        g,
        mat,
        0.59,
        centre - vec3(1.83, 1.35, 0.0),
        vec3(CART_X + 1.83, 1.35, z),
        0.15,
    );
    for (x, y, dz, r) in [
        (-1.31, -0.72, 0.0, 0.48),
        (-0.42, -0.80, 0.0, 0.57),
        (0.57, -0.60, 0.0, 0.63),
        (1.4, -0.8, 0.0, 0.41),
        (-1.17, 0.07, 0.0, 0.64),
        (-0.19, 0.12, 0.0, 0.64),
        (0.78, 0.28, 0.0, 0.58),
        (1.43, -0.02, 0.0, 0.41),
        (-1.33, 0.84, 0.0, 0.43),
        (-0.51, 0.74, 0.0, 0.51),
        (0.18, 0.89, 0.0, 0.43),
        (1.26, 0.82, 0.0, 0.5),
        (-0.84, -0.3, 0.53, 0.55),
        (0.03, -0.43, 0.55, 0.53),
        (0.91, -0.15, 0.48, 0.47),
        (0.06, 0.33, 0.59, 0.59),
        (-0.47, 0.03, 1.04, 0.42),
    ] {
        nugget(g, rng, mat, vec3(CART_X + x, y, z + dz), r);
    }
}

/// A fractured lump with a flat foot and a few angular facets round an off-centre peak.
fn nugget(g: &mut Geo, rng: &mut Rng, mat: Mat, at: Vec3, r: f32) {
    let turn = rng.range(0.0, std::f32::consts::TAU);
    let tone = kit::jitter(rng, 0.14);
    let peak = at
        + vec3(
            rng.range(-0.36, 0.36),
            rng.range(-0.36, 0.36),
            rng.range(1.2, 1.61),
        ) * r;
    let sides: [(Vec3, Vec3); 5] = std::array::from_fn(|i| {
        let d = kit::round(turn + i as f32 * std::f32::consts::TAU / 5.0 + rng.range(-0.16, 0.16));
        (
            at + d * r,
            at + (d * rng.range(0.59, 0.98) + Vec3::Z * rng.range(0.7, 1.30)) * r,
        )
    });
    g.one_part(|g| {
        for i in 0..sides.len() {
            let (a, b) = sides[i];
            let (c, d) = sides[(i + 1) % sides.len()];
            for ps in [[a, c, d], [a, d, b], [b, d, peak]] {
                let n = (ps[1] - ps[0]).cross(ps[2] - ps[0]).normalize();
                g.face(
                    mat,
                    tone * kit::jitter(rng, 0.07),
                    n,
                    &ps,
                    &ps.map(|p| vec2(p.x + p.z, p.y)),
                );
            }
        }
    });
}

/// Loose rock stacked just beyond the sleepers, clear of the wheels and the left post.
fn heap(g: &mut Geo, deposit: Deposit) {
    let rng = &mut Rng::new(deposit.seed() ^ 0xD163);
    let at = vec3(6.39, -3.74, 0.0);
    if deposit == Deposit::Granite {
        for (x, y, z) in [
            (-0.68, -0.66, 0.0),
            (0.68, -0.66, 0.0),
            (-0.68, 0.66, 0.0),
            (0.68, 0.66, 0.0),
            (0.0, 0.0, 1.12),
        ] {
            kit::cut_stone(g, rng, at + vec3(x, y, z), vec3(1.28, 1.23, 1.12));
        }
    } else {
        for (x, y, z, r) in [
            (-0.8, -0.52, 0.0, 0.62),
            (0.15, -0.77, 0.0, 0.67),
            (0.92, -0.26, 0.0, 0.52),
            (-0.93, 0.56, 0.0, 0.48),
            (0.02, 0.48, 0.0, 0.76),
            (0.91, 0.64, 0.0, 0.54),
            (-0.34, -0.24, 0.52, 0.77),
            (0.48, -0.09, 0.52, 0.58),
            (-0.42, 0.69, 0.45, 0.39),
            (1.28, -0.75, 0.0, 0.34),
            (0.24, 1.27, 0.0, 0.27),
            (-1.24, -0.03, 0.0, 0.38),
            (-0.15, 0.06, 1.19, 0.46),
        ] {
            nugget(g, rng, deposit.material(), at + vec3(x, y, z), r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kit::clears;

    const DEPOSITS: [Deposit; 4] = [
        Deposit::Coal,
        Deposit::Iron,
        Deposit::Gold,
        Deposit::Granite,
    ];

    #[test]
    fn iron_and_gold_cuts_share_every_edge_with_the_stone() {
        for deposit in [Deposit::Iron, Deposit::Gold] {
            let mut hill_geo = Geo::default();
            hill(&mut hill_geo, deposit);
            let mut edges = std::collections::HashSet::new();
            for tri in hill_geo.indices.as_chunks::<3>().0 {
                let vertices = tri.map(|i| &hill_geo.vertices[i as usize]);
                // The only other parts of the hill are the soft moss pads.
                if vertices[0].normal.w == Mat::Leaf.grain() as u8 as f32 {
                    continue;
                }
                let part = vertices[0].color[3];
                let [a, b, c] = vertices.map(|v| v.position);
                let area2 = (b - a).cross(c - a).length();
                for (p, q) in [(a, b), (b, c), (c, a)] {
                    // Twice the area divided by the edge length is the altitude.
                    assert!(
                        area2 > 0.02 * p.distance(q),
                        "{deposit:?} sliver in stone {part}"
                    );
                    if p.z == 0.0 && q.z == 0.0 {
                        continue; // Only the ground-level stones have an open foot.
                    }
                    let key = |p: Vec3| p.to_array().map(f32::to_bits);
                    assert!(
                        edges.insert((part, key(p), key(q))),
                        "{deposit:?} repeated edge in stone {part}"
                    );
                }
            }
            for &(part, a, b) in &edges {
                assert!(
                    edges.contains(&(part, b, a)),
                    "{deposit:?} crack in stone {part}"
                );
            }
        }
    }

    #[test]
    fn all_three_pit_props_and_their_support_clear_the_rock() {
        let mut rack = Geo::default();
        pit_props(&mut rack);
        let (lo, hi) = rack.bounds();
        let parts = rack.vertices.chunk_by(|a, b| a.color[3] == b.color[3]);
        let bar = parts
            .clone()
            .find(|part| part.iter().all(|v| v.position.z > 2.0))
            .expect("crossbar above both supports");
        let timbers: Vec<_> = parts
            .filter(|part| part.iter().any(|v| v.position.z > 4.0))
            .collect();
        assert_eq!(timbers.len(), 3);
        for timber in &timbers {
            assert!(
                timber.iter().any(|v| v.position.z < 0.04),
                "floating pit prop"
            );
            // At least one edge of the bar must touch the back plane of each
            // timber, and every other point on the bar must stay behind it.
            let back = timber
                .iter()
                .find(|v| v.normal.x < -0.8 && v.normal.z < -0.3)
                .expect("sloping back face");
            let gap = bar
                .iter()
                .map(|v| (v.position - back.position).dot(back.normal.truncate()))
                .fold(f32::MAX, f32::min);
            assert!(gap.abs() < 0.001, "prop misses its rest by {gap}");
        }
        for pair in timbers.windows(2) {
            let right = pair[0]
                .iter()
                .map(|v| v.position.y)
                .fold(f32::MIN, f32::max);
            assert!(pair[1].iter().all(|v| v.position.y > right + 0.05));
        }
        for deposit in DEPOSITS {
            let mut rock = Geo::default();
            hill(&mut rock, deposit);
            assert!(
                clears(&rock, lo - 0.05, hi + 0.05),
                "{deposit:?} reaches into the timber rack"
            );
            assert!(
                clears(
                    &rock,
                    vec3(BACK + 0.4, AY - 2.4, 0.0),
                    vec3(MOUTH, AY + 2.4, POST_H - 0.3)
                ),
                "{deposit:?} covers the adit"
            );
        }
    }

    #[test]
    fn both_portal_posts_and_the_spoil_pile_stand_clear_of_the_hill() {
        let offset = Vec3::Y * AY;
        for deposit in DEPOSITS {
            let mut rock = Geo::default();
            hill(&mut rock, deposit);
            for (lo, hi) in portal_posts() {
                assert!(
                    clears(&rock, lo + offset, hi + offset),
                    "{deposit:?} reaches into the portal post at {:?}",
                    lo + offset
                );
            }
            let mut spoil = Geo::default();
            heap(&mut spoil, deposit);
            let (lo, hi) = spoil.bounds();
            assert!(
                clears(&rock, lo + offset, hi + offset),
                "{deposit:?} buries the spoil pile"
            );
        }
    }

    #[test]
    fn wheels_land_on_the_rails_and_spoil_stays_outside_the_sleepers() {
        let mut rails = Geo::default();
        track(&mut rails, &mut Rng::new(1));
        let (lo, hi) = rails.bounds();
        let mut wheels = Geo::default();
        running_gear(&mut wheels);
        assert!((wheels.bounds().0.z - hi.z).abs() < 0.001);
        for x in [CART_X - 1.35, CART_X + 1.35] {
            for y in [-GAUGE, GAUGE] {
                assert!(x > lo.x && x < hi.x);
                assert!(rails.vertices.iter().any(|v| {
                    let p = v.position;
                    (p.z - hi.z).abs() < 0.001 && (p.y - y).abs() < 0.11
                }));
                // Both edges of the tyre bear at rail height, straddling its centre.
                for side in [-1.0, 1.0] {
                    assert!(wheels.vertices.iter().any(|v| {
                        let p = v.position;
                        (p.x - x).abs() < 0.01
                            && (p.z - hi.z).abs() < 0.001
                            && (p.y - y) * side > 0.1
                            && (p.y - y).abs() < 0.25
                    }));
                }
            }
        }
        for deposit in DEPOSITS {
            let mut spoil = Geo::default();
            heap(&mut spoil, deposit);
            assert!(
                spoil.bounds().1.y < lo.y,
                "{deposit:?} spills onto the track"
            );
        }
    }

    #[test]
    fn cart_is_open_and_the_load_straddles_the_rim() {
        let mut tub = Geo::default();
        cart_body(&mut tub, &mut Rng::new(1));
        let half = vec3(1.86, 1.40, 0.0);
        let centre = vec3(CART_X, 0.0, 0.0);
        assert!(clears(
            &tub,
            centre - half + Vec3::Z * (DECK + 0.001),
            centre + half + Vec3::Z * (RIM + 0.1)
        ));
        for deposit in DEPOSITS {
            let mut cargo = Geo::default();
            cart_load(&mut cargo, deposit);
            let (lo, hi) = cargo.bounds();
            assert!(
                (lo.z - DECK).abs() < 0.001 && hi.z > RIM + 0.5,
                "{deposit:?}"
            );
            assert!(
                cargo.vertices.iter().all(|v| (v.position - centre)
                    .abs()
                    .truncate()
                    .cmple(half.truncate())
                    .all()),
                "{deposit:?} spills over the side"
            );
        }
    }
}
