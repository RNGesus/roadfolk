//! The landmark ruins in the walk (`live3d::ruins`): uploaded once per kind and accent, the body and
//! each floating piece their own buffers, the pieces turned and bobbed by their transform
//! alone. Halos and mist are billboards in the ruin's accent colour, worked out from the
//! clock each frame (nothing to keep or upload).
use super::gpu::MeshBuffer;
use super::ground::{point, STEP};
use super::occlusion;
use crate::hash01;
use crate::live3d::{self, ruins::{Halo, Mist, Rim}};
use macroquad::prelude::*;
use sim::{Map, Ruin, RuinKind, Terrain};

/// Where the harbour light's water starts, out along its +x (for the portraits).
#[cfg(not(target_arch = "wasm32"))]
pub(super) const QUAY_EDGE: f32 = live3d::ruins::QUAY_X + 2.5;
/// Where the water along the quay's short arm starts, out along -y, and how far back it runs.
#[cfg(not(target_arch = "wasm32"))]
pub(super) const QUAY_SIDE: (f32, f32) = (live3d::ruins::QUAY_Y - 2.5, live3d::ruins::QUAY_BACK - 4.0);

pub(super) struct Motion {
    pivot: Vec3,
    bob: (f32, f32),
    turn: f32,
    phase: f32,
    /// Its corners (model space, near-duplicates dropped), for the outline its haze rings.
    corners: Vec<Vec3>,
}

pub(super) struct Meshes {
    pub body: MeshBuffer,
    pub ink: Option<MeshBuffer>,
    pub floating: Vec<(MeshBuffer, Option<MeshBuffer>, Motion)>,
    pub accent: Vec3,
    pub halos: Vec<Halo>,
    pub mist: Vec<Mist>,
    pub height: f32,
}

/// The ruins' stone is inked round its blocks as the stone heaps are; leaves and glow are not.
fn inked(v: &Vertex) -> bool {
    matches!(v.normal.w as i32, 2 | 3)
}

impl Meshes {
    /// The meshes of the `variant`th ruin of `kind` on the map (see `sim::Ruin::variant`).
    pub fn new(kind: RuinKind, variant: u8) -> Self {
        let m = live3d::ruins::model(kind, variant);
        // Turned as the buildings are, the body is traced from the one sun, so its shadows fall
        // as the buildings' do; the harbour light turns to face its water, and the floating
        // pieces turn as they hover, so they are traced from the sun all round.
        let suns = if kind == RuinKind::HarbourLight { occlusion::suns_round(8) } else { vec![live3d::SUN] };
        let mut geo = m.geo;
        let ink = occlusion::hull(&geo, 1.0, inked);
        occlusion::bake(&mut geo, &suns);
        let upload = |g: &live3d::Geo| (!g.indices.is_empty()).then(|| MeshBuffer::from_geo(g));
        let floating = m
            .floating
            .into_iter()
            .map(|f| {
                let mut geo = f.geo;
                let ink = occlusion::hull(&geo, 1.0, inked);
                occlusion::bake(&mut geo, &occlusion::suns_round(8));
                let mut seen = std::collections::HashSet::new();
                let corners = geo.vertices.iter().map(|v| v.position).filter(|p| seen.insert((*p * 4.).round().as_ivec3())).collect();
                let motion = Motion { pivot: f.pivot, bob: f.bob, turn: f.turn, phase: f.phase, corners };
                (MeshBuffer::from_geo(&geo), upload(&ink), motion)
            })
            .collect();
        Self {
            body: MeshBuffer::from_geo(&geo),
            ink: upload(&ink),
            floating,
            accent: m.accent,
            halos: m.halos,
            mist: m.mist,
            height: m.height,
        }
    }
}

