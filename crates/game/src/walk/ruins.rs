//! The landmark ruins in the walk (`live3d::ruins`): uploaded once per kind and accent, the body and
//! each floating piece their own buffers, the pieces turned and bobbed by their transform
//! alone. Halos and vapour are billboards in the ruin's accent colour, worked out from the
//! clock each frame (nothing to keep or upload).
use super::gpu::MeshBuffer;
use super::ground::{STEP, point};
use super::occlusion;
use crate::live3d::{
    self,
    ruins::{Halo, Mist, MistSource},
};
use macroquad::prelude::*;
use sim::{Map, Ruin, RuinKind, Terrain};

/// Where the harbour light's water starts, out along its +x (for the portraits).
#[cfg(not(target_arch = "wasm32"))]
pub(super) const QUAY_EDGE: f32 = live3d::ruins::QUAY_X + 2.5;
/// Where the water along the quay's short arm starts, out along -y, and how far back it runs.
#[cfg(not(target_arch = "wasm32"))]
pub(super) const QUAY_SIDE: (f32, f32) =
    (live3d::ruins::QUAY_Y - 2.5, live3d::ruins::QUAY_BACK - 4.0);

#[derive(Clone, Copy)]
pub(super) struct Motion {
    pivot: Vec3,
    bob: (f32, f32),
    turn: f32,
    phase: f32,
}

pub(super) struct Meshes {
    pub body: MeshBuffer,
    pub ink: Option<MeshBuffer>,
    pub floating: Vec<(MeshBuffer, Option<MeshBuffer>, Motion)>,
    pub accent: Vec3,
    pub halos: Vec<Halo>,
    pub mist: Vec<Mist>,
    /// The top of the stone, for the lineup's framing.
    #[cfg(not(target_arch = "wasm32"))]
    pub height: f32,
}

/// The ruins' stone is inked round its blocks as the stone heaps are; leaves and glow are not.
pub(super) fn inked(v: &Vertex) -> bool {
    matches!(v.normal.w as i32, 2 | 3 | 13 | 14 | 18 | 20 | 21 | 22)
}

