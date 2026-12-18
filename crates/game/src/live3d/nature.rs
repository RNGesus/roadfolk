//! Trees, stone heaps and grain fields for the illustrated style, modelled with the kit so they
//! stand among the live buildings in the same light and ink (docs/live3d-style.md).
//!
//! - **Oaks**: a short thick trunk on a flared foot of roots under a rounded crown of bevelled
//!   leaf cubes in clumps, dark olive underneath to yellow-green on top, as oak.png's.
//! - **Firs**: a short trunk under stepped tiers of deep green leaf cubes narrowing into a
//!   rounded cone, as pine.png's.
//! - **Stone heaps**: craggy grey outcrops well over a settler's height, fused into a few big
//!   lumps on bare earth with scree round the foot, cut down from the top as they are
//!   quarried (fresh cuts pale, the chips gathering).
//! - **Grain**: a ploughed bed (drawn flat under roads) and the
//!   plants in five stages, from the first green blades to a full, golden ripe field.
//!
//! Each species has [`OAKS`] or [`PINES`] grown crowns, built once and picked per node, and one
//! young tree.
//! The game picks a model by [`tree`], [`stones`] and [`field`], and scales trees and stones as it
//! scaled their paintings (growth, a little size per node, stones left).
use super::kit::{self, jitter};
use super::{Geo, Mat, Model, Rng};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

/// Grown oaks and firs: a few shapes each, picked per node.
pub const OAKS: usize = 3;
pub const PINES: usize = 3;
/// Stone heaps: shapes, and sizes as they are quarried down (see [`stone_size`]).
pub const STONE_SHAPES: usize = 6;
pub const STONE_SIZES: usize = 4;
/// Grain growth stages: sown, sprouting, young, tall and green, ripe.
pub const FIELD_STAGES: usize = 5;
/// A tree younger than this (of its time to grow up) is drawn from the young model.
pub const YOUNG_UNTIL: f32 = 0.4;
/// How big a young tree's model is against a grown one's; the game grows it from about half
/// of that to all of it while young.
pub const YOUNG_SIZE: f32 = 0.5;

/// The grain (vertex normal's w) of the leaf cubes, which the leaf light shades (see
/// [`leaf_cube`]).
pub const WALK_LEAF: f32 = 9.0;

/// The grain of thin things the sun shines through in the walk (grain, sailcloth, a flag's
/// cloth): lit on whichever side the eye sees, and glowing from behind where the sun is on the
/// other side. The map never sees their backs, so only the walk gives it.
pub const WALK_THIN: f32 = 10.0;

/// Which tree models are built for: the map's bake (seen from one side, from above: what is
/// never seen is left out), or the walk's perspective (all round).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Look {
    Map,
    Walk,
}

/// Every nature model, in the order the indices below count them: oaks, a young oak, firs, a
/// young fir, stone heaps (shape by shape, small to big), the field's soil, then the field's
/// stages.
pub fn models() -> Vec<Model> {
    let mut out = Vec::new();
    out.extend((0..OAKS).map(|v| oak(Look::Map, v)));
    out.push(young_oak(Look::Map));
    out.extend((0..PINES).map(fir));
    out.push(young_fir());
    for shape in 0..STONE_SHAPES {
        out.extend((0..STONE_SIZES).map(|size| stone_heap(shape, size)));
    }
    out.push(soil());
    out.extend((0..FIELD_STAGES).map(field_plants));
    // The game shades nature from its sprites' silhouettes, as it does the paintings.
    for m in &mut out {
        m.silhouette_shadow = true;
    }
    out
}

/// A tree for the walk's perspective, modelled all round.
pub fn walk_tree(pine: bool, variant: usize, young: bool) -> Model {
    match (pine, young) {
        (true, true) => young_fir(),
        (true, false) => fir(variant),
        (false, true) => young_oak(Look::Walk),
        (false, false) => oak(Look::Walk, variant),
    }
}

/// The index of a tree: `variant` picks one of the grown shapes (any number, wrapped).
pub fn tree(pine: bool, variant: usize, young: bool) -> usize {
    let (base, n) = if pine { (OAKS + 1, PINES) } else { (0, OAKS) };
    base + if young { n } else { variant % n }
}

/// The model that draws a tree on a node that picks `variant`, `growth` (0..1) of the way to
/// grown, and how much bigger than a grown tree's to draw it at that growth, given each model's
/// height on screen (`top`, see [`super::top`]; `None` while it isn't baked). A young model is
/// drawn as tall as its grown tree would be, so the tree doesn't jump when it swaps models.
/// `None` while the models it needs aren't baked.
pub fn tree_model(
    pine: bool,
    variant: usize,
    growth: f32,
    top: impl Fn(usize) -> Option<f32>,
) -> Option<(usize, f32)> {
    let grown = tree(pine, variant, false);
    let grown_top = top(grown)?;
    if growth >= YOUNG_UNTIL {
        return Some((grown, 1.0));
    }
    let young = tree(pine, variant, true);
    Some((young, grown_top / top(young)?))
}

/// The index of a stone heap of `shape` (wrapped) and size (see [`stone_size`]).
pub fn stones(shape: usize, size: usize) -> usize {
    OAKS + PINES + 2 + (shape % STONE_SHAPES) * STONE_SIZES + size.min(STONE_SIZES - 1)
}

/// The index of the ploughed soil under every field.
pub const SOIL: usize = OAKS + PINES + 2 + STONE_SHAPES * STONE_SIZES;

/// The index of the plants of a field at `stage` (see [`field_stage`]).
pub fn field(stage: usize) -> usize {
    SOIL + 1 + stage.min(FIELD_STAGES - 1)
}

/// The stage of a field `growth` (0..1) of the way to ripe: four growing stages, then ripe at 1.
pub fn field_stage(growth: f32) -> usize {
    if growth >= 1.0 {
        FIELD_STAGES - 1
    } else {
        ((growth.max(0.0) * (FIELD_STAGES - 1) as f32) as usize).min(FIELD_STAGES - 2)
    }
}

/// The heap size for a pile with `amount` stones left (1 to 8): a stub, two stages cut down,
/// or the whole outcrop.
pub fn stone_size(amount: u8) -> usize {
    (amount.max(1) as usize - 1) / 2
}

// ------------------------------------------------------------------ trees

/// Colours of the painted crowns: oak.png goes from dark olive underneath to yellow-green on
/// top, pine.png from deep to mid green.
const OAK_UNDER: Vec3 = Vec3::new(68.0, 98.0, 20.0);
const OAK_TOP: Vec3 = Vec3::new(192.0, 186.0, 38.0);
const FIR_UNDER: Vec3 = Vec3::new(22.0, 74.0, 64.0);
const FIR_TOP: Vec3 = Vec3::new(86.0, 142.0, 112.0);

/// The shape of an oak, as oak.png draws it: a short thick trunk on a flared foot of roots, and
/// a big rounded crown (centred `centre` high, `rx` across and `rz` up and down) of clusters of
/// bevelled leaf cubes `cube` on a side.
struct OakShape {
    seed: u64,
    girth: f32,
    centre: f32,
    rx: f32,
    rz: f32,
    cube: f32,
    roots: bool,
}

fn oak(look: Look, variant: usize) -> Model {
    let shape = match variant % OAKS {
        0 => OakShape {
            seed: 101,
            girth: 1.0,
            centre: 8.5,
            rx: 4.9,
            rz: 3.9,
            cube: 1.2,
            roots: true,
        },
        1 => OakShape {
            seed: 118,
            girth: 1.05,
            centre: 8.2,
            rx: 5.1,
            rz: 3.6,
            cube: 1.22,
            roots: true,
        },
        _ => OakShape {
            seed: 135,
            girth: 0.95,
            centre: 8.8,
            rx: 4.65,
            rz: 4.1,
            cube: 1.18,
            roots: true,
        },
    };
    broadleaf(look, &shape)
}

/// A young oak, [`YOUNG_SIZE`] of a grown one: a slim stem under a small crown of the same cubes.
fn young_oak(look: Look) -> Model {
    broadleaf(
        look,
        &OakShape {
            seed: 151,
            girth: 0.42,
            centre: 4.5,
            rx: 2.6,
            rz: 2.05,
            cube: 0.66,
            roots: false,
        },
    )
}

