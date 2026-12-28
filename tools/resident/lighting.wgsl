// Direct WGSL counterpart of pkg/bake/shaders.blood (normal, non-debug bakes).
// Matrices are already column-major. Keep GL raw-read row order through lighting.
struct Params {
    size: vec4f, // final w, h, depth extent, fine
    sun: vec4f,  // xyz, needs surface
    lamp: vec4f,
    camera: mat4x4f,
    sunMatrix: mat4x4f,
    views: array<mat4x4f, 24>,
    dirs: array<vec4f, 24>,
}
@group(0) @binding(0) var<uniform> u: Params;
@group(0) @binding(1) var shadowMap: texture_2d<f32>;
@group(0) @binding(2) var aoMap: texture_2d<f32>;
@group(0) @binding(3) var point: sampler;
const AoGrid = vec2f(6, 4);

fn clip(p: vec4f) -> vec4f {
    return vec4f(p.x, -p.y, (p.z + p.w) * 0.5, p.w);
}
fn packDepth(depth: f32) -> vec2f {
    let hi = floor(depth * 255.0) / 255.0;
    return vec2f(hi, (depth - hi) * 255.0);
}

struct Depth {
    @builtin(position) position: vec4f,
    @location(0) depth: f32,
}
@vertex fn depthVertex(@location(0) pos: vec3f, @builtin(instance_index) i: u32) -> Depth {
    var m = u.sunMatrix;
    if i < 24u { m = u.views[i]; }
    let p = m * vec4f(pos, 1);
    return Depth(clip(p), p.z * 0.5 + 0.5);
}
@fragment fn depthColour(d: Depth) -> @location(0) vec4f {
    return vec4f(packDepth(d.depth), 0, 1);
}

// As in #127: one sample, no blending, no sRGB. Quantize after interpolation.
struct Part {
    @builtin(position) position: vec4f,
    @location(0) depth: f32,
    @location(1) id: f32,
    @location(2) code: f32,
}
@vertex fn parts(@location(0) pos: vec3f, @location(2) colour: vec4u,
                 @location(3) n: vec4f) -> Part {
    let p = u.camera * vec4f(pos, 1);
    var grain = clamp(n.w, 0.0, 8.0);
    if n.w == 24.0 { grain = 9.0; }
    if n.w == 25.0 { grain = 2.0; }
    let side = clamp((n.y - n.x) * 2.0 + 2.0, 0.0, 4.0);
    let code = select(200.0 + grain * 5.0 + side, 128.0, n.w == 9.0);
    return Part(clip(p), p.z * 0.5 + 0.5, f32(colour.a) / 255.0, code);
}
@fragment fn pack(p: Part) -> @location(0) vec4f {
    return vec4f(p.id, packDepth(p.depth), floor(p.code + 0.5) / 255.0);
}

struct Lit {
    @builtin(position) position: vec4f,
    @location(0) pos: vec3f,
    @location(1) uv: vec2f,
    @location(2) albedo: vec3f,
    @location(3) nrm: vec4f,
}
@vertex fn lighting(@location(0) pos: vec3f, @location(1) uv: vec2f,
                    @location(2) colour: vec4u, @location(3) n: vec4f) -> Lit {
    return Lit(clip(u.camera * vec4f(pos, 1)), pos, uv, vec3f(colour.rgb) / 255.0, n);
}

fn hash(input: vec3f) -> f32 {
    var p = fract(input * 0.3183099 + 0.1);
    p *= 17.0;
    return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}
fn noise(x: vec3f) -> f32 {
    let i = floor(x);
    var f = fract(x);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(mix(hash(i), hash(i + vec3f(1,0,0)), f.x), mix(hash(i + vec3f(0,1,0)), hash(i + vec3f(1,1,0)), f.x), f.y),
               mix(mix(hash(i + vec3f(0,0,1)), hash(i + vec3f(1,0,1)), f.x), mix(hash(i + vec3f(0,1,1)), hash(i + vec3f(1,1,1)), f.x), f.y), f.z);
}

