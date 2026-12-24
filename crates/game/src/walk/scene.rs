use super::gpu::{self, Instance, Lighting, MeshBuffer, Renderer, View};
use super::ground::{STEP, footing, meshes, point, surface};
use super::models::{Animal, Kind, Models, sprites};
use super::regions::{self, Look};
use super::ruins::Brush;
use super::{contact, occlusion, ruins, shade, yards};
use crate::live3d::ruins::portal::PortalArt;
use crate::sunlight::{Light, Shade, ShadeBake};
use crate::{Game, Tool, clock, hash01, live3d, pixfolk, worker_shirt};
use macroquad::miniquad::CullFace;
use macroquad::prelude::*;
use sim::{
    BuildingKind, GRAIN_RIPE, Map, NodeId, Object, Regions, RuinKind, STEP_TICKS, Walker,
    WorkerState, World,
};
use std::collections::HashMap;

/// Figure ids of recruits (their building plus this), apart from workers and carriers.
const RECRUIT_ID: u32 = 20_000;

const HAZE: Color = Color::new(0.80, 0.86, 0.83, 1.);
pub(super) const ANIMAL_SCALE: f32 = 0.34 * pixfolk::MODEL_H / crate::figures::PX_PER_WORLD;
const SPRITE_SCALE: f32 = STEP / crate::TW;
/// Trees, stones and fields: model units to walk units, as big against the ground as on the map.
pub(super) const NATURE_SCALE: f32 = SPRITE_SCALE * live3d::UNIT;
/// Settlers' sprites, world px to model units.
const FOLK_SCALE: f32 = 0.34;
/// How far one unit of a building site's pile of wares (`crate::bill_piles`) lifts the next:
/// about half a ware's drawn height, so they overlap as on the map.
const PILE_LAYER: f32 = 0.55;
/// Settlers closer than this to the eye are not drawn: one passing through the camera would
/// fill the screen.
const NEAREST: f32 = 3.5;
/// Shared by the road strips, the rounds at bends and the contact under a walker.
pub(super) const ROAD_HALF: f32 = 1.28;
pub(super) const BUSY_SCALE: f32 = 1.27;
pub(super) const ROAD_TOP: f32 = 0.12;
/// Turns a live model into the ground frame. In the bake the model's +x front points to the
/// lower left of the screen and +y to the lower right, with the camera looking north: on the
/// ground that puts +x to the southwest and +y to the southeast, so the face the map shows
/// faces south here too, and the flag (southeast) stands off the +y front as it does on the map.
pub(super) const MODEL_YAW: f32 = -3. * std::f32::consts::FRAC_PI_4;
/// The bake's sun (`live3d::SUN`, in model space) turned by [`MODEL_YAW`], so a model is lit
/// on the same faces as its sprite.
#[cfg(not(target_arch = "wasm32"))]
pub(super) const SUN: Vec3 = vec3(-0.247_487_4, -0.459_619_4, 0.85);

pub(super) const VERTEX: &str = concat!(
    r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
uniform mat4 Projection;
uniform mat4 Model;
uniform vec3 Eye;
// Above zero: the vertex alpha is how much sky the vertex sees (including buildings, see
// `occlusion`); elsewhere it is the bake's part and the sky is open.
uniform float Occluded;
uniform highp vec4 Day;
varying highp vec2 uv;
varying lowp vec3 albedo;
varying lowp float seen;
varying highp vec3 world;
varying highp vec3 pos;
varying highp vec4 nrm;
// A leaf cube's face: the ways its uv runs, in the ground frame (see the fragment shader).
varying highp vec3 tanU;
varying highp vec3 tanV;
varying highp float distanceToEye;
"#,
    crate::live3d::leaf_frame!(),
    crate::live3d::open_sun!(),
    r#"
void main() {
    uv = texcoord;
    vec4 p = Model * vec4(position,1.0);
    if (normal.w > 10.5 && normal.w < 11.5) {
        // Ink round a part (`occlusion::hull`): pushed out about two pixels at any distance.
        p.xyz += normalize(mat3(Model) * normal.xyz) * (0.0032 * texcoord.x) * length(p.xyz - Eye);
    }
    world = p.xyz;
    pos = position;
    gl_Position = Projection * p;
    distanceToEye = gl_Position.w;
    albedo = color0.rgb / 255.0;
    seen = Occluded > 0.5 ? color0.a / 255.0 : 1.0;
    // The normal turned into the ground frame (models are turned and evenly scaled), and the
    // material's grain kept in w.
    vec3 n = normal.xyz;
    nrm = vec4(length(n) > 0.1 ? normalize(mat3(Model) * n) : vec3(0.0), normal.w);
    if (Occluded > 1.5) {
        float openSun = open_sun(normal.w, Day.x, uv);
        nrm.w = mod(normal.w, 32.0) - 0.45 * 0.82 * (1.0 - openSun);
    }
    // A leaf box (`nature::leaf_box`): where on its face, and the ways that runs.
    tanU = vec3(0.0);
    tanV = vec3(0.0);
    if ((nrm.w > 8.5 && nrm.w < 9.5) || (nrm.w > 22.5 && nrm.w < 23.5)) {
        vec2 f;
        vec3 u;
        vec3 v;
        leaf_frame(normalize(n), texcoord, f, u, v);
        uv = f;
        tanU = normalize(mat3(Model) * u);
        tanV = normalize(mat3(Model) * v);
    }
}"#
);

/// The light the live models are baked with (`live3d::shaders::LIT_FRAGMENT`): warm sun, a sky
/// cooler overhead than the bounce from the ground, the building's lamp, contact darkening and
/// the same grain per material. Buildings, ruins, trees and stones trace sky and sun visibility
/// once at each vertex (see `occlusion`) instead of sampling depth maps every frame. The
/// walk's leaf cubes are drawn with the rounded edges and ink of the bake's.
const FRAGMENT: &str = concat!(
    r#"#version 100
precision highp float;
uniform sampler2D Texture;
uniform float Cut;
uniform vec4 Condition;
uniform float Occluded;
uniform highp vec4 Day;
// Above zero: what is drawn turns round its own frame up in the air (the mill's sails), so it
// isn't darkened where its frame is near zero, as what stands on the ground is.
uniform float Aloft;
// 1 in the walk; 0 for portraits, which look from far off and shouldn't haze.
uniform float Haze;
uniform vec3 Sun;
uniform vec3 Eye;
// The building's lamp, on the ground: position and strength (0: none).
uniform vec4 Lamp;
// Above zero: a placement preview, screened and tinted green (or red: can't build there).
uniform vec4 Ghost;
varying highp vec2 uv;
varying lowp vec3 albedo;
varying lowp float seen;
varying highp vec3 world;
varying highp vec3 pos;
varying highp vec4 nrm;
varying highp vec3 tanU;
varying highp vec3 tanV;
varying highp float distanceToEye;
"#,
    crate::live3d::paint_noise!(),
    crate::live3d::finish!(),
    crate::live3d::leaf_light!(),
    crate::live3d::highland_light!(),
    crate::live3d::ring_light!(),
    r#"
void main() {
    vec3 haze = mix(mix(vec3(0.80,0.86,0.83), vec3(1.0,0.70,0.48), Day.z), vec3(0.20,0.26,0.41), Day.w);
    if (nrm.w > 10.5 && nrm.w < 11.5) {
        gl_FragColor = vec4(mix(vec3(0.204, 0.118, 0.078), haze, smoothstep(45.,160.,distanceToEye) * Haze), 1.0);
        return;
    }
    if (pos.z > Cut) discard;
    if (Ghost.a > 0.5 && mod(floor(gl_FragCoord.x) + floor(gl_FragCoord.y), 2.0) < 1.0) discard;
    vec4 tex = texture2D(Texture, uv);
    if (tex.a < 0.45) discard;
    vec3 c = albedo * tex.rgb;
    // A ruin's glowing seam or crystal (`live3d::Grain::Rune`, past the ink): lit on its own,
    // and the haze takes it later than the rest, so it still shows from afar.
    float emissive = 0.0;
    float kind = nrm.w;
    if (kind < -0.5) {
        // The ground and what lies flat on it: lit in the vertex colour, mottled in the plane.
        // Sunlit by its normal, unlit where it has none (a road, a path): a vertex of each in
        // one face (a road's shoulder fading into the grass) blends between the two.
        float lit = clamp(length(nrm.xyz), 0.0, 1.0);
        if (lit > 0.001) c *= mix(1.0, 0.70 + 0.36 * max(0.0, dot(nrm.xyz / lit, Sun)), lit);
        if (kind < -1.5) {
            // A footing's dry stone: courses with staggered joints, each stone its own shade.
            float row = floor(world.z / 0.9);
            float along = dot(world.xy, vec2(-nrm.y, nrm.x)) / 1.7 + row * 0.5;
            vec2 cell = vec2(fract(along), fract(world.z / 0.9));
            float joint = smoothstep(0.0, 0.06, min(cell.x, 1.0 - cell.x)) * smoothstep(0.0, 0.1, min(cell.y, 1.0 - cell.y));
            c *= (0.62 + 0.38 * joint) * (0.86 + 0.18 * hash(vec3(floor(along), row, 3.0)));
        }
        c *= 0.88 + 0.16 * noise(vec3(world.xy * 0.24, 0.0)) + 0.10 * noise(vec3(world.xy * 4.0, 0.0));
    } else if (length(nrm.xyz) > 0.1) {
        vec3 n = nrm.xyz;
        int k = int(kind + 0.5);
        // Traced sun shadow, kept under the grain (`occlusion::SHADE`): 1 in the sun.
        float shadow = clamp(1.0 + (kind - float(k)) / 0.45, 0.0, 1.0);
        shadow *= Day.y;
        float g = 1.0;
        float ink = 0.0;
        if (k == 1) {
            g = (0.90 + 0.14 * noise(vec3(uv.x * 0.7, uv.y * 9.0, 0.0)) + 0.05 * noise(vec3(uv * 3.0, 4.0))) * grime(pos);
        } else if (k == 2) {
            g = (0.92 + 0.10 * noise(pos * 2.2) + 0.05 * noise(pos * 7.0)) * grime(pos);
            // The painted stones are pale: from the eye a crag shows its sides, not the tops
            // that light it up on the map.
            if (Occluded > 0.5 && Occluded < 1.5) g *= 1.12;
        } else if (k == 3 || k == 4) {
            g = finish(k, pos);
        } else if (k == 25) {
            g = loam(pos);
        } else if (k == 5) {
            g = 0.94 + 0.08 * noise(pos * 1.6) + 0.04 * noise(vec3(uv * 14.0, 1.0));
        } else if (k == 7) {
            float d = length(uv);
            float a = atan(uv.y, uv.x);
            float rr = d * 4.5 + 0.12 * noise(vec3(uv * 2.5, 5.0));
            float ring = smoothstep(0.34, 0.47, abs(fract(rr) - 0.5)) * smoothstep(0.1, 0.2, d) * (1.0 - smoothstep(0.86, 0.94, d));
            float check = smoothstep(0.96, 0.995, cos(a * 5.0 + 1.6 * noise(vec3(uv * 1.5, 2.0))))
                * smoothstep(0.12, 0.22, d) * (1.0 - smoothstep(0.5, 0.72, d));
            g = 1.03 - 0.12 * smoothstep(0.72, 0.96, d) - 0.5 * (1.0 - smoothstep(0.07, 0.12, d)) - 0.16 * ring - 0.25 * check;
        }
        c *= g;
        // The pattern stays fixed in model space as the building weathers.
        if (Occluded > 1.5 && Condition.x > 0.0 && k >= 1 && k <= 4) {
            vec3 q = pos + vec3(Condition.y, -Condition.y, 0.0);
            float damp = 1.0 - smoothstep(0.0, 3.2, pos.z);
            float patch = noise(q * 0.76) * 0.68 + noise(q * 3.7) * 0.32;
            float age = Condition.x;
            if (k == 1) {
                // Exposed oak silvers, especially on the horizontal faces.
                float grey = dot(c, vec3(0.30, 0.56, 0.14));
                c = mix(c, vec3(grey * 1.08, grey, grey * 0.88), age * (0.25 + 0.6 * patch));
            } else if (k == 4) {
                float drip = noise(q * vec3(2.4, 2.4, 0.28));
                c *= 1.0 - age * (0.24 * smoothstep(0.39, 0.85, drip) + 0.14 * damp);
            } else {
                float moss = smoothstep(0.83 - age * 0.28, 0.98 - age * 0.28, patch + 0.21 * damp);
                float exposure = k == 3 ? 0.64 + 0.35 * n.z : 0.24 + 0.74 * damp;
                c = mix(c, vec3(0.34, 0.42, 0.16) * (0.68 + patch * 0.40), moss * exposure * age * 0.78);
                c *= 1.0 - age * (0.08 + 0.16 * damp);
            }
        }
        if (k == 9 || k == 23) {
            // A leaf cube (uv 0..1 across each face), in the leaf light the bake's are: its
            // detail (rounded edges, gradients, creases) fading out with distance, where it
            // would only shimmer.
            vec3 leaf = c;
            c = leaf_light(c, n, uv, tanU, tanV, Sun, shadow, seen, pos, (k == 23 ? 0.14 : 1.0) * (1.0 - smoothstep(45.0, 140.0, distanceToEye)));
            // From the eye a crown shows its sides and undersides, which the map never does,
            // and the map's leaf light leaves the sides dark and the undersides bright (all sky
            // and grass bounce). Real leaves are thin: the sun comes through them, so a crown's
            // sides glow green even where the sun doesn't fall on them, most on the side turned
            // from the sun and when the eye looks towards it; the undersides, which see neither
            // sky nor sun, stay the darkest. So, in the walk only: undersides half as bright,
            // sides lit through, both less deep in a crown, where the sky can't reach.
            vec3 look = normalize(world - Eye);
            float deep = mix(0.4, 1.0, seen);
            float side = 1.0 - abs(n.z);
            float lit = max(dot(n, Sun), 0.0) * shadow;
            float away = max(-dot(n, Sun), 0.0) * (0.6 + 0.4 * pow(max(dot(look, Sun), 0.0), 3.0));
            float glow = side * (0.35 * (1.0 - lit) + 0.4 * away);
            c = c * (1.0 - 0.5 * max(-n.z, 0.0)) + leaf * deep * vec3(0.50, 0.60, 0.28) * glow;
        } else if (k == 19) {
            c = ring_meadow(albedo, uv, shadow, seen);
        } else if (k == 18 || k == 20) {
            c = ring_light(albedo, pos, n, Sun, shadow, seen, k == 20 ? uv : vec2(0.0, -1.0));
        } else if ((k >= 13 && k <= 17) || k == 21 || k == 22) {
            c = highland_light(albedo, pos, k, uv.x, n, Sun, shadow, seen);
        } else if (k == 12) {
            c = albedo * (1.08 + 0.22 * noise(pos * 1.7 + vec3(0.0, 0.0, 3.0)));
            emissive = 1.0;
        } else if (k == 24) {
            float flame = (0.93 + 0.07 * Condition.w + 0.06 * noise(pos * 2.3)) * (0.48 + albedo.r);
            vec3 lamplight = vec3(1.0, 0.61, 0.20) * (0.43 + 0.72 * Day.w) * flame;
            c = mix(albedo * 0.50, lamplight, Condition.z);
        } else if (k == 6) {
            c *= 1.0 + 0.4 * noise(pos * 3.0);
        } else {
            // Thin things (`nature::WALK_THIN`: grain, sailcloth, flags) are lit on the side the
            // eye sees, and where the sun is on their other side it shines through them, warm
            // and deep in their own colour, most when the eye looks towards the sun.
            float through = 0.0;
            if (k == 10) {
                if (dot(n, Eye - world) < 0.0) n = -n;
                through = max(-dot(n, Sun), 0.0) * shadow * (0.55 + 0.45 * pow(max(dot(normalize(world - Eye), Sun), 0.0), 2.0));
            }
            float sun = max(dot(n, Sun), 0.0) * shadow;
            float up = 0.5 + 0.5 * n.z;
            // Occluded corners go a warm dark brown, not grey, as in the bake.
            vec3 sky = mix(vec3(0.58, 0.50, 0.50), vec3(0.68, 0.68, 0.74), up) * mix(vec3(0.22, 0.17, 0.15), vec3(1.0), seen);
            vec3 light = min(sky + vec3(0.72, 0.64, 0.50) * sun * mix(0.55, 1.0, seen), vec3(1.15));
            light += (vec3(0.45, 0.38, 0.22) + 0.5 * albedo) * through * 0.75;
            if (Lamp.w > 0.0) {
                vec3 d = Lamp.xyz - world;
                float dist = max(length(d), 0.001);
                light += vec3(1.0, 0.72, 0.40) * Lamp.w * max(dot(n, d / dist), 0.0) / (1.0 + 0.07 * dist * dist);
            }
            c *= light * mix(0.82, 1.0, Aloft > 0.5 ? 1.0 : smoothstep(0.0, 1.4, pos.z));
            float l = dot(c, vec3(0.299, 0.587, 0.114));
            c = mix(vec3(l), c, 1.12 + 0.25 * (1.0 - sun));
            if (k == 8) {
                vec3 h = normalize(Sun + normalize(Eye - world));
                c += albedo * vec3(0.9, 0.8, 0.6) * pow(max(dot(n, h), 0.0), 28.0) * sun;
            }
            if (Occluded > 0.5) {
                // Trees and stones: faces turning away round the silhouette darken into the ink
                // the bake draws round every part, so a crag or a trunk keeps its outline
                // against what stands behind it.
                float facing = abs(dot(n, normalize(Eye - world)));
                ink = max(ink, (1.0 - smoothstep(0.08, 0.42, facing)) * 0.6);
            }
            c = mix(c, vec3(0.204, 0.118, 0.078), ink * (1.0 - smoothstep(45.0, 140.0, distanceToEye)));
        }
    }
    if (abs(kind - 6.0) > 0.5 && (kind < 23.5 || kind > 24.5) && emissive < 0.5) {
        c *= mix(vec3(1.0), vec3(1.12, 0.88, 0.68), Day.z);
        c *= mix(vec3(1.0), vec3(0.54, 0.68, 0.96), Day.w);
        if (Lamp.w > 0.0) {
            vec3 delta = Lamp.xyz - world;
            c += Day.w * Lamp.w * vec3(0.32, 0.13, 0.034) / (1.0 + dot(delta, delta));
        }
    }
    if (Ghost.a > 0.5) c = mix(c, Ghost.rgb, 0.45);
    // The map's finish (`shaders::BRIGHT_FRAGMENT` and `COMPOSITE_FRAGMENT`), per pixel: bright
    // colours bloom a little, shadows go cool and highlights warm, with a little more
    // saturation and contrast. The haze stays as the sky is drawn.
    // Keep detail on pale masonry and roof bevels before the warm grade.
    // Leave fire, windows and lamps free to glow above the surface highlights.
    bool surface = Occluded > 1.5 && abs(kind - 6.0) > 0.5 && (kind < 23.5 || kind > 24.5);
    if (surface) {
        vec3 high = max(c - 0.68, vec3(0.0));
        c = min(c, vec3(0.68)) + high / (1.0 + 2.8 * high);
        c += vec3(0.022, 0.018, 0.014) * (1.0 - smoothstep(0.0, 0.26, max(c.r, max(c.g, c.b))));
    }
    c = clamp(c, 0.0, 1.0);
    c += c * smoothstep(0.78, 1.0, max(c.r, max(c.g, c.b))) * (surface ? 0.10 : 0.25);
    float lum = dot(c, vec3(0.299, 0.587, 0.114));
    c = mix(c, c * vec3(0.90, 0.97, 1.10), smoothstep(0.45, 0.0, lum) * 0.6);
    c = mix(c, c * vec3(1.05, 1.00, 0.93), smoothstep(0.55, 1.0, lum) * 0.5);
    c = mix(vec3(lum), c, 1.12);
    c = (c - 0.5) * 1.05 + 0.5;
    gl_FragColor = vec4(mix(clamp(c, 0.0, 1.0), haze, smoothstep(65.,205.,distanceToEye) * Haze * (1.0 - 0.5 * emissive)), 1.0);
}"#
);