fn broadleaf(look: Look, o: &OakShape) -> Model {
    let mut rng = Rng::new(o.seed);
    let mut g = Geo::default();
    let r = o.girth;
    let top = o.centre - o.rz * 0.3;
    // The trunk: thick and short, flaring into its roots, as oak.png's.
    let trunk = [
        (r * 1.75, 0.0),
        (r * 1.3, 0.35),
        (r * 1.08, 0.9),
        (r, 1.8),
        (r * 0.92, top),
    ];
    kit::lathe(&mut g, Mat::Trunk, 1.0, Vec3::ZERO, Vec3::Z, &trunk, 10);
    if o.roots {
        let a0 = rng.range(0.0, TAU);
        for i in 0..5 {
            let a = a0 + i as f32 / 5.0 * TAU + rng.range(-0.3, 0.3);
            let d = vec3(a.cos(), a.sin(), 0.0);
            let from = d * r * 0.55 + Vec3::Z * (r * 1.3);
            let to = d * r * rng.range(1.9, 2.2) + Vec3::Z * 0.1;
            let len = (to - from).length();
            kit::lathe(
                &mut g,
                Mat::Trunk,
                0.96 * jitter(&mut rng, 0.05),
                from,
                to - from,
                &[
                    (r * 0.62, 0.0),
                    (r * 0.5, len * 0.45),
                    (r * 0.3, len * 0.85),
                    (r * 0.12, len),
                ],
                7,
            );
        }
    }
    // Two boughs forking into the crown, where its underside shows them.
    let fork = Vec3::Z * (o.centre - o.rz * 0.75);
    for k in [-1.0f32, 1.0] {
        let a = rng.range(0.0, 0.5) + if k > 0.0 { 0.3 } else { 1.9 };
        let to = Vec3::Z * o.centre + vec3(a.cos(), a.sin(), 0.0) * o.rx * 0.45;
        let len = (to - fork).length();
        kit::lathe(
            &mut g,
            Mat::Trunk,
            0.92,
            fork - Vec3::Z * r,
            to - fork + Vec3::Z * r,
            &[(r * 0.6, 0.0), (r * 0.32, len)],
            6,
        );
    }
    cube_crown(
        look,
        &mut g,
        &mut rng,
        Vec3::Z * o.centre,
        o.rx,
        o.rz,
        o.cube,
        (OAK_UNDER, OAK_TOP),
    );
    Model {
        geo: g,
        ..Default::default()
    }
}

/// Sets the colour of the vertices from `from` on (keeping their part).
fn paint(g: &mut Geo, from: usize, rgb: Vec3) {
    let c = rgb.clamp(Vec3::ZERO, Vec3::splat(255.0));
    for v in &mut g.vertices[from..] {
        v.color[0] = c.x as u8;
        v.color[1] = c.y as u8;
        v.color[2] = c.z as u8;
    }
}

/// A leaf cube from `lo` to `hi` (see [`leaf_box`]).
pub(super) fn leaf_cube(g: &mut Geo, lo: Vec3, hi: Vec3, rgb: Vec3, side: Vec3) {
    let d = hi - lo;
    leaf_box(
        g,
        lo,
        [Vec3::X * d.x, Vec3::Y * d.y, Vec3::Z * d.z],
        rgb,
        side,
    );
}

/// The buckets [`leaf_box`] packs a face's turn into.
const LEAF_TURNS: f32 = 256.0;

/// A leaf box from `o` along three square edges, its own part: its top `rgb`, its sides going
/// to `side`, as the painted leaf cubes are lit yellow on top and greener down their sides. A
/// plain box whose faces carry [`WALK_LEAF`], for the leaf light (`live3d::shaders::leaf_light`,
/// in the bake and the walk alike), which rounds its edges and shades its faces from where on
/// a face it is and which ways the face runs. Each face's `uv` holds both: `v` runs 0..1 up
/// the face (or along its second edge, on a top), `u` runs 0..1 along the edge square to that,
/// plus twice the bucket of that edge's turn round the normal (`leaf_frame` in the shaders).
pub(super) fn leaf_box(g: &mut Geo, o: Vec3, axes: [Vec3; 3], rgb: Vec3, side: Vec3) {
    let from = g.vertices.len();
    kit::cuboid(g, Mat::Foliage, 1.0, o, axes[0], axes[1], axes[2], 0.0);
    let len = axes.map(|a| a.length());
    let unit = [axes[0] / len[0], axes[1] / len[1], axes[2] / len[2]];
    for v in &mut g.vertices[from..] {
        let n = v.normal.truncate();
        let k = (0..3)
            .max_by(|&a, &b| n.dot(unit[a]).abs().total_cmp(&n.dot(unit[b]).abs()))
            .unwrap();
        let (mut i, mut j) = ((k + 1) % 3, (k + 2) % 3);
        if unit[i].z.abs() > unit[j].z.abs() + 1e-3 {
            std::mem::swap(&mut i, &mut j);
        }
        let p = v.position - o;
        let mut f = vec2(p.dot(unit[i]) / len[i], p.dot(unit[j]) / len[j]);
        let (mut tu, mut tv) = (unit[i], unit[j]);
        if tv.z < -1e-3 {
            tv = -tv;
            f.y = 1.0 - f.y;
        }
        if n.cross(tu).dot(tv) < 0.0 {
            tu = -tu;
            f.x = 1.0 - f.x;
        }
        let r1 = (if n.z.abs() < 0.9 { Vec3::Z } else { Vec3::X })
            .cross(n)
            .normalize();
        let r2 = n.cross(r1);
        let turn = tu.dot(r2).atan2(tu.dot(r1)).rem_euclid(TAU);
        let bucket = (turn / TAU * LEAF_TURNS).round() % LEAF_TURNS;
        v.uv = vec2(f.x + 2.0 * bucket, f.y);
        v.normal.w = WALK_LEAF;
    }
    paint(g, from, rgb);
    let side = side.clamp(Vec3::ZERO, Vec3::splat(255.0));
    for v in &mut g.vertices[from..] {
        let up = v.normal.z.clamp(0.0, 1.0);
        let c = side.lerp(
            Vec3::new(v.color[0] as f32, v.color[1] as f32, v.color[2] as f32),
            up * up,
        );
        v.color[0] = c.x as u8;
        v.color[1] = c.y as u8;
        v.color[2] = c.z as u8;
    }
}

