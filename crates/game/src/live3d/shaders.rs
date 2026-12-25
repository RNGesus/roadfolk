//! The one light model every live building is baked with.

/// Value noise for the model-space material grain.
macro_rules! paint_noise {
    () => {
        r#"
float hash(vec3 p) {
    p = fract(p * 0.3183099 + 0.1);
    p *= 17.0;
    return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}
float noise(vec3 x) {
    vec3 i = floor(x);
    vec3 f = fract(x);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(mix(hash(i), hash(i + vec3(1,0,0)), f.x), mix(hash(i + vec3(0,1,0)), hash(i + vec3(1,1,0)), f.x), f.y),
               mix(mix(hash(i + vec3(0,0,1)), hash(i + vec3(1,0,1)), f.x), mix(hash(i + vec3(0,1,1)), hash(i + vec3(1,1,1)), f.x), f.y), f.z);
}
"#
    };
}
pub(crate) use paint_noise;

/// Weathered roof tiles and limewash. Use the same model-space stains in both
/// cameras, so a change of viewpoint never slides the grain over the surface.
macro_rules! finish {
    () => {
        r#"
float finish(int kind, vec3 p) {
    float wash = noise(p * 0.76);
    if (kind == 3) {
        float grit = smoothstep(0.62, 0.9, noise(p * 16.0));
        return 0.85 + 0.19 * wash + 0.095 * noise(p * 4.0) - 0.08 * grit;
    }
    float stain = (1.0 - smoothstep(1.0, 3.8, p.z)) * (1.0 - wash);
    return 0.90 + 0.14 * wash + 0.069 * noise(p * 4.0) - 0.21 * stain;
}
// Dug earth: low terraces the spade left, running across the site, each pale and dry at its lip
// and dark under it, fading out here and there; grit all over.
float loam(vec3 p) {
    vec2 q = vec2(p.y - p.x, p.x + p.y) * 0.7071;
    float wander = 2.1 * noise(vec3(q * vec2(0.42, 0.5), 1.5)) + 0.5 * noise(vec3(q * 1.5, 5.5)) + 0.12 * noise(vec3(q * 5.0, 7.5));
    float f = fract(q.y * 0.6 + wander);
    float lip = smoothstep(0.45, 0.93, f) * (1.0 - smoothstep(0.95, 1.0, f));
    float under = 1.0 - smoothstep(0.0, 0.26, f);
    float strong = 0.3 + 0.7 * smoothstep(0.35, 0.62, noise(vec3(q * vec2(0.55, 0.8), 9.5)));
    // Only on the ground itself, not down the broken edge round it.
    strong *= smoothstep(0.74, 0.86, p.z);
    // Crumbs, each with its shadow on the side away from the sun.
    vec3 c = p * 4.6;
    float crumb = smoothstep(0.60, 0.70, noise(c));
    float dim = smoothstep(0.58, 0.70, noise(c - vec3(0.42, -0.20, -0.30))) * (1.0 - crumb);
    float grit = 0.12 * (noise(p * 2.6) - 0.5) + 0.12 * (noise(p * 12.0) - 0.5);
    return 0.98 + strong * (0.19 * lip - 0.32 * under) + 0.09 * crumb - 0.12 * dim + grit;
}
// Damp and splashed earth at the foot of stone and timber, as plaster has its stain: darkest at
// the ground, gone by a little over a course up, its top edge ragged.
float grime(vec3 p) {
    float rag = noise(p * vec3(0.9, 0.9, 0.35));
    return 1.0 - 0.16 * (1.0 - smoothstep(0.15, 1.6 + 1.1 * rag, p.z)) * (0.55 + 0.45 * noise(p * 2.6));
}
"#
    };
}
pub(crate) use finish;