struct BuildingMesh {
    pending: Option<Box<BuildingBake>>,
    shade: Option<Shade>,
    station: Option<live3d::kit::Station>,
    /// One mesh for a static model, or one per pose as in the bake (e.g. the sawmill's blade).
    /// The work or inventory phase in `Game::building_phase` picks the frame.
    frames: Vec<MeshBuffer>,
    cycle: f32,
    height: f32,
    /// The lamp inside, in model space, and its strength.
    lamp: Option<(Vec3, f32)>,
}

/// Keep the unoccluded mesh drawable while the CPU traces the poses. Swap all
/// poses together so a working building never flashes between shading modes.
struct BuildingBake {
    model: live3d::Model,
    mask: Option<ShadeBake>,
    trace: Option<occlusion::Trace>,
    pose: usize,
}

impl BuildingBake {
    fn new(model: live3d::Model) -> Self {
        Self {
            model,
            mask: None,
            trace: None,
            pose: 0,
        }
    }

    fn trace_step(&mut self) -> bool {
        let geo = if self.model.poses.is_empty() {
            &mut self.model.geo
        } else {
            &mut self.model.poses[self.pose]
        };
        let trace = self
            .trace
            .get_or_insert_with(|| occlusion::Trace::building(geo));
        if trace.step(geo) {
            self.trace = None;
            self.pose += 1;
        }
        self.pose == self.model.poses.len().max(1)
    }

    fn upload(&self) -> Vec<MeshBuffer> {
        let model = &self.model;
        match &model.spin {
            Some(spin) => (0..live3d::SPIN_FRAMES)
                .map(|f| {
                    MeshBuffer::from_geo(
                        &model
                            .geo
                            .turned(spin, spin.cycle * f as f32 / live3d::SPIN_FRAMES as f32),
                    )
                })
                .collect(),
            None if !model.poses.is_empty() => {
                model.poses.iter().map(MeshBuffer::from_geo).collect()
            }
            None => vec![MeshBuffer::from_geo(&model.geo)],
        }
    }
}

impl BuildingMesh {
    fn new(kind: BuildingKind, preview: bool, hq_size: sim::Size) -> Self {
        Self::from_model(Self::model(kind, hq_size), preview)
    }

    fn model(kind: BuildingKind, hq_size: sim::Size) -> live3d::Model {
        // The map draws the mill live too, so it is absent from the sprite bake.
        if kind == BuildingKind::Mill {
            live3d::mill::model()
        } else {
            live3d::model(kind, hq_size).expect("live building")
        }
    }

    fn from_model(model: live3d::Model, preview: bool) -> Self {
        let bake = Box::new(BuildingBake::new(model));
        Self {
            shade: None,
            station: bake.model.geo.station,
            frames: if preview { bake.upload() } else { Vec::new() },
            cycle: bake.model.spin.as_ref().map_or(1., |spin| spin.cycle),
            height: bake
                .model
                .geo
                .vertices
                .iter()
                .map(|v| v.position.z)
                .fold(0., f32::max),
            lamp: bake.model.lamp,
            pending: Some(bake),
        }
    }

    fn advance(&mut self, budget: &mut Option<f64>) {
        let Some(bake) = self.pending.as_mut() else {
            return;
        };
        if budget.is_some_and(|left| left <= 0.) {
            return;
        }
        let start = get_time();
        while budget.is_none_or(|left| get_time() - start < left) {
            if self.shade.is_none() {
                let geo = &bake.model.geo;
                let mask = bake.mask.get_or_insert_with(|| ShadeBake::new(geo));
                if mask.step(geo) {
                    self.shade = Some(bake.mask.take().unwrap().upload());
                }
            } else if bake.trace_step() {
                self.frames = bake.upload();
                self.pending = None;
                break;
            }
        }
        if let Some(left) = budget {
            *left -= get_time() - start;
        }
    }

    fn lighting(&self) -> Lighting {
        if self.pending.is_some() {
            Lighting::Open
        } else {
            Lighting::Building
        }
    }

    /// Depth testing against the actual window and furniture clips the
    /// resident. Face the opening, so no billboard corner pokes out of a wall.
    fn resident(&self, game: &Game, kind: BuildingKind, id: u32, instance: Instance, view: &View) {
        let Some(station) = self.station.filter(|_| instance.condition.z > 0.) else {
            return;
        };
        let outward = instance.model.transform_vector3(station.outward);
        let right = Vec3::Z.cross(outward);
        let motion = instance.condition.w;
        let centre = instance.model.transform_point3(station.at);
        let at = centre + right * motion * 0.16 - Vec3::Z * motion.abs() * 0.10;
        // A reach must not turn the resident around when viewed head on.
        let to_eye = view.eye - centre;
        if to_eye.length_squared() > 95. * 95. {
            return;
        }
        let facing = vec2(-to_eye.dot(right), to_eye.dot(outward));
        let trade = pixfolk::Trade::of(kind);
        let (body, shirt) = if trade != pixfolk::Trade::Carrier {
            game.art.settler(trade, id, facing, false, 0., false)
        } else {
            game.art.settlers.counter(id, facing, motion)
        };
        body.billboard(at, right, FOLK_SCALE, WHITE);
        shirt.billboard(at, right, FOLK_SCALE, crate::shirt_tint(worker_shirt(kind)));
    }

    /// The model at `angle` (see `live3d::Baked::frame`).
    fn at(&self, angle: f32) -> &MeshBuffer {
        let n = self.frames.len();
        let f = (angle.rem_euclid(self.cycle) / self.cycle * n as f32) as usize;
        &self.frames[f.min(n - 1)]
    }
}

/// A lineup frames the actual mesh. A turntable holds the camera fixed across
/// revisions, so replacing a roof or adding a finial doesn't move the ground.
#[cfg(not(target_arch = "wasm32"))]
pub(super) enum Portrait {
    Lineup { aloft: bool },
    Turntable,
}

#[cfg(not(target_arch = "wasm32"))]
impl Portrait {
    const FOVY: f32 = 45f32.to_radians();

    /// Match the map's debug hues before the walk light bake reuses vertex
    /// alpha for sky exposure. Keep every pose, including changing inventory.
    fn colour_parts(model: &mut live3d::Model) {
        model.lamp = None;
        for geo in std::iter::once(&mut model.geo).chain(&mut model.poses) {
            for v in &mut geo.vertices {
                let hue = (f32::from(v.color[3]) * 0.618_033_9).fract() * 6.;
                let rgb = [0., 4., 2.].map(|shift| {
                    let channel = (((hue + shift) % 6. - 3.).abs() - 1.).clamp(0., 1.);
                    (255. * (0.07 + 0.8 * channel)).round() as u8
                });
                v.color[..3].copy_from_slice(&rgb);
                v.normal.w = 0.;
            }
        }
    }

    fn camera(
        &self,
        kind: BuildingKind,
        height: f32,
        azimuth: f32,
        viewport: (i32, i32, i32, i32),
    ) -> Camera3D {
        let half = live3d::footprint_half(kind.size());
        let aspect = viewport.2 as f32 / viewport.3 as f32;
        let (dist, focus, rise) = match self {
            Portrait::Lineup { .. } => (
                (half * std::f32::consts::SQRT_2 * 2.4)
                    .max(height * 0.62 / (Self::FOVY * 0.5).tan()),
                height * 0.42,
                0.27,
            ),
            Portrait::Turntable => {
                // Leave room for the tall castle and the mill's rotor, and for
                // the diagonal across the footprint in narrow captures.
                let (distance, centre) = match kind {
                    BuildingKind::Mill => (5.65_f32, 1.6),
                    BuildingKind::Headquarters | BuildingKind::WorksOffice => (5.25, 1.3),
                    _ => (4.5, 0.96),
                };
                (half * distance.max(4.7 / aspect), half * centre, 0.20)
            }
        };
        Self::orbit(azimuth, viewport, dist, focus, rise)
    }

    pub(super) fn animal_camera(
        species: Animal,
        angle: f32,
        viewport: (i32, i32, i32, i32),
    ) -> Camera3D {
        // A grazing stag reaches farther sideways than the upright deer.
        // Frame them together so the camera stays put when the head drops.
        let (distance, focus, narrow) = match species {
            Animal::Deer { .. } => (17.3_f32, 4.7, 12.5),
            Animal::PackDonkey | Animal::Donkey { .. } => (11.8, 3.2, 11.),
            Animal::Pig { .. } => (8.5, 1.6, 11.),
        };
        let dist = distance.max(narrow * viewport.3 as f32 / viewport.2 as f32);
        Self::orbit(angle, viewport, dist, focus, 0.12)
    }

    fn orbit(
        azimuth: f32,
        viewport: (i32, i32, i32, i32),
        dist: f32,
        focus: f32,
        rise: f32,
    ) -> Camera3D {
        let target = vec3(0., 0., focus);
        Camera3D {
            position: target + vec3(azimuth.cos(), azimuth.sin(), rise) * dist,
            target,
            up: Vec3::Z,
            fovy: Self::FOVY,
            aspect: Some(viewport.2 as f32 / viewport.3 as f32),
            // Keep enough depth precision for the oven lining, shutters and roof trim.
            z_near: dist * 0.1,
            z_far: dist * 3.,
            viewport: Some(viewport),
            ..Default::default()
        }
    }
}

/// What `Scene::grove` looks at.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy)]
pub(super) enum Grove {
    /// The whole grove from the walker's eye.
    Eye,
    /// The whole grove from high up, as the map looks at it.
    Map,
    /// An oak and a pine up close.
    Trees,
    /// Two stone heaps up close.
    Stones,
    /// An oak and a pine filling the frame, from a few steps off.
    Close,
    /// The fields at each stage of growth and a road flag, from the eye: with the sun behind
    /// the eye (`against: false`) or in front of it, shining through them; `close` on the ripe
    /// field and the flag.
    Fields { against: bool, close: bool },
}

/// Where `Grove::Fields` puts the ripe field, away from the grove, and which way its eye
/// looks with the sun behind it.
#[cfg(not(target_arch = "wasm32"))]
const FIELDS_AT: Vec2 = vec2(20., 90.);
#[cfg(not(target_arch = "wasm32"))]
const FIELDS_LOOK: Vec2 = vec2(0.474_1, 0.880_5);

/// From one field to the next in `Grove::Fields`' row, square to the eye.
#[cfg(not(target_arch = "wasm32"))]
fn fields_across() -> Vec2 {
    vec2(-FIELDS_LOOK.y, FIELDS_LOOK.x) * live3d::nature::FIELD_HALF * NATURE_SCALE * 2.5
}

/// A ruin's kind and variant, and whether a dig stands beside it.
type RuinKey = (RuinKind, u8, bool);