/// A rounded crown of leaf blocks, as the paintings build theirs: blocks of eight small rounded
/// cubes (`s` on a side, one part, so the ink runs round the block) heaped over an egg round `centre`, `rx` across and `rz` up and down, on a dark heart
/// that fills what shows between them. The blocks sit where an even spiral over the egg puts
/// them, each shifted a little, so the crown is round like the painted one and every tree is its
/// own, never a grid. Each block is coloured by how high it is and how much it faces up, from
/// `under` to `top`, its sides greener than its top. On the map, blocks round the far side
/// (never seen) are left out.
#[allow(clippy::too_many_arguments)]
pub(super) fn cube_crown(
    look: Look,
    g: &mut Geo,
    rng: &mut Rng,
    centre: Vec3,
    rx: f32,
    rz: f32,
    s: f32,
    (under, top): (Vec3, Vec3),
) {
    let block = s * 2.0;
    let (hx, hz) = (rx - block * 0.6, rz - block * 0.6);
    let from = g.vertices.len();
    g.one_part(|g| {
        let profile: Vec<(f32, f32)> = (0..=6)
            .map(|i| {
                let a = -PI * 0.5 + PI * i as f32 / 6.0;
                (hx * a.cos(), hz * (1.0 + a.sin()))
            })
            .collect();
        kit::lathe(
            g,
            Mat::Foliage,
            1.0,
            centre - Vec3::Z * hz,
            Vec3::Z,
            &profile,
            10,
        );
    });
    paint(g, from, under * 0.75);
    let view = vec3(1.0, 1.0, 0.8).normalize();
    // Enough blocks to cover the egg the blocks' middles lie on.
    let (a, c) = (rx - block * 0.5, rz - block * 0.5);
    let area = 4.0 * PI * ((a * a * a * a + 2.0 * a * a * c * c) / 3.0).sqrt();
    let n = (area / (block * block) * 1.0).round() as usize;
    let golden = PI * (3.0 - 5f32.sqrt());
    let turn = rng.range(0.0, TAU);
    for i in 0..n {
        let dz = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
        let ring = (1.0 - dz * dz).max(0.0).sqrt();
        let ang = turn + i as f32 * golden + rng.range(-0.15, 0.15);
        let dir = vec3(ang.cos() * ring, ang.sin() * ring, dz);
        if look == Look::Map && dir.dot(view) < -0.4 {
            continue;
        }
        let on = vec3(dir.x * rx, dir.y * rx, dir.z * rz);
        let normal = vec3(on.x / (rx * rx), on.y / (rx * rx), on.z / (rz * rz)).normalize();
        let c = centre + on - normal * block * rng.range(0.45, 0.55)
            + vec3(
                rng.range(-0.08, 0.08),
                rng.range(-0.08, 0.08),
                rng.range(-0.08, 0.08),
            ) * block;
        let high = ((c.z - (centre.z - rz)) / (2.0 * rz)).clamp(0.0, 1.0);
        let t = (0.5 * high + 0.5 * (normal.z * 0.5 + 0.5))
            .clamp(0.0, 1.0)
            .powf(1.2);
        let rgb = under.lerp(top, t) * jitter(rng, 0.05);
        // Eight small cubes, two by two by two, each a little bigger or smaller than the next,
        // set a little off its place and its own shade, so the block reads as a clump of
        // cubes, never a grid. Cubes turned into the crown, or (on the map) away from the
        // camera behind the block, are never seen.
        g.one_part(|g| {
            // A darker heart, filling the gaps between the eight so no sky or branch shows
            // through: they read as cracks in one clump.
            let heart = Vec3::splat(s * 0.8);
            leaf_cube(g, c - heart, c + heart, rgb.lerp(under, 0.5), under);
            for q in 0..8 {
                let o = vec3(
                    if q & 1 == 0 { -1.0 } else { 1.0 },
                    if q & 2 == 0 { -1.0 } else { 1.0 },
                    if q & 4 == 0 { -1.0 } else { 1.0 },
                );
                if o.normalize().dot(normal) < -0.25
                    || (look == Look::Map && o.x < 0.0 && o.y < 0.0 && o.z < 0.0)
                {
                    continue;
                }
                let m = s * rng.range(0.84, 1.0);
                let off = vec3(
                    rng.range(-1.0, 1.0),
                    rng.range(-1.0, 1.0),
                    rng.range(-1.0, 1.0),
                ) * s
                    * 0.09
                    + normal * s * rng.range(-0.05, 0.08);
                let at = c + o * (s * 0.5 + 0.01) + off;
                let rgb = rgb * jitter(rng, 0.05);
                leaf_cube(
                    g,
                    at - Vec3::splat(m * 0.5),
                    at + Vec3::splat(m * 0.5),
                    rgb,
                    rgb.lerp(under, 0.15),
                );
            }
        });
    }
}

/// Two directions square to `n` and to each other.
fn basis(n: Vec3) -> (Vec3, Vec3) {
    let e1 = if n.z.abs() > 0.9 {
        Vec3::X
    } else {
        Vec3::Z.cross(n).normalize()
    };
    (e1, n.cross(e1).normalize())
}

/// One tier of a fir as `pine.png` lays it out: lobes fanning out from the trunk, each a pair
/// of bars of leaf cubes stepping down to the rim (see [`conifer`]).
struct Tier {
    /// The foot of its rim, where a lobe hangs as written.
    z: f32,
    /// How far out a lobe reaches, to the middle of its end cube.
    reach: f32,
    lobes: usize,
    /// Which way its first lobe points, in lobes from the viewer (0 = straight at the viewer,
    /// 0.5 = the viewer looks into the cleft between two).
    turn: f32,
}

/// A fir's layout, read off `pine.png` tier by tier, in model units.
struct FirPlan {
    tiers: &'static [Tier],
    /// The cross of four cubes round a raised one over the top tier: its foot.
    cross: f32,
    /// The cube on top: its foot and its top (the tree's height).
    top: (f32, f32),
    /// Each lobe's reach and hang are nudged by these in turn, a different start each tier,
    /// so the rim is as uneven as the painted one but always the same way.
    reach: &'static [f32],
    hang: &'static [f32],
}

/// The grown firs. The first is `pine.png` as drawn: four tiers of 9, 9, 7 and 5 lobes, the
/// lower two as wide as each other, a cross and a cube on top. The second is squatter, its
/// lowest tier wider and its lobes turned. The third is taller and slimmer, with a fifth tier.
const FIR_PLANS: [FirPlan; PINES] = [
    FirPlan {
        tiers: &[
            Tier {
                z: 3.9,
                reach: 3.6,
                lobes: 9,
                turn: 0.5,
            },
            Tier {
                z: 6.1,
                reach: 3.5,
                lobes: 9,
                turn: 0.0,
            },
            Tier {
                z: 8.6,
                reach: 2.4,
                lobes: 7,
                turn: 0.0,
            },
            Tier {
                z: 10.8,
                reach: 1.5,
                lobes: 5,
                turn: 0.0,
            },
        ],
        cross: 12.5,
        top: (13.8, 14.7),
        reach: &[0.0, -0.2, 0.1, -0.08, 0.05, -0.15, 0.08],
        hang: &[0.0, -0.08, 0.04, -0.12, 0.0, 0.05, -0.05],
    },
    FirPlan {
        tiers: &[
            Tier {
                z: 3.7,
                reach: 3.8,
                lobes: 10,
                turn: 0.0,
            },
            Tier {
                z: 5.8,
                reach: 3.4,
                lobes: 9,
                turn: 0.5,
            },
            Tier {
                z: 8.1,
                reach: 2.3,
                lobes: 7,
                turn: 0.25,
            },
            Tier {
                z: 10.2,
                reach: 1.4,
                lobes: 5,
                turn: 0.5,
            },
        ],
        cross: 11.8,
        top: (13.0, 13.9),
        reach: &[0.1, -0.2, -0.05, 0.15, -0.3, 0.0],
        hang: &[-0.1, 0.05, -0.2, 0.0, 0.1, -0.05],
    },
    FirPlan {
        tiers: &[
            Tier {
                z: 4.0,
                reach: 3.4,
                lobes: 9,
                turn: 0.0,
            },
            Tier {
                z: 6.0,
                reach: 3.35,
                lobes: 9,
                turn: 0.5,
            },
            Tier {
                z: 8.1,
                reach: 2.6,
                lobes: 8,
                turn: 0.0,
            },
            Tier {
                z: 10.1,
                reach: 1.95,
                lobes: 6,
                turn: 0.5,
            },
            Tier {
                z: 11.9,
                reach: 1.3,
                lobes: 5,
                turn: 0.0,
            },
        ],
        cross: 13.4,
        top: (14.6, 15.6),
        reach: &[-0.1, 0.1, -0.25, 0.05, 0.0, -0.15, 0.15, -0.05],
        hang: &[0.05, -0.2, 0.0, -0.1, 0.1, -0.15, 0.0, 0.05],
    },
];

/// The young fir: the painted one's last three tiers, small.
const YOUNG_FIR: FirPlan = FirPlan {
    tiers: &[
        Tier {
            z: 1.7,
            reach: 1.9,
            lobes: 7,
            turn: 0.5,
        },
        Tier {
            z: 3.0,
            reach: 1.35,
            lobes: 6,
            turn: 0.0,
        },
        Tier {
            z: 4.2,
            reach: 0.85,
            lobes: 5,
            turn: 0.0,
        },
    ],
    cross: 5.2,
    top: (5.9, 6.6),
    reach: &[0.0, -0.12, 0.06, -0.06],
    hang: &[0.0, -0.08, 0.04, -0.12, 0.0],
};

/// The size of the grown firs' cubes: a lobe's end is as wide as this and two of its bars, the
/// cube on top a little less, as `pine.png`'s.
const FIR_BLOCK: f32 = 1.2;

/// A fir as `pine.png` draws it: a short thick trunk under tiers of lobes, each tier an
/// umbrella of bars stepping down from the trunk to a lobed rim, the tiers narrowing up to a
/// cross of cubes and a cube on top. Each variant is laid out by hand in [`FIR_PLANS`].
fn fir(variant: usize) -> Model {
    let mut rng = Rng::new(211 + variant as u64 * 23);
    let mut g = Geo::default();
    conifer(
        &mut g,
        &mut rng,
        &FIR_PLANS[variant % PINES],
        1.15,
        FIR_BLOCK,
    );
    Model {
        geo: g,
        ..Default::default()
    }
}

/// A young fir, about [`YOUNG_SIZE`] of a grown one, its cubes smaller.
fn young_fir() -> Model {
    let mut rng = Rng::new(241);
    let mut g = Geo::default();
    conifer(&mut g, &mut rng, &YOUNG_FIR, 0.4, FIR_BLOCK * 0.62);
    Model {
        geo: g,
        ..Default::default()
    }
}

