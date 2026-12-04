//! The four landmark ruins (docs/ruins.md), modelled from their front paintings in
//! `docs/concepts/ruins/`, with the backs designed from the back views. Monolithic foreign
//! stone in the house style, one impossible touch each (pieces floating above the stone) and
//! one cool accent each (a glowing seam, a glowing crystal, vapour rising into the sky).
//!
//! Model space as for the buildings: +x is the front left on the map, +y the front right, z up,
//! the ruin's centre node at the origin. Units are the walk's (a settler is about 4.5 tall,
//! a grown tree about 15). The ground under a ruin is never quite level, so every model
//! reaches well below z = 0 and is sunk to the lowest ground under it.
//!
//! The floating pieces are separate geometry with a pivot, so the walk turns and bobs them
//! with a transform; the glow halos and the vapour are the walk's billboards in the accent
//! colour.
use super::kit::{self, jitter};
use super::nature::{self, Lump};
use super::{Geo, Mat};
use super::Rng;
use crate::hash01;
use macroquad::prelude::*;
use sim::RuinKind;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// A piece hovering over a ruin, turning and bobbing about `pivot` (model space).
pub struct Floating {
    pub geo: Geo,
    pub pivot: Vec3,
    /// How far it rises and sinks, and in how many seconds.
    pub bob: (f32, f32),
    /// Radians per second about the vertical through the pivot (may be negative).
    pub turn: f32,
    /// Where in its bob it starts, 0..1.
    pub phase: f32,
}

/// A soft glow round a point (model space), `r` across, breathing slowly.
#[derive(Clone, Copy)]
pub struct Halo {
    pub at: Vec3,
    pub r: f32,
    /// How bright against a plain halo.
    pub strength: f32,
}

/// Vapour rising from a ruin's accent, as the vapour concepts (`docs/concepts/ruins/*vapour*`)
/// paint it: soft dots gathering round the source, then drawing in to a column of strands that
/// twist round each other as they climb, swaying as a wave runs up them and leaning over, paler
/// and thinner as they go until they fade out. The dots linger at the source before they climb,
/// so the vapour gathers there first.
///
/// Where it rises from is the model's; how it looks is the knobs `<tune>.*` in
/// `assets/tune.txt` (see [`crate::tune`]), read afresh each frame so they can be tuned live.
#[derive(Clone, Copy)]
pub struct Mist {
    pub at: Vec3,
    /// The floating piece it rises from, if any: `at` turns and bobs with it.
    pub follow: Option<usize>,
    /// The way along the source the dots spread (`gather` knob units either way).
    pub along: Vec3,
    /// The way the top drifts over (`lean` knob units).
    pub lean: Vec3,
    /// How far it steps back (into an opening in the stone, so the stone above hides it), and
    /// how high up it does so.
    pub sink: (Vec3, f32),
    /// Its knobs' prefix, e.g. `stone-ring.vapour`.
    pub tune: &'static str,
    /// Scales every length its knobs give (a smaller capstone's column, the map's scale).
    pub scale: f32,
    /// Scales how long a dot takes to climb, so two columns don't move in step.
    pub pace: f32,
    /// Half the size of what the `wrap` dots swirl round (along, across, up), its middle that
    /// far below `at`: a capstone, the harbour's crystal, the shrine's door.
    pub shell: Vec3,
    /// The wrap rings the shell's rim, upright in the `along` and up plane (round the shrine's
    /// door), instead of covering it.
    pub rim: bool,
}

/// One dot of a [`Mist`] at some moment: its place on the mist's middle line (model space), how
/// far it swings off it across the view and towards the eye, its radius, colour and opacity.
pub struct Puff {
    pub at: Vec3,
    pub across: f32,
    pub toward: f32,
    pub r: f32,
    pub color: Color,
}

/// The pale grey vapour turns towards as it rises.
const VAPOUR: Vec3 = vec3(0.88, 0.86, 0.86);

impl Mist {
    /// Its dots at `t` seconds in the `accent` colour, one for every `every` (the map draws
    /// fewer). The walk and the map both draw these, so the vapour moves the same in each.
    pub fn puffs(&self, t: f32, every: usize, accent: Vec3) -> impl Iterator<Item = Puff> + '_ {
        let knob = |name: &str| crate::tune::get(&format!("{}.{name}", self.tune));
        let s = self.scale;
        let (alpha, rise, linger, life) = (knob("alpha"), knob("rise") * s, knob("linger"), knob("life").max(0.1) * self.pace);
        let (gather, size, sway, spin) = (knob("gather") * s, (knob("size-low") * s, knob("size-high") * s), knob("sway") * s, knob("spin") * s);
        let (lean, curl, pale, shade) = (self.lean * knob("lean") * s, knob("curl"), (knob("pale-low"), knob("pale-high")), knob("shade"));
        let n = knob("count").max(0.0) as usize / every.max(1);
        let strands = (knob("strands").round() as usize).max(1);
        let column = (0..n).map(move |i| {
            let strand = (i % strands) as f32;
            let u = (t / life + i as f32 / n as f32).fract();
            let up = rise * u.powf(linger);
            // Widest midway, drawing in to a thin curl at the top.
            let reach = (0.6 + 0.4 * u) * (1.0 - 0.45 * u.powi(4));
            let sway = sway * reach * (u * TAU * 2.2 - t * 1.1).sin();
            let twist = u * TAU * 3.0 - t * 1.6 + strand * TAU / strands as f32;
            let spin = spin * reach;
            let back = ((up - self.sink.1 * s) / 2.0).clamp(0.0, 1.0);
            // Where along the source it set out, gathering in to the column as it rises.
            let from = (hash01(i as u32 * 0x9E37 + 11) * 2.0 - 1.0) * (1.0 - u).powf(1.5);
            let at = self.at + Vec3::Z * up + self.sink.0 * back + self.along * gather * from + lean * u.powf(curl);
            // Thick and soft low down, gathering, then thinning out.
            let fade = (u * 10.0).min(1.0) * (1.0 - u).powf(0.8);
            let width = 1.1 + 0.4 * (u * TAU * 2.3 + strand * 1.3 - t * 0.4).sin();
            let r = (size.0 + (size.1 - size.0) * u.sqrt()) * width * (1.0 - 0.35 * u.powi(4));
            // The accent at the source, paler as it rises; one strand a shade darker, so the
            // swirl shows inside it.
            let dark = if strand == 0.0 && strands > 1 { shade } else { 1.0 };
            let c = accent.lerp(VAPOUR, pale.0 + (pale.1 - pale.0) * u) * dark;
            Puff { at, across: sway + spin * twist.sin(), toward: spin * 0.5 * twist.cos(), r, color: Color::new(c.x, c.y, c.z, alpha * fade) }
        });
        // The wrap: dots on a shell `surround` out from what it wraps (an ellipsoid round its
        // half-size), circling it slowly and drifting up into the column, each fading in and
        // out on its own clock, so it sits in a cloud.
        let wrap = knob("wrap").max(0.0) as usize / every.max(1);
        let (gap, swirl, wrap_alpha, wrap_size) = (knob("surround") * s, knob("swirl"), knob("wrap-alpha"), knob("wrap-size") * s);
        let shell = self.shell + Vec3::splat(gap);
        let centre = self.at - Vec3::Z * self.shell.z;
        let side = self.along.cross(Vec3::Z).normalize_or_zero();
        // A rim's arc: how much of it the cloud covers, centred over the top and turned that far
        // towards the source's left (the painting's door glows over the top and down its left).
        let (arc, arc_turn) = if self.rim { (knob("arc").to_radians(), knob("arc-turn").to_radians()) } else { (TAU, 0.0) };
        let cloud = (0..wrap).map(move |i| {
            let h = |salt: u32| hash01(i as u32 * 0x2C1B + salt);
            let u = (t / (life * 0.6) + h(1)).fract();
            let a = h(2) * TAU + t * swirl * (0.7 + 0.6 * h(3));
            let z = h(4) * 2.0 - 1.0;
            let ring = (1.0 - z * z).sqrt();
            let out = 1.0 + 0.3 * h(5);
            let (at, taper) = if self.rim {
                // Round the edge along its arc, sliding along it and fainter towards its ends, a
                // little either side of the edge, front to back.
                let p = a / TAU;
                let p = p - p.floor();
                let a = FRAC_PI_2 - arc_turn + (p - 0.5) * arc;
                let taper = if arc < TAU - 0.01 { 1.0 - 0.8 * (2.0 * p - 1.0).powi(2) } else { 1.0 };
                (centre + (self.along * shell.x * a.cos() + Vec3::Z * shell.z * a.sin()) * out + side * shell.y * z + Vec3::Z * gap * u, taper)
            } else {
                (centre + (self.along * shell.x * a.cos() + side * shell.y * a.sin()) * ring * out + Vec3::Z * (shell.z * z * out + gap * u), 1.0)
            };
            let fade = (u * PI).sin() * taper;
            let dark = if h(6) < 0.4 { shade } else { 1.0 };
            let c = accent.lerp(VAPOUR, pale.0 + (pale.1 - pale.0) * 0.3 * h(7)) * dark;
            let r = wrap_size * (0.8 + 0.5 * h(8));
            Puff { at, across: 0.0, toward: 0.0, r, color: Color::new(c.x, c.y, c.z, wrap_alpha * fade) }
        });
        column.chain(cloud)
    }
}

pub struct RuinModel {
    pub geo: Geo,
    pub floating: Vec<Floating>,
    /// The accent colour (0..1), for its halos and mist (set by [`model`] from [`accent`]).
    pub accent: Vec3,
    pub halos: Vec<Halo>,
    pub mist: Vec<Mist>,
    /// The top of the stone, floating pieces included.
    pub height: f32,
}

/// The radius of the ground a ruin of `kind` stands on, as its painting's island shows it: its
/// footprint (`RuinKind::radius` steps round its node) out to halfway to the next node.
#[cfg(not(target_arch = "wasm32"))]
pub fn island(kind: RuinKind) -> f32 {
    (kind.radius() as f32 + 0.5) * 18.0
}

/// What a walker can't pass at a ruin of `kind`: circles (centre, radius) on the ground, in
/// model space. The stone ring's middle stays open.
pub fn colliders(kind: RuinKind) -> Vec<(Vec2, f32)> {
    match kind {
        RuinKind::Watchtower => vec![(Vec2::ZERO, 14.0), (vec2(12.0, -12.0), 5.0), (vec2(-12.0, 12.0), 5.0), (vec2(6.0, -15.0), 4.0), (vec2(-15.0, 6.0), 3.6), (vec2(-2.0, 16.0), 3.6), (vec2(14.0, -4.0), 3.2), (vec2(-13.0, -4.0), 3.6), (vec2(-9.0, -13.0), 3.6), (vec2(0.0, -16.0), 3.2)],
        RuinKind::StoneRing => RING
            .iter()
            .map(|u| (u.spot(), u.half.x.max(u.half.y) * 0.85))
            .chain(FALLEN.iter().map(|f| (ring_spot(f.0, f.1), f.3.x.max(f.3.y) * 0.45)))
            .collect(),
        RuinKind::HarbourLight => {
            let turn = Vec2::from_angle(HARBOUR_TURN);
            let mut out = vec![(turn.rotate(vec2(HARBOUR_LEFT + 5.6, -HARBOUR_BACK)), 5.4), (turn.rotate(vec2(HARBOUR_LEFT - 5.6, -HARBOUR_BACK)), 5.4)];
            out.extend([-19.0, -14.0, -9.0, -4.0, 1.0, 6.0, 11.0, 16.0, 20.0].map(|y| (vec2(QUAY_X, y), 2.8)));
            out.extend([1.0, 6.0].map(|x| (vec2(x, QUAY_Y), 2.8)));
            out
        }
        RuinKind::Shrine => {
            let turn = Vec2::from_angle(HARBOUR_TURN);
            // The slab's two legs (the opening between them is the way into the yard), the
            // blocks against its right side and the outcrops round it, the boulders, and the
            // wall ring.
            let mid = SHRINE_FRONT - 3.5;
            let mut out: Vec<(Vec2, f32)> = [10.6, -2.15].into_iter().flat_map(|x| [1.3, 3.6, 5.9].map(|d| (vec2(x, SHRINE_FRONT - d), 1.25))).collect();
            out.extend([(vec2(-5.6, mid + 0.5), 3.6), (vec2(-10.2, 1.0), 5.0), (vec2(-6.2, 9.0), 2.8), (vec2(-17.8, -2.0), 2.9), (vec2(18.3, 0.5), 5.0), (vec2(14.8, -0.6), 3.0), (vec2(25.0, 4.6), 2.9)]);
            out.extend([(vec2(17.5, 10.5), 2.4), (vec2(12.2, 14.0), 1.9), (vec2(1.0, 19.5), 1.6), (vec2(-8.2, 16.0), 2.2)]);
            out.extend(shrine_wall().map(|(c, _)| (c, 1.5)));
            out.into_iter().map(|(c, r)| (turn.rotate(c), r)).collect()
        }
    }
}

/// Where on the stone ring a stone `angle` degrees round (0° along +x, 90° along +y; the
/// painting's front is 45°) and `r` out from the middle stands.
fn ring_spot(angle: f32, r: f32) -> Vec2 {
    Vec2::from_angle(angle.to_radians()) * r
}

/// One of the stone ring's uprights.
struct Upright {
    angle: f32,
    r: f32,
    /// Half its width at the foot: across the ring, and along it (its broad face looks inwards).
    half: Vec2,
    height: f32,
    /// The way its broad faces look, in degrees: inwards (its `angle`), or turned towards the
    /// painting's camera so it reads as a slab there too.
    face: f32,
    /// Lichen on the face the painting shows, at these heights (fractions of its height) and
    /// offsets along.
    lichen: &'static [(f32, f32)],
}

impl Upright {
    fn spot(&self) -> Vec2 {
        ring_spot(self.angle, self.r)
    }
}

/// Seven uprights where the painting has them (see the modelling sheet in docs/ruins.md):
/// tall and broad at the back left, the front left and the front right, the gap at the front
/// where the path comes in between the two fallen stones. The seventh, low, stands where the
/// painting's view hides it, behind the front right one.
const RING: [Upright; 7] = [
    Upright { angle: 282.0, r: 36.0, half: vec2(5.5, 9.6), height: 31.0, face: 240.0, lichen: &[(0.62, -0.1)] },
    Upright { angle: 232.0, r: 33.0, half: vec2(4.0, 7.2), height: 29.0, face: 232.0, lichen: &[(0.66, 0.25)] },
    Upright { angle: 206.0, r: 35.0, half: vec2(3.8, 5.8), height: 25.0, face: 206.0, lichen: &[] },
    Upright { angle: 162.0, r: 37.0, half: vec2(5.2, 8.6), height: 27.0, face: 205.0, lichen: &[(0.6, 0.2)] },
    Upright { angle: 349.0, r: 40.0, half: vec2(5.2, 7.4), height: 26.0, face: 10.0, lichen: &[(0.45, 0.2)] },
    Upright { angle: 94.0, r: 40.0, half: vec2(5.2, 8.6), height: 25.0, face: 65.0, lichen: &[(0.5, -0.3)] },
    Upright { angle: 125.0, r: 30.0, half: vec2(3.6, 5.6), height: 12.0, face: 125.0, lichen: &[] },
];

/// The fallen stones: (angle, distance, turn off the ring's line in degrees, size: length
/// along the ring, width, height).
const FALLEN: [(f32, f32, f32, Vec3); 2] = [(16.0, 37.0, 8.0, vec3(21.0, 9.0, 7.0)), (63.0, 37.0, -15.0, vec3(13.0, 8.4, 8.0))];

/// A ruin's accent: the colour of its glowing stone (its `Grain::Rune` faces) and of the light
/// round it (halos, mist and haze, 0..1).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Accent {
    pub rune: Mat,
    pub stone: [u8; 3],
    pub light: Vec3,
}

/// The accents of ruins of `kind`: the painted one first, then one for each repeat of the kind
/// on a map (`sim::Ruin::variant`), each far from the others and from the other kinds' first.
pub fn accents(kind: RuinKind) -> [Accent; 2] {
    let painted = |rune: Mat, light: Vec3| Accent { rune, stone: rune.rgb(), light };
    let repeat = |rune: Mat, stone: [u8; 3], light: Vec3| Accent { rune, stone, light };
    match kind {
        // Cyan, then spring green.
        RuinKind::Watchtower => [painted(Mat::RuneCyan, vec3(0.36, 0.93, 0.89)), repeat(Mat::RuneCyan, [124, 240, 104], vec3(0.52, 0.95, 0.42))],
        // Amber, then ice blue.
        RuinKind::HarbourLight => [painted(Mat::RuneAmber, vec3(1.0, 0.56, 0.16)), repeat(Mat::RuneAmber, [70, 140, 236], vec3(0.46, 0.72, 1.0))],
        // Violet, then rose.
        RuinKind::Shrine => [painted(Mat::RuneViolet, vec3(0.56, 0.3, 0.86)), repeat(Mat::RuneViolet, [240, 84, 160], vec3(0.92, 0.34, 0.62))],
        // Crimson, then emerald.
        RuinKind::StoneRing => [painted(Mat::RuneCrimson, vec3(0.88, 0.22, 0.28)), repeat(Mat::RuneCrimson, [26, 128, 84], vec3(0.24, 0.8, 0.52))],
    }
}

/// The accent of the `variant`th ruin of `kind` on a map (they take turns past the last).
pub fn accent(kind: RuinKind, variant: u8) -> Accent {
    let all = accents(kind);
    all[variant as usize % all.len()]
}

/// The model of the `variant`th ruin of `kind` on a map: the same stone, in its own accent.
pub fn model(kind: RuinKind, variant: u8) -> RuinModel {
    let mut m = match kind {
        RuinKind::Watchtower => watchtower(),
        RuinKind::HarbourLight => harbour_light(),
        RuinKind::Shrine => shrine(),
        RuinKind::StoneRing => stone_ring(),
    };
    let accent = accent(kind, variant);
    m.accent = accent.light;
    if accent.stone != accent.rune.rgb() {
        // Every glowing face is the rune colour times its shade: scale each channel across.
        let (from, to) = (accent.rune.rgb(), accent.stone);
        let recolour = |g: &mut Geo| {
            for v in g.vertices.iter_mut().filter(|v| v.normal.w as i32 == super::Grain::Rune as i32) {
                for c in 0..3 {
                    v.color[c] = (v.color[c] as f32 * to[c] as f32 / from[c] as f32).round().min(255.0) as u8;
                }
            }
        };
        recolour(&mut m.geo);
        m.floating.iter_mut().for_each(|f| recolour(&mut f.geo));
    }
    let top = |g: &Geo| g.vertices.iter().map(|v| v.position.z).fold(0.0, f32::max);
    m.height = m.floating.iter().map(|f| top(&f.geo) + f.bob.0).fold(top(&m.geo), f32::max);
    m
}

// ------------------------------------------------------------------ the map

/// How much smaller a ruin is baked for the map than the walk draws it, so its island fills its
/// footprint there too: map nodes are 32 world pixels apart and walk nodes 18 units, while the
/// bake draws [`super::UNIT`] pixels a unit. (Buildings keep the bake's own scale.)
pub const MAP_SCALE: f32 = 32.0 / 18.0 / super::UNIT;

/// What the map draws round a baked ruin (in model units already scaled by [`MAP_SCALE`]): its
/// accent, its halos and mist, and how each floating piece bobs (pivot, rise and period, phase).
pub struct MapEffects {
    pub accent: Vec3,
    pub halos: Vec<Halo>,
    pub mist: Vec<Mist>,
    pub pieces: Vec<(Vec3, (f32, f32), f32)>,
}

/// The `variant`th ruin of `kind` for the map bake, turned by `turn` radians about its middle
/// (the harbour light faces its water) and scaled by [`MAP_SCALE`]: its stone as one model, cut
/// off just under the ground (the walk sinks the rest into uneven ground; the map's ground is
/// drawn flat), each floating piece as a model of its own (the map bobs it, but doesn't turn
/// it), and what glows round them.
pub fn for_map(kind: RuinKind, variant: u8, turn: f32) -> (super::Model, Vec<super::Model>, MapEffects) {
    let m = model(kind, variant);
    let k = MAP_SCALE;
    let q = Quat::from_rotation_z(turn);
    let at = |p: Vec3| q * p * k;
    let scaled = |mut geo: Geo, floor: Option<f32>| {
        for v in &mut geo.vertices {
            v.position = at(v.position);
            v.normal = (q * v.normal.truncate()).extend(v.normal.w);
            if let Some(floor) = floor {
                v.position.z = v.position.z.max(floor);
            }
        }
        geo
    };
    let body = super::Model { geo: scaled(m.geo, Some(-0.2)), ..Default::default() };
    let mut pieces = Vec::new();
    let mut motion = Vec::new();
    for f in m.floating {
        motion.push((at(f.pivot), (f.bob.0 * k, f.bob.1), f.phase));
        pieces.push(super::Model { geo: scaled(f.geo, None), silhouette_shadow: true, ..Default::default() });
    }
    let halos = m.halos.into_iter().map(|h| Halo { at: at(h.at), r: h.r * k, ..h }).collect();
    let mist = m
        .mist
        .into_iter()
        .map(|mist| Mist { at: at(mist.at), along: q * mist.along, lean: q * mist.lean, sink: (at(mist.sink.0), mist.sink.1), scale: mist.scale * k, shell: mist.shell * k, ..mist })
        .collect();
    (body, pieces, MapEffects { accent: m.accent, halos, mist, pieces: motion })
}

// ------------------------------------------------------------------ shared pieces

/// A hewn block: rings of eight corners (a rectangle round `c`, `half` out, each corner cut by
/// `chamfer` of the narrower half) from `z0` to `z1`, its bottom ring `(c0, half0)` and top
/// ring `(c1, half1)`, so it can taper, flare or lean. One part, capped top and bottom.
#[allow(clippy::too_many_arguments)]
fn hewn(g: &mut Geo, mat: Mat, shade: f32, bottom: (Vec2, Vec2, f32), top: (Vec2, Vec2, f32), chamfer: f32) {
    hewn_cells(g, mat, shade, bottom, top, chamfer, CELL);
}

/// [`hewn`], its sides cut into cells about `cell` across: finer for a big face the sky tracing
/// would otherwise smudge.
#[allow(clippy::too_many_arguments)]
fn hewn_cells(g: &mut Geo, mat: Mat, shade: f32, (c0, half0, z0): (Vec2, Vec2, f32), (c1, half1, z1): (Vec2, Vec2, f32), chamfer: f32, cell: f32) {
    let (a, b) = (chamfered(c0, half0, z0, chamfer), chamfered(c1, half1, z1, chamfer));
    g.one_part(|g| {
        for i in 0..8 {
            let k = (i + 1) % 8;
            let n = (a[k] - a[i]).cross(b[i] - a[i]).normalize_or_zero();
            let along = (a[k] - a[i]).normalize_or_zero();
            fine_quad(g, mat, shade, n, [a[i], a[k], b[k], b[i]], |p| vec2(p.dot(along), p.z), cell);
        }
        let top: Vec<Vec2> = b.iter().map(|p| p.truncate()).collect();
        let mut rev = a;
        rev.reverse();
        let bottom: Vec<Vec2> = rev.iter().map(|p| p.truncate()).collect();
        for (pts, uv, n) in [(b.to_vec(), top, Vec3::Z), (rev.to_vec(), bottom, -Vec3::Z)] {
            // A fan of quads and a triangle: `face` takes three or four corners.
            for j in [0usize, 2, 4] {
                g.face(mat, shade, n, &[pts[0], pts[j + 1], pts[j + 2], pts[j + 3]], &[uv[0], uv[j + 1], uv[j + 2], uv[j + 3]]);
            }
            g.face(mat, shade, n, &[pts[0], pts[6], pts[7]], &[uv[0], uv[6], uv[7]]);
        }
    });
}

