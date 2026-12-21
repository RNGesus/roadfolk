//! Building animations that are not baked: smoke from chimneys, soot and sparks over the smelter,
//! steam over the brewing kettle, sparks at the grindstone and anvil, chips at the saw, and fires
//! glowing. Each sprite marks where they come from (`Sprite::emitters`, from the shape models or set
//! by eye on the painted sprites).
//!
//! Purely for looks: nothing here is saved or reaches the sim. A building's activity eases towards 1
//! while it works (`work_timer > 0`), so smoke thickens when work starts and the last puffs drift
//! away after it stops. Particles live in world pixels relative to their building's node, so they
//! follow the camera and zoom.
//!
//! Smoke, soot and steam use the ruins' vapour lesson (docs/ruins.md): many faint, soft-edged puffs
//! close together along one rising curve, never a few hard dots, which read as a string of beads.
//! Every puff of a chimney sways on the same wave running up the plume, so the column bends as one.
//! How dense, opaque, wide and wavy it is are the `smoke.*` knobs in `assets/tune.txt`.

use crate::live3d::Emit;
use macroquad::prelude::*;
use std::f32::consts::TAU;

/// Most particles one building keeps alive.
const MAX_PARTS: usize = 360;

/// Light breeze every plume leans with (world px per second).
const WIND: Vec2 = vec2(2.6, -0.4);

struct Particle {
    kind: Emit,
    /// The emitter it came from, by its place in the building's list, and where that was.
    from: usize,
    origin: Vec2,
    /// World px from the building's node.
    pos: Vec2,
    vel: Vec2,
    age: f32,
    life: f32,
    /// Radius at birth and at the end of its life (world px).
    size: (f32, f32),
    /// 0..1, varies the shade and wobble of each particle.
    seed: f32,
    /// How far the wave running up its plume has swung it sideways (world px).
    curl: f32,
}

/// Smoke, soot and steam: the plumes drawn with the soft vapour brush.
fn plume(kind: Emit) -> bool {
    matches!(kind, Emit::Smoke | Emit::Soot | Emit::Steam)
}

/// How a particle looks at the moment, sizes in world px.
pub enum Look {
    /// A square spark.
    Spark { size: f32, color: Color },
    /// A round puff, and the lighter cap on its upper left.
    Puff {
        radius: f32,
        body: Color,
        cap: Color,
    },
}

impl Particle {
    fn look(&self, smoke_alpha: f32, smoke_size: f32) -> Option<Look> {
        let k = (self.age / self.life).clamp(0.0, 1.0);
        match self.kind {
            Emit::Sparks => {
                let hot = 1.0 - k;
                Some(Look::Spark {
                    size: self.size.0,
                    color: Color::new(1.0, 0.45 + 0.5 * hot, 0.12 + 0.4 * hot * hot, 1.0 - k * k),
                })
            }
            Emit::Glow => None,
            _ => {
                // Quick to appear, slow to thin out.
                let fade = (k * 8.0).min(1.0) * (1.0 - k).powf(1.3);
                let (base, light, alpha) = match self.kind {
                    Emit::Soot => (vec3(0.24, 0.22, 0.21), vec3(0.4, 0.38, 0.36), 0.7),
                    Emit::Steam => (vec3(0.86, 0.88, 0.9), vec3(0.98, 0.99, 1.0), 0.55),
                    Emit::Dust => (vec3(0.94, 0.86, 0.66), vec3(1.0, 0.97, 0.86), 0.9),
                    // Wood smoke greys and lightens as it rises.
                    _ => (
                        vec3(0.5, 0.49, 0.48).lerp(vec3(0.7, 0.69, 0.67), k),
                        vec3(0.8, 0.79, 0.76),
                        0.6,
                    ),
                };
                let alpha = if plume(self.kind) {
                    alpha * smoke_alpha
                } else {
                    alpha
                };
                let widen = if plume(self.kind) { smoke_size } else { 1.0 };
                let shade = 0.94 + 0.12 * self.seed;
                let col = |v: Vec3, a: f32| Color::new(v.x * shade, v.y * shade, v.z * shade, a);
                Some(Look::Puff {
                    radius: (self.size.0 + (self.size.1 - self.size.0) * k.sqrt()) * widen,
                    body: col(base, alpha * fade),
                    cap: col(light, alpha * fade * 0.7),
                })
            }
        }
    }
}

#[derive(Default)]
struct BuildingFx {
    activity: f32,
    /// Particles owed to each emitter, carried from frame to frame.
    owed: Vec<f32>,
    parts: Vec<Particle>,
}

#[derive(Default)]
pub struct Fx {
    buildings: Vec<BuildingFx>,
    rng: u32,
    /// Scratch emitter list for [`Fx::update`], reused across buildings and frames.
    scratch: Vec<(Emit, Vec2)>,
    /// Seconds of animation so far (stands still while paused).
    pub t: f32,
}