fn conifer(g: &mut Geo, rng: &mut Rng, plan: &FirPlan, girth: f32, b: f32) {
    let h = plan.top.1;
    // The trunk shows under the lowest tier, as pine.png's: thick, straight, a little flared.
    let z0 = plan.tiers[0].z;
    let trunk = [
        (girth * 1.35, 0.0),
        (girth * 1.1, 0.35),
        (girth, 1.0),
        (girth * 0.95, z0 + b),
        (girth * 0.6, h * 0.6),
    ];
    kit::lathe(g, Mat::Trunk, 1.0, Vec3::ZERO, Vec3::Z, &trunk, 8);
    for i in 0..4 {
        let a = 0.3 + i as f32 / 4.0 * TAU;
        let d = vec3(a.cos(), a.sin(), 0.0);
        let from = d * girth * 0.5 + Vec3::Z * (girth * 0.8);
        let to = d * girth * 1.45 + Vec3::Z * 0.08;
        let len = (to - from).length();
        kit::lathe(
            g,
            Mat::Trunk,
            0.92,
            from,
            to - from,
            &[
                (girth * 0.5, 0.0),
                (girth * 0.35, len * 0.6),
                (girth * 0.1, len),
            ],
            6,
        );
    }
    paint(g, 0, vec3(200.0, 122.0, 67.0));
    // Up the tree the blocks go from the shaded blue-green to the sunlit yellow-green, and out
    // a lobe from its root to its lit end.
    let colour = |z: f32, out: f32| {
        FIR_UNDER.lerp(FIR_TOP, (0.5 + 0.3 * (z / h) + 0.3 * out).clamp(0.0, 1.0))
    };
    // The viewer looks along -(1, 1): a lobe at turn 0 points at them.
    let front = PI * 0.25;
    // The stem the tiers grow from, dark, up through their hearts to the cross.
    let stem = vec3(b, b, 0.0) * 0.45;
    leaf_cube(
        g,
        Vec3::Z * z0 - stem,
        Vec3::Z * plan.cross + stem,
        FIR_UNDER,
        FIR_UNDER * 0.7,
    );
    for (i, tier) in plan.tiers.iter().enumerate() {
        // A tier as the painted ones: an umbrella of bars half a block wide running out from
        // the trunk, stepping down a cube at a time to the rim, so its top is rows of cubes
        // with grooves fanning between them. The bars go in lobes of two or three, the middle
        // ones reaching furthest, so the rim is lobed, with a notch between lobes.
        let w = b * 0.72;
        let run = w;
        let rise = b * 0.3;
        let end_high = b * 0.75;
        let per = TAU * tier.reach / tier.lobes as f32;
        let bars = ((per / w - 0.6).floor() as usize).clamp(2, 3);
        // The heart: dark, under the umbrella's middle and up to the next, so between the
        // tiers the walk sees shade round the trunk, never the trunk.
        let next = plan.tiers.get(i + 1).map_or(plan.cross, |t| t.z);
        let core = vec3(1.0, 1.0, 0.0) * (tier.reach * 0.3).max(b * 0.5);
        leaf_cube(
            g,
            Vec3::Z * (tier.z + b * 0.3) - core,
            Vec3::Z * (next + b * 0.3) + core,
            FIR_UNDER,
            FIR_UNDER * 0.7,
        );
        for l in 0..tier.lobes {
            let reach = tier.reach + plan.reach[(l + i * 3) % plan.reach.len()] * b;
            let hang = plan.hang[(l + i * 2) % plan.hang.len()] * b;
            let mid = front + (l as f32 + tier.turn) / tier.lobes as f32 * TAU;
            for k in 0..bars {
                let off = k as f32 - (bars - 1) as f32 * 0.5;
                let a = mid + off * w / tier.reach;
                let (d, t) = (vec3(a.cos(), a.sin(), 0.0), vec3(-a.sin(), a.cos(), 0.0));
                let end = reach + w * 0.5 - off.abs() * w * 0.5;
                // One of the pair hangs a little lower, the left or the right by turns.
                let foot = tier.z + hang - if (k + l) % 2 == 0 { 0.0 } else { b * 0.1 };
                // A hair apart per bar, so the tops of neighbouring bars, where they run
                // into each other by the trunk, never lie in one plane.
                let hair = k as f32 * 0.012;
                for j in 0.. {
                    let r1 = end - run * j as f32;
                    if r1 < tier.reach * 0.25 {
                        break;
                    }
                    let r0 = (r1 - run * if j == 0 { 1.0 } else { 1.04 }).max(tier.reach * 0.15);
                    let z0 = foot + rise * 0.6 * j as f32;
                    let z1 = foot + end_high + rise * j as f32 + hair;
                    let rgb = colour(z1, 1.0 - 0.15 * j as f32) * jitter(rng, 0.04);
                    leaf_box(
                        g,
                        d * r0 - t * (w * 0.47) + Vec3::Z * z0,
                        [d * (r1 - r0), t * (w * 0.94), Vec3::Z * (z1 - z0)],
                        rgb,
                        rgb.lerp(FIR_UNDER, 0.4),
                    );
                }
            }
        }
    }
    // The cross: four short lobes round a raised cube, the first at the viewer, and the tall
    // cube on top, a little narrower.
    let cube = |g: &mut Geo, x: Vec3, half: f32, tall: f32, rgb: Vec3| {
        leaf_cube(
            g,
            x - vec3(half, half, 0.0),
            x + vec3(half, half, tall),
            rgb,
            rgb.lerp(FIR_UNDER, 0.45),
        )
    };
    for l in 0..4 {
        let a = front + l as f32 / 4.0 * TAU;
        cube(
            g,
            vec3(a.cos(), a.sin(), 0.0) * b * 0.62 + Vec3::Z * plan.cross,
            b * 0.38,
            b * 0.8,
            colour(plan.cross + b, 0.9) * jitter(rng, 0.04),
        );
    }
    cube(
        g,
        Vec3::Z * (plan.cross + b * 0.3),
        b * 0.42,
        plan.top.0 - plan.cross,
        colour(plan.top.0, 0.8),
    );
    cube(
        g,
        Vec3::Z * plan.top.0,
        b * 0.46,
        plan.top.1 - plan.top.0,
        FIR_TOP,
    );
}

// ------------------------------------------------------------------ stones

/// One lump of a heap's rock: a column of irregular eight-sided rings rising from `at`,
/// narrowing and leaning as it goes up, so its sides break into the uneven facets of weathered
/// rock rather than the flat faces of a block.
#[derive(Clone, Copy)]
pub(super) struct Lump {
    /// Where its foot stands (on the ground, or on the lump it leans on).
    pub at: Vec3,
    /// Half its width at the foot.
    pub half: Vec2,
    pub height: f32,
    /// How far its top stands off its foot.
    pub lean: Vec2,
    /// What the masons leave of it, against the heap's cut: 1 = cut at the heap's cut height,
    /// more = it stands taller in every cut.
    pub hold: f32,
}