/// The corners of a box's outline at height `z`, round `c`, its corners cut off by `chamfer`
/// of its shorter half: counter-clockwise from above, starting on the -y side, so sides 0, 2,
/// 4 and 6 are the -y, +x, +y and -x faces and the odd ones the cut corners.
fn chamfered(c: Vec2, half: Vec2, z: f32, chamfer: f32) -> [Vec3; 8] {
    let k = half.min_element() * chamfer;
    let (lo, hi) = (c - half, c + half);
    [
        vec3(lo.x + k, lo.y, z),
        vec3(hi.x - k, lo.y, z),
        vec3(hi.x, lo.y + k, z),
        vec3(hi.x, hi.y - k, z),
        vec3(hi.x - k, hi.y, z),
        vec3(lo.x + k, hi.y, z),
        vec3(lo.x, hi.y - k, z),
        vec3(lo.x, lo.y + k, z),
    ]
}

/// A block standing on `outline` (counter-clockwise from above, star-shaped round `inside`)
/// from `z0` to `z1`. One part.
fn column(g: &mut Geo, mat: Mat, shade: f32, outline: &[Vec2], inside: Vec2, z0: f32, z1: f32) {
    g.one_part(|g| {
        let n = outline.len();
        for i in 0..n {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let normal = (b - a).perp().normalize_or_zero() * -1.0;
            let along = (b - a).normalize_or_zero();
            fine_quad(g, mat, shade, normal.extend(0.0), [a.extend(z0), b.extend(z0), b.extend(z1), a.extend(z1)], |p| vec2(p.truncate().dot(along), p.z), CELL);
            g.face(mat, shade, Vec3::Z, &[inside.extend(z1), a.extend(z1), b.extend(z1)], &[inside, a, b]);
            g.face(mat, shade, -Vec3::Z, &[inside.extend(z0), b.extend(z0), a.extend(z0)], &[inside, b, a]);
        }
    });
}

/// A chunk of broken stone standing on `outline` (convex, counter-clockwise from above) from
/// `z0`, its top the plane `top` (its height at a point). Each side's rim is bevelled in and
/// down by `bevel` (of the side's two ends), so its edges read worn; a side against a
/// neighbour as high as it is takes 0, so no groove runs along the joint. One part.
fn chunk(g: &mut Geo, mat: Mat, shade: f32, outline: &[Vec2], z0: f32, top: impl Fn(Vec2) -> f32, bevel: impl Fn(Vec2, Vec2) -> f32) {
    // Corners that close up to under a tenth (as clipping leaves them) dropped first.
    let mut kept: Vec<Vec2> = Vec::new();
    for &p in outline {
        if kept.last().is_none_or(|q| q.distance(p) > 0.1) {
            kept.push(p);
        }
    }
    if kept.len() > 3 && kept[0].distance(kept[kept.len() - 1]) <= 0.1 {
        kept.pop();
    }
    let outline = &kept[..];
    let n = outline.len();
    let d: Vec<f32> = (0..n).map(|i| bevel(outline[i], outline[(i + 1) % n])).collect();
    // The lid's corners: where the sides, each moved in by its bevel, cross.
    let lid: Vec<Vec3> = (0..n)
        .map(|i| {
            let j = (i + n - 1) % n;
            let (p, a, b) = (outline[j], outline[i], outline[(i + 1) % n]);
            let (n0, n1) = ((a - p).perp().normalize_or_zero(), (b - a).perp().normalize_or_zero());
            let det = n0.perp_dot(n1);
            let u = if det.abs() < 0.2 { (n0 + n1) * (d[j] + d[i]) * 0.5 / (1.0 + n0.dot(n1)).max(0.2) } else { vec2(d[j] * n1.y - d[i] * n0.y, d[i] * n0.x - d[j] * n1.x) / det };
            let q = a + u;
            q.extend(top(q))
        })
        .collect();
    // How far down the rim's bevel reaches at each corner.
    let drop: Vec<f32> = (0..n).map(|i| d[i].max(d[(i + n - 1) % n])).collect();
    g.one_part(|g| {
        for i in 0..n {
            let k = (i + 1) % n;
            let (a, b) = (outline[i], outline[k]);
            let out = -(b - a).perp().normalize_or_zero();
            let along = (b - a).normalize_or_zero();
            let (ta, tb) = (a.extend(top(a) - drop[i]), b.extend(top(b) - drop[k]));
            fine_quad(g, mat, shade, out.extend(0.0), [a.extend(z0), b.extend(z0), tb, ta], |p| vec2(p.truncate().dot(along), p.z), CELL);
            // The bevel, or where a side without one meets a bevelled corner, the wall's last
            // sliver up to the lid.
            let mut rim: Vec<Vec3> = Vec::new();
            for q in [ta, tb, lid[k], lid[i]] {
                if rim.last().is_none_or(|r: &Vec3| r.distance(q) > 0.02) && (rim.is_empty() || rim[0].distance(q) > 0.02) {
                    rim.push(q);
                }
            }
            if rim.len() < 3 {
                continue;
            }
            let nrm = if d[i] > 0.0 { (rim[1] - rim[0]).cross(rim[2] - rim[0]).normalize_or_zero() } else { out.extend(0.0) };
            let nrm = if nrm.dot(out.extend(0.5)) < 0.0 { -nrm } else { nrm };
            face_to(g, mat, shade, nrm, &rim);
        }
        let mid = lid.iter().copied().sum::<Vec3>() / n as f32;
        let tris: Vec<[Vec3; 3]> = (0..n).map(|i| [mid, lid[i], lid[(i + 1) % n]]).collect();
        let nrm = (lid[1] - lid[0]).cross(lid[2] - lid[0]).normalize_or_zero();
        fine_tris(g, mat, shade, nrm * nrm.z.signum(), &tris);
    });
}

/// A flat quad (counter-clockwise from outside) cut into cells about `cell` across ([`CELL`]
/// mostly), so the walk's sky and sun tracing, kept per corner, doesn't smear a shadow across a
/// whole wall.
fn fine_quad(g: &mut Geo, mat: Mat, shade: f32, n: Vec3, [p0, p1, p2, p3]: [Vec3; 4], uv: impl Fn(Vec3) -> Vec2, cell: f32) {
    let cuts = |len: f32| ((len / cell).ceil() as usize).clamp(1, 16);
    let (nu, nv) = (cuts((p1 - p0).length().max((p2 - p3).length())), cuts((p3 - p0).length().max((p2 - p1).length())));
    let at = |u: usize, v: usize| {
        let (u, v) = (u as f32 / nu as f32, v as f32 / nv as f32);
        p0.lerp(p1, u).lerp(p3.lerp(p2, u), v)
    };
    for v in 0..nv {
        for u in 0..nu {
            let q = [at(u, v), at(u + 1, v), at(u + 1, v + 1), at(u, v + 1)];
            g.face(mat, shade, n, &q, &q.map(&uv));
        }
    }
}

/// A standing stone built at the origin, its broad faces across x (`half` at the foot: x
/// across, y along), from 3 under the ground to about `height`. Ten straight facets round,
/// in five bands, tapering to `top` of the foot with its top `lean` over; cut off at the top
/// by a plane tipped `slope` degrees towards `cut` degrees round, with a few chamfers. Lichen
/// crosses at `lichen` (heights as fractions, offsets along as fractions of the half) on the
/// face at `side` (+1 or -1 along x). One part, the lichen others.
#[allow(clippy::too_many_arguments)]
fn menhir(g: &mut Geo, rng: &mut Rng, mat: Mat, shade: f32, (half, top): (Vec2, f32), height: f32, lean: Vec2, (cut, slope): (f32, f32), lichen: &[(f32, f32)], side: f32) {
    let (hx, hy) = (half.x, half.y);
    // The outline: broad flat faces across x, the ends cut back.
    let outline: Vec<Vec2> = [(1.0, -0.5), (1.03, 0.0), (0.97, 0.45), (0.5, 1.0), (-0.55, 0.95), (-1.0, 0.4), (-1.02, -0.05), (-0.98, -0.5), (-0.5, -1.0), (0.55, -0.95)]
        .iter()
        .map(|&(x, y): &(f32, f32)| {
            let jx = if x.abs() > 0.9 { rng.range(-0.03, 0.03) } else { rng.range(-0.1, 0.1) };
            vec2(x * hx * (1.0 + jx), y * hy * rng.range(0.92, 1.06))
        })
        .collect();
    let n = outline.len();
    let z0 = -3.0;
    let taper = |f: f32| 1.0 - (1.0 - top) * f;
    let centre = |f: f32| lean * f;
    let level = |rng: &mut Rng, f: f32, z: f32| -> Vec<Vec3> {
        // Chiselled: the corners in the middle bands knocked in or out a little, so each band
        // of each face breaks into facets.
        let wobble = if f > 0.0 && f < 1.0 { 0.85 } else { 0.0 };
        outline.iter().map(|p| (centre(f) + *p * taper(f) + vec2(rng.range(-wobble, wobble), rng.range(-wobble, wobble) * 0.6)).extend(z)).collect()
    };
    let dir = Vec2::from_angle(cut.to_radians());
    let tip = slope.to_radians().tan();
    let plane = |p: Vec2| height + (p - centre(1.0)).dot(dir) * tip;
    let mut rings: Vec<Vec<Vec3>> = Vec::new();
    // The cap: the cut plane over most of the top, three corners drawn in under bigger chamfers.
    let big = (rng.f() * n as f32) as usize % n;
    let top = level(rng, 1.0, 0.0);
    let cap: Vec<Vec3> = top
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let k = if (i + n - big) % n < 3 { 0.55 } else { 0.84 };
            let q = centre(1.0) + (p.truncate() - centre(1.0)) * k;
            q.extend(plane(q))
        })
        .collect();
    let shoulder: Vec<Vec3> = top
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let drop = if (i + n - big) % n < 3 { rng.range(2.0, 2.8) } else { rng.range(0.6, 1.1) };
            p.truncate().extend(plane(p.truncate()) - drop)
        })
        .collect();
    let hz = |rings: &[Vec<Vec3>]| rings.last().map(|r| r.iter().map(|p| p.z).fold(f32::MAX, f32::min)).unwrap_or(height);
    rings.push(cap.clone());
    rings.push(shoulder);
    let low = hz(&rings);
    for f in [0.78, 0.56, 0.34, 0.14, 0.0] {
        let z = z0 + (low - z0) * f;
        rings.push(level(rng, f * (low - z0) / (height - z0), z));
    }
    let refs: Vec<&[Vec3]> = rings.iter().map(|r| r.as_slice()).collect();
    let mid = cap.iter().copied().sum::<Vec3>() / cap.len() as f32;
    let first = g.indices.len();
    lump_rings(g, mat, shade, &refs, &[mid], &[Vec3::Z * z0]);
    // Where the face at `side` is at (y, z): a ray in along x onto the stone's own facets.
    let face_x = |g: &Geo, y: f32, z: f32| -> Option<f32> {
        g.indices[first..]
            .chunks(3)
            .filter_map(|t| {
                let [a, b, c] = [0, 1, 2].map(|i| g.vertices[t[i] as usize].position);
                let (a2, b2, c2) = (vec2(a.y, a.z), vec2(b.y, b.z), vec2(c.y, c.z));
                let area = (b2 - a2).perp_dot(c2 - a2);
                if area.abs() < 1e-6 {
                    return None;
                }
                let p = vec2(y, z);
                let (u, v) = ((p - a2).perp_dot(c2 - a2) / area, (b2 - a2).perp_dot(p - a2) / area);
                (u >= 0.0 && v >= 0.0 && u + v <= 1.0).then_some(a.x + (b.x - a.x) * u + (c.x - a.x) * v)
            })
            .max_by(|p, q| (p * side).total_cmp(&(q * side)))
    };
    // Lichen: little crosses of squares on the broad face.
    for &(f, along) in lichen {
        let fh = (z0 + (height - z0) * f - z0) / (height - z0);
        let c = vec2(along * hy * taper(fh) + centre(fh).y, z0 + (height - z0) * f);
        // Two or three flat four-leaf crosses, their squares laid on the face (each corner on
        // the facet under it, 0.1 proud), the patch one part so no ink runs between them.
        let mut squares = Vec::new();
        for (cy, cz) in [(0.0, 0.0), (1.9, 2.4), (-1.6, -2.6)] {
            for (dy, dz) in [(0.0, 0.0), (0.75, 0.0), (-0.75, 0.0), (0.0, 0.75), (0.0, -0.75)] {
                let (y, z) = (c.x + cy + dy, c.y + cz + dz);
                let corners = [(-0.36, -0.36), (0.36, -0.36), (0.36, 0.36), (-0.36, 0.36)].map(|(a, b)| face_x(g, y + a, z + b).map(|x| vec3(x + side * 0.1, y + a, z + b)));
                if let [Some(a), Some(b), Some(c), Some(d)] = corners {
                    squares.push([a, b, c, d]);
                }
            }
        }
        g.one_part(|g| {
            for q in &squares {
                let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or_zero();
                let n = if n.x * side < 0.0 { -n } else { n };
                face_to(g, Mat::Lichen, 1.0, n, q);
            }
        });
    }
}

/// A floating capstone along x, `len` × `depth` × `thick` round the origin: a rounded-off
/// slab, its ends blunt, its underside flat with a chamfer round it, its top in a dozen
/// facets rising to two humps, `humps` over the saddle between them (the -x one first).
fn capstone(g: &mut Geo, rng: &mut Rng, mat: Mat, shade: f32, (len, depth, thick): (f32, f32, f32), humps: (f32, f32)) {
    let n = 12;
    let outline: Vec<Vec2> = (0..n)
        .map(|i| {
            let a = (i as f32 + 0.5) / n as f32 * TAU;
            let (c, s) = (a.cos(), a.sin());
            // A rounded oblong: square-ish ends, so they're blunt, not pointed.
            vec2(c.signum() * c.abs().powf(0.45) * len * 0.5, s.signum() * s.abs().powf(0.75) * depth * 0.5) * rng.range(0.93, 1.0)
        })
        .collect();
    let (h0, h1) = humps;
    let crest = |x: f32| {
        let bump = |c: f32, h: f32| h * (-((x - c) / (len * 0.17)).powi(2)).exp();
        thick * 0.3 + bump(-len * 0.26, h0) + bump(len * 0.27, h1)
    };
    let ring = |rng: &mut Rng, k: f32, z: &dyn Fn(f32) -> f32| -> Vec<Vec3> { outline.iter().map(|p| (*p * k).extend(z(p.x * k) + rng.range(-0.25, 0.25))).collect() };
    let shoulder_z = |x: f32| thick * 0.05 + (crest(x) - thick * 0.3) * 0.75 + thick * 0.08;
    // Broad across the top, so it isn't a tent: a ring well in, nearly as high as the crest.
    let crown = ring(rng, 0.5, &|x| shoulder_z(x) + (crest(x) - shoulder_z(x)) * 0.85);
    let shoulder = ring(rng, 0.8, &shoulder_z);
    let side = ring(rng, 1.0, &|_| -thick * 0.05);
    let under = ring(rng, 0.97, &|_| -thick * 0.34);
    let flat = ring(rng, 0.8, &|_| -thick * 0.5);
    // Each hump a short blunt ridge, not a point.
    let hump = |x: f32, y: f32| [vec3(x - len * 0.05, y, crest(x) - 0.7), vec3(x + len * 0.05, -y, crest(x) - 0.8)];
    let [a0, a1] = hump(-len * 0.26, depth * 0.04);
    let [b0, b1] = hump(len * 0.27, depth * 0.02);
    let ridge = [a0, a1, vec3(0.0, -depth * 0.03, crest(0.0) * 0.98), b0, b1];
    let keel = [vec3(-len * 0.2, 0.0, -thick * 0.52), vec3(len * 0.2, 0.0, -thick * 0.52)];
    lump_rings(g, mat, shade, &[&crown, &shoulder, &side, &under, &flat], &ridge, &keel);
}

/// How finely [`fine_quad`] cuts a wall.
const CELL: f32 = 3.5;

/// A faceted lump: a top ring (counter-clockwise from above), its sides down to a lower ring of
/// as many corners, its top closing up to `ridge` and its underside down to `keel` (each a
/// point or a line of two, every ring corner joined to the nearer end). Every facet is a
/// triangle, so the rings needn't be flat. One part.
fn lump(g: &mut Geo, mat: Mat, shade: f32, top: &[Vec3], low: &[Vec3], ridge: &[Vec3], keel: &[Vec3]) {
    lump_rings(g, mat, shade, &[top, low], ridge, keel);
}

/// A faceted lump of `rings` from the top down (each counter-clockwise from above, all of as
/// many corners), the top closing up to the line of points `ridge` and the underside down to
/// `keel`, every ring corner joined to the nearest point. One part.
fn lump_rings(g: &mut Geo, mat: Mat, shade: f32, rings: &[&[Vec3]], ridge: &[Vec3], keel: &[Vec3]) {
    let tri = |g: &mut Geo, a: Vec3, b: Vec3, c: Vec3, up: f32| {
        // Facing `up` (+1) or down (-1), or outwards (0) as given: turned round if not.
        let (b, c) = if up != 0.0 && (b - a).cross(c - a).z * up < 0.0 { (c, b) } else { (b, c) };
        let n = (b - a).cross(c - a).normalize_or_zero();
        let (u, v) = ((b - a).normalize_or_zero(), n.cross((b - a).normalize_or_zero()));
        g.face(mat, shade, n, &[a, b, c], &[vec2(0.0, 0.0), vec2((b - a).dot(u), (b - a).dot(v)), vec2((c - a).dot(u), (c - a).dot(v))]);
    };
    let near = |line: &[Vec3], p: Vec3| -> usize {
        let d = |q: Vec3| (q - p).truncate().length();
        (0..line.len()).min_by(|&i, &j| d(line[i]).total_cmp(&d(line[j]))).unwrap_or(0)
    };
    // Closing a ring onto a line: each corner to its nearest point, and between two corners
    // whose nearest differ, the points between.
    let close = |g: &mut Geo, ring: &[Vec3], line: &[Vec3], up: f32| {
        let n = ring.len();
        for i in 0..n {
            let k = (i + 1) % n;
            let (ri, rk) = (near(line, ring[i]), near(line, ring[k]));
            tri(g, line[ri], ring[i], ring[k], up);
            let mut j = ri;
            while j != rk {
                let next = if rk > j { j + 1 } else { j - 1 };
                tri(g, line[j], ring[k], line[next], up);
                j = next;
            }
        }
    };
    g.one_part(|g| {
        close(g, rings[0], ridge, 1.0);
        for pair in rings.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            for i in 0..a.len() {
                let k = (i + 1) % a.len();
                // The sides, outward: counter-clockwise seen from outside.
                tri(g, b[i], b[k], a[k], 0.0);
                tri(g, b[i], a[k], a[i], 0.0);
            }
        }
        close(g, rings[rings.len() - 1], keel, -1.0);
    });
}

/// A box of `mat` from `o` along `a`, `b`, `c`, its edges bevelled, its shade jittered.
fn slab(g: &mut Geo, rng: &mut Rng, mat: Mat, o: Vec3, a: Vec3, b: Vec3, c: Vec3) {
    let bevel = (a.length().min(b.length()).min(c.length()) * 0.16).min(0.5);
    kit::cuboid(g, mat, jitter(rng, 0.07), o, a, b, c, bevel);
}

/// A block of `size` centred on `at`, turned `turn` about the vertical and tipped by `tip`.
fn rock(g: &mut Geo, rng: &mut Rng, mat: Mat, at: Vec3, size: Vec3, turn: f32, tip: Vec2) {
    let up = vec3(tip.x, tip.y, 1.0).normalize();
    let a = vec3(turn.cos(), turn.sin(), 0.0);
    let a = (a - up * a.dot(up)).normalize();
    let b = up.cross(a);
    let o = at - a * size.x * 0.5 - b * size.y * 0.5 - up * size.z * 0.5;
    slab(g, rng, mat, o, a * size.x, b * size.y, up * size.z);
}

/// A thin crack drawn on a face through `points` (on the face), `n` its outward normal.
fn crack(g: &mut Geo, points: &[Vec3], n: Vec3, w: f32) {
    g.one_part(|g| {
        for p in points.windows(2) {
            let along = (p[1] - p[0]).normalize_or_zero();
            let side = n.cross(along) * (w * 0.5);
            let lift = n * 0.04;
            let q = [p[0] - side + lift, p[1] - side + lift, p[1] + side + lift, p[0] + side + lift];
            g.face(Mat::Void, 1.4, n, &q, &[Vec2::ZERO; 4]);
        }
    });
}

/// A clump of leaf cubes round `at`, about `r` across, `leaf` (the lit tops, and the sides),
/// as the paintings tuck them into the rocks.
fn cube_bush(g: &mut Geo, rng: &mut Rng, at: Vec3, r: f32, (top, side): (Vec3, Vec3)) {
    let top = top * jitter(rng, 0.06);
    let s = (r * 0.42).max(0.5);
    let n = ((r / s) * (r / s) * 1.6).round().clamp(3.0, 14.0) as usize;
    g.one_part(|g| {
        nature::leaf_cube(g, at - vec3(r * 0.45, r * 0.45, 0.2), at + vec3(r * 0.45, r * 0.45, r * 0.55), side * 0.9, side * 0.7);
        for i in 0..n {
            let a = i as f32 * 2.399 + rng.range(-0.3, 0.3);
            let d = if i == 0 { 0.0 } else { r * rng.range(0.25, 0.62) };
            let h = if i == 0 { r * 0.55 } else { r * rng.range(0.05, 0.45) * (1.0 - d / r) };
            let m = s * rng.range(0.8, 1.15);
            let c = at + vec3(a.cos() * d, a.sin() * d, h + m * 0.5);
            let rgb = top * jitter(rng, 0.07) * (0.88 + 0.12 * (h / r));
            nature::leaf_cube(g, c - Vec3::splat(m * 0.5), c + Vec3::splat(m * 0.5), rgb, side);
        }
    });
}

/// A rounded bush of leaf-cube clumps round a dark heart, as the oak's crown: olive-yellow on
/// top to dark olive underneath.
fn clump_bush(g: &mut Geo, rng: &mut Rng, at: Vec3, r: f32, tall: f32, leaf: (Vec3, Vec3), cube: f32) {
    let rz = r * tall;
    nature::cube_crown(nature::Look::Walk, g, rng, at + Vec3::Z * (rz * 0.85), r, rz, cube, leaf);
}

/// The highland bushes' leaves, dark to light: olive.
const OLIVE: (Vec3, Vec3) = (vec3(58.0, 62.0, 12.0), vec3(164.0, 148.0, 30.0));
/// The meadow's: yellow-olive.
const MEADOW: (Vec3, Vec3) = (vec3(60.0, 66.0, 12.0), vec3(172.0, 160.0, 32.0));
/// The lakeshore's: yellow-green.
const SHORE: (Vec3, Vec3) = (vec3(70.0, 76.0, 26.0), vec3(176.0, 172.0, 72.0));

/// A tuft of grass blades on a ledge.
fn tuft(g: &mut Geo, rng: &mut Rng, at: Vec3, r: f32) {
    g.one_part(|g| {
        for i in 0..7 {
            let a = i as f32 * 2.399 + rng.range(-0.3, 0.3);
            let dir = vec3(a.cos() * 0.6, a.sin() * 0.6, 1.0);
            kit::leaf_in(g, Mat::Shoot, jitter(rng, 0.1) * 0.9, at + vec3(a.cos(), a.sin(), 0.0) * r * 0.25, dir, r * rng.range(0.8, 1.2), r * 0.35);
        }
    });
}