impl Fx {
    pub fn clear(&mut self) {
        self.buildings.clear();
    }

    fn rand(&mut self) -> f32 {
        // xorshift32
        let mut x = self.rng.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Advances every building's effects by `dt` seconds (0 while paused). For each building `b`,
    /// `source(b, emitters)` fills `emitters` with its emitters as world px offsets from the node
    /// and gives its target (0 idle, 1 working; eased); buildings that are gone or not finished
    /// give `None`. `emitters` is cleared before each call and reused across buildings and frames.
    pub fn update(
        &mut self,
        n: usize,
        dt: f32,
        mut source: impl FnMut(usize, &mut Vec<(Emit, Vec2)>) -> Option<f32>,
    ) {
        self.buildings.resize_with(n, BuildingFx::default);
        self.t += dt;
        let t = self.t;
        let (sway, waves, pace, density) = (
            crate::tune::get("smoke.sway"),
            crate::tune::get("smoke.waves"),
            crate::tune::get("smoke.pace"),
            crate::tune::get("smoke.density"),
        );
        let mut emitters = std::mem::take(&mut self.scratch);
        for b in 0..n {
            emitters.clear();
            let src = source(b, &mut emitters);
            let target = src.unwrap_or(0.0);
            let mut fx = std::mem::take(&mut self.buildings[b]);
            // Work starts showing within a second or two and dies down a little slower.
            let rate = if target > fx.activity { 0.8 } else { 0.45 };
            fx.activity += (target - fx.activity).clamp(-rate * dt, rate * dt);
            for p in &mut fx.parts {
                p.age += dt;
                match p.kind {
                    Emit::Sparks => {
                        p.vel.y += 70.0 * dt;
                        p.vel *= 1.0 - 1.5 * dt;
                    }
                    Emit::Dust => {
                        p.vel.y += 6.0 * dt;
                        p.vel *= 1.0 - 2.0 * dt;
                    }
                    _ => {
                        // Rising puffs slow down and lean with the wind. A wave runs up the
                        // plume: every puff of one emitter swings with it by how far it has
                        // climbed, so the column bends as one instead of scattering.
                        let k = (p.age / p.life).min(1.0);
                        let jitter = (p.seed - 0.5) * 0.5 * k;
                        p.vel = p.vel.lerp(WIND + vec2(jitter, -2.2), (0.9 * dt).min(1.0));
                        let phase = b as f32 * 0.37 + p.from as f32 * 1.7;
                        p.curl = sway * k.powf(0.8) * (TAU * waves * k - t * pace + phase).sin();
                    }
                }
                p.pos += p.vel * dt;
            }
            fx.parts.retain(|p| p.age < p.life);
            if src.is_some() {
                fx.owed.resize(emitters.len(), 0.0);
                for (i, &(kind, at)) in emitters.iter().enumerate() {
                    let rate = self.rate(kind, b, t, density) * fx.activity;
                    fx.owed[i] += rate * dt;
                    while fx.owed[i] >= 1.0 {
                        fx.owed[i] -= 1.0;
                        if fx.parts.len() < MAX_PARTS {
                            let p = self.spawn(kind, i, at);
                            fx.parts.push(p);
                        }
                    }
                }
            }
            self.buildings[b] = fx;
        }
        self.scratch = emitters;
    }

    /// Particles per second from one emitter of `kind` at full activity. Forges and saws work in
    /// strokes: bursts with pauses between.
    fn rate(&self, kind: Emit, b: usize, t: f32, density: f32) -> f32 {
        let beat = |hz: f32, duty: f32| {
            if (t * hz + b as f32 * 0.37).fract() < duty {
                1.0
            } else {
                0.0
            }
        };
        match kind {
            Emit::Smoke => 2.6 * density,
            Emit::Soot => 4.5 * density,
            Emit::Steam => 3.5 * density,
            Emit::Sparks => 60.0 * beat(1.4, 0.2),
            Emit::Dust => 22.0 * beat(0.6, 0.6),
            Emit::Glow => 0.0,
        }
    }

    fn spawn(&mut self, kind: Emit, from: usize, at: Vec2) -> Particle {
        let (r1, r2, r3, seed) = (self.rand(), self.rand(), self.rand(), self.rand());
        let jitter = vec2(r1 - 0.5, r2 - 0.5);
        let (pos, vel, life, size) = match kind {
            Emit::Smoke => (
                at + jitter * 0.8,
                vec2(jitter.x * 1.5, -7.0 - r3 * 2.0),
                3.6 + r3 * 1.4,
                (0.9, 3.6 + r3 * 1.2),
            ),
            Emit::Soot => (
                at + jitter * 2.0,
                vec2(jitter.x * 2.5, -9.0 - r3 * 3.0),
                4.2 + r3 * 1.5,
                (1.4, 5.2 + r3 * 1.6),
            ),
            Emit::Steam => (
                at + jitter * 0.6,
                vec2(jitter.x * 2.0, -9.0 - r3 * 2.0),
                1.6 + r3 * 0.6,
                (0.8, 3.2),
            ),
            Emit::Sparks => {
                let a = -std::f32::consts::FRAC_PI_2 + (r1 - 0.5) * 2.4;
                (
                    at,
                    vec2(a.cos(), a.sin()) * (14.0 + r3 * 22.0),
                    0.45 + r2 * 0.5,
                    (0.75, 0.5),
                )
            }
            Emit::Dust => (
                at + jitter * 0.6,
                vec2(-6.0 - r1 * 12.0, -6.0 - r3 * 8.0),
                0.7 + r2 * 0.6,
                (0.55, 1.2),
            ),
            Emit::Glow => (at, Vec2::ZERO, 0.0, (0.0, 0.0)),
        };
        Particle {
            kind,
            from,
            origin: at,
            pos,
            vel,
            age: 0.0,
            life,
            size,
            seed,
            curl: 0.0,
        }
    }

    /// How lit building `b`'s glows are now, flickering (0 when out); `at` tells glows apart.
    pub fn glow(&self, b: usize, at: Vec2) -> f32 {
        let activity = self.buildings.get(b).map_or(0.0, |fx| fx.activity);
        activity * (0.75 + 0.25 * ((self.t * 11.0 + at.x).sin() * (self.t * 7.3 + at.y).sin()))
    }

    /// Building `b`'s particles as they look now, for drawing them in another view: where each
    /// is from its emitter (world px, y down) and the emitter's place in the list.
    pub fn particles(&self, b: usize) -> impl Iterator<Item = (usize, Vec2, Look)> + '_ {
        let smoke_alpha = crate::tune::get("smoke.alpha");
        let smoke_size = crate::tune::get("smoke.size");
        self.buildings
            .get(b)
            .into_iter()
            .flat_map(|fx| fx.parts.iter())
            .filter_map(move |p| {
                Some((
                    p.from,
                    p.pos + vec2(p.curl, 0.0) - p.origin,
                    p.look(smoke_alpha, smoke_size)?,
                ))
            })
    }