/// The painted leaf cubes' light (oak.png, pine.png), shared by the bake and the walk, so a tree
/// looks the same on the map and from the eye. Unlike walls and roofs, whose light is mostly sky,
/// the painted cubes are lit warm from the sun and filled green: tops a warm yellow, the faces
/// turned from the sun a fresh green, crevices sinking into dark green, never grey or brown.
/// Each cube's edges are rounded (the normal leans out over them) and catch a soft warm rim
/// where they turn to the sun; its side faces are lighter towards the top; its faces are
/// mottled. No ink: the cubes part by their light and shade. `f` runs 0..1 across the face
/// along `tu` and `tv` (the face's axes), `shadow` is 1 in the sun, `ao` how much sky the point
/// sees, `p` the model position (for the mottle), `near` fades the small detail out with
/// distance.
macro_rules! leaf_light {
    () => {
        r#"
vec3 leaf_light(vec3 albedo, vec3 n, vec2 f, vec3 tu, vec3 tv, vec3 sun, float shadow, float ao, vec3 p, float near) {
    vec2 e2 = min(f, 1.0 - f);
    float edge = min(e2.x, e2.y);
    vec2 lean = (1.0 - smoothstep(0.0, 0.16, f)) - (1.0 - smoothstep(0.0, 0.16, 1.0 - f));
    vec3 m = normalize(n - (tu * lean.x + tv * lean.y) * 0.9 * near);
    float key = max(dot(m, sun), 0.0) * shadow;
    float up = 0.5 + 0.5 * m.z;
    // Sky from above, the sunlit grass's green bounce from below (which only the walk sees).
    vec3 fill = (vec3(0.60, 0.76, 0.50) * (0.75 + 0.25 * up) + vec3(0.22, 0.26, 0.08) * max(-m.z, 0.0)) * mix(0.6, 1.0, ao);
    vec3 light = fill + vec3(0.78, 0.56, 0.28) * key * mix(0.6, 1.0, ao);
    float rise = clamp(tu.z * f.x + tv.z * f.y, 0.0, 1.0);
    float side = step(abs(n.z), 0.5);
    float grad = mix(1.0, mix(0.62, 1.1, rise * rise), side * near);
    float mottle = mix(1.0, 0.96 + 0.07 * noise(p * 2.3) - 0.08 * smoothstep(0.6, 0.85, noise(p * 4.7 + 3.0)), near);
    vec3 c = albedo * light * grad * mottle;
    // A soft warm highlight along every edge the sun finds, as the painted cubes' rounded rims.
    float rim = 1.0 - smoothstep(0.0, 0.15, edge);
    return c + vec3(1.0, 0.9, 0.5) * albedo * rim * key * 0.35 * near;
}
"#
    };
}
pub(crate) use leaf_light;