fn finish(kind: i32, p: vec3f) -> f32 {
    let wash = noise(p * 0.76);
    if (kind == 3) {
        let grit = smoothstep(0.62, 0.9, noise(p * 16.0));
        return 0.85 + 0.19 * wash + 0.095 * noise(p * 4.0) - 0.08 * grit;
    }
    let stain = (1.0 - smoothstep(1.0, 3.8, p.z)) * (1.0 - wash);
    return 0.90 + 0.14 * wash + 0.069 * noise(p * 4.0) - 0.21 * stain;
}

// Dug earth: low terraces the spade left, running across the site, each pale and dry at its lip
// and dark under it, fading out here and there; grit all over.
fn loam(p: vec3f) -> f32 {
    let q = vec2f(p.y - p.x, p.x + p.y) * 0.7071;
    let wander = 2.1 * noise(vec3f(q * vec2f(0.42, 0.5), 1.5)) + 0.5 * noise(vec3f(q * 1.5, 5.5)) + 0.12 * noise(vec3f(q * 5.0, 7.5));
    let f = fract(q.y * 0.6 + wander);
    let lip = smoothstep(0.45, 0.93, f) * (1.0 - smoothstep(0.95, 1.0, f));
    let under = 1.0 - smoothstep(0.0, 0.26, f);
    var strong = 0.3 + 0.7 * smoothstep(0.35, 0.62, noise(vec3f(q * vec2f(0.55, 0.8), 9.5)));
    // Only on the ground itself, not down the broken edge round it.
    strong *= smoothstep(0.74, 0.86, p.z);
    // Crumbs, each with its shadow on the side away from the sun.
    let c = p * 4.6;
    let crumb = smoothstep(0.60, 0.70, noise(c));
    let dim = smoothstep(0.58, 0.70, noise(c - vec3f(0.42, -0.20, -0.30))) * (1.0 - crumb);
    let grit = 0.12 * (noise(p * 2.6) - 0.5) + 0.12 * (noise(p * 12.0) - 0.5);
    return 0.98 + strong * (0.19 * lip - 0.32 * under) + 0.09 * crumb - 0.12 * dim + grit;
}

// Damp and splashed earth at the foot of stone and timber, as plaster has its stain: darkest at
// the ground, gone by a little over a course up, its top edge ragged.
fn grime(p: vec3f) -> f32 {
    let rag = noise(p * vec3f(0.9, 0.9, 0.35));
    return 1.0 - 0.16 * (1.0 - smoothstep(0.15, 1.6 + 1.1 * rag, p.z)) * (0.55 + 0.45 * noise(p * 2.6));
}

fn leaf_light(albedo: vec3f, n: vec3f, f: vec2f, tu: vec3f, tv: vec3f, sun: vec3f, shadow: f32, ao: f32, p: vec3f, near: f32) -> vec3f {
    let e2 = min(f, 1.0 - f);
    let edge = min(e2.x, e2.y);
    let lean = (1.0 - smoothstep(vec2f(0), vec2f(0.16), f)) - (1.0 - smoothstep(vec2f(0), vec2f(0.16), 1.0 - f));
    let m = normalize(n - (tu * lean.x + tv * lean.y) * 0.9 * near);
    let key = max(dot(m, sun), 0.0) * shadow;
    let up = 0.5 + 0.5 * m.z;
    // Sky from above, the sunlit grass's green bounce from below (which only the walk sees).
    let fill = (vec3f(0.60, 0.76, 0.50) * (0.75 + 0.25 * up) + vec3f(0.22, 0.26, 0.08) * max(-m.z, 0.0)) * mix(0.6, 1.0, ao);
    let light = fill + vec3f(0.78, 0.56, 0.28) * key * mix(0.6, 1.0, ao);
    let rise = clamp(tu.z * f.x + tv.z * f.y, 0.0, 1.0);
    let side = step(abs(n.z), 0.5);
    let grad = mix(1.0, mix(0.62, 1.1, rise * rise), side * near);
    let mottle = mix(1.0, 0.96 + 0.07 * noise(p * 2.3) - 0.08 * smoothstep(0.6, 0.85, noise(p * 4.7 + 3.0)), near);
    let c = albedo * light * grad * mottle;
    // A soft warm highlight along every edge the sun finds, as the painted cubes' rounded rims.
    let rim = 1.0 - smoothstep(0.0, 0.15, edge);
    return c + vec3f(1.0, 0.9, 0.5) * albedo * rim * key * 0.35 * near;
}