    /// Draws building `b`'s glows and particles: `node` is its node on screen, `z` world-to-screen,
    /// `brush` the soft vapour dot the plumes are drawn with.
    /// Call right after drawing the building, so whatever stands in front covers them.
    pub fn draw(
        &self,
        b: usize,
        node: Vec2,
        z: f32,
        emitters: impl Iterator<Item = (Emit, Vec2)>,
        brush: &Texture2D,
    ) {
        let Some(fx) = self.buildings.get(b) else {
            return;
        };
        if fx.activity <= 0.01 && fx.parts.is_empty() {
            return;
        }
        // Snapped to whole screen pixels, so particles sit on the same grid as the sprites.
        let snap = |p: Vec2| (node + p * z).round();
        for (_, at) in emitters.filter(|(k, _)| *k == Emit::Glow) {
            let a = self.glow(b, at);
            let flicker = a / fx.activity.max(1e-6);
            let c = snap(at);
            draw_circle(
                c.x,
                c.y,
                3.0 * z * flicker,
                Color::new(1.0, 0.5, 0.12, 0.25 * a),
            );
            draw_circle(
                c.x,
                c.y,
                1.5 * z * flicker,
                Color::new(1.0, 0.8, 0.4, 0.55 * a),
            );
        }
        let soft = |c: Vec2, r: f32, color: Color| {
            let params = DrawTextureParams {
                dest_size: Some(Vec2::splat(2.0 * r)),
                ..Default::default()
            };
            draw_texture_ex(brush, c.x - r, c.y - r, color, params);
        };
        let smoke_alpha = crate::tune::get("smoke.alpha");
        let smoke_size = crate::tune::get("smoke.size");
        for p in &fx.parts {
            match p.look(smoke_alpha, smoke_size) {
                Some(Look::Spark { size, color }) => {
                    let c = snap(p.pos);
                    let s = (size * z).max(1.0);
                    draw_rectangle(c.x, c.y, s, s, color);
                }
                Some(Look::Puff { radius, body, cap }) if plume(p.kind) => {
                    // Soft dots, not snapped: they overlap into one plume.
                    let c = node + (p.pos + vec2(p.curl, 0.0)) * z;
                    let r = radius * z;
                    // Lit from the upper left, like the sprites: the body, then a paler cap.
                    soft(c, r * 1.25, body);
                    soft(c - vec2(r * 0.25, r * 0.3), r * 0.8, cap);
                }
                Some(Look::Puff { radius, body, cap }) => {
                    let c = snap(p.pos);
                    let r = radius * z;
                    draw_circle(c.x, c.y, r, body);
                    draw_circle(c.x - r * 0.25, c.y - r * 0.3, r * 0.62, cap);
                }
                None => {}
            }
        }
    }
}