/// A patch of bare earth or grass on the ground round `c`, `r` across, its edge uneven, a
/// little above z = 0 so it shows over the terrain. Cut into small, even cells, as the shrine's
/// yard is, so the shadows traced at its corners don't smear into spokes.
fn ground_patch(g: &mut Geo, mat: Mat, shade: f32, c: Vec2, r: f32, z: f32, seed: f32) {
    let rings = (r / 1.6).ceil().max(1.0) as usize;
    let n = ((r * TAU / 1.6).ceil() as usize).max(18);
    let at = |i: usize, j: usize| {
        let a = (i % n) as f32 / n as f32 * TAU;
        let k = 1.0 + 0.1 * (a * 3.0 + seed).sin() + 0.07 * (a * 5.0 + seed * 2.0).cos();
        (c + vec2(a.cos(), a.sin()) * r * k * j as f32 / rings as f32).extend(z)
    };
    g.one_part(|g| {
        let m = c.extend(z);
        for i in 0..n {
            let (p, q) = (at(i, 1), at(i + 1, 1));
            g.face(mat, shade, Vec3::Z, &[m, p, q], &[m.truncate(), p.truncate(), q.truncate()]);
            for j in 1..rings {
                let quad = [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)];
                g.face(mat, shade, Vec3::Z, &quad, &quad.map(|p| p.truncate()));
            }
        }
    });
}

/// The shrine's yard: one grass patch over the union of `circles` (each holding `c`), its edge
/// uneven, `feather` wide at the rim where it fades from `inner` to `outer` (raw colours, as
/// the material would give them), so it melts into the grass round it. One part.
fn yard(g: &mut Geo, mat: Mat, c: Vec2, circles: &[(Vec2, f32)], z: f32, feather: f32, (inner, outer): ([u8; 3], [u8; 3])) {
    let reach = |u: Vec2| {
        circles
            .iter()
            .map(|&(o, r)| {
                let d = o - c;
                let b = u.dot(d);
                b + (r * r - d.length_squared() + b * b).max(0.0).sqrt()
            })
            .fold(0.0, f32::max)
    };
    // Cut into small, even cells (rings about 1 apart, 160 round), so the sky and sun traced
    // at each corner stay where they fall: a fan's long slivers smear every shadow into spokes.
    // The rim's outer edge sits a hair lower, which tells the recolouring how far out each
    // corner is.
    let (rings, n) = (24, 160);
    let edge: Vec<(Vec2, f32, f32)> = (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * TAU;
            let u = vec2(a.cos(), a.sin());
            let k = 1.0 + 0.05 * (a * 3.0 + 0.7).sin() + 0.04 * (a * 7.0 + 1.9).cos();
            (u, reach(u) * k, feather * (0.7 + 0.6 * hash01((i / 2 * 7919) as u32)))
        })
        .collect();
    let at = |i: usize, j: usize| {
        let (u, r, f) = edge[i % n];
        if j <= rings { (c + u * r * j as f32 / rings as f32).extend(z) } else { (c + u * (r + f)).extend(z - DROP) }
    };
    let start = g.vertices.len();
    g.one_part(|g| {
        for i in 0..n {
            let (p, q) = (at(i, 1), at(i + 1, 1));
            g.face(mat, 1.0, Vec3::Z, &[c.extend(z), p, q], &[c, p.truncate(), q.truncate()]);
            for j in 1..=rings {
                let quad = [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)];
                g.face(mat, 1.0, Vec3::Z, &quad, &quad.map(|p| p.truncate()));
            }
        }
    });
    for v in &mut g.vertices[start..] {
        let k = ((z - v.position.z) / DROP).clamp(0.0, 1.0);
        for (ch, (a, b)) in v.color.iter_mut().zip(inner.iter().zip(outer)) {
            *ch = (*a as f32 + (b as f32 - *a as f32) * k).round() as u8;
        }
    }
}
const DROP: f32 = 0.01;

// ------------------------------------------------------------------ the watchtower

/// The watchtower's blocks, as (half at the foot, half at the top, foot, top); see the modelling
/// sheet in docs/ruins.md. The base reaches well below the ground.
const TOWER_BASE: (f32, f32, f32, f32) = (10.4, 10.3, -9.0, 26.0);
const TOWER_SHAFT: (f32, f32, f32, f32) = (9.65, 9.4, 26.0, 53.0);
const TOWER_BAND: (f32, f32, f32, f32) = (9.85, 9.9, 54.2, 61.5);
/// How far in from its corner each seam's middle runs, and half its width (groove to lip).
const SEAM_IN: f32 = 4.2;
const SEAM_HALF: f32 = 1.1;
/// How far the whole seam stands off its face, past the ink round the stone beside it.
const SEAM_PROUD: f32 = 0.15;
/// Whether a faint glow (halos) spills round the seams onto the stone, as painted.
const SEAM_GLOW: bool = true;

/// One stretch of the watchtower's seam, from `a` to `b` on a face of normal `n`, built as the
/// front painting draws it across, from the far side `toward` the corner beside it: a dark
/// teal groove wall, a crystal of glowing cells (darker teal at their rims and joints, each
/// cut into a mottle of facets, a few washed pale), a thin dark line, and a chipped pale lip
/// lit by the glow. All of it glows (`Grain::Rune`), in shades of the rune colour sampled from
/// the painting; the recolouring for a repeat's accent scales them all alike. `caps` says
/// whether the stretch starts and ends the seam: there it is cut off at a slant, as painted,
/// lower on the groove's side at both ends; elsewhere it runs on a little into the next one.
fn seam(g: &mut Geo, rng: &mut Rng, a: Vec3, b: Vec3, n: Vec3, toward: Vec3, (cap_lo, cap_hi): (bool, bool)) {
    let up = (b - a).normalize();
    let side = (toward - n * toward.dot(n) - up * toward.dot(up)).normalize();
    let len = (b - a).length();
    let end_lo = |u: f32| if cap_lo { 0.7 * (u + SEAM_HALF) } else { -0.2 };
    let end_hi = |u: f32| if cap_hi { len - 0.5 * (u + SEAM_HALF) } else { len + 0.2 };
    // A glowing quad over the corners (u across towards the corner, v up from `a`, cut off at
    // the ends), `lift` off the face; `deep` > 1 deepens the colour away from its strongest
    // channel, `white` mixes it towards white.
    let quad = |g: &mut Geo, corners: [(f32, f32); 4], lift: f32, shade: f32, deep: f32, white: f32| {
        let mut p = corners.map(|(u, v)| a + side * u + up * v.clamp(end_lo(u), end_hi(u)) + n * (lift + SEAM_PROUD));
        if (p[1] - p[0]).cross(p[2] - p[0]).dot(n) < 0.0 {
            p.reverse();
        }
        let start = g.vertices.len();
        g.face(Mat::RuneCyan, shade, n, &p, &[vec2(0., 0.), vec2(0., 1.), vec2(1., 1.), vec2(1., 0.)]);
        for v in &mut g.vertices[start..] {
            let top = v.color[..3].iter().copied().max().unwrap_or(0) as f32;
            for c in &mut v.color[..3] {
                let deeper = (top - (top - *c as f32) * deep).max(0.0);
                *c = (deeper + (255.0 - deeper) * white).round() as u8;
            }
        }
    };
    // A band the stretch's whole length.
    let band = |g: &mut Geo, u0: f32, u1: f32, lift: f32, shade: f32, deep: f32, white: f32| {
        quad(g, [(u0, -1.0), (u1, -1.0), (u1, len + 1.0), (u0, len + 1.0)], lift, shade, deep, white);
    };
    // The walk lights a glowing face brighter than its shade (about 1.4 to 2 times), so these
    // shades are set to come out at the painting's colours, sampled across its seam.
    let (core, edge) = (0.65, 0.14);
    // The groove's far wall, darker towards the crystal, and the dark line before the lip.
    band(g, -SEAM_HALF, -0.85, 0.12, 0.18, 1.3, 0.0);
    band(g, -0.85, -core, 0.12, 0.12, 1.3, 0.0);
    band(g, core, core + 0.15, 0.12, 0.27, 1.0, 0.0);
    // The lip: chipped, in short pieces of their own paleness, its outer edge ragged.
    let mut v = -0.2;
    let mut w = SEAM_HALF - rng.range(0.0, 0.25);
    while v < len + 0.2 {
        let v1 = (v + rng.range(0.6, 1.6)).min(len + 0.2);
        let w1 = SEAM_HALF - rng.range(0.0, 0.25);
        quad(g, [(core + 0.15, v), (w, v), (w1, v1), (core + 0.15, v1)], 0.12, rng.range(0.36, 0.46), 1.0, rng.range(0.3, 0.55));
        (v, w) = (v1, w1);
    }
    // Under the cells, the crystal's dark rim, which shows in their joints too.
    band(g, -core, core, 0.17, 0.3, 1.5, 0.0);
    // The cells: long, their few joints slanting, each brighter down its middle than at its
    // sides, so the crystal looks rounded. Inside, each is a fine mottle of facets: cut across
    // at a slant every third to four fifths of a unit and along once, every piece its own shade, a few paler.
    let (lo, hi) = (-core + edge, core - edge);
    // Where the seam runs on into the next stretch, the cells end square there and meet the
    // next one's edge to edge (the stretches are all lifted along the face's own normal), so no
    // joint shows.
    let mut v = 0.0;
    let mut slant = if cap_lo { rng.range(-0.5, 0.5) } else { 0.0 };
    while v < len {
        let v1 = if len - v < 2.5 { len } else { v + rng.range(1.8, 3.6) };
        let next_slant = if v1 < len || cap_hi { rng.range(-0.5, 0.5) } else { 0.0 };
        let gap = if v1 < len { 0.03 } else { 0.0 };
        // Where the cuts across this cell run: (height at the middle, slant either side).
        let mut cuts = vec![(v, slant)];
        let mut base = v + rng.range(0.3, 0.8);
        while base < v1 - gap - 0.3 {
            cuts.push((base, rng.range(-0.45, 0.45)));
            base += rng.range(0.3, 0.8);
        }
        cuts.push((v1 - gap, next_slant));
        let at = |(base, slant): (f32, f32), u: f32| base + slant * u / hi;
        let side_w = 0.12;
        for pair in cuts.windows(2) {
            let (c0, c1) = (pair[0], pair[1]);
            let split = rng.range(-0.22, 0.22);
            let pieces = [(lo, lo + side_w, 0.85), (lo + side_w, split, 1.0), (split, hi - side_w, 1.0), (hi - side_w, hi, 0.88)];
            let (left, right) = (rng.range(0.6, 0.78), rng.range(0.68, 0.88));
            for (i, (u0, u1, k)) in pieces.into_iter().enumerate() {
                let base = if i < 2 { left } else { right };
                let white = if i == 1 || i == 2 { if rng.f() < 0.22 { rng.range(0.08, 0.18) } else { 0.0 } } else { 0.0 };
                quad(g, [(u0, at(c0, u0)), (u1, at(c0, u1)), (u1, at(c1, u1)), (u0, at(c1, u0))], 0.22, base * k, 1.5, white);
            }
        }
        v = v1;
        slant = next_slant;
    }
}

/// TEMPORARY: the broken-planed shaft, off for the crown's A/B renders.
const SHAFT_V2: bool = true;
/// TEMPORARY: the low angular rock base on bare earth.
const BASE_V2: bool = true;
/// The bare earth round the watchtower's foot.
const BARE: [u8; 3] = [196, 160, 112];

/// How a column of the watchtower's shaft lies: on a cut corner, on a face where its planes
/// meet, or in the flat strip a seam runs up.
#[derive(Clone, Copy, PartialEq)]
enum Lay {
    Corner,
    Face,
    Flat,
}

/// The watchtower's shaft (`b` as [`TOWER_SHAFT`], round `o`): each face broken into a few broad
/// planes a little in or out of the plain block, the joints between them skew, and its cut
/// corners chipped back and lit warmer, as the painting's worn stone. A strip either side of
/// each seam stays flat, so the seam lies on it. It has no lid or floor: the base closes its
/// foot, and the window block's bevelled foot, built with that block from the edge this
/// returns, closes its top. That edge is uneven, so the joint under the window block wanders.
/// Returns the top edge, each corner with its side of [`chamfered`] and how far along it.
fn tower_shaft(g: &mut Geo, mat: Mat, shade: f32, o: Vec2, b: (f32, f32, f32, f32)) -> Vec<(Vec3, usize, f32)> {
    let mut rng = Rng::new(0x5a_af);
    // The columns round the outline: each side's first corner, then, on the faces, where the
    // planes meet; on the two faces with a seam (+x and -x), the flat strip under it.
    let mut cols: Vec<(usize, f32, Lay)> = Vec::new();
    for side in 0..8 {
        cols.push((side, 0.0, Lay::Corner));
        let inner: &[(f32, Lay)] = match side {
            0 => &[(0.25, Lay::Face), (0.5, Lay::Face), (0.75, Lay::Face)],
            2 | 6 => &[(0.3, Lay::Face), (0.56, Lay::Face), (0.75, Lay::Flat), (0.93, Lay::Flat)],
            4 => &[(0.2, Lay::Face), (0.4, Lay::Face), (0.6, Lay::Face), (0.8, Lay::Face)],
            _ => &[],
        };
        cols.extend(inner.iter().map(|&(t, lay)| (side, t, lay)));
    }
    // Rows 2 and 3 are the fractures: the stone above each set back a little from the stone
    // below, with a narrow worn ledge between them. Each face has its own, bending a few times
    // and tapering at its ends (its ledge fading to nothing): on the right face it climbs
    // from low just past the front corner towards the outer edge, as painted; on the back, one
    // climbs in from the −x face's outer edge towards its seam, and one steps down the −y
    // face, round the left corner, and drops across the lit left face's outer part into the
    // plinth. Past that it runs on unseen along the plinth, and up round the front corner,
    // without a ledge, so the two faces' breaks stay apart. (How far up the shaft each
    // runs, and how deep its ledge is, round the outline: `u` is the side plus how far along
    // it; odd sides are the cut corners, so the −y face is 8 to 9.)
    let joint = 2;
    let last = 5;
    let keys = [
        (1.0, 0.2, 0.7), (2.0, 0.13, 1.0), (2.3, 0.04, 0.5), (2.56, 0.025, 0.0), (2.75, 0.16, 0.0), (3.0, 0.28, 0.0),
        (4.0, 0.3, 0.0), (4.2, 0.4, 0.5), (4.4, 0.45, 1.0), (4.6, 0.6, 0.6),
        (4.8, 0.64, 1.0), (5.0, 0.74, 0.4), (5.01, 0.74, 0.0),
        (5.99, 0.38, 0.0), (6.0, 0.38, 0.3), (6.3, 0.46, 1.0), (6.56, 0.6, 1.0), (6.75, 0.64, 0.0),
        (7.99, 0.72, 0.0), (8.0, 0.72, 0.3), (8.25, 0.6, 1.0), (8.5, 0.5, 1.0), (8.75, 0.22, 1.0), (9.0, 0.06, 0.5),
    ];
    let fracture = |u: f32| {
        let u = if u < 1.0 { u + 8.0 } else { u };
        let k = keys.windows(2).find(|w| u <= w[1].0).unwrap_or(&keys[keys.len() - 2..]);
        let f = ((u - k[0].0) / (k[1].0 - k[0].0)).clamp(0.0, 1.0);
        (k[0].1 + (k[1].1 - k[0].1) * f, k[0].2 + (k[1].2 - k[0].2) * f)
    };
    let normal = [-Vec3::Y, Vec3::ZERO, Vec3::X, Vec3::ZERO, Vec3::Y, Vec3::ZERO, -Vec3::X, Vec3::ZERO];
    let mut grid: Vec<Vec<Vec3>> = Vec::new();
    for &(side, t, lay) in &cols {
        let (at, depth) = fracture(side as f32 + t);
        let jz = b.2 + (b.3 - b.2) * at;
        let rows = [b.2, (b.2 + jz) / 2.0, jz, jz, (jz + b.3) / 2.0, b.3];
        let mut col: Vec<Vec3> = Vec::new();
        for (j, &z0) in rows.iter().enumerate() {
            if j == joint + 1 {
                // The ledge: up from the joint and back into the face.
                let p = col[joint];
                let n = if lay == Lay::Corner { (p.truncate() - o).normalize().extend(0.0) } else { normal[side] };
                let back = if lay == Lay::Flat { 0.0 } else { rng.range(0.2, 0.35) * depth };
                col.push(p + Vec3::Z * (0.05 + rng.range(0.13, 0.25) * depth) - n * back);
                continue;
            }
            let room = ((rows[j.min(last - 1) + 1] - z0).min(z0 - rows[j.max(1) - 1]) * 0.3).min(1.8);
            let z = if j == 0 || (j == last && lay == Lay::Flat) {
                z0
            } else if j == last {
                z0 + rng.range(-0.6, 0.15)
            } else if j == joint {
                z0 + rng.range(-0.5, 0.5) * depth
            } else {
                z0 + rng.range(-room, room)
            };
            let half = b.0 + (b.1 - b.0) * (z - b.2) / (b.3 - b.2);
            let ring = chamfered(o, Vec2::splat(half), z, 0.1);
            let t = if lay == Lay::Face { t + rng.range(-0.05, 0.05) } else { t };
            let p = ring[side].lerp(ring[(side + 1) % 8], t);
            // The corners chipped back a little, unevenly; the front corner's bevel once deeply,
            // below the seam's foot, as painted.
            let (lo, hi): (f32, f32) = match (lay, j) {
                (Lay::Flat, _) => (0.0, 0.0),
                (Lay::Corner, 0) => (-0.2, 0.0),
                // The left corner chipped back just under the window block, as painted.
                (Lay::Corner, j) if j == last && (side == 1 || side == 2) => (-0.75, -0.55),
                (Lay::Corner, j) if j == last => (-0.25, 0.0),
                (Lay::Corner, 4) if side == 3 || side == 4 => (-1.0, -0.8),
                (Lay::Corner, _) => (-0.5, 0.0),
                (Lay::Face, 0) => (-0.15, 0.15),
                (Lay::Face, j) if j == last => (-0.15, 0.08),
                (Lay::Face, j) if j == joint => (0.0, 0.4 * depth),
                // Stone lost from under the left window, a shallow scoop that catches the light.
                (Lay::Face, 4) if side == 2 && t < 0.4 => (-0.8, -0.6),
                // The right face kept broad under its window.
                (Lay::Face, 4) if side == 4 => (-0.12, 0.1),
                (Lay::Face, _) => (-0.35, 0.3),
            };
            // Where the fracture runs down into the plinth, the thin band under it lies flat,
            // so it doesn't crumple into slivers.
            let thin = if j <= joint { ((jz - b.2) / 4.0).clamp(0.0, 1.0) } else { 1.0 };
            let n = if lay == Lay::Corner { (p.truncate() - o).normalize().extend(0.0) } else { normal[side] };
            col.push(p + n * rng.range(lo, hi.max(lo + 1e-3)) * thin);
        }
        grid.push(col);
    }
    // Each cell in two triangles, split either way, each its own plane.
    // Each cell's tone, a little lighter or darker than its neighbours, so its planes read as
    // separate stones; the ledge lighter, worn by the weather.
    let mut tris: Vec<([Vec3; 3], f32, f32)> = Vec::new();
    for i in 0..cols.len() {
        let k = (i + 1) % cols.len();
        let corner = cols[i].0 % 2 == 1;
        for j in 0..last {
            let [a, b, c, d] = [grid[i][j], grid[k][j], grid[k][j + 1], grid[i][j + 1]];
            let pair = if rng.f() < 0.5 { [[a, b, c], [a, c, d]] } else { [[a, b, d], [b, c, d]] };
            let tone = if j == joint { 1.0 + 0.06 * fracture(cols[i].0 as f32 + cols[i].1).1 } else { rng.range(0.96, 1.04) };
            // How much warmer it catches the light: the ledges most, the front corner's narrow
            // bevel only a little.
            let warm = if j == joint { 1.0 } else if cols[i].0 == 3 { 0.35 } else if corner { 0.8 } else { 0.0 };
            tris.extend(pair.map(|t| (t, warm, tone)));
        }
    }
    let cuts = cuts_for(tris.iter().map(|(t, _, _)| t));
    g.one_part(|g| {
        for &(ref t, warm, tone) in &tris {
            let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
            let out = ((t[0] + t[1] + t[2]).truncate() / 3.0 - o).extend(0.0);
            let n = if n.dot(out).abs() < 0.05 * out.length() { n * n.z.signum() } else { n * n.dot(out).signum() };
            let start = g.vertices.len();
            cut_tri(g, mat, shade * tone * (1.0 + 0.06 * warm), n, t, cuts);
            // The worn edges catch the light warmer.
            for v in &mut g.vertices[start..] {
                v.color[0] = (v.color[0] as f32 * (1.0 + 0.05 * warm)).min(255.0) as u8;
                v.color[2] = (v.color[2] as f32 * (1.0 - 0.05 * warm)) as u8;
            }
        }
    });
    cols.iter().zip(&grid).map(|(&(side, t, _), col)| (col[last], side, t)).collect()
}

