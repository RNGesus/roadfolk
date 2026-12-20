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
pub mod portal;

use super::Rng;
use super::kit::{self, jitter};
use super::nature;
use super::{Geo, Mat};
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
    /// Its knob group in `assets/tune.txt` (`GROUP.glow` scales `strength`, `GROUP.reach`
    /// scales `r`), or empty for none.
    pub tune: &'static str,
}

/// Reads the knob `<prefix>.<name>` without allocating for the usual short keys.
fn knob(prefix: &str, name: &str) -> f32 {
    let total = prefix.len() + 1 + name.len();
    if total <= 64 {
        let mut buf = [0u8; 64];
        buf[..prefix.len()].copy_from_slice(prefix.as_bytes());
        buf[prefix.len()] = b'.';
        buf[prefix.len() + 1..total].copy_from_slice(name.as_bytes());
        let key = std::str::from_utf8(&buf[..total]).expect("knob key is UTF-8");
        crate::tune::get(key)
    } else {
        crate::tune::get(&format!("{prefix}.{name}"))
    }
}

impl Halo {
    /// Its strength and reach as drawn now, after its knobs.
    pub fn tuned(&self) -> (f32, f32) {
        if self.tune.is_empty() {
            return (self.strength, self.r);
        }
        (
            self.strength * knob(self.tune, "glow"),
            self.r * knob(self.tune, "reach"),
        )
    }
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
    /// The floating piece it bobs with. Only the capstones also turn the source.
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
    /// Model-space half size of the capstone, crystal or door the dots swirl round (along,
    /// across, up), with its middle `shell.z` below `at`. Like `at`, already scaled for the map.
    pub shell: Vec3,
    pub source: MistSource,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MistSource {
    Capstone,
    Crystal,
    /// The cloud follows the upright arc around the shrine opening.
    Rim,
}

/// All three plumes use the same soft brush. Fall off all the way from the middle
/// and meet the transparent edge with zero slope, in both cameras.
pub fn vapour_texture() -> Texture2D {
    const N: u16 = 64;
    let mut image = Image::gen_image_color(N, N, WHITE);
    for y in 0..N {
        for x in 0..N {
            let p = (vec2(x as f32, y as f32) + 0.5) * (2.0 / N as f32) - 1.0;
            let alpha = (1.0 - p.length_squared()).max(0.0).powi(2);
            image.set_pixel(x.into(), y.into(), Color { a: alpha, ..WHITE });
        }
    }
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Linear);
    texture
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
    /// The map draws over a flat sprite. Let the arch hide the wisp as it
    /// crosses the stone between the tip of the lancet and the ridge.
    pub fn arch_visibility(&self, at: Vec3) -> f32 {
        let z = at.z / self.scale;
        let mid = 0.5 * (LANCET_TOP + SHRINE_APEX);
        ((z - mid).abs() - 0.5 * (SHRINE_APEX - LANCET_TOP) + 0.5).clamp(0.0, 1.0)
    }

    /// Thin only the surrounding cloud on the map. Keep every sample of the
    /// rising curls in both views, reducing their opacity instead.
    pub fn puffs(&self, t: f32, every: usize, accent: Vec3) -> impl Iterator<Item = Puff> + '_ {
        let tune = self.tune;
        let rim = self.source == MistSource::Rim;
        let cap = self.source == MistSource::Capstone;
        // Stagger the two capstones' curls as well as their rise times.
        let phase = if cap {
            2.1 * self.follow.unwrap_or(0) as f32
        } else {
            0.0
        };
        let s = self.scale;
        let (alpha, rise, linger, life) = (
            knob(tune, "alpha"),
            knob(tune, "rise") * s,
            knob(tune, "linger"),
            knob(tune, "life").max(0.1) * self.pace,
        );
        let (gather, size, sway, spin) = (
            knob(tune, "gather") * s,
            (knob(tune, "size-low") * s, knob(tune, "size-high") * s),
            knob(tune, "sway") * s,
            knob(tune, "spin") * s,
        );
        let (lean, curl, pale, shade) = (
            self.lean * knob(tune, "lean") * s,
            knob(tune, "curl"),
            (knob(tune, "pale-low"), knob(tune, "pale-high")),
            knob(tune, "shade"),
        );
        let every = every.max(1);
        let n = knob(tune, "count").max(0.0) as usize;
        let strands = (knob(tune, "strands").round() as usize).max(1);
        // Round a rim (the shrine's door), the column rises from all along the rim's arc, not
        // from a point: each dot sets out a little outside its own place on the edge (so the
        // edge stays crisp) and climbs slowly, hugging the rim until it is over its top, then
        // drawing in towards the middle (`draw` of the way) by the time it is `sink` over the
        // top, so the cloud tapers into the opening. In the opening it thins to `eye-alpha`
        // (the sky shows through) until it is `eye` over the rim's top, then tapers
        // and fades above the ridge.
        let rim_arc = if rim {
            (
                knob(tune, "arc").to_radians(),
                knob(tune, "arc-turn").to_radians(),
                knob(tune, "draw"),
            )
        } else {
            (0.0, 0.0, 0.0)
        };
        let eye = if rim {
            (knob(tune, "eye") * s, knob(tune, "eye-alpha"))
        } else {
            (0.0, 1.0)
        };
        // And it drifts from side to side in a slow S as it climbs: `wave` either way, one
        // bend every `wave-length` up, the bends creeping up over time.
        let wave = if rim {
            (
                knob(tune, "wave") * s,
                knob(tune, "wave-length").max(1.0) * s,
            )
        } else {
            (0.0, 1.0)
        };
        // A group leaves the same point on the seam. Its samples fan out
        // around the bend, forming a coloured fold with a paler, curling edge.
        let (clump, billow, curl_by) = if rim {
            (
                (knob(tune, "clump").round() as usize).max(1),
                knob(tune, "billow") * s,
                knob(tune, "puff-curl"),
            )
        } else {
            (1, 0.0, 0.0)
        };
        let crystal = self.source == MistSource::Crystal;
        let flow = if crystal { knob(tune, "flow") } else { 0.0 };
        // Carry the ember or ice colour into the lit edge of the curl.
        let tint = if crystal {
            vec3(accent.x.sqrt(), accent.y.sqrt(), accent.z.sqrt())
        } else {
            accent
        };
        let column = (0..n).map(move |i| {
            let u = (t / life + i as f32 / n as f32).fract();
            let up = rise * u.powf(linger);
            if rim {
                let (arc, arc_turn, draw) = rim_arc;
                let group = (i / clump) as u32;
                let phase = (i % clump) as f32 * TAU / clump as f32;
                let core = i % clump == 0;
                let a = FRAC_PI_2 - arc_turn + (hash01(group * 0x51ED + 2) - 0.5) * arc;
                let gap = 1.4 * s;
                let along = a.cos() * (self.shell.x + gap);
                let high = (a.sin() - 1.0) * (self.shell.z + gap);
                // Lose the random offsets as the arc draws in. Even a small
                // height difference would break the tip into individual dots.
                let q = (up / ((self.sink.1 + 1.0) * s)).clamp(0.0, 1.0);
                let inward = draw * q * q * (3.0 - 2.0 * q);
                let off = along * (1.0 - inward);
                let z = up + high * (1.0 - inward);
                let back = ((z - self.sink.1 * s) / (2.0 * s)).clamp(0.0, 1.0);
                let through = back * (1.0 - ((z - eye.0) / (3.0 * s)).clamp(0.0, 1.0));
                // Keep the bend within the lancet. The thinner edge slips
                // round the broad fold as they rise together through the eye.
                let twist = u * TAU * 1.8 - t * curl_by + phase;
                let bend = wave.0
                    * (z / wave.1 * TAU - t * 0.46 + 0.32 * twist.sin()).sin()
                    * q
                    * (0.78 - 0.23 * through);
                let roll = billow * (0.58 + 1.05 * q) * (1.0 - 0.62 * u);
                let at = self.at
                    + self.along * (off + bend + roll * twist.cos())
                    + Vec3::Z * z
                    + self.sink.0 * back
                    + lean * u.powf(curl);
                let across = sway * (twist * 1.5).sin() * u;
                let width = if core { 0.83 } else { 0.48 };
                let r = (size.0 + (size.1 - size.0) * u)
                    * (width + 0.74 * (1.0 - q))
                    * (1.0 - 0.62 * u)
                    * (1.0 + 0.16 * twist.sin());
                let toward = spin * twist.sin() + 0.6 * r * (1.0 - back);
                let wide = ((off.abs() / self.shell.x - 0.2) / 0.25).clamp(0.0, 1.0);
                let fade = (up / (2.5 * s)).min(1.0)
                    * (1.0 - u.powi(4))
                    * (1.0 - back * wide)
                    * (1.0 + (eye.1 - 1.0) * through);
                let light = if core { shade * (0.93 - 0.38 * q) } else { 1.0 };
                let c = accent.lerp(VAPOUR, pale.0 + (pale.1 - pale.0) * u) * light;
                let opacity = alpha * fade * if core { 1.5 + 0.85 * q } else { 1.35 };
                return Puff {
                    at,
                    across,
                    toward,
                    r,
                    color: Color::new(c.x, c.y, c.z, opacity.min(1.0) / every as f32),
                };
            }
            let strand = (i % strands) as f32;
            // A broad fold of coloured mist and a thinner, sunlit edge.
            // Keep neighbouring samples on the same flowing curve even
            // where the plume narrows. Scatter only at the stone itself.
            let angle = strand * TAU / strands as f32;
            let wave = u * TAU * (1.25 + 0.52 * u) - t * 0.92 - phase + 0.26 * angle;
            let twist = u * TAU * 1.4 - t * 0.82 + angle + phase;
            let spread = (1.0 - u).powi(4);
            // Trace the sides of the gem with two faint arcs. Ease them
            // into the same bend before the plume reaches the break.
            let around = if crystal {
                (1.0 - u / 0.22).max(0.0)
            } else {
                0.0
            };
            let join = around * around * (3.0 - 2.0 * around);
            let from = if crystal {
                gather * angle.cos() * join
            } else {
                // Gather the scattered shoulder mist into continuous strands
                // before the first bend, so the narrow curl stays legible.
                (hash01(i as u32 * 0x9E37 + 11) * 2.0 - 1.0)
                    * gather
                    * spread
                    * (1.0 - 2.5 * u).max(0.0)
            };
            // The crystal plume has to clear the broken end early, then
            // rise above it. The capstones bend away later in their climb.
            let bend = if cap {
                u.powf(curl)
            } else {
                1.0 - (1.0 - u).powf(curl)
            };
            let z = up - 1.3 * self.shell.z * join;
            let at = self.at + Vec3::Z * z + self.along * from + lean * (bend * (1.0 - join));
            let drift = sway * (0.65 + 1.3 * u) * wave.sin();
            let roll = spin * (1.0 - 0.83 * u) * (1.0 + 0.4 * twist.sin());
            // Let a compression run up the two sides of the crystal curl
            // in turn, faster than the slow sway of its silhouette. Modulate
            // whole folds by age so neighbouring dots stay together.
            let fold = if flow > 0.0 {
                (u * TAU * 2.4 - t * flow + angle + 0.4 * wave.sin()).sin() * (4.0 * u * (1.0 - u))
            } else {
                0.0
            };
            let across = (drift + roll * (twist.cos() + 0.7 * fold)) * (1.0 - 0.84 * join);
            let toward = roll * twist.sin();
            // The dark fold runs down the heart of the plume. Draw the
            // outer strand in and let it go pale as the two cross.
            let core = strand == 0.0 && strands > 1;
            let base = size.0 + (size.1 - size.0) * u;
            let billow = 1.0 + 0.19 * (2.0 * twist + wave).sin() - 0.13 * fold;
            let skirt = if crystal { 0.35 } else { 1.2 };
            // Keep a slim, pale ribbon winding around the darker heart of each
            // capstone curl. The broad shoulder cloud already fills its base.
            let (heart, edge) = if cap { (1.18, 0.62) } else { (1.57, 0.95) };
            let width = if core { heart } else { edge };
            let r = base * (skirt * spread + width * billow * (1.0 - 0.76 * u));
            let fade = (u * 11.0).min(1.0) * (1.0 - u.powi(3)).powf(0.7);
            let light = if !core {
                1.0
            } else if crystal {
                shade
            } else {
                shade * (0.60 + 0.4 * u)
            };
            let col_tint = if cap {
                tint.lerp(VAPOUR * 0.52, 0.28)
            } else {
                tint
            };
            let c = col_tint.lerp(VAPOUR, pale.0 + (pale.1 - pale.0) * u) * light;
            let opacity = alpha
                * fade
                * (1.0 + 0.40 * fold)
                * if cap {
                    1.24
                } else if core {
                    0.80
                } else {
                    0.96
                };
            Puff {
                at,
                across,
                toward,
                r,
                color: Color::new(c.x, c.y, c.z, opacity / every as f32),
            }
        });
        // The wrap: dots on a shell `surround` out from what it wraps (an ellipsoid round its
        // half-size), circling it slowly and drifting up into the column, each fading in and
        // out on its own clock, so it sits in a cloud.
        let wrap = knob(tune, "wrap").max(0.0) as usize / every;
        let (gap, swirl, wrap_alpha, wrap_size) = (
            knob(tune, "surround") * s,
            knob(tune, "swirl"),
            knob(tune, "wrap-alpha"),
            knob(tune, "wrap-size") * s,
        );
        let (wrap_size, wrap_alpha) = if cap {
            (wrap_size * 2.05, wrap_alpha * 0.11)
        } else {
            (wrap_size, wrap_alpha)
        };
        let shell = self.shell + Vec3::splat(gap);
        let centre = self.at - Vec3::Z * self.shell.z;
        let side = self.along.cross(Vec3::Z).normalize_or_zero();
        // A rim's arc: how much of it the cloud covers, centred over the top and turned that far
        // towards the source's left (the painting's door glows over the top and down its left).
        let (arc, arc_turn) = if rim {
            (rim_arc.0, rim_arc.1)
        } else {
            (TAU, 0.0)
        };
        let cloud = (0..wrap).map(move |i| {
            let h = |salt: u32| hash01(i as u32 * 0x2C1B + salt);
            let u = (t / (life * 0.6) + h(1)).fract();
            let a = h(2) * TAU + t * swirl * (0.7 + 0.6 * h(3));
            // Keep capstone shoulder mist above the underside so no pink collar glows beneath the stone.
            let z = if cap {
                h(4) * 1.0 - 0.02
            } else {
                h(4) * 2.0 - 1.0
            };
            let ring = (1.0 - z * z).sqrt();
            let out = 1.0 + h(5) * if cap { 0.13 } else { 0.3 };
            let r = wrap_size * (0.8 + 0.5 * h(8));
            let (at, taper) = if rim {
                // Round the edge along its arc, sliding along it and fainter towards its ends, a
                // little either side of the edge, front to back.
                let p = a / TAU;
                let p = p - p.floor();
                let a = FRAC_PI_2 - arc_turn + (p - 0.5) * arc;
                let taper = if arc < TAU - 0.01 {
                    1.0 - 0.8 * (2.0 * p - 1.0).powi(2)
                } else {
                    1.0
                };
                // Out past the edge by most of its own radius, so the glow hugs the rim and the
                // stone round it, not the disc's face (it is drawn towards the eye, below, so
                // it never dips behind the stone and is cut off).
                let round = self.along * a.cos() + Vec3::Z * a.sin();
                (
                    centre + round * (shell.x + 0.6 * r) * (0.5 + 0.5 * out) + Vec3::Z * gap * u,
                    taper,
                )
            } else {
                (
                    centre
                        + (self.along * shell.x * a.cos() + side * shell.y * a.sin()) * ring * out
                        + Vec3::Z * (shell.z * z * out + gap * u),
                    1.0,
                )
            };
            // Let the cloud pool on the upper shoulders, leaving clean air below the stone.
            let taper = if cap {
                ((z + 0.02) / 1.02).clamp(0.0, 1.0).powf(0.8) * 1.35
            } else {
                taper
            };
            let fade = (u * PI).sin() * taper;
            let dark = if h(6) < 0.4 { shade } else { 1.0 };
            let wrap_tint = if cap {
                accent.lerp(VAPOUR * 0.56, 0.42)
            } else {
                accent
            };
            let c = wrap_tint.lerp(VAPOUR, pale.0 + (pale.1 - pale.0) * 0.3 * h(7)) * dark;
            // Round a rim, drawn towards the eye by more than its radius, so no dot dips behind
            // the stone and is cut off, whichever way it is seen from.
            let toward = if rim {
                0.6 * r + shell.y * 0.4 * (z + 1.0)
            } else {
                0.0
            };
            Puff {
                at,
                across: 0.0,
                toward,
                r,
                color: Color::new(c.x, c.y, c.z, wrap_alpha * fade),
            }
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

/// The radius in walk units represented by the concept painting's island. This is the
/// lineup's art calibration, independent of how much ground the simulation reserves.
#[cfg(not(target_arch = "wasm32"))]
pub fn painted_island_radius(kind: RuinKind) -> f32 {
    match kind {
        RuinKind::StoneRing => 45.0,
        RuinKind::Watchtower | RuinKind::HarbourLight | RuinKind::Shrine => 27.0,
    }
}

/// The slab was drawn in painting coordinates. Put its axis through the
/// landmark node before turning the entire shrine into model space.
fn shrine_point(p: Vec2) -> Vec2 {
    Vec2::from_angle(HARBOUR_TURN).rotate(p - SHRINE_ORIGIN)
}

pub fn shrine_gate() -> Vec2 {
    shrine_point(vec2(SHRINE_AXIS, SHRINE_FRONT))
}

fn shrine_trail_x(y: f32) -> f32 {
    // Meander out in the meadow and straighten between the jambs.
    SHRINE_AXIS + 0.7 * (y * 0.16).sin() * (y / 12.0).clamp(0.0, 1.0)
}

/// The worn dirt track at the shrine, as the walk lays it over its ground (model space, turned):
/// (middle, half width) every 2 units from well out in front, up to the door, through it and a
/// little way into the yard, wandering a touch, widest before the door and thinning out at
/// both ends. The model's own floor wears the same track (see [`shrine`]).
pub fn shrine_track() -> &'static [(Vec2, f32); 27] {
    // End the approach at the delivery flag two rows in front of the shrine.
    const END: f32 = 34.0;
    static TRACK: std::sync::OnceLock<[(Vec2, f32); 27]> = std::sync::OnceLock::new();
    TRACK.get_or_init(|| {
        std::array::from_fn(|i| {
            let y = END - i as f32 * 2.0;
            let x = shrine_trail_x(y);
            let half = 2.0 + 1.2 * ((y - 2.0) / 22.0).clamp(0.0, 1.0);
            // The front end frays out over a long stretch into the grass, not a blunt stop.
            let (front, back) = (
                ((END - y) / 12.0).clamp(0.0, 1.0),
                ((y + 18.0) / 6.0).clamp(0.0, 1.0),
            );
            let ends = front * front * (3.0 - 2.0 * front) * back;
            (shrine_point(vec2(x, y)), half * (0.3 + 0.7 * ends))
        })
    })
}

fn build_colliders(kind: RuinKind) -> Vec<(Vec2, f32)> {
    match kind {
        RuinKind::Watchtower => vec![
            (Vec2::ZERO, 14.0),
            (vec2(12.0, -12.0), 5.0),
            (vec2(-12.0, 12.0), 5.0),
            (vec2(6.0, -15.0), 4.0),
            (vec2(-15.0, 6.0), 3.6),
            (vec2(-2.0, 16.0), 3.6),
            (vec2(14.0, -4.0), 3.2),
            (vec2(-13.0, -4.0), 3.6),
            (vec2(-9.0, -13.0), 3.6),
            (vec2(0.0, -16.0), 3.2),
        ],
        RuinKind::StoneRing => RING
            .iter()
            .map(|u| (u.spot(), u.half.x.max(u.half.y) * 0.85))
            .chain(
                FALLEN
                    .iter()
                    .map(|f| (ring_spot(f.0, f.1), f.3.x.max(f.3.y) * 0.45)),
            )
            .collect(),
        RuinKind::HarbourLight => {
            let turn = Vec2::from_angle(HARBOUR_TURN);
            let mut out = vec![
                (turn.rotate(vec2(HARBOUR_LEFT + 6.6, -HARBOUR_BACK)), 6.4),
                (turn.rotate(vec2(HARBOUR_LEFT - 6.6, -HARBOUR_BACK)), 6.4),
            ];
            out.extend(
                [-19.0, -14.0, -9.0, -4.0, 1.0, 6.0, 11.0, 16.0, 20.0]
                    .map(|y| (vec2(QUAY_X, y), 2.8)),
            );
            out.extend([1.0, 6.0].map(|x| (vec2(x, QUAY_Y), 2.8)));
            out
        }
        RuinKind::Shrine => {
            // The slab's two legs (the opening between them is the way into the yard), the
            // blocks against its right side and the outcrops round it, the boulders, and the
            // wall ring.
            let mid = SHRINE_FRONT - 3.5;
            let mut out: Vec<(Vec2, f32)> = [10.7, -2.3]
                .into_iter()
                .flat_map(|x| [1.3, 3.6, 5.9, 8.2, 10.3].map(|d| (vec2(x, SHRINE_FRONT - d), 1.5)))
                .collect();
            out.push((vec2(-5.6, mid + 0.5), 3.6));
            out.push((vec2(-9.8, mid - 3.3), 2.6));
            out.extend(
                SHRINE_BLOCKS
                    .iter()
                    .map(|&(c, half, ..)| (c, half.max_element() * 0.95)),
            );
            out.extend(
                SHRINE_BOULDERS
                    .iter()
                    .map(|&(c, half, ..)| (c, half.max_element() * 0.8)),
            );
            out.push((SHRINE_LEDGE.0, 3.3));
            out.extend(shrine_wall().map(|(c, _)| (c, 1.7)));
            out.into_iter().map(|(c, r)| (shrine_point(c), r)).collect()
        }
    }
}

/// What a walker can't pass at a ruin of `kind`: circles (centre, radius) on the ground, in
/// model space. The stone ring's middle stays open.
pub fn colliders(kind: RuinKind) -> &'static [(Vec2, f32)] {
    static COLLIDERS: std::sync::OnceLock<[Vec<(Vec2, f32)>; 4]> = std::sync::OnceLock::new();
    let all = COLLIDERS.get_or_init(|| RuinKind::ALL.map(build_colliders));
    let index = match kind {
        RuinKind::Watchtower => 0,
        RuinKind::HarbourLight => 1,
        RuinKind::Shrine => 2,
        RuinKind::StoneRing => 3,
    };
    &all[index]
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
    /// How it was dressed: each its own.
    carve: Carve,
}

/// How an upright was dressed, so no two read alike: its lean (across, along), the shoulder
/// where one edge breaks inwards above the middle (the edge's side along it, and how far in at
/// the crown, a fraction of its half length), and a few broad planes knocked off its corners,
/// each (the way it faces in degrees, 0° the face the painting doesn't see and 90° along +y;
/// how far it looks up, -1..1; the height it is set at, a fraction of the stone's; how far out
/// it cuts, a fraction of the stone's reach that way).
struct Carve {
    lean: Vec2,
    /// How much more (below 1) or less it narrows to its crown.
    taper: f32,
    shoulder: f32,
    planes: &'static [(f32, f32, f32, f32)],
    /// How much broader than usual its broken crown stays before it chips away down the
    /// shoulders, 0..1.
    crown: f32,
    /// Dressed plain: no corners knocked in, no worn bevels and no extra oblique plane, so
    /// its outer face reads as the one or two broad planes it is given.
    plain: bool,
}

impl Upright {
    fn spot(&self) -> Vec2 {
        ring_spot(self.angle, self.r)
    }
}

/// Six uprights where the painting has them (see the modelling sheet in docs/ruins.md):
/// tall and broad at the back left, the front left and the front right, the gap at the front
/// where the path comes in between the two fallen stones.
const RING: [Upright; 6] = [
    Upright {
        angle: 282.0,
        r: 36.0,
        half: vec2(5.5, 9.6),
        height: 31.0,
        face: 248.0,
        lichen: &[(0.7, -0.1)],
        carve: Carve {
            lean: vec2(-0.5, 1.6),
            taper: 1.08,
            shoulder: 0.17,
            planes: &[
                (35.0, 0.04, 0.62, 0.68),
                (-60.0, -0.15, 0.35, 0.7),
                (150.0, -0.1, 0.5, 0.74),
            ],
            crown: 0.0,
            plain: false,
        },
    },
    Upright {
        angle: 232.0,
        r: 33.0,
        half: vec2(4.6, 8.6),
        height: 29.0,
        face: 249.0,
        lichen: &[(0.72, 0.25)],
        carve: Carve {
            lean: vec2(0.7, -1.5),
            taper: 1.12,
            shoulder: -0.12,
            planes: &[
                (-30.0, 0.06, 0.66, 0.68),
                (70.0, -0.12, 0.4, 0.7),
                (-140.0, 0.0, 0.3, 0.74),
                (10.0, 0.45, 0.9, 0.72),
                (-20.0, 0.34, 0.36, 0.84),
            ],
            crown: 1.0,
            plain: false,
        },
    },
    Upright {
        angle: 206.0,
        r: 35.0,
        half: vec2(3.8, 5.8),
        height: 25.0,
        face: 206.0,
        lichen: &[],
        carve: Carve {
            lean: vec2(-1.2, 0.9),
            taper: 1.22,
            shoulder: 0.08,
            planes: &[(-120.0, -0.1, 0.55, 0.76), (-15.0, 0.45, 0.88, 0.7)],
            crown: 1.0,
            plain: true,
        },
    },
    Upright {
        angle: 162.0,
        r: 37.0,
        half: vec2(5.2, 8.6),
        height: 27.0,
        face: 205.0,
        lichen: &[(0.68, 0.2)],
        carve: Carve {
            lean: vec2(0.9, -1.8),
            taper: 0.88,
            shoulder: 0.22,
            planes: &[
                (-40.0, 0.05, 0.64, 0.68),
                (25.0, -0.15, 0.4, 0.68),
                (130.0, -0.05, 0.45, 0.74),
            ],
            crown: 0.0,
            plain: false,
        },
    },
    Upright {
        angle: 349.0,
        r: 40.0,
        half: vec2(5.2, 7.4),
        height: 26.0,
        face: 10.0,
        lichen: &[(0.56, 0.2)],
        carve: Carve {
            lean: vec2(-0.7, -1.2),
            taper: 1.06,
            shoulder: -0.16,
            planes: &[
                (40.0, 0.06, 0.66, 0.7),
                (-70.0, -0.1, 0.45, 0.7),
                (160.0, -0.1, 0.35, 0.76),
            ],
            crown: 0.0,
            plain: false,
        },
    },
    Upright {
        angle: 94.0,
        r: 40.0,
        half: vec2(5.8, 9.4),
        height: 25.0,
        face: 73.0,
        lichen: &[(0.6, -0.3)],
        carve: Carve {
            lean: vec2(0.6, 1.4),
            taper: 1.04,
            shoulder: 0.07,
            planes: &[
                (-55.0, 0.03, 0.6, 0.68),
                (60.0, -0.15, 0.35, 0.7),
                (-150.0, -0.05, 0.5, 0.75),
                (118.0, 0.5, 0.86, 0.5),
                (152.0, 0.36, 0.8, 0.62),
                (180.0, 0.45, 0.85, 0.6),
            ],
            crown: 1.0,
            plain: false,
        },
    },
];

/// The fallen stones: (angle, distance, turn off the ring's line in degrees, size: length
/// along the ring, width, height).
const FALLEN: [(f32, f32, f32, Vec3); 2] = [
    (22.0, 40.2, -8.0, vec3(15.5, 8.7, 7.0)),
    (63.0, 38.2, -15.0, vec3(11.9, 10.1, 8.0)),
];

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
    let painted = |rune: Mat, light: Vec3| Accent {
        rune,
        stone: rune.rgb(),
        light,
    };
    let repeat = |rune: Mat, stone: [u8; 3], light: Vec3| Accent { rune, stone, light };
    match kind {
        // Cyan, then spring green.
        RuinKind::Watchtower => [
            painted(Mat::RuneCyan, vec3(0.36, 0.93, 0.89)),
            repeat(Mat::RuneCyan, [124, 240, 104], vec3(0.52, 0.95, 0.42)),
        ],
        // Amber, then ice blue.
        RuinKind::HarbourLight => [
            painted(Mat::RuneAmber, vec3(1.0, 0.56, 0.16)),
            repeat(Mat::RuneAmber, [112, 178, 250], vec3(0.46, 0.72, 1.0)),
        ],
        // Violet, then rose.
        RuinKind::Shrine => [
            painted(Mat::RuneViolet, vec3(0.66, 0.46, 0.88)),
            repeat(Mat::RuneViolet, [240, 84, 160], vec3(0.92, 0.34, 0.62)),
        ],
        // Crimson, then emerald.
        RuinKind::StoneRing => [
            painted(Mat::RuneCrimson, vec3(0.88, 0.22, 0.28)),
            repeat(Mat::RuneCrimson, [26, 128, 84], vec3(0.24, 0.8, 0.52)),
        ],
    }
}

/// The accent of the `variant`th ruin of `kind` on a map (they take turns past the last).
pub fn accent(kind: RuinKind, variant: u8) -> Accent {
    let all = accents(kind);
    all[variant as usize % all.len()]
}

/// The model of the `variant`th ruin of `kind` on a map: the same stone, in its own accent.
pub fn model(kind: RuinKind, variant: u8) -> RuinModel {
    model_on_ground(kind, variant, &|_| 0.0, &|_| Some(0.0))
}

/// Heights above the model floor, sampled in local coordinates. Sand follows
/// the terrain down to the lake bed. Only foam needs the water level (None
/// on dry land). The map bake and portraits use a flat datum for both.
pub fn model_on_ground(
    kind: RuinKind,
    variant: u8,
    ground: &dyn Fn(Vec2) -> f32,
    lake: &dyn Fn(Vec2) -> Option<f32>,
) -> RuinModel {
    let mut m = match kind {
        RuinKind::Watchtower => watchtower(ground),
        // Only the painted amber crystal has its turned-away facets sunk to mahogany: on the
        // repeats' colours they read as dark wireframe.
        RuinKind::HarbourLight => harbour_light(
            accent(kind, variant).stone == Mat::RuneAmber.rgb(),
            ground,
            lake,
        ),
        RuinKind::Shrine => shrine(ground),
        RuinKind::StoneRing => stone_ring(ground),
    };
    let accent = accent(kind, variant);
    m.accent = accent.light;
    if accent.stone != accent.rune.rgb() {
        // Every glowing face is the rune colour times its shade: scale each channel across.
        let (from, to) = (accent.rune.rgb(), accent.stone);
        let recolour = |g: &mut Geo| {
            for v in g
                .vertices
                .iter_mut()
                .filter(|v| v.normal.w as i32 == super::Grain::Rune as i32)
            {
                for c in 0..3 {
                    v.color[c] = (v.color[c] as f32 * to[c] as f32 / from[c] as f32)
                        .round()
                        .min(255.0) as u8;
                }
            }
        };
        recolour(&mut m.geo);
        m.floating.iter_mut().for_each(|f| recolour(&mut f.geo));
    }
    let top = |g: &Geo| g.vertices.iter().map(|v| v.position.z).fold(0.0, f32::max);
    m.height = m
        .floating
        .iter()
        .map(|f| top(&f.geo) + f.bob.0)
        .fold(top(&m.geo), f32::max);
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
pub fn for_map(
    kind: RuinKind,
    variant: u8,
    turn: f32,
) -> (super::Model, Vec<super::Model>, MapEffects) {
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
    let body = super::Model {
        geo: scaled(m.geo, Some(-0.2)),
        ..Default::default()
    };
    let mut pieces = Vec::new();
    let mut motion = Vec::new();
    for f in m.floating {
        motion.push((at(f.pivot), (f.bob.0 * k, f.bob.1), f.phase));
        pieces.push(super::Model {
            geo: scaled(f.geo, None),
            silhouette_shadow: true,
            ..Default::default()
        });
    }
    // The map draws halos over a flat sprite, without the walk's depth
    // test. Only the tower seam facing the camera (+x, +y) can spill light.
    let halos = m
        .halos
        .into_iter()
        .filter(|h| {
            kind != RuinKind::Watchtower || (q * Vec3::X).dot(vec3(1., 1., 0.)) * h.at.x > 0.0
        })
        .map(|h| Halo {
            at: at(h.at),
            r: h.r * k,
            ..h
        })
        .collect();
    let mist = m
        .mist
        .into_iter()
        .map(|mist| Mist {
            at: at(mist.at),
            along: q * mist.along,
            lean: q * mist.lean,
            sink: (at(mist.sink.0), mist.sink.1),
            scale: mist.scale * k,
            shell: mist.shell * k,
            ..mist
        })
        .collect();
    (
        body,
        pieces,
        MapEffects {
            accent: m.accent,
            halos,
            mist,
            pieces: motion,
        },
    )
}

// ------------------------------------------------------------------ shared pieces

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

/// One stone of the crown. Each side gives its exposed foot and the width of its bevel.
/// Where two halves share a lid, neither has a wall along the join.
/// Its corners are returned so the moss can grow inside the bevel.
fn tower_chunk(
    g: &mut Geo,
    shade: f32,
    outline: &[Vec2],
    top: impl Fn(Vec2) -> f32,
    side: impl Fn(Vec2, Vec2) -> Option<([Vec3; 2], f32)>,
) -> Vec<Vec3> {
    let mat = Mat::Basalt;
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
    if n < 3 {
        return Vec::new();
    }
    let sides: Vec<_> = (0..n)
        .map(|i| side(outline[i], outline[(i + 1) % n]))
        .collect();
    let d: Vec<_> = sides
        .iter()
        .map(|s| s.map_or(0.0, |(_, bevel)| bevel))
        .collect();
    // The lid's corners: where the sides, each moved in by its bevel, cross.
    let lid: Vec<Vec3> = (0..n)
        .map(|i| {
            let j = (i + n - 1) % n;
            let (p, a, b) = (outline[j], outline[i], outline[(i + 1) % n]);
            let (n0, n1) = (
                (a - p).perp().normalize_or_zero(),
                (b - a).perp().normalize_or_zero(),
            );
            let det = n0.perp_dot(n1);
            let u = if det.abs() < 0.2 {
                (n0 + n1) * (d[j] + d[i]) * 0.5 / (1.0 + n0.dot(n1)).max(0.2)
            } else {
                vec2(d[j] * n1.y - d[i] * n0.y, d[i] * n0.x - d[j] * n1.x) / det
            };
            let q = a + u.clamp_length_max(0.44 * a.distance(p).min(a.distance(b)));
            q.extend(top(q))
        })
        .collect();
    // How far down the rim's bevel reaches at each corner.
    let drop: Vec<f32> = (0..n).map(|i| d[i].max(d[(i + n - 1) % n])).collect();
    g.one_part(|g| {
        for i in 0..n {
            let Some((foot, _)) = sides[i] else { continue };
            let k = (i + 1) % n;
            let (a, b) = (outline[i], outline[k]);
            let out = -(b - a).perp().normalize_or_zero();
            let along = (b - a).normalize_or_zero();
            let (ta, tb) = (a.extend(top(a) - drop[i]), b.extend(top(b) - drop[k]));
            let [mut fa, mut fb] = foot;
            if fa.z < ta.z || fb.z < tb.z {
                fa.z = fa.z.min(ta.z);
                fb.z = fb.z.min(tb.z);
                fine_quad(
                    g,
                    mat,
                    shade,
                    out.extend(0.0),
                    [fa, fb, tb, ta],
                    |p| vec2(p.truncate().dot(along), p.z),
                    CELL,
                );
            }
            // The bevel, or where a side without one meets a bevelled corner, the wall's last
            // sliver up to the lid.
            let mut rim: Vec<Vec3> = Vec::new();
            for q in [ta, tb, lid[k], lid[i]] {
                if rim.last().is_none_or(|r: &Vec3| r.distance(q) > 0.02)
                    && (rim.is_empty() || rim[0].distance(q) > 0.02)
                {
                    rim.push(q);
                }
            }
            if rim.len() < 3 {
                continue;
            }
            let nrm = if d[i] > 0.0 {
                (rim[1] - rim[0]).cross(rim[2] - rim[0]).normalize_or_zero()
            } else {
                out.extend(0.0)
            };
            let nrm = if nrm.dot(out.extend(0.5)) < 0.0 {
                -nrm
            } else {
                nrm
            };
            let start = g.vertices.len();
            face_to(g, mat, shade, nrm, &rim);
            if d[i] > 0.0 {
                tower_rim(g, start, lid[i], lid[k]);
            }
        }
        let mid = lid.iter().copied().sum::<Vec3>() / n as f32;
        let tris: Vec<[Vec3; 3]> = (0..n).map(|i| [mid, lid[i], lid[(i + 1) % n]]).collect();
        let nrm = tris
            .iter()
            .map(|t| (t[1] - mid).cross(t[2] - mid))
            .sum::<Vec3>()
            .normalize_or_zero();
        let cuts = cuts_for(tris.iter());
        for (i, t) in tris.iter().enumerate() {
            let start = g.vertices.len();
            cut_tri(g, mat, shade, nrm * nrm.z.signum(), t, cuts);
            if d[i] > 0.0 {
                tower_rim(g, start, t[1], t[2]);
            }
        }
    });
    lid
}

/// A flat quad (counter-clockwise from outside) cut into cells about `cell` across ([`CELL`]
/// mostly), so the walk's sky and sun tracing, kept per corner, doesn't smear a shadow across a
/// whole wall.
fn fine_quad(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    n: Vec3,
    [p0, p1, p2, p3]: [Vec3; 4],
    uv: impl Fn(Vec3) -> Vec2,
    cell: f32,
) {
    let cuts = |len: f32| ((len / cell).ceil() as usize).clamp(1, 16);
    let (nu, nv) = (
        cuts((p1 - p0).length().max((p2 - p3).length())),
        cuts((p3 - p0).length().max((p2 - p1).length())),
    );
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

/// A tapered standing stone with a broken crown tipped towards `cut`. The lichen
/// grows on the broad face picked by `side`, at fractions of the stone's height and width.
#[allow(clippy::too_many_arguments)]
fn menhir(
    g: &mut Geo,
    rng: &mut Rng,
    mat: Mat,
    shade: f32,
    (half, top): (Vec2, f32),
    height: f32,
    lean: Vec2,
    (cut, slope): (f32, f32),
    lichen: &[(f32, f32)],
    side: f32,
    carve: Option<&Carve>,
) {
    let (hx, hy) = (half.x, half.y);
    // The outline: broad flat faces across x, the ends cut back.
    let fallen = mat == Mat::MossyMegalith;
    let standing = [
        (1.0, -0.5),
        (1.03, 0.0),
        (0.97, 0.45),
        (0.76, 0.80),
        (0.5, 1.0),
        (-0.08, 1.02),
        (-0.55, 0.95),
        (-1.0, 0.4),
        (-1.02, -0.05),
        (-0.98, -0.5),
        (-0.5, -1.0),
        (0.06, -1.04),
        (0.55, -0.95),
        (0.84, -0.75),
    ];
    let slab = [
        (1.0, -0.78),
        (0.94, 0.84),
        (0.62, 1.0),
        (-0.62, 1.0),
        (-0.94, 0.79),
        (-1.0, 0.09),
        (-0.99, -0.82),
        (-0.63, -1.0),
        (0.69, -1.0),
    ];
    let profile = if fallen { &slab[..] } else { &standing[..] };
    let outline: Vec<Vec2> = profile
        .iter()
        .map(|&(x, y): &(f32, f32)| {
            let jx = if x.abs() > 0.9 {
                rng.range(-0.03, 0.03)
            } else {
                rng.range(-0.1, 0.1)
            };
            vec2(x * hx * (1.0 + jx), y * hy * rng.range(0.92, 1.06))
        })
        .collect();
    let n = outline.len();
    let z0 = -3.0;
    // An upright keeps its mass through the middle and draws in towards the shoulders.
    let taper = |f: f32| 1.0 - (1.0 - top) * if carve.is_some() { f.powf(1.5) } else { f };
    let centre = |f: f32| lean * f;
    let level = |rng: &mut Rng, f: f32, z: f32| -> Vec<Vec3> {
        // Chiselled: the corners in the middle bands knocked in or out a little, so each band
        // of each face breaks into facets.
        let wobble = if f > 0.0 && f < 1.0 { 0.24 } else { 0.0 };
        outline
            .iter()
            .enumerate()
            .map(|(i, p)| {
                // The broad face folds along an oblique ridge, still visible from the shaded back.
                let ridge = if fallen {
                    0.0
                } else {
                    (1.0 - (p.y / hy).abs() / 0.53).max(0.0)
                };
                let fold = vec2(p.x.signum() * hx * 0.33, hy * (f * 0.79 - 0.42)) * ridge;
                // Above the shoulder one end draws in more steeply.
                // Each stone's shoulder starts at its own height.
                let rise = 0.42 + 0.26 * hash01(cut as u32 * 29 + 3);
                let step = carve.map_or(0.0, |c| {
                    if p.y * c.shoulder > 0.0 {
                        1.3 * c.shoulder.abs()
                            * hy
                            * ((f - rise) / (1.0 - rise)).max(0.0)
                            * (p.y.abs() / hy).min(1.0)
                    } else {
                        0.0
                    }
                });
                // Along a fallen slab's top, the long edges are knocked back unevenly from one band
                // to the next.
                // On an upright, a few corners are knocked in at one band and not the next, so no
                // facet runs the whole height.
                let knock = if fallen && f < 1.0 && p.x < -0.5 * hx && p.y.abs() > 0.6 * hy {
                    0.1 + 0.24 * hash01((f * 997.0) as u32 + (p.y > 0.0) as u32 * 31)
                } else if carve.is_some_and(|c| !c.plain) && wobble > 0.0 {
                    // (eased out towards the foot, so the shaft meets the ground without a kink)
                    (hash01(i as u32 * 131 + (f * 997.0) as u32 + cut as u32 * 7) - 0.55).max(0.0)
                        * 0.36
                        * (f / 0.45).min(1.0)
                } else {
                    0.0
                };
                // An upright's bands turn a little one way and back, so its long edges zig-zag
                // instead of running straight up.
                let twist = if carve.is_some() && wobble > 0.0 {
                    Vec2::from_angle(0.075 * (f * 17.0 + cut * 0.1).sin())
                } else {
                    Vec2::X
                };
                let at = centre(f) + twist.rotate((*p * (1.0 - knock) + fold) * taper(f))
                    - vec2(0.0, p.y.signum() * step)
                    + vec2(rng.range(-wobble, wobble), rng.range(-wobble, wobble));
                // A fallen slab settles unevenly along its length, its lower edge under the grass
                // along some stretches (+x is down once it lies).
                let settle = if fallen && f < 1.0 {
                    1.5 * hash01((f * 997.0) as u32 * 13 + 5) * (0.55 + 0.45 * (p.x / hx).max(0.0))
                } else {
                    0.0
                };
                (at + vec2(settle, 0.0)).extend(z + wobble * rng.range(-1.6, 1.6))
            })
            .collect()
    };
    let dir = Vec2::from_angle(cut.to_radians());
    let tip = slope.to_radians().tan();
    let crown = carve.map_or(0.0, |c| c.crown);
    // A broad crown's high side broke off level a little above its middle, so it ends blunt
    // in a second, offset break instead of rising to a wedge.
    let plane = |p: Vec2| {
        (height + (p - centre(1.0)).dot(dir) * tip).min(if crown > 0.0 {
            height + 1.6
        } else {
            f32::INFINITY
        })
    };
    let mut rings: Vec<Vec<Vec3>> = Vec::new();
    // Two planes meet at the crown. The longer chip cuts diagonally down one
    // shoulder; the rest of the crown retains the narrow bevel of the bedding plane.
    let top = level(rng, 1.0, 0.0);
    let chip = vec2(side, rng.range(-0.88, 0.88)).normalize();
    let back = vec2(-side, -chip.y * 0.45 + dir.y * 0.70).normalize();
    let reach = |axis: Vec2| {
        top.iter()
            .map(|p| (p.truncate() - lean).dot(axis))
            .fold(0.0, f32::max)
    };
    let limit = reach(chip) * if fallen { 0.84 } else { 0.58 + 0.16 * crown };
    let back_limit = reach(back) * if fallen { 1.0 } else { 0.73 + 0.12 * crown };
    let mut cap = Vec::new();
    let mut lip = Vec::new();
    let mut shoulder = Vec::new();
    for p in &top {
        let v = p.truncate() - lean;
        let (a, b) = (v.dot(chip), v.dot(back));
        let k = (limit / a.max(limit))
            .min(back_limit / b.max(back_limit))
            .min(0.93);
        let q = lean + v * k;
        // A fallen slab's end is one solid snapped face, stepped back across part of it and
        // a little uneven, inside a blunt bevel.
        let i = cap.len() as u32;
        let jag = if fallen {
            -0.9 * (v.dot(vec2(0.55, 0.84)) > 0.1 * hy) as u32 as f32
                + 0.35 * (hash01(i * 71 + 3) - 0.5)
        } else {
            0.0
        };
        cap.push(q.extend(plane(q) + jag));
        let depth = if fallen {
            0.8 + 0.35 * hash01(i * 37 + 11)
        } else {
            0.58
        } + (a - limit).max(0.0) * 2.75
            + (b - back_limit).max(0.0) * 2.25;
        shoulder.push(p.truncate().extend(plane(p.truncate()) - depth));
        if !fallen {
            let at = q.lerp(p.truncate(), 0.29);
            lip.push(at.extend(plane(at) - depth * 0.14));
        }
    }
    let low = shoulder.iter().map(|p| p.z).fold(height, f32::min);
    rings.push(cap);
    if !fallen {
        rings.push(lip);
    }
    rings.push(shoulder);
    // An upright's shaft has more bands, so its broad planes can break at different heights.
    let bands: &[f32] = if carve.is_some() {
        &[0.8, 0.58, 0.37, 0.17, 0.0]
    } else {
        &[0.67, 0.33, 0.0]
    };
    for &f in bands {
        let z = z0 + (low - z0) * f;
        rings.push(level(rng, f * (low - z0) / (height - z0), z));
    }
    let heel = if fallen {
        // Bevel in from the settled, chipped edge. Using the full outline
        // here would leave a fin standing above the worn top of the slab.
        let end: Vec<_> = rings
            .last()
            .unwrap()
            .iter()
            .map(|p| {
                let at = p.truncate() * rng.range(0.72, 0.86);
                at.extend(z0 - 0.8 + at.y * 0.09 + at.x * 0.06)
            })
            .collect();
        rings.push(end);
        vec3(-0.15 * hx, 0.14 * hy, z0 - 1.13)
    } else {
        Vec3::Z * z0
    };
    // A few long corners are bruised away. The bevel runs wider at the
    // shoulder and narrows in the weathered stone towards the foot.
    let mut worn = Vec::new();
    if !fallen {
        let chips: Vec<_> = rings[2]
            .iter()
            .zip(&rings[3])
            .enumerate()
            .map(|(i, (&a, &b))| {
                // On the face of an upright the painting doesn't see, the crown's chipped
                // edge runs evenly, so its facets don't hang down from the crown in long thin teeth:
                // the broad planes below break that face instead.
                let rear = carve.is_some() && outline[i].x * side < 0.0;
                let at = a.lerp(
                    b,
                    if rear {
                        0.3 + 0.05 * (i as f32 * 1.7 + cut).sin()
                    } else {
                        0.18 + 0.29 * hash01(i as u32 * 157 + cut as u32)
                    },
                );
                let axis = (at.truncate() - centre(at.z / height)).normalize_or_zero();
                let bite = if rear {
                    0.0
                } else {
                    match i {
                        1 | 8 => 0.78,
                        4 | 10 => 0.55,
                        _ => 0.0,
                    }
                };
                at - (axis * bite).extend(0.0)
            })
            .collect();
        rings.insert(3, chips);
        for (row, ring) in rings.iter_mut().enumerate() {
            let mut corners = Vec::with_capacity(n + 4);
            for (i, &p) in ring.iter().enumerate() {
                if [1, 4, 8, 10].contains(&i) && !carve.is_some_and(|c| c.plain) {
                    if row == 0 {
                        worn.push(corners.len());
                    }
                    let f = (p.z / height).clamp(0.0, 1.0);
                    let spread = 0.42 + 0.64 * hash01(i as u32 * 67 + cut as u32);
                    // (never so narrow at the foot that the bevel becomes a sliver)
                    let width = 0.035
                        + if carve.is_some() { 0.2 } else { 0.0 }
                        + spread * f * f * if row == 3 { 1.24 } else { 1.0 };
                    for k in [(i + n - 1) % n, (i + 1) % n] {
                        corners.push(
                            p.lerp(ring[k], (width / p.distance(ring[k]).max(0.01)).min(0.34)),
                        );
                    }
                } else {
                    corners.push(p);
                }
            }
            *ring = corners;
        }
    }
    // A few broad planes knocked off its corners, each flattening whatever stands past it into
    // one face that carries round the stone. Each dies out above its own height, so the faces
    // break at different heights, and runs on whole into the buried foot so the shaft neither
    // kinks nor flares where it meets the ground, and no shallow valley (which the ink would
    // show as a seam) forms below it.
    // On an upright one more breaks its outer face obliquely, rising across it.
    let mut planes = carve.map_or(Vec::new(), |c| c.planes.to_vec());
    if carve.is_some_and(|c| !c.plain) {
        let t = if hash01(cut as u32 * 13 + 7) > 0.5 {
            32.0
        } else {
            -32.0
        };
        let angle = if side > 0.0 { 180.0 - t } else { t };
        planes.push((angle, 0.3, 0.45 + 0.2 * hash01(cut as u32 * 17 + 1), 0.8));
    }
    // A fallen slab's upper long edges are broken off in two broad planes, slanting along it,
    // each dying out at its own point along the stone.
    if fallen {
        planes.extend([(148.0, 0.22, 0.62, 0.74), (-138.0, -0.18, 0.4, 0.78)]);
    }
    for &(angle, up, at, depth) in &planes {
        let a = angle.to_radians();
        let dir = vec2(-side * a.cos(), a.sin());
        let n = (dir * (1.0 - up * up).sqrt()).extend(up);
        let axis = |z: f32| centre((z / height).clamp(0.0, 1.0));
        let reach = rings
            .iter()
            .flatten()
            .filter(|p| p.z > z0 + 0.5)
            .map(|p| (p.truncate() - axis(p.z)).dot(dir))
            .fold(0.0, f32::max);
        let z = z0 + (height - z0) * at;
        let origin = (axis(z) + dir * reach * depth).extend(z);
        for p in rings.iter_mut().flatten() {
            let f = (p.z - z0) / (height - z0) - at;
            let away = f.max(0.0);
            let fade = ((away - 0.24) / 0.26).clamp(0.0, 1.0);
            let d = (*p - origin).dot(n) * (1.0 - fade * fade * (3.0 - 2.0 * fade));
            if d > 0.0 {
                *p -= n * d;
            }
        }
    }
    let refs: Vec<&[Vec3]> = rings.iter().map(|r| r.as_slice()).collect();
    let mid = rings[0].iter().copied().sum::<Vec3>() / rings[0].len() as f32;
    let (first, start) = (g.indices.len(), g.vertices.len());
    layered_lump(
        g,
        mat,
        shade,
        &refs,
        &[mid],
        &[heel],
        carve.is_some(),
        |band, i| {
            let light = if !fallen && band == 0 {
                1.06 + 0.08 * hash01(i as u32 * 17)
            } else if band == 0 || (!fallen && band == 1) {
                1.07
            } else if worn.contains(&i) && band < 4 {
                1.065
            } else {
                1.0
            };
            (mat, shade * light)
        },
    );
    let end = g.indices.len();
    for v in &mut g.vertices[start..] {
        let (f, up) = if fallen {
            (0.5 - 0.5 * v.position.x / hx, -v.normal.x)
        } else {
            (v.position.z / height, v.normal.z)
        };
        let f = f.clamp(0.0, 1.0);
        // An upright's crown stands only a little lighter than its shaft, so it doesn't read as
        // a bright cap over a duller body.
        let k = if carve.is_some() {
            0.85 + 0.17 * f + 0.02 * up.max(0.0) * f
        } else {
            0.85 + 0.18 * f + 0.055 * up.max(0.0) * f
        };
        // Broad faces turned different ways weathered a touch warmer, ochre, or cooler, towards
        // a pale grey; some of the ridges and facets all the way down catch a warm, pale light;
        // and the faces turned up at the crown held back from orange towards a paler stone.
        let tint = if carve.is_some() {
            let key = (v.normal.truncate() * 2.2).round();
            let t = hash01(
                (key.x as i32 * 41 + key.y as i32 * 23 + key.z as i32 * 7 + cut as i32 + 500)
                    as u32,
            );
            let ridge = hash01(
                (key.x as i32 * 13 + key.y as i32 * 59 + key.z as i32 * 31 + cut as i32 + 900)
                    as u32,
            );
            let pale = ((ridge - 0.55) / 0.2).clamp(0.0, 1.0) * (1.0 - 0.6 * f * f);
            let warm = f * f * 0.45 * (1.0 - up.max(0.0));
            let top = f * f * up.max(0.0);
            vec3(1.07, 1.0, 0.9).lerp(vec3(0.95, 0.95, 0.98), t)
                * Vec3::ONE.lerp(vec3(1.14, 1.11, 1.03), pale)
                * Vec3::ONE.lerp(vec3(1.05, 1.0, 0.9), warm)
                * Vec3::ONE.lerp(vec3(0.98, 0.98, 1.0), top)
        } else {
            Vec3::ONE
        };
        for (c, t) in v.color[..3].iter_mut().zip(tint.to_array()) {
            *c = (*c as f32 * t).round().min(255.0) as u8;
        }
        if fallen {
            v.uv = vec2(
                v.position.y / hy - 0.18 + v.position.z / height * 0.24,
                v.position.z / height,
            );
        }
        for c in &mut v.color[..3] {
            *c = (*c as f32 * k).round() as u8;
        }
    }
    // Where the face at `side` is at (y, z): a ray in along x onto the stone's own facets.
    let face_x = |g: &Geo, y: f32, z: f32| -> Option<f32> {
        g.indices[first..end]
            .chunks(3)
            .filter_map(|t| {
                let [a, b, c] = [0, 1, 2].map(|i| g.vertices[t[i] as usize].position);
                let (a2, b2, c2) = (vec2(a.y, a.z), vec2(b.y, b.z), vec2(c.y, c.z));
                let area = (b2 - a2).perp_dot(c2 - a2);
                if area.abs() < 1e-6 {
                    return None;
                }
                let p = vec2(y, z);
                let (u, v) = (
                    (p - a2).perp_dot(c2 - a2) / area,
                    (b2 - a2).perp_dot(p - a2) / area,
                );
                (u >= 0.0 && v >= 0.0 && u + v <= 1.0)
                    .then_some(a.x + (b.x - a.x) * u + (c.x - a.x) * v)
            })
            .max_by(|p, q| (p * side).total_cmp(&(q * side)))
    };
    let on = |g: &Geo, p: Vec2| face_x(g, p.x, p.y).map(|x| vec3(x + side * 0.055, p.x, p.y));
    for &(f, along) in lichen {
        let c = vec2(along * hy * taper(f) + centre(f).y, z0 + (height - z0) * f);
        let spread = Vec2::from_angle(rng.range(-0.49, 0.49));
        g.one_part(|g| {
            // Small colonies, unevenly spread: one larger, the rest scattered at odd distances.
            for (dy, dz, r) in [
                (0.0, 0.0, 0.77),
                (1.42, 1.95, 0.57),
                (-0.9, -1.13, 0.61),
                (-0.31, 2.44, 0.44),
                (1.93, -0.38, 0.36),
            ] {
                let centre = c + spread.rotate(vec2(dy * 0.85, dz)) * rng.range(0.94, 1.22);
                let Some(mid) = on(g, centre) else { continue };
                let turn = rng.range(0.0, PI);
                let edge: Vec<_> = (0..24)
                    .filter_map(|i| {
                        let a = i as f32 * TAU / 24.0;
                        let ray = Vec2::from_angle(a + turn) * vec2(0.91, 1.0);
                        let lobe = (0.50 + 1.16 * (4.0 * a).cos()).clamp(0.0, 1.0);
                        on(
                            g,
                            centre + ray * (r * (0.74 + 0.52 * lobe) * rng.range(0.96, 1.04)),
                        )
                    })
                    .collect();
                let ochre = vec3(184.0, 143.0, 59.0) * rng.range(0.88, 1.04);
                let start = g.vertices.len();
                for (i, &p) in edge.iter().enumerate() {
                    let q = edge[(i + 1) % edge.len()];
                    let n = (p - mid).cross(q - mid).normalize_or_zero() * side;
                    face_to(g, Mat::Lichen, 1.0, n, &[mid, p, q]);
                }
                for v in &mut g.vertices[start..] {
                    let shade = if v.position == mid { 1.07 } else { 0.85 };
                    v.color[..3].copy_from_slice(&(ochre * shade).to_array().map(|c| c as u8));
                }
            }
        });
    }
}

/// Along each floating slab, follow the broken ridge and both shoulders past the
/// saddle. The underside is one bed of stone. Its ends broke across that bed at a slant.
fn capstone(g: &mut Geo, rng: &mut Rng, (len, depth, thick): (f32, f32, f32), small: bool) {
    // Position along the slab, depth on either side, height of the ridge above its foot.
    // A broad tilted crown. A short shelf breaks the slope on its left,
    // with a second low spur beyond the hollow on the right.
    let large = [
        (-0.52, 0.34, 0.35, 0.67),
        (-0.43, 0.49, 0.40, 1.00),
        (-0.25, 0.48, 0.46, 1.09),
        (-0.16, 0.45, 0.48, 1.37),
        (-0.074, 0.48, 0.39, 1.40),
        (0.13, 0.36, 0.42, 0.85),
        (0.26, 0.49, 0.43, 0.95),
        (0.42, 0.42, 0.48, 0.78),
        (0.52, 0.31, 0.32, 0.55),
    ];
    // Under the large one's seam the lower band breaks into broad faces at a slant: how far
    // each section's foot steps in and up.
    let under = [
        (1.0, 0.0),
        (0.9, 0.05),
        (0.84, 0.08),
        (0.84, 0.08),
        (0.96, 0.0),
        (0.82, 0.09),
        (0.8, 0.1),
        (0.92, 0.04),
        (1.0, 0.0),
    ];
    // The underside broke away in a few broad planes: how far the front and back of each
    // section's sole drop (fractions of the thickness), each run of sections twisting its own way.
    let keel = if small {
        [
            (0.0, 0.0),
            (-0.08, 0.0),
            (-0.13, -0.04),
            (-0.05, -0.11),
            (0.02, -0.07),
            (-0.07, 0.02),
            (-0.13, -0.02),
            (-0.06, 0.0),
            (0.0, 0.0),
        ]
    } else {
        [
            (0.0, 0.0),
            (-0.07, 0.02),
            (-0.13, 0.0),
            (-0.15, -0.07),
            (-0.08, -0.13),
            (0.0, -0.15),
            (0.02, -0.09),
            (-0.05, -0.02),
            (0.0, 0.0),
        ]
    };
    // The small one: a clear angular dip between two unequal shoulders, keeping a straighter
    // front-to-back slab depth across the saddle so it reads as broken stone rather than a waist.
    let saddle = [
        (-0.52, 0.40, 0.33, 0.56),
        (-0.44, 0.45, 0.38, 0.78),
        (-0.30, 0.49, 0.45, 1.02),
        (-0.21, 0.48, 0.47, 0.94),
        (-0.045, 0.45, 0.44, 0.65),
        (0.12, 0.46, 0.46, 0.97),
        (0.33, 0.47, 0.47, 1.11),
        (0.415, 0.44, 0.41, 1.13),
        (0.54, 0.36, 0.36, 0.58),
    ];
    // The bevel deepens where flakes have broken off, so the shoulder
    // crosses the face obliquely rather than following the skyline.
    let shoulder = if small {
        [0.51, 0.61, 0.54, 0.45, 0.56, 0.57, 0.71, 0.66, 0.50]
    } else {
        [0.53, 0.62, 0.53, 0.64, 0.38, 0.42, 0.51, 0.71, 0.64]
    };
    let mut sections = Vec::new();
    for (s, &(u, near, far, h)) in if small { &saddle } else { &large }.iter().enumerate() {
        let foot = (-0.225
            + 0.037 * u
            + 0.66 * (f32::abs(u) - 0.39).max(0.0)
            + if small { 0.06 * (h - 0.80) } else { 0.0 })
            * thick;
        let x = u * len;
        let rake = rng.range(-0.048, 0.048) * len;
        let front = -near * depth;
        let back = far * depth;
        let high = h * thick * 0.86;
        let shoulder = shoulder[s];
        let lip = rng.range(0.35, 0.54);
        let point = |dx: f32, y: f32, z: f32| {
            // Its ends broke across it at a slant, the small one's each its own way.
            let end = if f32::abs(u) < 0.49 {
                0.0
            } else if !small {
                u.signum() * (z * 0.16 - y * 0.18)
            } else if u < 0.0 {
                -(z * 0.17 - y * 0.12)
            } else {
                z * 0.26 + y * 0.12
            };
            vec3(x + dx * rake + y * 0.11 - end, y, foot + z)
        };
        // The large one's belly is shallow through the middle and bevels up into either end, a
        // shallow wedge under the ridge.
        let sole = if small {
            0.0
        } else {
            thick * (0.15 * (f32::abs(u) / 0.52).powf(1.6) - 0.03)
        };
        let (step, rise) = if small { (1.0, 0.0) } else { under[s] };
        let (drop_front, drop_back) = if small {
            (keel[s].0 * 0.45, keel[s].1 * 0.45)
        } else {
            (keel[s].0 * 0.6, keel[s].1 * 0.6)
        };
        // Over the large one's taller support the lower band of its front is bevelled back and
        // up, so from behind, looking up past that post's crown, a sliver of sky shows over it.
        let tuck = if small {
            0.0
        } else {
            [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.2, 0.62, 0.72][s]
        };
        let band = thick * (0.12 + 0.055 * h);
        sections.push([
            point(
                0.52,
                front * 0.82 * step * (1.0 - 0.4 * tuck),
                sole + (rise + drop_front + 0.26 * tuck) * thick,
            ),
            point(
                0.34,
                front * (1.0 - 0.28 * tuck),
                band + 0.18 * tuck * thick,
            ),
            point(0.49, front * 0.94, high * shoulder),
            point(0.86, front * lip, high * (0.66 + 0.37 * shoulder)),
            point(1.0, depth * rng.range(-0.04, 0.15), high),
            point(0.82, back * (1.22 - lip), high * (1.0 - 0.34 * shoulder)),
            point(-0.31, back, high * (0.69 - 0.36 * shoulder)),
            point(-0.5, back * 0.96, band),
            point(-0.47, back * 0.83, sole + thick * (0.014 + drop_back)),
        ]);
    }
    g.one_part(|g| {
        for (i, ss) in sections.windows(2).enumerate() {
            for j in 0..ss[0].len() {
                let k = (j + 1) % ss[0].len();
                let q = [ss[0][j], ss[1][j], ss[1][k], ss[0][k]];
                let n = (q[2] - q[0]).cross(q[3] - q[1]).normalize_or_zero();
                let (mat, shade) = match j {
                    8 => (
                        Mat::Megalith,
                        0.73 * [0.94, 1.08, 0.9, 1.04, 0.96, 1.1, 0.92, 1.02][i],
                    ),
                    0 | 7 => (Mat::Megalith, 0.73),
                    1 | 6 => (Mat::Megalith, 0.77),
                    2 | 5 => (Mat::Megalith, 0.88),
                    _ => (Mat::Megalith, 1.055),
                };
                let shade = shade * jitter(rng, 0.034);
                let broken = j == 8 || !small && j == 0 && i % 2 == 1;
                if broken || matches!((i, j), (1 | 3 | 6, 2 | 5) | (2 | 4 | 7, 3) | (4 | 5, 1)) {
                    // A chip crosses the shoulder at an angle and leaves two planes.
                    for t in [[q[0], q[1], q[3]], [q[1], q[2], q[3]]] {
                        let cut = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                        face_to(g, mat, shade, cut, &t);
                    }
                } else {
                    face_to(g, mat, shade, n, &q);
                }
            }
        }
        for (row, sign) in [(&sections[0], -1.0), (sections.last().unwrap(), 1.0)] {
            // The small one's ends are each a snapped face, nearly flat, standing a little proud
            // only towards the top.
            let cheek = if small {
                row.iter().copied().sum::<Vec3>() / row.len() as f32
                    + vec3(sign * 0.35, 0.0, thick * 0.12)
            } else {
                row[2].lerp(row[6], 0.57)
            };
            for j in 0..row.len() {
                let t = [row[j], row[(j + 1) % row.len()], cheek];
                let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                face_to(
                    g,
                    Mat::Megalith,
                    if j == 8 { 0.74 } else { 0.91 },
                    n * (sign * n.x).signum(),
                    &t,
                );
            }
        }
    });
}

/// How finely [`fine_quad`] cuts a wall.
const CELL: f32 = 3.5;

/// A faceted lump: a top ring (counter-clockwise from above), its sides down to a lower ring of
/// as many corners, its top closing up to `ridge` and its underside down to `keel` (each a
/// point or a line of two, every ring corner joined to the nearer end). Every facet is a
/// triangle, so the rings needn't be flat. One part.
fn lump(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    top: &[Vec3],
    low: &[Vec3],
    ridge: &[Vec3],
    keel: &[Vec3],
) {
    lump_rings(g, mat, shade, &[top, low], ridge, keel);
}

/// A faceted lump of `rings` from the top down (each counter-clockwise from above, all of as
/// many corners), the top closing up to the line of points `ridge` and the underside down to
/// `keel`, every ring corner joined to the nearest point. One part.
fn lump_rings(g: &mut Geo, mat: Mat, shade: f32, rings: &[&[Vec3]], ridge: &[Vec3], keel: &[Vec3]) {
    layered_lump(g, mat, shade, rings, ridge, keel, false, |_, _| {
        (mat, shade)
    });
}

/// As lump_rings, with a choice of stone for the faces between two rings.
/// Called `convex`, each side quad folds along whichever diagonal bends it outwards, so a
/// twisted band never folds into a shallow valley (which the walk's ink shows as a seam).
#[allow(clippy::too_many_arguments)]
fn layered_lump(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    rings: &[&[Vec3]],
    ridge: &[Vec3],
    keel: &[Vec3],
    convex: bool,
    wall: impl Fn(usize, usize) -> (Mat, f32),
) {
    let tri = |g: &mut Geo, a: Vec3, b: Vec3, c: Vec3, up: f32, (mat, shade)| {
        // Facing `up` (+1) or down (-1), or outwards (0) as given: turned round if not.
        let (b, c) = if up != 0.0 && (b - a).cross(c - a).z * up < 0.0 {
            (c, b)
        } else {
            (b, c)
        };
        let n = (b - a).cross(c - a).normalize_or_zero();
        let (u, v) = (
            (b - a).normalize_or_zero(),
            n.cross((b - a).normalize_or_zero()),
        );
        g.face(
            mat,
            shade,
            n,
            &[a, b, c],
            &[
                vec2(0.0, 0.0),
                vec2((b - a).dot(u), (b - a).dot(v)),
                vec2((c - a).dot(u), (c - a).dot(v)),
            ],
        );
    };
    let near = |line: &[Vec3], p: Vec3| -> usize {
        let d = |q: Vec3| (q - p).truncate().length();
        (0..line.len())
            .min_by(|&i, &j| d(line[i]).total_cmp(&d(line[j])))
            .unwrap_or(0)
    };
    // Closing a ring onto a line: each corner to its nearest point, and between two corners
    // whose nearest differ, the points between.
    let close = |g: &mut Geo, ring: &[Vec3], line: &[Vec3], up: f32| {
        let n = ring.len();
        for i in 0..n {
            let k = (i + 1) % n;
            let (ri, rk) = (near(line, ring[i]), near(line, ring[k]));
            tri(g, line[ri], ring[i], ring[k], up, (mat, shade));
            let mut j = ri;
            while j != rk {
                let next = if rk > j { j + 1 } else { j - 1 };
                tri(g, line[j], ring[k], line[next], up, (mat, shade));
                j = next;
            }
        }
    };
    g.one_part(|g| {
        close(g, rings[0], ridge, 1.0);
        for (layer, pair) in rings.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            for i in 0..a.len() {
                let k = (i + 1) % a.len();
                // The sides, outward: counter-clockwise seen from outside.
                let material = wall(layer, i);
                let out = (b[k] - b[i]).cross(a[k] - b[i]);
                if convex && (a[i] - b[i]).dot(out) > 0.0 {
                    tri(g, b[i], b[k], a[i], 0.0, material);
                    tri(g, b[k], a[k], a[i], 0.0, material);
                } else {
                    tri(g, b[i], b[k], a[k], 0.0, material);
                    tri(g, b[i], a[k], a[i], 0.0, material);
                }
            }
        }
        close(g, rings[rings.len() - 1], keel, -1.0);
    });
}

/// A thin crack drawn on a face through `points` (on the face), `n` its outward normal.
fn crack(g: &mut Geo, points: &[Vec3], n: Vec3, w: f32) {
    g.one_part(|g| {
        for p in points.windows(2) {
            let along = (p[1] - p[0]).normalize_or_zero();
            let side = n.cross(along) * (w * 0.5);
            let lift = n * 0.04;
            let q = [
                p[0] - side + lift,
                p[1] - side + lift,
                p[1] + side + lift,
                p[0] + side + lift,
            ];
            g.face(Mat::Void, 1.4, n, &q, &[Vec2::ZERO; 4]);
        }
    });
}

/// A rounded bush of leaf-cube clumps round a dark heart, as the oak's crown: olive-yellow on
/// top to dark olive underneath.
fn clump_bush(
    g: &mut Geo,
    rng: &mut Rng,
    at: Vec3,
    r: f32,
    tall: f32,
    leaf: (Vec3, Vec3),
    cube: f32,
) {
    let rz = r * tall;
    nature::cube_crown(
        nature::Look::Walk,
        g,
        rng,
        at + Vec3::Z * (rz * 0.85),
        r,
        rz,
        cube,
        leaf,
    );
}

/// The highland bushes' leaves, dark to light: olive.
const OLIVE: (Vec3, Vec3) = (vec3(108.0, 103.0, 34.0), vec3(187.0, 165.0, 54.0));
/// The meadow's: yellow-olive.
const MEADOW: (Vec3, Vec3) = (vec3(129.0, 123.0, 34.0), vec3(200.0, 184.0, 57.0));

/// A tuft of grass blades on a ledge.
fn tuft(g: &mut Geo, rng: &mut Rng, at: Vec3, r: f32) {
    g.one_part(|g| {
        for i in 0..7 {
            let a = i as f32 * 2.399 + rng.range(-0.3, 0.3);
            let dir = vec3(a.cos() * 0.6, a.sin() * 0.6, 1.0);
            kit::leaf_in(
                g,
                Mat::Shoot,
                jitter(rng, 0.1) * 0.9,
                at + vec3(a.cos(), a.sin(), 0.0) * r * 0.25,
                dir,
                r * rng.range(0.8, 1.2),
                r * 0.35,
            );
        }
    });
}

/// The shrine's yard: one grass patch over the union of `circles` (each holding `c`), its edge
/// uneven, `feather` wide at the rim where it fades from `inner` to `outer` (raw colours, as
/// the material would give them), so it melts into the grass round it. One part.
fn yard(
    g: &mut Geo,
    mat: Mat,
    c: Vec2,
    circles: &[(Vec2, f32)],
    z: f32,
    feather: f32,
    (inner, outer): ([u8; 3], [u8; 3]),
) {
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
            (
                u,
                reach(u) * k,
                feather * (0.7 + 0.6 * hash01((i / 2 * 7919) as u32)),
            )
        })
        .collect();
    let at = |i: usize, j: usize| {
        let (u, r, f) = edge[i % n];
        if j <= rings {
            (c + u * r * j as f32 / rings as f32).extend(z)
        } else {
            (c + u * (r + f)).extend(z - DROP)
        }
    };
    let start = g.vertices.len();
    g.one_part(|g| {
        for i in 0..n {
            let (p, q) = (at(i, 1), at(i + 1, 1));
            g.face(
                mat,
                1.0,
                Vec3::Z,
                &[c.extend(z), p, q],
                &[c, p.truncate(), q.truncate()],
            );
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
/// Distance from the corner of the lookout to the centre of its mineral channel.
const SEAM_IN: f32 = 4.2;
const SEAM_ROOT: f32 = 35.65;
const SEAM_WIDTH_SCALE: f32 = 1.01;
/// Whether a faint glow (halos) spills round the seams onto the stone, as painted.
const SEAM_GLOW: bool = true;

/// The two lips follow one shallow rake from the shaft up to the lookout.
fn vein_face(z: f32) -> f32 {
    9.46 + (z - 39.0) * 0.0105
}

/// Cut the crystal into the existing faces. The long edges of the cut have a
/// common bearing. Between them the bed keeps the relief of the surrounding course.
fn tower_vein(g: &mut Geo, o: Vec2, s: f32, fracture: f32, top: f32) {
    // Across the cut: undisturbed wall, chipped lip, shadowed bank, mineral bed, far lip.
    let across = [-1.64, -1.22, -0.93, -0.56, 0.06, 0.52, 0.89, 1.51, 1.78];
    let depth = [0.0, 0.02, 0.47, 0.54, 0.47, 0.44, 0.42, 0.04, 0.0];
    let crystal = [
        vec3(9., 53., 57.),
        vec3(8., 122., 129.),
        vec3(14., 204., 202.),
        vec3(10., 130., 137.),
        vec3(8., 65., 71.),
    ];
    let root = SEAM_ROOT;
    let head = top - 0.65;
    // Short, oblique flakes across the bed. Leave room at either end for the
    // slanted tip and foot, and keep the cuts apart even at the outer lips.
    let mut levels = vec![-100., root - 0.44, root];
    for i in 0..15 {
        levels.push(root + 2.4 + (head - root - 4.2) * (i as f32 + 0.32 * hash01(i)) / 14.0);
    }
    levels.extend([head, top, 100.]);
    let n = Vec3::X * s;
    let u = |p: Vec3| ((p.y - o.y) * s - (TOWER_BAND.1 - SEAM_IN)) / SEAM_WIDTH_SCALE;
    // The stone returns from the slanted head of the crystal to the back of the notch.
    let head_slope = |p: Vec3| -0.45 * u(p).clamp(across[2], across[6]);
    // One shear cuts through the whole crystal at an angle. The lower
    // corner meets the narrow crack below, on the same side as the lit lip.
    let height = |p: Vec3, level: f32| {
        let cut = if level == levels[1] || level == root {
            1.03 * u(p).clamp(across[2], across[6]) + 0.46
        } else if level == head {
            head_slope(p)
        } else if level > root && level < head {
            // Oblique ends of the crystal facets. Each stops at its neighbour's edge.
            let span = u(p).clamp(across[0], across[8]);
            (hash01(level.to_bits()) - 0.5) * 0.62 * span
        } else {
            0.0
        };
        p.z - level - cut
    };
    let old = std::mem::take(&mut g.indices);
    let source = std::mem::take(&mut g.vertices);
    let mut kept = vec![None; source.len()];
    g.vertices.reserve(source.len());
    g.indices.reserve(old.len());
    for idx in old.as_chunks::<3>().0 {
        let v = [idx[0], idx[1], idx[2]].map(|i| source[i as usize]);
        let stone = v[0].normal.w == super::Grain::HewnBasalt as u8 as f32
            || v[0].normal.w == super::Grain::HewnBasaltRim as u8 as f32;
        if !stone
            || v.iter().all(|v| (v.position.x - o.x) * s <= 8.0)
            || v.iter().all(|v| height(v.position, levels[1]) <= 0.0)
            || v.iter().all(|v| v.position.z >= top)
            || v.iter().all(|v| u(v.position) <= across[0])
            || v.iter().all(|v| u(v.position) >= across[8])
        {
            // Carry each untouched corner once. Superseded wall normals must also
            // leave the mesh: the ink and sky bake average every corner at a position.
            for &i in idx {
                let i = i as usize;
                let index = kept[i].get_or_insert_with(|| {
                    let index = g.vertices.len() as u32;
                    g.vertices.push(source[i]);
                    index
                });
                g.indices.push(*index);
            }
            continue;
        }
        // Clip in the triangle's own coordinates so the new vertices keep its grain,
        // colour and part. Only the narrow patch of wall crossed by the vein is remeshed.
        let p = |t: Vec2| {
            v[0].position
                + (v[1].position - v[0].position) * t.x
                + (v[2].position - v[0].position) * t.y
        };
        let triangle = [Vec2::ZERO, Vec2::X, Vec2::Y];
        for band in 0..=across.len() {
            let mut strip = triangle.to_vec();
            if band > 0 {
                strip = clip(&strip, |t| u(p(t)) - across[band - 1]);
            }
            if band < across.len() {
                strip = clip(&strip, |t| across[band] - u(p(t)));
            }
            if strip.len() < 3 {
                continue;
            }
            for (row, zz) in levels.windows(2).enumerate() {
                if strip.iter().all(|&t| height(p(t), zz[1]) >= 0.0)
                    || strip.iter().all(|&t| height(p(t), zz[0]) < 0.0)
                {
                    continue;
                }
                let poly = clip(&clip(&strip, |t| height(p(t), zz[0])), |t| {
                    -height(p(t), zz[1])
                });
                if poly.len() < 3 {
                    continue;
                }
                let mid = p(poly.iter().copied().sum::<Vec2>() / poly.len() as f32);
                let bank = band > 0
                    && band < across.len()
                    && row > 0
                    && row < levels.len() - 2
                    && (mid.x - o.x) * s > 8.0;
                // At the root the mineral also lines the steep side of the hairline
                // crack. Higher up it follows only the outward faces of the courses.
                let wall = mid.z < 41.0 || v[0].normal.truncate().dot(n) > 0.4;
                let bed = bank
                    && (3..=6).contains(&band)
                    && row >= 2
                    && row < levels.len() - 3
                    && (mid.x - o.x) * s > 9.15
                    && wall;
                // A diagonal cleavage splits each of the two middle slivers. It
                // crosses the underlying wall triangles on one plane, keeping the
                // facets continuous when the crystal passes a course or a crack.
                let blade = bed && (band == 4 || band == 5);
                let pieces = if blade {
                    // The notch crops the last facet partway across its natural diagonal.
                    let facet_top = if zz[1] == head { fracture } else { zz[1] };
                    let cleave = |t: Vec2| {
                        let at = p(t);
                        let f = (u(at) - across[band - 1]) / (across[band] - across[band - 1]);
                        let up = if hash01((row * 67 + band * 5) as u32) < 0.5 {
                            f
                        } else {
                            1.0 - f
                        };
                        at.z - zz[0] - (facet_top - zz[0]) * (0.08 + 0.84 * up)
                    };
                    [clip(&poly, cleave), clip(&poly, |t| -cleave(t))]
                } else {
                    [poly, Vec::new()]
                };
                for (half, piece) in pieces.into_iter().enumerate() {
                    if piece.len() < 3 {
                        continue;
                    }
                    // Each cleavage face has one value, with a little light from
                    // the next sliver transmitted across their shared edge.
                    let mineral = bed.then(|| {
                        let gleam = if blade && half == (row + band) % 2 {
                            vec3(24., 30., 29.) * hash01((row * 83 + band * 17) as u32)
                        } else {
                            Vec3::ZERO
                        };
                        let value = 0.855 + 0.18 * hash01((row * 47 + band * 257) as u32);
                        [crystal[band - 3], crystal[band - 2]].map(|c| c * value + gleam)
                    });
                    let base = g.vertices.len() as u32;
                    for &t in &piece {
                        let at = p(t);
                        let mut vert = v[0];
                        vert.position = at;
                        vert.uv += (v[1].uv - v[0].uv) * t.x + (v[2].uv - v[0].uv) * t.y;
                        for k in 0..3 {
                            let c = v[0].color[k] as f32;
                            vert.color[k] = (c
                                + (v[1].color[k] as f32 - c) * t.x
                                + (v[2].color[k] as f32 - c) * t.y)
                                .round() as u8;
                        }
                        if band > 0 && band < across.len() {
                            let j = band - 1;
                            let f =
                                ((u(at) - across[j]) / (across[band] - across[j])).clamp(0.0, 1.0);
                            let d = depth[j] + (depth[band] - depth[j]) * f;
                            let top_bevel =
                                ((top - at.z) / (top - head - head_slope(at))).clamp(0.0, 1.0);
                            let end = (height(at, levels[1]) / (levels[2] - levels[1]))
                                .clamp(0.0, 1.0)
                                * top_bevel;
                            // Seat both sides of the groove on the same ruled plane. The
                            // outside blends back into the old stone. Only the middle of
                            // the bed keeps the small steps and hollows in its original face.
                            let across_cut = u(at);
                            let old_depth = (at.x - o.x) * s;
                            let outer = ((old_depth - 8.0) / 1.06).clamp(0.0, 1.0);
                            let near = ((across_cut - across[0]) / (across[1] - across[0]))
                                .clamp(0.0, 1.0);
                            let far = ((across[8] - across_cut) / (across[8] - across[7]))
                                .clamp(0.0, 1.0);
                            let centre = (across[2] + across[6]) * 0.5;
                            let interior = (1.0
                                - ((across_cut - centre) / (across[6] - centre)).abs())
                            .max(0.0);
                            let guide = vein_face(at.z);
                            let band_step = ((at.z - TOWER_SHAFT.3)
                                / (TOWER_BAND.2 - TOWER_SHAFT.3))
                                .clamp(0.0, 1.0);
                            let floor = guide - d
                                + ((old_depth - guide).clamp(-0.52, 0.48) * 0.53
                                    + 0.22 * band_step)
                                    * interior;
                            vert.position += n * ((floor - old_depth) * near * far * outer * end);
                            if bank {
                                // Shade both returns into the cut. In the oblique walk
                                // view the far bank foreshortens to a very thin shadow.
                                vert.normal.w = super::Grain::VeinBank as u8 as f32;
                                if band == 2 || band == 7 {
                                    let inward = if band == 2 { f } else { 1.0 - f };
                                    let shadow = 1.0 - end * (0.18 + 0.55 * inward);
                                    for c in &mut vert.color[..3] {
                                        *c = (*c as f32 * shadow) as u8;
                                    }
                                }
                            }
                            if let Some([a, b]) = mineral {
                                let root_light = (height(at, root) / 0.65).clamp(0.0, 1.0);
                                // Let the outer slivers go dark where they meet
                                // the stone. The middle catches light across the cut.
                                let t = if blade { 0.12 + 0.76 * f } else { f };
                                let c = a.lerp(b, t) * (0.86 + 0.14 * root_light);
                                vert.color[..3].copy_from_slice(&c.to_array().map(|v| v as u8));
                                vert.normal.w = super::Grain::Rune as u8 as f32;
                            } else if bank && row == 1 {
                                // The chip immediately beneath the slanted end lies in the shadow
                                // of the crystal. The crack below it keeps its own stone.
                                let throat =
                                    (1.0 - ((across_cut - 0.06) / 1.51).abs().powi(2)).max(0.0);
                                let k = throat * (0.62 + 0.38 * end) * outer;
                                let rock = vec3(
                                    vert.color[0] as f32,
                                    vert.color[1] as f32,
                                    vert.color[2] as f32,
                                );
                                vert.color[..3].copy_from_slice(
                                    &rock
                                        .lerp(vec3(68., 58., 51.), k)
                                        .to_array()
                                        .map(|v| v as u8),
                                );
                            }
                        }
                        g.vertices.push(vert);
                    }
                    let face = &mut g.vertices[base as usize..];
                    let area = (1..face.len() - 1)
                        .map(|i| {
                            (face[i].position - face[0].position)
                                .cross(face[i + 1].position - face[0].position)
                        })
                        .sum::<Vec3>();
                    if area.length_squared() < 1e-12 {
                        g.vertices.truncate(base as usize);
                        continue;
                    }
                    let normal = area.normalize();
                    let normal = normal * normal.dot(v[0].normal.truncate()).signum();
                    if bank {
                        for v in face.iter_mut() {
                            v.normal = normal.extend(v.normal.w);
                        }
                    }
                    for i in 1..face.len() as u32 - 1 {
                        g.indices.extend([base, base + i, base + i + 1]);
                    }
                }
            }
        }
    }
}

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
/// each seam holds the banks of its groove. It has no lid or floor: the base closes its
/// foot, and the window block's bevelled foot, built with that block from the edge this
/// returns, closes its top. That edge is uneven, so the joint under the window block wanders.
/// Returns the top edge, each corner with its side of [`chamfered`] and how far along it.
fn tower_shaft(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    o: Vec2,
    b: (f32, f32, f32, f32),
) -> Vec<(Vec3, usize, f32)> {
    let mut rng = Rng::new(0x5a_af);
    // The columns round the outline: each side's first corner, then, on the faces, where the
    // planes meet; on the two faces with a seam (+x and -x), the flat strip under it.
    let mut cols: Vec<(usize, f32, Lay)> = Vec::new();
    for side in 0..8 {
        cols.push((side, 0.0, Lay::Corner));
        let inner: &[(f32, Lay)] = match side {
            0 => &[(0.25, Lay::Face), (0.5, Lay::Face), (0.75, Lay::Face)],
            2 | 6 => &[
                (0.3, Lay::Face),
                (0.56, Lay::Face),
                (0.75, Lay::Flat),
                (0.93, Lay::Flat),
            ],
            4 => &[
                (0.2, Lay::Face),
                (0.4, Lay::Face),
                (0.6, Lay::Face),
                (0.8, Lay::Face),
            ],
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
        (1.0, 0.2, 0.7),
        (2.0, 0.13, 1.0),
        (2.3, 0.0, 0.0),
        (2.56, 0.0, 0.0),
        (2.75, 0.16, 0.0),
        (3.0, 0.28, 0.0),
        (4.0, 0.3, 0.0),
        (4.2, 0.39, 0.26),
        (4.4, 0.46, 0.9),
        (4.6, 0.55, 0.38),
        (4.8, 0.64, 0.32),
        (5.0, 0.70, 0.0),
        (5.01, 0.70, 0.0),
        (5.99, 0.38, 0.0),
        (6.0, 0.38, 0.3),
        (6.3, 0.46, 1.0),
        (6.56, 0.6, 1.0),
        (6.75, 0.64, 0.0),
        (7.99, 0.72, 0.0),
        (8.0, 0.72, 0.3),
        (8.25, 0.6, 1.0),
        (8.5, 0.5, 1.0),
        (8.75, 0.22, 1.0),
        (9.0, 0.06, 0.5),
    ];
    let fracture = |u: f32| {
        let u = if u < 1.0 { u + 8.0 } else { u };
        let k = keys
            .windows(2)
            .find(|w| u <= w[1].0)
            .unwrap_or(&keys[keys.len() - 2..]);
        let f = ((u - k[0].0) / (k[1].0 - k[0].0)).clamp(0.0, 1.0);
        (
            k[0].1 + (k[1].1 - k[0].1) * f,
            k[0].2 + (k[1].2 - k[0].2) * f,
        )
    };
    let normal = [
        -Vec3::Y,
        Vec3::ZERO,
        Vec3::X,
        Vec3::ZERO,
        Vec3::Y,
        Vec3::ZERO,
        -Vec3::X,
        Vec3::ZERO,
    ];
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
                let n = if lay == Lay::Corner {
                    (p.truncate() - o).normalize().extend(0.0)
                } else {
                    normal[side]
                };
                let back = if lay == Lay::Flat {
                    0.0
                } else {
                    rng.range(0.4, 0.83) * depth
                };
                col.push(p + Vec3::Z * (rng.range(0.18, 0.46) * depth) - n * back);
                continue;
            }
            let room =
                ((rows[j.min(last - 1) + 1] - z0).min(z0 - rows[j.max(1) - 1]) * 0.3).min(1.8);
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
            // A broad spall starts beneath the lookout and tapers down the lit corner.
            let wear = if lay == Lay::Corner && side == 2 {
                [0.0, 0.0, 0.02, 0.0, 0.18, 0.08][j]
            } else if lay == Lay::Corner && side == 1 {
                [0.0, 0.0, 0.015, 0.0, 0.09, 0.055][j]
            } else {
                0.0
            };
            let ring = chamfered(o, Vec2::splat(half), z, 0.1 + wear);
            let t = if lay == Lay::Face {
                t + rng.range(-0.05, 0.05)
            } else {
                t
            };
            let p = ring[side].lerp(ring[(side + 1) % 8], t);
            // The corners chipped back a little, unevenly; the front corner's bevel once deeply,
            // below the seam's foot, as painted.
            let (lo, hi): (f32, f32) = match (lay, j) {
                (Lay::Flat, _) => (0.0, 0.0),
                (Lay::Corner, 0) => (-0.2, 0.0),
                // The left corner chipped back just under the window block, as painted.
                (Lay::Corner, j) if j == last && (side == 1 || side == 2) => (-1.03, -0.72),
                (Lay::Corner, j) if j == last => (-0.25, 0.0),
                (Lay::Corner, 4) if side == 3 || side == 4 => (-1.0, -0.8),
                (Lay::Corner, _) => (-0.5, 0.0),
                (Lay::Face, 0) => (-0.15, 0.15),
                (Lay::Face, j) if j == last => (-0.15, 0.08),
                (Lay::Face, j) if j == joint => (0.0, 0.66 * depth),
                // Stone lost from under the left window, a shallow scoop that catches the light.
                (Lay::Face, 4) if side == 2 && t < 0.4 => (-1.06, -0.84),
                // The right face kept broad under its window.
                (Lay::Face, 4) if side == 4 => (-0.40, 0.24),
                (Lay::Face, _) => (-0.45, 0.41),
            };
            // Where the fracture runs down into the plinth, the thin band under it lies flat,
            // so it doesn't crumple into slivers.
            let thin = if j <= joint {
                ((jz - b.2) / 4.0).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let n = if lay == Lay::Corner {
                (p.truncate() - o).normalize().extend(0.0)
            } else {
                normal[side]
            };
            col.push(p + n * rng.range(lo, hi.max(lo + 1e-3)) * thin);
        }
        // The break is deepest just under the upper stone. Its underside shades a narrow
        // pocket above the sunlit chips; the top plane sits back from the lower one.
        let upper = col[joint + 1];
        let n = if lay == Lay::Corner {
            (upper.truncate() - o).normalize().extend(0.0)
        } else {
            normal[side]
        };
        let nick = if lay == Lay::Flat { 0.0 } else { depth };
        col.insert(joint + 1, upper - n * nick * 0.42 - Vec3::Z * 0.09 * nick);
        grid.push(col);
    }
    // Each cell in two triangles, split either way, each its own plane.
    // Each cell's tone, a little lighter or darker than its neighbours, so its planes read as
    // separate stones; the ledge lighter, worn by the weather.
    let mut tris = Vec::new();
    for i in 0..cols.len() {
        let k = (i + 1) % cols.len();
        let corner = cols[i].0 % 2 == 1;
        if cols[i].0 == 2 && cols[i].2 == Lay::Flat && cols[k].2 == Lay::Flat {
            // The dark continuation of the crystal is cut through this strip of wall all
            // the way to the plinth. One bank is proud and the other shaved back.
            let mut rows = Vec::new();
            for (z, bend, width, deep) in [
                (26.0, -0.04, 0.20, 0.28),
                (28.2, 0.04, 0.12, 0.16),
                (31.2, -0.13, 0.26, 0.36),
                (33.4, -0.14, 0.13, 0.21),
                (SEAM_ROOT - 0.5, -0.18, 0.18, 0.30),
                (SEAM_ROOT + 0.82, 0.0, 0.28, 0.22),
                (SEAM_ROOT + 1.7, 0.0, 0.58, 0.0),
                (53.0, 0.0, 0.58, 0.0),
            ] {
                let t = (z - b.2) / (b.3 - b.2);
                let l = grid[i][0].lerp(grid[i][last + 1], t);
                let r = grid[k][0].lerp(grid[k][last + 1], t);
                let at = |dy, dx| vec3(l.x + dx, o.y + TOWER_BAND.1 - SEAM_IN + bend + dy, z);
                rows.push([
                    l,
                    at(-width, deep * 0.38),
                    at(-width * 0.26, -deep),
                    at(width * 0.6, -deep * 0.2),
                    r,
                ]);
            }
            for w in rows.windows(2) {
                for (j, tone) in [1.01, 0.56, 0.79, 0.99].into_iter().enumerate() {
                    let (a, b, c, d) = (w[0][j], w[0][j + 1], w[1][j + 1], w[1][j]);
                    tris.extend([([a, b, c], 0.0, tone, None), ([a, c, d], 0.0, tone, None)]);
                }
            }
            continue;
        }
        for j in 0..=last {
            let [a, b, c, d] = [grid[i][j], grid[k][j], grid[k][j + 1], grid[i][j + 1]];
            let pair = if rng.f() < 0.5 {
                [[a, b, c], [a, c, d]]
            } else {
                [[a, b, d], [b, c, d]]
            };
            let tone = if j == joint {
                0.86
            } else if j == joint + 1 {
                0.58
            } else {
                rng.range(0.986, 1.014)
            };
            if cols[i].0 == 2 && cols[i].1 == 0.0 && j == last {
                // A flake has come off below the lookout. The two planes meet
                // along a shallow diagonal from the worn corner up to the band.
                let nick = a.lerp(c, 0.54) - Vec3::X * 0.76;
                tris.extend([
                    ([a, b, nick], 0.15, 1.015, None),
                    ([b, c, nick], 0.0, 0.99, None),
                    ([c, d, nick], 0.38, 1.018, None),
                    ([d, a, nick], 0.64, 1.05, Some((a, nick))),
                ]);
                continue;
            }
            // How much warmer it catches the light: the ledges most, the front corner's narrow
            // bevel only a little.
            let warm = if j == joint {
                0.20
            } else if cols[i].0 == 3 {
                0.35
            } else if corner {
                0.8
            } else {
                0.0
            };
            let rim = if corner {
                Some((a, d))
            } else if (j + 1 == joint && fracture(cols[i].0 as f32 + cols[i].1).1 > 0.3)
                || j == last
            {
                Some((d, c))
            } else {
                None
            };
            tris.extend(pair.map(|t| (t, warm, tone, rim)));
        }
    }
    g.one_part(|g| {
        for &(ref t, warm, tone, rim) in &tris {
            let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
            if n == Vec3::ZERO {
                continue;
            }
            let out = ((t[0] + t[1] + t[2]).truncate() / 3.0 - o).extend(0.0);
            let n = if n.dot(out).abs() < 0.05 * out.length() {
                n * n.z.signum()
            } else {
                n * n.dot(out).signum()
            };
            // The broad wall changes bearing gently between breaks. Keep the bevels,
            // pockets and chipped ledges sharp where they turn away from that face.
            let wall = if n.x.abs() > n.y.abs() {
                Vec3::X * n.x.signum()
            } else {
                Vec3::Y * n.y.signum()
            };
            let n = if warm == 0.0 && tone > 0.94 && n.dot(wall) > 0.83 {
                n.lerp(wall, 0.59).normalize()
            } else {
                n
            };
            let start = g.vertices.len();
            let cuts = cuts_for(std::iter::once(t));
            cut_tri(g, mat, shade * tone * (1.0 + 0.06 * warm), n, t, cuts);
            if let Some((a, b)) = rim {
                tower_rim(g, start, a, b);
            }
            // The worn edges catch the light warmer.
            for v in &mut g.vertices[start..] {
                v.color[0] = (v.color[0] as f32 * (1.0 + 0.05 * warm)).min(255.0) as u8;
                v.color[2] = (v.color[2] as f32 * (1.0 - 0.05 * warm)) as u8;
            }
        }
    });
    cols.iter()
        .zip(&grid)
        .map(|(&(side, t, _), col)| (col[last + 1], side, t))
        .collect()
}

/// Distance across a face to a chipped edge. The stone grain breaks the highlight up
/// along this edge in the light. The distance stays in stone units through the map bake.
fn tower_rim(g: &mut Geo, from: usize, a: Vec3, b: Vec3) {
    let edge = b - a;
    for v in &mut g.vertices[from..] {
        let t = ((v.position - a).dot(edge) / edge.length_squared().max(1e-6)).clamp(0.0, 1.0);
        v.normal.w = if v.normal.w == super::Grain::HewnBasalt as u8 as f32
            || v.normal.w == super::Grain::HewnBasaltRim as u8 as f32
        {
            super::Grain::HewnBasaltRim
        } else {
            super::Grain::ChippedBasalt
        } as u8 as f32;
        v.uv.x = v.position.distance(a + edge * t);
    }
}

/// A large rock at the foot of the tower. Its back runs into the wall. Along one flank
/// a flake has come away, leaving a shelf that peters out round the other side.
fn tower_crag(
    g: &mut Geo,
    rng: &mut Rng,
    base: &[Vec2],
    out: Vec2,
    top: f32,
    fall: f32,
    shade: f32,
) -> ([Vec3; 3], Vec3) {
    let c = base.iter().copied().sum::<Vec2>() / base.len() as f32;
    let flank = Vec2::from_angle(out.to_angle() + rng.range(-0.77, 0.77));
    // Two planes meet on a slant across the shoulder. The shorter one
    // drops out towards the exposed flank, leaving a broad bed at the wall.
    let slope = out * (-fall * 0.40) + out.perp() * rng.range(-0.26, 0.26);
    let centre = c - out * 0.9;
    let height = |p: Vec2| top + slope.dot(p - c) - (p - centre).dot(flank).max(0.0) * 0.45;
    let crest = centre.extend(height(centre));
    let mut profile = Vec::new();
    for &p in base {
        let v = (p - c).normalize();
        let batter = rng.range(0.35, 1.24);
        let rim = rng.range(0.32, 1.15);
        let nick = rng.range(-0.32, 0.24);
        let shelf = p - out * 0.34 - v * rng.range(0.12, 0.69);
        let z = top * (0.44 + v.dot(flank.perp()) * 0.18) + rng.range(-0.52, 0.52);
        let bite =
            (v.dot(flank) + 0.28).clamp(0.0, 1.0) * rng.range(0.72, 1.18) * (top * 0.19).min(2.6);
        // The tall crags have lost a corner towards the back of the tower.
        // Leave the shelf in place and break the rim above it in two planes.
        let rear = if top > 17.0 {
            (-v.x - v.y - 0.45).max(0.0)
        } else {
            0.0
        };
        let step = shelf - flank * bite;
        let brow = step - v * (batter + 1.15 * rear);
        let lid = brow - v * (rim + 0.65 * rear);
        let h = height(lid) + nick - 1.7 * rear;
        let shoulder = h - rim * rng.range(0.70, 1.65) - 1.2 * rear;
        let ledge = z.min(shoulder - 1.1 - bite * 0.28);
        profile.push([
            p.extend(-2.2),
            shelf.extend(ledge),
            step.extend(ledge + bite * 0.28),
            brow.extend(shoulder),
            lid.extend(h),
        ]);
    }
    g.one_part(|g| {
        for i in 0..profile.len() {
            let (a, b) = (profile[i], profile[(i + 1) % profile.len()]);
            let side = jitter(rng, 0.045);
            for (j, tone) in [side, 1.04, side + 0.03, 1.19].into_iter().enumerate() {
                let (u, v) = ((b[j] - a[j]).normalize(), (a[j + 1] - a[j]).normalize());
                // Both triangles belong to the same plane of cleavage. Soften the diagonal
                // where a corner twists, but keep the break at the ledge sharp.
                let q = [a[j], b[j], b[j + 1], a[j + 1]];
                let n = ((q[2] - q[0]).cross(q[3] - q[1])).normalize_or_zero();
                let start = g.vertices.len();
                fine_quad(
                    g,
                    Mat::Basalt,
                    shade * tone,
                    n,
                    q,
                    |p| vec2(p.dot(u), p.dot(v)),
                    1.85,
                );
                if j == 1 || j == 3 {
                    tower_rim(g, start, q[3], q[2]);
                } else if i % 2 == 0 {
                    tower_rim(g, start, q[0], q[3]);
                }
            }
            let t = [a[4], b[4], crest];
            let n = (b[4] - a[4]).cross(crest - a[4]).normalize_or_zero();
            let start = g.vertices.len();
            cut_tri(g, Mat::Basalt, shade * 1.12, n, &t, 3);
            tower_rim(g, start, a[4], b[4]);
        }
    });
    // Grass follows the seam between the rock and the wall, and the widest shelf on its flank.
    let top = std::array::from_fn(|i| crest.lerp(profile[(i + 1) % profile.len()][4], 0.47));
    let shelf = profile
        .iter()
        .max_by(|a, b| {
            a[1].distance_squared(a[2])
                .total_cmp(&b[1].distance_squared(b[2]))
        })
        .unwrap();
    (top, shelf[1].lerp(shelf[2], 0.64))
}

/// Earth between the rocks and under the door. The path broadens and splits into the turf
/// at the toe. Its colours share vertices with the surrounding earth so the edge frays away.
fn tower_ground(g: &mut Geo, ground: &dyn Fn(Vec2) -> f32) {
    let (steps, spokes) = (17, 100);
    let at = |i: usize, j: usize| {
        let a = TAU * (i % spokes) as f32 / spokes as f32;
        let t = j as f32 / steps as f32;
        let lane = ((a.cos() - 0.89) * 10.0).clamp(0.0, 1.0);
        let edge = 26.65
            + 0.75 * (3.0 * a).sin()
            + 0.53 * (7.0 * a).cos()
            + 0.48 * (11.0 * a - 0.6).sin()
            + 0.34 * (19.0 * a + 0.4).sin();
        let edge = edge + (27.0 - edge) * lane + 0.53 * (29.0 * a).sin();
        let p = Vec2::from_angle(a) * (5.0 + (edge - 5.0) * t);
        // Tuck the outer edge under the hillside, even on the downhill side.
        p.extend(ground(p) + if j == steps { -0.16 } else { 0.11 })
    };
    let from = g.vertices.len();
    g.one_part(|g| {
        for j in 0..steps {
            for i in 0..spokes {
                let q = [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)];
                g.face(Mat::Gravel, 1.0, Vec3::Z, &q, &q.map(|p| p.truncate()));
            }
        }
    });
    for v in &mut g.vertices[from..] {
        let p = v.position.truncate();
        let edge = (0.7 * p.x + 0.3 * p.y).sin() * 0.48 + (0.8 * p.y - p.x * 0.33).sin() * 0.32;
        let path_y = 1.55 + (p.x - 10.8).max(0.0) * 0.13;
        let width = 1.92 + (p.x - 10.0).max(0.0) * 0.20;
        let path = (width + 1.0 + edge - (p.y - path_y).abs()).clamp(0.0, 1.0)
            * ((p.x - 4.0) / 2.0).clamp(0.0, 1.0);
        // The track peters out into the highland turf before the mesh ends.
        let verges = vec3(106., 103., 46.).lerp(vec3(137., 126., 60.), edge + 0.45);
        let grit = (0.9 * p.y + 1.4 * p.x).sin() * (p.x - 1.6 * p.y).cos();
        let verge = ((p.length() + edge + 1.2 * grit - 20.7) / 5.3).clamp(0.0, 1.0);
        let earth = Vec3::from_array(Mat::Gravel.rgb().map(f32::from)) * (0.95 + 0.06 * grit);
        let rgb = verges.lerp(earth, path).lerp(vec3(102., 126., 83.), verge);
        v.color[..3].copy_from_slice(&[rgb.x as u8, rgb.y as u8, rgb.z as u8]);
    }
}

/// Short, ochre-green grass grows in pockets of grit. Two triangles fold each blade.
fn tower_grass(g: &mut Geo, rng: &mut Rng, at: Vec3, size: f32) {
    g.one_part(|g| {
        for i in 0..9 {
            let a = i as f32 * 2.399 + rng.range(-0.4, 0.4);
            let d = Vec2::from_angle(a);
            let root = at + (d * size * rng.range(0.02, 0.34)).extend(-0.03);
            let w = (d.perp() * size * rng.range(0.24, 0.41)).extend(0.0);
            let tip = root + (d * size * rng.range(0.38, 1.0)).extend(size * rng.range(0.60, 1.22));
            let fold = root + (d * size * 0.10).extend(size * 0.19);
            let shade = rng.range(0.77, 1.04);
            for (t, light) in [
                ([root - w, fold, tip], shade),
                ([fold, root + w, tip], shade * 0.82),
            ] {
                let from = g.vertices.len();
                face_to(g, Mat::Foliage, 1.0, (d * 0.24).extend(1.0).normalize(), &t);
                for v in &mut g.vertices[from..] {
                    let leaf = if v.position == tip {
                        [185., 159., 83.]
                    } else {
                        [128., 112., 60.]
                    };
                    v.normal.w = super::Grain::GrassBlade as u8 as f32;
                    v.color[..3].copy_from_slice(&leaf.map(|c| (c * light) as u8));
                }
            }
        }
    });
}

/// A scar down a base stone, cut into its face. Four adjoining planes form the broad
/// spall and its short return. The cut dies out at the top course and below the rocks.
fn tower_base_panel(g: &mut Geo, wall: [Vec3; 4], n: Vec3, along: Vec3, side: usize) {
    let uv = |p: Vec3| vec2(p.dot(along), p.z);
    let poly = wall.map(uv);
    let plane = |z: f32| {
        wall[0].dot(n)
            - (z - wall[0].z) * (TOWER_BASE.0 - TOWER_BASE.1) / (TOWER_BASE.3 - TOWER_BASE.2)
    };
    let limits = [-60.0, -2.7, -0.15, 0.22, 2.45, 60.0];
    let loss = [0.0, 0.0, 0.53, 0.10, 0.0, 0.0];
    for (lo, hi, u0, u1) in if side == 2 {
        [
            (-9., 7., -7.5, -7.1),
            (7., 17., -7.1, -6.15),
            (17., 26., -6.15, -8.8),
        ]
    } else {
        [
            (-9., 7., 3.2, 3.1),
            (7., 17., 3.1, 4.65),
            (17., 26., 4.65, 3.35),
        ]
    } {
        let u = |z: f32| u0 + (u1 - u0) * (z - lo) / (hi - lo);
        let band = clip(&clip(&poly, |p| p.y - lo), |p| hi - p.y);
        for j in 0..limits.len() - 1 {
            let (left, right) = (limits[j], limits[j + 1]);
            let cell = clip(&clip(&band, |p| p.x - u(p.y) - left), |p| {
                u(p.y) + right - p.x
            });
            let at = |p: Vec2| {
                let t = ((p.x - u(p.y) - left) / (right - left)).clamp(0.0, 1.0);
                let depth = (loss[j] + (loss[j + 1] - loss[j]) * t)
                    * ((26.0 - p.y) / 8.0).clamp(0.0, 1.0)
                    * ((p.y + 1.0) / 7.0).clamp(0.0, 1.0);
                along * p.x + n * (plane(p.y) - depth) + Vec3::Z * p.y
            };
            for i in 2..cell.len() {
                let tri = [at(cell[0]), at(cell[i - 1]), at(cell[i])];
                let normal = (tri[1] - tri[0]).cross(tri[2] - tri[0]).normalize_or_zero();
                if normal.length_squared() < 0.5 {
                    continue;
                }
                let cuts = cuts_for(std::iter::once(&tri));
                cut_tri(
                    g,
                    Mat::Basalt,
                    if j == 2 { 0.91 } else { 1.0 },
                    normal * normal.dot(n).signum(),
                    &tri,
                    cuts,
                );
            }
        }
    }
}

/// The floor course and the window course. Leave a hole through the face for each opening;
/// the return into the wall catches different light from above and from the ground.
fn tower_course(g: &mut Geo, o: Vec2, (lo, hi, foot, head): (f32, f32, f32, f32), windows: bool) {
    let (a, b) = (
        chamfered(o, Vec2::splat(lo), foot, 0.1),
        chamfered(o, Vec2::splat(hi), head, 0.1),
    );
    let stone = Mat::Basalt;
    let cell = if windows { 2.0 } else { 1.4 };
    g.one_part(|g| {
        for side in 0..8 {
            let k = (side + 1) % 8;
            let along = (a[k] - a[side]).normalize();
            let n = along.cross(Vec3::Z);
            let wall = [a[side], a[k], b[k], b[side]];
            let uv = |p: Vec3| vec2(p.dot(along), p.z);
            let tone = if side % 2 == 1 { 1.10 } else { 1.0 };
            if !windows && side == 4 {
                tower_base_panel(g, wall, n, along, side);
                continue;
            }
            if side != 2 && (!windows || side % 2 == 1) {
                let start = g.vertices.len();
                fine_quad(g, stone, tone, n, wall, uv, cell);
                if side % 2 == 1 {
                    tower_rim(g, start, wall[0], wall[3]);
                } else {
                    tower_rim(g, start, wall[3], wall[2]);
                }
                continue;
            }
            let at = |u: f32, z: f32, recess: f32| {
                let half = lo + (hi - lo) * (z - foot) / (head - foot);
                o.extend(z) + n * (half - recess) + along * u
            };
            let (centre, half, sill, lintel) = if windows {
                (
                    if side == 2 || side == 6 { -2.65 } else { 0.0 },
                    4.3,
                    56.6,
                    59.3,
                )
            } else {
                (2.0, 1.9, 0.08, 10.78)
            };
            // Across the mouth, some corners knocked back further than others. The blocks
            // beside the door stand only a hand's breadth out of the parent stone.
            let (jamb, below, above) = if windows {
                (0.62, 1.0, 0.65)
            } else {
                (1.66, 0.35, 1.96)
            };
            let rect = |w: f32, bot: f32, top: f32| {
                [
                    vec2(centre - w, bot),
                    vec2(centre + w, bot),
                    vec2(centre + w, top),
                    vec2(centre - w, top),
                ]
            };
            let outer = rect(half + jamb, sill - below, lintel + above);
            let inner = rect(half, sill, lintel);
            let chips = if windows {
                [0.16, 0.31, 0.28, 0.12]
            } else {
                [0.33, 0.22, 0.62, 0.38]
            };
            let ring = |corners: [Vec2; 4], cuts: [f32; 4], depth: [f32; 4]| -> [Vec3; 8] {
                std::array::from_fn(|i| {
                    let j = i / 2;
                    let k = (j + if i % 2 == 0 { 3 } else { 1 }) % 4;
                    let p = corners[j] + (corners[k] - corners[j]).normalize() * cuts[j];
                    at(p.x, p.y, depth[j])
                })
            };
            let mouth = ring(outer, chips, [0.0; 4]);
            let rolled = ring(
                std::array::from_fn(|i| outer[i].lerp(inner[i], 0.34)),
                chips.map(|v| v * 0.82),
                if windows {
                    [0.26, 0.22, 0.14, 0.09]
                } else {
                    [-0.46, -0.38, -0.88, -0.72]
                },
            );
            // A broad dressed face on the jambs and head, just proud of the wall.
            let dressed = ring(
                std::array::from_fn(|i| outer[i].lerp(inner[i], 0.77)),
                chips.map(|v| v * 0.55),
                [-0.40, -0.32, -0.77, -0.65],
            );
            let throat = ring(
                inner,
                chips.map(|v| v * 0.44),
                if windows {
                    [0.95, 1.15, 0.8, 0.85]
                } else {
                    [0.94, 1.05, 0.68, 0.85]
                },
            );
            let back = throat.map(|v| v - n * if windows { 1.8 } else { 3.2 });
            for j in 0..4 {
                let k = (j + 1) % 4;
                let corner = |i: usize| at(outer[i].x, outer[i].y, 0.0);
                let start = g.vertices.len();
                let panel = [wall[j], wall[k], corner(k), corner(j)];
                if windows {
                    fine_quad(g, stone, 1.0, n, panel, uv, cell);
                } else {
                    tower_base_panel(g, panel, n, along, side);
                }
                if !windows || j % 2 == 1 {
                    tower_rim(g, start, wall[j], wall[k]);
                }
                face_to(
                    g,
                    stone,
                    1.0,
                    n,
                    &[corner(j), mouth[j * 2 + 1], mouth[j * 2]],
                );
            }
            for i in 0..8 {
                let k = (i + 1) % 8;
                face_to(
                    g,
                    Mat::Void,
                    0.48,
                    n,
                    &[
                        back[i],
                        back[k],
                        at(
                            centre,
                            (sill + lintel) * 0.5,
                            if windows { 3.1 } else { 4.5 },
                        ),
                    ],
                );
                // The path passes through the open bottom of the doorway and meets its back.
                if i == 1 && !windows {
                    continue;
                }
                let lip = if windows { &rolled } else { &dressed };
                if !windows {
                    let q = [rolled[i], rolled[k], dressed[k], dressed[i]];
                    let nn = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or_zero();
                    fine_quad(g, stone, if i == 5 { 1.09 } else { 1.04 }, nn, q, uv, 1.4);
                }
                for (outer, inner, shade) in [
                    (&mouth, &rolled, 1.11),
                    (lip, &throat, 0.96),
                    (&throat, &back, if windows { 0.36 } else { 0.48 }),
                ] {
                    let q = [outer[i], outer[k], inner[k], inner[i]];
                    let nn = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or_zero();
                    let start = g.vertices.len();
                    fine_quad(g, stone, shade, nn, q, uv, 1.6);
                    if shade > 0.9 {
                        tower_rim(g, start, outer[i], outer[k]);
                    }
                }
            }
        }
        // The lookout continues into the crown and the bevel below. An inset return
        // closes each joint when seen from below, where a flat cap can glint through it.
        if windows {
            for (ring, dz) in [(a, -0.55), (b, 0.65)] {
                for i in 0..8 {
                    let k = (i + 1) % 8;
                    let inside = |p: Vec3| (o + (p.truncate() - o) * 0.982).extend(p.z + dz);
                    let n = (ring[k] - ring[i]).cross(Vec3::Z).normalize();
                    face_to(
                        g,
                        stone,
                        0.76,
                        n,
                        &[ring[i], ring[k], inside(ring[k]), inside(ring[i])],
                    );
                }
            }
            return;
        }
        for i in 0..8 {
            let k = (i + 1) % 8;
            face_to(g, stone, 1.06, -Vec3::Z, &[a[i], a[k], o.extend(foot)]);
            // Keep the plinth cap closed and inked so the corner hull stays sealed,
            // and tone down its top shade so the ledge doesn't flash pale in fog.
            face_to(g, stone, 0.86, Vec3::Z, &[b[i], b[k], o.extend(head)]);
        }
    });
}

/// A cushion of olive moss on one stone. Trim each row to the flat lid so even
/// the widest part of the cushion ends before the bevel.
fn joint_moss(
    g: &mut Geo,
    rng: &mut Rng,
    a: Vec2,
    b: Vec2,
    width: f32,
    lid: &[Vec2],
    height: impl Fn(Vec2) -> f32,
) {
    if lid.len() < 3 {
        return;
    }
    let sideways = (b - a).normalize().perp();
    let count = (a.distance(b) * 2.2).ceil() as usize;
    let mut previous: Option<[Vec3; 4]> = None;
    for i in 0..=count {
        let t = i as f32 / count as f32;
        let half = (0.12 + 0.88 * (std::f32::consts::PI * t).sin()) * width * rng.range(0.65, 1.17);
        let mid = a.lerp(b, t) + sideways * rng.range(-0.15, 0.15);
        let (mut lo, mut hi) = (-half, half);
        for (&p, &q) in lid.iter().zip(lid.iter().cycle().skip(1)) {
            let inward = (q - p).perp().normalize_or_zero();
            if inward == Vec2::ZERO {
                continue;
            }
            let gap = (mid - p).dot(inward) - 0.04;
            let rate = sideways.dot(inward);
            if rate > 0.0001 {
                lo = lo.max(-gap / rate);
            } else if rate < -0.0001 {
                hi = hi.min(-gap / rate);
            } else if gap < 0.0 {
                hi = lo;
                break;
            }
        }
        let row = [0.0, 0.415, 0.69, 1.0].map(|t| {
            let p = mid + sideways * (lo + (hi - lo) * t);
            let rise = (hi - lo) * t.min(1.0 - t) * rng.range(0.22, 0.46);
            p.extend(height(p) + 0.022 + rise)
        });
        let last = previous;
        previous = (hi - lo > 0.025).then_some(row);
        if i == 0 {
            continue;
        }
        let tones = [0.89, 1.10, 0.96].map(|light| rng.range(0.80, 1.08) * light);
        let (Some(last), Some(row)) = (last, previous) else {
            continue;
        };
        for (j, tone) in tones.into_iter().enumerate() {
            let q = [last[j], row[j], row[j + 1], last[j + 1]];
            let from = g.vertices.len();
            face_to(g, Mat::Lichen, 1.0, Vec3::Z, &q);
            for v in &mut g.vertices[from..] {
                v.color[..3].copy_from_slice(&[121., 119., 57.].map(|c| (c * tone) as u8));
            }
        }
    }
}

/// Highland: a tall square tower of warm brown basalt in three blocks (the base, a shaft
/// barely narrower, a band over it with a slit window in each face), its crown broken: a
/// stepped remnant still stands over the left corner, and the piece that broke off the right
/// hovers above the gap with a chip of it. Cyan seams glow up its front and rear corners.
/// It stands among broad angular rocks on bare earth, with leaf-cube bushes between them and a
/// trodden path to a low door in its left face.
fn watchtower(ground: &dyn Fn(Vec2) -> f32) -> RuinModel {
    let mut g = Geo::default();
    let stone = Mat::Basalt;
    // A little off the node, as painted.
    let o = vec2(0.45, -0.45);
    let ch = 0.1;
    tower_course(&mut g, o, TOWER_BASE, false);
    let o3 = o.extend(0.0);
    let shaft_top = tower_shaft(&mut g, stone, 0.97, o, TOWER_SHAFT);
    // The window block overhangs the shaft, its lower edge bevelled back to it.
    let h = TOWER_BAND.1;
    let top = TOWER_BAND.3;

    // The deck stays level under the surviving parapet. One broad fracture
    // drops from its front lip towards the right shoulder and a low shelf beyond.
    // Across the deck is y - x, from left to right, and along it x + y, back to front.
    let k = h * ch;
    let square = [
        vec2(h - k, -h),
        vec2(h, -h + k),
        vec2(h, h - k),
        vec2(h - k, h),
        vec2(-h + k, h),
        vec2(-h, h - k),
        vec2(-h, -h + k),
        vec2(-h + k, -h),
    ];
    let cd = |p: Vec2| vec2(p.y - p.x, p.x + p.y);
    let along = |p: Vec2| cd(p).y - cd(p).x * 0.08;
    let bend = 4.0;
    let across = [(1.05, -0.13, -0.46), (6.92, -0.19, -0.36)];
    // The broad left slabs meet in a shallow joint. The middle plane is the
    // exposed bed of the break, with a much gentler fall on the shelf below it.
    let chunks = [
        (0, -99.0, -13.6, 68.55, -0.035, 0.29),
        (0, -13.6, bend, 69.32, -0.010, -0.012),
        (0, bend, 15.65, 69.04, -0.024, -0.012),
        (0, 15.65, 99.0, 68.39, -0.046, -0.10),
        (1, -99.0, 99.0, 68.41, -0.57, 0.0),
        (2, -99.0, -3.2, 64.54, -0.091, 0.028),
        (2, -3.2, 99.0, 64.90, -0.068, 0.033),
    ];
    let mut crown: Vec<(Vec<Vec2>, Vec2, f32, Vec2, f32)> = Vec::new();
    for &(band, from, to, z, fall, rise) in &chunks {
        let mut halves = Vec::new();
        for (lo, hi, front) in [
            (from, f32::min(to, bend), false),
            (f32::max(from, bend), to, true),
        ] {
            if hi <= lo {
                continue;
            }
            let mut poly = clip(&square, |p| along(p) - lo);
            poly = clip(&poly, |p| hi - along(p));
            let split = |i: usize, p: Vec2| {
                let (at, back, fore) = across[i];
                cd(p).x - at - (along(p) - bend) * if front { fore } else { back }
            };
            if band > 0 {
                poly = clip(&poly, |p| split(band - 1, p));
            }
            if band < across.len() {
                poly = clip(&poly, |p| -split(band, p));
            }
            if poly.len() >= 3 {
                halves.push((poly, front));
            }
        }
        let count: usize = halves.iter().map(|(poly, _)| poly.len()).sum();
        let mid = halves
            .iter()
            .flat_map(|(poly, _)| poly)
            .copied()
            .sum::<Vec2>()
            / count as f32;
        for (poly, front) in halves {
            if band == 1 {
                // Both cleavage planes start at the chipped upper lip. They
                // meet along the bend and open out towards the lower shelf.
                let (u, back, fore) = across[0];
                let rake = if front { fore } else { back };
                let slope = fall * (vec2(-1., 1.) - rake * vec2(1.08, 0.92));
                crown.push((poly, Vec2::splat(bend * 0.5), z - fall * u, slope, 0.40));
            } else {
                crown.push((
                    poly,
                    mid,
                    z,
                    vec2(rise - fall, rise + fall),
                    if band == 0 { 0.56 } else { 0.46 },
                ));
            }
        }
    }
    let deck = crown.len();
    // Two courses of squared blocks. The lower course turns the near corner;
    // the upper one rises a step and bridges the upright joints below.
    let mut wear = Rng::new(0xc0_77);
    let mut courses = vec![deck];
    for (course, x0, x1, y0, y1, z, slope) in [
        (0, h - 3.27, h, -h + 3.52, -h + 6.61, 71.40, 0.019),
        (0, h - 5.33, h, -h, -h + 3.45, 71.97, -0.008),
        (0, h - 10.77, h - 5.40, -h, -h + 3.49, 71.94, 0.014),
        (0, h - 15.03, h - 10.84, -h, -h + 3.27, 71.75, 0.024),
        (1, h - 4.32, h - 0.15, -h + 0.11, -h + 3.22, 73.11, 0.012),
        (1, h - 9.18, h - 4.39, -h + 0.11, -h + 3.23, 74.23, -0.013),
        (1, h - 13.93, h - 9.25, -h + 0.12, -h + 3.06, 74.52, 0.017),
    ] {
        if course == courses.len() {
            courses.push(crown.len());
        }
        let mut poly = vec![vec2(x0, y0), vec2(x1, y0), vec2(x1, y1), vec2(x0, y1)];
        // A corner broken off the inside, and a slight rake to the joints between blocks.
        let chip = wear.range(0.16, 0.26);
        poly = clip(&poly, |p| (p.x - x0) + (y1 - p.y) - chip);
        for p in &mut poly {
            p.x += (p.y + h) * 0.025;
            p.y += (h - p.x) * -0.016;
        }
        for i in 0..square.len() {
            let (a, b) = (square[i], square[(i + 1) % square.len()]);
            poly = clip(&poly, |p| (b - a).perp_dot(p - a));
        }
        // The foot beds into the deck just behind its outer face.
        for p in &mut poly {
            *p *= 0.961;
        }
        let mid = vec2(x0 + x1, y0 + y1) * 0.5;
        crown.push((
            poly,
            mid,
            z,
            vec2(slope, wear.range(-0.016, 0.018)),
            wear.range(0.16, 0.21),
        ));
    }
    let contains = |poly: &[Vec2], p: Vec2| {
        poly.iter()
            .zip(poly.iter().cycle().skip(1))
            .all(|(&a, &b)| (b - a).perp_dot(p - a) >= 0.0)
    };
    let surface = |p: Vec2, pieces: usize| -> f32 {
        crown[..pieces]
            .iter()
            .filter(|(poly, ..)| contains(poly, p))
            .map(|&(_, mid, z, slope, _)| z + slope.dot(p - mid))
            .fold(top, f32::max)
    };
    let crown_at = |p| surface(p, crown.len());
    // The deck and the break are one part, so no ink rules them off from each other: one mass of
    // stone, its changes of plane picked out by the light alone. The parapet's blocks are each
    // their own, so their joints show.
    let mut piece = |g: &mut Geo, i: usize| {
        let (poly, mid, z, slope, bevel) = &crown[i];
        let at: Vec<Vec2> = poly.iter().map(|&p| p + o).collect();
        let shade = if i >= deck {
            1.08
        } else if slope.length() > 0.5 {
            0.86
        } else {
            1.04
        };
        let height = |p: Vec2| z + slope.dot(p - *mid);
        let side = |a: Vec2, b: Vec2| {
            let (a, b) = (a - o, b - o);
            let centre = (a + b) * 0.5;
            let out = -(b - a).perp().normalize_or_zero() * 0.10;
            let past = centre + out;
            // The two halves of one slab share their plane's origin. A wall here
            // would draw a thin ink line straight across the unbroken deck.
            if i < deck
                && crown[..deck]
                    .iter()
                    .any(|(poly, origin, ..)| origin == mid && contains(poly, past))
            {
                return None;
            }
            let edge = !contains(&square, past);
            let drop = height(centre) - crown_at(past);
            let rim = if edge {
                *bevel
            } else if drop > 0.3 && i < deck {
                (drop * 0.37).clamp(0.22, 0.78)
            } else if drop > 0.3 {
                *bevel
            } else {
                0.0
            };
            // Only the outside wall reaches the lookout. Deep internal walls can show
            // through its face in the grazing view from the ground.
            let foot = [a, b].map(|p| {
                if i >= deck {
                    let below = courses[courses.partition_point(|&start| start <= i) - 1];
                    (p + o).extend(surface(p.lerp(centre, 0.09) - out, below) - 0.42)
                } else if edge {
                    (p + o).extend(top)
                } else {
                    // Carry the cheek just under the neighbouring bevel. Its buried
                    // ends sit back from the outside so their ink stays inside the wall.
                    let to_centre = centre - p;
                    let inset =
                        to_centre.normalize_or_zero() * 0.58_f32.min(to_centre.length() * 0.36);
                    (p + o + inset).extend(surface(p.lerp(centre, 0.07) + out, deck) - 0.96)
                }
            });
            Some((foot, rim))
        };
        tower_chunk(
            g,
            shade * jitter(&mut wear, 0.03),
            &at,
            |p| height(p - o),
            side,
        )
    };
    for i in deck..crown.len() {
        piece(&mut g, i);
    }
    let mut lids = Vec::with_capacity(deck);
    g.one_part(|g| {
        for i in 0..deck {
            let mut lid: Vec<Vec2> = piece(g, i).into_iter().map(|p| p.truncate()).collect();
            // Leave bare stone along the two exposed lips above the veins.
            for s in [-1.0, 1.0] {
                lid = clip(&lid, |p| h - 1.50 - s * (p.x - o.x));
            }
            lids.push(lid);
        }
    });
    // Moss in the break's troughs, as painted.
    let mut moss = Rng::new(0x653a);
    for (i, (poly, mid, z, slope, _)) in crown.iter().enumerate() {
        for (a, b) in poly
            .iter()
            .copied()
            .zip(poly.iter().copied().cycle().skip(1))
        {
            let delta = b - a;
            if delta.length() < 2.3 {
                continue;
            }
            let inside = delta.normalize().perp();
            let p = a.lerp(b, 0.5);
            // None at the parapet's foot: in that pocket its baked shade reads as a hole.
            if (p.y < -h + 4.6 && p.x > h - 15.3) || (p.x > h - 4.5 && p.y < -h + 10.2) {
                continue;
            }
            let (offset, width) = if i < deck {
                if crown_at(p - inside * 0.22) < z + slope.dot(p - *mid) + 0.27 {
                    continue;
                }
                (
                    inside * 0.26,
                    if slope.length() > 0.5 { 0.23 } else { 0.41 },
                )
            } else {
                let outer = p - inside * 0.39;
                if outer.abs().max_element() > h - 0.80
                    || crown_at(outer) > surface(outer, deck) + 0.5
                {
                    continue;
                }
                (-inside * 0.43, 0.38)
            };
            let start = a.lerp(b, moss.range(0.07, 0.28)) + offset;
            let finish = a.lerp(
                b,
                moss.range(0.50, if slope.length() > 0.5 { 0.62 } else { 0.84 }),
            ) + offset;
            let host = if i < deck {
                i
            } else {
                let foot = start.lerp(finish, 0.5);
                let Some(j) = crown[..deck]
                    .iter()
                    .position(|(poly, ..)| contains(poly, foot))
                else {
                    continue;
                };
                j
            };
            let (_, mid, z, slope, _) = crown[host];
            joint_moss(
                &mut g,
                &mut moss,
                start + o,
                finish + o,
                width,
                &lids[host],
                |p| z + slope.dot(p - o - mid),
            );
        }
    }
    for (x, y) in [(-0.8, 6.0), (-1.6, 6.3), (-5.9, 5.1), (-6.7, 5.5)] {
        tower_grass(
            &mut g,
            &mut wear,
            vec2(x, y).extend(crown_at(vec2(x, y))) + o3,
            0.9,
        );
    }

    // The rocks round the foot, as painted: broad angular ones, low (none above two thirds of
    // the base course), stepping down outwards in tiers: highest at the screen's left (+x -y)
    // and right (-x +y), where the inner ones lean on the base course; low at the front, clear
    // of the path to the door on the +x face; medium at the back. Their pale tops slant a little
    // down and away from the tower, worn round the rim. A few stones strewn round them; all of
    // it on bare earth that fades into the grass.
    tower_ground(&mut g, ground);
    // (bearing in degrees, distance, half out, half along, top, fall outwards a unit)
    let rocks: [(f32, f32, f32, f32, f32, f32); 20] = [
        // the left mass, against the +x face beside the door and round the corner
        (-38.0, 15.4, 4.4, 5.2, 15.5, 0.6),
        (-62.0, 15.8, 5.6, 7.0, 18.0, 0.55),
        (-95.0, 14.8, 4.6, 5.6, 10.0, 0.5),
        (-46.0, 22.5, 4.0, 4.6, 5.5, 0.45),
        // the right mass
        (122.0, 15.8, 5.6, 7.0, 15.5, 0.55),
        (152.0, 15.0, 5.0, 6.2, 18.0, 0.55),
        (92.0, 15.4, 4.6, 5.2, 8.5, 0.5),
        (136.0, 23.0, 4.2, 4.8, 6.0, 0.45),
        // the back
        (-135.0, 16.0, 5.3, 5.6, 8.7, 0.55),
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
        (-136.0, 22.8, 3.5, 5.75, 4.9, 0.52),
    ];
    let mut rough = Rng::new(0xc1a6);
    let mut shelves = Vec::new();
    for (i, &(bearing, r, out, along, top, fall)) in rocks.iter().enumerate() {
        let toward = Vec2::from_angle(bearing.to_radians());
        let turn = toward.to_angle() + rough.range(-0.27, 0.27);
        let inner = r < 17.0;
        let c = toward * (r - if inner { 1.75 } else { 0.6 });
        let gate = bearing == 56.0;
        let half = if gate {
            vec2(out * 0.72, along * 1.27)
        } else {
            vec2(out + if inner { 1.55 } else { 0.3 }, along + 0.4)
        };
        let corner = if gate { 0.36 } else { 0.54 };
        let mut base = squared(
            &mut rough,
            c,
            half,
            turn,
            (half.min_element() * corner).min(3.35),
        );
        if gate {
            base[1] = base[1].lerp(base[0], 0.35);
            base[2] = base[2].lerp(base[3], 0.26);
        }
        if inner {
            shelves.push(tower_crag(
                &mut g,
                &mut rough,
                &base,
                toward,
                top,
                fall,
                [0.98, 1.01, 0.95, 1.0][i % 4],
            ));
        } else {
            let slope = toward * (-fall * 0.83) + toward.perp() * rough.range(-0.24, 0.24);
            let (slope, tone) = if gate {
                (slope - toward * 0.30 + toward.perp() * 0.20, 0.94)
            } else {
                (slope, 0.98)
            };
            outcrop_rim(
                &mut g,
                &mut rough,
                stone,
                (tone, 1.08),
                &base,
                (-2.0, top),
                slope,
                0.32,
                0.31,
                (top * 0.13).min(0.68),
            );
        }
    }
    for (bearing, r, size) in [
        (34.0, 25.0, 1.3),
        (66.0, 26.0, 1.0),
        (-48.0, 26.0, 1.2),
        (162.0, 24.0, 1.1),
        (-150.0, 23.5, 1.3),
        (100.0, 23.5, 0.9),
        (-21.0, 25.9, 1.13),
        (-17.0, 26.9, 0.59),
        (42.0, 26.2, 1.55),
        (48.5, 26.5, 0.78),
        (117.0, 26.1, 1.02),
        (-94.0, 25.0, 1.12),
    ] {
        let at = Vec2::from_angle(f32::to_radians(bearing)) * r;
        let (turn, tip) = (
            rough.range(0.0, 1.5),
            Vec2::from_angle(rough.range(0.0, TAU)) * 0.2,
        );
        let (half, rise) = if r > 25.8 {
            (vec2(size * 1.22, size * 0.68), 0.56)
        } else {
            (Vec2::splat(size), 1.1)
        };
        let base = squared(&mut rough, at, half, turn, size * 0.4);
        let z = ground(at);
        outcrop(
            &mut g,
            &mut rough,
            stone,
            (0.95, 1.16),
            &base,
            (z - 0.6, z + size * rise),
            tip,
            0.15,
            0.1,
        );
    }

    // The bevel below the slits follows the uneven lip at the top of the shaft.
    g.one_part(|g| {
        tower_course(g, o, TOWER_BAND, true);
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
    });

    // The seams, where the stone has split: one in the +x face a little in from the front
    // (+x +y) corner, and one in the -x face as far in from the rear (-x -y) corner, as the
    // paintings set them off the edge. Each runs from the shaft's middle to the notch at
    // the head of the window band, with a faint glow spilling round it.
    let mut halos = Vec::new();
    for s in [1.0, -1.0] {
        // The break overhead sets the spacing of the facets and glow along each seam.
        let shoulder = |offset| crown_at(vec2(s * (h - 0.05), s * (h - SEAM_IN + offset)));
        let fracture = 0.5 * (shoulder(-1.1) + shoulder(1.1)) - if s > 0.0 { 0.75 } else { 1.15 };
        // The notches over the windows follow the bed that falls toward the broken shoulder.
        let notch = 64.48 + 0.15 * s * SEAM_IN;
        tower_vein(&mut g, o, s, fracture, notch);
        if SEAM_GLOW {
            let from = SEAM_ROOT + 1.45;
            let to = (fracture - 0.8).min(notch - 1.5);
            let count = ((to - from) / 1.65).round() as usize;
            for i in 0..count {
                let z = from + (to - from) * (i as f32 + 0.5) / count as f32;
                halos.push(Halo {
                    at: o3 + vec3(s * (vein_face(z) + 0.16), s * (h - SEAM_IN + 0.24), z),
                    r: 2.12,
                    strength: 0.096,
                    tune: "watchtower.vein",
                });
            }
        }
    }

    let door_y = 2.0;
    // Grass in the crown's joints and on the remnant; bushes and tufts round the foot.
    let mut bush_rng = Rng::new(77);
    for (x, y) in [
        (6.3, -4.8),
        (5.7, -5.7),
        (4.7, -6.0),
        (5.6, -4.6),
        (0.2, -5.9),
        (-7.2, 4.8),
    ] {
        tower_grass(
            &mut g,
            &mut bush_rng,
            vec2(x, y).extend(crown_at(vec2(x, y))) + o3,
            1.1,
        );
    }
    // Two shrubs behind the shoulders show above the flanks, as in both paintings. The
    // lower ones spread along the toes, leaving a clear way to the door.
    for (bearing, r, z, size, tall, turn) in [
        (-20.0, 20.8, 0.1, 4.3, 0.72, 0.26),
        (-76.0, 15.4, 12.8, 4.5, 0.78, -0.5),
        (-110.0, 22.0, 0.0, 3.8, 0.60, 0.69),
        (-161.0, 18.4, 3.9, 4.1, 0.77, 0.35),
        (104.0, 20.0, 0.15, 4.1, 0.69, -0.38),
        (149.0, 14.2, 14.1, 4.4, 0.75, 0.78),
        (86.0, 21.3, 0.35, 3.4, 0.60, 0.47),
        (144.0, 23.8, 0.2, 3.3, 0.56, -0.64),
    ] {
        let from = g.vertices.len();
        clump_bush(&mut g, &mut bush_rng, Vec3::ZERO, size, tall, OLIVE, 1.05);
        matte(&mut g, from);
        let p = Vec2::from_angle(f32::to_radians(bearing)) * r;
        let root = if z < 1.0 { ground(p) + z } else { z };
        pose(
            &mut g,
            from,
            Quat::from_rotation_z(turn) * Quat::from_rotation_x(turn * 0.36),
            p.extend(root),
        );
    }
    for (brow, shelf) in shelves {
        tower_grass(&mut g, &mut bush_rng, shelf - Vec3::Z * 0.18, 1.55);
        for (p, size) in brow.into_iter().zip([1.62, 1.25, 1.48]) {
            tower_grass(&mut g, &mut bush_rng, p - Vec3::Z * 0.12, size);
        }
    }
    // Taper the grass into short banks round the toes. Leave the middle
    // of the approach bare. Only the ground tufts follow the hillside.
    let grass_at = |p: Vec2| p.extend(ground(p) + 0.08);
    for (bearing, r, size) in [
        (-12.0, 19.8, 1.7),
        (-25.0, 24.7, 1.4),
        (-52.0, 25.6, 1.55),
        (-80.0, 22.0, 1.7),
        (32.0, 21.5, 1.48),
        (47.0, 24.0, 1.31),
        (65.0, 22.4, 1.27),
        (85.0, 17.4, 1.55),
        (110.0, 24.0, 1.5),
        (138.0, 21.0, 1.6),
        (169.0, 24.6, 1.5),
        (-120.0, 24.6, 1.8),
        (-150.0, 23.8, 1.7),
        (-98.0, 20.5, 1.5),
        (-178.0, 19.0, 1.9),
    ] {
        let d = Vec2::from_angle(f32::to_radians(bearing));
        for i in -2..=2 {
            let at = d * (r + bush_rng.range(-0.65, 0.65)) + d.perp() * (i as f32 * size * 0.65);
            let height = size * bush_rng.range(0.85, 1.24) * (1.0 - 0.16 * (i as f32).abs());
            tower_grass(&mut g, &mut bush_rng, grass_at(at), height);
        }
    }
    // Smaller tufts follow the jambs into the sheltered opening.
    for (x, y, size) in [
        (7.6, 2.95, 0.93),
        (9.1, 0.18, 1.02),
        (10.3, 3.48, 1.15),
        (11.4, -0.5, 1.62),
        (12.6, -0.92, 1.42),
        (13.7, -0.68, 1.2),
        (12.5, 4.65, 1.53),
        (13.55, 5.0, 1.29),
        (15.8, 6.15, 1.51),
    ] {
        tower_grass(&mut g, &mut bush_rng, grass_at(vec2(x, y)), size);
    }
    // Along the path's edges, so it frays into the grass.
    for (x, dy) in [
        (14.5, -2.6),
        (16.2, 2.9),
        (18.6, -2.8),
        (21.0, 3.4),
        (23.4, -3.4),
        (25.6, 3.8),
        (27.4, -2.2),
    ] {
        tower_grass(
            &mut g,
            &mut bush_rng,
            grass_at(vec2(x, door_y + 0.6 + (x - 13.6) * 0.12 + dy)),
            1.0,
        );
    }
    for _ in 0..42 {
        let a = bush_rng.range(0.0, TAU);
        let r = bush_rng.range(17.5, 25.7);
        let p = Vec2::from_angle(a) * r;
        if p.x < 9.0 || (p.y - (1.55 + (p.x - 10.8) * 0.13)).abs() > 2.0 {
            let size = bush_rng.range(0.65, 1.4);
            tower_grass(&mut g, &mut bush_rng, grass_at(p), size);
        }
    }
    // Short colonies cross the edge of the turf where the scree runs out.
    for (angle, distance, size) in [
        (-14.0_f32, 26.3, 1.2),
        (-19.0, 26.7, 1.1),
        (-27.0, 26.0, 1.4),
        (39.5, 26.3, 1.3),
        (45.0, 27.1, 1.12),
        (55.0, 26.4, 1.18),
        (108.0, 26.1, 1.24),
        (115.0, 26.5, 1.42),
        (-87.0, 25.7, 1.20),
        (-96.0, 25.2, 0.92),
    ] {
        tower_grass(
            &mut g,
            &mut bush_rng,
            grass_at(ring_spot(angle, distance)),
            size,
        );
    }
    // Broken runs of short grass hide the join with the surrounding turf.
    for (angle, distance) in [
        (-10., 24.7),
        (21., 24.6),
        (35., 25.8),
        (57., 25.6),
        (76., 24.5),
        (97., 25.9),
        (130., 25.4),
        (158., 25.5),
        (-161., 25.5),
        (-115., 25.7),
        (-67., 25.5),
        (-38., 25.5),
    ] {
        for i in -2..=2 {
            let at = ring_spot(
                angle + i as f32 * 2.45,
                distance + bush_rng.range(-0.9, 0.85),
            );
            let size = bush_rng.range(0.55, 1.03);
            tower_grass(&mut g, &mut bush_rng, grass_at(at), size);
        }
    }
    // On the plinth's shoulder, where the shaft steps in from it.
    let shoulder = TOWER_BASE.1 - 0.3;
    for (x, y) in [
        (shoulder, -6.6),
        (shoulder, -5.9),
        (3.6, shoulder),
        (3.0, shoulder),
        (-7.9, shoulder),
    ] {
        tower_grass(
            &mut g,
            &mut bush_rng,
            vec3(o.x + x, o.y + y, TOWER_BASE.3),
            0.9,
        );
    }
    RuinModel {
        geo: g,
        floating: tower_fragments(&mut wear),
        accent: Vec3::ZERO,
        halos,
        mist: Vec::new(),
        height: 0.0,
    }
}

/// The floating parts of the broken deck. A transverse fracture displaces the right
/// half of the larger slab. Its flat bed thickens towards a blunt, sheared heel.
fn tower_fragments(wear: &mut Rng) -> Vec<Floating> {
    let stone = Mat::Basalt;
    let across_view = Quat::from_rotation_z(std::f32::consts::FRAC_PI_4 * 3.0);
    let tip_to =
        |d: Vec2, a: f32| Quat::from_axis_angle(Vec3::Z.cross(d.normalize().extend(0.0)), a);
    let slab_at = vec3(-0.15, 3.26, 83.91);
    let mut piece = Geo::default();
    let mut sections = Vec::new();
    // Front to back on the flat bed, then back to front along the broken underside.
    // Below the low end a shear carries the whole heel out past the upper corners.
    for (i, [front, ridge, back, far, heel, near]) in [
        [
            vec3(-9.0, -7.4, 0.70),
            vec3(-9.1, -6.2, 0.92),
            vec3(-8.1, -3.4, 1.08),
            vec3(-7.6, -3.3, -1.20),
            vec3(-8.4, -4.9, -1.66),
            vec3(-8.8, -7.2, -1.62),
        ],
        [
            vec3(-7.7, -6.9, 1.32),
            vec3(-6.4, -3.8, 1.32),
            vec3(-3.8, 0.9, 1.32),
            vec3(-3.7, -0.1, -1.52),
            vec3(-5.3, -4.4, -2.20),
            vec3(-6.2, -5.7, -1.67),
        ],
        [
            vec3(1.8, -5.6, 1.32),
            vec3(0.7, 0.1, 1.32),
            vec3(-1.5, 3.4, 1.32),
            vec3(0.6, 2.2, -2.94),
            vec3(2.6, -3.4, -3.76),
            vec3(2.3, -6.3, -3.15),
        ],
        [
            vec3(3.1, -5.5, 1.00),
            vec3(2.6, 1.5, 1.06),
            vec3(0.7, 6.4, 1.06),
            vec3(3.4, 4.6, -3.45),
            vec3(5.7, -2.9, -4.38),
            vec3(5.3, -6.0, -3.98),
        ],
        [
            vec3(6.5, -5.8, 0.20),
            vec3(7.3, 1.0, 0.25),
            vec3(7.2, 4.8, 0.22),
            vec3(9.0, 1.5, -4.15),
            vec3(9.2, -2.7, -4.65),
            vec3(8.9, -5.2, -4.50),
        ],
    ]
    .into_iter()
    .enumerate()
    {
        let f = front
            + vec3(
                0.06,
                -[0.39, 0.62, 0.35, 0.82, 0.45][i],
                -[0.54, 0.78, 0.39, 0.99, 0.55][i],
            );
        let b = back + vec3(-0.07, 0.38, -0.55);
        let mut row = [front, ridge, back, b, far, heel, near, f];
        sections.push(row);
        if i == 2 {
            for (p, shift) in row
                .iter_mut()
                .zip([0.20, 0.34, 0.15, 0.08, 0.0, 0.0, 0.0, 0.10])
            {
                p.x += shift * 0.58;
                p.z -= shift;
            }
            sections.push(row);
        }
    }
    // A flake has broken off each long side. Its upper face catches the light while the
    // lower face turns under the slab. The two meet at a different height at each end.
    let shoulder = |row: &[Vec3; 8], front: bool| {
        let (hi, lo, side) = if front {
            (row[7], row[6], -1.0)
        } else {
            (row[3], row[4], 1.0)
        };
        let run = ((hi.x + 2.6) / 8.5).clamp(0.0, 1.0);
        let edge = (1.0 - (hi.x - 0.8).abs() / 7.0).max(0.0);
        hi.lerp(lo, 0.28 + 0.45 * run) + vec3(hi.x * 0.045, side * (0.32 + 0.70 * edge), 0.07)
    };
    piece.one_part(|g| {
        for (i, pair) in sections.windows(2).enumerate() {
            for (j, tone) in [1.10, 1.02, 1.16, 0.92, 0.71, 0.64, 0.88, 1.13]
                .into_iter()
                .enumerate()
            {
                let k = (j + 1) % 8;
                let q = [pair[0][j], pair[1][j], pair[1][k], pair[0][k]];
                let face = |g: &mut Geo, q: [Vec3; 4], shade: f32| {
                    let n = (q[2] - q[0]).cross(q[3] - q[1]).normalize_or_zero();
                    if n == Vec3::ZERO {
                        return;
                    }
                    let from = g.vertices.len();
                    fine_quad(g, stone, shade, n, q, |p| vec2(p.x, p.y + p.z), 1.3);
                    if (i == 1 || i == 2) && j < 3 {
                        tower_rim(g, from, q[1], q[2]);
                    } else if j == 0 || j == 7 || j == 2 {
                        tower_rim(g, from, q[0], q[1]);
                    }
                };
                if j == 3 || j == 6 {
                    let (a, b) = (shoulder(&pair[0], j == 6), shoulder(&pair[1], j == 6));
                    face(
                        g,
                        [q[0], q[1], b, a],
                        tone * if j == 6 { 0.94 } else { 1.12 },
                    );
                    face(
                        g,
                        [a, b, q[2], q[3]],
                        tone * if j == 6 { 1.12 } else { 0.94 },
                    );
                } else if (i == 3 && j == 0) || (i == 4 && j == 1) {
                    // The sloping end broke across its beds on two flat faces.
                    for (t, value) in [
                        ([q[0], q[1], q[2]], tone * 0.94),
                        ([q[0], q[2], q[3]], tone * 1.035),
                    ] {
                        let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                        let start = g.vertices.len();
                        cut_tri(g, stone, value, n, &t, cuts_for(std::iter::once(&t)));
                        if j == 0 {
                            tower_rim(g, start, q[0], q[1]);
                        }
                    }
                } else {
                    face(g, q, if i == 2 { 0.78 } else { tone });
                }
            }
        }
        // Split each broken end across its thickness, along the same facets as the sides.
        for (row, sign) in [(sections[0], -1.0), (sections[sections.len() - 1], 1.0)] {
            let a = shoulder(&row, true);
            let b = shoulder(&row, false);
            for t in [
                [row[0], row[1], a],
                [row[1], row[5], a],
                [a, row[5], row[6]],
                [row[0], a, row[7]],
                [row[1], row[2], b],
                [row[1], b, row[5]],
                [b, row[4], row[5]],
                [row[2], row[3], b],
            ] {
                let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                let n = n * (n.x * sign).signum();
                cut_tri(g, stone, 0.91 + 0.18 * n.z, n, &t, 2);
            }
        }
    });
    let [a, b] = [sections[2][0], sections[2][1]].map(|p| p.truncate());
    let lid = [
        sections[1][0],
        sections[2][0],
        sections[2][1],
        sections[1][1],
    ]
    .map(|p| p.truncate());
    joint_moss(
        &mut piece,
        wear,
        a.lerp(b, 0.12),
        a.lerp(b, 0.69),
        0.42,
        &lid,
        |_| sections[2][0].z,
    );
    for (side, t, size) in [
        (0, 0.12, 0.39),
        (0, 0.20, 0.22),
        (0, 0.81, 0.23),
        (1, 0.34, 0.33),
        (1, 0.47, 0.19),
    ] {
        let p = sections[2][side].lerp(sections[2][side + 1], t);
        tower_grass(&mut piece, wear, p - Vec3::Z * 0.04, size);
    }
    tilt(
        &mut piece,
        across_view * Quat::from_rotation_y(23_f32.to_radians()),
    );
    shift(&mut piece, slab_at);
    let mut chip = Geo::default();
    let chip_at = slab_at + across_view * vec3(6.70, -2.25, 7.95);
    // A splinter of the same slab, with a square torn end and a long feathered edge.
    let upper = [
        vec3(-2.35, -0.54, 0.20),
        vec3(-1.6, -1.38, 0.37),
        vec3(2.42, -1.12, 0.76),
        vec3(2.45, 0.86, 1.05),
        vec3(1.17, 1.28, 1.02),
        vec3(-2.4, 0.72, 0.30),
    ];
    let lower = [
        vec3(-2.4, -0.43, -0.33),
        vec3(-1.4, -1.32, -0.59),
        vec3(2.58, -0.98, -1.68),
        vec3(2.47, 0.70, -1.45),
        vec3(1.31, 1.15, -1.32),
        vec3(-2.2, 0.54, -0.47),
    ];
    lump(
        &mut chip,
        stone,
        1.08,
        &upper,
        &lower,
        &[vec3(-1.7, 0.37, 0.52), vec3(1.78, 0.55, 1.02)],
        &[vec3(-1.6, -0.1, -0.58), vec3(2.2, -0.12, -1.81)],
    );
    tilt(
        &mut chip,
        across_view * Quat::from_rotation_z(-0.09) * tip_to(vec2(1.0, -0.45), 0.12),
    );
    shift(&mut chip, chip_at);

    vec![
        Floating {
            geo: piece,
            pivot: slab_at,
            bob: (0.7, 7.0),
            turn: 0.03,
            phase: 0.0,
        },
        Floating {
            geo: chip,
            pivot: chip_at,
            bob: (0.5, 5.3),
            turn: -0.08,
            phase: 0.4,
        },
    ]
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

/// A low spray of fern fronds, with paired leaflets sweeping towards each tip.
fn ring_fern(g: &mut Geo, rng: &mut Rng, at: Vec3, size: f32) {
    g.one_part(|g| {
        let turn = rng.range(0.0, TAU);
        for i in 0..7 {
            let d = Vec2::from_angle(turn + i as f32 * 2.399 + rng.range(-0.2, 0.2));
            let side = d.perp().extend(0.0);
            let len = size * rng.range(0.96, 1.58);
            let high = size * rng.range(1.15, 1.72);
            let stem = |t: f32| at + (d * len * t).extend(high * t * (2.35 - 1.54 * t));
            let n = (-d * 0.28).extend(1.0).normalize();
            let start = g.vertices.len();
            for j in 0..4 {
                let t = j as f32 * 0.22;
                let (root, tip) = (stem(t), stem(t + 0.24));
                let width = len * (0.32 - 0.19 * t);
                for sign in [-1.0, 1.0] {
                    let outer = stem(t + 0.19) + side * (sign * width);
                    face_to(g, Mat::Shoot, 1.0, n, &[root, outer, tip]);
                }
            }
            face_to(
                g,
                Mat::Shoot,
                1.0,
                n,
                &[
                    stem(0.77) - side * len * 0.08,
                    stem(0.77) + side * len * 0.08,
                    stem(1.11),
                ],
            );
            let shade = rng.range(0.90, 1.05);
            for v in &mut g.vertices[start..] {
                let t = ((v.position.z - at.z) / high).clamp(0.0, 1.0);
                v.normal.w = super::Grain::GrassBlade as u8 as f32;
                let rgb = vec3(109.0, 122.0, 53.0).lerp(vec3(186.0, 180.0, 75.0), t) * shade;
                v.color[..3].copy_from_slice(&rgb.to_array().map(|c| c as u8));
            }
        }
    });
}

/// A short standing remnant with one low shelf broken off towards the path.
fn ring_stump(g: &mut Geo, size: Vec3) {
    let half = vec2(size.y, size.x) * 0.5;
    let base: Vec<_> = [
        (-0.84, -0.64),
        (-0.20, -1.02),
        (0.62, -0.92),
        (1.0, -0.39),
        (0.87, 0.30),
        (0.46, 0.96),
        (-0.37, 0.92),
        (-0.94, 0.47),
        (-0.98, -0.12),
    ]
    .into_iter()
    .map(|(x, y)| vec2(x, y) * half)
    .collect();
    // A broad, nearly level break above a low left shoulder. Cut both
    // shelves and the slant between them on the same pair of lines.
    let along = |p: Vec2| p.y - p.x * 0.26;
    let cuts = [-20.0, -2.9, -1.35, 20.0];
    let height = |p: Vec2| {
        let ledge = ((cuts[2] - along(p)) / (cuts[2] - cuts[1])).clamp(0.0, 1.0);
        size.z * 0.84 - 0.06 * p.x + 0.19 * p.y - 2.45 * ledge
    };
    // Two unequal shoulders chipped off its upper edge, and one stretch where the stone runs
    // down into the grass (by angle round it, so pieces cut from it agree along their seams).
    let bump = |p: Vec2, at: f32, wide: f32| {
        let d = (p.to_angle() - at.to_radians() + PI).rem_euclid(TAU) - PI;
        (1.0 - (d / wide.to_radians()).abs()).max(0.0).powf(0.7)
    };
    let chip = |p: Vec2| 2.3 * bump(p, 45.0, 40.0) + 1.1 * bump(p, -70.0, 30.0);
    let sunk = |p: Vec2| bump(p, -12.0, 30.0);
    let crown = |p: Vec2| (p * (0.78 - 0.05 * chip(p))).extend(height(p) - 0.4 * sunk(p));
    let shoulder = |p: Vec2| {
        let rough =
            0.22 * (p.to_angle() * 5.0 + 0.7).sin() + 0.14 * (p.to_angle() * 9.0 - 1.1).cos();
        let z = height(p) - 0.62 - rough - chip(p);
        (p * (0.88 - 0.05 * chip(p) + 0.08 * sunk(p)))
            .extend(z.min(height(p) - 0.3) * (1.0 - 0.75 * sunk(p)) - 0.4 * sunk(p))
    };
    g.one_part(|g| {
        for (i, band) in cuts.windows(2).enumerate() {
            let piece = clip(&clip(&base, |p| along(p) - band[0]), |p| band[1] - along(p));
            let mid = crown(piece.iter().sum::<Vec2>() / piece.len() as f32);
            for k in 0..piece.len() {
                let (a, b) = (piece[k], piece[(k + 1) % piece.len()]);
                let inside = band
                    .iter()
                    .any(|d| (along(a) - d).abs() < 0.001 && (along(b) - d).abs() < 0.001);
                if !inside {
                    for (q, shade) in [
                        (
                            [a.extend(-2.2), b.extend(-2.2), shoulder(b), shoulder(a)],
                            0.95,
                        ),
                        ([shoulder(a), shoulder(b), crown(b), crown(a)], 1.08),
                    ] {
                        let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or_zero();
                        face_to(g, Mat::Megalith, shade, n, &q);
                    }
                }
                let (pa, pb) = (crown(a), crown(b));
                let n = (pb - pa).cross(mid - pa).normalize_or_zero();
                face_to(
                    g,
                    Mat::Megalith,
                    if i % 2 == 0 { 1.02 } else { 0.97 },
                    n,
                    &[pa, pb, mid],
                );
            }
        }
        // Two small ochre colonies on the outward face.
        let (a, b) = (base[3], base[4]);
        let along_face = (b - a).extend(0.0).normalize();
        let bottom = a.lerp(b, 0.58).extend(-2.2);
        let rise = shoulder(a).lerp(shoulder(b), 0.58) - bottom;
        let n = along_face.cross(rise).normalize();
        for (h, offset, radius) in [(0.64, -0.34, 0.65), (0.78, 0.51, 0.44)] {
            let c = bottom + rise * h + along_face * offset + n * 0.065;
            let up = n.cross(along_face);
            let edge: Vec<_> = (0..20)
                .map(|k| {
                    let a = k as f32 * TAU / 20.0;
                    let lobe = (0.5 + (4.0 * a).cos()).clamp(0.0, 1.0);
                    c + (along_face * a.cos() + up * a.sin()) * radius * (0.63 + 0.45 * lobe)
                })
                .collect();
            let from = g.vertices.len();
            for k in 0..edge.len() {
                face_to(
                    g,
                    Mat::Lichen,
                    1.0,
                    n,
                    &[c, edge[k], edge[(k + 1) % edge.len()]],
                );
            }
            for v in &mut g.vertices[from..] {
                v.color[..3].copy_from_slice(&[189, 154, 68]);
                v.normal.w = super::Grain::GrassBlade as u8 as f32;
            }
        }
    });
}

/// The ruins' leaves from `from` on take the light softly, with no glossy highlight.
fn matte(g: &mut Geo, from: usize) {
    for v in &mut g.vertices[from..] {
        if v.normal.w != nature::WALK_LEAF {
            continue;
        }
        v.normal.w = super::Grain::MatteLeaf as u8 as f32;
        // Carry the warm light on the crown partway down each side.
        // Leave the bottom in shade so adjacent clumps still separate.
        if v.normal.z.abs() < 0.5 {
            for (c, sun) in v.color[..3].iter_mut().zip([239.0, 211.0, 78.0]) {
                *c = (*c as f32 + (sun - *c as f32) * 0.5 * v.uv.y) as u8;
            }
        }
    }
}

/// A heaped mound of the meadow's leaf cubes behind the ring: a high middle clump of large
/// cubes, a few lower ones round it of smaller cubes, each its own size and height, sunk well
/// into the ground (where the land falls away behind the ring they still meet it), and a couple
/// of small low clusters tucked in at its foot.
fn ring_mound(g: &mut Geo, rng: &mut Rng, at: Vec3, size: f32, tall: f32) {
    let from = g.vertices.len();
    let cube = rng.range(0.95, 1.23);
    clump_bush(
        g,
        rng,
        at - Vec3::Z * 0.9,
        size * 0.74,
        tall * 1.45,
        MEADOW,
        cube,
    );
    let turn = rng.range(0.0, TAU);
    for k in 0..3 {
        let d = Vec2::from_angle(turn + k as f32 * TAU / 3.0 + rng.range(-0.5, 0.5));
        let r = size * rng.range(0.40, 0.59);
        let c = at.truncate() + d * size * rng.range(0.52, 0.66);
        let cube = rng.range(0.62, 1.0);
        let sink = rng.range(1.1, 2.0);
        let high = tall * rng.range(0.85, 1.25) + sink / r * 0.5;
        clump_bush(g, rng, c.extend(at.z - sink), r, high, MEADOW, cube);
    }
    for k in 0..2 {
        let d = Vec2::from_angle(turn + PI / 3.0 + k as f32 * PI * 0.9 + rng.range(-0.3, 0.3));
        let r = size * rng.range(0.2, 0.28);
        let c = at.truncate() + d * size * rng.range(0.85, 1.0);
        clump_bush(g, rng, c.extend(at.z - 0.9), r, 0.95, MEADOW, 0.55);
    }
    matte(g, from);
}

/// A small low cluster of the meadow's leaf cubes tucked in at the foot of a stone.
fn ring_tuck(g: &mut Geo, rng: &mut Rng, at: Vec3, size: f32) {
    let from = g.vertices.len();
    let (tall, cube) = (rng.range(0.75, 0.95), rng.range(0.5, 0.62));
    clump_bush(g, rng, at - Vec3::Z * 0.5, size, tall, MEADOW, cube);
    matte(g, from);
}

/// Yellow tips above the darker grass at the foot of the stones.
fn golden_tuft(g: &mut Geo, rng: &mut Rng, at: Vec3, size: f32) {
    let from = g.vertices.len();
    tuft(g, rng, at - Vec3::Z * 0.1, size);
    for v in &mut g.vertices[from..] {
        let tip = ((v.position.z - at.z) / size).clamp(0.0, 1.0);
        let leaf = vec3(130., 139., 48.).lerp(vec3(222., 208., 89.), tip);
        v.color[..3].copy_from_slice(&leaf.to_array().map(|c| c as u8));
        v.normal.w = super::Grain::GrassBlade as u8 as f32;
    }
}

/// Tussocks scallop the edge of the lawn. A longer apron of turf at the gate
/// takes the path past both fallen stones before it runs into the surrounding meadow.
fn ring_lawn(g: &mut Geo) {
    let start = g.vertices.len();
    let grass = Mat::RingMeadow.rgb();
    yard(
        g,
        Mat::RingMeadow,
        Vec2::ZERO,
        &[(Vec2::ZERO, 44.3)],
        0.08,
        3.0,
        (grass, [148, 156, 72]),
    );
    let front = vec2(1.0, 1.0).normalize();
    for v in &mut g.vertices[start..] {
        let p = v.position.truncate();
        let outward = p.normalize_or_zero();
        let a = outward.to_angle();
        let rim = (p.length() / 44.0).min(1.0).powi(3);
        let scallop = 0.72 * (a * 31.0 + 1.3).sin() + 0.57 * (a * 19.0 - 0.5).sin();
        let facing = outward.dot(front).max(0.0);
        let advance =
            outward * ((scallop + 5.2 * facing) * rim) + front * (6.6 * rim * facing * facing);
        // Its rim runs out and down at a slant, so where the field falls away behind the ring
        // the lawn sinks into it along an uneven line rather than ending in a step.
        let skirt = ((0.08 - v.position.z) / DROP).clamp(0.0, 1.0);
        v.position += (advance + outward * 3.5 * skirt).extend(-2.0 * skirt);
        let across = front.perp();
        let lateral = v.position.truncate().dot(across);
        let beyond = (lateral.abs() - 37.5).max(0.0);
        v.position -= (across * lateral.signum() * (beyond - 8.0 * (1.0 - (-beyond / 8.0).exp())))
            .extend(0.0);
        v.uv = v.position.truncate();
    }
    // A few tufts along its back edge.
    let mut rng = Rng::new(0x5_7018);
    for k in 0..14 {
        let a = (front.to_angle() + PI) + (k as f32 / 13.0 - 0.5) * 3.4 + rng.range(-0.08, 0.08);
        let at = Vec2::from_angle(a) * (44.3 + rng.range(-1.6, 0.6));
        let size = rng.range(0.8, 1.5);
        golden_tuft(g, &mut rng, at.extend(0.1), size);
    }
}

/// Meadow: six craggy pale uprights in a wide ring on a lawn, taller than the trees, their
/// broad faces turned inwards and yellow lichen on them, two more fallen at the front where a
/// trodden path comes in to a low flat stone in the middle. Two capstones float over the back
/// uprights, each over the pair it once lay on, in soft crimson haze (no glowing seams on the
/// slabs; the vapour carries the accent). A hedge of leaf-cube bushes runs round the back. The middle is open.
fn stone_ring(ground: &dyn Fn(Vec2) -> f32) -> RuinModel {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x5_7013);
    let stone = Mat::Megalith;
    // Each cut off at the top by a plane tipped its own way.
    let cuts = [
        (30.0, 26.0),
        (200.0, 13.0),
        (115.0, 28.0),
        (300.0, 12.0),
        (245.0, 25.0),
        (62.0, 27.0),
    ];
    for (i, u) in RING.iter().enumerate() {
        let start = g.vertices.len();
        // Built on the +x axis (across the ring along x), then turned to its place. The lichen
        // goes on the face the painting's view sees: the outer one at the front, the inner one
        // at the back.
        let lean = vec2(rng.range(-1.2, 0.5), rng.range(-0.8, 0.8));
        let side = if (u.face - 45.0).to_radians().cos() > 0.0 {
            1.0
        } else {
            -1.0
        };
        // The stones at the gate narrow most towards the crown.
        // The stone at the front left narrows most towards its crown; the front right keeps a
        // broad, steeply sloping one.
        let top = if i == 4 {
            0.51
        } else if i == 5 {
            0.66
        } else if u.face == u.angle {
            0.64
        } else {
            0.61
        } * u.carve.taper;
        menhir(
            &mut g,
            &mut rng,
            stone,
            [1.0, 0.95, 1.03, 0.97][i % 4],
            (u.half, top),
            u.height,
            lean + u.carve.lean,
            cuts[i],
            u.lichen,
            side,
            Some(&u.carve),
        );
        pose(
            &mut g,
            start,
            Quat::from_rotation_z(u.face.to_radians()),
            u.spot().extend(0.0),
        );
    }
    // A fallen slab lies across the grass beside the foot of a snapped upright.
    for (k, &(angle, r, turn, size)) in FALLEN.iter().enumerate() {
        let start = g.vertices.len();
        if k == 0 {
            // Laid over from standing, onto its side (its broad face up), a little tipped.
            menhir(
                &mut g,
                &mut rng,
                Mat::MossyMegalith,
                0.90,
                (vec2(size.z * 0.5, size.y * 0.5), 0.94),
                size.x - 3.0,
                vec2(0.0, 0.3),
                (195.0, 24.0),
                &[(0.33, -0.07)],
                -1.0,
                None,
            );
            let q = Quat::from_rotation_x(0.06) * Quat::from_rotation_y(FRAC_PI_2 + 0.105);
            pose(
                &mut g,
                start,
                q,
                vec3(-(size.x - 6.0) * 0.5, 0.0, size.z * 0.5 - 1.0),
            );
            pose(
                &mut g,
                start,
                Quat::from_rotation_z((angle + turn + 90.0).to_radians()),
                ring_spot(angle, r).extend(0.0),
            );
        } else {
            ring_stump(&mut g, size);
            // Settled askew, its front left corner deeper in the grass than its back.
            pose(
                &mut g,
                start,
                Quat::from_rotation_x(-0.09) * Quat::from_rotation_y(0.06),
                vec3(0.0, 0.0, -0.45),
            );
            pose(
                &mut g,
                start,
                Quat::from_rotation_z((angle + turn).to_radians()),
                ring_spot(angle, r).extend(0.0),
            );
        }
    }
    // The low flat stone in the middle, a little back, long across the painting's view, grass
    // growing over it; the path to it from the front.
    let across = vec2(-1.0, 1.0).normalize();
    let toward = vec2(1.0, 1.0).normalize();
    let plinth_at = vec2(-2.9, -2.6);
    // One irregular slab, partly sunk in the clearing: its broken edge stands well proud along
    // some stretches and lies nearly level with the turf along others, each stretch broken
    // again between its corners, and its near side, towards the path, broken back in a few
    // deeper chipped faces that show from the approach.
    // How far towards the path a point lies, 0..1.
    let near = |p: Vec3| (((p.truncate() - plinth_at).dot(toward) - 2.0) / 4.0).clamp(0.0, 1.0);
    let corners = [
        (14.0, 0.5, 1.2),
        (9.7, -5.5, 0.3),
        (3.0, -6.6, 1.0),
        (-5.4, -5.0, -0.3),
        (-8.4, -5.6, 0.9),
        (-13.5, -1.2, 0.2),
        (-11.0, 3.1, -0.5),
        (-6.0, 6.8, 1.5),
        (-0.1, 5.4, 0.8),
        (3.4, 6.5, 0.0),
        (9.5, 5.4, 1.2),
    ];
    let plinth: Vec<Vec3> = (0..corners.len() * 2)
        .map(|i| {
            let ((a, d, z), (a2, d2, z2)) = (corners[i / 2], corners[(i / 2 + 1) % corners.len()]);
            let (a, d, z) = if i % 2 == 0 {
                (a, d, z)
            } else {
                let out = 0.94 + 0.14 * hash01(i as u32 * 61 + 7);
                (
                    (a + a2) * 0.5 * out,
                    (d + d2) * 0.5 * out,
                    (z + z2) * 0.5 + 0.9 * (hash01(i as u32 * 37 + 5) - 0.5),
                )
            };
            // (standing higher towards the path, so its broken near side shows)
            let at = (plinth_at + across * a + toward * d).extend(0.0);
            at + Vec3::Z * (1.05 + 0.85 * z + a * 0.01 + 0.012 * d + 0.7 * near(at))
        })
        .collect();
    // Its broken edge a chamfer of its own depth and slope at every corner, deepest on the near
    // side; never steep enough (nor the face under it tucked in so sharply) that the ink round
    // it shows through as a seam.
    let rim: Vec<_> = plinth
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (h, n) = (hash01(i as u32 * 97 + 13), near(*p));
            (plinth_at + (p.truncate() - plinth_at) * (1.03 + 0.025 * h + 0.03 * n))
                .extend((p.z - 0.36 - 0.3 * h * (0.4 + n)).max(0.35).min(p.z - 0.15))
        })
        .collect();
    let foot: Vec<_> = plinth
        .iter()
        .map(|p| (plinth_at + (p.truncate() - plinth_at) * 1.02).extend(-1.0))
        .collect();
    let start = g.vertices.len();
    layered_lump(
        &mut g,
        stone,
        1.0,
        &[&plinth, &rim, &foot],
        &[
            (plinth_at - across * 2.0).extend(2.3),
            (plinth_at + across * 4.0).extend(2.38),
        ],
        &[plinth_at.extend(-1.0)],
        true,
        |band, i| {
            (
                stone,
                if band == 0 {
                    0.97
                } else {
                    0.8 + 0.12 * hash01(i as u32 * 71 + band as u32 * 11)
                },
            )
        },
    );
    // Pick points inside the crown triangles so the shoots sit on the chipped surface.
    let beds: Vec<_> = g.vertices[start..]
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|t| t[0].normal.z > 0.8 && t.iter().all(|v| v.position.z > 0.6))
        .map(|t| [t[0].position, t[1].position, t[2].position])
        .collect();
    for (i, [a, b, c]) in beds.into_iter().enumerate() {
        if i % 4 == 2 {
            continue;
        }
        let count = if i % 3 == 0 { 5 } else { 2 };
        for j in 0..count {
            let at = a
                .lerp(b, 0.51 + j as f32 * 0.075)
                .lerp(c, rng.range(0.28, 0.64));
            let size = rng.range(0.76, 1.71);
            golden_tuft(&mut g, &mut rng, at, size);
        }
    }
    // A mat of turf grown over the dais: one ragged piece, spilling over the edge and down onto
    // the lawn along several stretches at the sides and back, and drawn back along the others
    // and from the near side, where the slab's top and broken edge show.
    let ridge = 2.35;
    let edge: Vec<Vec3> = (0..plinth.len() * 3)
        .map(|i| plinth[i / 3].lerp(plinth[(i / 3 + 1) % plinth.len()], (i % 3) as f32 / 3.0))
        .collect();
    let count = edge.len() as f32;
    let mat: Vec<Vec3> = edge
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let a = i as f32 / count * TAU;
            let reach = 0.84
                + 0.17 * (a + 2.0).sin()
                + 0.13 * (a * 3.0 + 0.4).sin()
                + 0.05 * (a * 7.0 + 2.4).sin()
                + if i % 2 == 0 { 0.03 } else { -0.03 };
            let k = ((reach + rng.range(-0.02, 0.02)) * (1.0 - 0.3 * near(*p))).min(1.03);
            (plinth_at + (p.truncate() - plinth_at) * k)
                .extend(p.z * k.min(1.0) + ridge * (1.0 - k.min(1.0)) + 0.32)
        })
        .collect();
    // Where it reaches the edge it spills over and hangs down the chamfer.
    let skirt: Vec<Vec3> = edge
        .iter()
        .zip(&mat)
        .map(|(p, m)| {
            let k = (m.truncate() - plinth_at).length() / (p.truncate() - plinth_at).length();
            let spill = ((k - 0.95) / 0.08).clamp(0.0, 1.0);
            let k = k + 0.035 + 0.08 * spill;
            // Down onto the lawn round it, where it spills.
            let z = p.z * k.min(1.0) + ridge * (1.0 - k.min(1.0)) - 0.06;
            (plinth_at + (p.truncate() - plinth_at) * k).extend(z + (0.12 - z) * spill)
        })
        .collect();
    // The lawn's own grass, so it reads as the meadow grown up over the stone; its grain taken
    // from well off the path, which the lawn draws through the middle.
    let from = g.vertices.len();
    lump_rings(
        &mut g,
        Mat::RingMeadow,
        1.0,
        &[&mat, &skirt],
        &[plinth_at.extend(ridge + 0.45)],
        &[plinth_at.extend(ridge - 1.0)],
    );
    for v in &mut g.vertices[from..] {
        v.uv = v.position.truncate() + across * 30.0;
    }
    for (k, p) in mat.iter().enumerate().filter(|(k, _)| k % 2 == 0) {
        let at = plinth_at
            .extend(ridge + 0.32)
            .lerp(*p, rng.range(0.4, 0.92));
        let size = rng.range(0.7, 1.3) + if k % 3 == 0 { 0.4 } else { 0.0 };
        golden_tuft(&mut g, &mut rng, at, size);
    }
    ring_lawn(&mut g);
    // Tall domes stand in the shelter of the rear stones. Their lower neighbours
    // sit alternately in front and behind, with openings onto the stone at its foot.
    let mut bush_rng = Rng::new(0x5_7014);
    let back = [
        (115.0, 39.3, 4.5, 0.56),
        (146.0, 40.4, 6.6, 0.76),
        (182.0, 39.4, 6.1, 0.78),
        (219.0, 40.8, 6.0, 0.72),
        (257.0, 41.0, 6.8, 0.88),
        (299.0, 39.4, 6.8, 0.72),
        (331.0, 40.1, 5.0, 0.63),
    ];
    for (angle, r, size, tall) in back {
        ring_mound(
            &mut g,
            &mut bush_rng,
            ring_spot(angle, r).extend(-0.85),
            size,
            tall,
        );
    }
    // Smaller offshoots run out into the gaps between them.
    let mut shoot_rng = Rng::new(0x5_7017);
    for pair in back.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        for t in [0.38, 0.62] {
            let angle = a.0 + (b.0 - a.0) * (t + shoot_rng.range(-0.06, 0.06));
            let r = a.1 + (b.1 - a.1) * t + shoot_rng.range(-1.5, 2.0);
            let size = shoot_rng.range(1.5, 2.7);
            ring_tuck(
                &mut g,
                &mut shoot_rng,
                ring_spot(angle, r).extend(-0.2),
                size,
            );
        }
    }
    for (angle, r, size, tall) in [
        (3.5, 43.1, 2.5, 0.55),
        (11.0, 42.0, 3.2, 0.52),
        (72.0, 41.0, 2.6, 0.56),
        (78.0, 43.0, 2.9, 0.58),
        (105.0, 43.5, 4.3, 0.73),
        (132.0, 38.3, 4.7, 0.67),
        (218.5, 31.7, 3.85, 0.64),
        (193.0, 36.3, 6.4, 0.92),
        (246.0, 37.2, 6.2, 0.85),
        (269.0, 40.6, 6.1, 0.88),
        (314.0, 37.7, 4.8, 0.72),
        (340.0, 42.5, 3.55, 0.65),
    ] {
        if size > 4.5 {
            ring_mound(
                &mut g,
                &mut bush_rng,
                ring_spot(angle, r).extend(-0.42),
                size * 0.9,
                tall,
            );
        } else if angle < 85.0 {
            // Keep foreground entrance shrubs built from smaller cubes so they read as foliage clumps up close.
            let from = g.vertices.len();
            clump_bush(
                &mut g,
                &mut bush_rng,
                ring_spot(angle, r).extend(-0.15),
                size * 0.86,
                0.78,
                MEADOW,
                0.58,
            );
            matte(&mut g, from);
        } else {
            let from = g.vertices.len();
            clump_bush(
                &mut g,
                &mut bush_rng,
                ring_spot(angle, r).extend(-0.42),
                size,
                tall,
                MEADOW,
                1.09,
            );
            matte(&mut g, from);
        }
    }
    // Small clusters tucked in at the outer foot of each upright.
    let mut tuck_rng = Rng::new(0x5_7016);
    for u in &RING {
        let out = u.spot().normalize();
        for side in [-1.0, 1.0] {
            let along = out.perp() * side * u.half.y * tuck_rng.range(0.4, 0.8);
            let at = u.spot() + out * (u.half.x + tuck_rng.range(0.3, 1.0)) + along;
            let size = tuck_rng.range(1.2, 1.9);
            ring_tuck(&mut g, &mut tuck_rng, at.extend(0.0), size);
        }
    }
    for u in &RING {
        let turn = Vec2::from_angle(u.face.to_radians());
        for (x, y, size) in [(-0.83, 1.04, 2.1), (0.67, -1.05, 2.22), (1.10, -0.16, 1.88)] {
            let at = u.spot() + turn.rotate(vec2(x, y) * u.half);
            ring_fern(&mut g, &mut bush_rng, at.extend(0.05), size);
        }
    }
    for (angle, distance, size) in [
        (174.5, 36.0, 2.3),
        (199.0, 39.7, 2.5),
        (244.0, 36.8, 2.3),
        (274.0, 41.4, 2.25),
        (290.0, 40.4, 2.45),
    ] {
        ring_fern(
            &mut g,
            &mut bush_rng,
            ring_spot(angle, distance).extend(0.14),
            size,
        );
    }
    for (a, d, size) in [
        (-24.4, 35.4, 2.2),
        (-22.2, 39.9, 1.8),
        (-9.0, 42.0, 1.5),
        (5.9, 36.8, 1.9),
        (12.6, 43.0, 1.6),
        (19.1, 34.0, 1.65),
        (-11.6, 2.1, 1.5),
        (9.3, -6.2, 1.15),
        (-6.3, 21.0, 1.04),
        (5.2, 14.7, 0.97),
        (-8.1, 25.0, 0.90),
        (8.5, 28.5, 1.1),
        (12.7, 37.3, 1.0),
        (-17.0, 41.4, 1.2),
        (17.1, 42.5, 1.12),
        (-13.6, 8.0, 0.86),
    ] {
        ring_fern(
            &mut g,
            &mut bush_rng,
            (across * a + toward * d).extend(0.05),
            size,
        );
    }

    // Low banks of grass follow the broken stones. Leave the worn centre
    // of the approach clear and let the banks peter out towards the path.
    let mut grass = Rng::new(0x5_7019);
    for (x, y, size) in [
        (-22.0, 39.5, 2.4),
        (-16.0, 42.2, 2.0),
        (-10.0, 43.7, 2.15),
        (-7.6, 40.2, 1.55),
        (6.2, 38.0, 2.0),
        (10.3, 41.8, 2.9),
        (15.8, 40.9, 2.2),
        (19.8, 37.5, 2.3),
        (-26.0, 27.0, 2.3),
        (25.5, 25.0, 2.4),
        (-12.0, 1.0, 1.6),
        (11.4, -0.5, 1.7),
    ] {
        let root = across * x + toward * y;
        for i in -2..=2 {
            let at = root + across * (i as f32 * size * 0.49) + toward * grass.range(-0.75, 0.75);
            let height = size * grass.range(0.85, 1.24) * (1.0 - 0.19 * (i as f32).abs());
            // The meadow can rise above the lawn at the entrance.
            golden_tuft(&mut g, &mut grass, at.extend(ground(at).max(0.08)), height);
        }
    }

    // The capstones, each floating over the pair of uprights it lay on, 5 clear of the taller.
    let mut floating = Vec::new();
    let mut mist = Vec::new();
    // (pair, length, depth, thickness, tip up at +x in radians, how far it hangs below the
    // usual height). The large one tips down to its lower inner support and hangs lower, so a
    // like narrow strip of air shows over both. The small one hangs a little lower and tips up
    // only very slightly at its near right end, so a like clear strip of air shows over both
    // its supports from the front, from behind and from high above.
    let caps = [
        (
            (0usize, 1usize),
            36.0f32,
            14.0f32,
            11.0f32,
            -0.11f32,
            2.6f32,
        ),
        ((2, 3), 30.0, 10.0, 7.5, 0.025, 0.55),
    ];
    for (k, (pair, len, depth, thick, tip, sink)) in caps.into_iter().enumerate() {
        let (a, b) = (&RING[pair.0], &RING[pair.1]);
        let mid = (a.spot() + b.spot()) * 0.5;
        // Along the pair, its +x end on the painting's right, so its front (-y) faces the
        // painting's camera; level, but the small one tipped up a little at its near end, so
        // it spans the pair with an open gap over either.
        let along = (b.spot() - a.spot()).normalize();
        let along = if along.dot(vec2(-1.0, 1.0)) < 0.0 {
            -along
        } else {
            along
        };
        let z = a.height.max(b.height) + 5.0 + thick * 0.5 - sink;
        let mut piece = Geo::default();
        let mut prng = Rng::new(0xca9 + k as u64);
        capstone(&mut piece, &mut prng, (len, depth, thick), k == 1);
        // The small one turned a little off the line of its pair, its near right end back, so
        // from the front it hangs less steeply across the view.
        let yaw = if k == 1 { 0.15 } else { 0.0 };
        let turn = Quat::from_rotation_z(along.to_angle() + yaw);
        tilt(&mut piece, turn * Quat::from_rotation_y(-tip));
        let pivot = mid.extend(z);
        // The large one's shallower belly sits that much lower round its pivot, so the gap over
        // its supports and the vapour round it stay where they were.
        shift(&mut piece, pivot - Vec3::Z * if k == 0 { 1.3 } else { 0.0 });
        floating.push(Floating {
            geo: piece,
            pivot,
            bob: (0.6, 8.0 + k as f32 * 1.7),
            turn: if k == 0 { 0.02 } else { -0.025 },
            phase: k as f32 * 0.45,
        });
        // Crimson vapour wrapping it and rising off it in a column that leans over to the
        // painting's right in a curl, as the vapour concept paints it.
        let at = pivot + Vec3::Z * thick * 0.55;
        let lean = vec3(-1.0, 1.0, 0.0).normalize();
        mist.push(Mist {
            at,
            follow: Some(k),
            along: turn * Vec3::X,
            lean,
            sink: (Vec3::ZERO, 0.0),
            tune: "stone-ring.vapour",
            scale: [1.0, 0.97][k],
            pace: [1.0, 1.14][k],
            shell: vec3(len, depth, thick) * 0.5,
            source: MistSource::Capstone,
        });
    }

    RuinModel {
        geo: g,
        floating,
        accent: Vec3::ZERO,
        halos: Vec::new(),
        mist,
        height: 0.0,
    }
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
const QUAY_HIGH: f32 = 5.2;
/// How far towards the painting's left of the node the harbour light's pillars stand.
const HARBOUR_LEFT: f32 = 0.85;
/// How far back of the node the harbour light's pillars stand, across the pair.
const HARBOUR_BACK: f32 = 5.0;
/// Where the pillars' copper bands start.
const HARBOUR_BAND: f32 = 27.0;
/// Where the pillars' lowest course ends, a little under the quay's top.
const HARBOUR_FOOT: f32 = 4.4;

/// A faceted gem round the origin, `r` across: a truncated icosahedron of thirty-two small
/// facets, so its outline runs round, a few of them a shade darker (sunk towards mahogany when
/// `deepen`) and a few of the edges between them catching the glow.
fn gem(g: &mut Geo, mat: Mat, r: f32, deepen: bool) {
    // The icosahedron's twelve corners, and its twenty faces' middles (a dodecahedron's
    // corners); cut each corner off a third of the way along its edges, and the twelve
    // become five-sided facets and the twenty six-sided.
    let phi = (1.0 + 5f32.sqrt()) * 0.5;
    let mut ico = Vec::new();
    for a in [-1.0, 1.0] {
        for b in [-1.0, 1.0] {
            ico.extend(
                [
                    vec3(0.0, a * phi, b),
                    vec3(a, 0.0, b * phi),
                    vec3(a * phi, b, 0.0),
                ]
                .map(|n| n.normalize()),
            );
        }
    }
    let mut normals = ico.clone();
    for x in [-1.0, 1.0] {
        for y in [-1.0, 1.0] {
            for z in [-1.0, 1.0] {
                normals.push(vec3(x, y, z).normalize());
            }
        }
    }
    for a in [-1.0, 1.0] {
        for b in [-1.0, 1.0] {
            normals.extend(
                [
                    vec3(0.0, a / phi, b * phi),
                    vec3(a / phi, b * phi, 0.0),
                    vec3(a * phi, 0.0, b / phi),
                ]
                .map(|n| n.normalize()),
            );
        }
    }
    let mut corners = Vec::new();
    for &a in &ico {
        for &b in &ico {
            if a != b && a.dot(b) > 0.4 {
                corners.push((a * 2.0 + b).normalize() * r);
            }
        }
    }
    // Emissive faces carry their own light. Leave headroom for the repeat:
    // the palette swap multiplies the blue channel by more than eight.
    let full = Vec3::from_array(mat.rgb().map(f32::from));
    let glow = if deepen {
        vec3(255., 166., 42.)
    } else {
        vec3(255., 155., 52.)
    };
    let lit = Quat::from_rotation_x(-0.35) * vec3(0.28, 1.13, 1.2).normalize();
    let bright = |a: Vec3, b: Vec3| {
        let m = (a + b).normalize();
        let seed = ((m.x * 97.0).round() as i32 * 31
            + (m.y * 97.0).round() as i32 * 17
            + (m.z * 97.0).round() as i32) as u32;
        if m.dot(lit) > 0.74 || hash01(seed.wrapping_mul(2654435761)) < 0.06 {
            1.0
        } else {
            0.0
        }
    };
    g.one_part(|g| {
        for (i, &n) in normals.iter().enumerate() {
            let top = corners.iter().map(|c| c.dot(n)).fold(f32::MIN, f32::max);
            let mut ring: Vec<Vec3> = corners
                .iter()
                .copied()
                .filter(|c| c.dot(n) > top - r * 0.01)
                .collect();
            let (e, f) = (
                n.any_orthonormal_vector(),
                n.cross(n.any_orthonormal_vector()),
            );
            ring.sort_by(|a, b| {
                a.dot(f)
                    .atan2(a.dot(e))
                    .total_cmp(&b.dot(f).atan2(b.dot(e)))
            });
            // Each corner stood a little in or out, the same for every facet round it, so the
            // facets are cut unevenly and the outline runs round without a regular pattern (it
            // lights nothing, so its facets needn't lie flat).
            let ring: Vec<Vec3> = ring
                .into_iter()
                .map(|c| {
                    c * (0.93
                        + 0.14
                            * hash01(
                                corners.iter().position(|&k| k == c).unwrap_or(0) as u32 * 0x9E37
                                    + 5,
                            ))
                })
                .collect();
            let mid = ring.iter().copied().sum::<Vec3>() / ring.len() as f32;
            let inner: Vec<Vec3> = ring.iter().map(|&c| mid.lerp(c, 0.65)).collect();
            let paint = |g: &mut Geo, pts: &[Vec3], tones: &[Vec3]| {
                let from = g.vertices.len();
                face_to(g, mat, 1.0, n, pts);
                for v in &mut g.vertices[from..] {
                    let k = pts.iter().position(|p| *p == v.position).unwrap_or(0);
                    let c = tones[k];
                    v.color[..3].copy_from_slice(
                        &[c.x, c.y, c.z].map(|c| c.round().clamp(0.0, 255.0) as u8),
                    );
                }
            };
            // Broad dark facets separate the hot ones. A few edges catch
            // the light across both adjoining faces as the crystal turns.
            let toward = (n.dot(lit) + 0.12).clamp(0.0, 1.0);
            let value = hash01(i as u32 * 0x2F6B + 3);
            let gleam = hash01(i as u32 * 0x51ED + 7).powi(3);
            let depth = 0.43 + 0.34 * value + 0.18 * toward;
            let warm = if deepen {
                vec3(104., 30., 5.).lerp(full, value) * depth + vec3(89., 48., 5.) * gleam
            } else {
                full * (0.12 + 0.76 * depth) + vec3(30., 23., 5.) * gleam
            };
            let rim = warm * if deepen { 0.72 } else { 0.86 };
            let heart = warm.lerp(glow, (0.06 + 0.31 * toward + 0.61 * gleam).min(1.0));
            for k in 0..ring.len() {
                let j = (k + 1) % ring.len();
                let glint = (0.64 + 0.35 * gleam) * bright(ring[k], ring[j]);
                let edge = rim.lerp(glow, glint);
                paint(
                    g,
                    &[ring[k], ring[j], inner[j], inner[k]],
                    &[edge, edge, warm, warm],
                );
                paint(g, &[mid, inner[k], inner[j]], &[heart, warm, warm]);
            }
        }
    });
}

/// The harbour light's quay courses, lower and upper: how far each is set back from the water
/// face, its foot and its top.
const QUAY_COURSES: [(f32, f32, f32); 2] = [
    (0.0, -6.0, QUAY_HIGH * 0.5),
    (0.85, QUAY_HIGH * 0.5 - 0.7, QUAY_HIGH),
];
/// The quay's wet line: how high the lake has darkened its stone.
const QUAY_WET: f32 = 0.85;

/// Where the harbour light's long quay arm is broken (along it from its far end), leaving a
/// pocket of water round the left pillar's corner.
const QUAY_POCKET: (f32, f32) = (8.6, 15.2);

/// The harbour light's stone, a little deeper and cooler than plain sandstone: the painting's
/// warm sandstone, holding its colour where the sun lights it, its shadows taupe.
const HARBOUR_WARM: Vec3 = vec3(0.887, 0.902, 0.888);
/// Plain sandstone so tinted, at full shade.
const HARBOUR_WARM_RGB: Vec3 = vec3(190.0, 164.0, 131.0);
/// Moss on the harbour light's stone and posts, at full shade.
const HARBOUR_MOSS: Vec3 = vec3(122.0, 124.0, 50.0);
/// A muted damp green, staining the feet of the pillars from the sand.
const HARBOUR_DAMP: Vec3 = vec3(128.0, 138.0, 66.0);

/// Weathering over the harbour light's stone from `from` on: the edges bevelled up to the sky
/// worn a little paler, and the undersides of the joints, which the sky's shade sinks nearly
/// black, lifted back towards stone.
fn harbour_wear(g: &mut Geo, from: usize) {
    for v in g.vertices[from..]
        .iter_mut()
        .filter(|v| v.normal.w as i32 == super::Grain::Stone as i32)
    {
        let n = v.normal.truncate().normalize_or_zero();
        let k = if n.z < -0.2 {
            1.25
        } else if n.z > 0.25 && n.z < 0.92 {
            1.07
        } else {
            1.0
        };
        for c in &mut v.color[..3] {
            *c = (*c as f32 * k).round().min(255.0) as u8;
        }
    }
}

/// The harbour light's stone from `from` on, lit as it stands: the bevels and edges
/// turned square to the sun lowered a little, each stone by its own amount, so no near-white
/// band runs round them; and the faces turned from it given each stone's own warm sandstone,
/// from a deeper orange to a paler cream, so its shaded side never goes one flat brown. Over
/// that, every facet turned up to the light worn its own way, some a little darker or greyer
/// and some warmer. The crown already varies by stone: keep its curved
/// faces free of random changes where the loft is subdivided.
fn harbour_finish(vertices: &mut [Vertex]) {
    let sun = super::SUN.normalize();
    // Each facet a run of corners sharing its normal and stone.
    let mut i = 0;
    while i < vertices.len() {
        let (n, part) = (vertices[i].normal, vertices[i].color[3]);
        let along = n.truncate().normalize_or_zero();
        let apart = |m: Vec4| m.truncate().normalize_or_zero().dot(along) < 0.999 || m.w != n.w;
        let end = (i + 1..vertices.len())
            .find(|&j| apart(vertices[j].normal) || vertices[j].color[3] != part)
            .unwrap_or(vertices.len());
        if n.w as i32 == super::Grain::Stone as i32 {
            let lit = n.truncate().normalize_or_zero().dot(sun);
            let up = ((lit - 0.55) / 0.25).clamp(0.0, 1.0);
            // Worn by its stone and its facing, so a face laid in two runs wears as one.
            let q = along * 32.0;
            let key = (part as u32)
                .wrapping_mul(0x9E37)
                .wrapping_add((q.x.round() as i32 as u32).wrapping_mul(0x2F6B))
                .wrapping_add((q.y.round() as i32 as u32).wrapping_mul(0x6A09))
                .wrapping_add((q.z.round() as i32 as u32).wrapping_mul(0x1F35));
            let (h, h2) = (
                hash01(key.wrapping_mul(0x2F6B).wrapping_add(13)),
                hash01(key.wrapping_mul(0x6A09).wrapping_add(29)),
            );
            let k = vec3(1.0 + 0.05 * (h2 - 0.5), 1.0, 1.0 - 0.08 * (h2 - 0.5)) * (0.97 - 0.09 * h);
            for v in &mut vertices[i..end] {
                for c in 0..3 {
                    v.color[c] = (v.color[c] as f32 * (1.0 + (k[c] - 1.0) * up))
                        .round()
                        .clamp(0.0, 255.0) as u8;
                }
            }
        }
        i = end;
    }
    harbour_tone(vertices);
}

/// Tone down glare and warm the shade by stone, including on the curved crown.
fn harbour_tone(vertices: &mut [Vertex]) {
    let sun = super::SUN.normalize();
    for v in vertices
        .iter_mut()
        .filter(|v| v.normal.w as i32 == super::Grain::Stone as i32)
    {
        let lit = v.normal.truncate().normalize_or_zero().dot(sun);
        let part = v.color[3] as u32;
        let (h, h2) = (
            hash01(part.wrapping_mul(0x9E37) + 11),
            hash01(part.wrapping_mul(0x85EB) + 3),
        );
        let glare = ((lit - 0.84) / 0.1).clamp(0.0, 1.0) * (0.11 + 0.08 * h);
        let away = ((0.2 - lit) / 0.5).clamp(0.0, 1.0);
        let warm = vec3(1.07, 1.06, 1.0).lerp(vec3(1.05, 1.11, 1.12), h2) * (0.98 + 0.09 * h);
        let k = Vec3::splat(1.0 - glare) * Vec3::ONE.lerp(warm, away);
        for c in 0..3 {
            v.color[c] = (v.color[c] as f32 * k[c]).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Every corner from `from` on, its colour multiplied channel by channel by `k`.
fn harbour_tint(g: &mut Geo, from: usize, k: Vec3) {
    for v in &mut g.vertices[from..] {
        for c in 0..3 {
            v.color[c] = (v.color[c] as f32 * k[c]).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Moss over everything from `from` on (whose colour at full shade is `base`), thick at `z0`
/// and gone by about `z1`, its upper edge streaked, at most `most` of the way to
/// [`HARBOUR_MOSS`]; each face keeps its shade.
fn harbour_moss(g: &mut Geo, from: usize, base: Vec3, z: (f32, f32), most: f32, seed: f32) {
    harbour_moss_to(g, from, base, z, most, seed, HARBOUR_MOSS, |_| 1.0);
}

/// [`harbour_moss`], towards `moss`, only as thick as `wet` says on a face turned the way
/// of its normal (0..1).
#[allow(clippy::too_many_arguments)]
fn harbour_moss_to(
    g: &mut Geo,
    from: usize,
    base: Vec3,
    (z0, z1): (f32, f32),
    most: f32,
    seed: f32,
    moss: Vec3,
    wet: impl Fn(Vec3) -> f32,
) {
    let to = moss / base;
    for v in &mut g.vertices[from..] {
        let p = v.position;
        let streak =
            (p.x * 1.3 + p.y * 0.9 + seed).sin() * (p.x * 0.45 - p.y * 1.1 + seed * 2.0).cos();
        let top = z1 + (z1 - z0) * 0.35 * streak;
        let f =
            ((top - p.z) / (top - z0)).clamp(0.0, 1.0).powf(0.7) * most * wet(v.normal.truncate());
        for c in 0..3 {
            v.color[c] = (v.color[c] as f32 * (1.0 + (to[c] - 1.0) * f))
                .round()
                .clamp(0.0, 255.0) as u8;
        }
    }
}

/// A stone of the harbour light built up through `rings` from its foot, each (centre, half
/// size, height, how far its plane tips a unit along x and y, corner chamfer), so it can splay,
/// bevel and pillow; capped top and bottom, its sides cut into cells about `cell` across. Each
/// upright corner is chipped back by its own share of the chamfer, the same all the way up, so
/// no two stones are cut alike. One part.
fn harbour_block(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    rings: &[(Vec2, Vec2, f32, Vec2, f32)],
    cell: f32,
) {
    let (c0, _, z0, _, _) = rings[0];
    harbour_block_cut(
        g,
        mat,
        shade,
        rings,
        cell,
        ((c0.x * 7.3 + c0.y * 13.1 + z0 * 3.7) * 100.0) as i32 as u32,
        false,
    );
}

/// [`harbour_block`], its corners chipped as `seed` says, so stones laid one on another can
/// share their corners' cuts and stand in line across the joint.
fn harbour_block_cut(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    rings: &[(Vec2, Vec2, f32, Vec2, f32)],
    cell: f32,
    seed: u32,
    shaft: bool,
) {
    let chip: [f32; 4] = std::array::from_fn(|i| 0.55 + hash01(seed.wrapping_add(i as u32 * 7919)));
    let outline = |c: Vec2, half: Vec2, ch: f32| -> [Vec2; 8] {
        let k = |i: usize| half.min_element() * ch * chip[i];
        let (lo, hi) = (c - half, c + half);
        [
            vec2(lo.x + k(0), lo.y),
            vec2(hi.x - k(1), lo.y),
            vec2(hi.x, lo.y + k(1)),
            vec2(hi.x, hi.y - k(2)),
            vec2(hi.x - k(2), hi.y),
            vec2(lo.x + k(3), hi.y),
            vec2(lo.x, hi.y - k(3)),
            vec2(lo.x, lo.y + k(0)),
        ]
    };
    let pts: Vec<[Vec3; 8]> = rings
        .iter()
        .map(|&(c, half, z, tilt, ch)| outline(c, half, ch).map(|p| p.extend(z + tilt.dot(p - c))))
        .collect();
    // Every band of a side cut into as many cells along as the others, and every side of a
    // band into as many up, so their corners meet: no crack opens along the bevels, and the
    // ink round the stone, pushed out along the normals shared at each corner, keeps an even
    // width instead of spiking where a corner belongs to one face alone.
    let cuts = |len: f32| ((len / cell).ceil() as usize).clamp(1, 16);
    let along_cuts: Vec<usize> = (0..8)
        .map(|i| {
            pts.iter()
                .map(|r| cuts(r[i].distance(r[(i + 1) % 8])))
                .max()
                .unwrap_or(1)
        })
        .collect();
    g.one_part(|g| {
        for (band, w) in pts.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            for i in 0..8 {
                let k = (i + 1) % 8;
                let n = (a[k] - a[i]).cross(b[i] - a[i]).normalize_or_zero();
                // Light the pier's long chamfers (odd edges) as continuous
                // cuts. Keep some of each broad face's own slope and all
                // of the end bevels so each course still reads separately.
                let (n, shade) = if shaft && band > 0 && band + 2 < pts.len() {
                    let foot = pts[1];
                    let head = pts[pts.len() - 2];
                    let taper = (foot[k] - foot[i])
                        .cross(head[i] - foot[i])
                        .normalize_or_zero();
                    if i % 2 == 1 {
                        (taper, shade * 0.9)
                    } else {
                        (taper.lerp(n, 0.22).normalize_or_zero(), shade)
                    }
                } else {
                    (n, shade)
                };
                let along = (a[k] - a[i]).normalize_or_zero();
                let (nu, nv) = (
                    along_cuts[i],
                    (0..8).map(|j| cuts(a[j].distance(b[j]))).max().unwrap_or(1),
                );
                let at = |u: usize, v: usize| {
                    let (u, v) = (u as f32 / nu as f32, v as f32 / nv as f32);
                    a[i].lerp(a[k], u).lerp(b[i].lerp(b[k], u), v)
                };
                for v in 0..nv {
                    for u in 0..nu {
                        let q = [at(u, v), at(u + 1, v), at(u + 1, v + 1), at(u, v + 1)];
                        g.face(mat, shade, n, &q, &q.map(|p| vec2(p.dot(along), p.z)));
                    }
                }
            }
        }
        // The caps fanned from their middles through every point the sides cut their edges at.
        for (p, up) in [(pts[pts.len() - 1], 1.0), (pts[0], -1.0)] {
            let n = (p[2] - p[0]).cross(p[4] - p[0]).normalize_or_zero();
            let n = if n.z * up < 0.0 { -n } else { n };
            let mid = p.iter().copied().sum::<Vec3>() / 8.0;
            let edge: Vec<Vec3> = (0..8)
                .flat_map(|i| {
                    let n = along_cuts[i];
                    (0..n).map(move |u| p[i].lerp(p[(i + 1) % 8], u as f32 / n as f32))
                })
                .collect();
            for i in 0..edge.len() {
                let (a, b) = (edge[i], edge[(i + 1) % edge.len()]);
                let t = if up > 0.0 { [mid, a, b] } else { [mid, b, a] };
                g.face(mat, shade, n, &t, &t.map(|q| q.truncate()));
            }
        }
    });
}

/// One stone of the harbour light's planar vertical ring, from `a0` to `a1` degrees (0 along
/// -x, the painting's right, turning up over the top), lofted through `n` sections. At each
/// angle `shape` gives the inner and outer edge points in the ring's vertical plane (`y = back`)
/// One bevelled stone of the harbour light's broken crown, swept along the straight upright
/// ellipse with an axial roll `roll(a)` around the tangent. Every station fills the exact
/// straight-ellipse `(hd, hw)` envelope so side and front silhouettes stay flush at every
/// roll angle and masonry joint.
#[allow(clippy::too_many_arguments)]
fn harbour_stone(
    g: &mut Geo,
    terminal: bool,
    shade: f32,
    (a0, a1): (f32, f32),
    shape: impl Fn(f32) -> (Vec3, Vec3, f32),
    roll: impl Fn(f32) -> f32,
    bevel: f32,
    n: usize,
) {
    let sample = |a: f32, inset: f32| -> super::sweep::Section {
        let (p_in, p_out, hd) = shape(a);
        let centre = (p_in + p_out) * 0.5;
        let hw = p_in.distance(p_out) * 0.5;
        let half = vec2(hd - inset, hw - inset);
        let cut = (bevel * half.min_element()).clamp(0.05, half.min_element() - 0.05);
        super::sweep::Section {
            centre,
            roll: roll(a),
            half,
            cut,
        }
    };
    let mut sections = Vec::with_capacity(n + 3);
    let run = if terminal { 4.2 } else { 1.0 };
    sections.push(sample(a0, if terminal { 0.48 } else { 0.06 }));
    for i in 0..=n {
        let a = a0 + run + (a1 - a0 - run - 1.0) * i as f32 / n as f32;
        sections.push(sample(a, 0.0));
    }
    sections.push(sample(a1, 0.06));
    super::sweep::twisted_envelope_sweep(g, Mat::Sandstone, shade, Vec3::Y, &sections);
}

/// The harbour light's bushes, dark to light: deep olive to a soft sunlit olive, as painted.
const HARBOUR_BUSH: (Vec3, Vec3) = (vec3(78.0, 74.0, 30.0), vec3(140.0, 132.0, 58.0));

/// A quay block of the harbour light: square-sided, its top edges chiselled back in one crisp
/// bevel `bevel` deep, worn, its top leaning by `lean`, its foot drawn in a little so the joint
/// under it reads, bedded into the course below; its top corners knocked off by `chip` more.
/// One that reaches down past the water is cut round at the quay's wet line, so the line runs
/// crisp along the wall.
#[allow(clippy::too_many_arguments)]
fn harbour_pillow(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    c: Vec2,
    half: Vec2,
    (z0, z1): (f32, f32),
    (bevel, lean, chip): (f32, Vec2, f32),
) {
    let r = |k: f32, z: f32, t: Vec2, chip: f32| {
        (c, half - Vec2::splat(k), z, t, 0.1 + bevel * 0.25 + chip)
    };
    let mut rings = vec![
        r(0.05, z0, Vec2::ZERO, 0.0),
        r(0.0, z0 + 0.12, Vec2::ZERO, 0.0),
    ];
    if z0 < QUAY_WET - 0.5 {
        rings.extend([
            r(0.0, QUAY_WET - 0.1, Vec2::ZERO, 0.0),
            r(0.0, QUAY_WET + 0.1, Vec2::ZERO, 0.0),
        ]);
    }
    rings.extend([
        r(0.0, z1 - bevel - 0.5 * chip, lean, chip * 0.5),
        r(0.0, z1 - bevel, lean, chip),
        r(bevel, z1, lean, chip),
    ]);
    harbour_block(g, mat, shade, &rings, 1.6);
}

/// A driftwood post at `p`, `r` across, from under the water up to `top`: eight facets round,
/// each its own shade as grain, its top sawn off aslant by `cut` (its rise across it) and
/// bevelled all round, `lid` of it left flat, split across by a dark crack; down its sides
/// the timber split along its grain, `splits` (a facet, how far down from its top). One part,
/// and the cracks.
#[allow(clippy::too_many_arguments)]
fn harbour_post(
    g: &mut Geo,
    rng: &mut Rng,
    p: Vec2,
    r: f32,
    top: f32,
    cut: Vec2,
    lid: f32,
    splits: &[(usize, f32)],
) {
    let mat = Mat::Driftwood;
    let turn = rng.range(0.0, TAU);
    let corner = |i: usize, k: f32| p + Vec2::from_angle(turn + (i % 8) as f32 / 8.0 * TAU) * r * k;
    let at = |q: Vec2, z: f32| q.extend(z + cut.dot(q - p));
    let shoulder = top - 0.3;
    g.one_part(|g| {
        for i in 0..8 {
            let (a, b) = (corner(i, 1.0), corner(i + 1, 1.0));
            let n = ((a + b) * 0.5 - p).normalize_or_zero().extend(0.0);
            let shade = rng.range(0.8, 1.06);
            let along = (b - a).normalize_or_zero().extend(0.0);
            fine_quad(
                g,
                mat,
                shade,
                n,
                [
                    a.extend(-6.0),
                    b.extend(-6.0),
                    at(b, shoulder),
                    at(a, shoulder),
                ],
                |q| vec2(q.dot(along), q.z),
                1.6,
            );
            let (c, d) = (at(corner(i, lid), top), at(corner(i + 1, lid), top));
            let bevel = (at(b, shoulder) - at(a, shoulder))
                .cross(c - at(a, shoulder))
                .normalize_or_zero();
            face_to(
                g,
                mat,
                shade * 1.04,
                if bevel.z < 0.0 { -bevel } else { bevel },
                &[at(a, shoulder), at(b, shoulder), d, c],
            );
        }
        let face: Vec<Vec3> = (0..8).map(|i| at(corner(i, lid), top)).collect();
        face_to(g, mat, 1.08, (-cut).extend(1.0).normalize(), &face);
    });
    let across = Vec2::from_angle(turn + 0.2) * r * lid;
    crack(
        g,
        &[at(p - across, top), at(p + across, top)],
        (-cut).extend(1.0).normalize(),
        0.14,
    );
    // A shorter check out from its heart the other way.
    crack(
        g,
        &[
            at(p + across * 0.1, top),
            at(p + Vec2::from_angle(turn + 2.1) * r * lid * 0.9, top),
        ],
        (-cut).extend(1.0).normalize(),
        0.1,
    );
    // Each split down the middle of its facet from just under the bevel, wandering a little.
    for &(i, long) in splits {
        let (a, b) = (corner(i, 1.0), corner(i + 1, 1.0));
        let n = ((a + b) * 0.5 - p).normalize_or_zero();
        let along = (b - a).normalize_or_zero();
        let z0 = at((a + b) * 0.5, shoulder).z - 0.05;
        let points: Vec<Vec3> = [0.0, 0.4, 1.0]
            .iter()
            .zip([0.0, 0.1, -0.06])
            .map(|(&t, w)| ((a + b) * 0.5 + along * w * r).extend(z0 - long * t))
            .collect();
        crack(g, &points, n.extend(0.0), 0.1);
    }
}

/// A short scallop of foam. Sample the water under each segment in model
/// space, after turning the quay arm. Fade from a pale crest to a teal lip.
fn harbour_foam(
    g: &mut Geo,
    lake: &dyn Fn(Vec2) -> Option<f32>,
    width: f32,
    path: impl Fn(f32) -> (Vec2, Vec2),
) {
    let edge = |t: f32| {
        let (p, out) = path(t);
        let half = out * width * (PI * t).sin().max(0.08);
        (p - half, p + half)
    };
    let mut a = edge(0.0);
    for i in 1..=5 {
        let b = edge(i as f32 / 5.0);
        if let Some(z) = lake((a.0 + a.1 + b.0 + b.1) * 0.25) {
            let from = g.vertices.len();
            let q = [a.0, b.0, b.1, a.1].map(|p| p.extend(z + 0.12));
            face_to(g, Mat::Bone, 1.0, Vec3::Z, &q);
            for v in &mut g.vertices[from..] {
                let p = v.position.truncate();
                // Foam reflects the sky even in the wall's shadow. A short
                // normal keeps the map's direction while the walk uses the
                // water colours directly, including dusk and night tint.
                v.normal.z = 0.05;
                let color = if p == a.0 || p == b.0 {
                    [214, 242, 234]
                } else {
                    [83, 171, 183]
                };
                v.color[..3].copy_from_slice(&color);
            }
        }
        a = b;
    }
}

/// A close collar and two broken ripples reaching into the quay's wash.
fn harbour_ripples(
    g: &mut Geo,
    rng: &mut Rng,
    p: Vec2,
    r: f32,
    lake: &dyn Fn(Vec2) -> Option<f32>,
) {
    g.one_part(|g| {
        for (out, spread, width) in [(0.34, 0.08, 0.23), (1.24, 0.15, 0.16), (2.24, 0.3, 0.13)] {
            let mut a = rng.range(0.0, TAU);
            let end = a + TAU;
            while a < end {
                let len = rng.range(0.55, 1.25).min(end - a);
                let r0 = r + out + rng.range(-spread, spread);
                harbour_foam(g, lake, width, |t| {
                    let angle = a + len * t;
                    let dir = Vec2::from_angle(angle);
                    (p + dir * (r0 + 0.11 * (angle * 5.0).sin()), dir)
                });
                a += len + rng.range(0.05, 0.22) * out;
            }
        }
    });
}

/// A low sandstone outcrop. Two pitched planes meet across the lid,
/// dropping to an uneven chamfer above a broad foot buried in the sand.
fn harbour_boulder(g: &mut Geo, half: Vec2, height: f32, shade: f32, seed: u64) {
    let mut rng = Rng::new(seed);
    let cross = Vec2::from_angle(rng.range(0.45, 1.15));
    let profile: [_; 8] = std::array::from_fn(|i| {
        let angle = (i as f32 + rng.range(-0.18, 0.18)) * TAU / 8.0;
        let foot = Vec2::from_angle(angle) * half * rng.range(0.91, 1.08);
        let shoulder = foot * rng.range(0.77, 0.95);
        let lid = shoulder * rng.range(0.51, 0.77);
        let top = height - cross.dot(lid).abs() * 0.52 + lid.y * 0.13;
        let brow = top - height * rng.range(0.19, 0.38);
        [foot.extend(-0.8), shoulder.extend(brow), lid.extend(top)]
    });
    g.one_part(|g| {
        for i in 0..profile.len() {
            let (a, b) = (profile[i], profile[(i + 1) % profile.len()]);
            for j in 0..2 {
                let q = [a[j], b[j], b[j + 1], a[j + 1]];
                let n = (q[2] - q[0]).cross(q[3] - q[1]).normalize();
                face_to(g, Mat::Sandstone, shade, n, &q);
            }
            let crest = Vec3::Z * height;
            let n = (a[2] - crest).cross(b[2] - crest).normalize();
            face_to(g, Mat::Sandstone, shade * 1.05, n, &[crest, a[2], b[2]]);
        }
    });
}

/// The harbour light's island of sand: a disc with a scalloped edge round the landward side,
/// stopping at the quay's water faces, a shade darker towards its rim.
fn harbour_ground(g: &mut Geo, ground: &dyn Fn(Vec2) -> f32) {
    const SPOKES: usize = 160;
    let steps = 24;
    let at = |i: usize, j: usize| {
        let a = TAU * (i % SPOKES) as f32 / SPOKES as f32;
        let t = j as f32 / steps as f32;
        let edge = 26.4 + 1.1 * (8.0 * a + 0.4).sin().abs() + 0.3 * (3.0 * a).cos();
        // Round the bank into the end of the short quay. Clip the rim
        // before filling the spokes so no strip folds over the one below.
        let dir = Vec2::from_angle(a);
        let rim = dir * edge;
        let land = ((QUAY_BACK - rim.x) / 4.4).clamp(0.0, 1.0);
        let y = rim
            .y
            .max(QUAY_Y - 2.4 - 4.6 * land * land * (3.0 - 2.0 * land));
        let p = (dir * 0.5).lerp(vec2(rim.x.min(QUAY_X + 2.4), y), t);
        // Tuck the last row under the turf, including behind the short arm.
        let lip = if j == steps && p.x < QUAY_X && (p.y > QUAY_Y || p.x < QUAY_BACK) {
            -0.12
        } else {
            0.09
        };
        p.extend(ground(p) + lip)
    };
    // Share each terrain sample between adjacent cells.
    let row = |j| std::array::from_fn::<_, SPOKES, _>(|i| at(i, j));
    let from = g.vertices.len();
    g.one_part(|g| {
        let mut inner = row(0);
        for j in 1..=steps {
            let outer = row(j);
            for i in 0..SPOKES {
                let k = (i + 1) % SPOKES;
                let q = [inner[i], outer[i], outer[k], inner[k]];
                g.face(Mat::Clay, 1.0, Vec3::Z, &q, &q.map(|p| p.truncate()));
            }
            inner = outer;
        }
    });
    for v in &mut g.vertices[from..] {
        let p = v.position.truncate();
        let rim = ((p.length() - 21.0) / 6.0).clamp(0.0, 1.0);
        let mottle = 0.04 * (p.x * 0.7 + p.y * 0.4).sin() * (p.y * 0.6 - p.x * 0.3).cos();
        let rgb = vec3(220.0, 192.0, 152.0) * (1.0 - 0.07 * rim + mottle);
        v.color[..3].copy_from_slice(&[rgb.x as u8, rgb.y as u8, rgb.z as u8]);
    }
}

/// A yellow-green fern on the sand: a fan of folded fronds, paler at their tips. One part.
fn harbour_fern(g: &mut Geo, rng: &mut Rng, at: Vec3, size: f32) {
    g.one_part(|g| {
        for i in 0..10 {
            let a = i as f32 * 2.399 + rng.range(-0.4, 0.4);
            let d = Vec2::from_angle(a);
            let root = at + (d * size * rng.range(0.02, 0.2)).extend(-0.03);
            let w = (d.perp() * size * rng.range(0.14, 0.24)).extend(0.0);
            let tip = root + (d * size * rng.range(0.5, 0.85)).extend(size * rng.range(0.6, 0.95));
            let fold = root + (d * size * 0.35).extend(size * 0.55);
            let shade = rng.range(0.82, 1.04);
            for (t, light) in [
                ([root, fold - w, tip], shade),
                ([root, tip, fold + w], shade * 0.8),
            ] {
                let from = g.vertices.len();
                face_to(g, Mat::Foliage, 1.0, (d * 0.3).extend(1.0).normalize(), &t);
                for v in &mut g.vertices[from..] {
                    let leaf = if v.position == tip {
                        [222., 208., 88.]
                    } else if v.position == root {
                        [128., 138., 40.]
                    } else {
                        [182., 180., 58.]
                    };
                    v.color[..3].copy_from_slice(&leaf.map(|c| (c * light) as u8));
                }
            }
        }
    });
}

/// Lakeshore: two splayed sandstone pillars side by side on rough footings, a copper-red band
/// and two stepped caps on each and a lintel between them with a keystone under it front and
/// back, holding up a great planar vertical ring of chunky stones broken open at its top right
/// in a stair of blocks; a dark orange crystal hovers in the ring in an amber glow. It stands on
/// an island of sand: a level quay of chiselled blocks between it and the water, paired jetty
/// posts out in the water, pebbles, ferns and rounded boulders on the landward side, two olive
/// bushes behind.
///
/// Model space: the water lies out along +x (the painting's front left); the walk turns it so.
fn harbour_light(
    painted: bool,
    ground: &dyn Fn(Vec2) -> f32,
    lake: &dyn Fn(Vec2) -> Option<f32>,
) -> RuinModel {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x4a7b);
    let stone = Mat::Sandstone;

    // The pillars and ring, built facing +y with the pair along x (+x the painting's left),
    // standing a little back of the node, then turned into place.
    let start = g.vertices.len();
    // The centre, half width and half depth of a pier at height z.
    let shaft = |z: f32| {
        let f = z / HARBOUR_BAND;
        // A straight taper on both faces. Keep the inner edges nearly
        // upright and the wider side of each pier visible from the shore.
        (6.48 - 2.86 * f, 5.42 - 2.52 * f, 7.55 - 4.05 * f)
    };
    let back = -HARBOUR_BACK;
    for side in [-1.0f32, 1.0] {
        // A ring of the shaft at z, drawn in by `k`, its joint tipped by `tilt`.
        let ring = |z: f32, k: f32, tilt: Vec2, ch: f32| {
            let (c, hx, hy) = shaft(z);
            (vec2(side * c, back), vec2(hx - k, hy - k), z, tilt, ch)
        };
        // The right-hand pillar a shade darker, as painted.
        let tone = if side > 0.0 { 0.96 } else { 0.9 };
        // The lowest course continues down into the sand. Around it sit a few
        // rough footing blocks, each its own width, height and depth, standing proud of it or
        // sunk to a low lump in the sand, none lining up with the next into a ledge.
        // Its top joint at its own height and slant on either pillar, so no seam runs level
        // across the pair.
        let (foot, foot_tilt) = if side > 0.0 {
            (HARBOUR_FOOT + 0.5, vec2(0.07, -0.03))
        } else {
            (HARBOUR_FOOT - 0.6, vec2(-0.06, 0.05))
        };
        let from = g.vertices.len();
        harbour_block(
            &mut g,
            stone,
            tone * 0.97,
            &[
                ring(-1.0, 0.0, Vec2::ZERO, 0.24),
                ring(foot - 0.35, 0.0, foot_tilt, 0.24),
                ring(foot + 0.05, 0.12, foot_tilt, 0.3),
            ],
            1.6,
        );
        let (c0, hx0, hy0) = shaft(0.0);
        // (face: front, back or outer; from and to along it, from the cleft or the front;
        // how far out; how high its top), none on the face to the cleft.
        let feet = if side > 0.0 {
            [
                (0, 0.05, 0.36, 0.95, 3.0),
                (0, 0.39, 0.68, 0.55, 1.4),
                (0, 0.71, 1.06, 1.25, 3.8),
                (2, 0.0, 0.46, 0.85, 2.2),
                (2, 0.49, 1.0, 0.6, 1.0),
                (1, 0.06, 0.5, 0.7, 1.8),
                (1, 0.53, 1.04, 1.05, 2.9),
            ]
        } else {
            [
                (0, 0.05, 0.43, 0.7, 2.2),
                (0, 0.46, 0.76, 1.15, 3.7),
                (0, 0.79, 1.07, 0.75, 2.7),
                (2, 0.0, 0.55, 1.1, 2.8),
                (2, 0.58, 1.0, 0.7, 1.3),
                (1, 0.06, 0.45, 1.0, 2.5),
                (1, 0.48, 1.05, 0.6, 1.5),
            ]
        };
        for (i, (face, u0, u1, out, top)) in feet.into_iter().enumerate() {
            let h = |n: u32| hash01(0x5f1 + 13 * i as u32 + n + if side > 0.0 { 0 } else { 0x100 });
            // Set a little into the pillar's foot, so no slit opens behind it.
            let along = |u: f32| side * (c0 - hx0 + u * 2.0 * hx0);
            let (lo, hi) = match face {
                0 => (
                    vec2(along(u0), back + hy0 - 1.0),
                    vec2(along(u1), back + hy0 + out),
                ),
                1 => (
                    vec2(along(u0), back - hy0 - out),
                    vec2(along(u1), back - hy0 + 1.0),
                ),
                _ => (
                    vec2(side * (c0 + hx0 - 1.0), back + hy0 - u0 * 2.0 * hy0),
                    vec2(side * (c0 + hx0 + out), back + hy0 - u1 * 2.0 * hy0),
                ),
            };
            let (c, half) = ((lo + hi) * 0.5, (hi - lo).abs() * 0.5);
            // Its top tipped its own way, the low ones more, half sunk aslant in the sand.
            let tip =
                vec2(0.12 * h(1) - 0.06, 0.1 * h(2) - 0.05) * if top < 1.6 { 2.0 } else { 1.0 };
            let (bevel, high, ch) = (0.25 + 0.3 * h(3), 0.35 + 0.25 * h(4), 0.18 + 0.2 * h(5));
            let r = |k: f32, z: f32, t: Vec2| (c, half - Vec2::splat(0.05 + k), z, t, ch);
            harbour_block(
                &mut g,
                stone,
                tone * (0.93 + 0.08 * h(6)),
                &[
                    r(0.0, -1.5, Vec2::ZERO),
                    r(0.0, top - high, tip * 0.5),
                    r(bevel, top, tip),
                ],
                1.6,
            );
        }
        // Fresh moss creeping up the footings from the sand, their stone showing above.
        harbour_tint(&mut g, from, HARBOUR_WARM);
        // Thickest on the left pillar's faces to the water and both faces to the wet cleft, a
        // muted damp green all round the rest.
        let wet = move |n: Vec3| {
            if side > 0.0 {
                (n.x * 1.6).clamp(0.0, 1.0)
            } else {
                0.0
            }
            .max((-n.x * side * 1.6).clamp(0.0, 1.0))
            .max(0.5)
        };
        harbour_moss_to(
            &mut g,
            from,
            HARBOUR_WARM_RGB,
            (-0.3, 2.6),
            0.75,
            side * 3.0,
            HARBOUR_DAMP,
            wet,
        );
        // The footings' feet, which the sand shades deepest, lifted a little.
        for v in &mut g.vertices[from..] {
            let k = 1.0 + 0.14 * (1.0 - v.position.z / 1.6).clamp(0.0, 1.0);
            for c in &mut v.color[..3] {
                *c = (*c as f32 * k).round().min(255.0) as u8;
            }
        }
        let from = g.vertices.len();
        // Two great blocks up the shaft, the joint between them near its middle slanting
        // well out of level and bevelled, so each reads as its own stone. Each block's long
        // faces break across into broad facets: swelling a little out to a ridge, its corners
        // cut broader there, and drawn back in above and below it.
        // The joints at their own heights and slants, so no course seam runs on across the cleft.
        let (j0, slant) = if side > 0.0 {
            (16.1, vec2(0.19, -0.04))
        } else {
            (14.2, vec2(-0.13, 0.09))
        };
        let joints = [(foot, foot_tilt), (j0, slant), (HARBOUR_BAND, Vec2::ZERO)];
        for (k, j) in joints.windows(2).enumerate() {
            let ((z0, t0), (z1, t1)) = (j[0], j[1]);
            let ch = [0.24, 0.28][k];
            let b = 0.25;
            // Its foot sunk a little into the bevel of the block under it, so no sliver opens
            // (nor ink shows) along the joint; the upper block's corners cut there as the lower
            // one's top, and its foot drawn in only a little, so nothing overhangs the joint.
            let foot = if k == 0 {
                ring(z0, 0.18, t0, ch)
            } else {
                ring(z0 - 0.1, 0.1, t0, 0.42)
            };
            // The faces in line from block to block, the ridge only a little proud, and both
            // edges of the joint bevelled alike, so it reads as one even seam with no lip over it;
            // the lower block's top corners only a little chipped.
            let chip = if k == 0 { 0.18 } else { 0.0 };
            // Between the joints each block's long faces broken into broad chiselled planes:
            // two creases at their own heights, each standing the outer face and the faces front
            // and back a little out, tipped their own way, one with its corners cut broader, so
            // no face runs on as one dressed plane. The inner face, beside the cleft, keeps the
            // pillar's one taper through both blocks.
            let seed = (k as u32 + 1) * if side > 0.0 { 0x3b1 } else { 0x7d5 };
            let lean = |i: u32| {
                vec2(
                    (0.02 + 0.08 * hash01(seed + i)) * side,
                    0.24 * hash01(seed + i + 17) - 0.12,
                )
            };
            let tip = |i: u32| {
                vec2(
                    0.06 * hash01(seed + i + 31) - 0.03,
                    0.06 * hash01(seed + i + 47) - 0.03,
                )
            };
            let crease = |at: f32, out: f32, i: u32, ch: f32| {
                let (c, half, z, t, ch) =
                    ring(z0 + (z1 - z0) * at, -out, t0.lerp(t1, at) + tip(i), ch);
                let grow = 2.0 * out + 2.0 * lean(i).x.abs();
                (
                    c + vec2(side * (grow * 0.5 - out), lean(i).y * 0.5),
                    half + vec2(grow * 0.5 - out, 0.0),
                    z,
                    t,
                    ch,
                )
            };
            let (lo, hi) = ([0.3, 0.26][k], [0.7, 0.68][k]);
            let rings = [
                foot,
                ring(z0 + [b, 0.16][k], 0.0, t0, [ch, 0.36][k]),
                crease(lo, 0.05, 1, ch + 0.12),
                crease(hi, 0.1, 2, ch),
                ring(z1 - b, 0.0, t1, ch + chip),
                ring(z1, 0.15, t1, ch + chip),
            ];
            // Both blocks of a pillar chipped alike at their corners, so they stand in line.
            harbour_block_cut(
                &mut g,
                stone,
                tone * [1.0, 1.02][k],
                &rings,
                1.6,
                if side > 0.0 { 0x51a7 } else { 0x1d3b },
                true,
            );
        }
        harbour_tint(&mut g, from, HARBOUR_WARM);
        // Damp staining carried a good way up the shafts' feet, streaked, fading as it climbs.
        harbour_moss_to(
            &mut g,
            from,
            HARBOUR_WARM_RGB,
            (HARBOUR_FOOT - 0.3, HARBOUR_FOOT + 7.2),
            0.46,
            side * 3.0,
            HARBOUR_DAMP,
            wet,
        );
        // The band: thick, its edges bevelled, a warm catch of light along its top edge just
        // under the cap's overhang.
        let (c, hx, hy) = shaft(HARBOUR_BAND);
        // Its inner end stopped short of the cleft, so each pillar has its own band either
        // side of the keystone.
        // Each tipped up a little at its outer edge with the pillar's taper.
        let lift = vec2(0.06 * side, 0.0);
        let band = |grow: f32, z: f32| {
            (
                vec2(side * (c + 0.4), back),
                vec2(hx + grow - 0.4, hy + grow),
                z,
                lift,
                0.16,
            )
        };
        let collar = g.vertices.len();
        let top = HARBOUR_BAND + 2.35;
        harbour_block(
            &mut g,
            Mat::OldCopper,
            0.92,
            &[
                band(0.15, HARBOUR_BAND - 0.05),
                band(0.45, HARBOUR_BAND + 0.3),
                band(0.5, top - 0.45),
                band(0.2, top),
            ],
            1.6,
        );
        for v in &mut g.vertices[collar..] {
            let catch = ((v.position.z - (top - 0.5)) / 0.45).clamp(0.0, 1.0);
            for (c, k) in v.color[..3].iter_mut().zip([1.3, 1.24, 1.1]) {
                *c = (*c as f32 * (1.0 + (k - 1.0) * catch)).round().min(255.0) as u8;
            }
        }
        // A bevelled cap over it, broad over the band, stopping short of the cleft, so each
        // pillar has its own capital with the keystone between them, and tipped up a little at
        // its outer edge as the band does.
        let from = g.vertices.len();
        let cap = |outer: f32, cy: f32, hy: f32, (z0, z1): (f32, f32), ch: f32| {
            let (cx, hx) = ((outer + 1.45) * 0.5, (outer - 1.45) * 0.5);
            let r = |k: f32, z: f32| {
                (
                    vec2(side * cx, back + cy),
                    vec2(hx, hy) - Vec2::splat(k),
                    z,
                    lift,
                    ch,
                )
            };
            [r(0.0, z0), r(0.0, z1 - 0.38), r(0.38, z1)]
        };
        let z = HARBOUR_BAND + 2.6;
        harbour_block(
            &mut g,
            stone,
            tone * 0.97,
            &cap(c + hx + 0.85, 0.0, hy + 0.75, (z - 0.3, z + 1.9), 0.18),
            1.6,
        );
        harbour_tint(&mut g, from, HARBOUR_WARM);
    }
    // The water catches the sky at the mouth, fading into the cleft.
    let pool = g.vertices.len();
    let (_, _, hy0) = shaft(HARBOUR_FOOT);
    let (y0, y1) = (back - hy0, back + hy0 + 2.2);
    fine_quad(
        &mut g,
        Mat::Water,
        1.0,
        Vec3::Z,
        [
            vec3(-0.8, y0, 0.2),
            vec3(0.8, y0, 0.2),
            vec3(0.8, y1, 0.2),
            vec3(-0.8, y1, 0.2),
        ],
        |p| p.truncate(),
        0.9,
    );
    for v in &mut g.vertices[pool..] {
        let edge = ((v.position.y - back).abs() / hy0).min(1.0);
        let k = 0.57 + 0.43 * edge * edge;
        v.color[..3].copy_from_slice(&[128.0, 222.0, 228.0].map(|c| (c * k).round() as u8));
    }
    let from = g.vertices.len();
    // Over the caps, three stones side by side, each its own, their faces flush front and back:
    // the ring's two shoulders, tall blocks its arms come down onto, and between them one broad
    // bridge stone, flat-topped, the floor of the ring's hole, each meeting the next in one
    // clean upright seam. Under the bridge on the front and the back a chunky keystone tapers
    // down between the caps, standing out from them, with a full pendant stone hanging from its
    // foot below the bands into the cleft.
    let (_, _, hy) = shaft(HARBOUR_BAND);
    let l0 = HARBOUR_BAND + 4.4;
    // The bridge centred under the ring, broad and flat, the hole's floor: the ring's arms end
    // on its top corners, where the opening's inner arc comes down to it, so arm and bridge
    // meet in clean joints instead of the arms running on through its top.
    let seat = -0.4;
    // Its upper part drawn in front to back to the arms' own depth, so nothing of its top shows
    // past them but the hole's floor between their ends.
    let lintel = |hx: f32, hy: f32, z: f32| (vec2(seat, back), vec2(hx, hy), z, Vec2::ZERO, 0.2);
    // Standing a little proud of the shoulders, a lintel over the keystone.
    let lid = HARBOUR_BAND + 7.6;
    let block = g.vertices.len();
    harbour_block(
        &mut g,
        stone,
        0.92,
        &[
            lintel(2.7, 3.75, l0),
            lintel(2.8, 3.9, l0 + 0.25),
            lintel(2.5, 3.15, lid - 0.25),
            lintel(2.37, 2.85, lid),
        ],
        0.8,
    );
    // Its top laid again over the fanned cap in a fine grid, so the shade the feet and the
    // ring's arms cast on it fades evenly in from its ends instead of crossing it in an X: of
    // the same part, so no ink runs round it; over all its flat top, so no edge of it shows.
    let top = g.vertices.len();
    let (ex, ey, z) = (2.22, 2.65, lid + 0.02);
    let q = [
        vec3(seat - ex, back - ey, z),
        vec3(seat + ex, back - ey, z),
        vec3(seat + ex, back + ey, z),
        vec3(seat - ex, back + ey, z),
    ];
    fine_quad(&mut g, stone, 0.96, Vec3::Z, q, |p| p.truncate(), 0.7);
    let part = g.vertices[block].color[3];
    for v in &mut g.vertices[top..] {
        v.color[3] = part;
    }
    // The shoulders under the arms: chunky springers either side of the bridge, from the cap
    // up, their inner faces leaning with the bridge's ends with one narrow seam between, proud
    // of the arms. Each tapers as it rises, its outer face drawn in and its faces drawn back,
    // and its top leans into the arc: a clear step under the bridge's at the seam and climbing
    // steeply outwards, yet less steeply than the arc, so each arm comes down onto its
    // shoulder's top all along and never stands clear of it, and its bevels stand clear of the
    // shoulder's top instead of grazing it; the two at their own slopes.
    // The capitals' tops, tipped up towards their outer edges.
    let (cap_c, cap_hx, _) = shaft(HARBOUR_BAND);
    let cap_mid = (cap_c + cap_hx + 0.85 + 1.45) * 0.5;
    for (side, inner, rise, shade) in [(1.0, lid - 0.65, 0.58, 1.03), (-1.0, lid - 0.7, 0.6, 0.97)]
    {
        // Measured out from the middle; its top a plane, `inner` high at 2.85 out from under
        // the ring's middle and climbing `rise` outwards.
        let x0 = 2.85 + seat * side;
        let top = |x: f32| inner + rise * (x - x0);
        // A ring from `xa` out from under the ring's middle out to `x1`, half depth `d`
        // about the ring plane, drawn in by `k`, at `z` across its middle.
        let ring = |xa: f32, x1: f32, k: f32, d: f32, z: &dyn Fn(f32) -> f32, rise: f32| {
            let xa = xa + seat * side;
            let mid = (xa + x1) * 0.5;
            (
                vec2(side * mid, back),
                vec2((x1 - xa) * 0.5, d) - Vec2::splat(k),
                z(mid),
                vec2(rise * side, 0.0),
                0.2,
            )
        };
        // Its foot bedded on the capital, tipped with its top so none of the capital's bevel
        // rises through it; centred on the ring's vertical plane (`y = back`) and proud of the
        // ring's arms so both arms seat cleanly inside their shoulders.
        let bed = |m: f32| HARBOUR_BAND + 4.5 + 0.06 * (m - cap_mid);
        let (out, deep) = if side > 0.0 { (6.3, 3.45) } else { (6.15, 3.4) };
        let rings = [
            ring(2.88, 7.0, 0.1, 3.85, &|m| bed(m) - 0.2, 0.06),
            ring(2.88, 7.0, 0.0, 3.85, &|m| bed(m) + 0.12, 0.06),
            ring(2.58, out, 0.0, deep, &|m| top(m) - 0.3, rise),
            ring(2.58, out, 0.3, deep, &top, rise),
        ];
        harbour_block(&mut g, stone, shade, &rings, 1.6);
    }
    for (face, shade) in [(1.0, 1.06), (-1.0, 0.98)] {
        // A deep block wedged in the cleft between the capitals, its broad trapezoid face well
        // proud of theirs and bevelled all round, narrowing downwards.
        let key = |hx: f32, hd: f32, z: f32| {
            (
                vec2(0.0, back + face * (hy - 0.3)),
                vec2(hx, hd),
                z,
                Vec2::ZERO,
                0.3,
            )
        };
        harbour_block(
            &mut g,
            stone,
            shade,
            &[
                key(0.85, 1.3, HARBOUR_BAND + 0.55),
                key(1.05, 1.6, HARBOUR_BAND + 0.85),
                key(2.0, 1.6, l0 - 0.4),
                key(1.75, 1.3, l0 + 0.05),
            ],
            1.6,
        );
        // Under it one narrower pendant tapering on down, set a little back from it, hanging
        // between the bands into the cleft: the two a single taper.
        let drop = |hx: f32, hd: f32, z: f32| {
            (
                vec2(0.0, back + face * (hy - 0.3)),
                vec2(hx, hd),
                z,
                Vec2::ZERO,
                0.26,
            )
        };
        harbour_block(
            &mut g,
            stone,
            shade * 0.96,
            &[
                drop(0.4, 0.95, HARBOUR_BAND - 2.6),
                drop(0.56, 1.1, HARBOUR_BAND - 2.3),
                drop(0.82, 1.25, HARBOUR_BAND + 0.7),
            ],
            1.6,
        );
    }
    harbour_tint(&mut g, from, HARBOUR_WARM);
    harbour_wear(&mut g, start);
    // Two ellipses in one vertical plane. The higher centre of the opening
    // leaves a broad foot and slimmer crown. Both arms sit square on the
    // shoulders and twist smoothly around the straight-ellipse tangent.
    let ring_c = vec3(seat, back, 41.1);
    let shape = |a: f32| {
        let (s, c) = a.to_radians().sin_cos();
        let inner = vec3(seat - 7.35 * c, back, 41.8 + 7.7 * s);
        let outer = ring_c + vec3(-12.45 * c, 0.0, 11.95 * s);
        (inner, outer, 2.95 - 0.38 * s.max(0.0).powi(2))
    };
    let crown_roll = |a: f32| {
        if a <= 260.0 {
            // Smooth continuous +90° twist up the long arm, settling squarely at
            // +90° by 104° so the top-left block sits square and the downward inner
            // underside tilts away from the front camera instead of forming a dark channel.
            let t = ((248.0 - a) / 144.0).clamp(0.0, 1.0);
            std::f32::consts::FRAC_PI_2 * t * t * (3.0 - 2.0 * t)
        } else {
            // Follow the same continuous 180° helix through the broken right arm
            // (0° at the shoulder to -60° at the fracture, heading into -90° ≡ +90°).
            let t = ((a - 293.0) / 87.4).clamp(0.0, 1.0);
            -60.0_f32.to_radians() * t * t * (3.0 - 2.0 * t)
        }
    };
    let from = g.vertices.len();
    // Its two arms come down onto the shoulders, their ends on the bridge's top corners, so the
    // opening's inner arc runs down unbroken to the bridge's top.
    for (k, (a0, a1)) in [
        (73.0, 109.0),
        (109.0, 153.0),
        (153.0, 203.0),
        (203.0, 250.5),
        (289.5, 332.0),
        (332.0, 370.0),
    ]
    .into_iter()
    .enumerate()
    {
        let shade = [1.035, 1.00, 1.01, 0.94, 1.02, 0.96][k];
        let gap = 0.10;
        harbour_stone(
            &mut g,
            k == 0,
            shade,
            (a0 + gap, a1 - gap),
            shape,
            crown_roll,
            0.36,
            14,
        );
    }
    // Two crisp non-overlapping stepped masonry blocks left by the fracture.
    // Sink their roots cleanly into the short arm and map them through the exact
    // rolled envelope so the break reads as solid matte stonework from every angle.
    let end = 380.4;
    g.one_part(|g| {
        harbour_stone(g, false, 0.98, (370.10, end), shape, crown_roll, 0.36, 5);
        let (p_in, p_out, hd) = shape(end);
        let u = (p_out - p_in).normalize_or_zero();
        let along = Vec3::Y.cross(u).normalize_or_zero();
        let r = crown_roll(end);
        let (sr, cr) = r.sin_cos();
        let f = 0.36_f32;
        let ext = (cr.abs() + (1.0 - f) * sr.abs()).max((1.0 - f) * cr.abs() + sr.abs());
        let hw = p_in.distance(p_out) * 0.5;
        let tip = (p_in + p_out) * 0.5;
        let chips = g.vertices.len();
        // Clean non-overlapping two-step break in normalised [-1, 1]² section coords:
        // broad tall inner step (+x = crystal side) and lower outer shelf (-x = outer),
        // with crisp architectural chamfers (0.08) and matte tops angled away from glare.
        for (cx, cy, hx, hy, z, tilt, s) in [
            (0.40, 0.0, 0.46, 0.72, 1.24, vec2(-0.05, -0.03), 0.93),
            (-0.44, -0.04, 0.44, 0.70, 0.56, vec2(0.06, -0.04), 0.91),
        ] {
            let c = vec2(cx, cy);
            let half = vec2(hx, hy);
            harbour_block(
                g,
                stone,
                s,
                &[
                    (c, half * 0.96, -0.55, Vec2::ZERO, 0.08),
                    (c, half, z - 0.16, tilt, 0.08),
                    (c, half * 0.92, z, tilt, 0.10),
                ],
                1.6,
            );
        }
        // Map chip vertices through the exact same rolled envelope as `twisted_envelope_sweep`
        // (q_x = p.y along +Y, q_y = -p.x along +u so +p.x is inner crystal side) so the
        // stepped fracture sits 100% flush inside the twisted stone faces.
        for v in &mut g.vertices[chips..] {
            let p = v.position;
            let rot = vec2(p.y * cr + p.x * sr, p.y * sr - p.x * cr) / ext;
            let ny = rot.x * (hd - 0.06);
            let nu = rot.y * (hw - 0.06);
            v.position = tip + Vec3::Y * ny + u * nu + along * p.z;
            let n = v.normal.truncate();
            let nrn = vec2(n.y * cr + n.x * sr, n.y * sr - n.x * cr);
            let world_n =
                (Vec3::Y * (nrn.x / hd) + u * (nrn.y / hw) + along * n.z).normalize_or_zero();
            v.normal = world_n.extend(v.normal.w);
        }
    });
    // Lift the flanks and the inner faces shaded by the ring and its feet so
    // the upper inner rim stays warm without distorting downward normals into
    // grazing sky-occlusion rays.
    let sun = Quat::from_rotation_z(-HARBOUR_TURN) * super::SUN;
    for v in &mut g.vertices[from..] {
        let to_c = (ring_c - v.position) * vec3(1.0, 0.0, 1.0);
        let n = v.normal.truncate();
        let inward = n.dot(to_c.normalize_or_zero()).max(0.0);
        let low = ((ring_c.z - v.position.z) / 7.0).clamp(0.0, 1.0);
        let lit = n.dot(sun);
        let front = 0.45 + 0.55 * n.y.max(0.0);
        let upper_bounce = (1.0 - low) * inward * front * (0.14 + 0.16 * (-lit).max(0.0));
        let k = 1.0 + 0.24 * inward * low + upper_bounce + 0.09 * n.x.abs()
            - 0.09 * ((lit - 0.55) / 0.25).clamp(0.0, 1.0);
        for c in &mut v.color[..3] {
            *c = (*c as f32 * k).round().min(255.0) as u8;
        }
    }
    harbour_tint(&mut g, from, HARBOUR_WARM);
    // Keep a little warm bounce at both mouths of the open cleft.
    // The opposing pier cuts off more sky as the face recedes. Measure
    // depth against the taper so the shade follows each inner bevel.
    for v in &mut g.vertices[start..pool] {
        let (p, n) = (v.position, v.normal.truncate());
        let inward = -n.x * p.x.signum();
        if p.x.abs() >= 2.7 {
            continue;
        }
        let (_, _, half_depth) = shaft(p.z);
        let edge = ((p.y - back).abs() / half_depth).min(1.0);
        // Leave the inner stone proud deep in the cleft. Both mouths
        // keep their width, with a narrower sightline through the middle.
        if p.z < HARBOUR_BAND {
            let crown = (1.0 - edge * edge) * (1.0 - p.x.abs() / 2.7);
            let room = (p.x.abs() - 0.30).max(0.0);
            v.position.x -= p.x.signum() * (0.66 * crown).min(room);
        }
        if inward > 0.0 {
            let bounce = vec3(0.61, 0.62, 0.66).lerp(vec3(1.08, 1.02, 0.97), edge * edge);
            let k = Vec3::ONE.lerp(bounce, inward);
            for c in 0..3 {
                v.color[c] = (v.color[c] as f32 * k[c]).round().min(255.0) as u8;
            }
        }
    }
    let turn = Quat::from_rotation_z(HARBOUR_TURN);
    pose(&mut g, start, turn, turn * Vec3::X * HARBOUR_LEFT);
    harbour_finish(&mut g.vertices[start..from]);
    harbour_tone(&mut g.vertices[from..]);

    // The quay: one wall in an L, its long arm along the water at the front left (x = QUAY_X)
    // and its short arm back along the water at the left (y = QUAY_Y), wrapping the left
    // pillar's foot. Two courses of chunky bevelled blocks along both arms, the upper set a
    // little back from the lower with its joints staggered, the blocks long and short, standing
    // proud and sunk, some higher than the next, a few with their corners knocked off. Moss up
    // the lower course from the waterline. Laid from its own draws.
    let mut lay = Rng::new(0x4a84);
    let quay_from = g.vertices.len();
    let mut arms = Vec::new();
    // Where the lower course's blocks stand along each arm, for the foam round them.
    let mut feet: Vec<Vec<(f32, f32, f32)>> = vec![Vec::new(), Vec::new()];
    for (arm, stood) in feet.iter_mut().enumerate() {
        // Built along +x from 0 to `len`, the water at -y, then turned and moved into place.
        let (len, turn, at) = if arm == 0 {
            (
                QUAY_TOP - QUAY_Y + 2.5,
                Quat::from_rotation_z(FRAC_PI_2),
                vec3(QUAY_X + 2.5, QUAY_Y - 2.5, 0.0),
            )
        } else {
            (
                QUAY_X + 2.5 - QUAY_DEEP - QUAY_BACK,
                Quat::IDENTITY,
                vec3(QUAY_BACK, QUAY_Y - 2.5, 0.0),
            )
        };
        let from = g.vertices.len();
        for course in 0..2 {
            let (y0, z0, z1) = QUAY_COURSES[course];
            let (mut x, end) = [(0.0, len), (-lay.range(1.6, 2.6), len - 0.5)][course];
            while x < end {
                let l = lay.range(2.9, 6.6);
                // A short end left over is laid onto the block before it instead.
                let l = if end - (x + l) < 2.4 { end - x } else { l };
                let (a, b) = (x.max(0.0), (x + l).min(end));
                if b - a > 1.8 {
                    let proud = lay.range(-0.22, 0.3);
                    // Some joints closed up tight, their blocks' faces nearly touching and their
                    // bevels slight; the rest open their own depths.
                    // A staggered course starts at negative x. Wrap the hash inputs so
                    // debug builds generate the same joints as release builds.
                    let seed = ((x * 37.0) as i32 as u32)
                        .wrapping_add(course as u32 * 0x95 + arm as u32 * 0x3c1);
                    let tight = hash01(seed) < 0.35;
                    let gap = if tight {
                        0.03
                    } else {
                        0.06 + 0.1 * hash01(seed.wrapping_add(7))
                    };
                    let c = vec2((a + b) * 0.5, (y0 + QUAY_DEEP) * 0.5 - proud * 0.5);
                    let half = vec2((b - a) * 0.5 - gap, (QUAY_DEEP - y0 + proud) * 0.5 - 0.1);
                    let shade = jitter(&mut lay, 0.07) * [0.9, 0.98][course];
                    let rise = lay.range(-0.3, 0.3) * [0.5, 0.8][course];
                    let lean = vec2(lay.range(-0.03, 0.03), lay.range(-0.04, 0.015));
                    let bevel = lay.range(0.4, 0.7) * if tight { 0.55 } else { 1.0 };
                    let chip = if lay.range(0.0, 1.0) < 0.4 {
                        lay.range(0.25, 0.4)
                    } else {
                        0.0
                    };
                    // The long arm broken off either side of the water pocket round the left
                    // pillar's corner: what is left of a block there ends square.
                    let (lo, hi) = (c.x - half.x, c.x + half.x);
                    let spans = if arm == 0 {
                        [
                            (lo, hi.min(QUAY_POCKET.0 - 0.12)),
                            (lo.max(QUAY_POCKET.1 + 0.12), hi),
                        ]
                    } else {
                        [(lo, hi), (0.0, 0.0)]
                    };
                    for (lo, hi) in spans.into_iter().filter(|(lo, hi)| hi - lo > 1.6) {
                        harbour_pillow(
                            &mut g,
                            stone,
                            shade,
                            vec2((lo + hi) * 0.5, c.y),
                            vec2((hi - lo) * 0.5, half.y),
                            (z0, z1 + rise),
                            (bevel, lean, chip),
                        );
                        if course == 0 {
                            stood.push((lo, hi, c.y - half.y));
                        }
                    }
                }
                x += l;
            }
        }
        pose(&mut g, from, turn, at);
        arms.push((len, turn, at));
    }
    // The water pocket in the long arm's break, round the left pillar's corner: a sheet of the
    // lake's water over the sand there, cut finely so its shade fades in from the walls.
    let from = g.vertices.len();
    let (y0, y1) = (
        QUAY_Y - 2.5 + QUAY_POCKET.0 - 0.2,
        QUAY_Y - 2.5 + QUAY_POCKET.1 + 0.2,
    );
    let (x0, x1) = (QUAY_X + 2.5 - QUAY_DEEP - 0.6, QUAY_X + 2.5);
    fine_quad(
        &mut g,
        Mat::Water,
        1.0,
        Vec3::Z,
        [
            vec3(x0, y0, 0.2),
            vec3(x1, y0, 0.2),
            vec3(x1, y1, 0.2),
            vec3(x0, y1, 0.2),
        ],
        |p| p.truncate(),
        0.9,
    );
    for v in &mut g.vertices[from..] {
        v.color[..3].copy_from_slice(&[78, 160, 170]);
    }
    // At its front end the long arm turns the corner onto the beach in a short return, two
    // level courses of its own blocks (from its own draws, so the arms keep theirs).
    let from = g.vertices.len();
    let mut ret = Rng::new(0x4a80);
    let len = 5.6;
    for course in 0..2 {
        let (y0, z0, z1) = QUAY_COURSES[course];
        // Its blocks of unequal lengths, the upper course's joints off the lower's, the lower's
        // joint closed tight and the upper's open; the corner block at the beach end standing
        // its own height and set out of line, its outer corner knocked off.
        // Butting up against the long arm's inner face, not laid over it.
        let (lower, upper) = ([0.12, 1.9, len], [0.12, 3.5, len - 0.55]);
        let cuts: &[f32] = if course == 0 { &lower } else { &upper };
        for (i, w) in cuts.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            let proud = ret.range(-0.1, 0.15);
            let gap = if course == 0 { 0.03 } else { 0.1 };
            let end = i + 2 == cuts.len();
            let (step, out, chip) = if end {
                (
                    [0.25, -0.2][course],
                    [0.18, -0.12][course],
                    [0.0, 0.35][course],
                )
            } else {
                (0.0, 0.0, 0.0)
            };
            let c = vec2((a + b) * 0.5, (y0 + 4.6) * 0.5 - proud * 0.5 - out);
            let half = vec2((b - a) * 0.5 - gap, (4.6 - y0 + proud) * 0.5 - 0.1);
            let shade = jitter(&mut ret, 0.06) * [0.9, 0.97][course];
            let lean = vec2(ret.range(-0.02, 0.02), ret.range(-0.03, 0.01))
                + if end { vec2(0.03, -0.02) } else { Vec2::ZERO };
            let bevel = ret.range(0.45, 0.65) * if course == 0 { 0.6 } else { 1.0 };
            harbour_pillow(
                &mut g,
                stone,
                shade,
                c,
                half,
                (z0, z1 + ret.range(-0.12, 0.12) + step),
                (bevel, lean, chip),
            );
        }
    }
    // Built along +x with its face at -y, turned to run landward along the beach.
    pose(
        &mut g,
        from,
        Quat::from_rotation_z(PI),
        vec3(QUAY_X + 2.5 - QUAY_DEEP, QUAY_TOP, 0.0),
    );
    harbour_tint(&mut g, quay_from, HARBOUR_WARM);
    // Moss on the lower course's wet faces only, to the water.
    harbour_moss_to(
        &mut g,
        quay_from,
        HARBOUR_WARM_RGB,
        (-0.2, QUAY_HIGH * 0.45),
        1.0,
        1.0,
        HARBOUR_MOSS,
        |n| (n.x.max(-n.y) * 1.6).clamp(0.0, 1.0),
    );
    // One wet line along the whole wall, the stone under it darkened.
    for v in g.vertices[quay_from..]
        .iter_mut()
        .filter(|v| v.normal.w as i32 == super::Grain::Stone as i32)
    {
        if v.position.z < QUAY_WET {
            for (c, k) in v.color[..3].iter_mut().zip([0.74, 0.78, 0.76]) {
                *c = (*c as f32 * k).round() as u8;
            }
        }
    }
    harbour_wear(&mut g, quay_from);
    // Above the moss, broken patches of green weathering on the faces to the water, carried a
    // little higher than the rest, in blotches with clean stone between them.
    let wet = |n: Vec3| (n.x.max(-n.y) * 1.6).clamp(0.0, 1.0);
    for v in g.vertices[quay_from..]
        .iter_mut()
        .filter(|v| v.normal.w as i32 == super::Grain::Stone as i32)
    {
        let p = v.position;
        let blot = (p.x * 0.55 + p.y * 0.71 + 1.3).sin() * (p.x * 0.37 - p.y * 0.52 + 0.4).sin()
            + 0.5 * (p.x * 1.3 - p.y * 1.1).sin();
        let patch = ((blot - 0.1) / 0.3).clamp(0.0, 1.0);
        let band = ((QUAY_HIGH * 0.75 - p.z) / (QUAY_HIGH * 0.75 - QUAY_HIGH * 0.4))
            .clamp(0.0, 1.0)
            * (p.z > QUAY_WET) as u8 as f32;
        let f = 0.65 * patch * band * wet(v.normal.truncate());
        let to = HARBOUR_MOSS / HARBOUR_WARM_RGB;
        for c in 0..3 {
            v.color[c] = (v.color[c] as f32 * (1.0 + (to[c] - 1.0) * f))
                .round()
                .clamp(0.0, 255.0) as u8;
        }
    }
    harbour_finish(&mut g.vertices[quay_from..]);
    // A close broken crest follows each projecting block. The second row
    // bows out into the outer ripples of the posts.
    let mut lap = Rng::new(0x4a85);
    for ((_, turn, at), feet) in arms.into_iter().zip(feet) {
        let out = (turn * -Vec3::Y).truncate();
        g.one_part(|g| {
            for (lo, hi, face) in feet {
                for (offset, width) in [(0.42, 0.28), (1.48, 0.15)] {
                    let mut a = lo - lap.range(0.0, 0.25);
                    while a < hi {
                        let b = (a + lap.range(1.8, 3.9)).min(hi + 0.2);
                        let bow = offset * lap.range(0.24, 0.56);
                        harbour_foam(g, lake, width, |t| {
                            let x = a + (b - a) * t;
                            let y = face - offset - bow * (PI * t).sin() + 0.14 * (1.8 * x).sin();
                            ((at + turn * vec3(x, y, 0.0)).truncate(), out)
                        });
                        a = b + lap.range(0.08, 0.49) * offset;
                    }
                }
            }
        });
    }
    // Paired jetty posts out in the open water, each cut off at its own height and slant, its
    // timber split down its sides, grained, mossy up their lower third; an iron band wrapped
    // round each, riveted, and a short iron bar between the two; ripples round their feet.
    let mut foam = Rng::new(0x4a82);
    for (pair, (c, h)) in [(vec2(18.0, -15.0), 8.2), (vec2(21.0, -1.0), 7.4)]
        .into_iter()
        .enumerate()
    {
        let across = vec2(-1.0, 1.0).normalize() * 1.6;
        let (a, b) = (c - across, c + across);
        let r = 1.25;
        let from = g.vertices.len();
        // (how much taller or shorter, its top's slant, how much of it left flat, its splits)
        let posts = [
            [
                (
                    0.0,
                    vec2(0.26, 0.1),
                    0.66,
                    [(1, 2.6), (2, 1.2), (4, 1.4), (6, 3.4)],
                ),
                (
                    1.6,
                    vec2(-0.06, 0.04),
                    0.78,
                    [(0, 1.8), (3, 3.8), (5, 1.1), (7, 2.6)],
                ),
            ],
            [
                (
                    1.3,
                    vec2(-0.12, -0.24),
                    0.6,
                    [(0, 1.6), (2, 3.0), (5, 2.0), (7, 1.2)],
                ),
                (
                    -0.1,
                    vec2(0.3, -0.12),
                    0.72,
                    [(1, 1.5), (3, 2.4), (4, 1.0), (6, 2.9)],
                ),
            ],
        ][pair];
        for (p, (more, cut, lid, splits)) in [a, b].into_iter().zip(posts) {
            let top = h + more + rng.range(-0.3, 0.3);
            harbour_post(&mut g, &mut rng, p, r, top, cut, lid, &splits);
        }
        let wood = Vec3::from_array(Mat::Driftwood.rgb().map(f32::from));
        harbour_moss(&mut g, from, wood, (-0.3, h * 0.5), 1.0, c.x);
        let z = h * 0.55;
        let iron = g.vertices.len();
        let along = (b - a).normalize();
        for (p, toward) in [(a, along), (b, -along)] {
            // Each band wrapped close round its post, a lap where its ends overlap, away from
            // the bar.
            kit::rod(
                &mut g,
                Mat::OldCopper,
                Mat::OldCopper,
                0.95,
                p.extend(z - 0.42),
                p.extend(z + 0.42),
                r + 0.12,
                12,
            );
            let lap = -toward.perp() * (r + 0.14);
            kit::cuboid(
                &mut g,
                Mat::OldCopper,
                0.9,
                (p + lap - toward * 0.35).extend(z - 0.46),
                (toward * 0.7).extend(0.0),
                (lap.normalize() * 0.14).extend(0.0),
                Vec3::Z * 0.92,
                0.04,
            );
            // Rivets of dark iron, plain, so they add no ink of their own.
            for k in 0..3 {
                let q = (p + Vec2::from_angle(k as f32 / 3.0 * TAU + 0.4) * (r + 0.16)).extend(z);
                kit::cuboid(
                    &mut g,
                    Mat::Iron,
                    0.7,
                    q - Vec3::splat(0.12),
                    Vec3::X * 0.24,
                    Vec3::Y * 0.24,
                    Vec3::Z * 0.24,
                    0.06,
                );
            }
            harbour_ripples(&mut g, &mut foam, p, r, lake);
        }
        // The bar between them, from band to band across the gap, as broad as the gap is and
        // a little lower than the bands, two bolt heads on either face.
        let side = along.perp();
        let (s0, s1) = (a + along * (r - 0.2), b - along * (r - 0.2));
        kit::cuboid(
            &mut g,
            Mat::OldCopper,
            0.95,
            (s0 - side * 0.75).extend(z - 0.36),
            (s1 - s0).extend(0.0),
            (side * 1.5).extend(0.0),
            Vec3::Z * 0.72,
            0.05,
        );
        for q in [s0.lerp(s1, 0.3), s0.lerp(s1, 0.7)] {
            for s in [-1.0, 1.0] {
                let q = (q + side * s * 0.78).extend(z);
                kit::cuboid(
                    &mut g,
                    Mat::Iron,
                    0.75,
                    q - Vec3::splat(0.13),
                    Vec3::X * 0.26,
                    Vec3::Y * 0.26,
                    Vec3::Z * 0.26,
                    0.06,
                );
            }
        }
        // The bands and straps weathered dark iron, not the tower's red collar: inked still, a
        // dusky grey-brown with a little rust in it.
        for v in g.vertices[iron..]
            .iter_mut()
            .filter(|v| v.normal.w as i32 == Mat::OldCopper.grain() as i32)
        {
            let k = v.color[0] as f32 / Mat::OldCopper.rgb()[0] as f32;
            v.color[..3].copy_from_slice(&[88.0, 78.0, 72.0].map(|c: f32| (c * k).round() as u8));
        }
    }
    // The landward side: an island of sand with a scalloped edge, tiny pebbles over it, angular
    // sandstone boulders clustered tight against the right pillar's foot and round the bushes
    // at its back, olive bushes and yellow-green ferns.
    harbour_ground(&mut g, ground);
    let rooted = |p: Vec2| p.extend(ground(p));
    let grass_at = |p| rooted(p) + Vec3::Z * 0.1;
    let pebbles: Vec<Vec2> = (0..26)
        .map(|_| vec2(rng.range(-22.0, 5.0), rng.range(-20.0, 22.0)))
        .filter(|at| {
            let pillars = Vec2::from_angle(HARBOUR_TURN).rotate(vec2(HARBOUR_LEFT, -HARBOUR_BACK));
            at.length() < 24.0 && at.distance(pillars) > 15.0
        })
        .collect();
    let from = g.vertices.len();
    let mut rough = Rng::new(0x4a7d);
    // Keep the open sand in front clear between the clusters.
    let boulders = [
        // Round the left rear bush's far side, and a couple at its foot towards the pillars.
        (-19.5, 6.0, 2.6),
        (-23.0, 3.0, 1.7),
        (-16.5, 4.5, 1.6),
        (-24.0, -1.0, 1.6),
        (-14.2, -2.6, 1.3),
        (-15.6, -5.6, 1.1),
        // Between the bushes.
        (-18.5, -9.0, 2.3),
        (-15.8, -11.2, 1.5),
        (-21.0, -7.5, 1.4),
        // Round the right rear bush, and a couple at its foot towards the pillars.
        (-9.5, -19.0, 1.4),
        (-8.5, -21.5, 1.7),
        (-2.0, -22.0, 1.6),
        (-10.5, -16.8, 1.5),
        (-5.2, -13.6, 1.3),
        (-1.8, -14.6, 1.1),
        // A cluster tight against the right pillar's plinth, big ones by its front corner.
        (-9.5, 12.1, 2.6),
        (-11.8, 9.3, 2.2),
        (-13.9, 6.6, 1.8),
        (-6.4, 13.6, 1.4),
    ];
    for (i, &(x, y, s)) in boulders.iter().enumerate() {
        // Each sunk its own depth into the sand.
        let sink = s * (0.1 + 0.4 * hash01(i as u32 * 0x51ED + 7));
        let turn = rough.range(0.0, TAU);
        let half = vec2(s * rough.range(1.0, 1.25), s * rough.range(0.75, 0.95));
        let at = g.vertices.len();
        harbour_boulder(
            &mut g,
            half,
            s * 1.32,
            rough.range(0.84, 0.97),
            0x7ae1 + i as u64,
        );
        pose(
            &mut g,
            at,
            Quat::from_rotation_z(turn),
            rooted(vec2(x, y)) - Vec3::Z * sink,
        );
    }
    harbour_tint(&mut g, from, HARBOUR_WARM);
    harbour_finish(&mut g.vertices[from..]);
    harbour_moss(&mut g, from, HARBOUR_WARM_RGB, (-0.6, 0.7), 0.5, 2.0);
    // Pebbles: tiny blocks sitting on the sand, a little darker than it and plain, so no ink
    // of their own: only the boulders are inked.
    let from = g.vertices.len();
    for at in pebbles {
        let (s, turn) = (rough.range(0.75, 1.0) * 0.42, rough.range(0.0, TAU));
        let half = vec2(s * rough.range(1.0, 1.3), s * rough.range(0.75, 0.9));
        let r = |k: f32, z: f32| (Vec2::ZERO, half - Vec2::splat(k * s), z, Vec2::ZERO, 0.45);
        let from = g.vertices.len();
        harbour_block(
            &mut g,
            Mat::Bone,
            rough.range(1.1, 1.2),
            &[r(0.1, 0.0), r(0.0, s * 0.25), r(0.35, s * 0.6)],
            1.6,
        );
        pose(&mut g, from, Quat::from_rotation_z(turn), rooted(at));
    }
    let bone = Vec3::from_array(Mat::Bone.rgb().map(f32::from));
    for v in &mut g.vertices[from..] {
        // Their sides paler, as the sand's shade darkens them so near it.
        let k = v.color[0] as f32 / bone.x * if v.normal.z < 0.6 { 1.2 } else { 1.0 };
        let rgb = vec3(190.0, 162.0, 128.0) * k;
        v.color[..3]
            .copy_from_slice(&[rgb.x, rgb.y, rgb.z].map(|c| c.round().clamp(0.0, 255.0) as u8));
    }
    let mut bush_rng = Rng::new(0x4a7c);
    // Each bush one full, tall, rounded mound, the main masses framing the pillars' feet with
    // open sand between them: a tall lobe in the middle and three lower ones of different sizes
    // run in close round it, so they swell out of one dome, each of its own size of leaf cube;
    // the clumps round the edges tipped and sized more freely than those over the middle.
    let mut heap = Rng::new(0x4a86);
    for (x, y, r, tall) in [(-20.0, -1.0, 5.6, 0.95), (-4.0, -19.5, 5.0, 0.92)] {
        let spin = heap.range(0.0, TAU);
        for (k, (off, size, s, high)) in [
            (0.0, 0.74, 1.1, 1.08),
            (0.4, 0.62, 1.25, 0.9),
            (0.42, 0.58, 0.95, 0.85),
            (0.5, 0.46, 0.85, 0.78),
        ]
        .into_iter()
        .enumerate()
        {
            let free = if k == 0 { 0.6 } else { 1.0 };
            let along = Vec2::from_angle(spin + k as f32 * 1.75 + heap.range(-0.3, 0.3)) * r * off;
            let (rx, rz) = (r * size, r * size * tall * high);
            let from = g.vertices.len();
            nature::cube_crown(
                nature::Look::Walk,
                &mut g,
                &mut bush_rng,
                vec3(0.0, 0.0, rz * 0.85),
                rx,
                rz,
                s,
                HARBOUR_BUSH,
            );
            // Every clump of leaf cubes (one part each, after the mound's dark heart) turned and
            // sized its own way about its middle, so they never line up in a grid.
            let mut at = from;
            while at < g.vertices.len() {
                let part = g.vertices[at].color[3];
                let end = (at..g.vertices.len())
                    .find(|&i| g.vertices[i].color[3] != part)
                    .unwrap_or(g.vertices.len());
                if at > from {
                    let mid = g.vertices[at..end].iter().map(|v| v.position).sum::<Vec3>()
                        / (end - at) as f32;
                    let q = Quat::from_rotation_z(heap.range(-0.45, 0.45) * free)
                        * Quat::from_rotation_x(heap.range(-0.24, 0.24) * free)
                        * Quat::from_rotation_y(heap.range(-0.24, 0.24) * free);
                    let k = 1.0 + heap.range(-0.2, 0.2) * free;
                    for v in &mut g.vertices[at..end] {
                        v.position = mid + q * (v.position - mid) * k;
                        v.normal = (q * v.normal.truncate()).extend(v.normal.w);
                    }
                }
                at = end;
            }
            // The leaf cubes' tops over the upper half of the mound catch the sun softly: a
            // little warmer than the shaded sides.
            for v in &mut g.vertices[from..] {
                let up = ((v.normal.z - 0.6) / 0.4).clamp(0.0, 1.0)
                    * ((v.position.z - rz * 0.6) / (rz * 0.9)).clamp(0.0, 1.0);
                for (c, k) in v.color[..3].iter_mut().zip([1.08, 1.08, 1.02]) {
                    *c = (*c as f32 * (1.0 + (k - 1.0) * up)).round().min(255.0) as u8;
                }
            }
            let lean = Quat::from_rotation_z(heap.range(0.0, TAU))
                * Quat::from_rotation_x(heap.range(-0.12, 0.12));
            pose(&mut g, from, lean, rooted(vec2(x, y) + along));
        }
    }
    // Ferns on the sand, thickest against the boulders and the pillars' feet; behind, tucked in
    // among the half-buried rocks at the bushes' feet rather than poking out of the bushes.
    for (x, y) in [
        (-4.0, 3.5),
        (-9.0, 11.0),
        (-1.0, 12.5),
        (4.5, 9.0),
        (-10.0, 1.0),
        (-6.5, 9.0),
        (2.0, 5.5),
        (-17.0, 4.0),
        (-16.7, -10.1),
        (-9.9, -17.6),
        (-14.9, -4.1),
        (-3.5, -14.0),
    ] {
        harbour_fern(&mut g, &mut bush_rng, grass_at(vec2(x, y)), 1.7);
    }
    // Chunkier tufts along the foot of the quay's inner wall and against the boulders.
    for (x, y) in [
        (5.4, -6.0),
        (5.2, 1.5),
        (5.0, 8.0),
        (5.2, 12.0),
        (-13.5, 7.0),
        (-15.2, -1.2),
        (-11.4, -15.6),
        (-0.5, -20.5),
        (-11.0, 3.0),
    ] {
        harbour_fern(&mut g, &mut bush_rng, grass_at(vec2(x, y)), 2.5);
    }
    // Fuller tufts round the pillars' plinths, where they stand on sand, and at the quay's ends.
    let plinth = [
        (14.2, 3.8),
        (14.4, -4.0),
        (14.0, -12.2),
        (8.0, 4.0),
        (4.5, -13.7),
        (-4.5, -13.7),
        (-8.0, 4.0),
        (-14.2, 3.8),
        (-14.4, -4.0),
        (-14.0, -12.2),
    ];
    let quay = [
        (5.8, 19.2),
        (8.6, 19.6),
        (11.4, 19.4),
        (4.8, -14.2),
        (1.6, -14.8),
    ];
    for p in plinth
        .map(|(x, y)| Vec2::from_angle(HARBOUR_TURN).rotate(vec2(x + HARBOUR_LEFT, y)))
        .into_iter()
        .chain(quay.map(|(x, y)| vec2(x, y)))
    {
        let on_quay = (p.x > 6.2 && p.y < 18.6) || (p.x > -2.5 && p.y < -15.2);
        if !on_quay && p.length() < 25.0 {
            harbour_fern(&mut g, &mut bush_rng, grass_at(p), rng.range(2.2, 2.8));
        }
    }

    // Short, wind-combed banks at the sand/turf join. Thin the ends and
    // leave open sand between the pockets, clear of the return wall.
    for (bearing, radius, size) in [
        (87., 24.7, 1.5),
        (111., 25.3, 1.8),
        (137., 24.8, 1.5),
        (157., 24.2, 1.7),
        (201., 25.2, 1.55),
        (228., 24.8, 1.8),
        (246., 24.2, 1.45),
    ] {
        let d = Vec2::from_angle(f32::to_radians(bearing));
        for i in -2..=2 {
            let p =
                d * (radius + bush_rng.range(-0.56, 0.56)) + d.perp() * (i as f32 * size * 0.68);
            let height = size * bush_rng.range(0.85, 1.12) * (1.0 - 0.2 * (i as f32).abs());
            harbour_fern(&mut g, &mut bush_rng, grass_at(p), height);
        }
    }

    // The crystal, hovering in the ring.
    let crystal_at = turn * (ring_c + Vec3::X * (HARBOUR_LEFT + 0.24) + Vec3::Z * 1.4);
    let mut crystal = Geo::default();
    // As big in the opening as painted: a fifth of the ring across.
    gem(&mut crystal, Mat::RuneAmber, 2.61, painted);
    tilt(&mut crystal, Quat::from_rotation_x(0.35));
    shift(&mut crystal, crystal_at);
    RuinModel {
        geo: g,
        floating: vec![Floating {
            geo: crystal,
            pivot: crystal_at,
            bob: (0.5, 4.6),
            turn: 0.35,
            phase: 0.0,
        }],
        accent: Vec3::ZERO,
        // A small glow at the crystal, and amber vapour rising from it up through the ring.
        // A soft round glow wider than the crystal, so it rings it all round.
        halos: vec![Halo {
            at: crystal_at,
            r: 5.65,
            strength: 2.25,
            tune: "harbour-light.crystal",
        }],
        // The source bobs with the crystal. The bend stays aligned with the break.
        mist: vec![Mist {
            at: crystal_at + Vec3::Z * 2.5,
            follow: Some(0),
            along: turn * Vec3::X,
            lean: turn * -Vec3::X,
            sink: (Vec3::ZERO, 0.0),
            tune: "harbour-light.vapour",
            scale: 1.0,
            pace: 1.0,
            shell: Vec3::splat(2.5),
            source: MistSource::Crystal,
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
    let e = if n.z.abs() > 0.9 {
        Vec3::X
    } else {
        Vec3::Z.cross(n).normalize()
    };
    let f = n.cross(e);
    let uv: Vec<Vec2> = p.iter().map(|q| vec2(q.dot(e), q.dot(f))).collect();
    g.face(mat, shade, n, &p, &uv);
}

/// The triangles that fill a simple polygon (either way round), clipped off it ear by ear.
fn ear_clip(poly: &[Vec2]) -> Vec<[usize; 3]> {
    let n = poly.len();
    let sign = (0..n)
        .map(|i| poly[i].perp_dot(poly[(i + 1) % n]))
        .sum::<f32>()
        .signum();
    let inside = |p: Vec2, a: Vec2, b: Vec2, c: Vec2| {
        let d = [
            (b - a).perp_dot(p - a),
            (c - b).perp_dot(p - b),
            (a - c).perp_dot(p - c),
        ]
        .map(|d| d * sign);
        d.iter().all(|&d| d > 1e-5)
    };
    let mut left: Vec<usize> = (0..n).collect();
    let mut out = Vec::new();
    while left.len() > 3 {
        let m = left.len();
        let ear = (0..m).find(|&i| {
            let (a, b, c) = (left[(i + m - 1) % m], left[i], left[(i + 1) % m]);
            (poly[b] - poly[a]).perp_dot(poly[c] - poly[b]) * sign > 1e-6
                && !left
                    .iter()
                    .any(|&j| ![a, b, c].contains(&j) && inside(poly[j], poly[a], poly[b], poly[c]))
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
    let longest = tris
        .flat_map(|t| {
            [
                (t[1] - t[0]).length(),
                (t[2] - t[1]).length(),
                (t[0] - t[2]).length(),
            ]
        })
        .fold(0.0, f32::max);
    ((longest / CELL).ceil() as usize).clamp(1, 8)
}

/// Triangle `t` facing `n`, each side cut `cuts` times.
fn cut_tri(g: &mut Geo, mat: Mat, shade: f32, n: Vec3, t: &[Vec3; 3], cuts: usize) {
    let at = |i: usize, j: usize| {
        t[0] + (t[1] - t[0]) * (i as f32 / cuts as f32) + (t[2] - t[0]) * (j as f32 / cuts as f32)
    };
    for i in 0..cuts {
        for j in 0..cuts - i {
            face_to(g, mat, shade, n, &[at(i, j), at(i + 1, j), at(i, j + 1)]);
            if i + j + 1 < cuts {
                face_to(
                    g,
                    mat,
                    shade,
                    n,
                    &[at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)],
                );
            }
        }
    }
}

/// A root: flat-sided, `sides` round, through `points`, `r.0` thick at the first to `r.1` at
/// the last, `flat` of that up and down: one ring at each point, turned to the mean of the
/// lengths either side and carried along so the bends close without collars, capped at both
/// ends. Lit a little brighter on top. One part.
fn tube(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    points: &[Vec3],
    r: (f32, f32),
    flat: f32,
    sides: usize,
) {
    let n = points.len();
    let radii: Vec<f32> = (0..n)
        .map(|i| r.0 + (r.1 - r.0) * i as f32 / (n - 1).max(1) as f32)
        .collect();
    tube_by(g, mat, shade, points, &radii, flat, sides);
}

/// A [`tube`] with its own radius at each of its `points`, so it can swell into knots.
fn tube_by(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    points: &[Vec3],
    radii: &[f32],
    flat: f32,
    sides: usize,
) {
    let n = points.len();
    let rad = |i: usize| radii[i];
    let along: Vec<Vec3> = (0..n)
        .map(|i| (points[(i + 1).min(n - 1)] - points[i.saturating_sub(1)]).normalize_or_zero())
        .collect();
    let up = if along[0].z.abs() > 0.95 {
        Vec3::X
    } else {
        Vec3::Z
    };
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
                let q = [
                    rings[i][k],
                    rings[i][(k + 1) % sides],
                    rings[i + 1][(k + 1) % sides],
                    rings[i + 1][k],
                ];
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
/// face at y = 0 and its back at y = -(`depth.0` + `depth.1` z), so it can thin as it rises,
/// its edges cut back by `bevel` on both faces: each edge not in `open`
/// gets a slope off the face, its side, and a slope onto the back, so the slab reads as hewn
/// stone with a thickness, not a card. The edges in `open` (where it meets another piece, or
/// where the lancet's reveal takes over) get neither. One part.
fn prism_bevel(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    outline: &[Vec2],
    (d0, dz): (f32, f32),
    open: &[usize],
    bevel: f32,
) {
    let n = outline.len();
    let ccw = (0..n)
        .map(|i| outline[i].perp_dot(outline[(i + 1) % n]))
        .sum::<f32>()
        > 0.0;
    // Each edge's inward normal, and how far its face's edge sits in from it.
    let inward: Vec<Vec2> = (0..n)
        .map(|i| {
            let t = (outline[(i + 1) % n] - outline[i]).normalize_or_zero();
            if ccw { t.perp() } else { -t.perp() }
        })
        .collect();
    let cut = |i: usize| if open.contains(&i) { 0.0 } else { bevel };
    // The face's corners: where the two edges' lines, each moved in by its cut, cross.
    let inset: Vec<Vec2> = (0..n)
        .map(|i| {
            let j = (i + n - 1) % n;
            let (na, nb) = (inward[j], inward[i]);
            let (ca, cb) = (cut(j), cut(i));
            let det = na.perp_dot(nb);
            let p = outline[i];
            if det.abs() < 1e-3 {
                return p + nb * cb.max(ca);
            }
            // Solve na·(q - p) = ca, nb·(q - p) = cb.
            let d = vec2(ca * nb.y - cb * na.y, na.x * cb - nb.x * ca) / det;
            p + d.clamp_length_max(bevel * 2.5)
        })
        .collect();
    let back = |p: Vec2, by: f32| vec3(p.x, -(d0 + dz * p.y) + by, p.y);
    let front = |p: Vec2, by: f32| vec3(p.x, -by, p.y);
    let back_n = vec3(0.0, -1.0, -dz).normalize();
    g.one_part(|g| {
        for i in (0..n).filter(|i| !open.contains(i)) {
            let k = (i + 1) % n;
            let out = -inward[i];
            let out3 = vec3(out.x, 0.0, out.y);
            let (a, b, ia, ib) = (outline[i], outline[k], inset[i], inset[k]);
            for (q, hint, tone) in [
                (
                    [
                        front(ia, 0.0),
                        front(ib, 0.0),
                        front(b, bevel),
                        front(a, bevel),
                    ],
                    out3 + Vec3::Y,
                    1.04,
                ),
                (
                    [
                        front(a, bevel),
                        front(b, bevel),
                        back(b, bevel),
                        back(a, bevel),
                    ],
                    out3,
                    1.0,
                ),
                (
                    [back(a, bevel), back(b, bevel), back(ib, 0.0), back(ia, 0.0)],
                    out3 + back_n,
                    0.98,
                ),
            ] {
                let mut nrm = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or_zero();
                if nrm.dot(hint) < 0.0 {
                    nrm = -nrm;
                }
                let q = if (q[1] - q[0]).cross(q[3] - q[0]).dot(nrm) < 0.0 {
                    [q[3], q[2], q[1], q[0]]
                } else {
                    q
                };
                fine_quad(g, mat, shade * tone, nrm, q, |p| vec2(p.x + p.z, p.y), CELL);
            }
        }
        let tris = ear_clip(&inset);
        let caps = |f: &dyn Fn(Vec2) -> Vec3| -> Vec<[Vec3; 3]> {
            tris.iter().map(|t| t.map(|k| f(inset[k]))).collect()
        };
        fine_tris(g, mat, shade, Vec3::Y, &caps(&|p| front(p, 0.0)));
        fine_tris(g, mat, shade, back_n, &caps(&|p| back(p, 0.0)));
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
fn outcrop(
    g: &mut Geo,
    rng: &mut Rng,
    mat: Mat,
    (tone, lid): (f32, f32),
    base: &[Vec2],
    (z0, top): (f32, f32),
    slope: Vec2,
    taper: f32,
    rough: f32,
) {
    outcrop_rim(
        g,
        rng,
        mat,
        (tone, lid),
        base,
        (z0, top),
        slope,
        taper,
        rough,
        0.0,
    );
}

/// [`outcrop`], its top's edge worn back by `rim`.
#[allow(clippy::too_many_arguments)]
fn outcrop_rim(
    g: &mut Geo,
    rng: &mut Rng,
    mat: Mat,
    (tone, lid): (f32, f32),
    base: &[Vec2],
    (z0, top): (f32, f32),
    slope: Vec2,
    taper: f32,
    rough: f32,
    rim: f32,
) {
    let n = base.len();
    let c = base.iter().copied().sum::<Vec2>() / n as f32;
    let mid_f = rng.range(0.42, 0.62);
    let ring = |rng: &mut Rng, f: f32| -> Vec<Vec2> {
        base.iter()
            .map(|&p| {
                let shove = if f > 0.0 {
                    vec2(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)) * rough
                } else {
                    Vec2::ZERO
                };
                c + (p - c) * (1.0 - taper * f) + shove
            })
            .collect()
    };
    let plane = |p: Vec2| top + slope.dot(p - c);
    let r0: Vec<Vec3> = base.iter().map(|p| p.extend(z0)).collect();
    let r1: Vec<Vec3> = ring(rng, mid_f)
        .into_iter()
        .map(|p| p.extend(z0 + (plane(p) - z0) * mid_f + rng.range(-0.5, 0.5) * rough))
        .collect();
    let mut r2: Vec<Vec3> = ring(rng, 1.0)
        .into_iter()
        .map(|p| p.extend(plane(p)))
        .collect();
    // The worn rim: the side's top ring dropped by about `rim`, and the top's edge drawn in by
    // as much, so a bevel runs round between them; one or two corners chipped deeper.
    let mut bevel: Vec<([Vec3; 3], Vec3, f32)> = Vec::new();
    let mut lid_ring = r2.clone();
    if rim > 0.0 {
        let chips = [
            rng.range(0.0, n as f32) as usize,
            rng.range(0.0, n as f32) as usize,
        ];
        let depth: Vec<f32> = (0..n)
            .map(|i| {
                rim * if chips.contains(&i) {
                    rng.range(1.6, 2.2)
                } else {
                    rng.range(0.6, 1.1)
                }
            })
            .collect();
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
            for t in [
                [outer[i], outer[k], inner[k]],
                [outer[i], inner[k], inner[i]],
            ] {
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
    let apex =
        lid_ring.iter().copied().sum::<Vec3>() / n as f32 + Vec3::Z * rough * rng.range(0.3, 1.2);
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
            let from = g.vertices.len();
            cut_tri(g, mat, *shade, *nrm, t, cuts);
            if matches!(mat, Mat::Basalt | Mat::Brownstone) && rim > 0.0 {
                let mut edge = t.iter().filter(|v| lid_ring.contains(v));
                if let (Some(a), Some(b)) = (edge.next(), edge.next()) {
                    tower_rim(g, from, *a, *b);
                }
            }
        }
    });
}

/// The corners of a rectangle of `half` about `c`, turned by `turn`, each corner cut back by
/// about `cut`.
fn squared(rng: &mut Rng, c: Vec2, half: Vec2, turn: f32, cut: f32) -> Vec<Vec2> {
    let mut k = || cut * rng.range(0.5, 1.3);
    let (hx, hy) = (half.x, half.y);
    let (a, b, cc, d) = (k(), k(), k(), k());
    [
        vec2(-hx + a, -hy),
        vec2(hx - b, -hy),
        vec2(hx, -hy + b),
        vec2(hx, hy - cc),
        vec2(hx - cc, hy),
        vec2(-hx + d, hy),
        vec2(-hx, hy - d),
        vec2(-hx, -hy + a),
    ]
    .into_iter()
    .map(|p| c + Vec2::from_angle(turn).rotate(p))
    .collect()
}

/// The shrine's slab (slab frame: +x towards the painting's left, +y towards the camera): the
/// y of its face, and its depth behind that, about 10.4 at the door panel's foot thinning to 4
/// at the apex, a wedge from the side as the turnaround paints it, as `a + b z`.
const SHRINE_FRONT: f32 = -1.0;
const SHRINE_DEPTH: (f32, f32) = (13.0, -0.16);
/// The top of the opening under the door panel: a settler (4.5 tall) walks through it into the
/// yard with room to spare.
const SHRINE_LINTEL: f32 = 7.6;
const SHRINE_APEX: f32 = 48.8;
const LANCET_TOP: f32 = 44.4;
/// One axis runs between the jambs, through the disc and lancet to the peak.
const SHRINE_AXIS: f32 = (9.3 - 0.9) * 0.5;
/// The sealed door: its middle across and up, and its radius. Big, as painted, filling the
/// panel nearly edge to edge and sitting low on a thin lintel over the opening, with as much
/// stone left of its rim as right.
const SHRINE_DOOR: (f32, f32, f32) = (SHRINE_AXIS, SHRINE_LINTEL + 1.9 + 6.9, 6.9);
/// The front is a chord of the courtyard circle. Both ends of the wall
/// meet the plane of the gate, equally far from the passage.
const SHRINE_ORIGIN: Vec2 = vec2(SHRINE_AXIS, 0.0);
const SHRINE_COURT: Vec2 = vec2(SHRINE_AXIS, -19.4);
const SHRINE_RADIUS: f32 = 24.5;
/// How many blocks the wall ring's courses are long.
const SHRINE_WALL_N: usize = 40;
/// The low rock the right tree stands on: (middle, half size, top).
const SHRINE_LEDGE: (Vec2, Vec2, f32) = (vec2(-12.4, 10.2), vec2(3.8, 3.2), 3.6);

/// The stones of the low wall ring round the yard behind the shrine (slab frame): for each
/// block of its bottom course, its middle and the angle it runs along.
fn shrine_wall() -> impl Iterator<Item = (Vec2, f32)> {
    (0..SHRINE_WALL_N).map(|i| shrine_wall_at(i as f32 + 0.5))
}

/// Clockwise arc through the back of the yard between the two buttresses.
fn shrine_wall_step() -> f32 {
    let half_gap = ((SHRINE_FRONT - SHRINE_COURT.y) / SHRINE_RADIUS).acos();
    (TAU - 2.0 * half_gap) / SHRINE_WALL_N as f32
}

/// Centre and clockwise tangent at a fractional block along the wall.
fn shrine_wall_at(k: f32) -> (Vec2, f32) {
    let angle = -FRAC_PI_2 + (SHRINE_WALL_N as f32 * 0.5 - k) * shrine_wall_step();
    (
        SHRINE_COURT + Vec2::from_angle(angle) * SHRINE_RADIUS,
        angle - FRAC_PI_2,
    )
}

/// The faceted blocks flanking the shrine's slab (slab frame): (middle, half size, turn, top
/// over the middle, its tip, how it narrows, tone). The painting's right: the tall block in
/// front of the slab's right side, its top at the door's middle and falling to the right, a
/// low one before it and one behind. The painting's left: the great block under the ivy, a
/// tall step on its inner shoulder against the slab, and a lower one outside it.
const SHRINE_BLOCKS: [(Vec2, Vec2, f32, f32, Vec2, f32, f32); 8] = [
    // The right buttress in two chunky terraces stepping down and forward, their tops near
    // flat and mossy.
    (
        vec2(-11.6, 5.6),
        vec2(4.6, 3.0),
        0.05,
        8.4,
        vec2(0.08, 0.03),
        0.1,
        0.98,
    ),
    (
        vec2(-9.2, 2.6),
        vec2(4.2, 3.2),
        -0.1,
        15.0,
        vec2(0.12, 0.04),
        0.12,
        1.02,
    ),
    (
        vec2(-5.6, 10.6),
        vec2(2.8, 2.4),
        -0.2,
        6.8,
        vec2(0.25, 0.2),
        0.2,
        0.94,
    ),
    (
        vec2(-3.9, 14.0),
        vec2(1.5, 1.3),
        0.5,
        3.2,
        vec2(0.2, 0.1),
        0.25,
        0.95,
    ),
    (
        vec2(18.9, 1.0),
        vec2(5.2, 4.6),
        -0.05,
        17.5,
        vec2(-0.34, 0.08),
        0.16,
        1.0,
    ),
    (
        vec2(15.4, -0.4),
        vec2(3.35, 3.6),
        0.3,
        29.0,
        vec2(-0.5, 0.12),
        0.14,
        1.02,
    ),
    (
        vec2(25.0, 4.6),
        vec2(3.2, 2.8),
        0.3,
        5.4,
        vec2(-0.3, 0.12),
        0.2,
        0.95,
    ),
    (
        vec2(-17.8, -2.0),
        vec2(2.8, 3.0),
        0.4,
        5.5,
        vec2(0.3, 0.0),
        0.22,
        0.93,
    ),
];
/// The fallen boulders out front: (middle, half size, top, tip): two at the left front and
/// three at the right front, clear of the path.
const SHRINE_BOULDERS: [(Vec2, Vec2, f32, Vec2); 5] = [
    (vec2(17.5, 10.5), vec2(2.9, 2.5), 3.8, vec2(-0.27, 0.1)),
    (vec2(12.2, 14.4), vec2(2.1, 1.9), 3.4, vec2(0.2, 0.14)),
    (vec2(-4.4, 19.6), vec2(1.9, 1.7), 3.0, vec2(-0.15, 0.16)),
    (vec2(-8.2, 16.0), vec2(2.4, 2.1), 3.4, vec2(0.25, 0.1)),
    (vec2(-17.0, 9.0), vec2(2.4, 2.1), 3.0, vec2(0.3, 0.05)),
];

/// The shrine yard's ochre-olive grass, and the duller grass its rim fades into.
const YARD: [u8; 3] = [170, 150, 66];
const YARD_EDGE: [u8; 3] = [122, 150, 62];
/// The olive leaves of the shrine's ivy and clumps: lit tops, and the darker sides under them.
const IVY: (Vec3, Vec3) = (vec3(180.0, 157.0, 65.0), vec3(132.0, 116.0, 45.0));

/// Woodland: a warm brown slab in a forest clearing, its pointed top split by a tall lancet
/// opening, the right half of the point broken down in steps. A sealed round stone door is set
/// in it over an opening at its foot, thin violet marks on its rim, and violet mist seeps from
/// the top of the door's seam up through the lancet. Great faceted blocks flank it, roots grip
/// them and ivy climbs its left edge in overlapping sprays; behind it a low ruined wall rings a
/// yard.
///
/// Built facing +y with its width along x (+x the painting's left), then turned to face the
/// painting's view, as the harbour light is.
fn shrine(ground: &dyn Fn(Vec2) -> f32) -> RuinModel {
    let hillside = |p: Vec2| ground(shrine_point(p)).max(0.0);
    let mut g = Geo::default();
    let mut rng = Rng::new(0x5_421e);
    let stone = Mat::Brownstone;
    let start = g.vertices.len();

    // The slab, its face at y = 0 and moved forward after: two legs, and over them the door
    // panel and the pointed top split by the lancet, cut in two halves down the lancet's
    // middle and the door. It thins from the foot to the apex, its face flat and its back
    // sloping, every outer edge bevelled on both faces. One part, so no ink crosses it.
    let (d0, dz) = SHRINE_DEPTH;
    let depth = |z: f32| d0 + dz * z;
    let foot = depth(SHRINE_LINTEL);
    // Height and half-width of the opening. The reveal slopes in from both faces.
    const REVEAL: f32 = 1.9;
    const BEVEL: f32 = 0.8;
    let lancet = [
        (24.9, 0.0),
        (25.25, 0.8),
        (26.5, 1.8),
        (29.0, 2.95),
        (32.6, 3.8),
        (36.8, 3.75),
        (40.4, 2.8),
        (43.2, 1.15),
        (LANCET_TOP, 0.0),
    ]
    .map(|(z, w)| (z, SHRINE_AXIS + w, SHRINE_AXIS - w));
    let (mid, half) = (vec2(SHRINE_AXIS, 34.65), vec2(3.92, 9.75));
    // Under its middle the reveal and frame drawn in, so its point reaches down close to the
    // disc's groove.
    let lo = move |p: Vec2| if p.y < mid.y { 0.45 } else { 1.0 };
    let wide = |p: Vec2| mid + (p - mid) * (half + vec2(REVEAL, REVEAL * lo(p))) / half;
    let apex = vec2(SHRINE_AXIS, SHRINE_APEX);
    g.one_part(|g| {
        // The legs set back under the door panel on both faces, so its lintel overhangs them.
        // Each a broad dressed post, wider at its foot, its edges deeply chamfered.
        for (x0, x1, inner) in [(9.3, 12.1, -1.0), (-3.7, -0.9, 1.0)] {
            let from = g.vertices.len();
            let flare = 0.35;
            let post = [
                vec2(x0 - flare, -2.0),
                vec2(x1 + flare, -2.0),
                vec2(x1 + flare, 0.2),
                vec2(x1, 1.6),
                vec2(x1, SHRINE_LINTEL),
                vec2(x0, SHRINE_LINTEL),
                vec2(x0, 1.6),
                vec2(x0 - flare, 0.2),
            ];
            // Set well back on both faces behind the jamb standing at its inner edge (built after),
            // so the doorway steps back from its opening into the side masses.
            // Deep enough behind it that the jamb's outer side shows as a return of its own.
            let back = 1.8;
            prism_bevel(
                g,
                stone,
                0.96,
                &post,
                (foot - back * 2.0, 0.0),
                &[0, 4],
                BEVEL * 1.7,
            );
            pose(g, from, Quat::IDENTITY, -Vec3::Y * back);
            // Carved out of one stone with the panel: no courses, a long fracture slanting down
            // the part of its face that shows beside the jamb. Not on the right, where it would
            // run along the pier's edge as a second line.
            if inner < 0.0 {
                let m = x1 - 0.6;
                shrine_seam(
                    g,
                    stone,
                    &[
                        vec3(m + 0.3 * inner, -back, 6.2),
                        vec3(m - 0.1 * inner, -back, 4.0),
                        vec3(m - 0.35 * inner, -back, 1.6),
                    ],
                    Vec3::Y,
                    0.14,
                );
            }
        }
        // The left arm: straight up its outer edge, then one clean slope to the apex.
        let mut left = vec![
            vec2(SHRINE_AXIS, SHRINE_LINTEL),
            vec2(12.9, SHRINE_LINTEL),
            vec2(12.9, 14.2),
            vec2(12.3, 14.9),
            vec2(12.4, 16.3),
            vec2(12.9, 16.8),
            vec2(12.9, 27.6),
            vec2(12.1, 33.4),
            vec2(11.4, 38.6),
            vec2(10.9, 39.5),
            vec2(10.3, 39.6),
            vec2(9.8, 42.6),
            apex,
        ];
        // Over the left jamb the lintel's underside runs on into it, unbevelled.
        left.insert(1, vec2(9.3, SHRINE_LINTEL));
        let top_seam = left.len() - 1;
        left.extend(lancet.iter().rev().map(|&(z, l, _)| wide(vec2(l, z))));
        // The two halves meet under the lancet (down through the door) and over it (up to
        // the apex); the lancet's own edges are the reveal's.
        let open: Vec<usize> = [1].into_iter().chain(top_seam..left.len()).collect();
        prism_bevel(g, stone, 1.0, &left, SHRINE_DEPTH, &open, BEVEL);
        // The right half: up the lancet's right side to the apex, then a short clean slope;
        // under it the arm is broken off in steps, the broken blocks set on after.
        let mut right = vec![vec2(SHRINE_AXIS, SHRINE_LINTEL)];
        right.extend(lancet.iter().map(|&(z, _, r)| wide(vec2(r, z))));
        // Clear of the lancet's moulded frame all the way down, with one clean chip knocked
        // out of its shoulder.
        right.extend([
            apex,
            vec2(2.6, 47.6),
            vec2(1.0, 46.4),
            vec2(0.4, 45.6),
            vec2(-0.3, 45.5),
            vec2(-1.0, 43.8),
            vec2(-2.8, 39.8),
            vec2(-3.9, 35.4),
            vec2(-3.9, 19.2),
            vec2(-3.3, 18.6),
            vec2(-3.2, 17.4),
            vec2(-3.9, 16.6),
            vec2(-3.9, SHRINE_LINTEL),
            vec2(-0.9, SHRINE_LINTEL),
        ]);
        let open: Vec<usize> = (0..=lancet.len()).chain([right.len() - 2]).collect();
        prism_bevel(g, stone, 1.0, &right, SHRINE_DEPTH, &open, BEVEL);
        // The reveal: round the lancet, a slope in from each face and the opening's own sides
        // between them.
        let mut ring: Vec<Vec2> = lancet.iter().map(|&(z, l, _)| vec2(l, z)).collect();
        ring.extend(
            lancet[1..lancet.len() - 1]
                .iter()
                .rev()
                .map(|&(z, _, r)| vec2(r, z)),
        );
        let inset = 1.6;
        let n = ring.len();
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            let (ea, eb) = (wide(a), wide(b));
            let at = |p: Vec2, y: f32| vec3(p.x, y, p.y);
            for (q, tone) in [
                (
                    [at(ea, 0.0), at(eb, 0.0), at(b, -inset), at(a, -inset)],
                    0.96,
                ),
                (
                    [
                        at(a, -inset),
                        at(b, -inset),
                        at(b, inset - depth(b.y)),
                        at(a, inset - depth(a.y)),
                    ],
                    0.9,
                ),
                (
                    [
                        at(a, inset - depth(a.y)),
                        at(b, inset - depth(b.y)),
                        at(eb, -depth(eb.y)),
                        at(ea, -depth(ea.y)),
                    ],
                    0.96,
                ),
            ] {
                let c = (q[0] + q[1] + q[2] + q[3]) * 0.25;
                let mut nrm = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or_zero();
                if nrm.dot(vec3(mid.x, c.y, mid.y) - c) < 0.0 {
                    nrm = -nrm;
                }
                let q = if (q[1] - q[0]).cross(q[3] - q[0]).dot(nrm) < 0.0 {
                    [q[3], q[2], q[1], q[0]]
                } else {
                    q
                };
                // The front's inner right bevel turned to the light, catching it warm.
                let tone = if nrm.x > 0.3 && c.y > -1.2 {
                    tone * 1.12
                } else {
                    tone
                };
                // Each stretch its own broad plane, a little lighter or darker than the next.
                let tone = tone * (0.92 + 0.16 * hash01(i as u32 * 0x9E3 + 5));
                fine_quad(g, stone, tone, nrm, q, |p| vec2(p.x + p.z, p.y), CELL);
            }
            // The front arch is built up in wedge stones. Each stands out
            // a little differently, with a worn arris and a cut back to the
            // bed at each end. Keep the sill low where it meets the seal.
            for back in [false, true] {
                let raised = !back && a.y.min(b.y) >= 26.5;
                let width = |p: Vec2| if !back && p.y > 26.5 { 1.35 } else { 0.7 };
                let frame = |p: Vec2| {
                    mid + (p - mid)
                        * (half + vec2(REVEAL + width(p), (REVEAL + width(p) * 0.5) * lo(p)))
                        / half
                };
                let at = |p: Vec2, proud: f32| {
                    if back {
                        vec3(p.x, -depth(p.y) - proud, p.y)
                    } else {
                        vec3(p.x, proud, p.y)
                    }
                };
                let face_n = if back { -Vec3::Y } else { Vec3::Y };
                let lift = if raised {
                    0.63 + 0.38 * hash01(i as u32 + 17)
                } else {
                    0.32
                };
                let profile = |t: f32, h: f32| {
                    let outer = frame(a).lerp(frame(b), t);
                    let inner = ea.lerp(eb, t);
                    [
                        at(outer, 0.02),
                        at(inner.lerp(outer, 0.76), h * 0.83),
                        at(inner.lerp(outer, 0.28), h),
                        at(inner, 0.0),
                    ]
                };
                let cut = if raised { 0.19 / a.distance(b) } else { 0.0 };
                let bed = |p: Vec2| if !back && p.y > 26.5 { 0.10 } else { 0.32 };
                let sections = [
                    profile(0.0, bed(a)),
                    profile(cut, lift),
                    profile(1.0 - cut, lift),
                    profile(1.0, bed(b)),
                ];
                for (j, pair) in sections.windows(2).enumerate() {
                    if !raised && j != 1 {
                        continue;
                    }
                    for (k, tone) in [0.94, 1.07, 0.95].into_iter().enumerate() {
                        let [u, v] = [pair[0], pair[1]];
                        let q = [u[k], v[k], v[k + 1], u[k + 1]];
                        let mut nrm = (q[2] - q[0]).cross(q[3] - q[1]).normalize_or_zero();
                        if nrm.dot(face_n) < 0.0 {
                            nrm = -nrm;
                        }
                        face_to(g, stone, if j == 1 { tone } else { 0.84 }, nrm, &q);
                    }
                }
            }
        }
        // The dressed joints, cut in on both faces: the voussoirs round the lancet, radial to
        // its curve.
        let back_at = |x: f32, z: f32| vec3(x, -depth(z), z);
        let back_n = vec3(0.0, -1.0, -dz).normalize();
        let joints: [&[(f32, f32)]; 2] = [
            &[
                (wide(vec2(SHRINE_AXIS + 3.85, 36.8)).x + 0.9, 36.8 + 0.4),
                (10.2, 37.5),
                (11.6, 37.8),
            ],
            &[
                (wide(vec2(SHRINE_AXIS + 2.9, 30.4)).x + 0.9, 30.4 - 0.5),
                (9.9, 29.7),
                (12.2, 29.4),
            ],
        ];
        for line in joints {
            let front: Vec<Vec3> = line.iter().map(|&(x, z)| vec3(x, 0.0, z)).collect();
            shrine_joint(g, stone, &front, Vec3::Y);
            let back: Vec<Vec3> = line.iter().map(|&(x, z)| back_at(x, z)).collect();
            shrine_joint(g, stone, &back, back_n);
        }
        // Where the left arm springs from the door panel, a chip out of the edge.
        shrine_chip(
            g,
            stone,
            vec3(12.3 - BEVEL, 0.0, 26.3),
            Vec3::Y,
            -Vec3::X,
            0.55,
        );
        // The cheeks either side of the door and the lancet, and the arch's shoulders, broken
        // into chiselled planes: each a facet tipped off the face, a narrow riser along one edge
        // where the face broke back to it; and a few long fractures slanting across them.
        // (x, z corners; its tilt across, out and up; the riser's width.)
        let facets = [
            // Right of the door and the lancet: two broad planes, up to the arch's shoulder.
            // (Kept off the lancet's moulded frame.)
            (
                [(-3.0, 23.4), (0.6, 24.0), (-1.2, 26.4), (-3.0, 27.2)],
                vec3(-0.18, 0.0, 0.14),
                0.0,
            ),
            (
                [(-3.0, 27.2), (-1.2, 26.4), (-3.2, 32.4), (-3.6, 33.6)],
                vec3(0.12, 0.0, -0.1),
                0.0,
            ),
            // Left of the door, up to its shoulder.
            (
                [(12.1, 19.9), (12.1, 23.0), (11.2, 22.6), (11.5, 20.6)],
                vec3(0.3, 0.0, 0.15),
                0.18,
            ),
            (
                [(11.2, 22.6), (12.1, 23.0), (12.1, 25.8), (9.8, 25.0)],
                vec3(-0.2, 0.0, -0.2),
                0.0,
            ),
            (
                [(9.8, 25.0), (12.1, 25.8), (12.1, 26.0), (8.4, 25.9)],
                vec3(0.15, 0.0, 0.35),
                0.08,
            ),
            // Up the left arm beside the lancet.
            (
                [(9.6, 27.4), (12.1, 26.8), (12.1, 29.4), (10.2, 29.8)],
                vec3(0.3, 0.0, -0.15),
                0.2,
            ),
            (
                [(10.4, 30.8), (11.8, 30.6), (11.7, 34.8), (10.5, 34.2)],
                vec3(-0.25, 0.0, 0.2),
                0.0,
            ),
            (
                [(9.9, 37.6), (11.0, 37.4), (10.6, 39.4), (9.7, 39.6)],
                vec3(0.3, 0.0, 0.2),
                0.0,
            ),
            // Over the lancet's point.
            (
                [(3.4, 46.6), (5.4, 46.7), (4.6, 47.9), (3.8, 47.5)],
                vec3(0.2, 0.0, 0.2),
                0.0,
            ),
            (
                [(5.4, 46.7), (6.8, 45.8), (6.0, 46.7), (4.6, 47.9)],
                vec3(-0.15, 0.0, 0.1),
                0.0,
            ),
        ];
        for (pts, tilt, riser) in facets {
            let pts: Vec<Vec3> = pts.iter().map(|&(x, z)| vec3(x, 0.0, z)).collect();
            shrine_facet(g, stone, Vec3::Y, &pts, tilt, riser);
        }
        for line in [
            &[(11.7, 33.0), (10.9, 32.4), (10.5, 31.6)][..],
            // Under the disc, either side, a joint from the panel's edge down to the lintel, so
            // its corners read as dressed blocks fitted round the door.
            &[
                (12.9, 10.9),
                (11.7, 10.5),
                (11.0, 9.0),
                (10.9, SHRINE_LINTEL + BEVEL),
            ][..],
            // On the right it ends behind the header's top, so the two meet in one line.
            &[(-3.9, 11.6), (-2.6, 11.0), (-2.3, 9.7)][..],
        ] {
            let front: Vec<Vec3> = line.iter().map(|&(x, z)| vec3(x, 0.0, z)).collect();
            shrine_joint(g, stone, &front, Vec3::Y);
        }
    });
    // The header: one thick, irregular stone bearing on the two jambs, standing only a little
    // out of the panel on both faces, its top rising to the disc's seam and following it round
    // from under it, unbevelled there so no shelf or band of panel lies between them (thin
    // under the disc, thick at its ends), so it reads as the panel's own stone carried down to
    // the passage rather than a beam laid across. The opening's upper corners
    // chamfered off, unevenly, the chamfers running through the passage's depth. Its own part,
    // so it is outlined against the panel and the jambs. At each end it stands further out
    // and turns back into the wall in a short return, seated on its jamb's impost. A chip
    // out of the left chamfer's foot and one under it.
    let l0 = SHRINE_LINTEL - 0.05;
    g.one_part(|g| {
        let from = g.vertices.len();
        let out = 0.45;
        let header = [
            // Its right end run on into the pier beside it, so they meet in one line (and no
            // further, so behind it stays within the panel's edge).
            vec2(-3.8, l0 + 0.1),
            vec2(-0.9, l0),
            vec2(-0.9, l0 - 0.85),
            vec2(0.35, l0 - 0.05),
            // Two shallow losses in the lower edge, one split and one broad flake.
            vec2(1.35, l0),
            vec2(1.93, l0 + 0.34),
            vec2(2.35, l0 + 0.09),
            vec2(5.4, l0 + 0.03),
            vec2(6.6, l0 + 0.42),
            vec2(7.05, l0 + 0.36),
            vec2(7.62, l0),
            vec2(8.5, l0 - 0.1),
            vec2(9.3, l0 - 0.6),
            vec2(9.3, l0),
            vec2(11.3, l0 + 0.15),
            vec2(11.3, 9.5),
            vec2(10.0, 9.95),
        ];
        // Up to the seam's outer edge and round under it, a little either side of the passage.
        let (cx, cz, cr) = SHRINE_DOOR;
        let (seam, reach) = (cr + 0.2, 42.5_f32.to_radians());
        let arc_from = header.len();
        let mut header = header.to_vec();
        header.extend((0..=10).map(|i| {
            let a = reach * (1.0 - i as f32 / 5.0);
            vec2(cx + seam * a.sin(), cz - seam * a.cos())
        }));
        let arc_to = header.len() - 1;
        header.extend([vec2(-1.4, 10.05), vec2(-3.8, 9.6)]);
        let open: Vec<usize> = (arc_from..arc_to).collect();
        // Its edges bevelled broad, so round its underside it reads as a block with depth.
        prism_bevel(
            g,
            stone,
            1.06,
            &header,
            (foot + out * 2.0, 0.0),
            &open,
            0.75,
        );
        pose(g, from, Quat::IDENTITY, Vec3::Y * out);
        // Front: a big bite out of the left chamfer's foot, a small one over the right jamb.
        shrine_chip(
            g,
            stone,
            vec3(-0.45, out, l0 - 0.35),
            Vec3::Y,
            vec3(1.0, 0.0, 1.0).normalize(),
            0.75,
        );
        // Under it, one bite out of the soffit's back edge by the right chamfer.
        shrine_chip(
            g,
            stone,
            vec3(7.9, -foot - out + 0.45, l0 - 0.05),
            -Vec3::Z,
            Vec3::Y,
            0.55,
        );
        // Its ends over the jambs: the stone standing further out of both faces, only lightly
        // bevelled, so each end shows a return turning back into the wall, and the header
        // reads as one block laid over its bearings, not a facing.
        for end in [
            [
                vec2(-2.5, l0),
                vec2(-0.9, l0),
                vec2(-0.9, 9.8),
                vec2(-2.5, 9.6),
            ],
            [
                vec2(9.3, l0),
                vec2(10.9, l0),
                vec2(10.9, 9.5),
                vec2(9.3, 9.85),
            ],
        ] {
            let from = g.vertices.len();
            let proud = 0.7;
            prism_bevel(g, stone, 1.08, &end, (foot + proud * 2.0, 0.0), &[], 0.3);
            pose(g, from, Quat::IDENTITY, Vec3::Y * proud);
        }
    });
    // The jambs: a dressed stone up each side of the passage to the lintel's underside, set a
    // little back from both faces (so the header overhangs it and its bevelled underside shows
    // in front of it, round into the passage) and standing well forward of the post behind
    // it, so its outer side is a return of its own; its upright edges deeply chamfered. Two of its front corners broken away, one by the passage and one by its outer
    // side, at heights staggered side to side: each a deep bevelled bite carrying round the
    // corner from the face along the side, its chamfer widening into it and narrowing out
    // again with no overhang, so it stays lit and the stone's own outline runs on unbroken
    // round it. No joints or flakes laid over it.
    for (edge, inner) in [(9.3_f32, -1.0_f32), (-0.9, 1.0)] {
        g.one_part(|g| {
            let out = edge - inner * 1.5;
            let (lo, hi) = (edge.min(out), edge.max(out));
            // Its plan (x, and y back from the face), the front corner on side `chip` broken `k`
            // of the way in (0 its plain chamfer): further along the side than across the face,
            // hollowed between. Its faces `set` back from the panel's.
            let (c, set) = (0.55, 0.7);
            let plan = |chip: f32, k: f32| {
                let corner = |sx: f32, inw: f32| {
                    let k = if chip == sx { k } else { 0.0 };
                    let at = |(a, b): (f32, f32), (x, y): (f32, f32)| {
                        vec2(sx + inw * (a + (x - a) * k), -set - (b + (y - b) * k))
                    };
                    vec![
                        at((0.0, c), (0.0, 1.3)),
                        at((c * 0.5, c * 0.5), (0.55, 0.6)),
                        at((c, 0.0), (0.7, 0.0)),
                    ]
                };
                let mut p = corner(lo, 1.0);
                p.extend(corner(hi, -1.0).into_iter().rev());
                let back = -foot + set;
                p.extend([
                    vec2(hi, back + c),
                    vec2(hi - c, back),
                    vec2(lo + c, back),
                    vec2(lo, back + c),
                ]);
                p
            };
            // (the side broken, the break's foot and top), its deepest a little under halfway.
            let breaks = if inner < 0.0 {
                [(out, 1.0, 2.6), (edge, 4.2, 5.9)]
            } else {
                [(edge, 2.0, 3.7), (out, 4.9, 6.4)]
            };
            let mut under = -2.0;
            for (sx, za, zb) in breaks {
                let zm = za + (zb - za) * 0.45;
                shrine_course(
                    g,
                    stone,
                    1.06,
                    (&plan(sx, 0.0), under),
                    (&plan(sx, 0.0), za),
                );
                shrine_course(g, stone, 1.06, (&plan(sx, 0.0), za), (&plan(sx, 1.0), zm));
                shrine_course(g, stone, 1.06, (&plan(sx, 1.0), zm), (&plan(sx, 0.0), zb));
                under = zb;
            }
            shrine_course(
                g,
                stone,
                1.06,
                (&plan(lo, 0.0), under),
                (&plan(lo, 0.0), l0),
            );
            // The bearings step out of the recessed jambs. A worn bevel at
            // the bed leaves a shadow joint under each projecting lintel end.
            // Keep the passage edge fixed even where a corner has sheared off.
            let cap = |reach: f32, a: f32, b: f32| {
                let back = -foot - reach;
                [
                    vec2(lo, reach - a),
                    vec2(lo + a, reach),
                    vec2(hi - b, reach),
                    vec2(hi, reach - b),
                    vec2(hi, back + b),
                    vec2(hi - b, back),
                    vec2(lo + a, back),
                    vec2(lo, back + a),
                ]
            };
            let (a, b, rise, reach) = if inner < 0.0 {
                (0.62, 0.21, 0.74, 0.58)
            } else {
                (0.24, 0.38, 0.53, 0.46)
            };
            let jamb = cap(-set, c, c);
            let flare = cap(reach, a, b);
            let bed = cap(reach - 0.21, a + 0.06, b + 0.08);
            shrine_course(g, stone, 1.04, (&jamb, l0 - 1.32), (&flare, l0 - rise));
            shrine_course(g, stone, 1.12, (&flare, l0 - rise), (&flare, l0 - 0.17));
            shrine_course(g, stone, 0.75, (&flare, l0 - 0.17), (&bed, l0));
        });
    }
    // The top chiselled narrow front to back: over z 38 both faces lean in towards the slab's
    // middle, so the apex is a ridge, not a broad flat cap.
    for v in &mut g.vertices[start..] {
        let z = v.position.z;
        let k = ((z - 36.0) / (apex.y - 36.0)).clamp(0.0, 1.0).powf(1.4) * 0.45;
        let mid_y = -depth(z) * 0.5;
        v.position.y += (mid_y - v.position.y) * k;
    }
    // Under the door panel's left end, a block filling the gap between the post and the
    // great block beside it, set back under the panel.
    let mut fill = Rng::new(0x5_f111);
    let base = squared(&mut fill, vec2(13.3, -4.2), vec2(1.5, 3.4), 0.0, 0.5);
    outcrop_rim(
        &mut g,
        &mut fill,
        stone,
        (0.92, 1.06),
        &base,
        (-2.0, 8.2),
        vec2(-0.1, 0.0),
        0.06,
        0.16,
        0.4,
    );

    // The sealed door on both faces: a disc of the panel's own stone, standing proud of it
    // inside one narrow dark seam (a hair of face, a shaded wall, a dark floor and the disc's
    // own bevelled edge), the seam glowing faintly violet over its top, and on the front
    // tapered violet ticks inlaid across the seam and the disc's edge. One part, so no ink
    // rings it.
    let (door_x, door_z, door_r) = SHRINE_DOOR;
    let disc_from = g.vertices.len();
    let back_n = vec3(0.0, -1.0, -dz).normalize();
    for (y, n) in [(0.0, Vec3::Y), (-(d0 + dz * door_z), back_n)] {
        let front = y == 0.0;
        let c = vec3(door_x, y, door_z);
        let up = (Vec3::Z - n * n.z).normalize();
        let side = n.cross(up);
        let rad = |a: f32| -side * a.cos() + up * a.sin();
        let at = |a: f32, (r, h): (f32, f32)| c + n * h + rad(a) * r;
        let r = door_r;
        // The disc stands proud of the groove, its edge bevelled, so it shows in relief from
        // the side.
        // Seated low, its ring a single narrow seam rather than a raised bezel.
        let lift = 0.45;
        let profile = [
            (r + 0.22, 0.025),
            (r + 0.18, 0.025),
            (r + 0.14, 0.02),
            (r + 0.02, 0.02),
            (r - 0.2, lift),
        ];
        // The disc sits a shade darker than the panel, including its bevel.
        let face = if front { 0.82 } else { 0.94 };
        let tones = [1.0, 0.55, 0.5, face];
        const SEGS: usize = 48;
        g.one_part(|g| {
            for k in 0..SEGS {
                let (a, b) = (
                    k as f32 / SEGS as f32 * TAU,
                    (k + 1) as f32 / SEGS as f32 * TAU,
                );
                let m = (a + b) * 0.5;
                // The groove's floor lit violet only at the top, where the vapour seeps out.
                let glow = (m - FRAC_PI_2).abs() < 0.38;
                // Brighter on the back, as the back painting has it.
                let groove_glow = if front { 0.66 } else { 0.7 };
                for w in 0..4 {
                    let (p0, p1) = (profile[w], profile[w + 1]);
                    let (dr, dh): (f32, f32) = (p1.0 - p0.0, p1.1 - p0.1);
                    let nrm = (rad(m) * dh.abs() * -dr.signum() * dh.signum() + n * dr.abs())
                        .normalize_or_zero();
                    let nrm = if dh == 0.0 { n } else { nrm };
                    let (mat, tone) = if w == 2 && glow {
                        (Mat::RuneViolet, groove_glow)
                    } else {
                        (stone, tones[w])
                    };
                    face_to(
                        g,
                        mat,
                        tone,
                        nrm,
                        &[at(a, p0), at(b, p0), at(b, p1), at(a, p1)],
                    );
                }
                // The disc's face in small cells, so the shade traced at its corners doesn't
                // smear into spokes.
                // Of a piece with the panel: only a soft broad swell across it, no speckle cell to
                // cell and no paler rings, so it reads as the same stone, not a fitted medallion.
                for j in 0..6 {
                    let (r0, r1) = (
                        profile[4].0 * j as f32 / 6.0,
                        profile[4].0 * (j + 1) as f32 / 6.0,
                    );
                    let q = at(m, ((r0 + r1) * 0.5, lift));
                    let mottle = 1.0
                        + 0.03
                            * (q.x * 0.45 + q.z * 0.3).sin()
                            * (q.x * 0.25 - q.z * 0.55 + q.y).cos()
                        + 0.012 * (q.x * 1.3 + q.z * 0.9).sin();
                    let tone = face * mottle;
                    if j == 0 {
                        face_to(
                            g,
                            stone,
                            tone,
                            n,
                            &[c + n * lift, at(a, (r1, lift)), at(b, (r1, lift))],
                        );
                    } else {
                        face_to(
                            g,
                            stone,
                            tone,
                            n,
                            &[
                                at(a, (r0, lift)),
                                at(a, (r1, lift)),
                                at(b, (r1, lift)),
                                at(b, (r0, lift)),
                            ],
                        );
                    }
                }
            }
            if front {
                for k in 0..4 {
                    let a = k as f32 * FRAC_PI_2;
                    let t = n.cross(rad(a));
                    let w = |r: f32, half: f32, h: f32| {
                        [
                            c + rad(a) * r - t * half + n * h,
                            c + rad(a) * r + t * half + n * h,
                        ]
                    };
                    // Narrow, sharply tapered grooves etched flush into the groove's chamfer and
                    // the disc, a soft violet glow in each, a dark lip a hair under it, so it
                    // reads as cut in and still shows from afar.
                    let lip = |r: f32, half: f32, h: f32| w(r, half + 0.06, h - 0.01);
                    let ([o0, o1], [m0, m1], [i0, i1]) = (
                        lip(r + 0.4, 0.1, 0.1),
                        lip(r - 0.2, 0.07, lift + 0.04),
                        lip(r - 1.6, 0.0, lift + 0.04),
                    );
                    face_to(g, stone, 0.3, n, &[o0, o1, m1, m0]);
                    face_to(g, stone, 0.3, n, &[m0, m1, i1, i0]);
                    let ([o0, o1], [m0, m1], [i0, i1]) = (
                        w(r + 0.32, 0.1, 0.1),
                        w(r - 0.2, 0.07, lift + 0.04),
                        w(r - 1.5, 0.0, lift + 0.04),
                    );
                    face_to(g, Mat::RuneViolet, 1.0, n, &[o0, o1, m1, m0]);
                    face_to(g, Mat::RuneViolet, 1.0, n, &[m0, m1, i1, i0]);
                }
                // A dark split with a narrow, sunlit broken lip. Carry each bank
                // through the turns and pinch it off as it runs into sound stone.
                let mut split = |line: &[(f32, f32)], width: f32| {
                    let pts: Vec<_> = line
                        .iter()
                        .map(|&(deg, d)| at(deg.to_radians(), (d, lift + 0.035)))
                        .collect();
                    let bank = |i: usize| {
                        let tangent = pts[(i + 1).min(pts.len() - 1)] - pts[i.saturating_sub(1)];
                        let t = i as f32 / (pts.len() - 1) as f32;
                        let edge = n.cross(tangent.normalize()) * width * (1.0 - t * t);
                        [pts[i] - edge * 0.5, pts[i] + edge * 0.5, pts[i] + edge]
                    };
                    for i in 1..pts.len() {
                        let ([a, b, c], [d, e, f]) = (bank(i - 1), bank(i));
                        let count = if i + 1 == pts.len() { 3 } else { 4 };
                        face_to(g, stone, 0.43, n, &[a, b, e, d][..count]);
                        face_to(g, stone, 1.07, n, &[b, c, f, e][..count]);
                    }
                };
                split(
                    &[(122.0, 6.7), (130.0, 5.0), (126.0, 3.6), (142.0, 2.4)],
                    0.17,
                );
                split(
                    &[(204.0, 6.7), (214.0, 4.4), (236.0, 3.2), (252.0, 1.7)],
                    0.16,
                );
                split(&[(24.0, 6.7), (12.0, 4.75), (20.0, 3.4)], 0.14);
                split(&[(130.0, 5.0), (140.0, 5.5), (146.0, 6.1)], 0.10);
                split(&[(214.0, 4.4), (222.0, 5.3)], 0.10);
                for (deg, size) in [(62.0_f32, 0.5), (160.0, 0.6), (238.0, 0.45), (335.0, 0.55)] {
                    let a = deg.to_radians();
                    shrine_chip(g, stone, at(a, (r - 0.45, lift)), n, -rad(a), size);
                }
            }
        });
    }
    // The disc and its surround warmed a little, in soft broad patches.
    for v in &mut g.vertices[disc_from..] {
        if v.normal.w != super::Grain::Basalt as u8 as f32
            && v.normal.w != super::Grain::ChippedBasalt as u8 as f32
        {
            continue;
        }
        let p = v.position;
        let warm = 1.0 + 0.04 * (p.x * 0.7 + p.z * 0.5).sin() * (p.z * 0.9 - p.x * 0.3).cos();
        v.color[0] = (v.color[0] as f32 * 1.05 * warm).min(255.0) as u8;
        v.color[2] = (v.color[2] as f32 * 0.92 / warm).min(255.0) as u8;
    }
    pose(&mut g, start, Quat::IDENTITY, Vec3::Y * SHRINE_FRONT);

    // The right arm, broken off in solid steps from the apex down to the buttress, each block
    // bigger, lower and further out than the one above, its top tipped down to the right, the
    // lower two standing on the ground so no sky shows under them: (inner and outer x, foot,
    // the top at the inner and outer x, its tip front to back). They stand a little proud of
    // both faces.
    let f = SHRINE_FRONT;
    let mut moss = Rng::new(0x5_3055);
    // Each top a chiselled facet, tipped steeply front or back as well as down to the right,
    // its corners deeply chamfered; the topmost narrowing to a ridge. A tuft of moss on the
    // lowest, off the middle; the peak bare.
    for (k, &(x0, x1, z0, (t0, t1), tip_y, (more, fore, turn), taper)) in [
        // Each sunk well into the one below, so they read as one broken mass with broad contact
        // faces. The broken shoulder steps out from the narrow ridge on both faces,
        // exposing shelves above the lower, thicker buttress as in the side view.
        // Its inner end stopped short of the lancet and standing up past the gable's edge in a
        // blunt step (its top's line kept), so neither pokes into the opening nor runs out
        // past the edge in a thin wedge.
        // Its foot sunk into the crag below, so no lip of it hangs past that one's sloping top.
        (
            -2.2,
            -5.6,
            33.0,
            (42.5, 39.1),
            -0.09,
            (0.2, 0.45, -0.08),
            0.18,
        ),
        // Halfway down, a crag standing well out to the right, its top falling steeply away,
        // so the gable spreads into the painting's broad A.
        (
            -2.4,
            -7.8,
            27.6,
            (38.3, 35.6),
            -0.14,
            (0.6, 0.75, 0.10),
            0.16,
        ),
        // The tall block by the door, in four stones, each set in or out of the one under it
        // and turned a little, so its sides step and angle where they meet; the lower ones
        // further forward and deeper, so the door panel sits back between the buttresses and
        // the side thins as it climbs.
        // Each one's foot sunk to below the low end of the top under it and set back from its
        // front, so each step stands on the one below, none overhanging a gap; their tops tipped
        // only a little front or back, so the breaks stay blunt.
        (-3.4, -12.0, -2.0, (12.6, 10.8), 0.08, (3.2, 2.4, 0.1), 0.08),
        (
            -3.35,
            -11.4,
            10.0,
            (21.5, 17.4),
            -0.1,
            (2.0, 2.2, -0.07),
            0.11,
        ),
        (
            -3.7,
            -10.5,
            17.8,
            (27.7, 23.4),
            -0.12,
            (1.2, 1.2, 0.08),
            0.14,
        ),
        (
            -2.55,
            -9.7,
            22.8,
            (33.0, 29.5),
            0.14,
            (0.9, 1.1, -0.12),
            0.2,
        ),
        // Behind them, low on the right side, two broken blocks in place of one broad face:
        // the front one taller and further out, the back one lower, set in and turned.
        (
            -7.0,
            -12.8,
            -2.0,
            (23.0, 19.6),
            0.3,
            (-5.0, 0.6, 0.12),
            0.12,
        ),
        (
            -6.2,
            -11.0,
            -2.0,
            (17.0, 15.0),
            -0.25,
            (-6.4, -6.2, -0.16),
            0.14,
        ),
    ]
    .iter()
    .enumerate()
    {
        let deep = depth((z0 + t0) * 0.5) + more;
        let c = vec2((x0 + x1) * 0.5, f + fore - deep * 0.5 + more * 0.5 - 0.3);
        let base = squared(&mut rng, c, vec2((x0 - x1) * 0.5, deep * 0.5), turn, 1.2);
        let (top, slope) = ((t0 + t1) * 0.5, vec2((t0 - t1) / (x0 - x1), tip_y));
        let from = g.vertices.len();
        outcrop_rim(
            &mut g,
            &mut rng,
            stone,
            (0.97, 1.08),
            &base,
            (z0, top),
            slope,
            taper,
            0.28,
            0.6,
        );
        if k == 6 {
            shrine_flare(&mut g, from, c.x, top);
        }
        if k == 5 {
            let at = c - vec2((x0 - x1) * 0.18, deep * 0.12 * tip_y.signum());
            shrine_moss(&mut g, &mut moss, (at, at), (c, top, slope));
        }
    }
    // The left arm's back half broken in tiers too, as the back painting and the turnaround's
    // side show: three blocks stepping up its outer edge behind, each smaller and higher,
    // their tops tipped outward: (middle, half size, foot, top, tip).
    let mut tier = Rng::new(0x5_7134);
    for (c, half, z0, top, tip) in [
        (
            vec2(14.8, f - 7.4),
            vec2(2.2, 3.6),
            -2.0,
            13.0,
            vec2(-0.42, 0.1),
        ),
        (
            vec2(13.6, f - 6.3),
            vec2(1.6, 3.0),
            12.4,
            24.0,
            vec2(-0.5, -0.16),
        ),
        (
            vec2(13.2, f - 6.8),
            vec2(1.3, 2.2),
            20.0,
            32.5,
            vec2(-0.4, -0.04),
        ),
        (
            vec2(11.6, f - 5.4),
            vec2(1.15, 1.8),
            30.0,
            39.5,
            vec2(-0.55, -0.12),
        ),
    ] {
        let base = squared(&mut tier, c, half, 0.05, 0.45);
        outcrop_rim(
            &mut g,
            &mut tier,
            stone,
            (0.95, 1.08),
            &base,
            (z0, top),
            tip,
            0.1,
            0.2,
            0.4,
        );
        shrine_moss(
            &mut g,
            &mut moss,
            (c - vec2(0.0, half.y * 0.4), c + vec2(0.0, half.y * 0.4)),
            (c, top, tip),
        );
    }
    // The faceted outcrops flanking it, broad flat facets with worn rims and angled tops:
    // (middle, half size, turn, top over the middle, its tip, how it narrows, tone).
    for &(c, half, turn, top, tip, taper, tone) in &SHRINE_BLOCKS {
        let base = squared(&mut rng, c, half, turn, half.min_element() * 0.45);
        let z0 = if half.x < 2.6 && top > 20.0 {
            12.0
        } else {
            -2.0
        };
        let from = g.vertices.len();
        outcrop_rim(
            &mut g,
            &mut rng,
            stone,
            (tone, 1.1),
            &base,
            (z0, top),
            tip,
            taper,
            0.16,
            0.45,
        );
        if z0 < 0.0 && top > 10.0 {
            shrine_flare(&mut g, from, c.x, top);
        }
        // The right buttress's terraces: a flat pad of moss over each top.
        if c.x < -8.0 && top > 7.0 {
            let along = Vec2::from_angle(turn);
            let at = c + vec2(0.0, half.y * 0.3);
            shrine_pad(
                &mut g,
                &mut moss,
                at.extend(top + tip.dot(at - c) - 0.25),
                along,
                along.perp(),
                half.x * 0.6,
            );
            continue;
        }
        if top > 10.0 {
            let w = Vec2::from_angle(turn) * half.x * 0.45;
            shrine_moss(&mut g, &mut moss, (c - w, c + w), (c, top, tip));
        }
    }
    // The fallen boulders out front, low and wider than tall, each sunk into the grass.
    for &(c, half, top, tip) in &SHRINE_BOULDERS {
        let turn = rng.range(0.0, TAU);
        let base = squared(&mut rng, c, half, turn, half.min_element() * 0.5);
        outcrop_rim(
            &mut g,
            &mut rng,
            stone,
            (0.95, 1.12),
            &base,
            (-1.5, top),
            tip,
            0.2,
            0.18,
            0.35,
        );
    }
    // Round the foot of each boulder and low outcrop, and the tree's ledge, a low skirt of
    // the stone flaring out into the grass, so none sits on it abruptly.
    let mut skirt = Rng::new(0x5_5c17);
    let feet = SHRINE_BOULDERS
        .iter()
        .map(|&(c, half, ..)| (c, half))
        .chain(
            SHRINE_BLOCKS
                .iter()
                .filter(|b| b.3 < 8.0)
                .map(|&(c, half, ..)| (c, half)),
        );
    for (c, half) in feet.chain([(SHRINE_LEDGE.0, SHRINE_LEDGE.1)]) {
        let turn = skirt.range(0.0, TAU);
        let base = squared(
            &mut skirt,
            c,
            half * 1.2 + Vec2::splat(0.3),
            turn,
            half.min_element() * 0.5,
        );
        outcrop(
            &mut g,
            &mut skirt,
            stone,
            (0.9, 1.0),
            &base,
            (-3.0, 0.7),
            Vec2::ZERO,
            0.22,
            0.12,
        );
    }

    // The ruined wall follows the circle in running bond. Leave a low
    // stretch opposite the gate so the rear courses stay out of the
    // lancet. The taller runs to either side have different broken ends.
    let keep: [usize; SHRINE_WALL_N] = [
        1, 1, 2, 2, 1, 1, 1, 2, 2, 2, 1, 1, 2, 3, 4, 4, 3, 2, 1, 1, 1, 1, 2, 3, 4, 4, 3, 3, 2, 2,
        1, 1, 2, 3, 3, 2, 2, 1, 1, 2,
    ];
    const COURSE: f32 = 1.84;
    let courses = *keep.iter().max().unwrap();
    let keep = keep.map(|n| n as f32 * COURSE);
    let mut wall_rng = Rng::new(0x5_4221);
    let half_deep = 1.45;
    let unit = SHRINE_RADIUS * shrine_wall_step();
    // A block can cover just a sliver of an interval. Keep its actual
    // span and tilt so moss sits on the stone that supports it.
    let mut lids = Vec::new();
    let wall_from = g.vertices.len();
    g.one_part(|g| {
        // The stretches of the ring the course below covers: no block hangs past them.
        let mut below: Vec<(f32, f32)> = vec![(0.0, SHRINE_WALL_N as f32)];
        for course in 0..courses {
            let (z0, z1) = if course == 0 {
                (-1.0, COURSE - 0.08)
            } else {
                (COURSE * course as f32, COURSE * (course + 1) as f32 - 0.08)
            };
            let mut laid = Vec::new();
            // Its blocks from one end of the ring to the other, each `BOND` units long give or
            // take, every other course set on by half a block.
            const BOND: f32 = 1.25;
            let mut k0 = 0.0;
            let mut next =
                if course % 2 == 1 { BOND * 0.5 } else { BOND } + wall_rng.range(-0.2, 0.2);
            while k0 < SHRINE_WALL_N as f32 - 0.2 {
                let k1 = next.min(SHRINE_WALL_N as f32);
                next = k1 + BOND + wall_rng.range(-0.3, 0.3);
                // The units of the ring it covers (more than a sliver of).
                let under = (k0.floor() as usize..(k1.ceil() as usize).min(SHRINE_WALL_N))
                    .filter(|&j| k1.min(j as f32 + 1.0) - k0.max(j as f32) > 0.25);
                let held = |x: f32| below.iter().any(|&(a, b)| a - 0.01 <= x && x <= b + 0.01);
                let stands = under.clone().all(|j| keep[j] >= z1 - 0.3)
                    && [k0 + 0.08, (k0 + k1) * 0.5, k1 - 0.08]
                        .into_iter()
                        .all(held);
                let top = under.into_iter().any(|j| keep[j] < z1 + COURSE - 0.3);
                if stands {
                    let (c, along) = shrine_wall_at((k0 + k1) * 0.5);
                    let half_long = (k1 - k0) * unit * 0.5 - 0.03;
                    let deep = half_deep * jitter(&mut wall_rng, 0.06);
                    // Its upright corners only eased, so the joints read as fine lines, not
                    // dark notches cutting the wall into uprights.
                    // Now and then one knocked round at its corners.
                    let worn = if wall_rng.range(0.0, 1.0) < 0.35 {
                        0.45
                    } else {
                        0.12
                    };
                    let base = squared(&mut wall_rng, c, vec2(half_long, deep), along, worn);
                    // A weathered sandstone tan, lighter than the shrine's stone but quieter;
                    // each block its own tone, now and then a darker, weathered one.
                    let tone = 0.8
                        * jitter(&mut wall_rng, 0.06)
                        * if wall_rng.range(0.0, 1.0) < 0.15 {
                            0.92
                        } else {
                            1.0
                        };
                    // The top course's blocks uneven; every block's top edge worn back.
                    let tip = if top {
                        vec2(wall_rng.range(-0.06, 0.06), wall_rng.range(-0.06, 0.06))
                    } else {
                        Vec2::ZERO
                    };
                    // Its edges worn back by its own amount, so the courses don't run on as one
                    // even line.
                    let wear = if worn > 0.2 {
                        wall_rng.range(0.38, 0.55)
                    } else {
                        wall_rng.range(0.16, 0.42)
                    };
                    outcrop_rim(
                        g,
                        &mut wall_rng,
                        Mat::Sandstone,
                        (tone, 0.86),
                        &base,
                        (z0, z1),
                        tip,
                        0.02,
                        0.0,
                        wear,
                    );
                    laid.push((k0, k1));
                    lids.push((k0, k1, c, z1, tip));
                }
                k0 = k1;
            }
            below = laid;
        }
    });
    // The wall's pale cream warmed towards a golden tan.
    for v in &mut g.vertices[wall_from..] {
        v.color[0] = (v.color[0] as f32 * 1.05).min(255.0) as u8;
        v.color[2] = (v.color[2] as f32 * 0.84) as u8;
    }
    // Find the highest stone under each patch. Stay inside its worn
    // ends, even where an upper course stops partway across a block.
    let lid_at = |k: f32| {
        let &(lo, hi, centre, z, tip) = lids
            .iter()
            .rev()
            .find(|&&(lo, hi, ..)| lo <= k && k <= hi)?;
        let inset = (0.32_f32).min((hi - lo) * 0.45);
        let (p, along) = shrine_wall_at(k.clamp(lo + inset, hi - inset));
        Some((p.extend(z + tip.dot(p - centre)), Vec2::from_angle(along)))
    };
    let mut wall_moss = Rng::new(0x5_421f);
    // Gather moss against the exposed risers, with a few patches on long runs.
    let steps = (1..SHRINE_WALL_N).filter_map(|j| {
        let (a, _) = lid_at(j as f32 - 0.5)?;
        let (b, _) = lid_at(j as f32 + 0.5)?;
        let rise = b.z - a.z;
        (rise.abs() > 0.5).then_some((j as f32 - 0.5 * rise.signum(), rise.signum()))
    });
    for (k, toward) in steps.chain([(2.6, 1.0), (4.5, -1.0), (7.8, 1.0), (36.5, -1.0)]) {
        if let Some((at, along)) = lid_at(k) {
            shrine_clump(&mut g, &mut wall_moss, at, along * toward, along.perp());
        }
    }
    for k in [15.4, 22.6, 27.6, 33.4] {
        if let Some((at, along)) = lid_at(k) {
            shrine_pad(&mut g, &mut wall_moss, at, along, along.perp(), 0.8);
        }
    }
    // Moss at the wall's foot, outside, in a few low clumps along it.
    for k in [13.4, 17.8, 21.2, 25.6, 29.4, 33.6, 37.2] {
        let (p, along) = shrine_wall_at(k);
        let out = (p - SHRINE_COURT).normalize();
        shrine_clump(
            &mut g,
            &mut wall_moss,
            (p + out * (half_deep + 0.3)).extend(0.05),
            Vec2::from_angle(along),
            out,
        );
    }
    // A little moss grown into a few of the outer face's joints, low down where it stays damp.
    for (k, course) in [
        (13.2, 0.0),
        (14.6, 1.0),
        (17.0, 0.0),
        (19.3, 0.0),
        (22.8, 2.0),
        (24.4, 0.0),
        (27.4, 1.0),
        (29.6, 0.0),
        (31.8, 0.0),
        (34.2, 1.0),
    ] {
        let (p, _) = shrine_wall_at(k);
        let out = (p - SHRINE_COURT).normalize();
        let z = COURSE * (course + 1.0) - 0.05;
        if lid_at(k).is_none_or(|(p, _)| p.z < z + 0.5) {
            continue;
        }
        let (top, side) = IVY;
        g.one_part(|g| {
            for i in 0..3 {
                let s = wall_moss.range(0.28, 0.46) * if i == 1 { 1.3 } else { 0.87 };
                let c = p
                    + out * (half_deep - 0.06)
                    + out.perp() * ((i as f32 - 1.0) * 0.35 + wall_moss.range(-0.1, 0.1));
                let z = z + wall_moss.range(-0.08, 0.08);
                let rgb = top.lerp(side, 0.45) * jitter(&mut wall_moss, 0.08);
                moss_cushion(
                    g,
                    c.extend(z),
                    out.extend(0.0),
                    s,
                    s * 0.58,
                    rgb,
                    side * 0.85,
                );
            }
        });
    }

    // Keep the established ivy pattern independent of the number of wall joints.
    let mut leaf_rng = Rng::new(0x285a_c71d_7fb0_bb27);
    // Ivy up the left blocks and the gable's left edge: two thick vines twisting round each
    // other, winding over the rock's facets, and many small leaf clumps along them, standing
    // out past the outline and spilling down the great block's face, as painted.
    let vine = [
        vec3(21.6, 5.9, -0.4),
        vec3(22.2, 5.8, 3.8),
        vec3(21.0, 5.6, 7.6),
        vec3(19.4, 5.4, 11.2),
        vec3(19.2, 5.0, 14.6),
        vec3(18.2, 4.3, 17.6),
        vec3(16.6, 3.1, 20.4),
        vec3(15.2, 2.8, 23.6),
        vec3(14.8, 2.5, 26.8),
        vec3(13.4, 1.0, 29.8),
        vec3(12.0, -0.3, 32.2),
        vec3(10.9, -0.4, 34.8),
        vec3(10.6, -0.6, 37.4),
        vec3(9.6, -1.1, 39.4),
    ];
    // Its leaves in four stepped clusters, the rock showing between them.
    shrine_vine(
        &mut g,
        &mut leaf_rng,
        &vine,
        0.95,
        (Vec3::Y, Vec3::X),
        1.2,
        &[4, 7, 10],
    );
    // Younger shoots trail off the main vine, crossing the lower block
    // and curling back from the shoulder. Keep the seal and sky clear.
    let mut tips = Rng::new(0x5_421f);
    let shoot_leaves = |g: &mut Geo, rng: &mut Rng, shoot: [Vec3; 5], sizes: [f32; 5]| {
        tube(g, Mat::Driftwood, 0.78, &shoot, (0.25, 0.06), 1.0, 5);
        for (p, r) in shoot.into_iter().zip(sizes) {
            ivy(g, rng, p, r, 0.7);
        }
    };
    for shoot in [
        [
            vine[3],
            vec3(18.9, 6.3, 10.4),
            vec3(16.6, 6.3, 11.6),
            vec3(15.7, 5.7, 14.0),
            vec3(14.8, 5.0, 15.9),
        ],
        [
            vine[6],
            vec3(15.1, 4.5, 20.7),
            vec3(13.5, 4.0, 19.5),
            vec3(13.0, 3.9, 17.7),
            vec3(13.6, 4.4, 16.4),
        ],
        [
            vine[8],
            vec3(15.5, 3.5, 25.8),
            vec3(15.8, 3.8, 24.9),
            vec3(15.1, 3.9, 23.8),
            vec3(14.5, 4.1, 22.7),
        ],
        [
            vine[11],
            vec3(12.0, 0.5, 36.3),
            vec3(11.5, 0.4, 38.1),
            vec3(10.0, 0.3, 39.3),
            vec3(9.3, -0.2, 40.4),
        ],
    ] {
        shoot_leaves(&mut g, &mut tips, shoot, [1.2, 1.6, 1.45, 1.0, 0.7]);
    }
    // Thicker growth where the shoots branch off the stem.
    for (p, r) in [
        (vec3(20.3, 6.0, 7.4), 1.7),
        (vec3(21.3, 6.5, 9.0), 1.8),
        (vec3(17.6, 6.4, 11.6), 1.6),
        (vec3(16.7, 4.0, 20.3), 1.7),
        (vec3(14.5, 3.6, 22.0), 1.4),
        (vec3(12.9, 1.4, 30.0), 2.2),
        (vec3(11.3, 0.6, 37.3), 2.15),
        (vec3(10.4, 0.1, 39.4), 1.7),
    ] {
        ivy(&mut g, &mut tips, p, r, 0.7);
    }
    // Up the back of the left arm, as the back painting shows it.
    let back_vine = [
        vec3(17.0, -14.1, -0.4),
        vec3(16.6, -13.1, 4.5),
        vec3(16.1, -12.4, 9.5),
        vec3(14.6, -11.6, 14.5),
        vec3(13.4, -10.9, 19.5),
        vec3(12.8, -10.7, 24.5),
        vec3(13.0, -10.0, 29.5),
        vec3(12.4, -9.4, 34.0),
        vec3(10.6, -8.7, 38.5),
    ];
    shrine_vine(
        &mut g,
        &mut leaf_rng,
        &back_vine,
        0.75,
        (-Vec3::Y, Vec3::X),
        1.0,
        &[],
    );
    // And high on the back beside the arch, a broad cluster where the vine tops out, as the
    // back painting has it.
    for (at, r) in [
        (vec3(10.4, -7.9, 38.4), 2.1),
        (vec3(9.0, -7.4, 41.6), 1.8),
        (vec3(11.6, -8.6, 35.4), 1.9),
        (vec3(7.8, -6.8, 44.2), 1.4),
    ] {
        ivy(&mut g, &mut leaf_rng, at, r, 0.7);
    }
    // A bush on the right buttress's upper terrace against the pillar, a small curved vine
    // root running from it down the terrace's face, over the lower terrace and into the grass.
    let mut tuft_rng = Rng::new(0x5_c4e8);
    for (at, r) in [
        (vec3(-7.0, 2.6, 16.2), 1.8),
        (vec3(-5.8, 3.8, 15.9), 1.3),
        (vec3(-8.6, 2.0, 16.0), 1.3),
        (vec3(-6.9, 5.0, 15.4), 1.0),
    ] {
        ivy(&mut g, &mut tuft_rng, at, r, 0.75);
    }
    let creeper = [
        vec3(-6.6, 4.4, 15.6),
        vec3(-6.9, 5.9, 14.6),
        vec3(-7.1, 6.2, 12.6),
        vec3(-7.0, 6.3, 10.4),
        vec3(-7.5, 6.9, 8.7),
        vec3(-7.9, 8.2, 8.7),
        vec3(-8.2, 8.9, 7.4),
        vec3(-8.0, 9.0, 5.0),
        vec3(-8.3, 9.3, 2.4),
        vec3(-8.0, 10.2, 0.3),
        vec3(-7.6, 10.9, -0.5),
    ];
    let radii: Vec<f32> = (0..creeper.len())
        .map(|i| 0.59 - 0.014 * i as f32 + if i == 4 || i == 8 { 0.13 } else { 0.0 })
        .collect();
    tube_by(&mut g, Mat::Driftwood, 0.88, &creeper, &radii, 0.7, 6);
    // Over the back of the right arm's low blocks, as the back painting shows.
    let low_vine = [
        vec3(-11.2, -15.0, -0.3),
        vec3(-10.4, -14.4, 4.5),
        vec3(-9.4, -14.0, 9.5),
        vec3(-8.4, -13.6, 14.5),
        vec3(-7.6, -13.2, 19.0),
    ];
    shrine_vine(
        &mut g,
        &mut leaf_rng,
        &low_vine,
        0.6,
        (-Vec3::Y, Vec3::X),
        0.7,
        &[],
    );

    // The right tree stands on a low rock in front of the right block, its roots draping
    // over the rock's edges down to the grass and low leaf clumps on the ledge round it.
    let (ledge_c, ledge_half, ledge_top) = SHRINE_LEDGE;
    let mut ledge_rng = Rng::new(0x5_1ed6);
    let base = squared(
        &mut ledge_rng,
        ledge_c,
        ledge_half,
        0.15,
        ledge_half.min_element() * 0.5,
    );
    outcrop_rim(
        &mut g,
        &mut ledge_rng,
        stone,
        (0.95, 1.12),
        &base,
        (-1.5, ledge_top),
        vec2(0.1, 0.1),
        0.18,
        0.18,
        0.35,
    );
    for (d, r) in [
        (vec2(2.2, 1.4), 1.6),
        (vec2(-2.4, 1.0), 1.4),
        (vec2(0.6, 2.2), 1.3),
    ] {
        let p = ledge_c + d;
        ivy(
            &mut g,
            &mut leaf_rng,
            p.extend(shrine_rock(p).max(0.5) + 0.5),
            r,
            0.8,
        );
    }

    // Roots: the vines' foot and the tree's. Each foot flares into thick roots that curve and
    // kink as they go, knotted here and there, hugging the rocks they cross and sinking blunt
    // into the grass past them, not tapering to a point; a finer fork off each. A matte warm
    // brown, the vines' own wood. None near the door.
    let roots = g.vertices.len();
    let root = (Mat::Driftwood, 0.9);
    let mut root_rng = Rng::new(0x5_2007);
    let tree_foot = (ledge_c + vec2(-0.2, 0.3)).extend(ledge_top + 0.2);
    let lie = |p: Vec2, z: f32| p.extend(z.max(shrine_rock(p) + 0.25));
    // Where each root runs into the grass, for the tufts round it.
    let mut root_ends = Vec::new();
    for (foot, fan, reach, thick) in [
        (
            vine[0] + Vec3::Z * 0.9,
            &[150.0_f32, 112.0, 72.0, 176.0, 136.0, 94.0, 196.0][..],
            (4.6, 6.6),
            1.5,
        ),
        (
            tree_foot,
            &[56.0, 198.0, 30.0, 124.0, 158.0, 88.0, 10.0, 178.0][..],
            (8.0, 11.0),
            2.12,
        ),
    ] {
        for deg in fan.iter().copied() {
            let len = root_rng.range(reach.0, reach.1);
            let steps = (len / 0.9).ceil() as usize;
            let step = len / steps as f32;
            // Its way turning a little as it goes, kinking now and then.
            let (mut a, turn) = (deg.to_radians(), root_rng.range(-0.1, 0.1));
            let mut at = foot.truncate() + Vec2::from_angle(a) * 0.5;
            let knots = (root_rng.range(0.2, 0.45), root_rng.range(0.55, 0.8));
            let mut path = vec![foot + Vec3::Z * 1.3];
            let mut radii = vec![0.78 * thick];
            let mut forks = Vec::new();
            for i in 0..=steps {
                let u = i as f32 / steps as f32;
                // Roots drape down over a rock's edge but never climb one: met by a rise, it
                // dives into the grass at the rock's foot.
                let here = lie(at, 0.45 - 1.3 * u * u);
                if i > 0 && here.z > path[path.len() - 1].z + 0.4 {
                    let last = path[path.len() - 1];
                    path.push(last.truncate().lerp(at, 0.3).extend(last.z.min(0.4) - 0.7));
                    radii.push(radii[radii.len() - 1] * 0.9);
                    break;
                }
                path.push(here);
                let knot = 1.0
                    + 0.22
                        * ((1.0 - ((u - knots.0) * 9.0).powi(2)).max(0.0)
                            + (1.0 - ((u - knots.1) * 9.0).powi(2)).max(0.0));
                radii.push(thick * (0.64 - 0.38 * u) * knot);
                if i == steps / 3 || i == steps * 2 / 3 {
                    forks.push((at, a, if i == steps / 3 { 1.0 } else { 0.7 }));
                }
                // Curling harder towards its end, so none runs out straight.
                a += turn * (1.0 + 3.0 * u)
                    + if root_rng.range(0.0, 1.0) < 0.3 + 0.3 * u {
                        root_rng.range(-0.4, 0.4)
                    } else {
                        0.0
                    };
                at += Vec2::from_angle(a) * step * (1.0 - 0.25 * u);
            }
            tube_by(&mut g, root.0, root.1, &path, &radii, 0.45, 7);
            root_ends.push(path[path.len() - 1].truncate());
            // Two finer forks off it, a third and two thirds of the way, each curving away to
            // one side, the second finer.
            for (from, a, fine) in forks {
                let side = if root_rng.range(0.0, 1.0) < 0.5 {
                    -1.0
                } else {
                    1.0
                };
                let (mut a, mut at) = (a + side * 0.75, from);
                let mut twig = Vec::new();
                for i in 0..=4 {
                    let u = i as f32 / 4.0;
                    let here = lie(at, 0.35 - 0.8 * u * u);
                    if twig.last().is_some_and(|l: &Vec3| here.z > l.z + 0.4) {
                        break;
                    }
                    twig.push(here);
                    a -= side * 0.12;
                    at += Vec2::from_angle(a) * len * 0.1;
                }
                if twig.len() < 2 {
                    continue;
                }
                root_ends.push(twig[twig.len() - 1].truncate());
                let r: Vec<f32> = (0..twig.len())
                    .map(|i| thick * fine * (0.3 - 0.055 * i as f32))
                    .collect();
                tube_by(&mut g, root.0, root.1 * 0.96, &twig, &r, 0.6, 6);
            }
        }
    }
    // Keep the knots fixed to the stone. Where the ground rises above
    // the yard, carry the low tips up with it so the roots stay exposed.
    for v in &mut g.vertices[roots..] {
        let p = v.position;
        // Limit the lift on steep sites so a tip cannot fold over its knot.
        let lift = hillside(p.truncate()).min(ledge_top * 0.8);
        v.position.z += lift * (1.0 - p.z / ledge_top).clamp(0.0, 1.0);
    }
    // The tree: no trunk to see, its roots' knot hidden under a low, broad mound of leaf
    // clumps lying over the ledge and up onto the buttress's shoulder behind it, a few
    // spilling over the rock's edges.
    tube(
        &mut g,
        root.0,
        root.1,
        &[
            tree_foot,
            tree_foot + vec3(0.3, -0.2, 1.0),
            tree_foot + vec3(0.5, -0.6, 1.8),
        ],
        (1.2, 0.9),
        1.0,
        7,
    );
    let mut crown = Rng::new(0x5_c204);
    for (d, r) in [
        (vec3(0.4, -0.4, 2.2), 2.4),
        (vec3(2.0, -2.2, 4.0), 2.1),
        (vec3(-1.9, 0.4, 1.9), 2.0),
        (vec3(0.6, 2.2, 1.4), 1.9),
        (vec3(2.0, -3.2, 7.4), 1.9),
        (vec3(3.6, -2.8, 5.8), 1.8),
        (vec3(-1.0, -2.6, 2.8), 1.9),
        (vec3(2.8, 1.6, 0.8), 1.7),
        (vec3(-2.8, 2.2, -0.6), 1.5),
        (vec3(4.2, 0.0, 1.6), 1.5),
    ] {
        let r = r * crown.range(0.95, 1.1);
        ivy(&mut g, &mut crown, tree_foot + d, r, 0.75);
    }

    // A fork under the high leaves connects them to the rootstock.
    let fork = [
        tree_foot,
        tree_foot + vec3(0.9, -1.3, 2.8),
        tree_foot + vec3(2.0, -2.6, 4.6),
        tree_foot + vec3(2.0, -3.2, 7.4),
    ];
    tube(&mut g, root.0, root.1, &fork, (0.65, 0.15), 1.0, 6);
    // The last shoots of the crown reach across the two stone terraces.
    for (p, r) in [
        (vec3(-11.0, 9.0, 9.0), 1.55),
        (vec3(-12.4, 9.2, 8.5), 1.2),
        (vec3(-13.8, 9.1, 8.4), 0.9),
        (vec3(-7.3, 6.1, 14.4), 1.1),
    ] {
        ivy(&mut g, &mut tips, p, r, 0.7);
    }

    // A low runner spills across the stone by the left root, with the
    // exposed wood showing underneath it.
    let runner = [
        vine[2],
        vec3(22.7, 6.4, 6.4),
        vec3(24.4, 7.1, 5.5),
        vec3(25.1, 7.6, 4.5),
        vec3(24.8, 7.8, 3.6),
    ];
    shoot_leaves(&mut g, &mut tips, runner, [1.1, 1.6, 1.4, 1.2, 0.7]);

    // Sun-facing sprays above the shaded leaves on the main climber and crown.
    for (p, r) in [
        (vec3(21.6, 7.3, 9.6), 1.07),
        (vec3(20.2, 7.0, 9.6), 1.0),
        (vec3(17.0, 7.4, 12.0), 1.13),
        (vec3(16.4, 5.2, 20.5), 1.2),
        (vec3(14.6, 5.0, 21.3), 1.0),
        (vec3(12.7, 2.7, 30.5), 1.12),
        (vec3(11.8, 1.6, 37.7), 1.1),
        (vec3(10.6, 1.3, 39.6), 0.9),
        (vec3(-12.2, 13.9, 5.8), 1.2),
        (vec3(-11.1, 13.6, 6.1), 0.93),
        (vec3(-10.8, 10.2, 9.3), 1.1),
    ] {
        ivy_spray(
            &mut g,
            p,
            vec3(tips.range(0.1, 0.5), 0.8, 0.72).normalize(),
            r,
            tips.range(0.0, TAU),
            vec3(178.0, 150.0, 53.0),
        );
    }

    // The warm olive grass over the whole island, the yard inside the wall ring and out in
    // front, with orange flowers scattered over it and tufts along its edge. Keep the
    // feathered fringe inside the shrine's footprint too.
    let (floor, floor_idx) = (g.vertices.len(), g.indices.len());
    yard(
        &mut g,
        Mat::Hay,
        vec2(SHRINE_AXIS, -6.0),
        &[(SHRINE_COURT, SHRINE_RADIUS + 2.0), (SHRINE_ORIGIN, 25.0)],
        0.05,
        3.0,
        (YARD, YARD_EDGE),
    );
    // Under the slab the grass lit softly, as by the light bounced in off the yard and the
    // path, not left a dark tunnel: whole cells (each its own corners), so none is lit two ways.
    let blade = super::Grain::GrassBlade as u8 as f32;
    let mut k = floor_idx;
    while k < g.indices.len() {
        let base = g.indices[k] as usize;
        let mut last = base;
        while k < g.indices.len() && g.indices[k] as usize == base {
            last = last
                .max(g.indices[k + 1] as usize)
                .max(g.indices[k + 2] as usize);
            k += 3;
        }
        let mid = g.vertices[base..=last]
            .iter()
            .map(|v| v.position.truncate())
            .sum::<Vec2>()
            / (last - base + 1) as f32;
        if mid.x > -0.6 && mid.x < 9.0 && mid.y > -13.6 && mid.y < -1.4 {
            for v in &mut g.vertices[base..=last] {
                v.normal.w = blade;
            }
        }
    }
    // Under the door panel the slab's shade would leave a dark tunnel: the painting shows
    // lit grass through the opening, so the grass there is painted lighter.
    for v in &mut g.vertices[floor..] {
        let p = v.position.truncate();
        let k = 1.0
            + 1.7
                * ((1.5 - ((p.x - SHRINE_AXIS) / 5.2).abs()).clamp(0.0, 1.0)
                    * (1.5 - ((p.y + 5.5) / 7.5).abs()).clamp(0.0, 1.0))
                .min(1.0);
        let k = if v.normal.w == blade { 0.62 } else { k };
        // Broad, soft patches of the turf a little lighter or darker, greener or more ochre.
        let (u, w) = (
            (p.x * 0.21 + p.y * 0.09).sin() * (p.y * 0.17 - p.x * 0.06).cos(),
            (p.x * 0.13 - p.y * 0.19 + 1.3).sin(),
        );
        let tint = [1.0 + 0.06 * w, 1.0 + 0.03 * u, 1.0 - 0.06 * w];
        // A worn dirt track up to the door, through it and a little way into the yard,
        // wandering a touch and widening out to the island's edge, its edges ragged.
        let mid = shrine_trail_x(p.y);
        let half =
            2.0 + 1.2 * ((p.y - 2.0) / 22.0).clamp(0.0, 1.0) + 0.35 * (p.y * 0.9 + p.x * 0.4).sin();
        let worn = (1.0 - ((p.x - mid).abs() - half + 0.7) / 1.4).clamp(0.0, 1.0)
            * ((p.y + 20.0) / 6.0).clamp(0.0, 1.0);
        let worn = worn * worn * (3.0 - 2.0 * worn) * (0.68 + 0.23 * (p.y * 0.79 + u).sin());
        let speck = 1.0 + 0.07 * (p.x * 2.3 + p.y * 1.7).sin() * (p.y * 2.9 - p.x * 1.1).cos();
        for ((ch, t), dirt) in v.color[..3].iter_mut().zip(tint).zip([164.0, 132.0, 88.0]) {
            let grass = *ch as f32 * k * (1.0 + 0.06 * u) * t;
            *ch = (grass + (dirt * speck * k.min(1.5) - grass) * worn).min(255.0) as u8;
        }
    }
    let mut bloom = Rng::new(0x5_4221);
    g.one_part(|g| {
        for _ in 0..70 {
            let at = SHRINE_ORIGIN + vec2(bloom.range(-26.0, 26.0), bloom.range(-42.0, 24.0));
            if at.distance(SHRINE_COURT) > SHRINE_RADIUS - 2.0 && at.distance(SHRINE_ORIGIN) > 23.0
            {
                continue;
            }
            if at.x > -3.6 && at.x < 12.6 && at.y > -12.0 && at.y < 0.0 {
                continue;
            }
            let k = bloom.range(0.5, 0.7);
            let turn = Vec2::from_angle(bloom.range(0.0, FRAC_PI_2));
            let tone = bloom.range(0.9, 1.08);
            for petal in [
                vec2(1.0, 0.0),
                vec2(0.0, 1.0),
                vec2(-1.0, 0.0),
                vec2(0.0, -1.0),
            ] {
                let c = at + turn.rotate(petal) * k * 0.7;
                let (u, v) = (
                    turn.rotate(petal) * k * 0.55,
                    turn.rotate(petal.perp()) * k * 0.4,
                );
                face_to(
                    g,
                    Mat::Ochre,
                    tone,
                    Vec3::Z,
                    &[
                        (c - u).extend(0.1),
                        (c + v).extend(0.1),
                        (c + u).extend(0.1),
                        (c - v).extend(0.1),
                    ],
                );
            }
        }
        // A few clear clusters, bright, out in front and through the yard.
        for c in [
            vec2(-4.2, 22.0),
            vec2(14.0, 18.6),
            vec2(11.0, 23.0),
            vec2(-13.0, 19.0),
            vec2(-15.0, -9.0),
            vec2(16.0, -13.0),
            vec2(-6.0, -27.0),
            vec2(8.0, -31.0),
        ] {
            for _ in 0..6 {
                let at = c + vec2(bloom.range(-1.4, 1.4), bloom.range(-1.0, 1.0));
                let k = bloom.range(0.6, 0.85);
                let turn = Vec2::from_angle(bloom.range(0.0, FRAC_PI_2));
                let tone = bloom.range(0.95, 1.05);
                for petal in [
                    vec2(1.0, 0.0),
                    vec2(0.0, 1.0),
                    vec2(-1.0, 0.0),
                    vec2(0.0, -1.0),
                ] {
                    let c = at + turn.rotate(petal) * k * 0.7;
                    let (u, v) = (
                        turn.rotate(petal) * k * 0.55,
                        turn.rotate(petal.perp()) * k * 0.4,
                    );
                    face_to(
                        g,
                        Mat::Ochre,
                        tone,
                        Vec3::Z,
                        &[
                            (c - u).extend(0.12),
                            (c + v).extend(0.12),
                            (c + u).extend(0.12),
                            (c - v).extend(0.12),
                        ],
                    );
                }
            }
        }
        // A few loose petals scattered on the track in front of the door.
        for _ in 0..16 {
            let y = bloom.range(1.5, 22.0);
            let at = vec2(shrine_trail_x(y) + bloom.range(-2.4, 2.4), y);
            let k = bloom.range(0.3, 0.45);
            let turn = Vec2::from_angle(bloom.range(0.0, TAU));
            let (u, v) = (turn * k, turn.perp() * k * 0.6);
            face_to(
                g,
                Mat::Ochre,
                bloom.range(0.95, 1.08),
                Vec3::Z,
                &[
                    (at - u).extend(0.09),
                    (at + v).extend(0.09),
                    (at + u).extend(0.09),
                    (at - v).extend(0.09),
                ],
            );
        }
        // More strewn along the path's edges, in front of the door and through the yard.
        for _ in 0..26 {
            let y = bloom.range(-24.0, 18.0);
            if y > -12.0 && y < 0.5 {
                continue;
            }
            let x = if bloom.range(0.0, 1.0) < 0.5 {
                bloom.range(-3.0, 0.4)
            } else {
                bloom.range(8.4, 11.6)
            };
            let at = vec2(x, y);
            let k = bloom.range(0.45, 0.65);
            let turn = Vec2::from_angle(bloom.range(0.0, FRAC_PI_2));
            let tone = bloom.range(0.9, 1.08);
            for petal in [
                vec2(1.0, 0.0),
                vec2(0.0, 1.0),
                vec2(-1.0, 0.0),
                vec2(0.0, -1.0),
            ] {
                let c = at + turn.rotate(petal) * k * 0.7;
                let (u, v) = (
                    turn.rotate(petal) * k * 0.55,
                    turn.rotate(petal.perp()) * k * 0.4,
                );
                face_to(
                    g,
                    Mat::Ochre,
                    tone,
                    Vec3::Z,
                    &[
                        (c - u).extend(0.1),
                        (c + v).extend(0.1),
                        (c + u).extend(0.1),
                        (c - v).extend(0.1),
                    ],
                );
            }
        }
    });
    // An olive moss skirt round each boulder's and low rock's foot, a few fallen orange
    // leaves on it.
    let mut skirt_rng = Rng::new(0x5_5c18);
    let low = SHRINE_BLOCKS
        .iter()
        .filter(|b| b.3 < 8.0)
        .map(|&(c, half, ..)| (c, half));
    for (c, half) in SHRINE_BOULDERS
        .iter()
        .map(|&(c, half, ..)| (c, half))
        .chain(low)
    {
        shrine_skirt(&mut g, &mut skirt_rng, c, half);
    }
    // Small leafy clumps tucked against the rocks' feet.
    for (x, y, r) in [
        (-19.0, 5.0, 1.8),
        (26.0, 1.0, 1.7),
        (14.6, 12.6, 1.5),
        (-5.0, 16.8, 1.5),
    ] {
        ivy(&mut g, &mut leaf_rng, vec3(x, y, r * 0.25), r, 0.9);
    }
    // Sample once per tuft so the blades keep their shape on a slope.
    let grass_at = |p: Vec2| p.extend(hillside(p) + 0.08);
    for (x, y) in [
        (8.9, 6.0),
        (-2.0, 12.0),
        (0.0, -12.0),
        (-6.0, -14.0),
        (6.0, -16.0),
        (10.0, 12.0),
        (-10.0, 14.0),
        (14.0, 18.0),
        // Along both sides of the path through the door, in front and in the yard.
        (-1.6, 2.6),
        (-2.4, 7.2),
        (10.4, 3.0),
        (11.0, 8.4),
        (-0.9, 16.0),
        (10.4, 16.6),
        (-0.8, -14.6),
        (9.2, -15.0),
        (1.0, -19.0),
        (7.4, -20.0),
    ] {
        golden_tuft(&mut g, &mut leaf_rng, grass_at(vec2(x, y)), 1.04);
    }
    // Thicker grass round the feet of the rocks (their fronts and flanks), inside the wall
    // and round the island's edge, none on the path through the door.
    let mut grass = Rng::new(0x5_7071);
    let mut spots = Vec::new();
    for &(c, half, ..) in SHRINE_BLOCKS.iter() {
        for _ in 0..3 {
            let a = grass.range(-0.5, PI + 0.5);
            spots.push(c + vec2(a.cos() * (half.x + 0.5), a.sin() * (half.y + 0.5)));
        }
    }
    // Round the boulders' feet, so they sit down in the grass.
    for &(c, half, ..) in SHRINE_BOULDERS.iter() {
        for _ in 0..3 {
            let a = grass.range(-0.4, PI + 0.4);
            spots.push(
                c + vec2(
                    a.cos() * (half.x * 1.2 + 0.6),
                    a.sin() * (half.y * 1.2 + 0.6),
                ),
            );
        }
    }
    // Small clusters where the roots run into the grass.
    for &p in &root_ends {
        spots.push(p + vec2(grass.range(-0.6, 0.6), grass.range(-0.6, 0.6)));
    }
    // Round the wall's foot, inside and out, so it stands down in the grass.
    for i in (1..SHRINE_WALL_N).step_by(2) {
        let (p, _) = shrine_wall_at(i as f32 + 0.5);
        let side = if i % 4 == 1 { 1.0 } else { -1.0 };
        spots.push(p + (SHRINE_COURT - p).normalize() * side * grass.range(1.6, 2.2));
    }
    for i in 0..46 {
        let a = (i as f32 + grass.range(-0.45, 0.45)) / 46.0 * TAU;
        let p = SHRINE_ORIGIN + Vec2::from_angle(a) * grass.range(22.5, 26.5);
        if p.distance(SHRINE_COURT) < SHRINE_RADIUS + 1.5 {
            continue;
        }
        spots.push(p);
    }
    // None inside another rock, where the blades would poke out of its face.
    let inside = |p: Vec2| {
        SHRINE_BLOCKS
            .iter()
            .any(|&(c, half, ..)| ((p - c) / half).length() < 1.0)
            || shrine_rock(p) > 0.3
    };
    for p in spots
        .into_iter()
        .filter(|p| !(p.x > -2.0 && p.x < 10.5 && p.y > -2.0 && p.y < 14.0) && !inside(*p))
    {
        let r = grass.range(1.0, 1.6);
        golden_tuft(&mut g, &mut grass, grass_at(p), r * 0.84);
    }
    // Grass banks against the front rocks, thinning out towards the path.
    let mut bank = Rng::new(0x5_7072);
    for (x, y, size) in [
        (16.4, 13.3, 1.9),
        (10.8, 16.4, 1.5),
        (-3.0, 17.2, 1.8),
        (-7.7, 18.5, 1.7),
        (-14.6, 13.6, 1.9),
    ] {
        for i in -2..=2 {
            let at = grass_at(vec2(x + i as f32 * 0.9, y + bank.range(-0.56, 0.56)));
            let h = size * bank.range(0.7, 1.02) * (1.0 - 0.18 * (i as f32).abs());
            golden_tuft(&mut g, &mut bank, at, h);
        }
    }
    // Low patches of moss round the island's edge, breaking up where the yard's ground meets
    // the hillside's grass; none on the track.
    let (top, side) = (vec3(150.0, 152.0, 64.0), vec3(110.0, 116.0, 46.0));
    for i in 0..22 {
        let a = (i as f32 + grass.range(-0.4, 0.4)) / 22.0 * TAU;
        let c = SHRINE_ORIGIN + Vec2::from_angle(a) * grass.range(22.0, 25.0);
        if c.distance(SHRINE_COURT) < SHRINE_RADIUS + 1.5
            || ((c.x - SHRINE_AXIS).abs() < 6.0 && c.y > 0.0)
            || inside(c)
        {
            continue;
        }
        g.one_part(|g| {
            for _ in 0..grass.range(3.0, 6.0) as usize {
                let p = c + vec2(grass.range(-1.3, 1.3), grass.range(-1.3, 1.3));
                let s = grass.range(0.5, 1.0);
                let h = grass.range(0.12, 0.3);
                moss_cushion(
                    g,
                    p.extend(0.0),
                    Vec3::Z,
                    s,
                    h,
                    top * jitter(&mut grass, 0.08),
                    side,
                );
            }
        });
    }
    // Small rubble and fallen leaves where the wall and the roots meet the ground.
    let mut litter: Vec<Vec2> = [3.5, 9.0, 14.2, 18.6, 23.4, 28.0, 32.6, 37.4]
        .iter()
        .map(|&k| {
            let (p, _) = shrine_wall_at(k);
            p + (p - SHRINE_COURT).normalize() * grass.range(2.0, 2.8)
        })
        .collect();
    litter.extend(root_ends.iter().step_by(2).copied());
    for (i, &c) in litter.iter().enumerate() {
        if ((c.x - SHRINE_AXIS).abs() < 6.0 && c.y > -20.0 && c.y < 30.0) || inside(c) {
            continue;
        }
        if i % 2 == 0 {
            let s = grass.range(0.35, 0.7);
            let turn = grass.range(0.0, TAU);
            let base = squared(&mut grass, c, vec2(s, s * 0.8), turn, s * 0.4);
            outcrop_rim(
                &mut g,
                &mut grass,
                stone,
                (0.95, 1.05),
                &base,
                (-0.3, s * 1.1),
                Vec2::ZERO,
                0.2,
                0.15,
                0.3,
            );
        }
        for _ in 0..3 {
            let p = c + vec2(grass.range(-1.2, 1.2), grass.range(-1.2, 1.2));
            let turn = Vec2::from_angle(grass.range(0.0, TAU));
            let (u, v) = (turn * 0.36, turn.perp() * 0.22);
            face_to(
                &mut g,
                Mat::Ochre,
                grass.range(0.9, 1.05),
                Vec3::Z,
                &[
                    (p - u).extend(0.04),
                    (p + v).extend(0.04),
                    (p + u).extend(0.04),
                    (p - v).extend(0.04),
                ],
            );
        }
    }
    // Each face of the stone its own value, as painted: faces turned to the painting's light
    // (from the left, over the viewer's shoulder) and the tops warm and bright, the faces
    // turned from it darker and a little cool, towards grey-violet.
    let light = vec3(0.55, 0.35, 0.75).normalize();
    for v in &mut g.vertices[start..] {
        if v.normal.w != super::Grain::Basalt as u8 as f32
            && v.normal.w != super::Grain::ChippedBasalt as u8 as f32
        {
            continue;
        }
        let lit = 0.5 + 0.5 * v.normal.truncate().dot(light);
        // Weathered at the foot: the stone darker and mossier where it meets the grass, so
        // it sits down in it; and faintly streaked down the faces.
        let foot = (1.0 - v.position.z / 3.5).clamp(0.0, 1.0);
        let streak =
            0.04 * ((v.position.x * 1.7 + v.position.y * 1.3).sin() * (v.position.z * 0.21).cos());
        // Tops facing straight up held back a little, so they don't glare.
        let up = ((v.normal.z - 0.45) / 0.4).clamp(0.0, 1.0);
        // The faces turned well away from the light (the back, the shaded sides) lifted and
        // warmed towards a weathered taupe-umber, not left to sink into charcoal; the lit
        // front as it is.
        let shade = ((0.6 - lit) / 0.6).clamp(0.0, 1.0);
        // A little more apart from facet to facet than before, the lit front the same.
        let k = (0.66 + 0.54 * lit + 0.3 * shade)
            * (1.0 - 0.22 * foot)
            * (1.0 + streak)
            * (1.0 - 0.12 * up);
        let cool = 1.0 - lit;
        // A dark, cool grey-brown, near slate, as painted: the tan drained half away and the
        // whole darkened, but for the light catching the chipped edges high up, which keep a
        // little of their warmth.
        let edge = up * ((v.position.z - 16.0) / 16.0).clamp(0.0, 1.0);
        let [r, gr, b] = [v.color[0], v.color[1], v.color[2]].map(|c| c as f32);
        let grey = 0.3 * r + 0.59 * gr + 0.11 * b;
        // Warmed a touch all over, and the shade well warmer, towards a weathered ochre-taupe.
        let (sat, dark) = (0.85 + 0.18 * edge + 0.24 * shade, 0.77 + 0.1 * edge);
        let [r, gr, b] = [r, gr, b].map(|c| (grey + (c - grey) * sat) * dark * k);
        let (r, gr, b) = (
            r * (1.03 + 0.14 * shade),
            gr * (1.0 + 0.04 * shade),
            b * (0.97 - 0.03 * edge - 0.2 * shade),
        );
        let (r, b) = (r * (1.0 - 0.06 * foot), b * (1.0 - 0.18 * foot));
        v.color[0] = (r * (1.0 - 0.08 * cool)).clamp(0.0, 255.0) as u8;
        v.color[1] = (gr * (1.0 - 0.02 * cool)).clamp(0.0, 255.0) as u8;
        v.color[2] = (b * (1.0 + 0.07 * cool)).clamp(0.0, 255.0) as u8;
    }
    let turn = Quat::from_rotation_z(HARBOUR_TURN);
    let shift = shrine_point(Vec2::ZERO).extend(0.0);
    pose(&mut g, start, turn, shift);

    // The glow hugs the door's rim over its upper arc, ten o'clock to two, strongest on top.
    // Each sits out past the rim and in front of the face by more than the depth its lower
    // edge leans back when seen from below, so its soft dot lies over the rim and the stone
    // round it, not the disc, and never dips behind the stone to be cut off.
    let rim = |deg: f32, out: f32| {
        shift
            + turn
                * vec3(
                    door_x + deg.to_radians().cos() * (door_r + 1.5),
                    SHRINE_FRONT + out,
                    door_z + deg.to_radians().sin() * (door_r + 1.5),
                )
    };
    // On the back face the same glow, a little fainter, over the top of its rim.
    let back = -(SHRINE_DEPTH.0 + SHRINE_DEPTH.1 * door_z);
    let halos = [
        (30.0, 0.36, 0.8),
        (45.0, 0.52, 0.8),
        (60.0, 0.64, 0.8),
        (75.0, 0.74, 0.8),
        (90.0, 0.78, 0.8),
        (105.0, 0.74, 0.8),
        (120.0, 0.64, 0.8),
        (135.0, 0.52, 0.8),
        (150.0, 0.36, 0.8),
    ]
    .into_iter()
    // Close set and softer each, so they melt into one bloom along the top edge, not a row
    // of beads.
    .chain((0..11).map(|i| {
        let u = i as f32 / 10.0;
        (
            30.0 + 120.0 * u,
            0.3 + 0.42 * (u * std::f32::consts::PI).sin(),
            back - 0.55,
        )
    }))
    // The back set small and faint: from the side its bloom would otherwise hang out past
    // the back face as a patch of its own.
    .map(|(deg, strength, out)| {
        if out < 0.0 {
            Halo {
                at: rim(deg, out),
                r: 1.8,
                strength: strength * 0.08,
                tune: "",
            }
        } else {
            Halo {
                at: rim(deg, out),
                r: 3.0,
                strength: strength * 0.32,
                tune: "",
            }
        }
    })
    .collect();
    // The wisp leaves the seam in front of the stone, then steps back into the lancet's
    // middle, so the stone above hides it until it curls out over the tip.
    let seam_top = shift + turn * vec3(door_x, SHRINE_FRONT + 0.55, door_z + door_r + 0.2);
    let sink = (turn * vec3(0.0, -3.6, 0.0), 4.0);
    RuinModel {
        geo: g,
        floating: Vec::new(),
        accent: Vec3::ZERO,
        halos,
        mist: vec![Mist {
            at: seam_top,
            follow: None,
            along: turn * Vec3::X,
            lean: turn * Vec3::X,
            sink,
            tune: "shrine.vapour",
            scale: 1.0,
            pace: 1.0,
            shell: vec3(door_r, 1.5, door_r),
            source: MistSource::Rim,
        }],
        height: 0.0,
    }
}

/// Flares the outer side of a buttress (its vertices from `from`, its middle at `cx` across
/// the slab) out at its foot, falling to nothing by its `top`, so the flanks stand broad, an
/// A-frame, and its inner side stays against the slab.
fn shrine_flare(g: &mut Geo, from: usize, cx: f32, top: f32) {
    let out = (cx - SHRINE_DOOR.0).signum();
    for v in &mut g.vertices[from..] {
        let rel = (v.position.x - cx) * out;
        if rel > 0.0 {
            let low = (1.0 - (v.position.z + 2.0) / (top + 2.0)).clamp(0.0, 1.0);
            v.position.x += out * 0.32 * rel * low;
        }
    }
}

/// A dressed joint cut into a face of the shrine (facing `n`) along `points`: a narrow
/// groove whose two walls, one turned up to the light and one down from it, read in the
/// stone's own colour. Laid a hair over the face, in the part being built, so no ink runs
/// round it.
fn shrine_joint(g: &mut Geo, mat: Mat, points: &[Vec3], n: Vec3) {
    shrine_seam(g, mat, points, n, 0.28);
}

/// [`shrine_joint`] `w` wide; under 0.2 a fine fracture seam, only a shade darker than the
/// face.
fn shrine_seam(g: &mut Geo, mat: Mat, points: &[Vec3], n: Vec3, w: f32) {
    for p in points.windows(2) {
        let along = (p[1] - p[0]).normalize_or_zero();
        let side = n.cross(along).normalize_or_zero();
        let lift = n * 0.035;
        let (a, b) = (p[0] + lift, p[1] + lift);
        if w < 0.2 {
            let edge = side * (w * 0.5);
            face_to(g, mat, 0.8, n, &[a - edge, b - edge, b + edge, a + edge]);
            continue;
        }
        for s in [1.0, -1.0] {
            let edge = side * (w * 0.5 * s);
            let wall = (n * 0.7 - side * (0.7 * s)).normalize();
            face_to(g, mat, 0.92, wall, &[a, b, b + edge, a + edge]);
        }
    }
}

/// A chip knocked out of the edge of a shrine face (facing `n`) at `p`, biting about `s` in
/// towards `inw`: two small facets sloping back to the edge, one turned to the light and one
/// from it. Laid a hair over the face, in the part being built.
fn shrine_chip(g: &mut Geo, mat: Mat, p: Vec3, n: Vec3, inw: Vec3, s: f32) {
    let t = n.cross(inw).normalize_or_zero();
    let p = p + n * 0.04;
    let (a, b, i, m) = (
        p - t * s,
        p + t * s * 0.8,
        p + inw * s * 0.9 + t * s * 0.2,
        p + inw * s * 0.2 - t * s * 0.1,
    );
    face_to(
        g,
        mat,
        1.0,
        (n * 0.6 - inw * 0.5 + t * 0.45).normalize(),
        &[a, m, i],
    );
    face_to(
        g,
        mat,
        0.8,
        (n * 0.6 - inw * 0.5 - t * 0.45).normalize(),
        &[m, b, i],
    );
}

/// A course of a shrine stone from its plan at the foot to its plan at the top (x, and y back
/// from the face; either way round, the two point for point), each at its level, both ends
/// capped. Its sides lit as a bevelled prism's: a chamfer turned to the front a shade
/// lighter, one turned to the back a shade darker. Laid in the part being built.
fn shrine_course(
    g: &mut Geo,
    mat: Mat,
    shade: f32,
    (low, z0): (&[Vec2], f32),
    (high, z1): (&[Vec2], f32),
) {
    let n = low.len();
    let ccw = (0..n)
        .map(|i| low[i].perp_dot(low[(i + 1) % n]))
        .sum::<f32>()
        > 0.0;
    for i in 0..n {
        let j = (i + 1) % n;
        let q = [
            low[i].extend(z0),
            low[j].extend(z0),
            high[j].extend(z1),
            high[i].extend(z1),
        ];
        let t = (low[j] - low[i] + high[j] - high[i]).normalize_or_zero();
        let out = if ccw { -t.perp() } else { t.perp() };
        let mut nrm = (q[2] - q[0]).cross(q[3] - q[1]).normalize_or_zero();
        if nrm.dot(out.extend(0.0)) < 0.0 {
            nrm = -nrm;
        }
        let lit = if out.x.abs() > 0.2 && out.y.abs() > 0.2 {
            1.0 + 0.04 * out.y.signum()
        } else {
            1.0
        };
        let q = if (q[1] - q[0]).cross(q[3] - q[0]).dot(nrm) < 0.0 {
            [q[3], q[2], q[1], q[0]]
        } else {
            q
        };
        fine_quad(g, mat, shade * lit, nrm, q, |p| vec2(p.x + p.y, p.z), CELL);
    }
    let tris = ear_clip(low);
    for (plan, z, up) in [(low, z0, -Vec3::Z), (high, z1, Vec3::Z)] {
        let tris: Vec<[Vec3; 3]> = tris.iter().map(|t| t.map(|k| plan[k].extend(z))).collect();
        fine_tris(g, mat, shade, up, &tris);
    }
}

/// A chiselled plane on a shrine face (facing `n`), its corners `pts` (three or four, laid on
/// the face): tipped `tilt` off the face so it takes the light its own way, and along its edge
/// from `pts[0]` to `pts[1]` a narrow riser `riser` wide, shaded, where the face broke back to
/// it. Laid a hair over the face, in the part being built.
fn shrine_facet(g: &mut Geo, mat: Mat, n: Vec3, pts: &[Vec3], tilt: Vec3, riser: f32) {
    let lift = n * 0.02;
    let p: Vec<Vec3> = pts.iter().map(|&q| q + lift).collect();
    face_to(g, mat, 1.0, (n + tilt).normalize(), &p);
    if riser > 0.0 {
        let (a, b) = (p[0], p[1]);
        let c = p.iter().copied().sum::<Vec3>() / p.len() as f32;
        let along = (b - a).normalize_or_zero();
        let out = -(c - a - along * (c - a).dot(along)).normalize_or_zero();
        face_to(
            g,
            mat,
            0.82,
            (n * 0.4 + out).normalize(),
            &[a, b, b + out * riser, a + out * riser],
        );
    }
}

/// How high the shrine's low rocks (its boulders, the tree's ledge and the low outcrops)
/// stand at `p`, roughly: flat over the middle, falling away past their edges; 0 off them.
fn shrine_rock(p: Vec2) -> f32 {
    let rock = |c: Vec2, half: Vec2, top: f32| {
        let e = ((p - c) / half).length();
        top * ((1.15 - e) / 0.35).clamp(0.0, 1.0)
    };
    let (lc, lh, lt) = SHRINE_LEDGE;
    let boulders = SHRINE_BOULDERS
        .iter()
        .map(|&(c, half, top, _)| rock(c, half, top));
    let blocks = SHRINE_BLOCKS
        .iter()
        .filter(|b| b.3 < 8.0)
        .map(|&(c, half, _, top, ..)| rock(c, half, top));
    boulders.chain(blocks).fold(rock(lc, lh, lt), f32::max)
}

/// A vine climbing `path` (from its foot up): two strands twisting round each other, wound
/// a little from side to side over the stone, `r` thick at the foot and thinning as they
/// climb, standing just proud of the stone (`out`, away from it; `across`, along its face),
/// with leaf clumps `leaf` times the usual size beside and behind them, none low down.
fn shrine_vine(
    g: &mut Geo,
    rng: &mut Rng,
    path: &[Vec3],
    r: f32,
    (out, across): (Vec3, Vec3),
    leaf: f32,
    gaps: &[usize],
) {
    let n = path.len();
    let strand = |k: f32, phase: f32| -> Vec<Vec3> {
        (0..n * 3 - 2)
            .map(|i| {
                let u = i as f32 / 3.0;
                let (j, f) = ((u as usize).min(n - 2), u.fract());
                let f = if u as usize >= n - 1 { 1.0 } else { f };
                let p = path[j].lerp(path[j + 1], f);
                let a = u * 2.2 + phase;
                let wind = across * (u * 1.7).sin() * 0.55 * r;
                p + wind
                    + across * (a.cos() * k)
                    + out * (a.sin() * k * 0.7 + 0.3 * (1.0 - p.z / 50.0).max(0.2))
            })
            .collect()
    };
    let bark = (Mat::Driftwood, 0.92);
    tube(
        g,
        bark.0,
        bark.1,
        &strand(0.95 * r, 0.0),
        (r * 0.82, r * 0.14),
        1.0,
        7,
    );
    // The second thinner, and parting from the first and crossing back at its own pace, so
    // the two don't run side by side.
    let second: Vec<Vec3> = strand(0.95 * r, PI)
        .iter()
        .enumerate()
        .map(|(i, &p)| p + across * (r * 1.7 * (i as f32 * 0.23 + 1.1).sin()))
        .collect();
    tube(g, bark.0, bark.1 * 0.9, &second, (r * 0.6, r * 0.1), 1.0, 7);
    for (i, w) in path.windows(2).enumerate() {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        // Each cluster set at its own place along the stretch, and of its own size.
        let p = w[0].lerp(w[1], rng.range(0.3, 0.8));
        // Bare stretches between the clusters, so the lit rock shows between them: the given
        // ones and now and then another where the vine crosses bare rock.
        if p.z < 5.0 || gaps.contains(&i) || rng.range(0.0, 1.0) < 0.15 {
            continue;
        }
        // Sizes uneven, every fourth a heavy one, so they don't climb as a ladder.
        let big = if i % 4 == 2 { 1.3 } else { 1.0 };
        let rr = rng.range(1.1, 3.2) * big * leaf * if p.z > 38.0 { 0.8 } else { 1.0 };
        // High up, the clumps tucked in close: on the outer side so none stands out past the
        // arm's slope, on the inner so none throws its shade over the door.
        let reach = if p.z > 27.0 { 0.5 } else { 1.0 };
        let at = p
            + across * (side * rng.range(1.9, 2.5) * leaf.sqrt() * reach)
            + out * rng.range(-0.4, 0.3)
            + Vec3::Z * rng.range(-0.4, 0.4);
        ivy(g, rng, at, rr, 0.7);
        // Most times a smaller clump on the other side, and one behind the wood.
        if rng.range(0.0, 1.0) < 0.6 {
            let q = w[0].lerp(w[1], 0.1)
                + across * (-side * 2.1 * leaf.sqrt() * reach)
                + out * rng.range(-0.3, 0.3);
            let r2 = rng.range(1.2, 1.9) * leaf;
            ivy(g, rng, q, r2, 0.7);
        }
        if i % 2 == 1 {
            let q = w[0].lerp(w[1], 0.8) + across * (side * 0.4) - out * 1.4 + Vec3::Z * 0.6;
            ivy(g, rng, q, rr * 0.8, 0.7);
        }
        // Every third one spills a smaller clump below it.
        if i % 3 == 1 && p.z > 10.0 && p.z < 30.0 {
            ivy(
                g,
                rng,
                at + across * (side * 0.8) + out * 0.2 - Vec3::Z * 2.4,
                rr * 0.7,
                0.6,
            );
        }
    }
}

/// Moss on the top of a shrine block: a few small leafy tufts from `a` to `b` (x, y),
/// sitting on the plane `top` over `c`, tipping `slope` a unit.
fn shrine_moss(
    g: &mut Geo,
    rng: &mut Rng,
    (a, b): (Vec2, Vec2),
    (c, top, slope): (Vec2, f32, Vec2),
) {
    let n = (a.distance(b) / 2.4).ceil().max(1.0) as usize;
    for i in 0..n {
        let p = a.lerp(b, (i as f32 + 0.5) / n as f32)
            + vec2(rng.range(-0.4, 0.4), rng.range(-0.4, 0.4));
        let r = rng.range(0.9, 1.25);
        ivy(g, rng, p.extend(top + slope.dot(p - c) + r * 0.3), r, 0.8);
    }
}

/// A low cushion growing out of a surface. A scalloped shoulder rolls
/// into a dark skirt buried in the stone. Vary the outline by position so
/// changing the number of lobes never changes the rest of the vegetation.
fn moss_cushion(
    g: &mut Geo,
    at: Vec3,
    normal: Vec3,
    size: f32,
    height: f32,
    top: Vec3,
    shade: Vec3,
) {
    const N: usize = 8;
    let u = if normal == Vec3::Z {
        Vec2::from_angle(at.x + at.y).extend(0.0)
    } else {
        Vec3::Z.cross(normal)
    };
    let v = normal.cross(u);
    let phase = at.dot(vec3(2.1, 4.7, 1.3));
    let rim: [_; N] = std::array::from_fn(|i| {
        let a = TAU * i as f32 / N as f32;
        let r = size * (1.0 + 0.15 * (3.0 * a + phase).sin());
        let d = u * a.cos() + v * a.sin();
        let delta = (u * (0.85 * a.cos()) + v * (0.59 * a.sin())) * r;
        let hump = 0.69 + 0.16 * (phase - 2.0 * a).cos();
        (
            at + delta * 0.67 + normal * (height * hump),
            at + delta - normal * (size * 0.24),
            d,
        )
    });
    let peak = at + normal * height + u * (0.1 * size * phase.cos());
    for i in 0..N {
        let (a, b, d) = rim[i];
        let (e, f, t) = rim[(i + 1) % N];
        let points = [a, b, f, e, peak];
        let normals = [normal + d * 0.72, d, t, normal + t * 0.72, normal];
        let first = g.vertices.len();
        g.smooth(Mat::Foliage, 1.0, &normals, &points, &[Vec2::splat(0.5); 5]);
        for (vert, light) in g.vertices[first..]
            .iter_mut()
            .zip([0.6, 0.0, 0.0, 0.6, 1.0])
        {
            vert.normal.w = super::Grain::MatteLeaf as u8 as f32;
            vert.color[..3].copy_from_slice(&shade.lerp(top, light).to_array().map(|c| c as u8));
        }
    }
}

/// A broken ring of moss round the foot of a rock, with fallen orange leaves.
fn shrine_skirt(g: &mut Geo, rng: &mut Rng, c: Vec2, half: Vec2) {
    let (top, side) = (vec3(156.0, 152.0, 62.0), vec3(112.0, 116.0, 44.0));
    let n = ((half.x + half.y) * 3.2).round() as usize;
    let mut tops = Vec::new();
    g.one_part(|g| {
        for i in 0..n {
            let a = (i as f32 + rng.range(-0.3, 0.3)) / n as f32 * TAU;
            if rng.range(0.0, 1.0) < 0.2 {
                continue;
            }
            let out = rng.range(1.15, 1.45);
            let p = c + vec2(
                a.cos() * (half.x * out + 0.4),
                a.sin() * (half.y * out + 0.4),
            );
            let (s, h) = (rng.range(0.6, 0.95), rng.range(0.3, 0.55));
            moss_cushion(
                g,
                p.extend(0.0),
                Vec3::Z,
                s,
                h,
                top * jitter(rng, 0.08),
                side,
            );
            tops.push(p.extend(h + 0.02));
        }
    });
    for p in tops.iter().step_by(4) {
        let turn = Vec2::from_angle(rng.range(0.0, TAU));
        let (u, v) = (turn * 0.42, turn.perp() * 0.26);
        let p2 = p.truncate();
        face_to(
            g,
            Mat::Ochre,
            rng.range(0.95, 1.08),
            Vec3::Z,
            &[
                (p2 - u).extend(p.z),
                (p2 + v).extend(p.z),
                (p2 + u).extend(p.z),
                (p2 - v).extend(p.z),
            ],
        );
    }
}

/// A low carpet across a coping stone or a terrace of the buttress.
fn shrine_pad(g: &mut Geo, rng: &mut Rng, at: Vec3, along: Vec2, out: Vec2, len: f32) {
    let (top, side) = IVY;
    let n = (len * 3.0).round() as usize;
    g.one_part(|g| {
        for i in 0..n {
            let u = (i as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let w = rng.range(-0.8, 0.9);
            let s = rng.range(0.55, 0.8) * (1.0 - 0.3 * u.abs());
            let h = s * rng.range(0.4, 0.55);
            let c = at.truncate() + along * (u * len + rng.range(-0.3, 0.3)) + out * w;
            let rgb = top * jitter(rng, 0.08);
            moss_cushion(g, c.extend(at.z), Vec3::Z, s, h, rgb, side);
        }
    });
}

/// A bank of moss against a step in the wall or at its foot. The
/// cushions flatten and taper away from the riser.
fn shrine_clump(g: &mut Geo, rng: &mut Rng, at: Vec3, toward: Vec2, out: Vec2) {
    let (top, side) = IVY;
    g.one_part(|g| {
        for i in 0..5 {
            let s = rng.range(0.75, 1.05) * (1.1 - 0.12 * i as f32);
            let c =
                at.truncate() + toward * (0.35 - 0.27 * i as f32) + out * rng.range(-0.45, 0.54);
            let h = s * if i == 0 { 0.38 } else { rng.range(0.18, 0.36) };
            let rgb = top.lerp(side, 0.25) * jitter(rng, 0.08);
            moss_cushion(g, c.extend(at.z), Vec3::Z, s, h, rgb, side * 0.85);
            let edge = c + out * (0.5 * s);
            moss_cushion(
                g,
                edge.extend(at.z),
                Vec3::Z,
                s * 0.4,
                h * 0.48,
                rgb * 1.08,
                side,
            );
        }
    });
}

/// Five broad leaves open from one stem. The fold runs from the stem to
/// the tip, with the shoulders dipping away on either side. Each blade
/// catches the light at a slightly different angle.
fn ivy_spray(g: &mut Geo, at: Vec3, normal: Vec3, radius: f32, phase: f32, rgb: Vec3) {
    let u = normal.any_orthonormal_vector();
    let v = normal.cross(u);
    for i in 0..5 {
        let a = phase + TAU * i as f32 / 5.0;
        let along = u * a.cos() + v * a.sin();
        let side = normal.cross(along);
        let len = radius * (1.0 + 0.16 * (a * 2.0 + phase).sin());
        let dip = 0.23 + 0.16 * (a * 3.0).cos();
        let n = (normal + along * dip).normalize();
        let blade = |x: f32, y: f32| {
            at + len * (along * x + side * y - normal * (dip * x * x + 0.32 * y.abs()))
        };
        let points = [
            at,
            blade(0.45, -0.30),
            blade(0.82, -0.28),
            blade(1.0, 0.0),
            blade(0.82, 0.28),
            blade(0.45, 0.30),
        ];
        let normals = [
            n,
            n - side * 0.32,
            n - side * 0.27,
            n + along * 0.24,
            n + side * 0.27,
            n + side * 0.32,
        ];
        // A neutral UV keeps the leaf shader's square edge highlight off
        // the blade. Its silhouette and curved normals supply the detail.
        let first = g.vertices.len();
        g.smooth(Mat::Foliage, 1.0, &normals, &points, &[Vec2::splat(0.5); 6]);
        let rgb = rgb * (1.0 + 0.09 * a.sin());
        for (vert, light) in g.vertices[first..]
            .iter_mut()
            .zip([0.76, 0.95, 1.0, 1.04, 1.0, 0.95])
        {
            vert.normal.w = super::Grain::MatteLeaf as u8 as f32;
            let c = rgb * light;
            vert.color[..3].copy_from_slice(&[c.x as u8, c.y as u8, c.z as u8]);
        }
    }
}

/// Overlapping sprays on a flattened mound. The low leaves drape over the
/// stone while the outer ones turn towards the sky.
fn ivy(g: &mut Geo, rng: &mut Rng, at: Vec3, r: f32, flat: f32) {
    let s = (r * 0.45).clamp(1.2, 1.6);
    let n = ((r / s).powi(3) * 2.2).round().clamp(5.0, 22.0) as usize;
    g.one_part(|g| {
        for i in 0..n {
            let z = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
            let ring = (1.0 - z * z).sqrt();
            let a = i as f32 * 2.399 + rng.range(-0.3, 0.3);
            let d = r * rng.range(0.55, 0.82);
            let dir = vec3(a.cos() * ring, a.sin() * ring, z);
            let c = at + dir * vec3(1.14, flat, 0.59) * d;
            let size = s.min(r) * rng.range(0.63, 1.01);
            let phase = rng.range(0.0, TAU);
            let normal = (dir + Vec3::Z * 0.65).normalize();
            let rgb = vec3(105.0, 100.0, 34.0).lerp(vec3(189.0, 161.0, 57.0), 0.55 + 0.45 * z);
            ivy_spray(g, c, normal, size, phase, rgb);
            // Tuck just a few darker sprays into gaps between the stems.
            if i % 3 == 0 {
                ivy_spray(g, at.lerp(c, 0.48), dir, size, phase + 0.55, rgb * 0.71);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn shrine_lineup_keeps_the_paintings_scale() {
        assert_eq!(painted_island_radius(RuinKind::Shrine), 27.0);
    }

    /// Every vapour's and halo's knobs are in `assets/tune.txt` (a missing one panics in
    /// `tune::get`), and the vapour shows: it has dots, all of them seen.
    #[test]
    fn every_vapour_has_its_knobs() {
        for kind in RuinKind::ALL {
            let m = model(kind, 0);
            for halo in &m.halos {
                let (strength, r) = halo.tuned();
                assert!(strength >= 0.0 && r > 0.0, "{kind:?}");
            }
            for mist in &m.mist {
                let puffs: Vec<_> = mist.puffs(3.0, 1, m.accent).collect();
                assert!(!puffs.is_empty(), "{kind:?}");
                assert!(
                    puffs
                        .iter()
                        .all(|p| p.r > 0.0 && p.color.a >= 0.0 && p.at.is_finite()),
                    "{kind:?}"
                );
            }
        }
    }

    #[test]
    fn map_keeps_every_sample_in_each_rising_curl() {
        for kind in [
            RuinKind::StoneRing,
            RuinKind::Shrine,
            RuinKind::HarbourLight,
        ] {
            let model = model(kind, 0);
            assert_eq!(
                model.mist.len(),
                if kind == RuinKind::StoneRing { 2 } else { 1 }
            );
            for mist in &model.mist {
                let count = crate::tune::get(&format!("{}.count", mist.tune)) as usize;
                let wrap = crate::tune::get(&format!("{}.wrap", mist.tune)) as usize;
                let full = mist.puffs(2.0, 1, model.accent);
                let sparse: Vec<_> = mist.puffs(2.0, 2, model.accent).collect();
                assert_eq!(sparse.len(), count + wrap / 2);
                for (a, b) in full.zip(sparse).take(count) {
                    assert_eq!(
                        (a.at, a.across, a.toward, a.r),
                        (b.at, b.across, b.toward, b.r)
                    );
                    assert_eq!(a.color.a, 2.0 * b.color.a);
                }
            }
        }
    }

    #[test]
    fn harbour_foam_follows_the_lake_and_stops_at_dry_land() {
        let path = |t: f32| (Vec2::X * t, Vec2::Y);
        let mut g = Geo::default();
        harbour_foam(&mut g, &|_| None, 0.1, path);
        assert!(g.vertices.is_empty());
        harbour_foam(&mut g, &|p| (p.x < 0.6).then_some(-1.55), 0.1, path);
        assert!(!g.vertices.is_empty());
        for v in g.vertices {
            assert!(v.position.x <= 0.6);
            assert!((v.position.z + 1.43).abs() < 1e-5);
        }
    }

    #[test]
    fn harbour_crown_stays_over_the_piers_in_profile() {
        let m = model(RuinKind::HarbourLight, 0);
        let depth = Vec2::from_angle(HARBOUR_TURN).perp();
        let crystal = m.floating[0].pivot;
        assert!((crystal.truncate().dot(depth) + HARBOUR_BACK).abs() < 1e-5);
        // The planar ring and broken end stay close to the nominal
        // half-depth of 2.95 on both sides of the pier plane.
        for v in m.geo.vertices.iter().filter(|v| v.position.z > 36.0) {
            assert!((v.position.truncate().dot(depth) + HARBOUR_BACK).abs() < 3.4);
        }
        assert!((52.5..54.0).contains(&m.height));
    }

    #[test]
    fn harbour_cleft_shades_both_piers_toward_the_middle() {
        let m = model(RuinKind::HarbourLight, 0);
        let along = Vec2::from_angle(HARBOUR_TURN);
        for side in [-1.0, 1.0] {
            let mut inside = Vec::new();
            let mut mouth = Vec::new();
            for v in &m.geo.vertices {
                let p = v.position.truncate();
                let x = (p.dot(along) - HARBOUR_LEFT) * side;
                if !(10.0..22.0).contains(&v.position.z)
                    || x.abs() >= 1.2
                    || v.normal.truncate().truncate().dot(along) * side > -0.98
                {
                    continue;
                }
                assert!(x > 0.25, "open sightline between the piers");
                let depth = (p.dot(along.perp()) + HARBOUR_BACK).abs();
                if depth < 1.0 {
                    inside.push(v.color[0]);
                } else if depth > 3.6 {
                    mouth.push(v.color[0]);
                }
            }
            assert!(inside.iter().max().unwrap() < mouth.iter().min().unwrap());
        }
    }

    #[test]
    fn harbour_shore_follows_the_slope_independently_of_the_lake() {
        let slope = |p: Vec2| 0.06 * p.y - 0.03 * p.x;
        let flat = model_on_ground(RuinKind::HarbourLight, 0, &|_| 0.0, &|_| None);
        let hill = model_on_ground(RuinKind::HarbourLight, 0, &slope, &|_| None);
        let wet = model_on_ground(RuinKind::HarbourLight, 0, &slope, &|_| Some(-1.5));
        let foam = |v: &Vertex| v.normal.z == 0.05;
        assert!(!hill.geo.vertices.iter().any(foam));
        let wash: Vec<_> = wet.geo.vertices.iter().filter(|v| foam(v)).collect();
        assert!(!wash.is_empty());
        assert!(wash.iter().all(|v| (v.position.z + 1.38).abs() < 1e-5));

        assert_eq!(flat.geo.vertices.len(), hill.geo.vertices.len());
        let (mut uphill, mut downhill, mut sand) = (false, false, false);
        for (a, b) in flat.geo.vertices.iter().zip(&hill.geo.vertices) {
            let p = a.position.truncate();
            let dz = b.position.z - a.position.z;
            assert_eq!(p, b.position.truncate());
            if a.position.z > 10.0 || p.x > QUAY_X + 3.0 {
                assert_eq!(a.position, b.position);
            }
            if p.length() > 22.0 && p.x < 0.0 {
                if a.position.z == 0.09 && a.normal.truncate() == Vec3::Z {
                    assert!((dz - slope(p)).abs() < 1e-5);
                    sand = true;
                }
                // Grass roots sit just under the sand, unlike the rock and bush bases.
                if a.normal.w == Mat::Foliage.grain() as u8 as f32
                    && (a.position.z - 0.07).abs() < 1e-5
                {
                    uphill |= dz > 1.0;
                    downhill |= dz < -0.5;
                }
            }
        }
        assert!(uphill && downhill && sand);
    }

    #[test]
    fn harbour_crystal_halo_and_plume_share_the_pier_plane() {
        let along = Vec2::from_angle(HARBOUR_TURN).extend(0.0);
        for variant in [0, 1] {
            let m = model(RuinKind::HarbourLight, variant);
            let mist = &m.mist[0];
            assert!(mist.source == MistSource::Crystal);
            let gem = &m.floating[mist.follow.unwrap()];
            assert_eq!(m.halos[0].at, gem.pivot);
            assert_eq!(mist.at, gem.pivot + Vec3::Z * mist.shell.z);
            assert!(mist.along.distance(along) < 1e-5);
            assert!(mist.lean.distance(-along) < 1e-5);
            let channel = if variant == 0 { 0 } else { 2 };
            let values = gem.geo.vertices.iter().map(|v| v.color[channel]);
            assert!(values.clone().max().unwrap() > 220);
            assert!(values.min().unwrap() < 130);
        }
    }

    #[test]
    fn harbour_strands_overlap_through_the_bend_and_the_tip() {
        let m = model(RuinKind::HarbourLight, 0);
        let mist = &m.mist[0];
        for frame in 0..180 {
            let t = frame as f32 * 0.05;
            let puffs: Vec<_> = mist.puffs(t, 1, m.accent).collect();
            assert_eq!(puffs.len(), 300);
            for strand in 0..2 {
                let mut dots: Vec<_> = puffs.iter().skip(strand).step_by(2).collect();
                dots.sort_by(|a, b| a.at.z.total_cmp(&b.at.z));
                // Each wisp starts beside the gem and joins the bend above it.
                let start = dots[0].at - m.floating[0].pivot;
                let side = if strand == 0 { 1.0 } else { -1.0 };
                assert!(start.z < 0.0 && start.dot(mist.along) * side > mist.shell.x);
                for pair in dots.windows(2) {
                    let (a, b) = (pair[0], pair[1]);
                    // Even when the wind and the camera's right point the
                    // same way, the soft centres must overlap.
                    let gap = a.at.distance(b.at) + (a.across - b.across).abs();
                    assert!(gap < (a.r + b.r) * 0.5, "gap at {}s, z {}", t, a.at.z);
                }
            }
        }
    }

    #[test]
    fn shrine_gate_faces_out_along_the_yard_diameter() {
        let (centre, radius) = (SHRINE_COURT, SHRINE_RADIUS);
        let gate = vec2(SHRINE_AXIS, SHRINE_FRONT);
        let last = SHRINE_WALL_N as f32;
        let (left, right) = (shrine_wall_at(0.0).0, shrine_wall_at(last).0);
        // The chord joining the wall ends runs parallel to the slab.
        assert!((gate.x - centre.x).abs() < 1e-4);
        assert!(gate.y > centre.y);
        assert!(left.x > gate.x && right.x < gate.x);
        assert!((left.y - gate.y).abs() < 1e-4 && (right.y - gate.y).abs() < 1e-4);
        assert!(((left + right).x * 0.5 - gate.x).abs() < 1e-4);
        for (p, along) in shrine_wall() {
            assert!((p.distance(centre) - radius).abs() < 1e-4);
            assert!((p - centre).dot(Vec2::from_angle(along)).abs() < 1e-4);
        }
    }

    #[test]
    fn shrine_front_shares_one_axis_with_the_approach() {
        let shrine = model(RuinKind::Shrine, 0);
        let across = Vec2::from_angle(HARBOUR_TURN);
        let offset = |p: Vec2| (p - shrine_gate()).dot(across).abs();
        assert!(offset(Vec2::ZERO) < 1e-4);
        assert!(offset(shrine_point(SHRINE_COURT)) < 1e-4);
        let rim = &shrine.mist[0];
        assert!(offset(rim.at.truncate()) < 1e-4);
        assert!(offset((rim.at + rim.sink.0).truncate()) < 1e-4);
        for &(p, _) in shrine_track() {
            if p.dot(across.perp()) <= 0.0 {
                assert!(offset(p) < 1e-4);
            }
        }
        let peak = shrine
            .geo
            .vertices
            .iter()
            .max_by(|a, b| a.position.z.total_cmp(&b.position.z))
            .unwrap();
        assert!(offset(peak.position.truncate()) < 1e-4);
    }

    #[test]
    fn map_hides_the_shrine_curl_only_behind_the_ridge() {
        let (_, _, map) = for_map(RuinKind::Shrine, 0, 0.0);
        let mist = &map.mist[0];
        let visible = |z| mist.arch_visibility(Vec3::Z * z * MAP_SCALE);
        assert_eq!(visible(LANCET_TOP - 1.0), 1.0);
        assert_eq!(visible((LANCET_TOP + SHRINE_APEX) * 0.5), 0.0);
        assert_eq!(visible(SHRINE_APEX + 1.0), 1.0);
    }

    #[test]
    fn watchtower_seams_have_straight_banks_and_recessed_uneven_beds() {
        let tower = model(RuinKind::Watchtower, 0);
        for side in [1.0, -1.0] {
            let mut banks = [false; 2];
            let (mut shallow, mut deep) = (f32::INFINITY, f32::NEG_INFINITY);
            for v in &tower.geo.vertices {
                if v.normal.w != super::super::Grain::Rune as u8 as f32 {
                    continue;
                }
                let p = v.position - vec3(0.45, -0.45, 0.0);
                if p.x * side < 0.0 {
                    continue;
                }
                let depth = vein_face(p.z) - p.x * side;
                assert!(depth > 0.0);
                // Between the two slanted ends, the crystal meets the wall
                // on straight lines even as its centre crosses the lookout.
                if !(38.0..61.0).contains(&p.z) {
                    continue;
                }
                let u = (p.y * side - (TOWER_BAND.1 - SEAM_IN)) / SEAM_WIDTH_SCALE;
                assert!((-0.931..0.891).contains(&u));
                if u.abs() < 0.1 {
                    shallow = shallow.min(depth);
                    deep = deep.max(depth);
                }
                for (i, (edge, inset)) in [(-0.93, 0.47), (0.89, 0.42)].into_iter().enumerate() {
                    if (u - edge).abs() < 1e-4 {
                        assert!((depth - inset).abs() < 1e-4);
                        banks[i] = true;
                    }
                }
            }
            assert!(banks[0] && banks[1] && deep - shallow > 0.1);
        }
    }

    #[test]
    fn watchtower_map_hides_the_far_glow_but_the_walk_keeps_both() {
        let tower = model(RuinKind::Watchtower, 0);
        assert!(tower.mist.is_empty());
        for turn in [0.0, PI] {
            let (_, _, map) = for_map(RuinKind::Watchtower, 0, turn);
            assert!(!map.halos.is_empty());
            assert!(map.halos.iter().all(|h| h.at.x > 0.0));
            let front = tower
                .halos
                .iter()
                .filter(|h| h.at.x * turn.cos() > 0.0)
                .count();
            assert!(front < tower.halos.len());
            assert_eq!(map.halos.len(), front);
        }
    }

    #[test]
    fn watchtower_path_and_grass_follow_the_slope_but_the_tower_stays_put() {
        use crate::live3d::Grain;
        let slope = |p: Vec2| 0.08 * p.x - 0.04 * p.y;
        let flat = model(RuinKind::Watchtower, 0);
        let hill = model_on_ground(RuinKind::Watchtower, 0, &slope, &|_| None);
        assert_eq!(flat.geo.vertices.len(), hill.geo.vertices.len());
        let (mut path, mut uphill, mut downhill) = (false, false, false);
        for (a, b) in flat.geo.vertices.iter().zip(&hill.geo.vertices) {
            let p = a.position.truncate();
            let dz = b.position.z - a.position.z;
            assert_eq!(p, b.position.truncate());
            if a.normal.w == Grain::Gravel as u8 as f32 {
                assert!((dz - slope(p)).abs() < 1e-5);
                path |= p.x > 18.0 && p.y.abs() < 4.0;
            } else if a.normal.w == Grain::GrassBlade as u8 as f32 {
                uphill |= dz > 1.0;
                downhill |= dz < -1.0;
            }
            if a.position.z > TOWER_BASE.3 {
                assert_eq!(a.position, b.position);
            }
        }
        assert!(path && uphill && downhill);
    }

    #[test]
    fn stone_ring_capstones_have_no_emissive_seams() {
        let ring = model(RuinKind::StoneRing, 0);
        assert_eq!(ring.floating.len(), 2);
        for piece in &ring.floating {
            assert!(
                piece
                    .geo
                    .vertices
                    .iter()
                    .all(|v| v.normal.w as i32 != crate::live3d::Grain::Rune as i32)
            );
        }
    }

    #[test]
    fn stone_ring_grass_clears_rising_ground_on_both_sides_of_the_entrance() {
        let front = vec2(1.0, 1.0).normalize();
        let flat = model(RuinKind::StoneRing, 0);
        let hill = model_on_ground(
            RuinKind::StoneRing,
            0,
            &|p| if p.dot(front) > 32.0 { 1.5 } else { -1.0 },
            &|_| None,
        );
        assert_eq!(flat.geo.vertices.len(), hill.geo.vertices.len());
        let mut banks = [false; 2];
        for (a, b) in flat.geo.vertices.iter().zip(&hill.geo.vertices) {
            if a.position == b.position {
                continue;
            }
            let p = a.position.truncate();
            assert_eq!(a.normal.w, crate::live3d::Grain::GrassBlade as u8 as f32);
            assert_eq!(p, b.position.truncate());
            assert!(p.dot(front) > 28.0);
            assert!((b.position.z - a.position.z - (1.5 - 0.08)).abs() < 1e-5);
            banks[usize::from(p.dot(front.perp()) > 0.0)] = true;
        }
        assert_eq!(banks, [true, true]);
    }

    #[test]
    fn shrine_grass_follows_higher_ground_without_moving_the_stone() {
        use crate::live3d::Grain;
        let flat = model(RuinKind::Shrine, 0);
        let hill = model_on_ground(RuinKind::Shrine, 0, &|_| 1.5, &|_| None);
        assert_eq!(flat.geo.vertices.len(), hill.geo.vertices.len());
        let mut lifted = 0;
        for (a, b) in flat.geo.vertices.iter().zip(&hill.geo.vertices) {
            assert_eq!(a.position.truncate(), b.position.truncate());
            if a.normal.w == Grain::GrassBlade as u8 as f32 && a.position.z > 0.1 {
                assert!((b.position.z - a.position.z - 1.5).abs() < 1e-5);
                lifted += 1;
            } else if a.normal.w == Grain::Basalt as u8 as f32 {
                assert_eq!(a.position, b.position);
            }
        }
        assert!(lifted > 0);
    }

    #[test]
    fn map_puffs_match_walk_puffs_at_the_same_density() {
        let turn = 0.37;
        let rotation = Quat::from_rotation_z(turn);
        for kind in RuinKind::ALL {
            let walk = model(kind, 0);
            let (_, _, map) = for_map(kind, 0, turn);
            assert_eq!(walk.mist.len(), map.mist.len());
            for (walk_mist, map_mist) in walk.mist.iter().zip(&map.mist) {
                for t in [0.0, 1.25, 3.0] {
                    let walk_puffs: Vec<_> = walk_mist.puffs(t, 1, walk.accent).collect();
                    let map_puffs: Vec<_> = map_mist.puffs(t, 1, map.accent).collect();
                    assert!(!walk_puffs.is_empty());
                    assert_eq!(walk_puffs.len(), map_puffs.len());
                    for (a, b) in walk_puffs.iter().zip(&map_puffs) {
                        assert!((b.r - a.r * MAP_SCALE).abs() < 0.0001, "{kind:?} at {t}s");
                        assert!((b.color.a - a.color.a).abs() < 0.00001, "{kind:?} at {t}s");
                        assert!(
                            b.at.distance(rotation * a.at * MAP_SCALE) < 0.0001,
                            "{kind:?} at {t}s"
                        );
                        assert!(
                            (b.across - a.across * MAP_SCALE).abs() < 0.0001,
                            "{kind:?} at {t}s"
                        );
                        assert!(
                            (b.toward - a.toward * MAP_SCALE).abs() < 0.0001,
                            "{kind:?} at {t}s"
                        );
                    }
                }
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
            let pairs = a.geo.vertices.iter().zip(&b.geo.vertices).chain(
                a.floating
                    .iter()
                    .zip(&b.floating)
                    .flat_map(|(p, q)| p.geo.vertices.iter().zip(&q.geo.vertices)),
            );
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
            assert!(
                glowing > 0 || kind == RuinKind::StoneRing,
                "{kind:?} has glowing faces"
            );
            assert_eq!(model(kind, 2).accent, a.accent, "the accents take turns");
        }
        let firsts: Vec<_> = RuinKind::ALL.iter().map(|&k| accent(k, 0).light).collect();
        for k in RuinKind::ALL {
            let second = accent(k, 1).light;
            assert!(
                firsts.iter().all(|f| f.distance(second) > 0.25),
                "{k:?}'s repeat looks like another kind"
            );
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
        let (from, to) = (vec2(SHRINE_DOOR.0, 14.0), SHRINE_COURT);
        let colliders = colliders(RuinKind::Shrine);
        for i in 0..=200 {
            let p = shrine_point(from.lerp(to, i as f32 / 200.0));
            for &(c, r) in colliders {
                assert!(
                    p.distance(c) >= r + BODY * 0.5,
                    "blocked at step {i} of 200 by the collider at {c:?}"
                );
            }
        }
    }
}