impl Meshes {
    /// The meshes of the `variant`th ruin of `kind` on the map (see `sim::Ruin::variant`), the
    /// ground cleared where it is `dug`.
    pub fn new(
        kind: RuinKind,
        variant: u8,
        ground: &dyn Fn(Vec2) -> f32,
        lake: &dyn Fn(Vec2) -> Option<f32>,
        dug: Option<&dyn Fn(Vec2) -> bool>,
    ) -> Self {
        let mut m = live3d::ruins::model_on_ground(kind, variant, ground, lake);
        if let Some(dug) = dug {
            clear_ground(&mut m.geo, dug);
        }
        // Turned as the buildings are, the body is traced from the one sun, so its shadows fall
        // as the buildings' do; the harbour light turns to face its water, and the floating
        // pieces turn as they hover, so they are traced from the sun all round.
        let suns = if kind == RuinKind::HarbourLight {
            occlusion::suns_round(8)
        } else {
            vec![live3d::SUN]
        };
        // A finer line leaves the chipped lips visible on the ruins.
        let stroke = match kind {
            RuinKind::Watchtower => 0.48,
            RuinKind::StoneRing => 0.62,
            RuinKind::HarbourLight => 0.34,
            RuinKind::Shrine => 0.63,
        };
        let mut geo = m.geo;
        let ink = occlusion::hull(&geo, 1.0, stroke, inked);
        occlusion::bake(&mut geo, &suns);
        if kind == RuinKind::HarbourLight {
            // Light reflected from the water and sand fills the deep shadows
            // under the quay lip, between the posts and beneath the grasses.
            for v in &mut geo.vertices {
                let bounce = 0.53 * (1.0 - v.position.z / 7.0).clamp(0.0, 1.0);
                v.color[3] += ((255 - v.color[3]) as f32 * bounce).round() as u8;
            }
        }
        let upload = |g: &live3d::Geo| (!g.indices.is_empty()).then(|| MeshBuffer::from_geo(g));
        let floating = m
            .floating
            .into_iter()
            .map(|f| {
                let mut geo = f.geo;
                let ink = occlusion::hull(&geo, 1.0, stroke, inked);
                occlusion::bake(&mut geo, &occlusion::suns_round(8));
                let motion = Motion {
                    pivot: f.pivot,
                    bob: f.bob,
                    turn: f.turn,
                    phase: f.phase,
                };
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
            #[cfg(not(target_arch = "wasm32"))]
            height: m.height,
        }
    }
}

/// Takes away what a crew would before it digs: the plants, creepers and roots growing where it
/// is `dug`, and the loose stones lying there. The landmark's own stones stay.
pub(super) fn clear_ground(geo: &mut live3d::Geo, dug: &dyn Fn(Vec2) -> bool) {
    /// No loose stone is wider.
    const LOOSE: f32 = 5.;
    let at = |i: u32| geo.vertices[i as usize].position;
    // Wood, cloth and tile are only twigs and petals here (`live3d::Grain`).
    let grows = |t: &[u32; 3]| {
        let grain = geo.vertices[t[0] as usize].normal.w as i32;
        matches!(grain, 1 | 3 | 5 | 9 | 17 | 23)
    };
    let faces = geo.indices.as_chunks::<3>().0;
    // Which faces make up one stone: those that share corners, whatever part they are drawn in.
    let mut stone: Vec<usize> = (0..faces.len()).collect();
    fn first(stone: &mut [usize], mut i: usize) -> usize {
        while stone[i] != i {
            stone[i] = stone[stone[i]];
            i = stone[i];
        }
        i
    }
    let mut corners = std::collections::HashMap::new();
    for (f, t) in faces.iter().enumerate().filter(|(_, t)| !grows(t)) {
        for &i in t {
            let other = *corners.entry((at(i) * 64.).round().as_ivec3()).or_insert(f);
            let (a, b) = (first(&mut stone, f), first(&mut stone, other));
            stone[a.max(b)] = a.min(b);
        }
    }
    let mut bounds = vec![(Vec3::MAX, Vec3::MIN); faces.len()];
    for (f, t) in faces.iter().enumerate() {
        let (lo, hi) = &mut bounds[first(&mut stone, f)];
        for &i in t {
            (*lo, *hi) = (lo.min(at(i)), hi.max(at(i)));
        }
    }
    let mut kept = Vec::with_capacity(geo.indices.len());
    for (f, t) in faces.iter().enumerate() {
        let gone = if grows(t) {
            t.iter().any(|&i| dug(at(i).truncate()))
        } else {
            let (lo, hi) = bounds[first(&mut stone, f)];
            (hi - lo).max_element() < LOOSE && dug(((lo + hi) * 0.5).truncate())
        };
        if !gone {
            kept.extend(t);
        }
    }
    geo.indices = kept;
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
            .copied()
            .chain(map.neighbors(ruin.node).flat_map(|m| map.neighbors(m)))
            .filter(|&n| map.terrain[n as usize] == Terrain::Water)
            .map(|n| (point(map, n) - c).truncate().normalize_or_zero())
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
    frame
        * Mat4::from_translation(m.pivot + Vec3::Z * rise)
        * Mat4::from_rotation_z(m.turn * t)
        * Mat4::from_translation(-m.pivot)
}

/// What a walker can't pass at a ruin: circles on the ground in world space.
pub(super) fn colliders(map: &Map, ruin: &Ruin) -> impl Iterator<Item = (Vec2, f32)> + use<> {
    let (base, yaw) = place(map, ruin);
    let turn = Vec2::from_angle(yaw);
    live3d::ruins::colliders(ruin.kind)
        .iter()
        .copied()
        .map(move |(c, r)| (base.truncate() + turn.rotate(c), r))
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

#[derive(Clone, Copy)]
pub(super) enum Brush {
    Puff,
    Haze,
    Vapour,
}

/// Depth, position, radius, colour and texture.
pub(super) type Dot = (f32, Vec3, f32, Color, Brush);

/// A soft fringe on the light itself, then a wider pool over the stone.
/// Weight by projected arc length so the short ends don't flare up in profile.
pub(super) fn portal_glow(frame: Mat4, cam: &Camera3D, dots: &mut Vec<Dot>) {
    use live3d::ruins::portal::oval;
    let eye = cam.position;
    let toward = (eye - cam.target).normalize();
    let strength = crate::tune::get("portal.rim-glow");
    let spill = crate::tune::get("portal.crystal-glow");
    let mut add = |p: Vec3, radius, alpha| {
        let c = Color::new(0.13, 1., 0.85, alpha);
        // Each quad writes depth across its transparent border. Sort the
        // parallel planes along the view axis so one never clips the next.
        dots.push(((eye - p).dot(toward), p, radius, c, Brush::Vapour));
    };
    let mut prev = frame.transform_point3(oval::rim(0.));
    for i in 1..=128 {
        let p = frame.transform_point3(oval::rim(i as f32 * std::f32::consts::TAU / 128.));
        let span = (p - prev).cross(toward).length();
        let lower = (1. - (p.z - frame.w_axis.z) / 4.).max(0.);
        add(p + toward * 0.08, 0.56 + lower * 0.3, span * strength);
        prev = p;
    }
    let jewel = frame.transform_point3(Vec3::Z * 1.65);
    add(jewel + toward * 1.1, 2.75, spill);
    add(jewel + toward * 1.2, 1.35, spill * 0.7);
}

/// Turn the long source with its stone, keeping the wind fixed. The crystal
/// spins beneath a plume that stays aimed through the break.
fn turn_source(mist: &mut Mist, angle: f32) {
    if mist.source == MistSource::Capstone {
        mist.along = Quat::from_rotation_z(angle) * mist.along;
    }
}

/// The halos and mist of a ruin at `frame`, at `t` seconds, seen from `eye` (`toward` the eye,
/// `right` across the view). In the walk (`walk`), a halo grows a little stronger from afar
/// so it still reads over the trees.
#[allow(clippy::too_many_arguments)]
pub(super) fn dots(
    m: &Meshes,
    frame: Mat4,
    t: f32,
    eye: Vec3,
    toward: Vec3,
    right: Vec3,
    walk: bool,
    out: &mut Vec<Dot>,
) {
    let accent = m.accent;
    // The harbour halo follows the same bob as the foot of the plume.
    let crystal = m
        .mist
        .iter()
        .find(|mist| mist.source == MistSource::Crystal)
        .and_then(|mist| mist.follow)
        .and_then(|i| m.floating.get(i));
    let source = crystal.map_or(frame, |(_, _, motion)| floating(frame, motion, t));
    for (i, h) in m.halos.iter().enumerate() {
        // Breathing slowly, each a little out of step.
        let a = 0.78 + 0.22 * (t * 0.8 + i as f32 * 1.7).sin();
        let p = source.transform_point3(h.at) + toward * 0.4;
        let d = p.distance(eye);
        // In profile the near arm leaves only a sliver of crystal visible.
        // Bring up its halo as the walker reaches the opposite bank.
        let start = if crystal.is_some() { 4.0 } else { 6.0 };
        let far = if walk {
            ((d / STEP - start) / 4.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (strength, r) = h.tuned();
        let k = strength * (1.0 + 0.5 * far);
        // Soft dots stacked smaller and brighter towards the middle, so the glow is strongest
        // at its heart and fades out with no edge, `r` its outer reach. No faint outer layer:
        // thin amber over a blue sky blends to grey, a pale fringe.
        for (j, (size, alpha, white)) in [(1.0, 0.14, 0.0), (0.82, 0.26, 0.0), (0.65, 0.45, 0.05)]
            .into_iter()
            .enumerate()
        {
            let c = accent.lerp(Vec3::ONE, white);
            let size = r * size * (0.94 + 0.06 * a) * (1.0 + 0.3 * far);
            out.push((
                d - 0.01 * j as f32,
                p + toward * 0.03 * j as f32,
                size,
                Color::new(c.x, c.y, c.z, (alpha * a * k).min(0.9)),
                Brush::Haze,
            ));
        }
    }
    for mut mist in m.mist.iter().copied() {
        let source = match mist.follow.and_then(|k| m.floating.get(k)) {
            Some((_, _, motion)) => {
                turn_source(&mut mist, motion.turn * t);
                floating(
                    frame,
                    &Motion {
                        turn: 0.0,
                        ..*motion
                    },
                    t,
                )
            }
            None => frame,
        };
        for puff in mist.puffs(t, 1, accent) {
            let p = source.transform_point3(puff.at) + right * puff.across + toward * puff.toward;
            out.push(((eye - p).dot(toward), p, puff.r, puff.color, Brush::Vapour));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_capstone_clouds_turn_and_the_wind_stays_fixed() {
        for kind in [RuinKind::StoneRing, RuinKind::HarbourLight] {
            let model = live3d::ruins::model(kind, 0);
            assert_eq!(model.mist.len(), model.floating.len());
            for (i, mut mist) in model.mist.into_iter().enumerate() {
                assert_eq!(mist.follow, Some(i));
                let (along, wind) = (mist.along, mist.lean);
                turn_source(&mut mist, std::f32::consts::FRAC_PI_2);
                let expected = if kind == RuinKind::StoneRing {
                    Vec3::Z.cross(along)
                } else {
                    along
                };
                assert!(mist.along.distance(expected) < 1e-5);
                assert_eq!(mist.lean, wind);
            }
        }
    }

    #[test]
    fn the_shrine_and_its_track_fit_inside_the_reserved_ground() {
        let world = sim::World::new(7);
        let shrine = world
            .ruins
            .all()
            .iter()
            .find(|r| r.kind == RuinKind::Shrine)
            .unwrap();
        let (base, yaw) = place(&world.map, shrine);
        let frame = transform(base, yaw);
        let model = live3d::ruins::model(shrine.kind, shrine.variant);
        let mut occupied = std::collections::BTreeSet::new();
        let mut assert_reserved = |p: Vec3| {
            let at = frame.transform_point3(p).truncate();
            let (node, _) = super::super::ground::surface(&world.map, at).unwrap();
            assert!(
                shrine.footprint.contains(&node),
                "the shrine reaches unreserved ground at {p:?}"
            );
            occupied.insert(node);
        };
        for v in &model.geo.vertices {
            assert_reserved(v.position);
        }
        for &(c, half) in live3d::ruins::shrine_track() {
            for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                assert_reserved((c + d * half * 1.45).extend(0.0));
            }
        }
        assert_eq!(occupied.len(), shrine.footprint.len());
    }

    /// Nothing of a ruin, its portal or the delivery flag stands in the dig beside it, whatever
    /// the slope (docs/concepts/digs/README.md).
    #[test]
    fn digs_are_clear_of_the_landmark_the_portal_and_the_flag() {
        let half = live3d::footprint_half(sim::Size::Small);
        let yaw = super::super::scene::MODEL_YAW;
        let mut checked = std::collections::BTreeSet::new();
        for seed in [2, 4, 7, 12] {
            let mut world = sim::World::new(seed);
            crate::digs::show_stage(&mut world, 3, 3);
            let map = &world.map;
            for ruin in world.ruins.all() {
                let Some(id) = world.dig_site(ruin.node) else {
                    continue;
                };
                let b = &world.buildings[id as usize];
                let c = point(map, b.node).truncate();
                let foot = super::super::ground::footing(map, b.node, half, yaw).z;
                // How far out of the middle of the site a spot lies, as its square goes.
                let out = |p: Vec2| Vec2::from_angle(-yaw).rotate(p - c).abs().max_element();
                let flag = point(map, world.flags[b.flag as usize].node);
                assert!(out(flag.truncate()) > half + 2., "seed {seed}: the flag");
                let gate = super::super::portals::gate(&world, sim::Portal::Ruin(ruin.node));
                // The seal is about eight across.
                let seal = gate.map_or(f32::MAX, |g| out(g.at.truncate()));
                assert!(
                    seal > half + 4.,
                    "seed {seed}: the portal of {:?}",
                    ruin.kind
                );

                let (base, turn) = place(map, ruin);
                let frame = transform(base, turn);
                let on_map = |p: Vec2| frame.transform_point3(p.extend(0.)).truncate();
                let mut geo = live3d::ruins::model_on_ground(
                    ruin.kind,
                    ruin.variant,
                    &|p| super::super::ground::surface(map, on_map(p)).map_or(0., |s| s.1 - base.z),
                    &|p| super::super::ground::water(map, on_map(p)).map(|z| z - base.z),
                )
                .geo;
                clear_ground(&mut geo, &|p| out(on_map(p)) < half + 0.3);
                for &i in &geo.indices {
                    let p = frame.transform_point3(geo.vertices[i as usize].position);
                    // Above the soil, up to the caps of the posts.
                    let stands = (0.95..7.).contains(&(p.z - foot));
                    assert!(
                        !stands || out(p.truncate()) > 5.75,
                        "seed {seed}: {:?} stands in its dig at {p}",
                        ruin.kind
                    );
                }
                checked.insert(ruin.kind as u8);
            }
        }
        assert_eq!(checked.len(), 4, "a dig at each kind of ruin");
    }
}