/// Highland: a tall square tower of warm brown basalt in three blocks (the base, a shaft
/// barely narrower, a band over it with a slit window in each face), its crown broken: a
/// stepped remnant still stands over the left corner, and the piece that broke off the right
/// hovers above the gap with a chip of it. Cyan seams glow up its front and rear corners.
/// It stands on a craggy outcrop with leaf-cube bushes round it and a trodden path to a low
/// door in its left face.
fn watchtower() -> RuinModel {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x70_3e_e1);
    let stone = Mat::Basalt;
    // A little off the node, as painted.
    let o = vec2(0.45, -0.45);
    let ch = 0.1;
    let block = |g: &mut Geo, shade: f32, b: (f32, f32, f32, f32)| hewn(g, stone, shade, (o, Vec2::splat(b.0), b.2), (o, Vec2::splat(b.1), b.3), ch);
    if BASE_V2 {
        // Cut fine, so where the rocks lean into it, their shadow on it doesn't smear far up.
        hewn_cells(&mut g, stone, 1.0, (o, Vec2::splat(TOWER_BASE.0), TOWER_BASE.2), (o, Vec2::splat(TOWER_BASE.1), TOWER_BASE.3), ch, 1.4);
    } else {
        block(&mut g, 1.0, TOWER_BASE);
    }
    // A block's half at height z.
    let half_at = |b: (f32, f32, f32, f32), z: f32| b.0 + (b.1 - b.0) * (z - b.2) / (b.3 - b.2);
    let o3 = o.extend(0.0);
    // Where the window block overhangs the shaft (below), the seams don't step out with it: each
    // leans out gently from lower down on a wedge of stone, part of the shaft so no ink outlines
    // it, and runs on nearly straight, as painted. (Where the lean starts, on the shaft, at the
    // shaft's top, and at the window block's foot.)
    let lean = |s: f32| {
        let at = |half: f32, z: f32| o3 + vec3(s * half, s * (TOWER_BAND.1 - SEAM_IN), z);
        let rz = 47.0;
        (rz, at(half_at(TOWER_SHAFT, rz), rz), at(TOWER_SHAFT.1, TOWER_SHAFT.3), at(TOWER_BAND.0, TOWER_BAND.2))
    };
    let mut shaft_top = Vec::new();
    g.one_part(|g| {
        if SHAFT_V2 {
            shaft_top = tower_shaft(g, stone, 0.97, o, TOWER_SHAFT);
        } else {
            block(g, 0.97, TOWER_SHAFT);
        }
        for s in [1.0, -1.0] {
            let (_, foot, corner, head) = lean(s);
            let n = Vec3::X * s;
            let wedge = |g: &mut Geo, nn: Vec3, mut p: Vec<Vec3>| {
                if (p[1] - p[0]).cross(p[2] - p[0]).dot(nn) < 0.0 {
                    p.reverse();
                }
                let uv: Vec<Vec2> = p.iter().map(|p| vec2(p.y + p.x, p.z)).collect();
                g.face(stone, 0.97, nn, &p, &uv);
            };
            let side = Vec3::Y * s * (SEAM_HALF + 0.02);
            for u in [-1.0, 1.0] {
                wedge(g, side.normalize() * u, vec![foot + side * u, corner + side * u, head + side * u]);
            }
            let lean_n = (n * (head - foot).z - Vec3::Z * (head - foot).dot(n)).normalize();
            wedge(g, lean_n, vec![foot - side, foot + side, head + side, head - side]);
        }
    });
    // The window block overhangs the shaft, its lower edge bevelled back to it.
    if !SHAFT_V2 {
        block(&mut g, 1.03, (TOWER_SHAFT.1, TOWER_BAND.0, TOWER_SHAFT.3 - 0.01, TOWER_BAND.2 + 0.01));
    }
    let h = TOWER_BAND.1;
    let top = TOWER_BAND.3;

    // The crown: the window block runs on up into it, and it has broken away towards the right
    // (-x +y) corner. It stands in chunks, each its own plane with a worn bevel round its rim:
    // whole over the left (+x -y) half, its front and back corners split off and sloping down to
    // them; past that, the break falls away in fractured planes, steeply at first, to a low
    // ledge of rubble at the right corner. A parapet of cut blocks runs along the back of the
    // whole half. Across the crown runs `c` (y - x, from the left corner to the right), along it
    // `d` (x + y, from the back corner to the front).
    let k = h * ch;
    let square = [vec2(h - k, -h), vec2(h, -h + k), vec2(h, h - k), vec2(h - k, h), vec2(-h + k, h), vec2(-h, h - k), vec2(-h, -h + k), vec2(-h + k, -h)];
    let cd = |p: Vec2| vec2(p.y - p.x, p.x + p.y);
    // The lines across (c = at + skew d, from the whole half out) and the splits along each
    // band between them (d = at + skew c).
    let across = [(2.0, 0.1), (8.4, -0.06), (14.6, 0.05)];
    // Each chunk: (band, d from, d to, its height in the middle, fall across, rise along). The
    // whole half's deck, in one piece so no joint rules it off, and its two corners; then the
    // break in two broad shelves (the first in two pieces) down to the low ledge.
    let chunks: [(usize, f32, f32, f32, f32, f32); 7] = [
        (0, -12.5, 11.5, 69.8, -0.02, -0.02),
        (0, 11.5, 99.0, 67.9, -0.05, -0.3),
        (0, -99.0, -12.5, 67.4, -0.05, 0.35),
        (1, 0.0, 99.0, 66.8, -0.14, -0.05),
        (1, -99.0, 0.0, 67.2, -0.14, 0.02),
        (2, -99.0, 99.0, 64.6, -0.1, 0.04),
        (3, -99.0, 99.0, 62.6, -0.06, 0.05),
    ];
    // Every chunk's outline and the plane of its top: (outline, a point on it, its height
    // there, its slope in x and y), the parapet's blocks after.
    let mut crown: Vec<(Vec<Vec2>, Vec2, f32, Vec2, f32)> = Vec::new();
    for &(b, d0, d1, z, fall, rise) in &chunks {
        let mut poly = square.to_vec();
        if b > 0 {
            let (at, skew) = across[b - 1];
            poly = clip(&poly, |p| cd(p).x - (at + skew * cd(p).y));
        }
        if b < across.len() {
            let (at, skew) = across[b];
            poly = clip(&poly, |p| (at + skew * cd(p).y) - cd(p).x);
        }
        poly = clip(&poly, |p| cd(p).y - (d0 + 0.08 * cd(p).x));
        poly = clip(&poly, |p| (d1 + 0.08 * cd(p).x) - cd(p).y);
        if poly.len() < 3 {
            continue;
        }
        let mid = poly.iter().copied().sum::<Vec2>() / poly.len() as f32;
        // c = y - x and d = x + y, so a slope across and along is this in x and y.
        crown.push((poly, mid, z, vec2(rise - fall, rise + fall), if b == 0 { 0.7 } else { 0.25 }));
    }
    // The parapet: a block on the left corner's +x edge a step down, then blocks along the -y
    // edge, the last chipped and sloping down to the break. (x from, x to, y from, y to, top,
    // its slope in x.)
    for (x0, x1, y0, y1, z, slope) in [
        (h - 3.4, h, -h + 3.0, -h + 6.0, 71.6, 0.0),
        (h - 3.0, h, -h + 6.1, -h + 8.6, 70.8, 0.0),
        (h - 3.4, h, -h, -h + 2.9, 72.2, 0.0),
        (h - 6.2, h - 3.0, -h, -h + 3.4, 72.9, 0.03),
        (h - 9.0, h - 6.3, -h, -h + 3.6, 72.5, -0.04),
        (h - 11.6, h - 9.1, -h, -h + 3.2, 72.1, 0.06),
        (h - 13.6, h - 11.7, -h, -h + 2.8, 71.0, 0.4),
    ] {
        let rect = [vec2(x0, y0), vec2(x1, y0), vec2(x1, y1), vec2(x0, y1)];
        let mut poly = rect.to_vec();
        for i in 0..square.len() {
            let (a, b) = (square[i], square[(i + 1) % square.len()]);
            poly = clip(&poly, |p| (b - a).perp_dot(p - a));
        }
        let mid = vec2(x0 + x1, y0 + y1) * 0.5;
        crown.push((poly, mid, z, vec2(slope, 0.0), 0.22));
    }
    let crown_at = |p: Vec2| -> f32 {
        crown
            .iter()
            .filter(|(poly, ..)| (0..poly.len()).all(|i| (poly[(i + 1) % poly.len()] - poly[i]).perp_dot(p - poly[i]) >= 0.0))
            .map(|&(_, mid, z, slope, _)| z + slope.dot(p - mid))
            .fold(top, f32::max)
    };
    let mut wear = Rng::new(0xc0_77);
    // The deck and the break are one part, so no ink rules them off from each other: one mass of
    // stone, its changes of plane picked out by the light alone. The parapet's blocks are each
    // their own, so their joints show.
    let mut piece = |g: &mut Geo, i: usize| {
        let (poly, mid, z, slope, bevel) = &crown[i];
        let at: Vec<Vec2> = poly.iter().map(|&p| p + o).collect();
        let shade = if i < chunks.len() { [1.04, 1.07, 1.05, 1.08, 1.06, 1.09, 1.1][i] } else { 1.08 };
        let z0 = if i < chunks.len() { top - 0.1 } else { 69.2 };
        let height = |p: Vec2| z + slope.dot(p - *mid);
        // A side is bevelled where it's on the crown's edge, or where the stone past it is lower.
        let bevel = |a: Vec2, b: Vec2| {
            let (a, b) = (a - o, b - o);
            let past = (a + b) * 0.5 - (b - a).perp().normalize_or_zero() * 0.3;
            let edge = !(0..square.len()).all(|j| (square[(j + 1) % square.len()] - square[j]).perp_dot(past - square[j]) >= 0.0);
            if edge || height((a + b) * 0.5) - crown_at(past) > 0.3 { *bevel } else { 0.0 }
        };
        chunk(g, stone, shade * jitter(&mut wear, 0.03), &at, z0, |p| height(p - o), bevel);
    };
    for i in chunks.len()..crown.len() {
        piece(&mut g, i);
    }
    g.one_part(|g| {
        for i in 0..chunks.len() {
            piece(g, i);
        }
    });
    // The joints run on over the lip and down the left (+x) face, as painted.
    {
        let (y, wander) = (-6.2, -0.25);
        let x = o.x + h + 0.01;
        let z1 = crown_at(vec2(h - 0.05, y)) - 0.7;
        let pts = [vec3(x, o.y + y, z1), vec3(x, o.y + y + wander, z1 - 1.4), vec3(x, o.y + y - wander * 0.5, z1 - 2.6), vec3(x, o.y + y + wander, z1 - 3.4)];
        crack(&mut g, &pts, Vec3::X, 0.16);
    }
    // Moss in the break's troughs, as painted.
    for (x, y) in [(-0.5, 6.5), (-3.5, 2.5), (-7.0, 4.0), (-4.0, 8.5), (2.0, 8.6)] {
        tuft(&mut g, &mut wear, vec2(x, y).extend(crown_at(vec2(x, y))) + o3, 0.9);
    }

    // The outcrop: one bedrock mass round the foot. A low bed with an uneven edge, sunk into
    // the grass, and on it a few big faceted lumps (the stone heaps' crags, cut flat and pale
    // on top), sunk into each other and stepping down outwards in tiers: highest at the screen's
    // left (+x -y) and right (-x +y), where the inner lump shoulders against the base course;
    // low at the front, clear of the path to the door on the +x face; medium at the back.
    if BASE_V2 {
        // As painted: a dozen broad angular rocks, low (none above two thirds of the base course), their
        // pale tops slanting down and away from the tower, the inner ones leaning on it; a few
        // stones strewn round them; all of it on bare earth that fades into the grass.
        yard(&mut g, Mat::Clay, vec2(2.0, 1.0), &[(Vec2::ZERO, 17.5), (vec2(15.0, 4.0), 9.0)], 0.04, 4.0, (BARE, YARD_EDGE));
        // (bearing in degrees, distance, half out, half along, top, fall outwards a unit)
        let rocks: [(f32, f32, f32, f32, f32, f32); 19] = [
            // the left mass, against the +x face beside the door and round the corner
            (-38.0, 15.4, 4.4, 5.2, 13.0, 0.6),
            (-62.0, 15.8, 5.6, 7.0, 18.0, 0.55),
            (-95.0, 14.8, 4.6, 5.6, 10.0, 0.5),
            (-46.0, 22.5, 4.0, 4.6, 5.5, 0.45),
            // the right mass
            (122.0, 15.8, 5.6, 7.0, 15.5, 0.55),
            (152.0, 15.0, 5.0, 6.2, 18.0, 0.55),
            (92.0, 15.4, 4.6, 5.2, 8.5, 0.5),
            (136.0, 23.0, 4.2, 4.8, 6.0, 0.45),
            // the back
            (-135.0, 16.0, 5.6, 6.4, 14.0, 0.55),
            (-168.0, 15.4, 4.6, 5.6, 9.0, 0.5),
            (-116.0, 22.0, 3.8, 4.2, 4.5, 0.45),
            // the front, by the path: low and flat
            (56.0, 17.8, 4.0, 3.6, 4.0, 0.2),
            (80.0, 20.0, 3.0, 3.0, 2.6, 0.2),
            (30.0, 23.0, 2.2, 2.4, 1.8, 0.2),
            // small wedges stepping down at the tall ones' toes, half sunk
            (-28.0, 21.0, 2.4, 2.8, 3.4, 0.3),
            (-74.0, 22.8, 2.6, 3.0, 3.8, 0.3),
            (110.0, 22.0, 2.6, 3.0, 3.6, 0.3),
            (160.0, 22.6, 2.4, 2.8, 4.2, 0.3),
            (-150.0, 22.4, 2.4, 2.6, 3.2, 0.3),
        ];
        let mut rough = Rng::new(0xc1a6);
        for (i, &(bearing, r, out, along, top, fall)) in rocks.iter().enumerate() {
            let toward = Vec2::from_angle(bearing.to_radians());
            let turn = toward.to_angle() + rough.range(-0.2, 0.2);
            let base = squared(&mut rough, toward * r, vec2(out, along), turn, 1.4);
            // Their tops only a little off level, as painted: broad and pale, worn round the rim.
            let slope = toward * -fall * 0.45 + toward.perp() * rough.range(-0.1, 0.1);
            // The inner ones taper little, so they stay seated against the wall, and are broken
            // into rougher facets.
            let (taper, facets) = if r < 17.0 { (0.08, 0.95) } else { (0.22, 0.6) };
            let rim = (out.min(along) * 0.2).clamp(0.35, 1.0);
            outcrop_rim(&mut g, &mut rough, stone, ([0.96, 0.9, 1.0, 0.93][i % 4], 1.22), &base, (-2.0, top), slope, taper, facets, rim);
        }
        for (bearing, r, size) in [(34.0, 25.0, 1.3), (66.0, 26.0, 1.0), (-48.0, 26.0, 1.2), (162.0, 24.0, 1.1), (-150.0, 23.5, 1.3), (100.0, 23.5, 0.9)] {
            let at = Vec2::from_angle(f32::to_radians(bearing)) * r;
            let (turn, tip) = (rough.range(0.0, 1.5), Vec2::from_angle(rough.range(0.0, TAU)) * 0.2);
            let base = squared(&mut rough, at, Vec2::splat(size), turn, size * 0.4);
            outcrop(&mut g, &mut rough, stone, (0.95, 1.2), &base, (-0.6, size * 1.1), tip, 0.15, 0.1);
        }
    } else {
        let bed: Vec<Vec2> = (0..16)
            .map(|i| {
                let a = i as f32 / 16.0 * TAU;
                let r = 18.5 + 1.6 * (a * 3.0 + 0.7).sin() + 1.0 * (a * 5.0 + 2.1).cos();
                Vec2::from_angle(a) * r
            })
            .collect();
        column(&mut g, stone, 0.9, &bed, Vec2::ZERO, -1.5, 1.2);
        let crags: [(f32, f32, f32, f32, f32); 17] = [
            // (bearing in degrees, distance, half out, half along, top z)
            // the left mass: an inner lump on the corner and one along the -y face, a middle tier,
            // an outer one
            (-45.0, 15.0, 5.5, 6.5, 20.5),
            (-78.0, 13.5, 4.5, 4.5, 15.5),
            (-40.0, 21.5, 4.5, 5.0, 12.5),
            (-25.0, 16.5, 4.0, 3.6, 9.5),
            (-52.0, 24.0, 3.5, 3.5, 5.0),
            // the right mass
            (135.0, 15.0, 5.5, 6.5, 18.0),
            (168.0, 13.5, 4.5, 4.5, 13.5),
            (130.0, 21.5, 4.5, 5.0, 11.5),
            (103.0, 16.5, 4.0, 4.0, 8.5),
            (142.0, 24.0, 3.5, 3.5, 4.5),
            // the back
            (-135.0, 15.0, 5.0, 5.5, 9.0),
            (-163.0, 18.0, 4.5, 4.5, 8.5),
            (-105.0, 18.0, 4.5, 4.5, 9.5),
            (-133.0, 22.5, 3.4, 3.4, 5.0),
            // the front: big low flat-topped blocks
            (52.0, 16.5, 4.5, 4.0, 5.0),
            (82.0, 17.0, 3.8, 3.4, 4.0),
            (36.0, 19.5, 3.2, 3.2, 3.5),
        ];
        let mut rough = Rng::new(0xc1a6);
        for (i, &(bearing, r, out, along, z)) in crags.iter().enumerate() {
            let toward = Vec2::from_angle(bearing.to_radians());
            let from = g.vertices.len();
            // Built on its own axes (x out from the tower, y along it), from below the bed, leaning
            // in towards the tower, and cut flat a little under its full height.
            let foot = -2.5;
            let lump = Lump { at: vec3(i as f32 * 0.013, 0.0, foot), half: vec2(out, along), height: (z - foot) * 1.5, lean: vec2(-out * 0.35, 0.0), hold: 1.0 };
            nature::crag(&mut g, &mut rough, &lump, z - foot, stone, [0.96, 0.9, 1.02, 0.93, 1.0, 0.88][i % 6]);
            let turn = [0.15, -0.2, 0.05, -0.1, 0.25, -0.05][i % 6];
            pose(&mut g, from, Quat::from_rotation_z(toward.to_angle() + turn), (toward * r).extend(0.0));
        }
    }

    // ---- detail
    // The window block, and a slit window in each of its faces, cut into the stone as painted:
    // a black opening inside bevelled reveals, the sill sloping up to the light and the head
    // sloping down into shadow. The reveals lie flat on the face, their slopes only in their
    // normals, so the light falls on them as on a cut. One part, so no ink runs round them.
    // On the two faces with a seam the window sits in the middle of what the seam leaves, as
    // painted; on the other two, in the face's middle.
    let shade = 1.03;
    g.one_part(|g| {
        block(g, shade, TOWER_BAND);
        // Its bevelled foot, from the shaft's uneven top up to the block, part of the block so
        // only the one joint shows under it.
        let ring = chamfered(o, Vec2::splat(TOWER_BAND.0), TOWER_BAND.2, ch);
        let up = |(_, side, t): (Vec3, usize, f32)| ring[side].lerp(ring[(side + 1) % 8], t);
        for i in 0..shaft_top.len() {
            let (a, b) = (shaft_top[i], shaft_top[(i + 1) % shaft_top.len()]);
            for t in [[a.0, b.0, up(b)], [a.0, up(b), up(a)]] {
                let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                let out = ((t[0] + t[1] + t[2]).truncate() / 3.0 - o).extend(0.0);
                face_to(g, stone, 1.03, n * n.dot(out).signum(), &t);
            }
        }
        let mut wear = Rng::new(0x51_11);
        let off = -(SEAM_IN + SEAM_HALF) * 0.5;
        for (n, along, shift) in [(Vec3::X, Vec3::Y, off), (Vec3::Y, -Vec3::X, 0.0), (-Vec3::X, -Vec3::Y, off), (-Vec3::Y, Vec3::X, 0.0)] {
            // Each sill a little different in depth, as worn stone is.
            let (z0, z1, w, t, sill) = (56.6, 59.3, 8.6, 0.8, wear.range(1.15, 1.45));
            let c = o3 + n * half_at(TOWER_BAND, 58.0) + along * shift;
            let q = |u: f32, z: f32, d: f32| c + along * u + Vec3::Z * z + n * d;
            let face = |g: &mut Geo, mat: Mat, shade: f32, nn: Vec3, p: &[Vec3]| {
                let mut p = p.to_vec();
                if (p[1] - p[0]).cross(p[2] - p[0]).dot(n) < 0.0 {
                    p.reverse();
                }
                let uv: Vec<Vec2> = p.iter().map(|&p| vec2((p - c).dot(along), p.z)).collect();
                g.face(mat, shade, nn.normalize(), &p, &uv);
            };
            let (a, b) = (-w * 0.5, w * 0.5);
            // The head's reveal stops short of the crown's joint, or it reads as a lintel.
            let (oa, ob, oz0, oz1) = (a - t, b + t, z0 - sill, z1 + 0.6);
            let d = 0.03;
            // A reveal from its outer edge (o0, o1) in to the opening's (i0, i1): the outer half
            // in the light, the inner half falling into shadow, so it reads as the wall's depth.
            let reveal = |g: &mut Geo, shade: f32, nn: Vec3, [o0, o1, i1, i0]: [Vec3; 4]| {
                let (m0, m1) = (o0.lerp(i0, 0.5), o1.lerp(i1, 0.5));
                face(g, stone, shade, nn, &[o0, o1, m1, m0]);
                face(g, stone, shade * 0.8, nn, &[m0, m1, i1, i0]);
            };
            // The sill: its outer half in pieces of their own light, as worn stone catches it
            // unevenly, its inner half in shadow. (Built into the sill, not laid over it: thin
            // faces laid on a face come out dark in the shade.)
            let sill_n = n * 0.55 + Vec3::Z * 0.83;
            let mid = |u: f32| (u.clamp((oa + a) * 0.5, (ob + b) * 0.5), (z0 + oz0) * 0.5);
            let mut u = oa;
            while u < ob {
                let u1 = if ob - u < 1.6 { ob } else { u + wear.range(0.8, 2.6) };
                let (m0, m1) = (mid(u), mid(u1));
                face(g, stone, shade * 1.08 * wear.range(0.94, 1.14), sill_n, &[q(u, oz0, d), q(u1, oz0, d), q(m1.0, m1.1, d), q(m0.0, m0.1, d)]);
                u = u1;
            }
            face(g, stone, shade * 1.08 * 0.8, sill_n, &[q(a + (oa - a) * 0.5, (z0 + oz0) * 0.5, d), q(b + (ob - b) * 0.5, (z0 + oz0) * 0.5, d), q(b, z0, d), q(a, z0, d)]);
            reveal(g, shade * 0.9, n * 0.55 - Vec3::Z * 0.83, [q(oa, oz1, d), q(ob, oz1, d), q(b, z1, d), q(a, z1, d)]);
            reveal(g, shade, n * 0.55 + along * 0.83, [q(oa, oz0, d), q(oa, oz1, d), q(a, z1, d), q(a, z0, d)]);
            reveal(g, shade, n * 0.55 - along * 0.83, [q(ob, oz0, d), q(ob, oz1, d), q(b, z1, d), q(b, z0, d)]);
            face(g, Mat::Void, 0.5, n, &[q(a, z0, 0.05), q(b, z0, 0.05), q(b, z1, 0.05), q(a, z1, 0.05)]);
            // Inside the opening, the reveals carry on into the wall and into shadow: the
            // sill's top catching some light, the jambs dim, the head's underside darkest.
            let (rs, rj, rh) = (0.3, 0.3, 0.38);
            let e = 0.06;
            face(g, stone, shade * 0.78, n * 0.3 + Vec3::Z, &[q(a, z0, e), q(b, z0, e), q(b - rj, z0 + rs, e), q(a + rj, z0 + rs, e)]);
            face(g, stone, shade * 0.32, n * 0.3 - Vec3::Z, &[q(a + rj, z1 - rh, e), q(b - rj, z1 - rh, e), q(b, z1, e), q(a, z1, e)]);
            face(g, stone, shade * 0.5, n * 0.3 + along, &[q(a, z0, e), q(a + rj, z0 + rs, e), q(a + rj, z1 - rh, e), q(a, z1, e)]);
            face(g, stone, shade * 0.42, n * 0.3 - along, &[q(b - rj, z0 + rs, e), q(b, z0, e), q(b, z1, e), q(b - rj, z1 - rh, e)]);
        }
    });

    // The seams, where the stone has split: one in the +x face a little in from the front
    // (+x +y) corner, and one in the -x face as far in from the rear (-x -y) corner, as the
    // paintings set them off the edge. Each runs from the shaft's middle up through the band
    // into the crown (the rear one only to its broken top), with a faint glow spilling round it.
    let mut seam_rng = Rng::new(0x5ea3);
    let mut halos = Vec::new();
    for s in [1.0, -1.0] {
        // Up into the broken crown, its tip a little under the stone's bevelled edge.
        let z_top = crown_at(vec2(s * (h - 0.05), s * (h - SEAM_IN))) - 1.1;
        let n = Vec3::X * s;
        let on = |half: f32, z: f32| o3 + vec3(s * half, s * (h - SEAM_IN), z);
        let (sh, bd) = (TOWER_SHAFT, TOWER_BAND);
        // Across the window block's overhang, the seam leans out on its wedge (above).
        let (rz, foot, _, head) = lean(s);
        let path = [(on(half_at(sh, 40.0), 40.0), foot), (foot, head), (head, on(bd.1, bd.3)), (on(h, bd.3), on(h, z_top))];
        g.one_part(|g| {
            for (i, &(a, b)) in path.iter().enumerate() {
                // Lifted along the face's normal, even where it leans, so the stretches meet.
                seam(g, &mut seam_rng, a, b, n, Vec3::Y * s, (i == 0, i == path.len() - 1));
            }
        });
        if SEAM_GLOW {
            // Not quite to the top, or the rear one's glow shows over the broken crown.
            let (from, to) = (path[0].0 + Vec3::Z * 1.5, path[3].1 - Vec3::Z * 2.5);
            let count = ((to.z - from.z) / 2.4).round() as usize;
            for i in 0..=count {
                let at = from.lerp(to, (i as f32 + 0.5) / (count as f32 + 1.0));
                let lean = (at.z - rz) / (bd.2 - rz);
                let half = if at.z < rz { half_at(sh, at.z) } else if at.z < bd.2 { half_at(sh, rz) + (bd.0 - half_at(sh, rz)) * lean } else { h };
                halos.push(Halo { at: vec3(o.x + s * (half + 0.4), at.y, at.z), r: 1.7, strength: 0.26 });
            }
        }
    }

    // A low doorway in the base's left face (+x), on a rock step, under a lintel between jambs.
    let door_y = 2.0;
    let face_x = |z: f32| o.x + half_at(TOWER_BASE, z);
    // On bare earth, the door stands a little over the ground, so the path runs into it.
    let (dw, dz0, dz1) = if BASE_V2 { (3.8, 0.5, 11.2) } else { (3.8, 3.4, 12.6) };
    g.one_part(|g| {
        let x = face_x(8.0) + 0.04;
        let y = o.y + door_y;
        g.face(Mat::Void, 1.0, Vec3::X, &[vec3(x, y - dw * 0.5, dz0), vec3(x, y + dw * 0.5, dz0), vec3(x, y + dw * 0.5, dz1), vec3(x, y - dw * 0.5, dz1)], &[Vec2::ZERO; 4]);
    });
    let y = o.y + door_y;
    if BASE_V2 {
        // A thick lintel, a little tipped, over broad jambs set into the wall, as painted.
        slab(&mut g, &mut rng, stone, vec3(face_x(dz1) - 0.6, y - dw * 0.5 - 1.8, dz1 - 0.1), Vec3::X * 1.5, Vec3::Y * (dw + 3.6) + Vec3::Z * 0.45, Vec3::Z * 2.1);
        for side in [-1.0, 1.0] {
            let y0 = if side < 0.0 { y - dw * 0.5 - 1.7 } else { y + dw * 0.5 };
            slab(&mut g, &mut rng, stone, vec3(face_x(dz0) - 0.6, y0, -0.4), Vec3::X * 1.2, Vec3::Y * 1.7, Vec3::Z * (dz1 + 0.3));
        }
    } else {
        slab(&mut g, &mut rng, stone, vec3(face_x(dz1) - 0.5, y - dw * 0.5 - 1.1, dz1), Vec3::X * 1.3, Vec3::Y * (dw + 2.2), Vec3::Z * 1.4);
        for side in [-1.0, 1.0] {
            let y0 = if side < 0.0 { y - dw * 0.5 - 1.0 } else { y + dw * 0.5 };
            slab(&mut g, &mut rng, stone, vec3(face_x(dz0) - 0.5, y0, dz0 - 0.3), Vec3::X * 1.1, Vec3::Y * 1.0, Vec3::Z * (dz1 - dz0 + 0.3));
        }
    }
    // The step: a flat rock in front of the door, up from the bed; on bare earth, a low worn
    // sill.
    let (step_out, step_half) = if BASE_V2 { (0.8, vec2(1.1, 2.2)) } else { (1.6, vec2(2.2, 2.9)) };
    hewn(&mut g, stone, 1.06, (vec2(face_x(0.0) + step_out, y), step_half, -0.5), (vec2(face_x(0.0) + step_out - 0.2, y), step_half - 0.3, dz0), 0.3);

    // Weathering: cracks across the faces.
    let fx = |b: (f32, f32, f32, f32), z: f32| half_at(b, z) + 0.01;
    for (pts, n) in [
        (vec![vec3(fx(TOWER_SHAFT, 50.0), -6.0, 50.0), vec3(fx(TOWER_SHAFT, 45.0), -4.4, 45.0), vec3(fx(TOWER_SHAFT, 40.0), -5.6, 40.0), vec3(fx(TOWER_SHAFT, 34.0), -3.8, 34.0)], Vec3::X),
        (vec![vec3(fx(TOWER_BASE, 23.0), -5.0, 23.0), vec3(fx(TOWER_BASE, 19.0), -6.6, 19.0), vec3(fx(TOWER_BASE, 15.5), -5.6, 15.5)], Vec3::X),
        (vec![vec3(-3.0, fx(TOWER_SHAFT, 48.0), 48.0), vec3(-1.0, fx(TOWER_SHAFT, 42.0), 42.0), vec3(-3.4, fx(TOWER_SHAFT, 35.0), 35.0)], Vec3::Y),
        (vec![vec3(-6.0, fx(TOWER_BASE, 23.0), 23.0), vec3(-4.4, fx(TOWER_BASE, 18.5), 18.5), vec3(-5.4, fx(TOWER_BASE, 14.0), 14.0)], Vec3::Y),
        (vec![vec3(-fx(TOWER_SHAFT, 47.0), 2.0, 47.0), vec3(-fx(TOWER_SHAFT, 41.0), 0.4, 41.0), vec3(-fx(TOWER_SHAFT, 35.0), 1.8, 35.0)], -Vec3::X),
        (vec![vec3(2.6, -fx(TOWER_SHAFT, 49.0), 49.0), vec3(0.8, -fx(TOWER_SHAFT, 43.0), 43.0), vec3(2.2, -fx(TOWER_SHAFT, 36.0), 36.0)], -Vec3::Y),
    ] {
        // The broken-planed shaft takes none: they'd float off its planes.
        if SHAFT_V2 && pts[0].z > TOWER_SHAFT.2 {
            continue;
        }
        let pts: Vec<Vec3> = pts.iter().map(|&p| p + o3).collect();
        crack(&mut g, &pts, n, 0.16);
    }

    // Under the front seam's foot, the split runs on down the flat strip as a dark joint,
    // almost to the plinth, as painted.
    if SHAFT_V2 {
        let y = o.y + h - SEAM_IN;
        let pts: Vec<Vec3> = [(40.0, 0.0), (36.5, 0.12), (32.0, -0.1), (28.4, 0.08)].iter().map(|&(z, dy)| vec3(o.x + fx(TOWER_SHAFT, z), y + dy, z)).collect();
        crack(&mut g, &pts, Vec3::X, 0.2);
    }

    // Grass in the crown's joints and on the remnant, bushes on the crags' shoulders and round
    // the foot, tufts in the seams.
    let mut bush_rng = Rng::new(77);
    for (x, y) in [(4.0, -3.0), (7.0, 1.5), (1.0, -5.0), (8.6, -8.6), (-2.0, 4.0), (-6.0, 6.5), (-5.0, 2.0), (-8.0, 8.0)] {
        tuft(&mut g, &mut bush_rng, vec2(x, y).extend(crown_at(vec2(x, y))) + o3, 1.1);
    }
    if BASE_V2 {
        // On the ground, tucked in between the rocks, as painted.
        for (bearing, r, size) in [(-16.0, 21.5, 4.2), (-75.0, 22.0, 4.0), (-100.0, 22.5, 4.0), (-160.0, 21.5, 4.2), (108.0, 21.5, 4.0), (168.0, 21.0, 4.0), (42.0, 19.5, 3.6), (150.0, 25.5, 3.8)] {
            clump_bush(&mut g, &mut bush_rng, (Vec2::from_angle(f32::to_radians(bearing)) * r).extend(0.4), size, 0.62, OLIVE, 1.1);
        }
        // Grass in a fringe round the rocks' feet, at the threshold either side of the sill,
        // and in the gaps between the rocks.
        for (bearing, r) in [(14.0, 17.0), (-8.0, 18.5), (24.0, 18.0), (-40.0, 19.0), (70.0, 18.5), (100.0, 20.0), (-128.0, 19.5), (175.0, 18.5), (-60.0, 24.5), (60.0, 24.0), (-52.0, 21.0), (-80.0, 21.5), (138.0, 21.0), (110.0, 24.0), (-120.0, 22.0), (-150.0, 20.0), (32.0, 21.5), (84.0, 16.5)] {
            tuft(&mut g, &mut bush_rng, (Vec2::from_angle(f32::to_radians(bearing)) * r).extend(0.05), 1.3);
        }
        for dy in [-2.2, 6.4] {
            tuft(&mut g, &mut bush_rng, vec3(o.x + TOWER_BASE.0 + 1.6, o.y + door_y + dy, 0.05), 1.1);
        }
        // Along the path's edges, so it frays into the grass.
        for (x, dy) in [(14.5, -2.6), (16.2, 2.9), (18.6, -2.8), (21.0, 3.4), (23.4, -3.4), (25.6, 3.8), (27.4, -2.2)] {
            tuft(&mut g, &mut bush_rng, vec3(x, door_y + 0.6 + (x - 13.6) * 0.12 + dy, 0.05), 1.0);
        }
        // On the plinth's shoulder, where the shaft steps in from it.
        let shoulder = TOWER_BASE.1 - 0.3;
        for (x, y) in [(shoulder, -7.5), (shoulder, -2.5), (shoulder, 6.5), (3.5, shoulder), (-4.0, shoulder), (-8.0, shoulder)] {
            tuft(&mut g, &mut bush_rng, vec3(o.x + x, o.y + y, TOWER_BASE.3), 0.9);
        }
    } else {
        for (x, y, z, r) in [(19.0, -11.0, 0.6, 4.6), (12.0, -15.5, 19.0, 4.2), (-15.0, 10.0, 12.6, 4.0), (14.5, 17.0, 0.8, 4.4), (2.0, 21.0, 0.8, 4.0), (-19.0, 16.0, 3.8, 4.0), (-14.0, -19.0, 0.6, 4.2), (-20.0, -8.0, 3.0, 4.0)] {
            clump_bush(&mut g, &mut bush_rng, vec3(x, y, z), r, 0.62, OLIVE, 1.1);
        }
        for (x, y, z) in [(15.5, 3.5, 1.2), (18.0, -4.5, 1.2), (12.0, 7.0, 1.2), (8.0, -17.5, 9.0), (-9.0, 15.5, 8.0), (-15.0, -14.0, 8.8), (22.5, 6.0, 0.0), (-4.0, -21.0, 0.0)] {
            tuft(&mut g, &mut bush_rng, vec3(x, y, z), 1.3);
        }
    }
    // The path: trodden earth from the door's step out over the bed to the front left.
    let bed = if BASE_V2 { 0.1 } else { 1.25 };
    for (i, (x, r, z)) in [(12.0, 1.9, bed), (13.6, 2.3, bed), (15.4, 2.3, bed), (17.0, 2.2, bed), (20.4, 2.5, 0.06), (22.3, 2.7, 0.06), (24.2, 2.9, 0.06), (26.0, 3.1, 0.06)].into_iter().enumerate() {
        ground_patch(&mut g, Mat::Clay, 0.84, vec2(x, door_y + 0.6 + (x - 13.6) * 0.12), r, z + i as f32 * 0.004, i as f32 + 1.0);
    }

    // The piece of the crown that broke off the right corner hovers over the gap: a chunky,
    // faceted rock with an uneven top tipped towards the camera and the screen's right, and an
    // underside of big facets closing to a keel that overhangs its right end. A chip of it, a
    // faceted wedge, floats higher up on the right. Built across the view (x to the screen's
    // right, y away from the camera), then turned into place.
    let across_view = Quat::from_rotation_z(std::f32::consts::FRAC_PI_4 * 3.0);
    let tip_to = |d: Vec2, a: f32| Quat::from_axis_angle(Vec3::Z.cross(d.normalize().extend(0.0)), a);
    let slab_at = vec3(-2.4, 0.2, 81.4);
    let mut piece = Geo::default();
    // Its outline, and how high its top's edge stands there, each side broken once more at an
    // uneven point between.
    let rim = [vec2(7.2, -1.0), vec2(5.6, 3.2), vec2(-1.0, 3.9), vec2(-5.4, 3.3), vec2(-7.1, -1.4), vec2(-3.8, -3.7), vec2(3.2, -3.8)].map(|p| p * 1.12);
    let crest = [0.3, 0.6, 0.8, 0.2, -0.3, -0.6, -0.4];
    let mut broke = Rng::new(0xb7_0e);
    let mut edge: Vec<(Vec2, f32)> = Vec::new();
    for i in 0..rim.len() {
        let k = (i + 1) % rim.len();
        edge.push((rim[i], crest[i]));
        let t = broke.range(0.35, 0.65);
        let out = (rim[k] - rim[i]).perp().normalize() * -broke.range(-0.5, 0.6);
        edge.push((rim[i].lerp(rim[k], t) + out, crest[i] + (crest[k] - crest[i]) * t + broke.range(-0.3, 0.2)));
    }
    let middle = edge.iter().map(|e| e.0).sum::<Vec2>() / edge.len() as f32;
    // The top's flat, its edge bevelled down, the side broken in an uneven ring of facets
    // partway down, and the underside narrowing under the right end to a keel that overhangs it.
    let top_ring: Vec<Vec3> = edge.iter().map(|&(p, z)| (middle + (p - middle) * 0.88).extend(z)).collect();
    let bevel_ring: Vec<Vec3> = edge.iter().map(|&(p, z)| p.extend(z - broke.range(0.5, 0.9))).collect();
    let low_at = |p: Vec2| (p * vec2(0.97, 0.66) + vec2(1.0, 0.45)).extend(-(2.4 + 6.8 * ((p.x + 8.0) / 16.0).clamp(0.0, 1.0).powf(1.4)));
    let low_ring: Vec<Vec3> = edge.iter().map(|&(p, _)| low_at(p)).collect();
    let mid_ring: Vec<Vec3> = bevel_ring
        .iter()
        .zip(&low_ring)
        .map(|(a, b)| {
            let p = a.lerp(*b, broke.range(0.3, 0.55));
            p + ((p.truncate() - middle).normalize_or_zero() * broke.range(0.1, 1.2)).extend(broke.range(-0.9, 0.9))
        })
        .collect();
    // Its top rises to a ridge towards the back, kinked where a fracture crosses it, and its
    // low end finishes in a short blunt face.
    let ridge = [vec3(-5.6, 0.8, 2.2), vec3(-0.4, 2.4, 3.0), vec3(5.0, 1.0, 2.6)];
    lump_rings(&mut piece, stone, 1.02, &[&top_ring, &bevel_ring, &mid_ring, &low_ring], &ridge, &[vec3(5.6, -2.0, -8.6), vec3(6.6, 2.2, -9.2), vec3(9.0, 0.2, -9.8)]);
    // Its underside a shade darker, as painted, so from the ground it stands off the crown.
    for v in &mut piece.vertices {
        if v.normal.z < -0.25 {
            for c in &mut v.color[..3] {
                *c = (*c as f32 * 0.78) as u8;
            }
        }
    }
    tilt(&mut piece, across_view * tip_to(vec2(1.0, 0.6), 0.2));
    shift(&mut piece, slab_at);
    let mut chip = Geo::default();
    // Over the slab's high shoulder, a little behind it, with a narrow gap of air between.
    let chip_at = slab_at + across_view * vec3(5.6, 3.0, 6.8);
    // A shallow splinter, its top sloping down to one end, the other broken off steep.
    let rim = [vec2(3.2, -0.2), vec2(2.2, 1.2), vec2(-2.4, 1.3), vec2(-3.0, 0.1), vec2(-2.2, -1.2), vec2(2.0, -1.3)].map(|p| p * 0.75);
    let top_ring: Vec<Vec3> = rim.iter().zip([1.1, 0.9, 0.1, -0.3, -0.1, 0.7]).map(|(p, z)| p.extend(z)).collect();
    let low_ring: Vec<Vec3> = rim.iter().map(|p| (*p * 0.8 + vec2(0.5, 0.0)).extend(-1.0)).collect();
    lump(&mut chip, stone, 1.06, &top_ring, &low_ring, &[vec3(-1.2, 0.1, 0.6), vec3(1.8, 0.0, 1.3)], &[vec3(0.4, 0.0, -1.7), vec3(2.0, 0.1, -1.9)]);
    tilt(&mut chip, across_view * Quat::from_rotation_z(0.3) * tip_to(vec2(1.0, -1.0), 0.2));
    shift(&mut chip, chip_at);

    RuinModel {
        geo: g,
        floating: vec![
            Floating { geo: piece, pivot: slab_at, bob: (0.7, 7.0), turn: 0.03, phase: 0.0 },
            Floating { geo: chip, pivot: chip_at, bob: (0.5, 5.3), turn: -0.08, phase: 0.4 },
        ],
        accent: Vec3::ZERO,
        halos,
        mist: Vec::new(),
        height: 0.0,
    }
}