/// Where `ruin`'s model stands (on the lowest ground near its middle: the models reach well
/// below their foot) and how it is turned: as the buildings are, except the harbour light,
/// which turns its quay (its +x side) to the water.
pub(super) fn place(map: &Map, ruin: &Ruin) -> (Vec3, f32) {
    let c = point(map, ruin.node);
    let yaw = if ruin.kind == RuinKind::HarbourLight {
        let wet: Vec2 = ruin
            .footprint
            .iter()
            .chain(map.neighbors(ruin.node).flat_map(|m| map.neighbors(m)).collect::<Vec<_>>().iter())
            .filter(|&&n| map.terrain[n as usize] == Terrain::Water)
            .map(|&n| (point(map, n) - c).truncate().normalize_or_zero())
            .sum();
        wet.to_angle()
    } else {
        super::scene::MODEL_YAW
    };
    // Lowest of the land in the inner ring (water nodes are drawn sunk: leave them out).
    let low = std::iter::once(ruin.node)
        .chain(map.neighbors(ruin.node))
        .filter(|&n| map.terrain[n as usize] != Terrain::Water)
        .map(|n| point(map, n).z)
        .fold(c.z, f32::min);
    (c.truncate().extend(low.max(c.z - 2.6)), yaw)
}

/// How much further `ruin` is turned than the buildings are (the harbour light faces its
/// water): for the map, which bakes it turned so.
pub(crate) fn map_turn(map: &Map, ruin: &Ruin) -> f32 {
    if ruin.kind == RuinKind::HarbourLight {
        place(map, ruin).1 - super::scene::MODEL_YAW
    } else {
        0.0
    }
}

/// The transform of a ruin standing at `base` turned by `yaw`.
pub(super) fn transform(base: Vec3, yaw: f32) -> Mat4 {
    Mat4::from_translation(base) * Mat4::from_rotation_z(yaw)
}

/// A floating piece's transform at `t` seconds, within its ruin's `frame`.
pub(super) fn floating(frame: Mat4, m: &Motion, t: f32) -> Mat4 {
    let rise = m.bob.0 * (std::f32::consts::TAU * (t / m.bob.1 + m.phase)).sin();
    frame * Mat4::from_translation(m.pivot + Vec3::Z * rise) * Mat4::from_rotation_z(m.turn * t) * Mat4::from_translation(-m.pivot)
}

/// A dark cloud round a floating piece: soft puffs evenly round its outline as seen from
/// `eye`, each set in a little and just behind the piece's back, so the stone stands
/// dark-edged against an even rim of them from any side. Steady, breathing a little; each puff
/// a hair further back than the last, or the level dots would cut square notches out of one
/// another in the depth test.
#[allow(clippy::too_many_arguments)]
fn haze(mist: &Mist, rim: Rim, motion: &Motion, frame: Mat4, t: f32, eye: Vec3, toward: Vec3, accent: Vec3, out: &mut Vec<Dot>) {
    let frame = floating(frame, motion, t);
    let corners: Vec<Vec3> = motion.corners.iter().map(|&p| frame.transform_point3(p)).collect();
    let mid = corners.iter().copied().sum::<Vec3>() / corners.len().max(1) as f32;
    // Along the eye's ray through the piece, and across it.
    let ray = (eye - mid).normalize_or(Vec3::Z);
    let side = Vec3::Z.cross(ray).normalize_or(Vec3::X);
    let up = ray.cross(side);
    // Each corner as the eye sees it, cast onto a plane just behind the piece.
    let far = corners.iter().map(|p| (eye - *p).dot(ray)).fold(0.0, f32::max) + 0.5;
    let outline = hull(corners.iter().map(|&p| (p - eye) * (far / (eye - p).dot(ray).max(0.1))).map(|q| vec2(q.dot(side), q.dot(up))).collect());
    let edges: Vec<(Vec2, Vec2)> = (0..outline.len()).map(|i| (outline[i], outline[(i + 1) % outline.len()])).collect();
    let round: f32 = edges.iter().map(|(p, q)| p.distance(*q)).sum();
    let r = mist.size.1;
    let puffs = (round / (r * 0.5)).round() as usize;
    // Near black in the accent's own hue.
    let body = accent.lerp(accent * accent * 0.35, 0.9);
    for j in 0..puffs {
        // Walk the outline to this puff's share of the way round, then in from the edge,
        // square to it (the hull runs anticlockwise).
        let mut left = round * j as f32 / puffs as f32;
        let Some(&(p, q)) = edges.iter().find(|(p, q)| {
            let l = p.distance(*q);
            left <= l || {
                left -= l;
                false
            }
        }) else {
            continue;
        };
        let at = p.lerp(q, left / p.distance(q).max(1e-4)) + (q - p).normalize_or_zero().perp() * (r * 0.1);
        let p = eye - ray * (far + j as f32 * 0.02) + side * at.x + up * at.y;
        let breath = 0.5 + 0.5 * (t * 0.7 + j as f32 * 1.9 + rim.follow as f32 * 2.3).sin();
        let size = mist.size.0 + (mist.size.1 - mist.size.0) * breath;
        // Sorted by depth along the view, as the depth test sees the dots, which face the
        // view: drawn strictly back to front, none cuts into another.
        out.push(((eye - p).dot(toward), p, size, Color::new(body.x, body.y, body.z, mist.alpha * (0.85 + 0.15 * breath)), true));
    }
}