/// The rock of a heap of `shape`, before any of it is quarried, as the early games' quarry rock
/// stands well over a settler's head. Each shape is its own kind of outcrop, so a field of
/// heaps doesn't repeat: a tor (a tall crag with a fin of rock leaning off its top), twin crags,
/// a ridge of tilted slabs, a broad dome, a boulder split in two, and a crag with a capstone
/// overhanging it. Every one stands on a low bed of rock that fuses its lumps, with boulders in
/// front. The back of a heap is -x -y, away from the camera.
fn heap_rock(shape: usize) -> Vec<Lump> {
    let lump =
        |x: f32, y: f32, z: f32, hx: f32, hy: f32, h: f32, lx: f32, ly: f32, hold: f32| Lump {
            at: vec3(x, y, z),
            half: vec2(hx, hy),
            height: h,
            lean: vec2(lx, ly),
            hold,
        };
    let mut rock = vec![lump(0.2, 0.2, 0.0, 3.7, 3.5, 1.2, 0.0, 0.0, 9.0)];
    match shape % STONE_SHAPES {
        0 => rock.extend([
            // The tor: the crag, the fin on it, and a slab split off its face, so a crevice
            // runs down it; then its shoulders.
            lump(-1.3, -1.3, 0.0, 2.6, 2.4, 9.2, 0.3, -0.2, 1.0),
            lump(-1.5, -0.6, 6.4, 1.3, 0.75, 4.6, -0.7, -0.4, 0.9),
            lump(-0.2, -2.3, 0.0, 1.3, 1.1, 6.6, 0.4, 0.1, 1.05),
            lump(1.7, -1.0, 0.0, 1.9, 1.7, 5.2, -0.3, 0.1, 1.15),
            lump(-1.0, 1.8, 0.0, 1.8, 1.6, 4.1, 0.1, -0.3, 1.0),
        ]),
        1 => rock.extend([
            // Twin crags, a cleft between them, and a shoulder against both.
            lump(-2.0, -0.3, 0.0, 1.7, 1.7, 9.2, 0.3, -0.3, 1.0),
            lump(-0.2, -2.1, 0.0, 1.7, 1.6, 7.0, -0.2, 0.3, 1.05),
            lump(-1.9, 0.0, 7.2, 0.9, 0.8, 2.6, -0.4, 0.2, 0.95),
            lump(0.9, 0.5, 0.0, 1.7, 1.6, 3.6, -0.2, -0.2, 1.15),
        ]),
        2 => rock.extend([
            // A ridge of slabs across the back, tilted the same way, highest in the middle.
            lump(-2.7, 0.9, 0.0, 1.1, 1.4, 4.8, -0.8, -0.5, 1.1),
            lump(-1.8, -0.6, 0.0, 1.2, 1.4, 7.6, -0.9, -0.6, 1.0),
            lump(-0.6, -1.8, 0.0, 1.3, 1.3, 8.4, -0.9, -0.6, 0.95),
            lump(0.9, -2.7, 0.0, 1.2, 1.1, 5.6, -0.8, -0.5, 1.05),
            lump(0.6, 0.4, 0.0, 1.5, 1.4, 3.0, -0.3, -0.2, 1.2),
        ]),
        3 => rock.extend([
            // A broad dome of rock with a knob on its crown and a slab against its flank.
            lump(-0.7, -0.7, 0.0, 2.9, 2.8, 7.0, 0.1, 0.1, 1.0),
            lump(-1.0, -1.1, 6.4, 1.3, 1.2, 2.6, -0.2, 0.3, 0.95),
            lump(1.6, -1.9, 0.0, 1.3, 1.2, 4.2, 0.3, -0.2, 1.1),
        ]),
        4 => rock.extend([
            // One great boulder split in two, the halves leaning apart.
            lump(-2.0, -0.9, 0.0, 1.3, 2.3, 7.8, -0.8, 0.1, 1.0),
            lump(0.5, -1.0, 0.0, 1.1, 2.2, 6.6, 0.6, -0.2, 1.05),
            lump(-0.6, 1.9, 0.0, 1.6, 1.3, 3.4, 0.1, 0.2, 1.1),
        ]),
        _ => rock.extend([
            // A crag with a capstone overhanging it towards the camera, a shoulder beside.
            lump(-1.2, -1.5, 0.0, 2.2, 2.0, 6.9, 0.2, 0.2, 1.0),
            lump(-0.8, -1.1, 6.5, 2.0, 1.6, 2.8, 0.5, 0.4, 0.95),
            lump(1.7, -0.9, 0.0, 1.5, 1.6, 4.4, -0.2, 0.1, 1.1),
            lump(-1.7, 1.6, 0.0, 1.5, 1.4, 3.2, 0.2, -0.2, 1.05),
        ]),
    }
    // Boulders in front, low, so they are what is left last: two or three of five places,
    // picked per shape.
    let mut rng = Rng::new(733 + shape as u64 * 41);
    let spots = [
        (1.5, 1.6, 1.3, 2.4),
        (3.0, 0.7, 0.9, 1.5),
        (0.3, 3.1, 1.0, 1.7),
        (2.6, 2.4, 0.8, 1.3),
        (-1.6, 3.0, 0.9, 1.6),
    ];
    let first = (shape * 2) % spots.len();
    for k in 0..2 + shape % 2 {
        let (x, y, h, z) = spots[(first + k * 2) % spots.len()];
        let j = |r: &mut Rng| r.range(0.88, 1.12);
        rock.push(lump(
            x,
            y,
            0.0,
            h * j(&mut rng),
            h * 0.88 * j(&mut rng),
            z * j(&mut rng),
            rng.range(-0.15, 0.2),
            rng.range(-0.15, 0.2),
            1.1 + 0.1 * k as f32,
        ));
    }
    rock
}

/// The height the masons have cut a heap of `size` down to (0 = a stub, [`STONE_SIZES`] - 1 =
/// whole); each lump stands its [`Lump::hold`] times that at most.
fn heap_cut(size: usize) -> f32 {
    [1.7, 3.2, 5.6, f32::MAX][size.min(STONE_SIZES - 1)]
}

/// A heap of grey field rock as the early games stand theirs among the fields: not a pile of
/// loose stones but a craggy outcrop of the land, a few big lumps (each one part, so ink runs
/// only along the crevices between them), on a patch of bare earth with scree round its foot.
/// Quarried down (`size` 2, 1, 0) it is cut from the top: the crag goes first, each lump cut
/// flat where the masons stopped, the cut face pale and fresh, the chips gathering round the
/// foot.
pub(crate) fn stone_heap(shape: usize, size: usize) -> Model {
    Model {
        geo: heap(shape, size).0,
        ..Default::default()
    }
}

/// The geometry of [`stone_heap`], and how many of its vertices are rock (laid first, so a
/// test can check quarrying leaves the rock below the cut where it was).
fn heap(shape: usize, size: usize) -> (Geo, usize) {
    let cut = heap_cut(size);
    let mut g = Geo::default();
    for (i, l) in heap_rock(shape).iter().enumerate() {
        let top = (cut * l.hold - l.at.z).min(l.height);
        if top > 0.3 {
            crag(
                &mut g,
                &mut Rng::new(500 + shape as u64 * 97 + i as u64),
                l,
                top,
                Mat::Granite,
                [0.97, 0.95, 1.06, 0.9, 1.0, 0.92, 1.03, 0.98, 1.0, 0.94][i % 10],
            );
        }
    }
    let core = g.vertices.len();
    let mut rng = Rng::new(911 + shape as u64 * 31);
    // Bare earth round the foot, where nothing grows for the chips.
    g.one_part(|g| {
        let n = 14;
        let ring: Vec<Vec3> = (0..n)
            .map(|i| {
                let a = i as f32 / n as f32 * TAU;
                let r = 4.4 + 0.35 * (a * 3.0 + shape as f32).sin() + 0.2 * (a * 5.0).cos();
                vec3(a.cos() * r + 0.3, a.sin() * r + 0.3, 0.02)
            })
            .collect();
        let c = vec3(0.3, 0.3, 0.02);
        for i in 0..n {
            let (p, q) = (ring[i], ring[(i + 1) % n]);
            g.face(
                Mat::Mud,
                1.05,
                Vec3::Z,
                &[c, p, q],
                &[c.truncate(), p.truncate(), q.truncate()],
            );
        }
    });
    // Scree: chips of rock round the foot, more in front where they show, and more the more of
    // the heap has been cut.
    let chips = 9 + (STONE_SIZES - 1 - size.min(STONE_SIZES - 1)) * 5;
    for i in 0..chips {
        let a = 0.75 + rng.range(-1.9, 1.9) * if i % 3 == 0 { 1.6 } else { 1.0 };
        let at = vec2(a.cos(), a.sin()) * rng.range(3.7, 4.9);
        let s = rng.range(0.3, 0.62);
        let turn = rng.range(0.0, PI);
        kit::stone(
            &mut g,
            &mut rng,
            Mat::Granite,
            at.extend(0.0),
            vec3(s * 1.25, s, s * 0.7),
            turn,
        );
    }
    // A few tufts of grass in the rock's lee.
    for k in 0..2 {
        let a = 2.0 + k as f32 * 2.3 + shape as f32;
        kit::bush(
            &mut g,
            &mut rng,
            vec3(a.cos() * 4.3, a.sin() * 4.3, 0.0),
            0.8,
        );
    }
    (g, core)
}

/// One ring of a [`crag`]: its middle, half size, the chamfer of each corner (lo.x lo.y,
/// hi.x lo.y, hi.x hi.y, lo.x hi.y, as a share of the narrower half), its height over the
/// lump's foot, and how far each of its eight corners is pushed out (or in).
type Ring = (Vec2, Vec2, [f32; 4], f32, [f32; 8]);