/// Turns the vertices of `g` from `from` on by `q` about the origin, then moves them to `at`:
/// for a piece built at the origin and set in place.
fn pose(g: &mut Geo, from: usize, q: Quat, at: Vec3) {
    for v in &mut g.vertices[from..] {
        v.position = q * v.position + at;
        v.normal = (q * v.normal.truncate()).extend(v.normal.w);
    }
}

/// Turns every vertex of `g` about the origin.
fn tilt(g: &mut Geo, q: Quat) {
    pose(g, 0, q, Vec3::ZERO);
}

/// The part of the polygon `poly` where `side` is at least 0 (Sutherland-Hodgman).
fn clip(poly: &[Vec2], side: impl Fn(Vec2) -> f32) -> Vec<Vec2> {
    let mut out = Vec::new();
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (sa, sb) = (side(a), side(b));
        if sa >= 0.0 {
            out.push(a);
        }
        if (sa >= 0.0) != (sb >= 0.0) {
            out.push(a.lerp(b, sa / (sa - sb)));
        }
    }
    out
}

/// Moves every vertex of `g` by `by`.
fn shift(g: &mut Geo, by: Vec3) {
    pose(g, 0, Quat::IDENTITY, by);
}

// ------------------------------------------------------------------ the stone ring

/// Meadow: seven craggy pale uprights in a wide ring on a lawn, taller than the trees, their
/// broad faces turned inwards and yellow lichen on them, two more fallen at the front where a
/// trodden path comes in to a low flat stone in the middle. Two capstones float over the back
/// uprights, each over the pair it once lay on, in soft crimson haze; one has a crimson seam
/// along its side. A hedge of leaf-cube bushes runs round the back. The middle is open.
fn stone_ring() -> RuinModel {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x5_7013);
    let stone = Mat::Megalith;
    // Each cut off at the top by a plane tipped its own way.
    let cuts = [(30.0, 18.0), (200.0, 14.0), (115.0, 22.0), (300.0, 12.0), (245.0, 20.0), (160.0, 16.0), (60.0, 15.0)];
    for (i, u) in RING.iter().enumerate() {
        let start = g.vertices.len();
        // Built on the +x axis (across the ring along x), then turned to its place. The lichen
        // goes on the face the painting's view sees: the outer one at the front, the inner one
        // at the back.
        let lean = vec2(rng.range(-1.2, 0.5), rng.range(-0.8, 0.8));
        let side = if (u.face - 45.0).to_radians().cos() > 0.0 { 1.0 } else { -1.0 };
        // The stones turned to the camera narrow more, as the painting's slabs do, and the two
        // at the front sides most.
        let top = if u.face == u.angle { 1.0 / 1.3 } else if i == 4 || i == 5 { 0.56 } else { 0.7 };
        menhir(&mut g, &mut rng, stone, [1.0, 0.95, 1.03, 0.97][i % 4], (u.half, top), u.height, lean, cuts[i], u.lichen, side);
        pose(&mut g, start, Quat::from_rotation_z(u.face.to_radians()), u.spot().extend(0.0));
    }
    // The fallen stones: a long slab lying tipped along the ring, one end sunk, and the broken
    // stump of an upright.
    for (k, &(angle, r, turn, size)) in FALLEN.iter().enumerate() {
        let start = g.vertices.len();
        if k == 0 {
            // Laid over from standing, onto its side (its broad face up), a little tipped.
            menhir(&mut g, &mut rng, stone, 0.96, (vec2(size.z * 0.5, size.y * 0.5), 1.0 / 1.3), size.x - 3.0, vec2(0.0, 0.3), (180.0, 24.0), &[], 1.0);
            let q = Quat::from_rotation_x(0.06) * Quat::from_rotation_y(FRAC_PI_2 - 0.12);
            pose(&mut g, start, q, vec3(-(size.x - 6.0) * 0.5, 0.0, size.z * 0.5 - 2.6));
            pose(&mut g, start, Quat::from_rotation_z((angle + turn + 90.0).to_radians()), ring_spot(angle, r).extend(0.0));
        } else {
            // Snapped off steeply.
            menhir(&mut g, &mut rng, stone, 0.96, (vec2(size.y, size.x) * 0.5, 1.0 / 1.3), size.z, vec2(-0.4, 0.5), (230.0, 35.0), &[], 1.0);
            pose(&mut g, start, Quat::from_rotation_z((angle + turn).to_radians()), ring_spot(angle, r).extend(0.0));
        }
    }
    // The low flat stone in the middle, a little back, long across the painting's view, grass
    // growing over it; the path to it from the front.
    let across = vec2(-1.0, 1.0).normalize();
    let toward = vec2(1.0, 1.0).normalize();
    let plinth_at = vec2(-2.9, -2.6);
    // An uneven nine-sided slab, its edge 1 to 1.8 high, grass grown over its middle.
    let plinth: Vec<Vec3> = [(14.0, 0.5, 1.2), (10.5, -4.8, 1.6), (3.0, -6.6, 1.1), (-6.5, -6.0, 1.7), (-13.5, -1.2, 1.0), (-12.0, 3.6, 1.4), (-6.0, 6.8, 1.8), (2.5, 6.2, 1.2), (9.5, 5.4, 1.5)]
        .iter()
        .map(|&(a, d, z)| (plinth_at + across * a + toward * d).extend(z))
        .collect();
    let foot: Vec<Vec3> = plinth.iter().map(|p| (plinth_at + (p.truncate() - plinth_at) * 1.04).extend(-1.0)).collect();
    lump_rings(&mut g, stone, 0.72, &[&plinth, &foot], &[(plinth_at - across * 2.0).extend(1.7), (plinth_at + across * 4.0).extend(1.5)], &[plinth_at.extend(-1.0)]);
    for (a, d) in [(-4.0, -3.0), (2.0, -4.0), (-9.0, 0.0), (6.0, 2.0), (-2.0, 3.0), (8.0, -2.0), (0.0, 0.0), (-6.0, -1.0), (1.5, 0.5), (3.5, 1.5), (-4.0, -1.5), (5.0, 3.5), (-1.0, -2.0), (10.0, 1.0)] {
        tuft(&mut g, &mut rng, (plinth_at + across * a + toward * d).extend(1.8), 1.3);
    }
    // The trodden path in from the front gap: broken patches.
    for (k, (d, off, r)) in [(10.5, 0.3, 2.8), (15.0, -0.5, 2.3), (20.5, 0.4, 2.9), (26.5, -0.2, 2.2), (31.0, 0.6, 2.6)].into_iter().enumerate() {
        let at = toward * d + across * off;
        ground_patch(&mut g, Mat::Sack, 0.84, at, r, 0.06 + k as f32 * 0.004, k as f32 * 1.7);
    }
    // A hedge of bushes outside the ring round the back half and in the side gaps; tufts at
    // the stones' feet and in the grass.
    let mut bush_rng = Rng::new(0x5_7014);
    // Separate rounded clumps with grass between, tallest round the back (the painting's top
    // left), lower to the sides.
    for k in 0..12 {
        let angle = 100.0 + k as f32 * 21.0 + bush_rng.range(-3.0, 3.0);
        let r = bush_rng.range(42.0, 44.0);
        let back = (((angle - 225.0f32).to_radians().cos()) * 0.5 + 0.5).clamp(0.0, 1.0);
        let size = bush_rng.range(4.4, 5.2) + back * 0.8;
        clump_bush(&mut g, &mut bush_rng, ring_spot(angle, r).extend(0.0), size, 0.62 + back * 0.3, MEADOW, 1.5);
    }
    for angle in [257.0, 219.0, 184.0] {
        clump_bush(&mut g, &mut bush_rng, ring_spot(angle, 40.0).extend(0.0), 4.8, 0.7, MEADOW, 1.5);
    }
    for (angle, r) in [(60.0, 43.0), (30.0, 43.5), (330.0, 42.0), (100.0, 34.0), (300.0, 33.0)] {
        clump_bush(&mut g, &mut bush_rng, ring_spot(angle, r).extend(0.0), 4.0, 0.62, MEADOW, 1.5);
    }
    for u in &RING {
        for side in [-1.0, 1.0] {
            let at = ring_spot(u.angle + side * 9.0, u.r * 0.92);
            tuft(&mut g, &mut bush_rng, at.extend(0.0), 1.5);
        }
    }
    for (x, y) in [(12.0, -14.0), (-14.0, 10.0), (-18.0, -12.0), (6.0, 18.0), (20.0, 4.0), (-6.0, -20.0), (16.0, -2.0), (-22.0, 2.0)] {
        tuft(&mut g, &mut bush_rng, vec3(x, y, 0.0), 1.4);
    }

    // The capstones, each floating over the pair of uprights it lay on, 5 clear of the taller.
    let mut floating = Vec::new();
    let mut mist = Vec::new();
    // (pair, length, depth, thickness, humps over the saddle, tip up at +x in radians).
    let caps = [((0usize, 1usize), 36.0f32, 14.0f32, 11.0f32, (5.0f32, 2.0f32), 0.0f32), ((2, 3), 30.0, 10.0, 7.5, (2.8, 2.2), 0.07)];
    for (k, (pair, len, depth, thick, humps, tip)) in caps.into_iter().enumerate() {
        let (a, b) = (&RING[pair.0], &RING[pair.1]);
        let mid = (a.spot() + b.spot()) * 0.5;
        // Along the pair, its +x end on the painting's right, so its front (-y) faces the
        // painting's camera; level, but the small one tipped up a little at its near end.
        let along = (b.spot() - a.spot()).normalize();
        let along = if along.dot(vec2(-1.0, 1.0)) < 0.0 { -along } else { along };
        let z = a.height.max(b.height) + 5.0 + thick * 0.5;
        let mut piece = Geo::default();
        let mut prng = Rng::new(0xca9 + k as u64);
        capstone(&mut piece, &mut prng, stone, 1.02, (len, depth, thick), humps);
        tilt(&mut piece, Quat::from_rotation_z(along.to_angle()) * Quat::from_rotation_y(-tip));
        let pivot = mid.extend(z);
        shift(&mut piece, pivot);
        floating.push(Floating { geo: piece, pivot, bob: (0.6, 8.0 + k as f32 * 1.7), turn: if k == 0 { 0.02 } else { -0.025 }, phase: k as f32 * 0.45 });
        // Crimson vapour wrapping it and rising off it in a column that leans over to the
        // painting's right in a curl, as the vapour concept paints it. The vapour is the stone
        // ring's whole accent: the user had the painting's crimson seam removed (2026-12-02).
        let at = pivot + Vec3::Z * thick * 0.55;
        let lean = vec3(-1.0, 1.0, 0.0).normalize();
        mist.push(Mist { at, follow: Some(k), along: along.extend(0.0), lean, sink: (Vec3::ZERO, 0.0), tune: "stone-ring.vapour", scale: [1.0, 0.86][k], pace: [1.0, 1.14][k], shell: vec3(len, depth, thick) * 0.5, rim: false });
    }

    RuinModel { geo: g, floating, accent: Vec3::ZERO, halos: Vec::new(), mist, height: 0.0 }
}