/// The convex hull of `points`, anticlockwise.
fn hull(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let mut out: Vec<Vec2> = Vec::new();
    for pass in [false, true] {
        let start = out.len();
        let order: Box<dyn Iterator<Item = &Vec2>> = if pass { Box::new(points.iter().rev()) } else { Box::new(points.iter()) };
        for &p in order {
            while out.len() >= start + 2 && (out[out.len() - 1] - out[out.len() - 2]).perp_dot(p - out[out.len() - 2]) <= 0.0 {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
    }
    out
}

/// What a walker can't pass at a ruin: circles on the ground in world space.
pub(super) fn colliders(map: &Map, ruin: &Ruin) -> impl Iterator<Item = (Vec2, f32)> {
    let (base, yaw) = place(map, ruin);
    let turn = Vec2::from_angle(yaw);
    live3d::ruins::colliders(ruin.kind).into_iter().map(move |(c, r)| (base.truncate() + turn.rotate(c), r))
}

/// The name of `kind`'s concept paintings (`docs/concepts/ruins/NAME-front.png`).
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn slug(kind: RuinKind) -> &'static str {
    match kind {
        RuinKind::Watchtower => "highland-watchtower",
        RuinKind::HarbourLight => "lakeshore-harbour-light",
        RuinKind::Shrine => "woodland-shrine",
        RuinKind::StoneRing => "meadow-stone-ring",
    }
}

/// How far out from its node anything of `kind` stands (for culling and picking).
pub(super) fn reach(kind: RuinKind) -> f32 {
    STEP * (kind.radius() as f32 + 0.6)
}

/// A dot to draw: distance from the eye (for sorting), where, radius, colour, and whether it
/// is a soft haze dot rather than a crisp puff.
pub(super) type Dot = (f32, Vec3, f32, Color, bool);

/// The halos and mist of a ruin at `frame`, at `t` seconds, seen from `eye` (`toward` the eye,
/// `right` across the view). In the walk (`walk`), a halo grows a little stronger from afar
/// so it still reads over the trees.
#[allow(clippy::too_many_arguments)]
pub(super) fn dots(m: &Meshes, frame: Mat4, t: f32, eye: Vec3, toward: Vec3, right: Vec3, seed: u32, walk: bool, out: &mut Vec<Dot>) {
    let accent = m.accent;
    for (i, h) in m.halos.iter().enumerate() {
        // Breathing slowly, each a little out of step.
        let a = 0.78 + 0.22 * (t * 0.8 + i as f32 * 1.7).sin();
        let p = frame.transform_point3(h.at) + toward * 0.4;
        let d = p.distance(eye);
        let far = if walk { ((d / STEP - 6.0) / 4.0).clamp(0.0, 1.0) } else { 0.0 };
        let k = h.strength * (1.0 + 0.5 * far);
        // Soft dots stacked smaller and brighter towards the middle, so the glow is strongest
        // at its heart and fades out with no edge, `r` its outer reach. No faint outer layer:
        // thin amber over a blue sky blends to grey, a pale fringe.
        for (j, (size, alpha, white)) in [(1.0, 0.14, 0.0), (0.82, 0.26, 0.0), (0.65, 0.45, 0.05)].into_iter().enumerate() {
            let c = accent.lerp(Vec3::ONE, white);
            let size = h.r * size * (0.94 + 0.06 * a) * (1.0 + 0.3 * far);
            out.push((d - 0.01 * j as f32, p + toward * 0.03 * j as f32, size, Color::new(c.x, c.y, c.z, (alpha * a * k).min(0.9)), true));
        }
    }
    for (k, mist) in m.mist.iter().enumerate() {
        if let Some(rim) = mist.rim {
            if let Some((_, _, motion)) = m.floating.get(rim.follow) {
                haze(mist, rim, motion, frame, t, eye, toward, accent, out);
            }
            continue;
        }
        for i in 0..mist.count {
            let offset = hash01(seed.wrapping_mul(31).wrapping_add((k * 97 + i) as u32));
            let age = t / mist.life + i as f32 / mist.count as f32 + offset;
            let cycle = age.floor() as u32;
            let phase = age.fract();
            let h = |salt: u32| hash01(seed ^ cycle.wrapping_mul(0x9E37) ^ ((k * 131 + i * 17) as u32).wrapping_mul(salt));
            let angle = h(7) * std::f32::consts::TAU;
            if mist.wisp > 0.0 {
                // Two strands of soft dots, rising: each dot climbs `rise` over its life, the
                // strands twisting round each other as the whole sways across the view, wider
                // as it rises, now thin, now full.
                use std::f32::consts::{PI, TAU};
                let strand = (i % 2) as f32;
                let u = (t / mist.life + i as f32 / mist.count as f32).fract();
                let up = mist.rise * u;
                // Widest midway, drawing in to a thin curl at the top.
                let reach = (0.6 + 0.4 * u) * (1.0 - 0.45 * u.powi(4));
                let sway = mist.wisp * reach * (u * TAU * 2.2 - t * 1.1).sin();
                let twist = u * TAU * 3.0 - t * 1.6 + strand * PI;
                let spin = 0.55 * reach;
                let back = ((up - mist.sink.1) / 2.0).clamp(0.0, 1.0);
                let p = frame.transform_point3(mist.at + Vec3::Z * up + mist.sink.0 * back)
                    + right * (sway + spin * twist.sin())
                    + toward * (spin * 0.5 * twist.cos());
                let fade = (u * 8.).min(1.) * (1. - u).powf(0.6);
                let width = 1.1 + 0.5 * (u * TAU * 2.3 + strand * 1.3 - t * 0.4).sin();
                let size = (mist.size.0 + (mist.size.1 - mist.size.0) * u) * width * (1.0 - 0.3 * u.powi(4));
                let c = accent * 0.95;
                out.push(((eye - p).dot(toward), p, size, Color::new(c.x, c.y, c.z, mist.alpha * fade), true));
                continue;
            }
            let r = mist.spread * h(13).sqrt();
            // Drifting a little east as the smoke does, rising and spreading.
            let p = frame.transform_point3(mist.at + vec3(angle.cos() * r, angle.sin() * r, 0.) + vec3(0.8, -0.8, mist.rise) * phase);
            let fade = (phase * 4.).min(1.) * (1. - phase).powf(1.4);
            let size = mist.size.0 + (mist.size.1 - mist.size.0) * phase.sqrt();
            let body = accent.lerp(Vec3::splat(0.92), 0.25 + 0.2 * h(5));
            let d = p.distance(eye);
            out.push((d, p, size, Color::new(body.x, body.y, body.z, mist.alpha * fade), false));
            let cap = accent.lerp(Vec3::ONE, 0.6);
            out.push((d - 0.01, p + (Vec3::Z * 0.3 - right * 0.25) * size + toward * 0.03, size * 0.6, Color::new(cap.x, cap.y, cap.z, mist.alpha * fade * 0.55), false));
        }
    }
}