/// Lays lump `l` up to `top` (its height, or lower where it has been cut), in `tone`: rings of
/// eight corners, each corner of the rectangle cut by its own chamfer and every ring a little
/// off the one below, joined by triangles so each face breaks into facets. Uncut, it ends in a
/// low ridge; cut, in a flat pale face. One part.
pub(super) fn crag(g: &mut Geo, rng: &mut Rng, l: &Lump, top: f32, mat: Mat, tone: f32) {
    // A ring about every one and a half units up. Every ring is drawn from the same numbers
    // whatever the cut, so the rock below a cut is the rock that stood there.
    let rings_n = (l.height / 1.5).ceil().clamp(3.0, 8.0) as usize;
    let rings: Vec<Ring> = (0..=rings_n)
        .map(|k| {
            let f = k as f32 / rings_n as f32;
            let narrow = 1.0 - 0.5 * f.powf(1.4);
            let half = l.half * narrow * vec2(rng.range(0.9, 1.08), rng.range(0.9, 1.08));
            let off = l.lean * f + vec2(rng.range(-0.12, 0.12), rng.range(-0.12, 0.12)) * l.half;
            let cut = std::array::from_fn(|_| rng.range(0.2, 0.55));
            // Each corner pushed in or out a little, so no two facets lie flat together.
            let bump = std::array::from_fn(|_| rng.range(-0.14, 0.14));
            (
                l.at.truncate() + off,
                half,
                cut,
                l.height * f.powf(0.9),
                bump,
            )
        })
        .collect();
    let corners = |&(c, half, cut, z, bump): &Ring| -> [Vec3; 8] {
        let m = half.min_element();
        let [a, b, cc, d] = cut.map(|k| k * m);
        let (lo, hi) = (c - half, c + half);
        let z = l.at.z + z;
        let ring: [Vec3; 8] = [
            vec3(lo.x + a, lo.y, z),
            vec3(hi.x - b, lo.y, z),
            vec3(hi.x, lo.y + b, z),
            vec3(hi.x, hi.y - cc, z),
            vec3(hi.x - cc, hi.y, z),
            vec3(lo.x + d, hi.y, z),
            vec3(lo.x, hi.y - d, z),
            vec3(lo.x, lo.y + a, z),
        ];
        std::array::from_fn(|i| {
            let p = ring[i];
            let out = (p.truncate() - c).normalize_or_zero();
            p + (out * bump[i] * m).extend(0.0)
        })
    };
    let mut pts: Vec<[Vec3; 8]> = rings.iter().map(corners).collect();
    let cut = top < l.height - 1e-3;
    if cut {
        // Keep the rings under the cut and end in one where it was made, along the lump's sides.
        let z = l.at.z + top;
        let above = pts.iter().position(|r| r[0].z > z).unwrap_or(pts.len() - 1);
        let (lo, hi) = (pts[above - 1], pts[above]);
        let ring = std::array::from_fn(|i| {
            let t = (z - lo[i].z) / (hi[i].z - lo[i].z);
            lo[i].lerp(hi[i], t)
        });
        pts.truncate(above);
        pts.push(ring);
    }
    g.one_part(|g| {
        let mut facet = Rng::new(l.at.x.to_bits() as u64 ^ (l.at.y.to_bits() as u64) << 20);
        let mut tri = |p: [Vec3; 3], shade: f32| {
            let shade = shade * jitter(&mut facet, 0.05);
            let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
            let along = (p[1] - p[0]).normalize_or_zero();
            let uv: Vec<Vec2> = p.iter().map(|q| vec2(q.dot(along), q.z)).collect();
            g.face(mat, shade, n, &p, &uv);
        };
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            for i in 0..8 {
                let k = (i + 1) % 8;
                tri([a[i], a[k], b[k]], tone);
                tri([a[i], b[k], b[i]], tone * 0.97);
            }
        }
        let last = pts[pts.len() - 1];
        let mid = last.iter().copied().sum::<Vec3>() / 8.0;
        // A cut lump ends flat and pale; a whole one in a low ridge along its length.
        let (apex, shade) = if cut {
            (mid, tone * 1.16)
        } else {
            (mid + Vec3::Z * l.half.min_element() * 0.35, tone * 1.02)
        };
        for i in 0..8 {
            tri([last[i], last[(i + 1) % 8], apex], shade);
        }
    });
}

// ------------------------------------------------------------------ grain

/// Half the side of a field's square bed, in model units: its diamond is about as wide as the
/// painted field (23 world pixels).
pub const FIELD_HALF: f32 = 3.25;
/// Rows of plants, and plants per row.
const ROWS: usize = 9;
const ROW_GAP: f32 = 0.68;
/// Height of the ridges the plants grow on.
const RIDGE: f32 = 0.26;
/// Ripe grain: rows and spacing, packed tighter than the growing stages.
const RIPE_ROWS: usize = 10;
const RIPE_GAP: f32 = 0.68;

/// The ploughed bed under a field: dark earth with a ridge along every row, the furrows between
/// them in shade. Drawn flat on the ground under roads.
pub(crate) fn soil() -> Model {
    let mut rng = Rng::new(401);
    let mut g = Geo::default();
    let h = FIELD_HALF;
    kit::block(
        &mut g,
        Mat::Mud,
        0.8,
        vec3(-h, -h, 0.0),
        vec3(h, h, 0.1),
        0.08,
    );
    for k in 0..ROWS {
        let y = row_y(k);
        kit::block(
            &mut g,
            Mat::Mud,
            jitter(&mut rng, 0.06),
            vec3(-h + 0.2, y - 0.23, 0.0),
            vec3(h - 0.2, y + 0.23, RIDGE),
            0.1,
        );
    }
    Model {
        geo: g,
        ..Default::default()
    }
}

fn row_y(k: usize) -> f32 {
    (k as f32 - (ROWS - 1) as f32 * 0.5) * ROW_GAP
}