/// Weathered stone on the tower. Broad patches of iron stain lie under the fine grain.
/// Sky reflected off the neighbouring rock still reaches the walls in the foot's hollows.
macro_rules! highland_light {
    () => {
        r#"
vec3 highland_light(vec3 stone, vec3 p, int kind, float edge, vec3 n, vec3 sun, float shadow, float sky) {
    float key = max(dot(n, sun), 0.0) * mix(0.15, 1.0, shadow);
    vec3 fill = vec3(0.63, 0.63, 0.66) * (0.94 + 0.08 * n.z) * mix(0.54, 1.0, sqrt(sky));
    vec3 light = fill + vec3(0.86, 0.73, 0.60) * key;
    if (kind == 17) return stone * (vec3(0.68, 0.75, 0.59) + vec3(0.51, 0.45, 0.32) * key) * mix(0.64, 1.0, sqrt(sky));
    if (kind == 15) return stone * (0.91 + 0.13 * noise(p * 1.7) + 0.06 * noise(p * 5.2)) * light;
    // Flakes split across the grain. Most have weathered flush with the surrounding
    // stone. A few edges still carry a hairline crack or a pale fresh chip.
    vec2 st = vec2(0.69 * p.x - 0.78 * p.y + 0.26 * p.z, 0.42 * p.x + 0.35 * p.y + 0.94 * p.z) * 0.74;
    bool hewn = kind == 21 || kind == 22 || kind == 16;
    if (hewn) st *= 0.55;
    float fold = noise(p * 0.70);
    st += vec2(fold - 0.5, noise(p * 0.53 + 7.0) - 0.5) * (hewn ? 0.15 : 0.41);
    vec2 cell = floor(st), f = fract(st);
    float nearest = 8.0, next = 9.0, grain = 0.5;
    for (int j = -1; j <= 1; ++j) {
        for (int i = -1; i <= 1; ++i) {
            vec2 tile = vec2(float(i), float(j));
            float seed = hash(vec3(cell + tile, 3.7));
            vec2 delta = tile + 0.16 + 0.68 * vec2(seed, hash(vec3(cell + tile, 8.3))) - f;
            float d = dot(delta, delta);
            if (d < nearest) { next = nearest; nearest = d; grain = seed; }
            else { next = min(next, d); }
        }
    }
    // A flake has a scuffed interior and uneven colour all the way to its broken edge.
    vec3 cleft = vec3(p.x + 0.41 * p.z, p.y - 0.31 * p.z, p.z * 0.78);
    float scuff = noise(cleft * 1.55 + vec3(fold, grain * 0.25, 0.0));
    float grit = noise(cleft * 4.6);
    float joint = next - nearest;
    float weather = smoothstep(0.40, 0.78, 0.7 * fold + 0.3 * scuff + 0.26 * (grain - 0.5));
    if (hewn) {
        // Scuffs pick out one bank of a split for a short distance. Across the
        // broad face, fine grains of pale stone show through the iron staining.
        float cut = smoothstep(0.49, 0.72, 0.39 * scuff + 0.29 * fold + 0.32 * grain);
        float fissure = (1.0 - smoothstep(0.008, 0.060, joint)) * cut;
        float lip = (1.0 - smoothstep(0.03, 0.17, joint)) * weather * smoothstep(0.58, 0.86, grain);
        float gritLight = smoothstep(0.36, 0.74, grit);
        float skin = 0.87 + 0.112 * grain + 0.069 * fold + 0.11 * scuff + 0.045 * gritLight;
        float rim = kind == 22 ? 1.0 - smoothstep(0.03, 0.14 + 0.22 * fold, edge) : 0.0;
        return stone * (skin - 0.205 * fissure - 0.040 * min(nearest, 0.70)) * light
            + stone * vec3(0.34, 0.27, 0.20) * (0.50 * lip + rim * (0.38 + 0.58 * gritLight)) * (0.28 + key * 0.72);
    }
    // The shrine's brownstone (13/14). Pale mineral deposits pick out
    // slanting beds across adjacent facets, as on the meadow stones.
    float beds = noise(cleft * vec3(0.21, 0.22, 0.62) + fold * 0.23);
    float crust = smoothstep(0.50, 0.65, beds * 0.50 + scuff * 0.30 + grit * 0.20);
    stone *= mix(vec3(0.97, 0.94, 0.93), vec3(1.11, 1.10, 1.10), crust);
    // Brownstone flakes along the bedding. Pale grains catch on one
    // side of the break, with small pits in the softer beds below.
    float split = smoothstep(0.47, 0.69, scuff * 0.36 + beds * 0.40 + grain * 0.24);
    float crack = (1.0 - smoothstep(0.0, 0.064, joint)) * split;
    float chip = (1.0 - smoothstep(0.0, 0.16, joint)) * smoothstep(0.58, 0.91, grain) * weather;
    float pits = smoothstep(0.67, 0.81, grit) * (1.0 - crust);
    float wear = 0.87 + 0.060 * grain + 0.072 * fold + 0.11 * scuff + 0.092 * grit;
    vec3 face = stone * (wear - 0.23 * crack - 0.16 * pits - 0.08 * min(nearest, 0.65));
    face += stone * vec3(0.24, 0.19, 0.13) * chip;
    float rim = kind == 14 ? 1.0 - smoothstep(0.03, 0.14 + 0.26 * fold, edge) : 0.0;
    return face * light + stone * vec3(0.28, 0.22, 0.17) * rim * (0.30 + key * 0.70) * (0.54 + 0.46 * grain);
}
"#
    };
}
pub(crate) use highland_light;