fn highland_light(colour: vec3f, p: vec3f, kind: i32, edge: f32, n: vec3f, sun: vec3f, shadow: f32, sky: f32) -> vec3f {
    var stone = colour;
    let key = max(dot(n, sun), 0.0) * mix(0.15, 1.0, shadow);
    let fill = vec3f(0.63, 0.63, 0.66) * (0.94 + 0.08 * n.z) * mix(0.54, 1.0, sqrt(sky));
    let light = fill + vec3f(0.86, 0.73, 0.60) * key;
    if (kind == 17) { return stone * (vec3f(0.68, 0.75, 0.59) + vec3f(0.51, 0.45, 0.32) * key) * mix(0.64, 1.0, sqrt(sky)); }
    if (kind == 15) { return stone * (0.91 + 0.13 * noise(p * 1.7) + 0.06 * noise(p * 5.2)) * light; }
    // Flakes split across the grain. Most have weathered flush with the surrounding
    // stone. A few edges still carry a hairline crack or a pale fresh chip.
    var st = vec2f(0.69 * p.x - 0.78 * p.y + 0.26 * p.z, 0.42 * p.x + 0.35 * p.y + 0.94 * p.z) * 0.74;
    let hewn = kind == 21 || kind == 22 || kind == 16;
    if (hewn) { st *= 0.55; }
    let fold = noise(p * 0.70);
    st += vec2f(fold - 0.5, noise(p * 0.53 + 7.0) - 0.5) * select(0.41, 0.15, hewn);
    let cell = floor(st);
    let f = fract(st);
    var nearest = 8.0;
    var next = 9.0;
    var grain = 0.5;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let tile = vec2f(f32(i), f32(j));
            let seed = hash(vec3f(cell + tile, 3.7));
            let delta = tile + 0.16 + 0.68 * vec2f(seed, hash(vec3f(cell + tile, 8.3))) - f;
            let d = dot(delta, delta);
            if (d < nearest) { next = nearest; nearest = d; grain = seed; }
            else { next = min(next, d); }
        }
    }
    // A flake has a scuffed interior and uneven colour all the way to its broken edge.
    let cleft = vec3f(p.x + 0.41 * p.z, p.y - 0.31 * p.z, p.z * 0.78);
    let scuff = noise(cleft * 1.55 + vec3f(fold, grain * 0.25, 0.0));
    let grit = noise(cleft * 4.6);
    let joint = next - nearest;
    let weather = smoothstep(0.40, 0.78, 0.7 * fold + 0.3 * scuff + 0.26 * (grain - 0.5));
    if (hewn) {
        // Scuffs pick out one bank of a split for a short distance. Across the
        // broad face, fine grains of pale stone show through the iron staining.
        let cut = smoothstep(0.49, 0.72, 0.39 * scuff + 0.29 * fold + 0.32 * grain);
        let fissure = (1.0 - smoothstep(0.008, 0.060, joint)) * cut;
        let lip = (1.0 - smoothstep(0.03, 0.17, joint)) * weather * smoothstep(0.58, 0.86, grain);
        let gritLight = smoothstep(0.36, 0.74, grit);
        let skin = 0.87 + 0.112 * grain + 0.069 * fold + 0.11 * scuff + 0.045 * gritLight;
        let rim = select(0.0, 1.0 - smoothstep(0.03, 0.14 + 0.22 * fold, edge), kind == 22);
        return stone * (skin - 0.205 * fissure - 0.040 * min(nearest, 0.70)) * light
            + stone * vec3f(0.34, 0.27, 0.20) * (0.50 * lip + rim * (0.38 + 0.58 * gritLight)) * (0.28 + key * 0.72);
    }
    // The shrine's brownstone (13/14). Pale mineral deposits pick out
    // slanting beds across adjacent facets, as on the meadow stones.
    let beds = noise(cleft * vec3f(0.21, 0.22, 0.62) + fold * 0.23);
    let crust = smoothstep(0.50, 0.65, beds * 0.50 + scuff * 0.30 + grit * 0.20);
    stone *= mix(vec3f(0.97, 0.94, 0.93), vec3f(1.11, 1.10, 1.10), crust);
    // Brownstone flakes along the bedding. Pale grains catch on one
    // side of the break, with small pits in the softer beds below.
    let split = smoothstep(0.47, 0.69, scuff * 0.36 + beds * 0.40 + grain * 0.24);
    let crack = (1.0 - smoothstep(0.0, 0.064, joint)) * split;
    let chip = (1.0 - smoothstep(0.0, 0.16, joint)) * smoothstep(0.58, 0.91, grain) * weather;
    let pits = smoothstep(0.67, 0.81, grit) * (1.0 - crust);
    let wear = 0.87 + 0.060 * grain + 0.072 * fold + 0.11 * scuff + 0.092 * grit;
    var face = stone * (wear - 0.23 * crack - 0.16 * pits - 0.08 * min(nearest, 0.65));
    face += stone * vec3f(0.24, 0.19, 0.13) * chip;
    let rim = select(0.0, 1.0 - smoothstep(0.03, 0.14 + 0.26 * fold, edge), kind == 14);
    return face * light + stone * vec3f(0.28, 0.22, 0.17) * rim * (0.30 + key * 0.70) * (0.54 + 0.46 * grain);
}