/// The plants of a field at growth `stage`, standing in rows on the soil's ridges.
pub(crate) fn field_plants(stage: usize) -> Model {
    let mut rng = Rng::new(503 + stage as u64);
    let mut g = Geo::default();
    let golden = PI * (3.0 - 5f32.sqrt());
    // Ripe grain stands packed as tight as wheat.png's, over a floor of straw, so no soil shows.
    let (rows, gap) = if stage == FIELD_STAGES - 1 {
        (RIPE_ROWS, RIPE_GAP)
    } else {
        (ROWS, ROW_GAP)
    };
    let place = |k: usize| (k as f32 - (rows - 1) as f32 * 0.5) * gap;
    let mut hidden = Vec::new();
    if stage == FIELD_STAGES - 1 {
        let h = FIELD_HALF;
        // A sheaf-high mass of straw inside the outer rows, so no soil or shade shows
        // between the stalks.
        kit::block(
            &mut g,
            Mat::Wheat,
            0.68,
            vec3(-h + 0.3, -h + 0.3, 0.0),
            vec3(h - 0.3, h - 0.3, 1.5),
            0.1,
        );
    }
    for k in 0..rows {
        for j in 0..rows {
            let x = place(j)
                + rng.range(-0.06, 0.06)
                + if k % 2 == 1 { gap * 0.18 } else { -gap * 0.18 };
            let at = vec3(x, place(k) + rng.range(-0.06, 0.06), RIDGE - 0.04);
            let turn = rng.range(0.0, TAU);
            let blade = |g: &mut Geo,
                         rng: &mut Rng,
                         mat: Mat,
                         i: usize,
                         from: Vec3,
                         len: f32,
                         w: f32,
                         rise: f32| {
                let a = turn + i as f32 * golden;
                let mut dir = vec3(a.cos(), a.sin(), rise);
                // Blades at the edge turn back over the bed rather than over the grass.
                let tip = from + dir.normalize() * len;
                if tip.x.abs() > FIELD_HALF + 0.3 {
                    dir.x = -dir.x;
                }
                if tip.y.abs() > FIELD_HALF + 0.3 {
                    dir.y = -dir.y;
                }
                kit::leaf_in(g, mat, jitter(rng, 0.08), from, dir, len, w);
            };
            match stage {
                // Sown: the first pair of green tips.
                0 => {
                    for i in 0..2 {
                        blade(&mut g, &mut rng, Mat::Shoot, i, at, 0.55, 0.16, 2.6);
                    }
                }
                // Sprouting: a tuft of blades.
                1 => {
                    for i in 0..3 {
                        blade(&mut g, &mut rng, Mat::Shoot, i, at, 1.0, 0.24, 1.6);
                    }
                }
                // Young: a green stalk in a sheaf of long arching blades.
                2 => {
                    let h = rng.range(1.5, 1.8);
                    stalk(&mut g, Mat::Shoot, 0.95, at, at + Vec3::Z * h, 0.07);
                    for i in 0..3 {
                        blade(
                            &mut g,
                            &mut rng,
                            Mat::Shoot,
                            i,
                            at + Vec3::Z * (0.2 + 0.3 * i as f32),
                            1.35,
                            0.28,
                            1.4,
                        );
                    }
                }
                // Tall: green stalks with slim upright ears turning straw-yellow.
                3 => {
                    let top = at
                        + vec3(
                            rng.range(-0.1, 0.1),
                            rng.range(-0.1, 0.1),
                            rng.range(2.8, 3.2),
                        );
                    stalk(&mut g, Mat::Shoot, 1.0, at, top, 0.075);
                    for i in 0..2 {
                        blade(
                            &mut g,
                            &mut rng,
                            Mat::Shoot,
                            i,
                            at + Vec3::Z * (0.6 + 0.7 * i as f32),
                            1.5,
                            0.24,
                            0.7,
                        );
                    }
                    let shade = jitter(&mut rng, 0.06) * 0.9;
                    ear(&mut g, Mat::Hay, shade, top, Vec3::Z, 1.25, 0.22);
                }
                // Ripe: golden straw, each stalk crowned by a fat ear standing nearly upright,
                // as wheat.png's.
                _ => {
                    let h = rng.range(2.5, 2.9);
                    let a = -0.95 + rng.range(-0.6, 0.6);
                    let lean = vec3(a.cos(), a.sin(), 0.0) * rng.range(0.04, 0.14);
                    let top = at + lean * 1.5 + Vec3::Z * h;
                    stalk(&mut g, Mat::Wheat, 0.9, at, top, 0.2);
                    let shade = jitter(&mut rng, 0.06);
                    ear(
                        &mut g,
                        Mat::Wheat,
                        shade,
                        top - Vec3::Z * 0.15,
                        lean + Vec3::Z,
                        2.0,
                        0.4,
                    );
                    // The rows along the sides in view droop a second ear outwards, so those
                    // sides are ears from top to bottom, as the painting's are.
                    let out = vec3(
                        (j + 1 == rows) as u8 as f32,
                        (k + 1 == rows) as u8 as f32,
                        0.0,
                    );
                    if out != Vec3::ZERO {
                        let low = at - out * 0.2 + Vec3::Z * rng.range(0.45, 0.75);
                        ear(
                            &mut g,
                            Mat::Wheat,
                            shade * 0.95,
                            low,
                            out * 0.2 + Vec3::Z,
                            1.7,
                            0.38,
                        );
                    }
                    // And the two sides out of view, for the walk.
                    let away = -vec3((j == 0) as u8 as f32, (k == 0) as u8 as f32, 0.0);
                    if away != Vec3::ZERO {
                        hidden.push((at, away, shade));
                    }
                }
            }
        }
    }
    // Laid after the rest from their own random stream, so the sides in view stay as they were.
    let mut back = Rng::new(907 + stage as u64);
    for (at, out, shade) in hidden {
        let low = at - out * 0.2 + Vec3::Z * back.range(0.45, 0.75);
        ear(
            &mut g,
            Mat::Wheat,
            shade * 0.95,
            low,
            out * 0.2 + Vec3::Z,
            1.7,
            0.38,
        );
    }
    Model {
        geo: g,
        fine: true,
        ..Default::default()
    }
}

/// A straight stalk from `a` to `b`.
fn stalk(g: &mut Geo, mat: Mat, shade: f32, a: Vec3, b: Vec3, r: f32) {
    let len = (b - a).length();
    kit::lathe(g, mat, shade, a, b - a, &[(r, 0.0), (r * 0.75, len)], 4);
}