/// Sandy bedding shows through the weathered faces. Light from the open meadow
/// reaches the backs of the stones even when the sun is on the other side.
macro_rules! ring_light {
    () => {
        r#"
vec3 ring_light(vec3 stone, vec3 p, vec3 n, vec3 sun, float shadow, float sky, vec2 moss) {
    float wash = noise(p * 0.39);
    vec3 bed = vec3(p.x * 0.66, p.y * 0.72, p.z * 1.55 + p.x * 0.32 - p.y * 0.18);
    float grain = noise(bed * 1.32 + wash);
    float fleck = noise(bed * 4.3);
    if (moss.y >= 0.0 && n.z > 0.42) {
        float tufts = noise(vec3(p.xy * vec2(0.26, 0.42), 4.0));
        float bank = abs(moss.x + (tufts - 0.5) * 0.34) + 0.50 * abs(moss.y - 0.52);
        float patch = (1.0 - smoothstep(0.43, 0.58, bank + (grain - 0.5) * 0.2)) * smoothstep(0.42, 0.72, n.z);
        vec3 turf = mix(vec3(0.44, 0.48, 0.23), vec3(0.67, 0.66, 0.33), smoothstep(0.23, 0.81, grain));
        stone = mix(stone, turf, patch * (0.86 + 0.12 * fleck));
    }
    float beds = noise(bed * 0.22 + vec3(0.0, 1.2, 0.3));
    float flakes = smoothstep(0.55, 0.61, beds * 0.73 + wash * 0.27);
    // Broken patches of mineral crust follow the bedding. Pale grains
    // catch on their edges, while the exposed stone has a warmer cast.
    float crust = smoothstep(0.42, 0.68, wash * 0.44 + grain * 0.39 + fleck * 0.17);
    float skin = 0.83 + 0.105 * wash + 0.106 * grain + 0.065 * fleck + 0.066 * flakes;
    stone = mix(stone, stone * vec3(1.055, 1.08, 1.10), crust);
    // Weathering blotched at the scale of the larger facets, and within a broad face a gentle
    // drift between warmer and cooler stone.
    skin *= 0.92 + 0.16 * noise(p * 0.085 + vec3(3.1, 0.0, 1.7));
    stone *= mix(vec3(1.035, 1.0, 0.95), vec3(0.965, 0.98, 1.02), noise(p * 0.16 + vec3(7.3, 2.1, 0.0)));
    vec3 sunward = normalize(sun * vec3(1.70, 0.70, 0.86));
    float key = max(dot(n, sunward), 0.0) * mix(0.20, 1.0, shadow);
    // Breaks that look up catch a warmer light.
    float upward = smoothstep(0.35, 0.85, n.z);
    // Sand keeps its honey colour in the sun. On the far side the open
    // sky picks up the paler grains, still sandy tan in the deepest cuts.
    float luma = dot(stone, vec3(0.30, 0.58, 0.12));
    // Planes turning away from both sun and sky go a deeper, cooler grey-brown.
    float open = 0.93 + 0.30 * dot(n, vec3(-0.60, 0.28, 0.75));
    vec3 shaded = mix(stone, luma * vec3(0.96, 0.94, 0.94), (0.48 + 0.18 * (1.0 - clamp(open, 0.0, 1.0))) * (1.0 - key));
    vec3 fill = shaded * vec3(0.67, 0.65, 0.64) * open * mix(0.70, 1.0, sqrt(sky));
    vec3 lit = skin * (fill + stone * mix(vec3(0.64, 0.53, 0.46), vec3(0.79, 0.68, 0.54), upward) * key);
    float peak = max(lit.r, max(lit.g, lit.b));
    return lit * (1.0 - 0.44 * max(peak - 0.72, 0.0) / max(peak, 0.72));
}
// Short turf, bare in the middle of the trodden path. The path's ragged edges
// come from the same soil and grass colours as the tracks through it.
vec3 ring_meadow(vec3 turf, vec2 p, float shadow, float sky) {
    vec2 lane = vec2(p.x + p.y, p.y - p.x) * 0.707107;
    float beds = noise(vec3(p * vec2(0.19, 0.28), 8.0));
    float clods = noise(vec3(p * 0.87, 2.0));
    float seed = noise(vec3(p * vec2(4.2, 6.1), 5.0));
    float grass = smoothstep(0.30, 0.69, beds * 0.74 + clods * 0.26);
    vec3 sod = mix(turf * vec3(0.86, 0.93, 0.79), turf * vec3(1.13, 1.085, 0.98), grass);
    // The grass lies in patches across the path. On each bank the tips
    // fan out in slightly different directions.
    vec2 blades = vec2(lane.y * 2.4 + 2.3 * beds + 0.6 * lane.x, lane.x * 1.05 + 1.3 * clods);
    float tips = noise(vec3(blades, 11.0));
    float straw = smoothstep(0.44, 0.76, tips * 0.51 + beds * 0.31 + clods * 0.18);
    sod += vec3(0.112, 0.098, 0.047) * straw;
    float bend = 0.2 + 1.55 * sin(lane.x * 0.14 - 1.2) + 0.72 * sin(lane.x * 0.38 + 1.0);
    // Short tongues of grass grow back across the footpath between worn spots.
    float tread = sin(lane.x * 0.79 + 1.8 * beds);
    float width = 2.05 + 0.033 * max(lane.x, 0.0) + 1.2 * tread;
    float edge = width - abs(lane.y - bend) + (beds - 0.5) * 2.7 + (clods - 0.5) * 2.2;
    float path = smoothstep(-2.0, 2.7, edge) * smoothstep(-1.0, 5.0, lane.x);
    vec3 earth = mix(vec3(0.70, 0.58, 0.395), vec3(0.86, 0.74, 0.55), clods * 0.65 + seed * 0.35);
    vec3 ground = mix(sod, earth, path * (0.66 + 0.16 * seed + 0.15 * tread)) * (0.91 + 0.15 * seed);
    return ground * (0.55 + 0.22 * sky + 0.21 * shadow);
}
"#
    };
}
pub(crate) use ring_light;