// ------------------------------------------------------------------ the harbour light

/// The harbour light's pillars stand side by side across the painting's view: their pair runs
/// along this angle in model space (the front left to the back right of the picture).
const HARBOUR_TURN: f32 = -PI / 4.0;

/// Where the harbour light's quay wall stands: the water is out along +x beyond it.
pub const QUAY_X: f32 = 11.0;
/// Where its short arm stands along the water at the painting's left: the water is out along
/// -y beyond it.
pub const QUAY_Y: f32 = -20.0;
/// Where the quay's long arm ends at the front, and its short arm at the back.
const QUAY_TOP: f32 = 18.0;
pub const QUAY_BACK: f32 = -2.0;
/// How deep the quay is from its water face, and how high its top stands.
const QUAY_DEEP: f32 = 6.8;
const QUAY_HIGH: f32 = 7.6;
/// How far towards the painting's left of the node the harbour light's pillars stand.
const HARBOUR_LEFT: f32 = 0.85;
/// How far back of the node the harbour light's pillars stand, across the pair.
const HARBOUR_BACK: f32 = 5.0;
/// Where the pillars' copper bands start.
const HARBOUR_BAND: f32 = 24.3;
/// The top of the pillars' base course, level with the quay's.
const HARBOUR_FOOT: f32 = 7.6;
/// The ring's middle above the ground, and its inner and outer radii.
const HARBOUR_RING: (f32, f32, f32) = (38.6, 6.2, 12.4);

/// One stone of a ring standing upright (in the x z plane, facing +y), round `c` from `a0` to
/// `a1` radians (0 along -x, the painting's right, turning up over the top), `r` its inner and
/// `r1` its outer radius, `d` thick each side of y = 0.
#[allow(clippy::too_many_arguments)]
fn ring_stone(g: &mut Geo, mat: Mat, shade: f32, c: Vec3, a0: f32, a1: f32, (r0, r1): (f32, f32), d: f32) {
    let at = |a: f32, r: f32, y: f32| c + vec3(-a.cos() * r, y, a.sin() * r);
    let n = 3;
    g.one_part(|g| {
        for k in 0..n {
            let (s, t) = (a0 + (a1 - a0) * k as f32 / n as f32, a0 + (a1 - a0) * (k + 1) as f32 / n as f32);
            let mid = (s + t) * 0.5;
            let out = vec3(-mid.cos(), 0.0, mid.sin());
            let uv = [vec2(s * r1, d), vec2(t * r1, d), vec2(t * r1, -d), vec2(s * r1, -d)];
            g.face(mat, shade, out, &[at(s, r1, d), at(s, r1, -d), at(t, r1, -d), at(t, r1, d)], &uv);
            g.face(mat, shade, -out, &[at(s, r0, -d), at(s, r0, d), at(t, r0, d), at(t, r0, -d)], &uv);
            let face = |p: Vec3| vec2(p.x, p.z);
            for (y, ny) in [(d, Vec3::Y), (-d, -Vec3::Y)] {
                let mut q = [at(s, r0, y), at(t, r0, y), at(t, r1, y), at(s, r1, y)];
                if y > 0.0 {
                    q.reverse();
                }
                g.face(mat, shade, ny, &q, &q.map(face));
            }
        }
        for (a, sign) in [(a0, -1.0), (a1, 1.0)] {
            let along = vec3(a.sin(), 0.0, a.cos()) * sign;
            let mut q = [at(a, r0, d), at(a, r0, -d), at(a, r1, -d), at(a, r1, d)];
            if sign > 0.0 {
                q.reverse();
            }
            g.face(mat, shade, along, &q, &q.map(|p| vec2(p.y, p.z)));
        }
    });
}

/// A faceted gem round the origin, `r` across: two rings of six facets between two points.
fn gem(g: &mut Geo, mat: Mat, r: f32) {
    let ring = |z: f32, k: f32, off: f32| -> Vec<Vec3> { (0..6).map(|i| vec3((i as f32 / 6.0 * TAU + off).cos() * k, (i as f32 / 6.0 * TAU + off).sin() * k, z) * r).collect() };
    let (top, bottom) = (Vec3::Z * r, -Vec3::Z * r);
    let (hi, lo) = (ring(0.45, 0.9, 0.0), ring(-0.45, 0.9, PI / 6.0));
    // The rune shader lights nothing, so each facet carries its own shade: dark below, bright
    // where the sun would catch it.
    let tri = |g: &mut Geo, p: [Vec3; 3]| {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let shade = 0.5 + 0.3 * n.dot(super::SUN.normalize()).max(0.0) + 0.08 * n.z;
        g.face(mat, shade, n, &p, &[vec2(0., 0.), vec2(1., 0.), vec2(0., 1.)]);
    };
    g.one_part(|g| {
        for i in 0..6 {
            let j = (i + 1) % 6;
            tri(g, [top, hi[i], hi[j]]);
            tri(g, [bottom, lo[j], lo[i]]);
            tri(g, [hi[i], lo[i], hi[j]]);
            tri(g, [hi[j], lo[i], lo[j]]);
        }
    });
}

/// Lakeshore: two tapering sandstone pillars side by side, a copper-red band round the head of
/// each and a keystone wedged between them, holding up a great ring broken open at its top
/// right; a dark orange crystal hovers in the ring in an amber glow. It stands on the bank: a
/// quay wall of big blocks between it and the water, paired jetty posts out in the water, sand
/// with pebbles and a few rocks on the landward side, bushes behind.
///
/// Model space: the water lies out along +x (the painting's front left); the walk turns it so.
fn harbour_light() -> RuinModel {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x4a7b);
    let stone = Mat::Sandstone;

    // The pillars and ring, built facing +y with the pair along x (+x the painting's left),
    // standing a little back of the node, then turned into place.
    let start = g.vertices.len();
    // Each pillar tapers from its foot to its band, front to back as well as across, its inner
    // face upright beside a dark cleft: (centre, half width, half depth) at height z.
    let shaft = |z: f32| {
        let f = z / HARBOUR_BAND;
        (6.25 - 1.85 * f, 5.0 - 1.6 * f, 6.5 - 2.5 * f)
    };
    let back = -HARBOUR_BACK;
    for side in [-1.0f32, 1.0] {
        let ring = |z: f32| {
            let (c, hx, hy) = shaft(z);
            (vec2(side * c, back), vec2(hx, hy), z)
        };
        // A base course a little proud of the shaft, then two great blocks; the right-hand
        // pillar a shade darker, as painted.
        let tone = if side > 0.0 { 1.0 } else { 0.9 };
        let (c0, hx0, hy0) = shaft(HARBOUR_FOOT);
        let foot = |z: f32, grow: f32| (vec2(side * c0, back), vec2(hx0 + grow, hy0 + grow), z);
        hewn_cells(&mut g, stone, tone * 0.95, foot(-3.0, 0.55), foot(HARBOUR_FOOT, 0.45), 0.14, 1.6);
        // Moss creeping up round the foot.
        hewn(&mut g, Mat::Moss, 0.8, foot(-0.5, 0.6), foot(1.4, 0.56), 0.14);
        hewn_cells(&mut g, stone, tone, ring(HARBOUR_FOOT), ring(15.5), 0.18, 1.6);
        hewn_cells(&mut g, stone, tone * 0.96, ring(15.5), ring(HARBOUR_BAND), 0.18, 1.6);
        // The band with a lip, and the head over it: two courses, each wider than the shaft.
        let (c, hx, hy) = shaft(HARBOUR_BAND);
        let band = |grow: f32, z: f32| (vec2(side * c, back), vec2(hx + grow, hy + grow), z);
        hewn(&mut g, Mat::OldCopper, 0.9, band(0.2, HARBOUR_BAND), band(0.2, HARBOUR_BAND + 2.2), 0.12);
        hewn(&mut g, Mat::OldCopper, 0.98, band(0.2, HARBOUR_BAND + 2.2), band(0.35, HARBOUR_BAND + 2.6), 0.12);
        hewn(&mut g, stone, 0.95, band(0.3, HARBOUR_BAND + 2.6), band(0.3, HARBOUR_BAND + 4.5), 0.14);
        hewn(&mut g, stone, 1.03, band(0.7, HARBOUR_BAND + 4.5), band(0.75, HARBOUR_BAND + 7.3), 0.12);
        // A split down the front of the shaft.
        let on = |x: f32, z: f32| {
            let (c, hx, hy) = shaft(z);
            vec3(side * (c - hx + x * 2.0 * hx), back + hy, z)
        };
        crack(&mut g, &[on(0.55, 8.5), on(0.4, 12.0), on(0.5, 15.0)], Vec3::Y, 0.18);
        // The joint between the shaft's two great blocks, a little out of level.
        crack(&mut g, &[on(0.02, 15.3), on(0.5, 15.6), on(0.98, 15.5)], Vec3::Y, 0.12);
    }
    // The cleft between them stays in deep shadow: a dark wall down its middle.
    let (c, hx, _) = shaft(0.0);
    let w = c - hx + 0.1;
    g.one_part(|g| {
        let q = [vec3(w, back, -1.0), vec3(-w, back, -1.0), vec3(-w, back, HARBOUR_BAND + 3.0), vec3(w, back, HARBOUR_BAND + 3.0)];
        g.face(Mat::Soil, 1.6, Vec3::Y, &q, &[Vec2::ZERO; 4]);
    });
    // The keystone: a wedge hanging down between the heads, in front of the ring's bottom stone.
    let ring_c = vec3(-0.4, back, HARBOUR_RING.0);
    let radii = (HARBOUR_RING.1, HARBOUR_RING.2);
    let key_top = HARBOUR_BAND + 7.1;
    let key_y = back + 0.3;
    let key_half = shaft(HARBOUR_BAND).2 + 0.75;
    hewn(&mut g, stone, 1.02, (vec2(0.0, key_y), vec2(0.75, key_half), HARBOUR_BAND - 1.3), (vec2(0.0, key_y), vec2(2.5, key_half), key_top), 0.3);
    // The ring: seven stones, the top right one broken away and the stub beside it ragged.
    let deg = |d: f32| d.to_radians();
    for (k, (a0, a1)) in [(70.0, 112.0), (112.0, 156.0), (156.0, 200.0), (200.0, 245.0), (245.0, 295.0), (295.0, 338.0), (338.0, 378.0)].into_iter().enumerate() {
        let shade = [1.02, 0.97, 1.0, 0.96, 1.03, 0.98, 1.0][k];
        let gap = 0.012;
        // The lower left stone sits a touch thinner inside, as painted.
        let radii = if k == 3 { (radii.0 + 0.5, radii.1) } else { radii };
        ring_stone(&mut g, stone, shade, ring_c, deg(a0) + gap, deg(a1) - gap, radii, 2.4);
    }
    // The broken end: a few chunks on the stub.
    for (a, r, s) in [(22.0, 10.4, 2.6), (15.0, 7.6, 2.2), (25.0, 12.3, 1.7)] {
        let at = ring_c + vec3(-deg(a).cos() * r, rng.range(-0.8, 0.8), deg(a).sin() * r);
        let turn = rng.range(-0.4, 0.4);
        rock(&mut g, &mut rng, stone, at, vec3(s, s * 1.3, s), turn, vec2(0.15, 0.1));
    }
    let turn = Quat::from_rotation_z(HARBOUR_TURN);
    pose(&mut g, start, turn, turn * Vec3::X * HARBOUR_LEFT);

    // The quay: one wall in an L, its long arm along the water at the front left (x = QUAY_X)
    // and its short arm back along the water at the left (y = QUAY_Y). Two courses of butted
    // blocks, the upper set back from the water and its joints staggered, moss at the waterline.
    for arm in 0..2 {
        // Built along +x from 0 to `len`, the water at -y, then turned and moved into place.
        let (len, turn, at) = if arm == 0 {
            (QUAY_TOP - QUAY_Y + 2.5, Quat::from_rotation_z(FRAC_PI_2), vec3(QUAY_X + 2.5, QUAY_Y - 2.5, 0.0))
        } else {
            (QUAY_X + 2.5 - QUAY_DEEP - QUAY_BACK, Quat::IDENTITY, vec3(QUAY_BACK, QUAY_Y - 2.5, 0.0))
        };
        let from = g.vertices.len();
        // The short arm has lost its upper course.
        let courses = [(0.0, QUAY_DEEP, -6.0, QUAY_HIGH * 0.5), (1.0, QUAY_DEEP, QUAY_HIGH * 0.5, QUAY_HIGH)];
        for (course, (y0, y1, z0, z1)) in courses.into_iter().take(2 - arm).enumerate() {
            let mut x = if course == 0 { 0.0 } else { -rng.range(2.0, 3.5) };
            while x < len {
                let l = rng.range(5.0, 8.0).min(len - x.max(0.0)).max(1.0);
                let (a, b) = (x.max(0.0), (x + l).min(len));
                if b - a > 0.8 {
                    // A boxy block with a flat top, only its edges chamfered; the top course
                    // (and the short arm's lone course) a little uneven from block to block.
                    let c = vec2((a + b) * 0.5, (y0 + y1) * 0.5);
                    let half = vec2((b - a) * 0.5 - 0.05, (y1 - y0) * 0.5);
                    let shade = jitter(&mut rng, 0.05) * if course == 0 { 0.92 } else { 1.0 };
                    let z1 = if course == 1 || arm == 1 { z1 + rng.range(-0.3, 0.3) } else { z1 };
                    // A block with another course on it runs square to its top.
                    let covered = course == 0 && arm == 0;
                    let lip = if covered { z1 } else { z1 - 0.4 };
                    hewn_cells(&mut g, stone, shade, (c, half, z0), (c, half, lip), 0.06, 1.8);
                    if !covered {
                        hewn(&mut g, stone, shade * 0.92, (c, half, lip), (c, half - vec2(0.4, 0.4), z1), 0.06);
                    }
                }
                x += l;
            }
        }
        // The waterline.
        g.one_part(|g| {
            let q = [vec3(0.0, -0.06, 0.0), vec3(len, -0.06, 0.0), vec3(len, -0.06, 0.9), vec3(0.0, -0.06, 0.9)];
            g.face(Mat::Moss, 0.75, -Vec3::Y, &q, &q.map(|p| vec2(p.x, p.z)));
        });
        pose(&mut g, from, turn, at);
    }
    // Paired jetty posts out in the water, cut off at uneven heights, mossy at the waterline,
    // each pair held by a copper strap wrapped round both.
    for (c, h) in [(vec2(16.0, -15.0), 7.2), (vec2(22.5, 4.0), 6.4)] {
        let across = vec2(-1.0, 1.0).normalize() * 1.6;
        let (a, b) = (c - across, c + across);
        let r = 1.25;
        for (i, p) in [a, b].into_iter().enumerate() {
            let top = h + i as f32 * 0.9 + rng.range(-0.3, 0.3);
            kit::rod(&mut g, Mat::Driftwood, Mat::Driftwood, 1.0, p.extend(-6.0), p.extend(top), r, 8);
            kit::rod(&mut g, Mat::Moss, Mat::Moss, 0.8, p.extend(-0.2), p.extend(0.8), r + 0.06, 8);
            kit::rod(&mut g, Mat::OldCopper, Mat::OldCopper, 0.95, p.extend(h * 0.5 - 0.5), p.extend(h * 0.5 + 0.5), r + 0.12, 8);
        }
        let along = (b - a).normalize();
        let side = vec2(-along.y, along.x) * (r + 0.06);
        for s in [-1.0, 1.0] {
            let o = (a + side * s - side * 0.08 * s).extend(h * 0.5 - 0.5);
            kit::cuboid(&mut g, Mat::OldCopper, 0.95, o, (b - a).extend(0.0), (side * 0.16 * s).extend(0.0), Vec3::Z, 0.05);
        }
    }
    // The landward side: sand with pebbles, a row of round boulders along its edge, bushes and
    // grass.
    ground_patch(&mut g, Mat::Clay, 0.92, vec2(-4.0, 14.0), 10.0, 0.06, 0.7);
    ground_patch(&mut g, Mat::Clay, 0.92, vec2(4.0, 16.0), 6.5, 0.07, 1.9);
    ground_patch(&mut g, Mat::Clay, 0.92, vec2(-13.0, 6.0), 7.0, 0.08, 2.6);
    for _ in 0..22 {
        let at = vec2(rng.range(-16.0, 7.0), rng.range(4.0, 22.0));
        if at.length() > 24.0 {
            continue;
        }
        let s = rng.range(0.35, 0.6);
        slab(&mut g, &mut rng, Mat::Sandstone, (at - Vec2::splat(s * 0.5)).extend(0.0), Vec3::X * s, Vec3::Y * s, Vec3::Z * s * 0.6);
    }
    let mut rough = Rng::new(0x4a7d);
    for (i, &(x, y, s)) in [(-19.5, 6.0, 2.6), (-16.0, 1.5, 2.2), (-12.0, 4.5, 1.9), (-21.0, -1.0, 2.0), (-14.5, 11.0, 1.6), (-8.0, 8.0, 1.4)].iter().enumerate() {
        let from = g.vertices.len();
        let lump = Lump { at: Vec3::Z * -0.6, half: vec2(s, s * 0.85), height: s * 1.6, lean: Vec2::ZERO, hold: 1.0 };
        nature::crag(&mut g, &mut rough, &lump, s * 1.6, stone, [0.96, 0.9, 1.0, 0.93, 0.98, 0.9][i]);
        pose(&mut g, from, Quat::from_rotation_z(i as f32 * 1.3), vec3(x, y, 0.0));
    }
    let mut bush_rng = Rng::new(0x4a7c);
    for (x, y, r, tall) in [(-20.0, -1.0, 5.6, 0.85), (-15.0, -9.0, 3.6, 0.7), (1.0, -21.0, 3.6, 0.9), (-7.0, -17.0, 3.0, 0.7)] {
        clump_bush(&mut g, &mut bush_rng, vec3(x, y, 0.0), r, tall, SHORE, 1.0);
    }
    // Sea grass on the sand, thickest against the boulders and the pillars' feet.
    for (x, y) in [(-4.0, 3.5), (-9.0, 11.0), (-1.0, 12.5), (-12.5, 14.0), (4.5, 9.0), (-18.0, 10.0), (-10.0, 1.0), (-6.5, 9.0), (2.0, 5.5), (-15.5, 15.0), (7.5, 14.0), (-3.0, 18.5), (-17.0, 4.0)] {
        tuft(&mut g, &mut bush_rng, vec3(x, y, 0.1), 1.5);
    }

    // The crystal, hovering in the ring.
    let crystal_at = turn * (ring_c + Vec3::X * HARBOUR_LEFT);
    let mut crystal = Geo::default();
    gem(&mut crystal, Mat::RuneAmber, 2.5);
    tilt(&mut crystal, Quat::from_rotation_x(0.35));
    shift(&mut crystal, crystal_at);
    RuinModel {
        geo: g,
        floating: vec![Floating { geo: crystal, pivot: crystal_at, bob: (0.5, 4.6), turn: 0.35, phase: 0.0 }],
        accent: Vec3::ZERO,
        // A small glow at the crystal, and amber vapour rising from it up through the ring.
        halos: vec![Halo { at: crystal_at, r: 4.0, strength: 1.5 }],
        // Fume wrapping the crystal, rolling up out through the ring's break in a twisted plume.
        mist: vec![Mist {
            at: crystal_at + Vec3::Z * 2.5,
            follow: Some(0),
            along: turn * Vec3::X,
            lean: vec3(-1.0, 1.0, 0.0).normalize(),
            sink: (Vec3::ZERO, 0.0),
            tune: "harbour-light.vapour",
            scale: 1.0,
            pace: 1.0,
            shell: Vec3::splat(2.5),
            rim: false,
        }],
        height: 0.0,
    }
}

// ------------------------------------------------------------------ the shrine

/// A face from `points` (a flat polygon of three or four corners, either way round) wound so it
/// faces along `n`.
fn face_to(g: &mut Geo, mat: Mat, shade: f32, n: Vec3, points: &[Vec3]) {
    let mut p = points.to_vec();
    if (p[1] - p[0]).cross(p[2] - p[0]).dot(n) < 0.0 {
        p.reverse();
    }
    let e = if n.z.abs() > 0.9 { Vec3::X } else { Vec3::Z.cross(n).normalize() };
    let f = n.cross(e);
    let uv: Vec<Vec2> = p.iter().map(|q| vec2(q.dot(e), q.dot(f))).collect();
    g.face(mat, shade, n, &p, &uv);
}