pub struct Scene {
    /// The map and regional geography the terrain was built for.
    made_for: (u32, u32, u64),
    hq_size: sim::Size,
    looks: Vec<Look>,
    terrain: Vec<MeshBuffer>,
    buildings: HashMap<BuildingKind, BuildingMesh>,
    mill: Option<[MeshBuffer; 2]>,
    gpu: Renderer,
    /// The same shader for dynamic geometry still batched through macroquad.
    material: Material,
    shade: Material,
    contact: Material,
    settlers: Texture2D,
    animals: Texture2D,
    nature: Models,
    /// Each site's meshes, including grass fitted to the hillside. The variant
    /// counts sites of this kind even when the accent colours cycle.
    ruins: HashMap<RuinKey, ruins::Meshes>,
    // Each gateway follows its own slope. The lineup uses level ground at the origin.
    portals: HashMap<([u32; 2], PortalArt), (MeshBuffer, MeshBuffer, Shade)>,
    /// Trade yard prop clusters placed dynamically around finished buildings.
    yards: yards::Yards,
    yard_meshes: HashMap<live3d::yards::Cluster, BuildingMesh>,
    /// A round dot for smoke puffs and glows, and a soft one fading from its middle for haze.
    puff: Texture2D,
    haze: Texture2D,
    vapour: Texture2D,
    /// Reused scratch buffers, so per-frame dots and ink batches keep their capacity.
    dots: Vec<ruins::Dot>,
    scenery_inks: Vec<(Kind, Instance)>,
    ruin_inks: Vec<(RuinKey, Option<usize>, Instance)>,
}

impl Scene {
    pub(super) fn new(world: &World, regions: &Regions) -> Self {
        let map = &world.map;
        let looks = regions::looks(map, regions);
        let terrain = meshes(map, &looks)
            .into_iter()
            .map(MeshBuffer::from_mesh)
            .collect();
        Self {
            made_for: Self::key(world),
            hq_size: world.hq_size(),
            looks,
            terrain,
            buildings: HashMap::new(),
            mill: None,
            gpu: Renderer::new(VERTEX, FRAGMENT),
            material: walk_material(),
            shade: shade::material(),
            contact: contact::material(),
            settlers: settler_texture(),
            animals: sprites::texture(),
            nature: Models::default(),
            ruins: HashMap::new(),
            portals: HashMap::new(),
            yards: yards::Yards::default(),
            yard_meshes: HashMap::new(),
            puff: puff_texture(false),
            haze: puff_texture(true),
            vapour: live3d::ruins::vapour_texture(),
            dots: Vec::new(),
            scenery_inks: Vec::new(),
            ruin_inks: Vec::new(),
        }
    }

    fn key(world: &World) -> (u32, u32, u64) {
        // The ground never changes during a game; a new game or a loaded one may have another.
        use std::hash::{Hash, Hasher};
        let map = &world.map;
        let mut h = std::hash::DefaultHasher::new();
        world.seed.hash(&mut h);
        world.buildings[world.hq as usize].node.hash(&mut h);
        map.height.hash(&mut h);
        map.terrain.iter().for_each(|&t| (t as u8).hash(&mut h));
        (map.w, map.h, h.finish())
    }

    /// Whether this scene's ground and regions match the world.
    pub(crate) fn fits(&self, world: &World) -> bool {
        self.hq_size == world.hq_size() && self.made_for == Self::key(world)
    }

    /// `kind`'s meshes, made the first time they are wanted.
    fn building(&mut self, kind: BuildingKind, budget: &mut Option<f64>) -> &BuildingMesh {
        let mesh = self
            .buildings
            .entry(kind)
            .or_insert_with(|| BuildingMesh::new(kind, budget.is_some(), self.hq_size));
        mesh.advance(budget);
        mesh
    }

    /// How tall `kind`'s model stands, once its meshes are made (a tall guess before).
    pub(super) fn building_height(&self, kind: BuildingKind) -> f32 {
        self.buildings.get(&kind).map_or(12., |b| b.height)
    }

    /// Only for the native comparison tool, never a playable scene.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn prepare_parts(&mut self, kind: BuildingKind) {
        let mut model = BuildingMesh::model(kind, self.hq_size);
        Portrait::colour_parts(&mut model);
        self.buildings
            .insert(kind, BuildingMesh::from_model(model, false));
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn portrait_lawn(&self, cam: &Camera3D, tick: u64, r: f32) -> View {
        let light = Light::at(tick);
        let mut view = self.begin_view(cam, light.sun);
        self.material.set_uniform("Day", light.phase);
        view.light = light;
        let lawn = light.sky(
            Color::from_rgba(118, 148, 72, 255),
            Color::from_rgba(133, 119, 54, 255),
            Color::from_rgba(61, 93, 66, 255),
        );
        face(
            [
                vec3(-r, -r, -0.02),
                vec3(r, -r, -0.02),
                vec3(r, r, -0.02),
                vec3(-r, r, -0.02),
            ],
            lawn,
        );
        view
    }