fn ring_light(colour: vec3f, p: vec3f, n: vec3f, sun: vec3f, shadow: f32, sky: f32, moss: vec2f) -> vec3f {
    var stone = colour;
    let wash = noise(p * 0.39);
    let bed = vec3f(p.x * 0.66, p.y * 0.72, p.z * 1.55 + p.x * 0.32 - p.y * 0.18);
    let grain = noise(bed * 1.32 + wash);
    let fleck = noise(bed * 4.3);
    if (moss.y >= 0.0 && n.z > 0.42) {
        let tufts = noise(vec3f(p.xy * vec2f(0.26, 0.42), 4.0));
        let bank = abs(moss.x + (tufts - 0.5) * 0.34) + 0.50 * abs(moss.y - 0.52);
        let mossPatch = (1.0 - smoothstep(0.43, 0.58, bank + (grain - 0.5) * 0.2)) * smoothstep(0.42, 0.72, n.z);
        let turf = mix(vec3f(0.44, 0.48, 0.23), vec3f(0.67, 0.66, 0.33), smoothstep(0.23, 0.81, grain));
        stone = mix(stone, turf, mossPatch * (0.86 + 0.12 * fleck));
    }
    let beds = noise(bed * 0.22 + vec3f(0.0, 1.2, 0.3));
    let flakes = smoothstep(0.55, 0.61, beds * 0.73 + wash * 0.27);
    // Broken patches of mineral crust follow the bedding. Pale grains
    // catch on their edges, while the exposed stone has a warmer cast.
    let crust = smoothstep(0.42, 0.68, wash * 0.44 + grain * 0.39 + fleck * 0.17);
    var skin = 0.83 + 0.105 * wash + 0.106 * grain + 0.065 * fleck + 0.066 * flakes;
    stone = mix(stone, stone * vec3f(1.055, 1.08, 1.10), crust);
    // Weathering blotched at the scale of the larger facets, and within a broad face a gentle
    // drift between warmer and cooler stone.
    skin *= 0.92 + 0.16 * noise(p * 0.085 + vec3f(3.1, 0.0, 1.7));
    stone *= mix(vec3f(1.035, 1.0, 0.95), vec3f(0.965, 0.98, 1.02), noise(p * 0.16 + vec3f(7.3, 2.1, 0.0)));
    let sunward = normalize(sun * vec3f(1.70, 0.70, 0.86));
    let key = max(dot(n, sunward), 0.0) * mix(0.20, 1.0, shadow);
    // Breaks that look up catch a warmer light.
    let upward = smoothstep(0.35, 0.85, n.z);
    // Sand keeps its honey colour in the sun. On the far side the open
    // sky picks up the paler grains, still sandy tan in the deepest cuts.
    let luma = dot(stone, vec3f(0.30, 0.58, 0.12));
    // Planes turning away from both sun and sky go a deeper, cooler grey-brown.
    let open = 0.93 + 0.30 * dot(n, vec3f(-0.60, 0.28, 0.75));
    let shaded = mix(stone, luma * vec3f(0.96, 0.94, 0.94), (0.48 + 0.18 * (1.0 - clamp(open, 0.0, 1.0))) * (1.0 - key));
    let fill = shaded * vec3f(0.67, 0.65, 0.64) * open * mix(0.70, 1.0, sqrt(sky));
    let lit = skin * (fill + stone * mix(vec3f(0.64, 0.53, 0.46), vec3f(0.79, 0.68, 0.54), upward) * key);
    let peak = max(lit.r, max(lit.g, lit.b));
    return lit * (1.0 - 0.44 * max(peak - 0.72, 0.0) / max(peak, 0.72));
}
// Short turf, bare in the middle of the trodden path. The path's ragged edges
// come from the same soil and grass colours as the tracks through it.
fn ring_meadow(turf: vec3f, p: vec2f, shadow: f32, sky: f32) -> vec3f {
    let lane = vec2f(p.x + p.y, p.y - p.x) * 0.707107;
    let beds = noise(vec3f(p * vec2f(0.19, 0.28), 8.0));
    let clods = noise(vec3f(p * 0.87, 2.0));
    let seed = noise(vec3f(p * vec2f(4.2, 6.1), 5.0));
    let grass = smoothstep(0.30, 0.69, beds * 0.74 + clods * 0.26);
    var sod = mix(turf * vec3f(0.86, 0.93, 0.79), turf * vec3f(1.13, 1.085, 0.98), grass);
    // The grass lies in patches across the path. On each bank the tips
    // fan out in slightly different directions.
    let blades = vec2f(lane.y * 2.4 + 2.3 * beds + 0.6 * lane.x, lane.x * 1.05 + 1.3 * clods);
    let tips = noise(vec3f(blades, 11.0));
    let straw = smoothstep(0.44, 0.76, tips * 0.51 + beds * 0.31 + clods * 0.18);
    sod += vec3f(0.112, 0.098, 0.047) * straw;
    let bend = 0.2 + 1.55 * sin(lane.x * 0.14 - 1.2) + 0.72 * sin(lane.x * 0.38 + 1.0);
    // Short tongues of grass grow back across the footpath between worn spots.
    let tread = sin(lane.x * 0.79 + 1.8 * beds);
    let width = 2.05 + 0.033 * max(lane.x, 0.0) + 1.2 * tread;
    let edge = width - abs(lane.y - bend) + (beds - 0.5) * 2.7 + (clods - 0.5) * 2.2;
    let path = smoothstep(-2.0, 2.7, edge) * smoothstep(-1.0, 5.0, lane.x);
    let earth = mix(vec3f(0.70, 0.58, 0.395), vec3f(0.86, 0.74, 0.55), clods * 0.65 + seed * 0.35);
    let ground = mix(sod, earth, path * (0.66 + 0.16 * seed + 0.15 * tread)) * (0.91 + 0.15 * seed);
    return ground * (0.55 + 0.22 * sky + 0.21 * shadow);
}