/// The triangles that fill a simple polygon (either way round), clipped off it ear by ear.
fn ear_clip(poly: &[Vec2]) -> Vec<[usize; 3]> {
    let n = poly.len();
    let sign = (0..n).map(|i| poly[i].perp_dot(poly[(i + 1) % n])).sum::<f32>().signum();
    let inside = |p: Vec2, a: Vec2, b: Vec2, c: Vec2| {
        let d = [(b - a).perp_dot(p - a), (c - b).perp_dot(p - b), (a - c).perp_dot(p - c)].map(|d| d * sign);
        d.iter().all(|&d| d > 1e-5)
    };
    let mut left: Vec<usize> = (0..n).collect();
    let mut out = Vec::new();
    while left.len() > 3 {
        let m = left.len();
        let ear = (0..m).find(|&i| {
            let (a, b, c) = (left[(i + m - 1) % m], left[i], left[(i + 1) % m]);
            (poly[b] - poly[a]).perp_dot(poly[c] - poly[b]) * sign > 1e-6 && !left.iter().any(|&j| ![a, b, c].contains(&j) && inside(poly[j], poly[a], poly[b], poly[c]))
        });
        let Some(i) = ear else { break };
        out.push([left[(i + m - 1) % m], left[i], left[(i + 1) % m]]);
        left.remove(i);
    }
    if left.len() == 3 {
        out.push([left[0], left[1], left[2]]);
    }
    out
}

/// A flat face over `tris`, every triangle cut alike into smaller ones no longer than about
/// [`CELL`] (so neighbours share their corners), so the walk's sky and sun tracing, kept per
/// corner, doesn't smear a shadow across it.
fn fine_tris(g: &mut Geo, mat: Mat, shade: f32, n: Vec3, tris: &[[Vec3; 3]]) {
    let cuts = cuts_for(tris.iter());
    for t in tris {
        cut_tri(g, mat, shade, n, t, cuts);
    }
}

/// How many times to cut each side of `tris` so the longest is no more than about [`CELL`].
fn cuts_for<'a>(tris: impl Iterator<Item = &'a [Vec3; 3]>) -> usize {
    let longest = tris.flat_map(|t| [(t[1] - t[0]).length(), (t[2] - t[1]).length(), (t[0] - t[2]).length()]).fold(0.0, f32::max);
    ((longest / CELL).ceil() as usize).clamp(1, 8)
}

/// Triangle `t` facing `n`, each side cut `cuts` times.
fn cut_tri(g: &mut Geo, mat: Mat, shade: f32, n: Vec3, t: &[Vec3; 3], cuts: usize) {
    let at = |i: usize, j: usize| t[0] + (t[1] - t[0]) * (i as f32 / cuts as f32) + (t[2] - t[0]) * (j as f32 / cuts as f32);
    for i in 0..cuts {
        for j in 0..cuts - i {
            face_to(g, mat, shade, n, &[at(i, j), at(i + 1, j), at(i, j + 1)]);
            if i + j + 1 < cuts {
                face_to(g, mat, shade, n, &[at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
            }
        }
    }
}

/// A root: flat-sided, `sides` round, through `points`, `r.0` thick at the first to `r.1` at
/// the last, `flat` of that up and down: one ring at each point, turned to the mean of the
/// lengths either side and carried along so the bends close without collars, capped at both
/// ends. Lit a little brighter on top. One part.
fn tube(g: &mut Geo, mat: Mat, shade: f32, points: &[Vec3], r: (f32, f32), flat: f32, sides: usize) {
    let n = points.len();
    let rad = |i: usize| r.0 + (r.1 - r.0) * i as f32 / (n - 1).max(1) as f32;
    let along: Vec<Vec3> = (0..n).map(|i| (points[(i + 1).min(n - 1)] - points[i.saturating_sub(1)]).normalize_or_zero()).collect();
    let up = if along[0].z.abs() > 0.95 { Vec3::X } else { Vec3::Z };
    let mut e1 = (up - along[0] * along[0].dot(up)).normalize();
    let rings: Vec<Vec<Vec3>> = (0..n)
        .map(|i| {
            let d = along[i];
            e1 = (e1 - d * d.dot(e1)).normalize();
            let e2 = d.cross(e1);
            (0..sides)
                .map(|k| {
                    let ang = k as f32 / sides as f32 * TAU;
                    points[i] + (e1 * ang.cos() * flat + e2 * ang.sin()) * rad(i)
                })
                .collect()
        })
        .collect();
    g.one_part(|g| {
        for i in 0..n - 1 {
            for k in 0..sides {
                let q = [rings[i][k], rings[i][(k + 1) % sides], rings[i + 1][(k + 1) % sides], rings[i + 1][k]];
                let c = (q[0] + q[1] + q[2] + q[3]) * 0.25;
                let mid = (c - (points[i] + points[i + 1]) * 0.5).normalize_or_zero();
                face_to(g, mat, shade * (0.9 + 0.16 * mid.z), mid, &q);
            }
        }
        for (i, out) in [(0, -along[0]), (n - 1, along[n - 1])] {
            face_to(g, mat, shade * 0.9, out, &rings[i]);
        }
    });
}

/// A flat-sided piece of the shrine's slab: `outline` (x, z points round a simple shape), its
/// face at y = 0 and its back at y = -(`depth.0` + `depth.1` z), so it can thin as it rises.
/// One part.
fn prism(g: &mut Geo, mat: Mat, shade: f32, outline: &[Vec2], depth: (f32, f32)) {
    prism_open(g, mat, shade, outline, depth, &[]);
}

/// [`prism`] with no sides along the edges in `seams` (edge `i` runs from `outline[i]` to the
/// next point): where it meets another piece of the same stone face to face, so neither shows
/// a wall there (nor ink round it) inside the stone.
fn prism_open(g: &mut Geo, mat: Mat, shade: f32, outline: &[Vec2], (d0, dz): (f32, f32), seams: &[usize]) {
    let front = |p: Vec2| vec3(p.x, 0.0, p.y);
    let back = |p: Vec2| vec3(p.x, -(d0 + dz * p.y), p.y);
    let n = outline.len();
    let ccw = (0..n).map(|i| outline[i].perp_dot(outline[(i + 1) % n])).sum::<f32>() > 0.0;
    g.one_part(|g| {
        for i in (0..n).filter(|i| !seams.contains(i)) {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let t = (b - a).normalize_or_zero();
            let out = if ccw { vec2(t.y, -t.x) } else { vec2(-t.y, t.x) };
            let q = [front(a), front(b), back(b), back(a)];
            let mut normal = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or_zero();
            if normal.dot(vec3(out.x, 0.0, out.y)) < 0.0 {
                normal = -normal;
            }
            let q = if (q[1] - q[0]).cross(q[3] - q[0]).dot(normal) < 0.0 { [q[3], q[2], q[1], q[0]] } else { q };
            fine_quad(g, mat, shade, normal, q, |p| vec2(p.x + p.z, p.y), CELL);
        }
        let tris = ear_clip(outline);
        let caps = |f: &dyn Fn(Vec2) -> Vec3| -> Vec<[Vec3; 3]> { tris.iter().map(|t| t.map(|k| f(outline[k]))).collect() };
        fine_tris(g, mat, shade, Vec3::Y, &caps(&front));
        fine_tris(g, mat, shade, vec3(0.0, -1.0, -dz).normalize(), &caps(&back));
    });
}

/// A broken stone outcrop on `base` (x, y points round its foot): from `z0` up to a top
/// plane `top` high over its middle that tips by `slope` a unit, narrowing by `taper` of its
/// size on the way, with a ring half way up and each of its corners pushed up to `rough` off
/// true, so each side breaks into flat facets. The top rises a little to a blunt point, the
/// faces in `tone` and the top in `tone` × `lid`. One part. Called with a `rim`, the top's edge
/// is worn back that far, unevenly, chipped deeper at a corner or two, in a band between the
/// two tones, as the paintings' rocks.
#[allow(clippy::too_many_arguments)]
fn outcrop(g: &mut Geo, rng: &mut Rng, mat: Mat, (tone, lid): (f32, f32), base: &[Vec2], (z0, top): (f32, f32), slope: Vec2, taper: f32, rough: f32) {
    outcrop_rim(g, rng, mat, (tone, lid), base, (z0, top), slope, taper, rough, 0.0);
}

/// [`outcrop`], its top's edge worn back by `rim`.
#[allow(clippy::too_many_arguments)]
fn outcrop_rim(g: &mut Geo, rng: &mut Rng, mat: Mat, (tone, lid): (f32, f32), base: &[Vec2], (z0, top): (f32, f32), slope: Vec2, taper: f32, rough: f32, rim: f32) {
    let n = base.len();
    let c = base.iter().copied().sum::<Vec2>() / n as f32;
    let mid_f = rng.range(0.42, 0.62);
    let ring = |rng: &mut Rng, f: f32| -> Vec<Vec2> {
        base.iter()
            .map(|&p| {
                let shove = if f > 0.0 { vec2(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)) * rough } else { Vec2::ZERO };
                c + (p - c) * (1.0 - taper * f) + shove
            })
            .collect()
    };
    let plane = |p: Vec2| top + slope.dot(p - c);
    let r0: Vec<Vec3> = base.iter().map(|p| p.extend(z0)).collect();
    let r1: Vec<Vec3> = ring(rng, mid_f).into_iter().map(|p| p.extend(z0 + (plane(p) - z0) * mid_f + rng.range(-0.5, 0.5) * rough)).collect();
    let mut r2: Vec<Vec3> = ring(rng, 1.0).into_iter().map(|p| p.extend(plane(p))).collect();
    // The worn rim: the side's top ring dropped by about `rim`, and the top's edge drawn in by
    // as much, so a bevel runs round between them; one or two corners chipped deeper.
    let mut bevel: Vec<([Vec3; 3], Vec3, f32)> = Vec::new();
    let mut lid_ring = r2.clone();
    if rim > 0.0 {
        let chips = [rng.range(0.0, n as f32) as usize, rng.range(0.0, n as f32) as usize];
        let depth: Vec<f32> = (0..n).map(|i| rim * if chips.contains(&i) { rng.range(1.6, 2.2) } else { rng.range(0.6, 1.1) }).collect();
        let inner: Vec<Vec3> = (0..n)
            .map(|i| {
                let p = r2[i].truncate();
                let q = p + (c - p).normalize_or_zero() * depth[i];
                q.extend(plane(q))
            })
            .collect();
        let outer: Vec<Vec3> = (0..n).map(|i| r2[i] - Vec3::Z * depth[i] * 0.9).collect();
        for i in 0..n {
            let k = (i + 1) % n;
            let shade = tone * (1.0 + (lid - 1.0) * 0.55) * jitter(rng, 0.05);
            for t in [[outer[i], outer[k], inner[k]], [outer[i], inner[k], inner[i]]] {
                let mut nrm = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                let m = (t[0] + t[1] + t[2]) / 3.0;
                if nrm.dot((m.truncate() - c).extend(0.0)) < 0.0 {
                    nrm = -nrm;
                }
                bevel.push((t, nrm, shade));
            }
        }
        r2 = outer;
        lid_ring = inner;
    }
    // Every facet, then all cut alike into cells (so the walk's tracing doesn't smear across
    // a big face, and neighbours share their corners).
    let mut faces: Vec<([Vec3; 3], Vec3, f32)> = Vec::new();
    for (a, b) in [(&r0, &r1), (&r1, &r2)] {
        for i in 0..n {
            let k = (i + 1) % n;
            let shade = tone * jitter(rng, 0.09);
            for t in [[a[i], a[k], b[k]], [a[i], b[k], b[i]]] {
                let mut nrm = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                let m = (t[0] + t[1] + t[2]) / 3.0;
                if nrm.dot((m.truncate() - c).extend(0.0)) < 0.0 {
                    nrm = -nrm;
                }
                faces.push((t, nrm, shade));
            }
        }
    }
    faces.extend(bevel);
    let apex = lid_ring.iter().copied().sum::<Vec3>() / n as f32 + Vec3::Z * rough * rng.range(0.3, 1.2);
    for i in 0..n {
        let t = [lid_ring[i], lid_ring[(i + 1) % n], apex];
        let mut nrm = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
        if nrm.z < 0.0 {
            nrm = -nrm;
        }
        faces.push((t, nrm, tone * lid * jitter(rng, 0.04)));
    }
    let cuts = cuts_for(faces.iter().map(|f| &f.0));
    g.one_part(|g| {
        for (t, nrm, shade) in &faces {
            cut_tri(g, mat, *shade, *nrm, t, cuts);
        }
    });
}

/// `n` corners round an ellipse of `half` about `c`, turned by `turn`, each a little off.
fn ragged(rng: &mut Rng, c: Vec2, half: Vec2, turn: f32, n: usize) -> Vec<Vec2> {
    (0..n)
        .map(|i| {
            let a = (i as f32 + 0.5 + rng.range(-0.2, 0.2)) / n as f32 * TAU;
            let p = vec2(a.cos() * half.x, a.sin() * half.y) * rng.range(0.9, 1.06);
            c + Vec2::from_angle(turn).rotate(p)
        })
        .collect()
}

/// The corners of a rectangle of `half` about `c`, turned by `turn`, each corner cut back by
/// about `cut`.
fn squared(rng: &mut Rng, c: Vec2, half: Vec2, turn: f32, cut: f32) -> Vec<Vec2> {
    let mut k = || cut * rng.range(0.5, 1.3);
    let (hx, hy) = (half.x, half.y);
    let (a, b, cc, d) = (k(), k(), k(), k());
    [vec2(-hx + a, -hy), vec2(hx - b, -hy), vec2(hx, -hy + b), vec2(hx, hy - cc), vec2(hx - cc, hy), vec2(-hx + d, hy), vec2(-hx, hy - d), vec2(-hx, -hy + a)]
        .into_iter()
        .map(|p| c + Vec2::from_angle(turn).rotate(p))
        .collect()
}

/// The shrine's slab (slab frame: +x towards the painting's left, +y towards the camera): the
/// y of its face, and its depth behind that, 7 at the door panel's foot thinning to 3 at the
/// apex, as `a + b z`.
const SHRINE_FRONT: f32 = -1.0;
const SHRINE_DEPTH: (f32, f32) = (7.0 + 4.0 / 43.3 * 6.3, -4.0 / 43.3);
/// The top of the opening under the door panel: a settler (4.5 tall) walks through it into the
/// yard with room to spare.
const SHRINE_LINTEL: f32 = 7.5;
/// The sealed door: its middle across and up, and its radius. It sits just over the lintel.
const SHRINE_DOOR: (f32, f32, f32) = (4.0, SHRINE_LINTEL + 0.6 + 6.6, 6.6);
/// The wall ring round the yard: its middle, its radius, and the angles it runs between (from
/// +x, round the back). The slab is the yard's gate: the ring's middle lies straight behind
/// the door, and its two ends come round to meet the great blocks either side of the slab.
const SHRINE_WALL: (Vec2, f32, f32, f32) = (vec2(SHRINE_DOOR.0, -17.0), 20.0, 44.0, -226.0);
/// How many blocks the wall ring's courses are long.
const SHRINE_WALL_N: usize = 35;

/// The stones of the low wall ring round the yard behind the shrine (slab frame): for each
/// block of its bottom course, its middle and the angle it runs along.
fn shrine_wall() -> impl Iterator<Item = (Vec2, f32)> {
    (0..SHRINE_WALL_N).map(|i| shrine_wall_at(i as f32 + 0.5))
}

/// Where on the shrine's wall ring `k` blocks along it is, and the angle it runs along there.
fn shrine_wall_at(k: f32) -> (Vec2, f32) {
    let (c, r, a0, a1) = SHRINE_WALL;
    let a = (a0 + (a1 - a0) * k / SHRINE_WALL_N as f32).to_radians();
    (c + Vec2::from_angle(a) * r, a + FRAC_PI_2)
}

/// The shrine yard's olive grass, and the greener grass its rim fades into.
const YARD: [u8; 3] = [156, 160, 88];
const YARD_EDGE: [u8; 3] = [128, 162, 92];
/// The olive leaves of the shrine's ivy and clumps: lit tops, and the darker sides under them.
const IVY: (Vec3, Vec3) = (vec3(192.0, 175.0, 66.0), vec3(140.0, 128.0, 44.0));

/// Woodland: a warm brown slab in a forest clearing, its pointed top split by a tall lancet
/// opening, the right half of the point broken down in steps. A sealed round stone door is set
/// in it over an opening at its foot, thin violet marks on its rim, and violet mist seeps from
/// the top of the door's seam up through the lancet. Great faceted blocks flank it, roots grip
/// them and ivy climbs its left edge in leaf-cube clumps; behind it a low ruined wall rings a
/// yard.
///
/// Built facing +y with its width along x (+x the painting's left), then turned to face the
/// painting's view, as the harbour light is.
fn shrine() -> RuinModel {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x5_421e);
    let stone = Mat::Brownstone;
    let start = g.vertices.len();

    // The slab, its face at y = 0 and moved forward after: two legs, and over them the door
    // panel and the pointed top split by the lancet, cut in two halves down the lancet's
    // middle and the door. It thins from the foot to the apex, its face flat and its back
    // sloping. One part, so no ink crosses it.
    let (d0, dz) = SHRINE_DEPTH;
    let depth = |z: f32| d0 + dz * z;
    let foot = depth(SHRINE_LINTEL);
    // The lancet's two sides, bottom to top: (z, its edge on the left, on the right); round
    // it a reveal `REVEAL` wide slopes in from both faces.
    const REVEAL: f32 = 1.1;
    let lancet = [(26.8, 3.7, 3.7), (29.5, 5.6, 1.8), (32.0, 6.7, 0.7), (34.1, 7.0, 0.4), (36.5, 6.8, 0.6), (39.5, 6.0, 1.4), (42.0, 4.6, 2.8), (42.9, 3.7, 3.7)];
    let (mid, half) = (vec2(3.7, 34.85), vec2(3.3, 8.05));
    let wide = |p: Vec2| mid + (p - mid) * (half + Vec2::splat(REVEAL)) / half;
    let apex = vec2(4.4, 49.6);
    g.one_part(|g| {
        for (x0, x1) in [(9.6, 11.6), (-3.2, -1.1)] {
            prism(g, stone, 0.95, &[vec2(x0, -2.0), vec2(x1, -2.0), vec2(x1, SHRINE_LINTEL), vec2(x0, SHRINE_LINTEL)], (foot, 0.0));
        }
        let mut left = vec![vec2(3.7, SHRINE_LINTEL), vec2(12.3, SHRINE_LINTEL), vec2(12.3, 26.8), vec2(12.0, 33.0), vec2(11.0, 39.0), vec2(9.6, 42.4), vec2(7.0, 45.8), apex];
        left.extend(lancet.iter().rev().map(|&(z, l, _)| wide(vec2(l, z))));
        // The two halves meet under the lancet (down through the door) and over it (up to
        // the apex): no walls there.
        let seams = [7, left.len() - 1];
        prism_open(g, stone, 1.0, &left, SHRINE_DEPTH, &seams);
        // The right half: up the lancet's right side to the apex, then broken: a narrow spike
        // beside the lancet's top and a deep notch under it.
        let mut right = vec![vec2(3.7, SHRINE_LINTEL)];
        right.extend(lancet.iter().map(|&(z, _, r)| wide(vec2(r, z))));
        right.extend([apex, vec2(3.2, 47.6), vec2(2.4, 45.6), vec2(1.6, 44.1), vec2(0.6, 44.7), vec2(-0.6, 43.0), vec2(-1.3, 41.0), vec2(-0.9, 39.2), vec2(-1.5, 37.0), vec2(-3.2, 36.0), vec2(-3.2, SHRINE_LINTEL)]);
        prism_open(g, stone, 1.0, &right, SHRINE_DEPTH, &[0, lancet.len()]);
        // The reveal: round the lancet, a slope in from each face and the opening's own sides
        // between them.
        let mut ring: Vec<Vec2> = lancet.iter().map(|&(z, l, _)| vec2(l, z)).collect();
        ring.extend(lancet[1..lancet.len() - 1].iter().rev().map(|&(z, _, r)| vec2(r, z)));
        let inset = 0.9;
        let n = ring.len();
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            let (ea, eb) = (wide(a), wide(b));
            let at = |p: Vec2, y: f32| vec3(p.x, y, p.y);
            for q in [
                [at(ea, 0.0), at(eb, 0.0), at(b, -inset), at(a, -inset)],
                [at(a, -inset), at(b, -inset), at(b, inset - depth(b.y)), at(a, inset - depth(a.y))],
                [at(a, inset - depth(a.y)), at(b, inset - depth(b.y)), at(eb, -depth(eb.y)), at(ea, -depth(ea.y))],
            ] {
                let c = (q[0] + q[1] + q[2] + q[3]) * 0.25;
                let mut nrm = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or_zero();
                if nrm.dot(vec3(mid.x, c.y, mid.y) - c) < 0.0 {
                    nrm = -nrm;
                }
                let q = if (q[1] - q[0]).cross(q[3] - q[0]).dot(nrm) < 0.0 { [q[3], q[2], q[1], q[0]] } else { q };
                fine_quad(g, stone, 0.92, nrm, q, |p| vec2(p.x + p.z, p.y), CELL);
            }
        }
        // Broad, faint changes of tone across the face beside the cracks, so it reads as
        // weathered stone rather than one flat sheet (under the door's disc where they meet it).
        let mut tone_rng = Rng::new(0x5_1717);
        for (c, r, shade) in [(vec2(8.2, 20.4), 3.0, 0.92), (vec2(-0.6, 24.2), 2.1, 1.08), (vec2(9.7, 30.4), 1.9, 0.93), (vec2(0.4, 12.0), 2.4, 1.07)] {
            let ring: Vec<Vec3> = (0..9)
                .map(|i| {
                    let a = i as f32 / 9.0 * TAU;
                    let k = r * tone_rng.range(0.8, 1.15);
                    vec3(c.x + a.cos() * k, 0.03, c.y + a.sin() * k * 1.2)
                })
                .collect();
            let mid = vec3(c.x, 0.03, c.y);
            let tris: Vec<[Vec3; 3]> = (0..9)
                .map(|i| {
                    let t = [mid, ring[i], ring[(i + 1) % 9]];
                    if (t[1] - t[0]).cross(t[2] - t[0]).y < 0.0 { [t[0], t[2], t[1]] } else { t }
                })
                .collect();
            fine_tris(g, stone, shade, Vec3::Y, &tris);
        }
        // Cracks across both faces, none through the door.
        let back_at = |x: f32, z: f32| vec3(x, -depth(z), z);
        let back_n = vec3(0.0, -1.0, -dz).normalize();
        for line in [
            &[(12.3, 22.4), (11.0, 21.6), (10.4, 20.0), (9.7, 19.6)][..],
            &[(8.4, 33.0), (9.2, 35.0), (9.6, 37.4), (10.9, 38.4)],
            &[(-3.2, 24.0), (-1.9, 23.0), (-1.1, 21.3), (-1.5, 19.6)],
            &[(11.6, 9.4), (10.4, 10.4), (10.6, 11.8)],
            &[(2.2, 45.0), (2.6, 43.9), (2.3, 42.9)],
            &[(-2.4, 30.4), (-1.0, 29.4), (-0.2, 27.2)],
        ] {
            let front: Vec<Vec3> = line.iter().map(|&(x, z)| vec3(x, 0.0, z)).collect();
            crack(g, &front, Vec3::Y, 0.24);
        }
        for line in [
            &[(-3.2, 18.0), (-2.0, 17.2), (-1.6, 15.4)][..],
            &[(12.3, 28.0), (11.2, 27.2), (10.0, 27.6), (9.4, 26.4)],
            &[(9.6, 41.0), (10.2, 39.6), (11.0, 39.0)],
            &[(0.2, 22.6), (1.0, 23.6), (0.6, 25.0)],
        ] {
            let back: Vec<Vec3> = line.iter().map(|&(x, z)| back_at(x, z)).collect();
            crack(g, &back, back_n, 0.24);
        }
    });

    // The sealed door on both faces: a stone disc in a dark groove, violet ticks round its rim.
    let (door_x, door_z, door_r) = SHRINE_DOOR;
    let back_n = vec3(0.0, -1.0, -dz).normalize();
    for (y, n) in [(0.0, Vec3::Y), (-(d0 + dz * door_z), back_n)] {
        let c = vec3(door_x, y, door_z);
        let up = (Vec3::Z - n * n.z).normalize();
        kit::disc(&mut g, Mat::Void, 1.0, c + n * 0.03, n, door_r + 0.35, 32);
        kit::disc(&mut g, stone, 0.72, c + n * 0.09, n, door_r, 32);
        // The groove's top third faintly violet, lit from within.
        g.one_part(|g| {
            let side = n.cross(up);
            for k in 0..12 {
                let (a, b) = (PI / 6.0 + k as f32 * PI / 18.0, PI / 6.0 + (k + 1) as f32 * PI / 18.0);
                let at = |ang: f32, r: f32| c + n * 0.06 + (-side * ang.cos() + up * ang.sin()) * r;
                face_to(g, Mat::RuneViolet, 0.5, n, &[at(a, door_r - 0.05), at(b, door_r - 0.05), at(b, door_r + 0.3), at(a, door_r + 0.3)]);
            }
        });
        g.one_part(|g| {
            for k in 0..4 {
                let a = k as f32 * FRAC_PI_2;
                let (r, t) = (Vec3::X * a.cos() + up * a.sin(), -Vec3::X * a.sin() + up * a.cos());
                let q = [r * (door_r - 0.7) - t * 0.17, r * (door_r + 0.3) - t * 0.17, r * (door_r + 0.3) + t * 0.17, r * (door_r - 0.7) + t * 0.17].map(|p| p + c + n * 0.14);
                face_to(g, Mat::RuneViolet, 1.0, n, &q);
            }
        });
    }
    pose(&mut g, start, Quat::IDENTITY, Vec3::Y * SHRINE_FRONT);

    // The broken chunks against the slab's right side under the notch, from the top down,
    // no two steps alike and their tops tipped this way and that: (inner and outer x, depth,
    // foot, the top at the inner and outer x, its tip front to back). Their faces stand a
    // little proud of the slab's.
    let f = SHRINE_FRONT;
    for &(x0, x1, deep, z0, (t0, t1), tip_y) in &[
        (-0.9, -3.8, 5.0, 30.0, (37.6, 36.4), 0.05),
        (-1.6, -5.8, 6.4, 21.5, (32.0, 30.6), -0.06),
        (-2.4, -8.2, 7.2, 12.5, (24.4, 25.8), 0.04),
        (-2.4, -8.8, 7.6, -2.0, (14.6, 13.0), -0.03),
    ] {
        let c = vec2((x0 + x1) * 0.5, f + 0.7 - deep * 0.5);
        let base = squared(&mut rng, c, vec2((x0 - x1) * 0.5, deep * 0.5), 0.0, 0.5);
        outcrop(&mut g, &mut rng, stone, (0.97, 1.0), &base, (z0, (t0 + t1) * 0.5), vec2((t0 - t1) / (x0 - x1), tip_y), 0.03, 0.12);
    }
    // The faceted outcrops flanking it: (middle, half size, turn, corners, top over the
    // middle, its tip, how it narrows).
    let blocks: [(Vec2, Vec2, f32, usize, f32, Vec2, f32); 6] = [
        // The painting's right: the tall block in front of the column, its top falling to
        // the right, and a low one before it.
        (vec2(-10.2, 1.0), vec2(5.4, 4.2), 0.05, 7, 15.5, vec2(0.29, -0.06), 0.22),
        (vec2(-6.2, 9.0), vec2(3.0, 2.6), -0.2, 6, 6.0, vec2(0.15, 0.25), 0.25),
        // The painting's left: the great block under the ivy, a step on its inner shoulder,
        // and a lower one outside it.
        (vec2(18.3, 0.5), vec2(5.2, 4.6), -0.05, 7, 17.5, vec2(-0.26, 0.08), 0.2),
        (vec2(14.8, -0.6), vec2(2.4, 3.2), 0.1, 6, 29.0, vec2(-0.4, 0.12), 0.18),
        (vec2(25.0, 4.6), vec2(3.4, 3.0), 0.3, 6, 5.4, vec2(-0.3, 0.12), 0.22),
        // A low one at the right column's foot, behind the tall block.
        (vec2(-17.8, -2.0), vec2(2.8, 3.0), 0.4, 6, 5.5, vec2(0.3, 0.0), 0.25),
    ];
    for (i, &(c, half, turn, n, top, tip, taper)) in blocks.iter().enumerate() {
        // Broad flat faces round the big ones, their corners cut back unevenly; the small
        // ones rougher.
        let base = if n == 7 { squared(&mut rng, c, half, turn, half.min_element() * 0.4) } else { ragged(&mut rng, c, half, turn, n) };
        let z0 = if i == 3 { 12.0 } else { -2.0 };
        outcrop(&mut g, &mut rng, stone, ([0.98, 0.94, 1.0, 1.02, 0.95, 0.93][i], 1.0), &base, (z0, top), tip, taper, 0.35);
    }
    // The four painted boulders: two at the left front, a small one at front centre and one
    // at the right front, low and wider than tall, each sunk half its depth into the grass.
    for &(c, half, top, tip, n) in &[
        (vec2(17.5, 10.5), vec2(3.0, 2.6), 3.8, vec2(-0.27, 0.1), 6),
        (vec2(12.2, 14.4), vec2(2.7, 2.3), 2.2, vec2(0.2, 0.18), 5),
        (vec2(1.0, 19.5), vec2(2.4, 2.1), 1.9, vec2(-0.15, 0.22), 6),
        (vec2(-8.2, 16.0), vec2(3.1, 2.6), 2.5, vec2(0.25, 0.12), 5),
    ] {
        let turn = rng.range(0.0, TAU);
        let base = ragged(&mut rng, c, half, turn, n);
        outcrop(&mut g, &mut rng, stone, (0.92, 1.0), &base, (-1.5, top), tip, 0.18, 0.2);
    }

    // The low ruined wall ring round the yard behind: three level courses of blocks set
    // square to the ring where it stands, its top broken in steps and a few gaps. A block of
    // an upper course stands where both blocks under it do. Each run of a course is one part,
    // inked round its outline, its joints drawn darker.
    let keep: [usize; SHRINE_WALL_N] = [1, 2, 2, 3, 2, 2, 3, 3, 3, 2, 3, 3, 3, 0, 1, 3, 3, 3, 3, 3, 2, 3, 3, 3, 3, 1, 0, 2, 3, 3, 3, 2, 3, 2, 1];
    let mut wall_rng = Rng::new(0x5_4220);
    let (ring_c, ..) = SHRINE_WALL;
    let half_deep = 1.15;
    for course in 0..3 {
        let shift = if course % 2 == 1 { 0.5 } else { 0.0 };
        let (z0, z1) = if course == 0 { (-1.0, 1.6) } else { (1.7 * course as f32, 1.7 * course as f32 + 1.6) };
        let stands = |i: usize| if shift > 0.0 { i + 1 < SHRINE_WALL_N && keep[i] > course && keep[i + 1] > course } else { keep[i] > course };
        let mut i = 0;
        while i < SHRINE_WALL_N {
            if !stands(i) {
                i += 1;
                continue;
            }
            g.one_part(|g| {
                let first = i;
                while i < SHRINE_WALL_N && stands(i) {
                    let (c, along) = shrine_wall_at(i as f32 + 0.5 + shift);
                    let base = squared(&mut wall_rng, c, vec2(1.34, half_deep), along, 0.05);
                    let tone = 0.82 * jitter(&mut wall_rng, 0.05);
                    outcrop(g, &mut wall_rng, Mat::Sandstone, (tone, 1.1), &base, (z0, z1), Vec2::ZERO, 0.0, 0.0);
                    if i > first {
                        // The joint with the block before: a dark line down its outer and inner
                        // faces and across its top.
                        let (p, along) = shrine_wall_at(i as f32 + shift);
                        let out = (p - ring_c).normalize();
                        let t = Vec2::from_angle(along) * 0.07;
                        for side in [1.0, -1.0] {
                            let q = p + out * (half_deep + 0.03) * side;
                            let pts = [(q - t).extend(z0 + 0.9), (q + t).extend(z0 + 0.9), (q + t).extend(z1 - 0.03), (q - t).extend(z1 - 0.03)];
                            face_to(g, Mat::Sandstone, 0.5, (out * side).extend(0.0), &pts);
                        }
                        let (a, b) = (p - out * half_deep, p + out * half_deep);
                        face_to(g, Mat::Sandstone, 0.55, Vec3::Z, &[(a - t).extend(z1 + 0.03), (b - t).extend(z1 + 0.03), (b + t).extend(z1 + 0.03), (a + t).extend(z1 + 0.03)]);
                    }
                    i += 1;
                }
            });
        }
    }

    // Ivy from the left blocks up to the gable's top: a thin vine, and rounded clumps on it
    // bulging out past the outline, as painted.
    let vine = [vec3(24.0, 5.0, -0.5), vec3(23.2, 4.4, 7.0), vec3(21.6, 3.0, 13.5), vec3(19.4, 1.6, 20.5), vec3(17.4, 0.6, 26.0), vec3(16.2, 0.0, 31.0), vec3(14.2, -0.4, 36.5), vec3(10.6, -0.8, 42.0)];
    for w in vine.windows(2) {
        let (a, b) = (w[0], w[1]);
        hewn(&mut g, Mat::Bark, 0.8, (a.truncate(), Vec2::splat(0.22), a.z), (b.truncate(), Vec2::splat(0.18), b.z + 0.3), 0.3);
    }
    let mut leaf_rng = Rng::new(0x5_421f);
    for &(x, y, z, r) in &[(10.8, -0.6, 41.6, 2.0), (14.8, 0.0, 36.4, 3.2), (16.0, 0.4, 31.6, 3.4), (16.6, 1.0, 26.8, 3.4), (18.6, 1.6, 21.6, 3.2), (22.6, 3.4, 13.0, 2.8), (24.6, 5.2, 4.0, 2.4)] {
        ivy(&mut g, &mut leaf_rng, vec3(x, y, z), r, 0.6);
    }
    // Flatter ones spilling down the great block's face.
    for &(x, y, z, r) in &[(20.0, 5.0, 11.0, 2.6), (16.0, 5.0, 6.0, 2.4)] {
        ivy(&mut g, &mut leaf_rng, vec3(x, y, z), r, 0.45);
    }
    // Roots: a thick, sinuous trunk down the left great block's front and one down the right
    // front block, each rising into a leafy clump. Its foot flares into buttresses that split
    // into broad, flattened roots, flowing low toward the eye and down over the ground, a
    // finer fork off each. None near the door.
    let root = (Mat::Driftwood, 1.1);
    let mut root_rng = Rng::new(0x5_2007);
    for ((top, foot, sway, press), fan) in [
        ((vec3(23.0, 4.0, 12.6), vec3(21.6, 6.0, 0.5), 0.7, 0.0), [72.0, 100.0, 45.0, 128.0]),
        ((vec3(-11.4, 4.3, 15.2), vec3(-9.6, 6.0, 0.5), -0.7, 0.25), [108.0, 80.0, 135.0, 52.0]),
    ] {
        // Bending two or three times as it follows the rock down.
        let trunk: Vec<Vec3> = (0..=10)
            .map(|k| {
                let u = k as f32 / 10.0;
                top.lerp(foot, u) + Vec3::X * sway * (u * PI * 2.6).sin() * (1.0 - 0.6 * u) - Vec3::Y * press * (u * PI).sin()
            })
            .collect();
        tube(&mut g, root.0, root.1, &trunk, (0.5, 1.0), 1.0, 7);
        for (k, deg) in fan.into_iter().enumerate() {
            let dir = Vec2::from_angle((deg as f32).to_radians());
            let side = dir.perp();
            let len = root_rng.range(6.0, 8.4);
            let bend = root_rng.range(-0.7, 0.7);
            let main = k < 3;
            // The first three leave the trunk as buttresses, flaring the foot out.
            let from = if main {
                let b = (foot.truncate() + dir * 1.3).extend(0.4);
                tube(&mut g, root.0, root.1, &[foot + Vec3::Z * 1.4, foot + Vec3::Z * 0.6 + (dir * 0.6).extend(0.0), b], (0.85, 1.0), 0.8, 7);
                b
            } else {
                foot
            };
            let at = |u: f32, z: f32, s: f32| (from.truncate() + dir * len * u + side * s).extend(z);
            let path = [from, at(0.3, 0.35, bend * 0.4), at(0.6, 0.25, bend), at(0.85, 0.05, bend * 0.6), at(1.0, -0.25, bend * 0.2)];
            let r = if main { (1.0, 0.22) } else { (0.7, 0.16) };
            tube(&mut g, root.0, root.1 * 0.97, &path, r, 0.45, 6);
            // A finer fork off its middle, swinging out to one side.
            let s = if bend > 0.0 { -1.0 } else { 1.0 };
            let (a, fdir) = (path[1].lerp(path[2], 0.5), (dir + side * s * 0.6).normalize());
            let fork = [a, (a.truncate() + fdir * len * 0.25).extend(0.2), (a.truncate() + fdir * len * 0.5).extend(-0.2)];
            tube(&mut g, root.0, root.1 * 0.94, &fork, (0.45, 0.12), 0.55, 5);
        }
    }
    // The yard's warm olive grass inside the wall ring and out in front, with a few orange
    // flowers.
    yard(&mut g, Mat::Hay, vec2(2.0, -6.0), &[(SHRINE_WALL.0, SHRINE_WALL.1 + 2.0), (vec2(1.0, 3.0), 19.5)], 0.05, 2.5, (YARD, YARD_EDGE));
    let mut bloom = Rng::new(0x5_4221);
    g.one_part(|g| {
        for _ in 0..16 {
            let at = vec2(bloom.range(-16.0, 18.0), bloom.range(-34.0, 20.0));
            if at.distance(SHRINE_WALL.0) > SHRINE_WALL.1 - 2.0 && at.distance(vec2(2.0, 5.0)) > 19.0 {
                continue;
            }
            let k = 0.28;
            face_to(g, Mat::Ochre, 1.0, Vec3::Z, &[(at + vec2(-k, 0.0)).extend(0.1), (at + vec2(0.0, -k)).extend(0.1), (at + vec2(k, 0.0)).extend(0.1), (at + vec2(0.0, k)).extend(0.1)]);
        }
    });
    // A leafy clump on the right front block, and small ones at the feet.
    ivy(&mut g, &mut leaf_rng, vec3(-11.5, 2.5, 16.0), 3.2, 0.8);
    for (x, y, r) in [(-2.0, 8.0, 1.8), (9.0, 8.0, 2.0), (-20.0, 6.0, 2.2), (27.0, 1.0, 2.0)] {
        cube_bush(&mut g, &mut leaf_rng, vec3(x, y, 0.0), r, IVY);
    }
    for (x, y) in [(5.0, 6.0), (-2.0, 12.0), (0.0, -12.0), (-6.0, -14.0), (6.0, -16.0), (10.0, 12.0), (-10.0, 14.0), (14.0, 18.0)] {
        tuft(&mut g, &mut leaf_rng, vec3(x, y, 0.0), 1.3);
    }
    // Thicker grass round the feet of the rocks (their fronts and flanks) and inside the wall,
    // none on the path through the door.
    let mut grass = Rng::new(0x5_7071);
    let mut spots = Vec::new();
    for (c, half, k) in [
        (vec2(-10.2, 1.0), vec2(5.4, 4.2), 4),
        (vec2(18.3, 0.5), vec2(5.2, 4.6), 4),
        (vec2(25.0, 4.6), vec2(3.4, 3.0), 2),
        (vec2(-6.2, 9.0), vec2(3.0, 2.6), 2),
        (vec2(-17.8, -2.0), vec2(2.8, 3.0), 2),
        (vec2(17.5, 10.5), vec2(3.0, 2.6), 2),
        (vec2(-8.2, 16.0), vec2(3.1, 2.6), 2),
    ] {
        for _ in 0..k {
            let a = grass.range(-0.5, PI + 0.5);
            spots.push(c + vec2(a.cos() * (half.x + 0.5), a.sin() * (half.y + 0.5)));
        }
    }
    for i in (1..SHRINE_WALL_N).step_by(4) {
        let (p, _) = shrine_wall_at(i as f32 + 0.5);
        spots.push(p + (SHRINE_WALL.0 - p).normalize() * grass.range(1.8, 2.6));
    }
    for p in spots.into_iter().filter(|p| !(p.x > -2.0 && p.x < 10.5 && p.y > -2.0 && p.y < 14.0)) {
        let r = grass.range(1.0, 1.5);
        tuft(&mut g, &mut grass, p.extend(0.0), r);
    }
    pose(&mut g, start, Quat::from_rotation_z(HARBOUR_TURN), Vec3::ZERO);

    let turn = Quat::from_rotation_z(HARBOUR_TURN);
    // The glow hugs the top of the door's rim, with a fainter wash down its left side.
    let rim = |deg: f32, out: f32| turn * vec3(door_x + deg.to_radians().cos() * (door_r + 0.2), SHRINE_FRONT + out, door_z + deg.to_radians().sin() * (door_r + 0.2));
    let halos = [(58.0, 0.7, 0.4), (74.0, 0.85, 0.4), (90.0, 0.9, 0.4), (106.0, 0.85, 0.4), (122.0, 0.7, 0.4), (40.0, 0.5, -0.1), (22.0, 0.35, -0.1)]
        .into_iter()
        .map(|(deg, strength, out)| Halo { at: rim(deg, out), r: 2.5, strength })
        .collect();
    // The wisp leaves the seam in front of the stone, then steps back into the lancet's
    // middle, so the stone above hides it until it curls out over the tip.
    let seam_top = turn * vec3(door_x, SHRINE_FRONT + 0.9, door_z + door_r + 0.2);
    let sink = (turn * vec3(0.0, -3.9, 0.0), 5.0);
    RuinModel {
        geo: g,
        floating: Vec::new(),
        accent: Vec3::ZERO,
        halos,
        mist: vec![
            Mist { at: seam_top, follow: None, along: turn * Vec3::X, lean: turn * Vec3::X, sink, tune: "shrine.vapour", scale: 1.0, pace: 1.0, shell: vec3(door_r, 1.5, door_r), rim: true },
        ],
        height: 0.0,
    }
}