    /// Keep young and adult animals at the same scale, even when comparing different meshes.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn animal_portrait(
        &mut self,
        species: Animal,
        pose: usize,
        angle: f32,
        tick: u64,
        sculpt: bool,
    ) {
        let viewport = (0, 0, screen_width() as i32, screen_height() as i32);
        let cam = Portrait::animal_camera(species, angle, viewport);
        let view = self.portrait_lawn(&cam, tick, 5.);
        if sculpt {
            self.gpu.draw(
                &view,
                self.nature.mesh(Kind::Animal(species, pose)),
                Instance::at(Mat4::IDENTITY),
            );
        } else {
            // Use the pen's draw path so the artist sees the animal that the player sees.
            self.still_animal(&view, species, pose, Vec3::ZERO, 0., 1.);
        }
        gl_use_default_material();
    }

    /// `kind` finished and at work, on a patch of lawn, seen from `azimuth` (radians round the
    /// model from its +x wall; π/4 is the map's view) a little above the ground, in the walk's
    /// light, drawn into `viewport` (GL pixels, rows from the bottom). For `--walk-lineup`.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn portrait(
        &mut self,
        kind: BuildingKind,
        azimuth: f32,
        viewport: (i32, i32, i32, i32),
        portrait: Portrait,
        game: &Game,
    ) {
        let tick = game.world.tick;
        let height = self.building(kind, &mut None).height;
        let cam = portrait.camera(kind, height, azimuth, viewport);
        let aloft = matches!(portrait, Portrait::Lineup { aloft: true });
        let r = live3d::footprint_half(kind.size()) * 1.6;
        let view = self.portrait_lawn(&cam, tick, r);
        let light = view.light;
        let angle = live3d::lineup::display_phase(kind, 0.4);
        let model = &self.buildings[&kind];
        model.shade.as_ref().expect("portrait fully baked").draw(
            &self.shade,
            view.light,
            Vec3::ZERO,
            0.,
            r,
            None,
        );
        gl_use_material(&self.material);
        let instance = Instance {
            lighting: Lighting::Building,
            condition: crate::sunlight::appearance(tick, 0, 0, true, true),
            lamp: model.lamp.map_or(Vec4::ZERO, |(at, strength)| {
                at.extend(strength * (1. + 1.4 * light.phase.w))
            }),
            aloft,
            ..Instance::at(Mat4::IDENTITY)
        };
        self.gpu.draw(&view, [model.at(angle)], instance);
        model.resident(game, kind, 0, instance, &view);
        if kind == BuildingKind::Mill {
            self.sails(&view, instance, angle);
        }
        // The model's pens are empty (the game's herds fill them), so stand a few still ones in,
        // as a working farm keeps them: (pen, across its x and y, facing, young).
        type Still = (usize, f32, f32, f32, bool);
        let (herd, pens): (&[Still], _) = match kind {
            BuildingKind::PigFarm => (
                &[
                    (0, 0.35, 0.55, 2.2, false),
                    (0, 0.72, 0.3, 0.3, true),
                    (1, 0.45, 0.45, -1.2, false),
                    (1, 0.75, 0.7, 2.9, true),
                ],
                &live3d::pigfarm::PENS[..],
            ),
            BuildingKind::DonkeyBreeder => (
                &[(0, 0.5, 0.45, 1.4, false), (1, 0.5, 0.55, -0.4, true)],
                &live3d::donkeys::PENS[..],
            ),
            _ => (&[], &[][..]),
        };
        for &(pen, u, v, yaw, young) in herd {
            let p = &pens[pen];
            let at = vec3(
                p.lo[0] + (p.hi[0] - p.lo[0]) * u,
                p.lo[1] + (p.hi[1] - p.lo[1]) * v,
                0.05,
            );
            let animal = if kind == BuildingKind::PigFarm {
                Animal::Pig { young }
            } else {
                Animal::Donkey { young }
            };
            self.still_animal(
                &view,
                animal,
                crate::figures::walk_frame(false, 0.),
                at,
                yaw,
                live3d::animals::HERD_UNIT,
            );
        }
        gl_use_default_material();
    }

    /// Draw a stationary animal in a native portrait at the supplied model scale.
    #[cfg(not(target_arch = "wasm32"))]
    fn still_animal(
        &mut self,
        view: &View,
        animal: Animal,
        pose: usize,
        at: Vec3,
        yaw: f32,
        scale: f32,
    ) {
        // A portrait camera always looks at the model origin, even when the pen
        // is off to one side. Keep the whole herd parallel to the image plane.
        let right = view.eye.truncate().normalize().perp().extend(0.);
        let frame = if pose == vox::nature::GRAZE {
            pose
        } else {
            sprites::STAND
        };
        sprites::Facing::new(view.eye, at, yaw).draw(&self.animals, animal, frame, right, scale);
    }

    /// The trees and stone heaps in a grove on a lawn, seen as `view` says, in the walk's light,
    /// drawn into `viewport` (GL pixels, rows from the bottom). For `--walk-lineup DIR --nature`.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn grove(&mut self, view: Grove, viewport: (i32, i32, i32, i32)) {
        use live3d::nature::{OAKS, PINES, STONE_SHAPES, STONE_SIZES};
        let (position, target, fovy) = match view {
            Grove::Eye => (vec3(18., -58., super::EYE), vec3(18., 0., 7.), 55.),
            Grove::Map => (vec3(18., -72., 58.), vec3(18., 2., 3.), 42.),
            Grove::Trees => (vec3(-5., -21., super::EYE), vec3(-4., 0., 9.), 65.),
            Grove::Stones => (vec3(47., -18., super::EYE), vec3(47., 0., 2.5), 65.),
            Grove::Close => (vec3(6.5, -24., super::EYE), vec3(6.5, 0., 9.5), 50.),
            Grove::Fields { against, close } => {
                // Away from the grove, looking along the sun or into it.
                let look = FIELDS_LOOK * if against { -1. } else { 1. };
                let (at, back, fovy) = if close {
                    (FIELDS_AT, 15., 50.)
                } else {
                    (FIELDS_AT - fields_across() * 1.5, 42., 55.)
                };
                (
                    (at - look * back).extend(super::EYE),
                    at.extend(if close { 2.2 } else { 1.0 }),
                    fovy,
                )
            }
        };
        let cam = Camera3D {
            position,
            target,
            up: Vec3::Z,
            fovy: f32::to_radians(fovy),
            aspect: Some(viewport.2 as f32 / viewport.3 as f32),
            viewport: Some(viewport),
            ..Default::default()
        };
        let camera_view = self.begin_view(&cam, SUN);
        let r = 120.;
        let lawn = Color::from_rgba(138, 164, 88, 255);
        face(
            [
                vec3(-r, -r, 0.),
                vec3(r, -r, 0.),
                vec3(r, r, 0.),
                vec3(-r, r, 0.),
            ],
            lawn,
        );
        let s = NATURE_SCALE;
        if let Grove::Fields { .. } = view {
            // The stages in a row across the view, the ripe field in the middle of the close
            // views, and a road flag beside it.
            let across = fields_across();
            for stage in 1..live3d::nature::FIELD_STAGES {
                let at = FIELDS_AT - across * (live3d::nature::FIELD_STAGES - 1 - stage) as f32;
                let instance = scenery_instance(at.extend(0.), MODEL_YAW, s);
                self.gpu
                    .draw(&camera_view, self.nature.mesh(Kind::Soil), instance);
                self.gpu
                    .draw(&camera_view, self.nature.mesh(Kind::Grain(stage)), instance);
            }
            self.material.set_uniform("Occluded", 1f32);
            live3d::pennant::walk((FIELDS_AT + across * 0.7).extend(0.), 0.);
            gl_use_default_material();
            return;
        }
        let tree = |pine: bool, variant: usize, young: bool, at: Vec2| {
            (
                at,
                Kind::Tree {
                    pine,
                    variant: variant % if pine { PINES } else { OAKS },
                    young,
                },
            )
        };
        let trees = [
            tree(false, 0, false, vec2(-26., 0.)),
            tree(true, 0, false, vec2(-13., 0.)),
            tree(false, 1, false, vec2(0., 0.)),
            tree(true, 1, false, vec2(13., 0.)),
            tree(false, 2, false, vec2(26., 0.)),
            tree(false, 0, true, vec2(-8., 16.)),
            tree(true, 2, false, vec2(6., 16.)),
            tree(true, 0, true, vec2(18., 16.)),
        ];
        let mut placed = Vec::new();
        for (at, kind) in trees {
            let young = matches!(kind, Kind::Tree { young: true, .. });
            placed.push((
                kind,
                at.extend(0.),
                if young {
                    s * 0.6 / live3d::nature::YOUNG_SIZE
                } else {
                    s
                },
            ));
        }
        for (shape, at) in [vec2(40., 0.), vec2(54., 0.), vec2(47., 15.), vec2(61., 15.)]
            .into_iter()
            .enumerate()
        {
            let kind = Kind::Stones {
                shape: shape % STONE_SHAPES,
                size: STONE_SIZES - 1 - shape / 3,
            };
            placed.push((kind, at.extend(0.), s));
        }
        let mut inked = Vec::new();
        for (kind, at, scale) in placed {
            let instance = scenery_instance(at, MODEL_YAW, scale);
            self.gpu
                .draw(&camera_view, self.nature.mesh(kind), instance);
            inked.push((kind, instance));
        }
        self.draw_ink(&camera_view, &inked);
        gl_use_default_material();
    }

    /// The shared mill rotor, turning about its bearing in model space.
    fn sails(&mut self, view: &View, mut instance: Instance, angle: f32) {
        use live3d::mill;
        let meshes = self
            .mill
            .get_or_insert_with(|| [mill::rotor(), mill::sailcloth()].map(MeshBuffer::from_mesh));
        instance.model *= mill::rotor_transform(angle);
        instance.aloft = true;
        instance.lighting = Lighting::Open;
        self.gpu.draw(view, meshes.iter(), instance);
    }

    fn begin_view(&self, cam: &Camera3D, sun: Vec3) -> View {
        set_camera(cam);
        self.material.set_uniform("Cut", gpu::OPEN_CUT);
        self.material.set_uniform("Sun", sun);
        self.material.set_uniform("Day", Light::at(0).phase);
        self.material.set_uniform("Eye", cam.position);
        self.material.set_uniform("Occluded", 0f32);
        self.material.set_uniform("Haze", 1f32);
        gl_use_material(&self.material);
        View::new(cam, sun)
    }

    pub(super) fn draw(&mut self, game: &Game, cam: &Camera3D, right: Vec2, forward: Vec2) {
        set_default_camera();
        let light = Light::at(game.world.tick);
        let haze = light.sky(
            HAZE,
            Color::new(1., 0.70, 0.48, 1.),
            Color::new(0.20, 0.26, 0.41, 1.),
        );
        clear_background(haze);
        let sky = light.sky(
            Color::from_rgba(122, 176, 207, 255),
            Color::from_rgba(157, 125, 165, 255),
            Color::from_rgba(24, 35, 69, 255),
        );
        let horizon = screen_height()
            * (0.5
                + (cam.target.z - cam.position.z)
                    / ((cam.target - cam.position).truncate().length()
                        * 2.
                        * (cam.fovy * 0.5).tan()));
        let top = horizon - screen_height() * 0.6;
        draw_rectangle(0., 0., screen_width(), top.max(0.), sky);
        let sky_quad = [
            (0., top, sky),
            (screen_width(), top, sky),
            (screen_width(), horizon, haze),
            (0., horizon, haze),
        ];
        quad(sky_quad.map(|(x, y, c)| Vertex::new(x, y, 0., 0., 0., c)));
        let mut view = self.begin_view(cam, light.world_sun(MODEL_YAW));
        view.light = light;
        self.material.set_uniform("Day", light.phase);
        self.gpu
            .draw(&view, &self.terrain, Instance::at(Mat4::IDENTITY));
        let half_width = (cam.fovy * 0.5).tan() * screen_width() / screen_height();
        let visible = |p: Vec3| {
            let d = p.truncate() - cam.position.truncate();
            d.length_squared() < 205. * 205.
                && d.dot(forward) > -22.
                && d.dot(right).abs() < (d.dot(forward).max(0.) + 22.) * half_width + 22.
        };
        self.yards.sync(&game.world);
        self.yards
            .draw_ground(&game.world.map, &self.looks, &visible);
        self.draw_roads(game, &visible);
        // Charge only CPU bake work so slow draw calls cannot starve the
        // last visible kind. Captures always finish before drawing.
        let mut budget = clock::capture_time().is_none().then_some(0.004);
        self.draw_buildings(&view, game, &visible, &mut budget);
        self.draw_yards(&view, &game.world.map, &visible, &mut budget);
        self.draw_scenery(&view, &game.world.map, &visible);
        self.draw_ruins(&view, game, &visible);
        let mut dots = std::mem::take(&mut self.dots);
        dots.clear();
        for (g, kind) in super::portals::markers(&game.world) {
            let at = g.at;
            if visible(at) {
                let yaw = g.facing(&game.world.map).to_angle() - std::f32::consts::FRAC_PI_2;
                self.draw_portal(&view, kind, at, yaw, Some((&game.world.map, g.arch)));
                if kind == PortalArt::Oval {
                    ruins::portal_glow(ruins::transform(at, yaw), cam, &mut dots);
                }
            }
        }
        // Lay the contacts under every figure, including other walkers crossing it.
        // Both passes take exactly the same branches for field work, culling and pens.
        let contacts = contact::Batch::begin(&self.contact, &view, &game.world);
        self.draw_folk(
            &view,
            game,
            right.extend(0.),
            forward,
            &visible,
            Some(&contacts),
        );
        contacts.finish(&self.material);
        self.draw_folk(&view, game, right.extend(0.), forward, &visible, None);
        self.draw_placement(&view, game, &mut budget);
        gl_use_default_material();
        self.draw_fx(game, cam, right.extend(0.), &visible, &mut dots);
        dots.clear();
        self.dots = dots;
        set_default_camera();
    }

    /// Smoke, steam, sparks and fire glow over working buildings, from the same particles as the
    /// map view: they rise and drift right (east) on screen there, so here they rise and drift
    /// east, whichever way the walker looks.
    fn draw_fx(
        &self,
        game: &Game,
        cam: &Camera3D,
        right: Vec3,
        visible: &impl Fn(Vec3) -> bool,
        dots: &mut Vec<ruins::Dot>,
    ) {
        use crate::fx::Look;
        use live3d::Emit;
        let map = &game.world.map;
        let turn = Vec2::from_angle(MODEL_YAW);
        // World px of the map view to model units: across as drawn, upright foreshortened by the
        // bake's 30° view.
        let (across, up) = (1. / live3d::UNIT, 1. / (live3d::UNIT * 0.866));
        let toward = (cam.position - cam.target).normalize();
        for (i, b) in game.world.buildings.iter().enumerate() {
            let emitters = game.art.walk_emitters(b.kind);
            if emitters.is_empty() || !b.is_active() || !visible(point(map, b.node)) {
                continue;
            }
            let base = base(map, b);
            let at = |e: Vec3| base + turn.rotate(e.truncate()).extend(e.z);
            for &(_, e) in emitters.iter().filter(|(k, _)| *k == Emit::Glow) {
                let a = game.fx.glow(i, e.truncate());
                if a > 0.01 {
                    let p = at(e) + toward * 0.3;
                    dots.push((
                        p.distance(cam.position),
                        p,
                        3. * across * a.sqrt(),
                        Color::new(1.0, 0.5, 0.12, 0.3 * a),
                        Brush::Puff,
                    ));
                    dots.push((
                        p.distance(cam.position) - 0.01,
                        p + toward * 0.02,
                        1.5 * across,
                        Color::new(1.0, 0.8, 0.4, 0.6 * a),
                        Brush::Puff,
                    ));
                }
            }
            for (from, offset, look) in game.fx.particles(i) {
                let Some(&(_, e)) = emitters.get(from) else {
                    continue;
                };
                let p = at(e) + Vec3::X * offset.x * across - Vec3::Z * offset.y * up;
                let d = p.distance(cam.position);
                match look {
                    Look::Spark { size, color } => {
                        dots.push((d, p, size * across * 0.6, color, Brush::Puff))
                    }
                    // Smoke, soot and steam in the ruins' soft vapour brush, a little wider than
                    // the hard dot it replaces, so the close-set puffs run into one plume.
                    Look::Puff { radius, body, cap } => {
                        let r = radius * across * 1.25;
                        dots.push((d, p, r, body, Brush::Vapour));
                        dots.push((
                            d - 0.01,
                            p + (Vec3::Z * 0.3 - right * 0.25) * r + toward * 0.03,
                            r * 0.65,
                            cap,
                            Brush::Vapour,
                        ));
                    }
                }
            }
        }
        for ruin in game.world.ruins.all() {
            let dug = game.world.dig_site(ruin.node).is_some();
            let Some(m) = self.ruins.get(&(ruin.kind, ruin.variant, dug)) else {
                continue;
            };
            if !ruin_in_view(map, ruin, visible) {
                continue;
            }
            let (base, yaw) = ruins::place(map, ruin);
            ruins::dots(
                m,
                ruins::transform(base, yaw),
                game.fx.t,
                cam.position,
                toward,
                right,
                true,
                dots,
            );
        }
        self.draw_dots(dots, toward, right);
    }

    fn draw_dots(&self, dots: &mut [ruins::Dot], toward: Vec3, right: Vec3) {
        // Back to front, so translucent puffs blend over one another.
        dots.sort_by(|a, b| b.0.total_cmp(&a.0));
        for &(_, p, r, color, brush) in dots.iter() {
            // Haze faces the eye squarely, so the big overlapping dots never cut into each other.
            let (texture, up) = match brush {
                Brush::Puff => (&self.puff, Vec3::Z),
                Brush::Haze => (&self.haze, toward.cross(right)),
                Brush::Vapour => (&self.vapour, toward.cross(right)),
            };
            draw_affine_parallelogram(
                p - right * r + up * r,
                -up * 2. * r,
                right * 2. * r,
                Some(texture),
                color,
            );
        }
    }

    fn draw_roads(&self, game: &Game, visible: &impl Fn(Vec3) -> bool) {
        let world = &game.world;
        let map = &world.map;
        for r in &world.roads {
            // Roads with a donkey are wider and gravelled, as on the map (`roads::Kind::Busy`).
            let (edge, dirt, scale) = if r.donkey.is_some() {
                (
                    Color::from_rgba(140, 131, 112, 255),
                    Color::from_rgba(176, 166, 142, 255),
                    BUSY_SCALE,
                )
            } else {
                (
                    Color::from_rgba(145, 118, 82, 255),
                    Color::from_rgba(189, 159, 113, 255),
                    1.,
                )
            };
            for ab in r.path.windows(2) {
                if !visible(point(map, ab[0])) && !visible(point(map, ab[1])) {
                    continue;
                }
                shoulder(
                    map,
                    &self.looks,
                    ab[0],
                    ab[1],
                    (1.62 * scale, 2.7 * scale),
                    edge,
                );
                strip(map, ab[0], ab[1], 1.65 * scale, 0.09, edge);
                strip(map, ab[0], ab[1], ROAD_HALF * scale, ROAD_TOP, dirt);
            }
            // Round every node, so a bend has no notch of grass on its outside.
            for &n in &r.path {
                let p = point(map, n);
                if visible(p) {
                    ring_shoulder(
                        map,
                        &self.looks,
                        p.truncate(),
                        (1.62 * scale, 2.7 * scale),
                        edge,
                    );
                    patch(map, p.truncate(), 1.65 * scale, 0.09, edge);
                    patch(map, p.truncate(), ROAD_HALF * scale, ROAD_TOP, dirt);
                }
            }
        }
        // The shrine's worn track up to its door and through it, a few orange petals on it.
        for ruin in world
            .ruins
            .all()
            .iter()
            .filter(|r| r.kind == RuinKind::Shrine)
        {
            let (base, yaw) = ruins::place(map, ruin);
            if !visible(base) {
                continue;
            }
            let turn = Vec2::from_angle(yaw);
            let track = live3d::ruins::shrine_track()
                .map(|(p, half)| (base.truncate() + turn.rotate(p), half));
            worn_track(map, &track);
            for i in 0..22u32 {
                let k = 2 + (hash01(i * 0x3F1 + 7) * (track.len() - 5) as f32) as usize;
                let ((a, half), (b, _)) = (track[k], track[k + 1]);
                let side = (b - a).normalize_or_zero().perp();
                let at = a.lerp(b, hash01(i * 0x51D + 3))
                    + side * half * (hash01(i * 0x2A7 + 5) * 1.6 - 0.8);
                let (u, v) = (
                    Vec2::from_angle(hash01(i * 0x13 + 1) * 6.3) * 0.4,
                    Vec2::from_angle(hash01(i * 0x13 + 1) * 6.3).perp() * 0.25,
                );
                face(
                    [at - u, at + v, at + u, at - v].map(|q| grounded(map, q, 0.15)),
                    Color::from_rgba(232, 138, 52, 255),
                );
            }
            // Flecks of bare dirt scattered round the track's frayed front end, so it feathers
            // into the grass.
            for i in 0..26u32 {
                let k = (hash01(i * 0x2B9 + 11) * 9.0) as usize;
                let ((a, half), (b, _)) = (track[k], track[k + 1]);
                let side = (b - a).normalize_or_zero().perp();
                let at = a.lerp(b, hash01(i * 0x1C3 + 2))
                    + side * (half + 0.9) * (hash01(i * 0x4E1 + 9) * 2.0 - 1.0);
                // Small, and only a little off the grass's green, so they soften the edge
                // rather than break it into patches.
                let color = if i % 3 == 0 {
                    Color::from_rgba(150, 136, 82, 255)
                } else {
                    Color::from_rgba(134, 138, 72, 255)
                };
                patch(map, at, 0.25 + 0.3 * hash01(i * 0x67 + 4), 0.1, color);
            }
        }
    }

    fn draw_yards(
        &mut self,
        view: &View,
        map: &Map,
        visible: &impl Fn(Vec3) -> bool,
        budget: &mut Option<f64>,
    ) {
        for p in &self.yards.placements {
            if !visible(p.pos) {
                continue;
            }
            let mesh = self
                .yard_meshes
                .entry(p.cluster)
                .or_insert_with(|| BuildingMesh::from_model(p.model(), budget.is_some()));
            mesh.advance(budget);
            if let Some(shade) = &mesh.shade {
                // No level foundation here. Project the whole shadow onto the land.
                shade.draw(
                    &self.shade,
                    view.light,
                    p.pos,
                    MODEL_YAW,
                    0.,
                    Some((map, p.node)),
                );
                gl_use_material(&self.material);
            }
            let mut instance =
                Instance::at(Mat4::from_translation(p.pos) * Mat4::from_rotation_z(MODEL_YAW));
            instance.lighting = mesh.lighting();
            instance.condition = vec4(0.18, hash01(p.seed) * 32., 0., 0.);
            self.gpu.draw(view, [mesh.at(0.)], instance);
        }
    }

    fn draw_buildings(
        &mut self,
        view: &View,
        game: &Game,
        visible: &impl Fn(Vec3) -> bool,
        budget: &mut Option<f64>,
    ) {
        let world = &game.world;
        let map = &world.map;
        for (i, b) in world.buildings.iter().enumerate() {
            let ground = point(map, b.node);
            if !visible(ground) {
                continue;
            }
            if b.dig.is_none() {
                strip(
                    map,
                    b.node,
                    world.flags[b.flag as usize].node,
                    0.83,
                    0.10,
                    Color::from_rgba(179, 151, 107, 255),
                );
            }
            let radius = live3d::footprint_half(b.size_on(map));
            let active = b.is_active();
            // A dig is never half built: each stage of the work has a pose of its own.
            let dig = b.kind == BuildingKind::DigSite;
            let whole = active || dig;
            // On a slope the building stands level on its highest ground, on a stone footing
            // down to the lowest, its top a yard of beaten earth.
            let p = base(map, b);
            let sloped = p.z > ground.z + 0.05
                || super::ground::rim(map, ground.truncate(), radius, MODEL_YAW)
                    .iter()
                    .any(|r| r.z < p.z - 0.05);
            if !sloped {
                // On the level, the ground round it trodden thin, fading into the grass; a
                // building site's bare.
                apron(
                    map,
                    &self.looks,
                    ground.truncate(),
                    radius,
                    if active { 0.65 } else { 0.9 },
                    i as u32,
                );
            } else if !dig {
                skirt(
                    map,
                    ground,
                    radius,
                    p.z,
                    Color::from_rgba(166, 150, 122, 255),
                    true,
                );
                let turn = Vec2::from_angle(MODEL_YAW);
                let corners = [vec2(-1., -1.), vec2(1., -1.), vec2(1., 1.), vec2(-1., 1.)];
                face(
                    corners
                        .map(|c| (ground.truncate() + turn.rotate(c * radius)).extend(p.z + 0.06)),
                    Color::from_rgba(145, 134, 94, 255),
                );
            }
            let angle = game.building_phase(i);
            let transform = Mat4::from_translation(p) * Mat4::from_rotation_z(MODEL_YAW);
            let height = self.building(b.kind, budget).height;
            let model = &self.buildings[&b.kind];
            let mut instance = Instance::at(transform);
            instance.lighting = model.lighting();
            instance.condition = crate::sunlight::condition(world, b);
            if whole {
                if let Some(shade) = &model.shade {
                    shade.draw(
                        &self.shade,
                        view.light,
                        p,
                        MODEL_YAW,
                        radius,
                        Some((map, b.node)),
                    );
                    gl_use_material(&self.material);
                    if sloped && dig {
                        let bank = bank(map, &self.looks, ground.truncate(), radius, p.z, i as u32);
                        shade.draw_bank(&self.shade, view.light, p, MODEL_YAW, &bank);
                        gl_use_material(&self.material);
                    }
                }
            } else {
                // The same mesh rises as materials arrive: clip in model space, not on the CPU.
                instance.cut = height * b.build_fraction();
            }
            if let Some((at, strength)) = model.lamp.filter(|_| active) {
                // Let the oven light ease in and out with the existing ember effect.
                let intensity = if b.kind == BuildingKind::Bakery {
                    0.24 + game.fx.glow(i, at.truncate())
                } else {
                    1.
                };
                let at = p + Vec2::from_angle(MODEL_YAW)
                    .rotate(at.truncate())
                    .extend(at.z);
                instance.lamp = at.extend(strength * intensity * (1. + 1.4 * view.light.phase.w));
            }
            self.gpu
                .draw(view, [model.at(if whole { angle } else { 0. })], instance);
            model.resident(game, b.kind, b.worker.unwrap_or(b.node), instance, view);
            if active && b.kind == BuildingKind::Mill {
                // The sails go up last, with the mill done.
                self.sails(view, Instance::at(transform), angle);
            }
            if !whole {
                unsafe { get_internal_gl().quad_gl.push_model_matrix(transform) };
                // Scaffolding a little above the work done, so the walls rise inside it.
                let wood = Color::from_rgba(150, 100, 57, 255);
                let r = radius * 0.83;
                let h = drawn_height(height, b);
                for x in [-r, r] {
                    for y in [-r, r] {
                        solid(vec3(x, y, h * 0.5), vec3(0.35, 0.35, h), wood);
                    }
                    for z in (1..).map(|k| k as f32 * 3.).take_while(|&z| z < h - 1.) {
                        solid(vec3(x, 0., z), vec3(0.22, 2. * r, 0.22), wood);
                        solid(vec3(0., x, z), vec3(2. * r, 0.22, 0.22), wood);
                    }
                    solid(vec3(x, 0., h - 0.45), vec3(0.25, 2. * r, 0.32), wood);
                    solid(vec3(0., x, h - 0.45), vec3(2. * r, 0.25, 0.32), wood);
                }
                unsafe { get_internal_gl().quad_gl.pop_model_matrix() };
            }
        }
    }

    fn draw_scenery(&mut self, view: &View, map: &Map, visible: &impl Fn(Vec3) -> bool) {
        // Flush building details before changing the uniform; macroquad restores the last
        // queued draw's uniforms when flushed by the next GPU mesh.
        unsafe { get_internal_gl() }.flush();
        self.material.set_uniform("Occluded", 1f32);
        // What gets inked, once the rest is drawn (another material).
        let mut inked = std::mem::take(&mut self.scenery_inks);
        inked.clear();
        for n in 0..map.len() as NodeId {
            let p = point(map, n);
            if !visible(p) {
                continue;
            }
            let variant = (n.wrapping_mul(2654435761) >> 7) as usize;
            let yaw = hash01(n) * std::f32::consts::TAU;
            match map.object[n as usize] {
                Object::Tree { age } => {
                    let pine = hash01(n.wrapping_mul(7).wrapping_add(3))
                        < self.looks[n as usize].fir_share;
                    let young =
                        (age as f32) < sim::TREE_MATURE as f32 * live3d::nature::YOUNG_UNTIL;
                    let scale = crate::tree_scale(NATURE_SCALE, age, n);
                    let kind = Kind::Tree {
                        pine,
                        variant: if young {
                            0
                        } else {
                            variant
                                % if pine {
                                    live3d::nature::PINES
                                } else {
                                    live3d::nature::OAKS
                                }
                        },
                        young,
                    };
                    patch(
                        map,
                        p.truncate(),
                        scale * 2.3,
                        0.055,
                        Color::from_rgba(102, 123, 72, 255),
                    );
                    let (at, scale) = (
                        sunk(map, p, scale * 0.8),
                        if young {
                            scale / live3d::nature::YOUNG_SIZE
                        } else {
                            scale
                        },
                    );
                    let instance = scenery_instance(at, yaw, scale);
                    self.gpu.draw(view, self.nature.mesh(kind), instance);
                    inked.push((kind, instance));
                }
                Object::Rock { amount } => {
                    let kind = Kind::Stones {
                        shape: (variant >> 3) % live3d::nature::STONE_SHAPES,
                        size: live3d::nature::stone_size(amount),
                    };
                    // Turned as on the map: their sun shadows are traced that way (`occlusion`).
                    let at = sunk(map, p, super::rock_extent(amount).0);
                    let instance = scenery_instance(at, MODEL_YAW, NATURE_SCALE);
                    self.gpu.draw(view, self.nature.mesh(kind), instance);
                    inked.push((kind, instance));
                }
                Object::Field { age } => {
                    let scale = NATURE_SCALE;
                    let bed = field_bed(map, p, live3d::nature::FIELD_HALF * scale);
                    let stage = live3d::nature::field_stage(age as f32 / GRAIN_RIPE as f32);
                    // Square to the buildings, so a field is the diamond it is on the map.
                    let instance = scenery_instance(bed, MODEL_YAW, scale);
                    self.gpu.draw(view, self.nature.mesh(Kind::Soil), instance);
                    self.gpu
                        .draw(view, self.nature.mesh(Kind::Grain(stage)), instance);
                }
                Object::Flag(id) => live3d::pennant::walk(p, id as f32),
                _ => {}
            }
        }
        self.draw_ink(view, &inked);
        self.material.set_uniform("Occluded", 0f32);
        self.scenery_inks = inked;
    }

    /// Fit each pair of feet to its terrain once. Turn the geometry into the
    /// house frame so its traced sunlight and projected shadow agree.
    fn draw_portal(
        &mut self,
        view: &View,
        kind: PortalArt,
        at: Vec3,
        yaw: f32,
        land: Option<(&Map, NodeId)>,
    ) {
        let frame = if land.is_some() { MODEL_YAW } else { 0. };
        // The seal can move back towards its approach if that ground fills up.
        // Cache the two possible slopes separately.
        let key = (at.truncate().to_array().map(f32::to_bits), kind);
        let (body, ink, shade) = self.portals.entry(key).or_insert_with(|| {
            let mut geo = portal_geometry(kind, at, yaw, land.map(|(map, _)| map));
            let stroke = if kind == PortalArt::Arch { 0.42 } else { 0.15 };
            let ink = occlusion::hull(&geo, 1., stroke, ruins::inked);
            occlusion::bake(&mut geo, &[live3d::SUN]);
            (
                MeshBuffer::from_geo(&geo),
                MeshBuffer::from_geo(&ink),
                Shade::new(&geo),
            )
        });
        if let Some((map, reserved)) = land {
            let below = surface(map, at.truncate()).map_or(reserved, |(n, _)| n);
            shade.draw(&self.shade, view.light, at, frame, 0., Some((map, below)));
            gl_use_material(&self.material);
        }
        let instance = Instance {
            lighting: Lighting::Scenery,
            ..Instance::at(ruins::transform(at, frame))
        };
        self.gpu.draw(view, [&*body], instance);
        self.gpu
            .pass(view, true, |pass| pass.draw([&*ink], instance));
    }

    /// Orthographic study of the gateway, separate from the landmark behind it.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn portal_portrait(&mut self, kind: PortalArt, angle: f32, elevation: f32) {
        let (height, fovy) = match kind {
            PortalArt::Arch => (10., 31.),
            _ if elevation < 15. => (5.25, 14.),
            _ => (4.55, 13.85),
        };
        let target = Vec3::Z * height;
        let (a, e) = (angle.to_radians(), elevation.to_radians());
        let cam = Camera3D {
            position: target + vec3(a.cos() * e.cos(), a.sin() * e.cos(), e.sin()) * 75.,
            target,
            up: Vec3::Z,
            fovy,
            // The orthographic depth range defaults to 10,000. Keep enough
            // precision to resolve the inlay and where the stone meets the ground.
            z_near: 1.,
            z_far: 160.,
            projection: Projection::Orthographics,
            ..Default::default()
        };
        let mut view = self.begin_view(&cam, live3d::SUN);
        view.haze = 0.;
        let ground = Color::from_rgba(171, 183, 166, 255);
        clear_background(ground);
        self.material.set_uniform("Haze", 0f32);
        face(
            [
                vec3(-45., -45., 0.),
                vec3(45., -45., 0.),
                vec3(45., 45., 0.),
                vec3(-45., 45., 0.),
            ],
            ground,
        );
        self.draw_portal(&view, kind, Vec3::ZERO, 0., None);
        gl_use_default_material();
        if kind == PortalArt::Oval {
            let toward = (cam.position - cam.target).normalize();
            let mut dots = Vec::new();
            ruins::portal_glow(Mat4::IDENTITY, &cam, &mut dots);
            self.draw_dots(&mut dots, toward, cam.up.cross(toward).normalize());
        }
        set_default_camera();
    }

    /// The ruins in view, traced and inked as the stone heaps are, their floating pieces turning
    /// and bobbing on the animation clock.
    fn draw_ruins(&mut self, view: &View, game: &Game, visible: &impl Fn(Vec3) -> bool) {
        let map = &game.world.map;
        let t = game.fx.t;
        let mut inks = std::mem::take(&mut self.ruin_inks);
        inks.clear();
        for ruin in game.world.ruins.all() {
            if !ruin_in_view(map, ruin, visible) {
                continue;
            }
            let (base, yaw) = ruins::place(map, ruin);
            let frame = ruins::transform(base, yaw);
            let dig = game.world.dig_site(ruin.node);
            let key = (ruin.kind, ruin.variant, dig.is_some());
            let meshes = self.ruins.entry(key).or_insert_with(|| {
                let world = |p: Vec2| frame.transform_point3(p.extend(0.0)).truncate();
                let site =
                    dig.map(|id| point(map, game.world.buildings[id as usize].node).truncate());
                let dug = |p: Vec2| {
                    let half = live3d::footprint_half(sim::Size::Small) + 0.3;
                    site.is_some_and(|c| {
                        let local = Vec2::from_angle(-MODEL_YAW).rotate(world(p) - c);
                        local.abs().max_element() < half
                    })
                };
                ruins::Meshes::new(
                    ruin.kind,
                    ruin.variant,
                    &|p| surface(map, world(p)).map_or(0.0, |(_, z)| z - base.z),
                    &|p| super::ground::water(map, world(p)).map(|z| z - base.z),
                    dig.is_some().then_some(&dug as &dyn Fn(Vec2) -> bool),
                )
            });
            unsafe { get_internal_gl() }.flush();
            self.material.set_uniform("Occluded", 1f32);
            let instance = Instance {
                lighting: Lighting::Scenery,
                ..Instance::at(frame)
            };
            self.gpu.draw(view, [&meshes.body], instance);
            inks.push((key, None, instance));
            for (i, (mesh, _, motion)) in meshes.floating.iter().enumerate() {
                let instance = Instance {
                    lighting: Lighting::Scenery,
                    aloft: true,
                    ..Instance::at(ruins::floating(frame, motion, t))
                };
                self.gpu.draw(view, [mesh], instance);
                inks.push((key, Some(i), instance));
            }
        }
        if inks.is_empty() {
            self.ruin_inks = inks;
            return;
        }
        let meshes = &self.ruins;
        self.gpu.pass(view, true, |pass| {
            for &(kind, piece, instance) in &inks {
                let m = &meshes[&kind];
                let ink = match piece {
                    None => m.ink.as_ref(),
                    Some(i) => m.floating[i].1.as_ref(),
                };
                pass.draw(ink, instance);
            }
        });
        self.material.set_uniform("Occluded", 0f32);
        self.ruin_inks = inks;
    }

    /// `kind`'s ruin as the walk draws it, on a lawn, seen from `azimuth` round it (π/4 is the
    /// painting's view) and `elevation` up, its pieces and mist at `t` seconds, into `viewport`
    /// (GL pixels, rows from the bottom). For `--walk-lineup DIR --ruins`.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn ruin_portrait(
        &mut self,
        kind: RuinKind,
        azimuth: f32,
        elevation: f32,
        fovy: f32,
        viewport: (i32, i32, i32, i32),
        t: f32,
    ) {
        let m = self
            .ruins
            .entry((kind, 0, false))
            .or_insert_with(|| ruins::Meshes::new(kind, 0, &|_| 0.0, &|_| Some(0.0), None));
        let height = m.height;
        let fovy = fovy.to_radians();
        let reach = ruins::reach(kind);
        let size = height.max(reach * 1.5);
        let dist = size * 0.62 / (fovy * 0.5).tan();
        let target = vec3(0., 0., height * 0.45);
        let cam = Camera3D {
            position: target
                + vec3(
                    azimuth.cos() * elevation.cos(),
                    azimuth.sin() * elevation.cos(),
                    elevation.sin(),
                ) * dist,
            target,
            up: Vec3::Z,
            fovy,
            aspect: Some(viewport.2 as f32 / viewport.3 as f32),
            viewport: Some(viewport),
            // Near and far no wider than the model needs, so the lawn, water and ground
            // patches a hair apart don't fight in the depth test.
            z_near: dist * 0.2,
            z_far: dist * 3.,
            ..Default::default()
        };
        // In model space: the sun as the bake has it, the lawn under the model.
        let mut view = self.begin_view(&cam, live3d::SUN);
        // Seen from far off, nearly square on as the painting is: no haze.
        view.haze = 0.;
        self.material.set_uniform("Haze", 0f32);
        let r = reach * 1.6;
        let lawn = Color::from_rgba(118, 148, 72, 255);
        face(
            [
                vec3(-r, -r, -0.02),
                vec3(r, -r, -0.02),
                vec3(r, r, -0.02),
                vec3(-r, r, -0.02),
            ],
            lawn,
        );
        if kind == RuinKind::HarbourLight {
            // Its quay stands in the water, out front.
            let water = Color::from_rgba(78, 160, 170, 255);
            let (a, b) = (super::ruins::QUAY_EDGE, 0.05);
            let ((side, from), r) = (super::ruins::QUAY_SIDE, r * 1.5);
            face(
                [vec3(a, -r, b), vec3(r, -r, b), vec3(r, r, b), vec3(a, r, b)],
                water,
            );
            face(
                [
                    vec3(from, -r, b),
                    vec3(a, -r, b),
                    vec3(a, side, b),
                    vec3(from, side, b),
                ],
                water,
            );
        }
        self.draw_ruin(kind, &view, &cam, t, true);
    }

    /// The ruin of `kind` at the model origin through `cam`: its body, floating pieces and ink,
    /// then (with `glow`) its halos and mist.
    #[cfg(not(target_arch = "wasm32"))]
    fn draw_ruin(&mut self, kind: RuinKind, view: &View, cam: &Camera3D, t: f32, glow: bool) {
        unsafe { get_internal_gl() }.flush();
        self.material.set_uniform("Occluded", 1f32);
        let m = &self.ruins[&(kind, 0, false)];
        let instance = Instance {
            lighting: Lighting::Scenery,
            ..Instance::at(Mat4::IDENTITY)
        };
        self.gpu.draw(view, [&m.body], instance);
        let pieces: Vec<Instance> = m
            .floating
            .iter()
            .map(|(_, _, motion)| Instance {
                lighting: Lighting::Scenery,
                aloft: true,
                ..Instance::at(ruins::floating(Mat4::IDENTITY, motion, t))
            })
            .collect();
        for ((mesh, _, _), &instance) in m.floating.iter().zip(&pieces) {
            self.gpu.draw(view, [mesh], instance);
        }
        self.gpu.pass(view, true, |pass| {
            pass.draw(m.ink.as_ref(), instance);
            for ((_, ink, _), &instance) in m.floating.iter().zip(&pieces) {
                pass.draw(ink.as_ref(), instance);
            }
        });
        self.material.set_uniform("Occluded", 0f32);
        gl_use_default_material();
        if !glow {
            return;
        }
        let toward = (cam.position - cam.target).normalize();
        let right = Vec3::Z.cross(toward).normalize();
        let mut dots = Vec::new();
        // An orthographic camera sees along parallel rays: as if from very far back.
        let eye = if matches!(cam.projection, Projection::Orthographics) {
            cam.position + toward * 1e4
        } else {
            cam.position
        };
        ruins::dots(m, Mat4::IDENTITY, t, eye, toward, right, false, &mut dots);
        self.draw_dots(&mut dots, toward, right);
    }

    /// `kind` as its painting shows it: orthographic, 45° round and 30° up, `ppu` pixels per
    /// unit, its node at `anchor` (pixels from the top left of `viewport`), on a disc as wide as
    /// its painted island. Into `target` if given, else onto the screen; `viewport` is x, y from
    /// the bottom, w, h. A `mask` leaves out the halos and mist and draws the island plain, for
    /// comparing the outline with the painting's.
    #[cfg(not(target_arch = "wasm32"))]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn ruin_ortho(
        &mut self,
        kind: RuinKind,
        ppu: f32,
        anchor: Vec2,
        viewport: (i32, i32, i32, i32),
        target: Option<RenderTarget>,
        mask: bool,
        t: f32,
    ) {
        self.ruins
            .entry((kind, 0, false))
            .or_insert_with(|| ruins::Meshes::new(kind, 0, &|_| 0.0, &|_| Some(0.0), None));
        let (w, h) = (viewport.2 as f32, viewport.3 as f32);
        let toward = live3d::VIEW.normalize();
        let right = vec3(-1., 1., 0.).normalize();
        let up = toward.cross(right);
        let centre = -(right * (anchor.x - w * 0.5) + up * (h * 0.5 - anchor.y)) / ppu;
        // Near enough that the ink is about as thick as in play.
        let cam = Camera3D {
            position: centre + toward * 150.,
            target: centre,
            up: Vec3::Z,
            fovy: h / ppu,
            aspect: Some(w / h),
            projection: Projection::Orthographics,
            render_target: target,
            viewport: Some(viewport),
            z_near: 1.,
            z_far: 400.,
        };
        let mut view = self.begin_view(&cam, live3d::SUN);
        if cam.render_target.is_some() {
            clear_background(Color::new(0., 0., 0., 0.));
        }
        view.haze = 0.;
        self.material.set_uniform("Haze", 0f32);
        let r = live3d::ruins::painted_island_radius(kind);
        // The ring brings its own path and scalloped meadow.
        if kind != RuinKind::StoneRing {
            let ground = if mask {
                WHITE
            } else {
                Color::from_rgba(118, 148, 72, 255)
            };
            let rim = |a: f32| vec3(a.cos() * r, a.sin() * r, -0.02);
            for i in 0..48 {
                let (a, b) = (
                    i as f32 / 48. * std::f32::consts::TAU,
                    (i + 1) as f32 / 48. * std::f32::consts::TAU,
                );
                face([vec3(0., 0., -0.02), rim(a), rim(b), rim(b)], ground);
            }
        }
        if kind == RuinKind::HarbourLight && !mask {
            let water = Color::from_rgba(78, 160, 170, 255);
            let (a, b) = (super::ruins::QUAY_EDGE, 0.05);
            let ((side, from), r) = (super::ruins::QUAY_SIDE, r * 1.5);
            face(
                [vec3(a, -r, b), vec3(r, -r, b), vec3(r, r, b), vec3(a, r, b)],
                water,
            );
            face(
                [
                    vec3(from, -r, b),
                    vec3(a, -r, b),
                    vec3(a, side, b),
                    vec3(from, side, b),
                ],
                water,
            );
        }
        self.draw_ruin(kind, &view, &cam, t, !mask);
    }

    fn draw_ink(&self, view: &View, inked: &[(Kind, Instance)]) {
        self.gpu.pass(view, true, |pass| {
            for &(kind, instance) in inked {
                pass.draw(self.nature.ink(kind), instance);
            }
        });
    }

    fn draw_folk(
        &mut self,
        view: &View,
        game: &Game,
        right: Vec3,
        forward: Vec2,
        visible: &impl Fn(Vec3) -> bool,
        contacts: Option<&contact::Batch<'_>>,
    ) {
        let world = &game.world;
        let map = &world.map;
        let pose = |w: &Walker, id: u32| {
            let a = point(map, w.pos);
            let b = w.next.map_or(a, |n| point(map, n));
            let t = ((w.step as f32 + game.alpha()) / STEP_TICKS as f32).min(1.);
            let delta = w
                .next
                .map_or(Vec2::from_angle(hash01(id) * std::f32::consts::TAU), |_| {
                    (b - a).truncate()
                });
            (
                a.lerp(b, t),
                delta.to_angle(),
                vec2(delta.dot(right.truncate()), -delta.dot(forward) * 0.6),
                crate::figures::walk_phase(w.path.len(), t),
            )
        };
        let figure = |w: &Walker,
                      trade: pixfolk::Trade,
                      id,
                      shirt,
                      load: Option<sim::Ware>,
                      donkey: bool| {
            let (p, yaw, dir, phase) = pose(w, id);
            if !visible(p) || p.truncate().distance(view.eye.truncate()) < NEAREST {
                return;
            }
            if let Some(shade) = contacts {
                shade.walker(w, p, yaw, donkey);
                return;
            }
            let scale = FOLK_SCALE;
            let pack = donkey.then(|| sprites::Facing::new(view.eye, p, yaw));
            if let Some(facing) = &pack {
                facing.draw(
                    &self.animals,
                    Animal::PackDonkey,
                    sprites::stride(w.is_moving(), phase),
                    right,
                    ANIMAL_SCALE,
                );
            } else {
                let cells =
                    pixfolk::walk_cells(trade, id, dir, w.is_moving(), phase, load.is_some());
                draw_settler(&self.settlers, cells, p, right, shirt);
            }
            if let Some(ware) = load {
                let cargo = game.art.ware(ware);
                let h = if donkey {
                    vox::nature::DONKEY_LOAD_Z * ANIMAL_SCALE + cargo.pack_lift * scale
                } else {
                    pixfolk::head_top(trade) * scale
                };
                // Keep the load just in front of the cap. Coplanar billboards can
                // leave a hairline through the load on a 16-bit depth buffer.
                let at = pack.map_or(p - forward.extend(0.) * 0.04, |facing| {
                    facing.rack(forward, ANIMAL_SCALE, ware)
                });
                cargo
                    .sprite
                    .billboard(at + Vec3::Z * h, right, scale, WHITE);
            }
        };
        // Only the colour pass draws loose wares and construction markers.
        let (flags, sites) = match contacts {
            Some(_) => (&[][..], &[][..]),
            None => (&world.flags[..], &world.buildings[..]),
        };
        // Wares waiting at the flags, in the map's places round the pole (`Game::draw_flag`).
        {
            const SLOTS: [(f32, f32); 8] = [
                (-6.0, 1.0),
                (6.0, 1.0),
                (-4.0, 5.0),
                (4.0, 5.0),
                (-9.0, -3.0),
                (9.0, -3.0),
                (0.0, 7.0),
                (0.0, -4.0),
            ];
            for flag in flags {
                let base = point(map, flag.node);
                if flag.goods.is_empty() || !visible(base) {
                    continue;
                }
                for (i, gid) in flag.goods.iter().enumerate() {
                    let (dx, dy) = SLOTS[i % SLOTS.len()];
                    let at = grounded(map, base.truncate() + vec2(dx, -dy) * SPRITE_SCALE, 0.);
                    game.art
                        .ware(world.goods[gid].ware)
                        .sprite
                        .billboard(at, right, FOLK_SCALE, WHITE);
                }
            }
            // At a building site, its materials laid out in two rows beside it, as the map's
            // checklist (`crate::bill_piles`): what has come, and a bare patch under each slot or
            // pile still short. A big bill's piles rise as their units come.
            for b in sites {
                let sim::BuildState::Construction { delivered, .. } = &b.state else {
                    continue;
                };
                let base = base(map, b);
                if !visible(base) {
                    continue;
                }
                let half = live3d::footprint_half(b.size_on(map));
                let turn = Vec2::from_angle(MODEL_YAW);
                let piles = crate::bill_piles(&b.cost(), delivered);
                // Piled, the columns spread a little and the back row sits between the front
                // piles, which would otherwise hide it.
                let piled = piles.iter().any(|p| p.units > 1);
                let (step, stagger) = if piled { (2.2, 1.1) } else { (1.7, 0.) };
                for pile in piles {
                    let col = pile.col as f32 * step + pile.row as f32 * stagger;
                    let local = vec2(half * 0.7 - col, half + 1.2 + pile.row as f32 * 1.7);
                    let foot = base.truncate() + turn.rotate(local);
                    if pile.have < pile.units {
                        patch(map, foot, 0.55, 0.07, Color::from_rgba(196, 186, 150, 255));
                    }
                    let ware = &game.art.ware(pile.ware).sprite;
                    for level in 0..pile.have {
                        ware.billboard(
                            grounded(map, foot, level as f32 * PILE_LAYER),
                            right,
                            FOLK_SCALE,
                            WHITE,
                        );
                    }
                }
            }
        }
        for (i, c) in world.carriers.iter().enumerate() {
            figure(
                &c.walker,
                pixfolk::Trade::Carrier,
                i as u32,
                pixfolk::CARRIER_SHIRT,
                c.carrying.map(|id| world.goods[&id].ware),
                c.donkey,
            );
        }
        let t = clock::now() as f32;
        for (i, w) in world.workers.iter().enumerate() {
            if w.state == WorkerState::Inside {
                continue;
            }
            // Work poses are already in the walk atlas. Draw them at the job site
            // even while the map is still baking its settlers.
            if let Some((pose, at, toward)) = work_spot(game, i) {
                if visible(at) && at.truncate().distance(view.eye.truncate()) >= NEAREST {
                    if let Some(shade) = contacts {
                        shade.boots(at);
                        continue;
                    }
                    let dir = vec2(toward.dot(right.truncate()), -toward.dot(forward) * 0.6);
                    let cells = pixfolk::work_cells(
                        pose,
                        i as u32,
                        dir,
                        game.work_frame(pose, i as u32, t),
                    );
                    draw_settler(&self.settlers, cells, at, right, worker_shirt(w.kind));
                }
                continue;
            }
            figure(
                &w.walker,
                pixfolk::Trade::of(w.kind),
                i as u32,
                worker_shirt(w.kind),
                w.carrying,
                false,
            );
        }
        // Workers walking in to a finished building, with the trade's tool if it needs one.
        for r in &world.recruits {
            let kind = world.buildings[r.building as usize].kind;
            let tool = kind.spec().tool.then_some(sim::Ware::Tools);
            figure(
                &r.walker,
                pixfolk::Trade::of(kind),
                RECRUIT_ID + r.building,
                worker_shirt(kind),
                tool,
                false,
            );
        }
        for (&id, a) in &world.animals {
            let (p, yaw, _, phase) = pose(&a.walker, id);
            if visible(p) {
                if let Some(shade) = contacts {
                    shade.walker(&a.walker, p, yaw, true);
                    continue;
                }
                let frame = if !a.walker.is_moving()
                    && (world.tick / 60 + u64::from(id)).is_multiple_of(3)
                {
                    vox::nature::GRAZE
                } else {
                    sprites::stride(a.walker.is_moving(), phase)
                };
                sprites::Facing::new(view.eye, p, yaw).draw(
                    &self.animals,
                    Animal::Deer {
                        stag: id.is_multiple_of(3),
                    },
                    frame,
                    right,
                    ANIMAL_SCALE,
                );
            }
        }
        let turn = Vec2::from_angle(MODEL_YAW);
        let unit = live3d::animals::HERD_UNIT;
        for (i, b) in world.buildings.iter().enumerate() {
            if !matches!(b.kind, BuildingKind::PigFarm | BuildingKind::DonkeyBreeder)
                || !visible(point(map, b.node))
            {
                continue;
            }
            let base = base(map, b);
            let pen_point = |pos: Vec2| base.truncate() + turn.rotate(pos * unit);
            if let Some(shade) = contacts {
                // Top of the pig wallows or the breeder's packed earth.
                let floor = base.z
                    + if b.kind == BuildingKind::PigFarm {
                        0.09
                    } else {
                        0.06
                    };
                for (pos, heading, young) in game.herds.footprints(i) {
                    let scale = unit * if young { 0.6 } else { 1. };
                    shade.pen(pen_point(pos), turn.rotate(heading), scale, floor);
                }
                continue;
            }
            for a in game.herds.views(i) {
                let animal = if a.donkey {
                    Animal::Donkey { young: a.young }
                } else {
                    Animal::Pig { young: a.young }
                };
                // Herds walk in herd units; the pens' floor is the model's ground, unless the hill
                // under it rises higher.
                let at = pen_point(a.pos);
                let ground = surface(map, at).map_or(base.z, |(_, z)| z.max(base.z));
                sprites::Facing::new(
                    view.eye,
                    at.extend(ground + 0.05),
                    MODEL_YAW + a.heading.to_angle(),
                )
                .draw(
                    &self.animals,
                    animal,
                    sprites::stride(a.moving, a.phase),
                    right,
                    unit,
                );
            }
        }
    }

    fn draw_placement(&mut self, view: &View, game: &Game, budget: &mut Option<f64>) {
        let world = &game.world;
        let map = &world.map;
        if matches!(game.tool, Tool::Build(_) | Tool::Flag) {
            // For mines and fishers, what lies underneath too, as on the map: the wanted
            // deposit bright, the others faint.
            let wanted = match game.tool {
                Tool::Build(k) => match k.spec().job {
                    sim::Job::Mine { deposit, .. } => Some(deposit),
                    sim::Job::Field {
                        task: sim::Task::Fish,
                        ..
                    } => Some(sim::Deposit::Fish),
                    _ => None,
                },
                _ => None,
            };
            for n in 0..map.len() as NodeId {
                let p = point(map, n);
                if p.distance_squared(view.eye) > super::REACH * super::REACH {
                    continue;
                }
                let r = map.resource[n as usize];
                if wanted.is_some()
                    && r.kind != sim::Deposit::None
                    && map.object[n as usize] == Object::None
                {
                    let c = crate::deposit_color(r.kind);
                    // Faint: most of the way to the grass.
                    let grass = Color::from_rgba(110, 132, 78, 255);
                    let mix = if Some(r.kind) == wanted { 0. } else { 0.65 };
                    let c = Color::new(
                        c.r + (grass.r - c.r) * mix,
                        c.g + (grass.g - c.g) * mix,
                        c.b + (grass.b - c.b) * mix,
                        1.,
                    );
                    patch(
                        map,
                        p.truncate() + vec2(1.4, 1.4),
                        0.6 + r.amount as f32 * 0.14,
                        0.2,
                        c,
                    );
                }
                let valid = match game.tool {
                    Tool::Build(k) => {
                        world.can_place(k, n)
                            && super::Walk::build_clear(world, k, n, view.eye.truncate())
                    }
                    _ => world.can_place_flag(n),
                };
                if valid {
                    let mark = Color::from_rgba(221, 230, 187, 255);
                    face(
                        [
                            vec2(-0.65, 0.),
                            vec2(0., 0.65),
                            vec2(0.65, 0.),
                            vec2(0., -0.65),
                        ]
                        .map(|d| grounded(map, p.truncate() + d, 0.22)),
                        mark,
                    );
                }
            }
        }
        let green = Color::from_rgba(146, 242, 142, 255);
        if let (Tool::Road, Some(start)) = (game.tool, game.road_start) {
            outline(map, start, green);
        }
        if let Some(n) = game.hover {
            let red = Color::from_rgba(240, 94, 77, 255);
            let valid = match game.tool {
                Tool::Build(k) => {
                    world.can_place(k, n)
                        && super::Walk::build_clear(world, k, n, view.eye.truncate())
                }
                Tool::Flag => world.can_place_flag(n),
                Tool::Road => match game.road_start {
                    None => world.flag_at(n).is_some(),
                    Some(start) => {
                        if let Some(path) = world.find_road_path(start, n) {
                            let mut a = start;
                            for b in path {
                                strip(map, a, b, 0.7, 0.24, green);
                                a = b;
                            }
                            true
                        } else {
                            start == n
                        }
                    }
                },
                Tool::Inspect => true,
            };
            if game.tool != Tool::Inspect {
                let color = if valid { green } else { red };
                outline(map, n, color);
                if let Tool::Build(k) = game.tool {
                    for f in world.footprint(k.size(), n) {
                        outline(map, f, color);
                    }
                    if let Some(f) = world.building_gate(k, n) {
                        if k == BuildingKind::DigSite {
                            outline(map, f, color);
                        } else {
                            strip(map, n, f, 0.35, 0.26, color);
                        }
                    }
                    // The building itself, see-through and tinted, standing where it would.
                    let p = footing(map, n, live3d::footprint_half(k.size()), MODEL_YAW);
                    let instance = Instance {
                        lighting: self.building(k, budget).lighting(),
                        ghost: vec4(color.r, color.g, color.b, 1.),
                        ..Instance::at(Mat4::from_translation(p) * Mat4::from_rotation_z(MODEL_YAW))
                    };
                    self.gpu.draw(view, [self.buildings[&k].at(0.)], instance);
                }
            }
        }
    }
}