/// Unpacks how much of the sun a building's vertex sees at `day` (0..16, the sun's place among
/// the 17 traced), as `walk::occlusion` packs it over the material in the normal's w: a bit for
/// each place. Fitted stone and plaster, marked by bit 22, have it in sevenths. Their two upper
/// bits are in the texture coordinates, which `open_sun` clears.
macro_rules! open_sun {
    () => {
        r#"
float open_sun(float code, float day, inout vec2 tex) {
    float place = exp2(floor(day));
    float pair = floor(floor(code / 32.0) / place);
    float low = mix(mod(pair, 2.0), mod(floor(pair * 0.5), 2.0), fract(day));
    if (code < 4194304.0) return low;
    vec2 pairs = floor(tex / place);
    vec2 high = mix(mod(pairs, 2.0), mod(floor(pairs * 0.5), 2.0), fract(day));
    tex = vec2(0.0);
    return (low + dot(high, vec2(2.0, 4.0))) / 7.0;
}
"#
    };
}
pub(crate) use open_sun;

/// A leaf face's frame from its normal `n` and its `uv`, as `nature::leaf_box` packs them: `f`
/// where on the face (0..1 each way), `tu` and `tv` the ways those run. The turn of `tu` round
/// `n` is the bucket in `uv.x` above 0..1.
macro_rules! leaf_frame {
    () => {
        r#"
void leaf_frame(vec3 n, vec2 t, out vec2 f, out vec3 tu, out vec3 tv) {
    float b = floor(t.x * 0.5);
    f = vec2(t.x - 2.0 * b, t.y);
    float a = b / 256.0 * 6.2831853;
    vec3 r1 = normalize(cross(abs(n.z) < 0.9 ? vec3(0.0, 0.0, 1.0) : vec3(1.0, 0.0, 0.0), n));
    vec3 r2 = cross(n, r1);
    tu = cos(a) * r1 + sin(a) * r2;
    tv = cross(n, tu);
}
"#
    };
}
pub(crate) use leaf_frame;