fn lit(pos: vec3f, n: vec3f) -> f32 {
    let s = u.sunMatrix * vec4f(pos + n * 0.08, 1.0);
    let q = s.xyz / s.w * 0.5 + 0.5;
    var sum = 0.0;
    for (var dx = -1; dx <= 1; dx++) {
        for (var dy = -1; dy <= 1; dy++) {
            let t = textureSampleLevel(shadowMap, point, q.xy + vec2f(f32(dx), f32(dy)) * (1.5 / 1536.0), 0);
            let d = t.r + t.g / 255.0;
            sum += step(q.z - 0.0025, d);
        }
    }
    return sum / 9.0;
}

// How much of the sky this point sees: the depth maps from the sky directions, each weighted by
// how squarely it faces the surface, each read with 2x2 taps.
fn sky_seen(pos: vec3f, n: vec3f) -> f32 {
    let texel = 1.0 / (AoGrid * 640.0);
    var sum = 0.0;
    var total = 0.0;
    for (var i = 0; i < 24; i++) {
        let c = dot(n, u.dirs[i].xyz);
        if (c <= 0.0) { continue; }
        let view = u.views[i];
        let s = view * vec4f(pos + n * 0.12, 1.0);
        let q = s.xyz / s.w * 0.5 + 0.5;
        // dirs.w carries the GL cell measured by cells.js (including edge clamps).
        let packed = u32(u.dirs[i].w);
        let cell = vec2f(f32(packed % 8u), f32(packed / 8u));
        let at = (cell + clamp(q.xy, vec2f(0.002), vec2f(0.998))) / AoGrid;
        var v = 0.0;
        for (var k = 0; k < 4; k++) {
            let o = vec2f(f32(k - (k / 2) * 2) - 0.5, f32(k / 2) - 0.5) * texel * 1.5;
            let t = textureSampleLevel(aoMap, point, at + o, 0);
            v += step(q.z - 0.004, t.r + t.g / 255.0);
        }
        sum += c * v * 0.25;
        total += c;
    }
    let under = max(-n.z, 0.0);
    let bounce = 0.75 * under * under;
    return select(1.0, (sum + bounce) / (total + bounce), total + bounce > 0.0);
}