/// Whether any of `ruin` is in view: its middle, or a point out at its edge.
fn ruin_in_view(map: &Map, ruin: &sim::Ruin, visible: &impl Fn(Vec3) -> bool) -> bool {
    let c = point(map, ruin.node);
    let r = ruins::reach(ruin.kind);
    [Vec2::ZERO, Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y]
        .iter()
        .any(|&d| visible(c + (d * r).extend(0.)))
}

fn model_at(pos: Vec3, yaw: f32, scale: f32) -> Mat4 {
    Mat4::from_scale_rotation_translation(Vec3::splat(scale), Quat::from_rotation_z(yaw), pos)
}

fn scenery_instance(at: Vec3, yaw: f32, scale: f32) -> Instance {
    Instance {
        lighting: Lighting::Scenery,
        ..Instance::at(model_at(at, yaw, scale))
    }
}

/// Where worker `i` stands at work in the field (`Game::work_pose` places it on the map), in
/// what pose, and which way (on the ground) it faces.
fn work_spot(game: &Game, i: usize) -> Option<(crate::Pose, Vec3, Vec2)> {
    use crate::Pose;
    let world = &game.world;
    let map = &world.map;
    let w = &world.workers[i];
    if w.state != WorkerState::Working {
        return None;
    }
    let target = w.target?;
    let sim::Job::Field { task, .. } = w.kind.spec().job else {
        return None;
    };
    let tp = point(map, target).truncate();
    // Left or right of the spot (east or west, the map's left and right), a little south of it.
    let side = if hash01((i as u32).wrapping_mul(31).wrapping_add(target)) < 0.5 {
        -1.
    } else {
        1.
    };
    let beside = |p: Vec2, d: f32| (p + vec2(side * d, -1.5) * SPRITE_SCALE, vec2(-side, 0.));
    let ((at, toward), pose) = match task {
        sim::Task::CutTree => (beside(tp, 7.), Pose::Chop),
        sim::Task::Quarry => (beside(tp, 9.), Pose::Pick),
        sim::Task::PlantTree => (beside(tp, 5.), Pose::Dig),
        sim::Task::Farm => match map.object[target as usize] {
            Object::Field { age } if age >= GRAIN_RIPE => (beside(tp, 8.), Pose::Reap),
            _ => (beside(tp, 4.), Pose::Sow),
        },
        sim::Task::Fish => {
            let water = map
                .neighbors(target)
                .find(|&nb| map.resource[nb as usize].kind == sim::Deposit::Fish)
                .or_else(|| {
                    map.neighbors(target)
                        .find(|&nb| map.terrain[nb as usize] == sim::Terrain::Water)
                })?;
            let wp = point(map, water).truncate();
            ((tp.lerp(wp, 0.3), wp - tp), Pose::Fish)
        }
        sim::Task::Hunt => {
            let prey = w
                .prey
                .and_then(|id| world.animals.get(&id))
                .map_or(tp, |a| {
                    let from = point(map, a.walker.pos);
                    let to = a.walker.next.map_or(from, |n| point(map, n));
                    from.lerp(to, (a.walker.step as f32 / STEP_TICKS as f32).min(1.))
                        .truncate()
                });
            (beside(prey, 14.), Pose::Shoot)
        }
    };
    Some((pose, grounded(map, at, 0.), toward))
}