/// A rounded clump of ivy leaves round `at` (its middle), about `r` across: leaf cubes in a
/// rough ball (`flat` of its size front to back), olive on top and darker under. One part.
fn ivy(g: &mut Geo, rng: &mut Rng, at: Vec3, r: f32, flat: f32) {
    let (top, side) = IVY;
    let s = (r * 0.45).clamp(1.2, 1.6);
    let n = ((r / s).powi(3) * 2.2).round().clamp(5.0, 22.0) as usize;
    g.one_part(|g| {
        nature::leaf_cube(g, at - vec3(r, r * flat, r) * 0.5, at + vec3(r, r * flat, r) * 0.5, side * 0.8, side * 0.6);
        for i in 0..n {
            // Spread over a ball by the golden angle, flattened a little front to back.
            let k = (i as f32 + 0.5) / n as f32;
            let z = 1.0 - 2.0 * k;
            let ring = (1.0 - z * z).sqrt();
            let a = i as f32 * 2.399 + rng.range(-0.3, 0.3);
            let d = r * rng.range(0.55, 0.85);
            let c = at + vec3(a.cos() * ring * d, a.sin() * ring * d * flat, z * d * 0.85);
            let m = s * rng.range(0.85, 1.1);
            let rgb = top * jitter(rng, 0.08) * (0.86 + 0.14 * (z * 0.5 + 0.5));
            nature::leaf_cube(g, c - Vec3::splat(m * 0.5), c + Vec3::splat(m * 0.5), rgb, side * (0.9 + 0.1 * z));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every vapour's knobs are in `assets/tune.txt` (a missing one panics in `tune::get`), and
    /// the vapour shows: it has dots, all of them seen.
    #[test]
    fn every_vapour_has_its_knobs() {
        for kind in RuinKind::ALL {
            let m = model(kind, 0);
            for mist in &m.mist {
                let puffs: Vec<_> = mist.puffs(3.0, 1, m.accent).collect();
                assert!(!puffs.is_empty(), "{kind:?}");
                assert!(puffs.iter().all(|p| p.r > 0.0 && p.color.a >= 0.0 && p.at.is_finite()), "{kind:?}");
            }
        }
    }

    /// A repeat of a kind is the same stone with only its glowing faces and light recoloured,
    /// and no two accents of a kind (or first accents of two kinds) are alike.
    #[test]
    fn repeats_change_only_their_accent() {
        for kind in RuinKind::ALL {
            let (a, b) = (model(kind, 0), model(kind, 1));
            assert_ne!(a.accent, b.accent);
            let pairs = a.geo.vertices.iter().zip(&b.geo.vertices).chain(a.floating.iter().zip(&b.floating).flat_map(|(p, q)| p.geo.vertices.iter().zip(&q.geo.vertices)));
            let mut glowing = 0;
            for (p, q) in pairs {
                assert_eq!((p.position, p.normal), (q.position, q.normal));
                if p.normal.w as i32 == super::super::Grain::Rune as i32 {
                    glowing += 1;
                    assert_ne!(p.color[..3], q.color[..3], "{kind:?}");
                } else {
                    assert_eq!(p.color, q.color, "{kind:?}");
                }
            }
            // The stone ring's accent is its vapour alone.
            assert!(glowing > 0 || kind == RuinKind::StoneRing, "{kind:?} has glowing faces");
            assert_eq!(model(kind, 2).accent, a.accent, "the accents take turns");
        }
        let firsts: Vec<_> = RuinKind::ALL.iter().map(|&k| accent(k, 0).light).collect();
        for k in RuinKind::ALL {
            let second = accent(k, 1).light;
            assert!(firsts.iter().all(|f| f.distance(second) > 0.25), "{k:?}'s repeat looks like another kind");
        }
    }

    /// A settler (4.5 tall, the walk's 0.9 wide body) walks straight from in front of the
    /// shrine through the opening under its door into the middle of the yard, with headroom
    /// under the lintel to spare.
    #[test]
    fn a_settler_walks_through_the_shrine_into_its_yard() {
        const SETTLER: f32 = 4.5;
        const BODY: f32 = 0.9;
        const { assert!(SHRINE_LINTEL >= SETTLER + 3.0, "headroom under the lintel") };
        let turn = Vec2::from_angle(HARBOUR_TURN);
        let (from, to) = (vec2(SHRINE_DOOR.0, 14.0), SHRINE_WALL.0);
        let colliders = colliders(RuinKind::Shrine);
        for i in 0..=200 {
            let p = turn.rotate(from.lerp(to, i as f32 / 200.0));
            for &(c, r) in &colliders {
                assert!(p.distance(c) >= r + BODY * 0.5, "blocked at step {i} of 200 by the collider at {c:?}");
            }
        }
    }
}