/// An ear of grain from `base` along `dir`, `len` long and `r` thick: rings of four kernels,
/// each ring turned half a kernel from the one below, so their faces make the chevrons of a
/// painted ear; fattest a little below the middle and pointed at the tip. One part.
fn ear(g: &mut Geo, mat: Mat, shade: f32, base: Vec3, dir: Vec3, len: f32, r: f32) {
    let d = dir.normalize();
    let (e1, e2) = basis(d);
    let rings = 5;
    let ring = |k: usize| -> [Vec3; 4] {
        let t = k as f32 / (rings + 1) as f32;
        let w = r * (t * (1.0 - t) * 4.0).clamp(0.0, 1.0).sqrt() * (1.0 - 0.25 * t);
        let off = if k % 2 == 1 { PI * 0.25 } else { 0.0 };
        std::array::from_fn(|i| {
            let a = off + i as f32 * PI * 0.5;
            base + d * (len * t) + (e1 * a.cos() + e2 * a.sin()) * w
        })
    };
    let tip = base + d * len;
    let axis_at = |p: Vec3| base + d * (p - base).dot(d);
    g.one_part(|g| {
        let mut tri = |p: [Vec3; 3], k: f32| {
            let c = (p[0] + p[1] + p[2]) / 3.0;
            let mut n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
            let p = if n.dot(c - axis_at(c)) < 0.0 {
                n = -n;
                [p[0], p[2], p[1]]
            } else {
                p
            };
            let uv: Vec<Vec2> = p.iter().map(|q| vec2(q.dot(e1), q.dot(d))).collect();
            g.face(mat, shade * k, n, &p, &uv);
        };
        let first = ring(1);
        for i in 0..4 {
            tri([base, first[i], first[(i + 1) % 4]], 0.9);
        }
        for k in 1..rings {
            let (lo, hi) = (ring(k), ring(k + 1));
            // `hi` is turned an eighth further than `lo` (or back), so each kernel of one ring
            // sits between two of the other.
            let (lo, hi) = if k % 2 == 1 { (hi, lo) } else { (lo, hi) };
            for i in 0..4 {
                tri([lo[i], lo[(i + 1) % 4], hi[i]], 1.0);
                tri([hi[i], lo[(i + 1) % 4], hi[(i + 1) % 4]], 1.08);
            }
        }
        let last = ring(rings);
        for i in 0..4 {
            tri([last[i], last[(i + 1) % 4], tip], 1.0);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fir's crown, as `pine.png`'s, tapers to its tip: every leaf cube lies inside the cone
    /// from its widest rim up to its top (give or take `slack` of a cube for the tiers' lobes).
    /// It catches a top that swells out over the tier under it, or a tier wider than the one
    /// below. The leaf cubes' greatest reach from the trunk is measured in slices up the tree;
    /// the cone stands on the highest slice as wide as the widest (within the slack), as the
    /// painted fir's two lowest tiers are as wide as each other, and ends in a `cube` across, as
    /// the painted one ends in a cube, not a point.
    fn fits_its_cone(model: &Model, cube: f32) -> Result<(), String> {
        let slice = 0.25;
        let mut reach: Vec<(f32, f32)> = Vec::new();
        for v in model
            .geo
            .vertices
            .iter()
            .filter(|v| (v.normal.w - WALK_LEAF).abs() < 0.5)
        {
            let z = (v.position.z / slice).floor() * slice;
            let r = v.position.truncate().length();
            match reach.iter_mut().find(|(at, _)| *at == z) {
                Some((_, most)) => *most = most.max(r),
                None => reach.push((z, r)),
            }
        }
        reach.sort_by(|a, b| a.0.total_cmp(&b.0));
        let top = reach
            .last()
            .map(|&(z, _)| z + slice)
            .ok_or("no leaf cubes")?;
        let widest = reach.iter().map(|&(_, r)| r).fold(0.0, f32::max);
        let slack = cube * 0.5;
        let z0 = reach
            .iter()
            .filter(|&&(_, r)| r >= widest - slack)
            .map(|&(z, _)| z)
            .fold(f32::MIN, f32::max);
        for &(z, r) in reach.iter().filter(|&&(z, _)| z > z0) {
            let tip = cube * 0.5;
            let cone = tip + (widest - tip) * (top - z) / (top - z0);
            if r > cone + slack {
                return Err(format!(
                    "at height {z:.2} of {top:.2} the crown reaches {r:.2} from the trunk, the cone only {cone:.2} (+{slack:.2})"
                ));
            }
        }
        Ok(())
    }

    #[test]
    fn firs_taper_to_their_tips() {
        for v in 0..PINES {
            fits_its_cone(&fir(v), 1.1).unwrap_or_else(|e| panic!("fir {v}: {e}"));
        }
        fits_its_cone(&young_fir(), 0.72).unwrap_or_else(|e| panic!("young fir: {e}"));
    }

    /// A clear horizontal gap makes an upper tier appear suspended in the walk.
    #[test]
    fn fir_foliage_is_continuous_in_height() {
        for model in (0..PINES).map(fir).chain(std::iter::once(young_fir())) {
            let g = &model.geo;
            let mut spans = Vec::new();
            for &face in g.indices.as_chunks::<3>().0 {
                if (g.vertices[face[0] as usize].normal.w - WALK_LEAF).abs() < 0.5 {
                    let [a, b, c] = face.map(|i| g.vertices[i as usize].position.z);
                    spans.push((a.min(b).min(c), a.max(b).max(c)));
                }
            }
            spans.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut reached = spans[0].0;
            for (lo, hi) in spans {
                assert!(
                    lo <= reached + 0.001,
                    "gap in fir foliage between {reached} and {lo}"
                );
                reached = reached.max(hi);
            }
        }
    }

    #[test]
    fn the_indices_count_every_model() {
        let n = models().len();
        assert_eq!(field(FIELD_STAGES - 1), n - 1);
        assert_eq!(stones(STONE_SHAPES - 1, STONE_SIZES - 1) + 1, SOIL);
        assert_eq!(tree(true, 0, true) + 1, stones(0, 0));
        assert_eq!(tree(false, 0, true) + 1, tree(true, 0, false));
        assert_eq!(field_stage(0.0), 0);
        assert_eq!(field_stage(0.99), FIELD_STAGES - 2);
        assert_eq!(field_stage(1.0), FIELD_STAGES - 1);
    }

    /// Nature stays on its node, above ground, finite and cheap to bake.
    /// How far a heap reaches from its node's middle (its scree and earth), in model units.
    const HEAP_REACH: f32 = 5.5;

    #[test]
    fn nature_keeps_to_its_node() {
        for (i, m) in models().iter().enumerate() {
            let g = &m.geo;
            assert!(!g.vertices.is_empty(), "nature model {i} is empty");
            assert!(
                g.vertices
                    .iter()
                    .all(|v| v.position.is_finite() && v.normal.is_finite()),
                "nature model {i} has vertices that are not finite"
            );
            let (lo, hi) = g.bounds();
            assert!(lo.z > -0.05, "nature model {i} reaches below ground: {lo}");
            // A tree's crown may reach over its neighbours' ground a little, as the paintings'
            // do; heaps keep to their bed, and a field's leaves hang over its edge at most a
            // little.
            let reach = if i < stones(0, 0) {
                6.4
            } else if i < SOIL {
                HEAP_REACH
            } else {
                FIELD_HALF + 0.5
            };
            assert!(
                lo.x > -reach && lo.y > -reach && hi.x < reach && hi.y < reach,
                "nature model {i} spreads too far: {lo} .. {hi}"
            );
            assert!(hi.z < 16.0, "nature model {i} is too tall: {}", hi.z);
            // The ripe field is the heaviest: ears droop over all four edges, for the walk.
            assert!(
                g.vertices.len() < 20_000,
                "nature model {i} has {} vertices",
                g.vertices.len()
            );
        }
    }

    /// A heap shrinks as it is quarried: fewer stones never pick a bigger heap, and a smaller
    /// heap is the bigger one cut down, the rock left where it was.
    #[test]
    fn heaps_shrink_as_they_are_quarried() {
        assert_eq!(stone_size(1), 0);
        assert_eq!(stone_size(8), STONE_SIZES - 1);
        for amount in 1..8u8 {
            assert!(
                stone_size(amount) <= stone_size(amount + 1),
                "{amount} stones pick a bigger heap than {}",
                amount + 1
            );
        }
        let key = |p: Vec3| p.to_array().map(f32::to_bits);
        for shape in 0..STONE_SHAPES {
            for size in 1..STONE_SIZES {
                let ((small, ks), (big, kb)) = (heap(shape, size - 1), heap(shape, size));
                assert!(
                    ks <= kb,
                    "heap {shape}/{size} has less rock than the size below"
                );
                assert!(
                    small.bounds().1.z < big.bounds().1.z,
                    "heap {shape}/{size} is no taller than the size below"
                );
                // Below the smaller heap's lowest cut, its rock is the bigger heap's.
                let low = heap_cut(size - 1)
                    * heap_rock(shape)
                        .iter()
                        .map(|l| l.hold)
                        .fold(f32::MAX, f32::min);
                let rock: std::collections::HashSet<_> =
                    big.vertices[..kb].iter().map(|v| key(v.position)).collect();
                let kept = small.vertices[..ks]
                    .iter()
                    .filter(|v| v.position.z < low - 1e-3)
                    .all(|v| rock.contains(&key(v.position)));
                assert!(
                    kept,
                    "heap {shape}: quarrying from size {size} moves the rock left"
                );
            }
        }
    }

    /// A whole heap stands well over a settler's head, as the early games' quarry rock does,
    /// and is a few big lumps of rock, not a pile of stones.
    #[test]
    fn heaps_are_outcrops_not_piles() {
        let ms = models();
        for shape in 0..STONE_SHAPES {
            // A settler is about 17 world pixels tall.
            let whole = super::super::top(&ms[stones(shape, STONE_SIZES - 1)].geo);
            assert!(
                whole > 17.0 * 1.2,
                "a whole heap {shape} is only {whole} world px tall"
            );
            let rock = heap_rock(shape);
            assert!(rock.len() <= 10, "heap {shape} has {} lumps", rock.len());
            let tallest = rock.iter().map(|l| l.at.z + l.height).fold(0.0, f32::max);
            assert!(tallest > 7.0, "heap {shape} is only {tallest} high");
        }
    }

    /// A tree is as tall on screen just before it swaps from the young model to the grown one as
    /// just after, for every grown variant (measured as the game draws them: projected height
    /// times the scale [`tree_model`] gives).
    #[test]
    fn trees_dont_jump_when_they_grow_up() {
        let ms = models();
        let top = |i: usize| Some(super::super::top(&ms[i].geo));
        for pine in [false, true] {
            for v in 0..3 {
                let drawn = |growth: f32| {
                    let (i, k) =
                        tree_model(pine, v, growth, top).expect("every model has a height");
                    // The game's growth scale (`tree_scale`): continuous through the swap.
                    top(i).unwrap() * k * (0.3 + 0.7 * growth)
                };
                let (before, after) = (drawn(YOUNG_UNTIL - 1e-4), drawn(YOUNG_UNTIL));
                assert!(
                    (before / after - 1.0).abs() < 0.01,
                    "pine {pine} variant {v}: {before} world px young, {after} grown"
                );
                assert!(
                    drawn(0.0) < drawn(0.2) && drawn(0.2) < before,
                    "pine {pine} variant {v} doesn't grow while young"
                );
            }
        }
    }

    /// The young trees are about [`YOUNG_SIZE`] of the grown ones, so a tree doesn't jump when
    /// it changes model; grown trees keep near the paintings' size (oak 25, pine 20 world
    /// pixels across).
    #[test]
    fn trees_grow_smoothly_and_match_the_paintings() {
        let ms = models();
        let across = |i: usize| {
            // Width on screen in world pixels: along the screen's x, model (y - x) / sqrt 2.
            let xs = ms[i].geo.vertices.iter().map(|v| {
                (v.position.y - v.position.x) * std::f32::consts::FRAC_1_SQRT_2 * super::super::UNIT
            });
            let (lo, hi) = xs.fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
            hi - lo
        };
        let tall = |i: usize| ms[i].geo.bounds().1.z;
        for pine in [false, true] {
            let grown = tall(tree(pine, 0, false));
            let young = tall(tree(pine, 0, true));
            assert!(
                (young / grown - YOUNG_SIZE).abs() < 0.12,
                "pine {pine}: young {young} against grown {grown}"
            );
            let want = if pine { 20.0 } else { 25.0 };
            for v in 0..3 {
                let w = across(tree(pine, v, false));
                assert!(
                    (w - want).abs() < want * 0.15,
                    "pine {pine} variant {v} is {w} world px across, the painting {want}"
                );
            }
        }
    }
}