/// Level the seedbed (turned by [`MODEL_YAW`]) across the terrain triangles and join its exposed
/// edges to the hillside. Even the first green tips stay above ground.
/// `p` sunk to the lowest ground within `r` of it, so on a slope a trunk or a heap of stones
/// goes into the hill on its high side rather than hang over it on its low side.
pub(super) fn sunk(map: &Map, p: Vec3, r: f32) -> Vec3 {
    let low = (0..12)
        .map(|k| {
            grounded(
                map,
                p.truncate() + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 12.) * r,
                0.,
            )
            .z
        })
        .fold(p.z, f32::min);
    p.truncate().extend(low)
}

/// How tall `b` is drawn when its finished model is `full` tall: under construction, its
/// scaffolding, a little above the work done. Picking uses the same, so clicks pass over a site.
pub(super) fn drawn_height(full: f32, b: &sim::Building) -> f32 {
    if b.is_active() || b.kind == BuildingKind::DigSite {
        full
    } else {
        (full * b.build_fraction() + 1.2).max(2.4)
    }
}

/// Where `b`'s model stands: its node, raised to the highest ground under its footprint.
pub(super) fn base(map: &Map, b: &sim::Building) -> Vec3 {
    footing(
        map,
        b.node,
        live3d::footprint_half(b.size_on(map)),
        MODEL_YAW,
    )
}