@fragment fn paint(input: Lit) -> @location(0) vec4f {
    let pos = input.pos;
    let uv = input.uv;
    let nrm = input.nrm;
    let albedo = input.albedo;
    let sunDir = u.sun.xyz;
    let lamp = u.lamp;
    let n = normalize(nrm.xyz);
    let kind = i32(nrm.w + 0.5);
    if kind == 9 || kind == 23 {
        let b = floor(uv.x * 0.5);
        let f = vec2f(uv.x - 2.0 * b, uv.y);
        let a = b / 256.0 * 6.2831853;
        let r1 = normalize(cross(select(vec3f(1,0,0), vec3f(0,0,1), abs(n.z) < 0.9), n));
        let tu = cos(a) * r1 + sin(a) * cross(n, r1);
        let tv = cross(n, tu);
        return vec4f(clamp(leaf_light(albedo, n, f, tu, tv, sunDir, lit(pos, n), sky_seen(pos, n), pos, select(1.0, 0.14, kind == 23)), vec3f(0), vec3f(1)), 1.0);
    }
    var g = 1.0;
    if (kind == 1) {
        // Wood: streaks along u, a few darker knots.
        g = (0.90 + 0.14 * noise(vec3f(uv.x * 0.7, uv.y * 9.0, 0.0)) + 0.05 * noise(vec3f(uv * 3.0, 4.0))) * grime(pos);
    } else if (kind == 2) {
        g = (0.92 + 0.10 * noise(pos * 2.2) + 0.05 * noise(pos * 7.0)) * grime(pos);
    } else if (kind == 3 || kind == 4) {
        g = finish(kind, pos);
    } else if (kind == 25) {
        g = loam(pos);
    } else if (kind == 5) {
        g = 0.94 + 0.08 * noise(pos * 1.6) + 0.04 * noise(vec3f(uv * 14.0, 1.0));
    } else if (kind == 7) {
        // End grain: pale sawn wood round a dark pith, a few growth rings round it (centred on
        // the heart, gently wobbling), a few radial drying checks and a darker band of sapwood
        // under the bark. `uv` runs from the log's heart (0) to its rim (1).
        let d = length(uv);
        let a = atan2(uv.y, uv.x);
        let rr = d * 4.5 + 0.12 * noise(vec3f(uv * 2.5, 5.0));
        let ring = smoothstep(0.34, 0.47, abs(fract(rr) - 0.5)) * smoothstep(0.1, 0.2, d) * (1.0 - smoothstep(0.86, 0.94, d));
        let check = smoothstep(0.96, 0.995, cos(a * 5.0 + 1.6 * noise(vec3f(uv * 1.5, 2.0))))
            * smoothstep(0.12, 0.22, d) * (1.0 - smoothstep(0.5, 0.72, d));
        g = 1.03 - 0.12 * smoothstep(0.72, 0.96, d) - 0.5 * (1.0 - smoothstep(0.07, 0.12, d)) - 0.16 * ring - 0.25 * check;
    }
    let base = albedo * g;

    if (kind == 19) {
        return vec4f(ring_meadow(albedo, uv, lit(pos, n), sky_seen(pos, n)), 1.0);
    }
    if (kind == 18 || kind == 20) {
        return vec4f(ring_light(albedo, pos, n, sunDir, lit(pos, n), sky_seen(pos, n), select(vec2f(0.0, -1.0), uv, kind == 20)), 1.0);
    }
    if ((kind >= 13 && kind <= 17) || kind == 21 || kind == 22) {
        return vec4f(highland_light(albedo, pos, kind, uv.x, n, sunDir, lit(pos, n), sky_seen(pos, n)), 1.0);
    }
    if (kind == 6) {
        return vec4f(base * (1.0 + 0.4 * noise(pos * 3.0)), 1.0);
    }
    if (kind == 12) {
        // A ruin's glowing seam or crystal: lit on its own, evenly, brighter than embers.
        return vec4f(clamp(base * (1.08 + 0.22 * noise(pos * 1.7)), vec3f(0), vec3f(1)), 1.0);
    }
    let sun = max(dot(n, sunDir), 0.0) * lit(pos, n);
    let up = 0.5 + 0.5 * n.z;
    // Warm sun, a sky that is cooler overhead than the bounce from the ground: lit faces come
    // out warm, faces in the shade cool and a little violet, like the paintings.
    let ao = sky_seen(pos, n);
    // Occluded corners go a warm dark brown, not grey: the painted shadows keep their colour.
    let sky = mix(vec3f(0.58, 0.50, 0.50), vec3f(0.68, 0.68, 0.74), up) * mix(vec3f(0.22, 0.17, 0.15), vec3f(1.0), ao);
    var light = min(sky + vec3f(0.72, 0.64, 0.50) * sun * mix(0.55, 1.0, ao), vec3f(1.15));
    if (lamp.w > 0.0) {
        let d = lamp.xyz - pos;
        let dist = max(length(d), 0.001);
        light += vec3f(1.0, 0.72, 0.40) * lamp.w * max(dot(n, d / dist), 0.0) / (1.0 + 0.07 * dist * dist);
    }
    // Contact: surfaces darken toward the ground they stand on.
    let contact = mix(0.82, 1.0, smoothstep(0.0, 1.4, pos.z));
    var c = base * light * contact;
    // Painted shading keeps its colour: push saturation back up where the light is low.
    let l = dot(c, vec3f(0.299, 0.587, 0.114));
    c = mix(vec3f(l), c, 1.12 + 0.25 * (1.0 - sun));
    if (kind == 8) {
        // Polished metal: a tight warm highlight where the sun glints towards the camera.
        let h = normalize(sunDir + vec3f(0.6124, 0.6124, 0.5));
        c += albedo * vec3f(0.9, 0.8, 0.6) * pow(max(dot(n, h), 0.0), 28.0) * sun;
    }
    return vec4f(clamp(c, vec3f(0), vec3f(1)), 1.0);
}