/// Depth from the sun, packed into red and green (16 bits) of a colour target.
pub const DEPTH_VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
uniform mat4 Model;
uniform mat4 Projection;
varying highp float depth;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    depth = gl_Position.z * 0.5 + 0.5;
}"#;

pub const DEPTH_FRAGMENT: &str = r#"#version 100
precision highp float;
varying highp float depth;
void main() {
    float hi = floor(depth * 255.0) / 255.0;
    float lo = (depth - hi) * 255.0;
    gl_FragColor = vec4(hi, lo, 0.0, 1.0);
}"#;

/// Which part a pixel shows (from the vertex alpha) and its depth, for the ink lines.
pub const PARTS_VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
uniform mat4 Model;
uniform mat4 Projection;
varying highp float depth;
varying highp float id;
varying highp float surfaceCode;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    depth = gl_Position.z * 0.5 + 0.5;
    id = color0.a / 255.0;
    // 200..249 are opaque to the ink pass. Save five face orientations
    // per material there for the map's relighting and patina layer.
    // Dug earth takes rain and light as stone does.
    float grain = normal.w == 24.0 ? 9.0 : normal.w == 25.0 ? 2.0 : clamp(normal.w, 0.0, 8.0);
    float side = clamp((normal.y - normal.x) * 2.0 + 2.0, 0.0, 4.0);
    surfaceCode = normal.w == 9.0 ? 128.0 : 200.0 + grain * 5.0 + side;
}"#;

pub const PARTS_FRAGMENT: &str = r#"#version 100
precision highp float;
varying highp float depth;
varying highp float id;
varying highp float surfaceCode;
void main() {
    float hi = floor(depth * 255.0) / 255.0;
    float lo = (depth - hi) * 255.0;
    // Leaf cubes are marked by a half alpha: no ink is drawn on them (see `live3d::ink`).
    gl_FragColor = vec4(id, hi, lo, floor(surfaceCode + 0.5) / 255.0);
}"#;

pub const LIT_VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
uniform mat4 Model;
uniform mat4 Projection;
varying highp vec3 pos;
varying highp vec2 uv;
varying lowp vec3 albedo;
varying highp vec4 nrm;
varying highp float part;
void main() {
    part = color0.a;
    pos = position;
    uv = texcoord;
    albedo = color0.rgb / 255.0;
    nrm = normal;
    gl_Position = Projection * Model * vec4(position, 1.0);
}"#;