fn field_bed(map: &Map, center: Vec3, half: f32) -> Vec3 {
    skirt(
        map,
        center,
        half,
        center.z,
        Color::from_rgba(108, 82, 55, 255),
        false,
    ) + Vec3::Z * 0.035
}

/// Sides from the ground up to `top` round the square `half` out from `center` (turned as the
/// models are): a field's bed of earth, a building's stone footing on a slope. Returns the
/// middle of its top, raised to the highest ground under it if that is above `top`.
fn skirt(map: &Map, center: Vec3, half: f32, top: f32, color: Color, stone: bool) -> Vec3 {
    let rim = super::ground::rim(map, center.truncate(), half, MODEL_YAW);
    let top = rim.iter().fold(top, |z, p| z.max(p.z));
    for i in 0..rim.len() {
        let (a, b) = (rim[i], rim[(i + 1) % rim.len()]);
        let side = [a, b, b.truncate().extend(top), a.truncate().extend(top)];
        let normal = (b - a).cross(Vec3::Z).normalize_or_zero();
        let normal = if normal.dot(a.truncate().extend(0.) - center.truncate().extend(0.)) < 0. {
            -normal
        } else {
            normal
        };
        quad(side.map(|p| {
            let mut v = Vertex::new2(p, Vec2::ZERO, color);
            v.normal = normal.extend(if stone { -2. } else { -1. });
            v
        }));
    }
    center.truncate().extend(top)
}

/// The earth under a dig: the land banked up to `top`, its turf grown over all but the soil along
/// the rim, so the site lies in the ground and not on it. A stone footing would make the buried
/// pavement look newly built. Returns its faces, for the shade that falls on them.
fn bank(map: &Map, looks: &[Look], centre: Vec2, half: f32, top: f32, seed: u32) -> Vec<[Vec3; 3]> {
    const SIDE: usize = 14;
    const RINGS: usize = 3;
    // The rim above is a model's and lit as one, a little darker and warmer.
    let earth = Vec3::from_array(live3d::Mat::Subsoil.rgb().map(|c| c as f32 / 255.));
    let earth = earth * vec3(0.92, 0.84, 0.78);
    let turn = Vec2::from_angle(MODEL_YAW);
    let corners = [vec2(-1., -1.), vec2(1., -1.), vec2(1., 1.), vec2(-1., 1.)];
    let place = |j: usize, ring: usize| {
        let (side, t) = ((j / SIDE) % 4, (j % SIDE) as f32 / SIDE as f32);
        let edge = corners[side].lerp(corners[(side + 1) % 4], t);
        // Straight out from the side it is on, fanning round a corner.
        let out = (edge * edge.abs().powf(6.)).normalize();
        let foot = centre + turn.rotate(edge * half);
        let fall = (top - grounded(map, foot, 0.).z).max(0.);
        let own = hash01(
            seed.wrapping_mul(389)
                .wrapping_add((j % (4 * SIDE)) as u32 * 31 + ring as u32),
        );
        // The bill's piles lie close along the +y side.
        let most = if out.y > 0.7 { 0.65 } else { 3. };
        let along = edge.dot(vec2(3.1, 2.3)) + seed as f32;
        let spread = (0.8 + 1.3 * fall).min(most) * (0.92 + 0.16 * along.sin());
        let k = ring as f32 / RINGS as f32;
        let rag = if ring == 0 { 0. } else { (own - 0.5) * 0.4 * k };
        // From a little way up the rim, so the two run on as one slope.
        let local = edge * (half - 0.2) + out * (spread + 0.2) * (k + rag);
        // Worn round at the corners, more towards the foot.
        let local = live3d::dig::rounded(local, local.abs().max_element(), 0.6 + 0.8 * spread * k);
        let p = centre + turn.rotate(local);
        let land = grounded(map, p, 0.05).z;
        let z = if ring == RINGS {
            land
        } else {
            let lump = if ring == 0 { 0. } else { 0.16 * (own - 0.5) };
            land.max((top + 0.34).lerp(land, k.powf(0.7)) + lump)
        };
        p.extend(z)
    };
    let mut faces = vec![];
    for ring in 0..RINGS {
        for j in 0..4 * SIDE {
            let p = [
                place(j, ring),
                place(j + 1, ring),
                place(j + 1, ring + 1),
                place(j, ring + 1),
            ];
            let mut normal = (p[2] - p[0]).cross(p[3] - p[1]).normalize_or_zero();
            if normal.z < 0. {
                normal = -normal;
            }
            // The turf thins towards the soil, further down here than there.
            let turf = |q: Vec3, ring: usize| {
                let patch = (q.x * 0.9 + q.y * 0.5).sin() * (q.y * 1.1 - q.x * 0.4).cos();
                match ring {
                    0 => 0.25 + 0.2 * patch,
                    1 => 0.88 + 0.12 * patch,
                    _ => 1.,
                }
            };
            let rings = [ring, ring, ring + 1, ring + 1];
            quad(std::array::from_fn(|i| {
                let mut v =
                    ground_vertex(map, looks, p[i].truncate(), 0., earth, turf(p[i], rings[i]));
                v.position = p[i];
                // Less of the slope's own light towards the foot, where it runs into the meadow.
                let land = v.normal.truncate();
                let own = 0.4 * (1. - rings[i] as f32 / RINGS as f32);
                v.normal = land.lerp(normal, own).normalize_or_zero().extend(-1.);
                v
            }));
            faces.extend([[p[0], p[1], p[2]], [p[0], p[2], p[3]]]);
        }
    }
    faces
}

/// The walk's material for the dynamic geometry, with the same lighting and depth as the meshes.
fn walk_material() -> Material {
    load_material(
        ShaderSource::Glsl {
            vertex: VERTEX,
            fragment: FRAGMENT,
        },
        MaterialParams {
            uniforms: gpu::INSTANCE_UNIFORMS
                .into_iter()
                .map(|(name, ty)| UniformDesc::new(name, ty))
                .collect(),
            pipeline_params: gpu::pipeline_params(CullFace::Nothing),
            ..Default::default()
        },
    )
    .expect("walk scene material")
}

/// A white disc with a soft rim, for puffs and glows.
/// A white dot: crisp-edged, or `soft`, fading out over its outer third.
fn puff_texture(soft: bool) -> Texture2D {
    const N: u16 = 32;
    let mut image = Image::gen_image_color(N, N, Color::new(1., 1., 1., 0.));
    for y in 0..N {
        for x in 0..N {
            let d = vec2(x as f32 + 0.5, y as f32 + 0.5).distance(Vec2::splat(N as f32 * 0.5))
                / (N as f32 * 0.5);
            let a = if soft {
                ((1. - d) / 0.35).clamp(0., 1.).powf(1.3)
            } else {
                ((1. - d) * 6.).clamp(0., 1.)
            };
            image.set_pixel(x as u32, y as u32, Color::new(1., 1., 1., a));
        }
    }
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Linear);
    texture
}

// Decode once per walk scene. Returning to the map keeps the scene for the next walk.
fn settler_texture() -> Texture2D {
    let image = Image::from_file_with_format(pixfolk::WALK_ATLAS, Some(ImageFormat::Png))
        .expect("walk settler atlas");
    crate::art::mip_texture(image.width as u32, image.height as u32, &image.bytes, true)
}

/// The same upright quad as Sprite::billboard, with both layers in one texture.
fn draw_settler(tex: &Texture2D, cells: pixfolk::WalkCells, at: Vec3, right: Vec3, shirt: Color) {
    let (w, h) = (cells.width, pixfolk::CELL_HEIGHT);
    let (x, y) = cells.anchor;
    let pixel = FOLK_SCALE / pixfolk::DENSITY;
    let top = at + (Vec3::Z * y as f32 - right * x as f32) * pixel;
    let across = right * (w as f32 * pixel);
    let down = -Vec3::Z * (h as f32 * pixel);
    let uv = vec2(w as f32 / tex.width(), h as f32 / tex.height());
    let gl = unsafe { get_internal_gl() }.quad_gl;
    gl.texture(Some(tex));
    gl.draw_mode(DrawMode::Triangles);
    for (row, tint) in [(cells.body, WHITE), (cells.shirt, crate::shirt_tint(shirt))] {
        let origin = vec2(cells.left as f32 / tex.width(), row as f32 * uv.y);
        let corner =
            |u, v| Vertex::new2(top + down * v + across * u, origin + uv * vec2(u, v), tint);
        let vertices = [
            corner(0., 0.),
            corner(0., 1.),
            corner(1., 1.),
            corner(1., 0.),
        ];
        gl.geometry(&vertices, &[0, 1, 2, 0, 2, 3]);
    }
}

fn grounded(map: &Map, p: Vec2, lift: f32) -> Vec3 {
    p.extend(surface(map, p).map_or(0., |(_, z)| z) + lift)
}

fn face(points: [Vec3; 4], color: Color) {
    quad(points.map(|p| {
        let mut v = Vertex::new2(p, Vec2::ZERO, color);
        v.normal.w = -1.;
        v
    }));
}

/// A box lit by the sun on each face (`draw_cube` gives its faces no normals, so they would
/// all be one flat colour).
fn solid(center: Vec3, size: Vec3, color: Color) {
    let h = size * 0.5;
    for (n, u, v) in [
        (Vec3::X, Vec3::Y, Vec3::Z),
        (Vec3::Y, Vec3::Z, Vec3::X),
        (Vec3::Z, Vec3::X, Vec3::Y),
    ] {
        for n in [n, -n] {
            let (u, v) = if n.max_element() > 0. { (u, v) } else { (v, u) };
            let c = center + n * h;
            let corners = [
                c - u * h - v * h,
                c + u * h - v * h,
                c + u * h + v * h,
                c - u * h + v * h,
            ];
            quad(corners.map(|p| {
                let mut vertex = Vertex::new2(p, Vec2::ZERO, color);
                vertex.normal = n.extend(0.);
                vertex
            }));
        }
    }
}

fn quad(v: [Vertex; 4]) {
    unsafe {
        let gl = get_internal_gl().quad_gl;
        gl.texture(None);
        gl.draw_mode(DrawMode::Triangles);
        gl.geometry(&v, &[0, 1, 2, 0, 2, 3]);
    }
}

fn strip(map: &Map, a: NodeId, b: NodeId, width: f32, lift: f32, color: Color) {
    let a = point(map, a).truncate();
    let b = point(map, b).truncate();
    let side = (b - a).normalize_or_zero().perp() * width;
    for i in 0..4 {
        let x = a.lerp(b, i as f32 / 4.);
        let y = a.lerp(b, (i + 1) as f32 / 4.);
        let edges = |p: Vec2| {
            let wear = (p.x * 0.57 + p.y * 0.84).sin() * 0.045 + (p.y * 1.74).cos() * 0.04;
            [p - side * (1. + wear), p + side * (1. - wear)]
        };
        let [xl, xr] = edges(x);
        let [yl, yr] = edges(y);
        face([xl, xr, yr, yl].map(|p| grounded(map, p, lift)), color);
    }
}

/// A single strip across the shrine approach. Grade the worn middle into
/// the grassy shoulders on the same mesh so the layers never cross on slopes.
fn worn_track(map: &Map, points: &[(Vec2, f32)]) {
    let row = |i: usize| {
        let (p, half) = points[i];
        let (a, b) = (
            points[i.saturating_sub(1)].0,
            points[(i + 1).min(points.len() - 1)].0,
        );
        let side = (b - a).normalize_or_zero().perp();
        let wear = 0.12 * (p.x * 0.57 + p.y * 0.84).sin() + 0.1 * (p.y * 1.74 - p.x * 0.6).cos();
        let tread = (0.68 + 0.32 * (i as f32 * 1.58 + wear).sin()) * (i as f32 / 7.0).min(1.0);
        [-1.25_f32, -0.55, 0.0, 0.55, 1.25].map(|x| {
            let at = p + side * half * (x - wear);
            let dirt = tread * (1.0 - x.abs()).max(0.0);
            let c = vec3(129., 146., 76.).lerp(vec3(182., 139., 92.), dirt);
            let mut v = Vertex::new2(
                grounded(map, at, 0.09),
                Vec2::ZERO,
                Color::new(c.x / 255., c.y / 255., c.z / 255., 1.0),
            );
            v.normal.w = -1.;
            v
        })
    };
    let mut prev = row(0);
    for i in 1..points.len() {
        let next = row(i);
        for j in 0..prev.len() - 1 {
            quad([prev[j], prev[j + 1], next[j + 1], next[j]]);
        }
        prev = next;
    }
}

/// A ground vertex at `p` raised `lift`: in `color` unlit (no normal) for `fade` 0, in the
/// ground's own colour and light for `fade` 1, so a road or yard can fade into the grass with no
/// seam at its outer edge.
fn ground_vertex(map: &Map, looks: &[Look], p: Vec2, lift: f32, color: Vec3, fade: f32) -> Vertex {
    let (grass, normal) = super::ground::color_at(map, looks, p).unwrap_or((color, Vec3::ZERO));
    let c = color.lerp(grass, fade);
    let mut v = Vertex::new2(
        grounded(map, p, lift),
        Vec2::ZERO,
        Color::new(c.x, c.y, c.z, 1.),
    );
    v.normal = (normal * fade).extend(-1.);
    v
}

/// A road's grassy shoulders from `a` to `b`: from its edge (`reach.0` out, in `edge`) to
/// `reach.1` out, fading into the grass, so the road has no hard edge.
fn shoulder(map: &Map, looks: &[Look], a: NodeId, b: NodeId, reach: (f32, f32), edge: Color) {
    let (a, b) = (point(map, a).truncate(), point(map, b).truncate());
    let side = (b - a).normalize_or_zero().perp();
    let edge = vec3(edge.r, edge.g, edge.b);
    let n = ((b - a).length() / 1.5).ceil().max(1.) as usize;
    for i in 0..n {
        let (x, y) = (
            a.lerp(b, i as f32 / n as f32),
            a.lerp(b, (i + 1) as f32 / n as f32),
        );
        for s in [-1f32, 1.] {
            // The edge frays: wider here, narrower there.
            let out = |p: Vec2| {
                reach.1
                    + 0.45
                        * ((p.x * 0.43 + p.y * 0.71).sin() + 0.6 * (p.y * 1.37 - p.x * 0.29).cos())
            };
            let v = |p: Vec2, r: f32, fade: f32| {
                ground_vertex(map, looks, p + side * s * r, 0.07, edge, fade)
            };
            quad([
                v(x, reach.0, 0.),
                v(y, reach.0, 0.),
                v(y, out(y), 1.),
                v(x, out(x), 1.),
            ]);
        }
    }
}

/// [`shoulder`] round a road's node, so its bends fade as its sides do.
fn ring_shoulder(map: &Map, looks: &[Look], p: Vec2, reach: (f32, f32), edge: Color) {
    let edge = vec3(edge.r, edge.g, edge.b);
    let d = |j: usize| Vec2::from_angle(j as f32 * std::f32::consts::TAU / 12.);
    for i in 0..12 {
        let v =
            |j: usize, r: f32, fade: f32| ground_vertex(map, looks, p + d(j) * r, 0.07, edge, fade);
        quad([
            v(i, reach.0, 0.),
            v(i + 1, reach.0, 0.),
            v(i + 1, reach.1, 1.),
            v(i, reach.1, 1.),
        ]);
    }
}

/// The trodden ground round a building `half` out from `centre` (a square turned as the models
/// are, its corners rounded): worn to `wear` of the way to bare earth under and close round it,
/// thinning out over half a footprint into the grass, its edge ragged (from `seed`).
fn apron(map: &Map, looks: &[Look], centre: Vec2, half: f32, wear: f32, seed: u32) {
    const EARTH: Vec3 = vec3(158. / 255., 138. / 255., 96. / 255.);
    const SEGMENTS: usize = 40;
    let turn = Vec2::from_angle(MODEL_YAW);
    // A rounded square: the distance to its edge along `a`.
    let reach = |a: f32| {
        let (c, s) = (a.cos().abs(), a.sin().abs());
        half / (c.powi(4) + s.powi(4)).powf(0.25)
    };
    let rag = |a: f32| {
        1. + 0.09 * (a * 5. + seed as f32 * 1.7).sin() + 0.06 * (a * 11. + seed as f32 * 0.6).cos()
    };
    // Rings out from the middle: how far (of the edge's reach) and how worn.
    let rings = [
        (0.0, 1.0),
        (0.85, 1.0),
        (1.08, 0.7),
        (1.28, 0.35),
        (1.5, 0.0),
    ];
    let at = |j: usize, f: f32| {
        let a = j as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        centre + turn.rotate(Vec2::from_angle(a) * reach(a) * f * if f > 1. { rag(a) } else { 1. })
    };
    let v = |j: usize, (f, w): (f32, f32)| {
        let p = at(j, f);
        let mut v = ground_vertex(map, looks, p, 0.05, EARTH, 1.);
        // Worn towards bare earth, a little unevenly.
        let k = w
            * wear
            * (0.85
                + 0.3
                    * hash01(
                        seed.wrapping_mul(97)
                            .wrapping_add(j as u32 * 7 + (f * 10.) as u32),
                    ));
        let c = vec3(v.color[0] as f32, v.color[1] as f32, v.color[2] as f32) / 255.;
        let c = c.lerp(EARTH, k.min(1.));
        v.color = [
            (c.x * 255.) as u8,
            (c.y * 255.) as u8,
            (c.z * 255.) as u8,
            255,
        ];
        v
    };
    for r in 0..rings.len() - 1 {
        for j in 0..SEGMENTS {
            quad([
                v(j, rings[r]),
                v(j + 1, rings[r]),
                v(j + 1, rings[r + 1]),
                v(j, rings[r + 1]),
            ]);
        }
    }
}

fn patch(map: &Map, p: Vec2, r: f32, lift: f32, color: Color) {
    for i in 0..8 {
        let rim = |j| p + Vec2::from_angle(j as f32 * std::f32::consts::TAU / 8.) * r;
        face(
            [p, rim(i), rim(i + 1), p].map(|q| grounded(map, q, lift)),
            color,
        );
    }
}

fn outline(map: &Map, n: NodeId, color: Color) {
    let p = point(map, n).truncate();
    for i in 0..6 {
        let d = |j| Vec2::from_angle((j as f32 + 0.5) * std::f32::consts::TAU / 6.);
        face(
            [
                p + d(i) * 5.6,
                p + d(i + 1) * 5.6,
                p + d(i + 1) * 5.2,
                p + d(i) * 5.2,
            ]
            .map(|q| grounded(map, q, 0.24)),
            color,
        );
    }
}

/// A portal's mesh on its terrain, turned by `yaw` into the house frame (`MODEL_YAW`) when it
/// stands on a map. Without a map it stands on flat ground and turns by `yaw` alone, as in
/// `portal_portrait`.
fn portal_geometry(kind: PortalArt, at: Vec3, yaw: f32, map: Option<&Map>) -> live3d::Geo {
    let frame = if map.is_some() { MODEL_YAW } else { 0. };
    let mut geo = kind.geometry(|p| {
        let world = at.truncate() + Vec2::from_angle(yaw).rotate(p);
        map.and_then(|map| surface(map, world))
            .map_or(0., |(_, z)| z - at.z)
    });
    let turn = Quat::from_rotation_z(yaw - frame);
    for v in &mut geo.vertices {
        v.position = turn * v.position;
        v.normal = (turn * v.normal.truncate()).extend(v.normal.w);
    }
    geo
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #108: a save may hold cliffs up to `MAX_HEIGHT` beside an arch. Every portal must keep its
    /// shadow near its own footprint, or `nearby_faces` hands every triangle on the map to it.
    #[test]
    fn cliffs_keep_portal_shadows_local() {
        use sim::save::MAX_HEIGHT;
        let cliffs: [fn(u32, u32) -> bool; 2] = [|_, y| y % 2 == 0, |x, y| (x + y) % 2 == 0];
        for high in cliffs {
            let mut world = sim::World::new(7);
            let w = world.map.w;
            for (i, h) in world.map.height.iter_mut().enumerate() {
                let (x, y) = (i as u32 % w, i as u32 / w);
                *h = if high(x, y) { MAX_HEIGHT } else { -MAX_HEIGHT };
            }
            let gates: Vec<_> = super::super::portals::markers(&world).collect();
            assert!(gates.len() > 1, "the headquarters and at least one ruin");
            for (g, _) in gates {
                let yaw = g.facing(&world.map).to_angle() - std::f32::consts::FRAC_PI_2;
                for kind in [PortalArt::Arch, PortalArt::Oval, PortalArt::Dormant] {
                    let geo = portal_geometry(kind, g.at, yaw, Some(&world.map));
                    let half = ShadeBake::new(&geo).half();
                    // About five 18-unit steps: the footprint plus its low-sun projection.
                    assert!(
                        half < 90.,
                        "{kind:?} at {}: shadow half-width {half}",
                        g.arch
                    );
                }
            }
        }
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn turntable_parts_keep_their_colour_across_poses() {
        let mut model = BuildingMesh::model(BuildingKind::Well, sim::Size::Castle);
        assert!(!model.poses.is_empty());
        Portrait::colour_parts(&mut model);
        let mut by_part = HashMap::new();
        for geo in std::iter::once(&model.geo).chain(&model.poses) {
            for v in &geo.vertices {
                let [r, g, b, part] = v.color;
                let colour = by_part.entry(part).or_insert([r, g, b]);
                assert_eq!(*colour, [r, g, b]);
                assert_eq!(v.normal.w, 0.);
            }
        }
        let first = by_part.values().next().unwrap();
        assert!(by_part.values().any(|c| c != first));
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn turntable_keeps_the_building_in_frame_through_a_full_turn() {
        // A maximum-height test alone misses the feet of pens and the near
        // corners of houses, which are well in front of the camera's target.
        for kind in BuildingKind::ALL {
            let model = BuildingMesh::model(kind, sim::Size::Castle);
            let mut vertices: Vec<_> = model.geo.vertices.iter().map(|v| v.position).collect();
            if kind == BuildingKind::Mill {
                let transform = live3d::mill::rotor_transform(0.4);
                vertices.extend(
                    live3d::mill::rotor()
                        .vertices
                        .iter()
                        .map(|v| transform.transform_point3(v.position)),
                );
            }
            for width in [360, 600] {
                let mut extent = Vec2::ZERO;
                for step in 0..16 {
                    let yaw = std::f32::consts::TAU * step as f32 / 16.;
                    let cam = Portrait::Turntable.camera(kind, 0., yaw, (0, 0, width, 600));
                    let vp = Mat4::perspective_rh_gl(
                        cam.fovy,
                        cam.aspect.unwrap(),
                        cam.z_near,
                        cam.z_far,
                    ) * Mat4::look_at_rh(cam.position, cam.target, cam.up);
                    for &v in &vertices {
                        extent = extent.max(vp.project_point3(v).truncate().abs());
                    }
                }
                assert!(
                    extent.max_element() < 0.96,
                    "{kind:?} at width {width}: {extent:?}"
                );
            }
        }
    }

    #[test]
    fn walk_lighting_yields_and_finishes_every_pose() {
        let mut bake =
            BuildingBake::new(live3d::model(BuildingKind::Well, sim::Size::Castle).unwrap());
        assert!(!bake.trace_step());
        assert_eq!(bake.pose, 0);
        let mut steps = 1;
        while !bake.trace_step() {
            steps += 1;
        }
        assert_eq!(bake.pose, bake.model.poses.len());
        assert!(steps > bake.pose);
        for pose in &bake.model.poses {
            assert!(pose.vertices.iter().all(|v| v.color[3] >= 100));
            assert!(pose.vertices.iter().any(|v| v.normal.w >= 32.));
        }
    }

    /// The walk's light is the bake's sun turned with the models, so a model's faces are lit
    /// in first person as on its sprite.
    #[test]
    fn the_sun_turns_with_the_models() {
        let turned = Vec2::from_angle(MODEL_YAW)
            .rotate(live3d::SUN.truncate())
            .extend(live3d::SUN.z);
        assert!(turned.distance(SUN) < 1e-4, "{turned} != {SUN}");
    }

    /// The model's +x front points southwest and +y southeast, so its fronts face south (towards
    /// a viewer looking north, as the map does) and the flag lies off the +y front.
    #[test]
    fn models_face_the_way_they_do_on_the_map() {
        let turn = Vec2::from_angle(MODEL_YAW);
        let (x, y) = (turn.rotate(Vec2::X), turn.rotate(Vec2::Y));
        assert!(x.x < 0. && x.y < 0., "+x is not southwest: {x}");
        assert!(y.x > 0. && y.y < 0., "+y is not southeast: {y}");
        let flag = Vec2::from_angle(-std::f32::consts::FRAC_PI_3);
        assert!(flag.dot(y) > flag.dot(x), "the flag is off the wrong front");
    }
}