/// Lambert sun with soft shadows, a warm sky over a cool bounce, a little contact darkening near
/// the ground, and painterly grain per material (wood streaks, stone speckle, tile mottling).
pub const LIT_FRAGMENT: &str = concat!(
    r#"#version 100
precision highp float;
varying highp vec3 pos;
varying highp vec2 uv;
varying lowp vec3 albedo;
varying highp vec4 nrm;
uniform vec3 Sun;
uniform mat4 SunMatrix;
uniform float ShadowTexel;
uniform sampler2D ShadowMap;
// Each sky view as four matrix columns (miniquad uploads only the first of a mat4 array on the web).
uniform vec4 AoColumns[96];
uniform vec3 AoDir[24];
uniform vec2 AoGrid;
uniform sampler2D AoMap;
// A warm lamp inside the building: position and strength (0: none).
uniform vec4 Lamp;
// Above zero: every part in its own flat colour, for hunting glitches.
uniform float DebugParts;
varying highp float part;

"#,
    paint_noise!(),
    r#"

float lit(vec3 n) {
    vec4 s = SunMatrix * vec4(pos + n * 0.08, 1.0);
    vec3 q = s.xyz / s.w * 0.5 + 0.5;
    float sum = 0.0;
    for (int dx = -1; dx <= 1; ++dx) {
        for (int dy = -1; dy <= 1; ++dy) {
            vec4 t = texture2D(ShadowMap, q.xy + vec2(float(dx), float(dy)) * ShadowTexel * 1.5);
            float d = t.r + t.g / 255.0;
            sum += step(q.z - 0.0025, d);
        }
    }
    return sum / 9.0;
}

// How much of the sky this point sees: the depth maps from the sky directions, each weighted by
// how squarely it faces the surface, each read with 2x2 taps.
float sky_seen(vec3 n) {
    vec2 texel = 1.0 / (AoGrid * 640.0);
    float sum = 0.0;
    float total = 0.0;
    for (int i = 0; i < 24; ++i) {
        float c = dot(n, AoDir[i]);
        if (c <= 0.0) continue;
        mat4 view = mat4(AoColumns[i * 4], AoColumns[i * 4 + 1], AoColumns[i * 4 + 2], AoColumns[i * 4 + 3]);
        vec4 s = view * vec4(pos + n * 0.12, 1.0);
        vec3 q = s.xyz / s.w * 0.5 + 0.5;
        float fi = float(i);
        vec2 cell = vec2(mod(fi, AoGrid.x), floor(fi / AoGrid.x));
        vec2 at = (cell + clamp(q.xy, 0.002, 0.998)) / AoGrid;
        float v = 0.0;
        for (int k = 0; k < 4; ++k) {
            vec2 o = vec2(float(k - (k / 2) * 2) - 0.5, float(k / 2) - 0.5) * texel * 1.5;
            vec4 t = texture2D(AoMap, at + o);
            v += step(q.z - 0.004, t.r + t.g / 255.0);
        }
        sum += c * v * 0.25;
        total += c;
    }
    float under = max(-n.z, 0.0);
    float bounce = 0.75 * under * under;
    return (total + bounce) > 0.0 ? (sum + bounce) / (total + bounce) : 1.0;
}
"#,
    finish!(),
    leaf_light!(),
    highland_light!(),
    ring_light!(),
    leaf_frame!(),
    r#"
void main() {
    vec3 n = normalize(nrm.xyz);
    int kind = int(nrm.w + 0.5);
    if ((kind == 9 || kind == 23) && DebugParts < 0.5) {
        // A leaf box (`nature::leaf_box`).
        vec2 f;
        vec3 tu;
        vec3 tv;
        leaf_frame(n, uv, f, tu, tv);
        gl_FragColor = vec4(clamp(leaf_light(albedo, n, f, tu, tv, Sun, lit(n), sky_seen(n), pos, kind == 23 ? 0.14 : 1.0), 0.0, 1.0), 1.0);
        return;
    }
    float g = 1.0;
    if (kind == 1) {
        // Wood: streaks along u, a few darker knots.
        g = (0.90 + 0.14 * noise(vec3(uv.x * 0.7, uv.y * 9.0, 0.0)) + 0.05 * noise(vec3(uv * 3.0, 4.0))) * grime(pos);
    } else if (kind == 2) {
        g = (0.92 + 0.10 * noise(pos * 2.2) + 0.05 * noise(pos * 7.0)) * grime(pos);
    } else if (kind == 3 || kind == 4) {
        g = finish(kind, pos);
    } else if (kind == 25) {
        g = loam(pos);
    } else if (kind == 5) {
        g = 0.94 + 0.08 * noise(pos * 1.6) + 0.04 * noise(vec3(uv * 14.0, 1.0));
    } else if (kind == 7) {
        // End grain: pale sawn wood round a dark pith, a few growth rings round it (centred on
        // the heart, gently wobbling), a few radial drying checks and a darker band of sapwood
        // under the bark. `uv` runs from the log's heart (0) to its rim (1).
        float d = length(uv);
        float a = atan(uv.y, uv.x);
        float rr = d * 4.5 + 0.12 * noise(vec3(uv * 2.5, 5.0));
        float ring = smoothstep(0.34, 0.47, abs(fract(rr) - 0.5)) * smoothstep(0.1, 0.2, d) * (1.0 - smoothstep(0.86, 0.94, d));
        float check = smoothstep(0.96, 0.995, cos(a * 5.0 + 1.6 * noise(vec3(uv * 1.5, 2.0))))
            * smoothstep(0.12, 0.22, d) * (1.0 - smoothstep(0.5, 0.72, d));
        g = 1.03 - 0.12 * smoothstep(0.72, 0.96, d) - 0.5 * (1.0 - smoothstep(0.07, 0.12, d)) - 0.16 * ring - 0.25 * check;
    }
    vec3 base = albedo * g;
    if (DebugParts > 0.5) {
        float h = fract(part * 0.6180339);
        vec3 hue = clamp(abs(mod(h * 6.0 + vec3(0.0, 4.0, 2.0), 6.0) - 3.0) - 1.0, 0.0, 1.0);
        gl_FragColor = vec4(mix(vec3(0.35), hue, 0.8) * (0.55 + 0.45 * max(dot(n, Sun), 0.0)), 1.0);
        return;
    }
    if (kind == 19) {
        gl_FragColor = vec4(ring_meadow(albedo, uv, lit(n), sky_seen(n)), 1.0);
        return;
    }
    if (kind == 18 || kind == 20) {
        gl_FragColor = vec4(ring_light(albedo, pos, n, Sun, lit(n), sky_seen(n), kind == 20 ? uv : vec2(0.0, -1.0)), 1.0);
        return;
    }
    if ((kind >= 13 && kind <= 17) || kind == 21 || kind == 22) {
        gl_FragColor = vec4(highland_light(albedo, pos, kind, uv.x, n, Sun, lit(n), sky_seen(n)), 1.0);
        return;
    }
    if (kind == 6) {
        gl_FragColor = vec4(base * (1.0 + 0.4 * noise(pos * 3.0)), 1.0);
        return;
    }
    if (kind == 12) {
        // A ruin's glowing seam or crystal: lit on its own, evenly, brighter than embers.
        gl_FragColor = vec4(clamp(base * (1.08 + 0.22 * noise(pos * 1.7)), 0.0, 1.0), 1.0);
        return;
    }
    float sun = max(dot(n, Sun), 0.0) * lit(n);
    float up = 0.5 + 0.5 * n.z;
    // Warm sun, a sky that is cooler overhead than the bounce from the ground: lit faces come
    // out warm, faces in the shade cool and a little violet, like the paintings.
    float ao = sky_seen(n);
    // Occluded corners go a warm dark brown, not grey: the painted shadows keep their colour.
    vec3 sky = mix(vec3(0.58, 0.50, 0.50), vec3(0.68, 0.68, 0.74), up) * mix(vec3(0.22, 0.17, 0.15), vec3(1.0), ao);
    vec3 light = min(sky + vec3(0.72, 0.64, 0.50) * sun * mix(0.55, 1.0, ao), vec3(1.15));
    if (Lamp.w > 0.0) {
        vec3 d = Lamp.xyz - pos;
        float dist = max(length(d), 0.001);
        light += vec3(1.0, 0.72, 0.40) * Lamp.w * max(dot(n, d / dist), 0.0) / (1.0 + 0.07 * dist * dist);
    }
    // Contact: surfaces darken toward the ground they stand on.
    float contact = mix(0.82, 1.0, smoothstep(0.0, 1.4, pos.z));
    vec3 c = base * light * contact;
    // Painted shading keeps its colour: push saturation back up where the light is low.
    float l = dot(c, vec3(0.299, 0.587, 0.114));
    c = mix(vec3(l), c, 1.12 + 0.25 * (1.0 - sun));
    if (kind == 8) {
        // Polished metal: a tight warm highlight where the sun glints towards the camera.
        vec3 h = normalize(Sun + vec3(0.6124, 0.6124, 0.5));
        c += albedo * vec3(0.9, 0.8, 0.6) * pow(max(dot(n, h), 0.0), 28.0) * sun;
    }
    gl_FragColor = vec4(clamp(c, 0.0, 1.0), 1.0);
}"#
);
