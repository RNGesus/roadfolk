// pkg/walk/shade.blood and ruin_shadow.blood. Blood keeps its retained
// chunks, frame streams, material codes, visible runs and draw order.
struct View {
    projection: mat4x4f,
    model: mat4x4f,
    day: vec4f,
    eye: vec3f,
    cut: f32,
    sun: vec3f,
    occluded: f32,
    lamp: vec4f,
    ghost: vec4f,
    condition: vec4f,
    ruin: vec4f,
    aloft: f32,
    haze: f32,
    horizon: f32, // TreeRow in the terrain shadow pass
    strength: f32,
    grove: array<vec4f, 48>,
}
@group(0) @binding(0) var<uniform> u: View;
@group(0) @binding(1) var image: texture_2d<f32>;
@group(0) @binding(2) var paintSampler: sampler;
@group(0) @binding(3) var ruinDepth: texture_2d<f32>;
@group(0) @binding(4) var depthSampler: sampler;
@group(0) @binding(5) var treeSheet: texture_2d<f32>;
@group(0) @binding(6) var treeSampler: sampler;

struct Vertex {
    @location(0) pos: vec3f,
    @location(1) uv: vec2f,
    @location(2) colour: vec4u,
    @location(3) normal: vec4f,
}
struct Scene {
    @builtin(position) @invariant screen: vec4f,
    @location(0) uv: vec2f,
    @location(1) albedo: vec3f,
    @location(2) seen: f32,
    @location(3) world: vec3f,
    @location(4) pos: vec3f,
    @location(5) nrm: vec4f,
    @location(6) tu: vec3f,
    @location(7) tv: vec3f,
    @location(8) distanceToEye: f32,
}

fn clip(p: vec4f) -> vec4f {
    return vec4f(p.x, -p.y, 0.5 * (p.z + p.w), p.w);
}
fn rotate(n: vec3f) -> vec3f {
    return mat3x3f(u.model[0].xyz, u.model[1].xyz, u.model[2].xyz) * n;
}

// Visibility for the bearings bracketing the sun. Six ternary digits
// per elevation. A foliage-only ray transmits a quarter of its light.
fn treeLight(code: f32, place: f32) -> f32 {
    let q = floor((code + 0.5) / (place * vec2f(1, 729)));
    let state = q - 3.0 * floor((q + 0.5) / 3.0);
    let light = mix(0.25 * step(vec2f(0.5), state), vec2f(1), step(vec2f(1.5), state));
    return mix(light.x, light.y, u.condition.w);
}
fn openSun(code: f32, uv: vec2f) -> f32 {
    let place = exp2(floor(u.day.x));
    let pair = floor(floor(code / 32.0) / place);
    let t = fract(u.day.x);
    let low = mix(pair % 2.0, floor(pair * 0.5) % 2.0, t);
    if code < 4194304.0 { return low; }
    let pairs = floor(uv / place);
    let high = mix(pairs % 2.0, floor(pairs * 0.5) % 2.0, t);
    return (low + dot(high, vec2f(2, 4))) / 7.0;
}

fn point(v: Vertex) -> vec4f {
    var p = u.model * vec4f(v.pos, 1);
    // Expand the ink hull by about two pixels at any distance.
    if v.normal.w > 10.5 && v.normal.w < 11.5 {
        let d = normalize(rotate(v.normal.xyz)) * (0.0032 * v.uv.x) * length(p.xyz - u.eye);
        p = vec4f(p.xyz + d, p.w);
    }
    return p;
}
struct Position { @builtin(position) @invariant screen: vec4f }
@vertex fn prepassVertex(v: Vertex) -> Position {
    return Position(clip(u.projection * point(v)));
}
@fragment fn prepass() -> @location(0) vec4f { return vec4f(0); }

@vertex fn walkVertex(v: Vertex) -> Scene {
    var out: Scene;
    let world = point(v);
    out.screen = clip(u.projection * world);
    out.distanceToEye = out.screen.w;
    out.world = world.xyz;
    out.pos = v.pos;
    out.albedo = vec3f(v.colour.rgb) / 255.0;
    out.seen = select(1.0, f32(v.colour.a) / 255.0, u.occluded > 0.5);
    out.uv = v.uv;
    let local = v.normal.xyz;
    var n = vec3f(0);
    if length(local) > 0.1 { n = normalize(rotate(local)); }
    var kind = v.normal.w;
    if u.occluded > 3.5 && u.occluded < 4.5 {
        let code = floor(kind / 16.0);
        let sun = mix(treeLight(code, u.condition.x), treeLight(code, u.condition.y), u.condition.z);
        kind = kind % 16.0 - 0.45 * (1.0 - sun);
    } else if u.occluded > 1.5 && u.occluded < 3.5 {
        let sun = openSun(kind, v.uv);
        if kind >= 4194304.0 { out.uv = vec2f(0); }
        kind = kind % 32.0 - 0.45 * select(0.82, 1.0, u.occluded > 2.5) * (1.0 - sun);
    }
    out.nrm = vec4f(n, kind);
    if (kind > 8.5 && kind < 9.5) || (kind > 22.5 && kind < 23.5) {
        let b = floor(v.uv.x * 0.5);
        let a = b / 256.0 * 6.2831853;
        let normal = normalize(local);
        let r = normalize(cross(select(vec3f(1, 0, 0), vec3f(0, 0, 1), abs(normal.z) < 0.9), normal));
        let axis = cos(a) * r + sin(a) * cross(normal, r);
        out.uv = vec2f(v.uv.x - 2.0 * b, v.uv.y);
        out.tu = normalize(rotate(axis));
        out.tv = normalize(rotate(cross(normal, axis)));
    }
    return out;
}

// The opaque and translucent-leaf depth passes write different channel
// pairs into the same rgba8unorm target. Clear only depth between them.
fn ruinSpace(p: vec3f) -> vec3f {
    let axis = normalize(vec3f(u.sun.z, 0, -u.sun.x));
    let q = p - vec3f(0, 7, 17);
    return vec3f(dot(q, axis), dot(q, cross(u.sun, axis)), -dot(q, u.sun)) / 100.0 + 0.5;
}
@vertex fn ruinVertex(@location(0) position: vec3f) -> @builtin(position) vec4f {
    return clip(vec4f(2.0 * ruinSpace(rotate(position)) - 1.0, 1.0));
}
@fragment fn ruin(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let z = position.z * 255.0;
    let packed = vec2f(floor(z) / 255.0, fract(z));
    return packed.xyxy;
}
fn ruinLight(v: Scene, n: vec3f) -> f32 {
    let tiles = distance(v.world.xy, u.ruin.xy) / 18.0;
    if tiles >= 5.0 { return 1.0; }
    let p = v.world - u.ruin.xyz;
    let rock = v.nrm.w > 12.5 && v.nrm.w < 14.5;
    let bias = select(0.084, 0.14, rock);
    let q = ruinSpace(p + n * sign(dot(n, u.sun)) * bias);
    if any(q.xy < vec2f(0)) || any(q.xy > vec2f(1)) { return 1.0; }
    let receiver = min(q.z, 1.0);
    let side = 1536.0;
    let pixel = q.xy * side - 0.5;
    let base = floor(pixel + 0.5);
    var light = 0.0;
    var weight = 0.0;
    let radius = select(1, 2, rock);
    let width = f32(radius) + 0.5;
    for (var j = -radius; j <= radius; j++) {
        for (var i = -radius; i <= radius; i++) {
            let tap = base + vec2f(f32(i), f32(j));
            let d = (tap - pixel) / width;
            let weightBase = 1.0 - d * d;
            let w = weightBase * weightBase;
            weight += w.x * w.y;
            let z = textureSampleLevel(ruinDepth, depthSampler, (tap + 0.5) / side, 0);
            let blocker = z.rb + z.ga / 255.0;
            let openRay = 1.0 - smoothstep(vec2f(0.00018), vec2f(0.0024), receiver - blocker);
            light += w.x * w.y * openRay.x * mix(0.25, 1.0, openRay.y);
        }
    }
    return mix(light / weight, 1.0, smoothstep(4.0, 5.0, tiles));
}

fn treeLayer(sheet: texture_2d<f32>, s: sampler, row: f32, p: vec2f, i: f32) -> f32 {
    if any(abs(p - 0.5) >= vec2f(0.499)) { return 0.0; }
    let at = vec2f((p.x + floor(i * 0.25)) * 0.2, (row + p.y) / 8.0);
    return textureSampleLevel(sheet, s, at, 0)[u32(i) % 4u];
}
fn treeCast(sheet: texture_2d<f32>, s: sampler, row: f32, p: vec2f, bearing: f32, slope: f32) -> f32 {
    let a = floor(bearing) % 8.0;
    let b = (a + 1.0) % 8.0;
    let high = mix(treeLayer(sheet, s, row, p, a), treeLayer(sheet, s, row, p, b), fract(bearing));
    let low = mix(treeLayer(sheet, s, row, p, a + 8.0), treeLayer(sheet, s, row, p, b + 8.0), fract(bearing));
    return mix(high, low, slope);
}
fn groveLight(v: Scene) -> f32 {
    let along = normalize(u.sun.xy);
    var shade = 0.0;
    for (var i = 0; i < 48; i += 2) {
        let root = u.grove[i];
        if root.w == 0.0 { break; }
        let band = u.grove[i + 1];
        let d = v.world - root.xyz;
        let back = -dot(d.xy, along);
        let p = vec2f(-back * band.w - d.z, dot(d.xy, vec2f(-along.y, along.x))) * root.w + 0.5;
        if back <= 0.0 || p.x <= 0.0 || p.x > 0.7 || abs(p.y - 0.5) > 0.2 { continue; }
        let cover = treeCast(treeSheet, treeSampler, band.z, p, band.x, band.y);
        shade = max(shade, cover * smoothstep(0.0, 2.0, back));
    }
    return 1.0 - shade * (1.0 - smoothstep(65.0, 155.0, v.distanceToEye));
}

fn haze() -> vec3f {
    return mix(mix(vec3f(0.80, 0.86, 0.83), vec3f(1, 0.70, 0.48), u.day.z), vec3f(0.20, 0.26, 0.41), u.day.w);
}
struct Sky {
    @builtin(position) position: vec4f,
    @location(0) y: f32,
}
@vertex fn skyVertex(@location(0) position: vec3f) -> Sky {
    return Sky(clip(vec4f(position, 1)), (1.0 - position.y) * 0.5);
}
@fragment fn sky(v: Sky) -> @location(0) vec4f {
    let c = mix(mix(vec3f(122, 176, 207), vec3f(157, 125, 165), u.day.z), vec3f(24, 35, 69), u.day.w) / 255.0;
    return vec4f(mix(haze(), c, saturate((u.horizon - v.y) / 0.6)), 1.0);
}

// The open ground: TERRAIN_PAINT in pkg/walk/terrain_paint.blood. Change both together.
// A cell's random number. `hash` multiplies its way up to a quarter of a million, where rounding
// differs between drivers by enough to give a ledge another height. This stays in the thousands.
fn chance(cell: vec2f, seed: f32) -> f32 {
    var p = fract(vec3f(cell.x, cell.y, cell.x + 7.0 * seed) * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}
// Smooth noise, with a pattern of its own for each seed.
fn sheet(p: vec2f, seed: f32) -> f32 {
    let i = floor(p);
    var f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(chance(i, seed), chance(i + vec2f(1.0, 0.0), seed), f.x),
               mix(chance(i + vec2f(0.0, 1.0), seed), chance(i + vec2f(1.0, 1.0), seed), f.x), f.y);
}
// The ground in the frame of a brush direction (a cosine and sine).
fn along(p: vec2f, dir: vec2f) -> vec2f { return vec2f(dot(p, dir), dot(p, vec2f(-dir.y, dir.x))); }
fn brush(p: vec2f, dir: vec2f, scale: vec2f, seed: f32) -> f32 { return sheet(along(p, dir) * scale, seed); }
// How much of a detail this size (in world units) is left where a pixel covers this much ground.
// Ground seen edge on runs out of pixels long before it is far away.
fn keep(size: f32, pixel: f32) -> f32 { return 1.0 - smoothstep(0.25, 0.8, pixel / size); }
fn groundPixel(v: Scene, n: vec3f) -> f32 {
    return v.distanceToEye * 0.0016 / max(abs(dot(normalize(u.eye - v.world), n)), 0.02);
}

// The edge of a patch of paint: crisp at the feet, softer where pixels run out.
fn cut(at: f32, x: f32, soft: f32) -> f32 { return smoothstep(at - soft, at + soft, x); }
// Separate dabs of the brush or pebbles, at most one in each cell of a loose, staggered grid.
// Gives how much of one covers this point, its own random number and how far across it we are.
// A dab is pressed down at one end and lifted off at the other; a pebble is round.
fn dab(p: vec2f, dir: vec2f, scale: f32, size: vec2f, pebble: f32, seed: f32, pixel: f32) -> vec3f {
    var q = along(p, dir) * scale;
    q.x += floor(q.y) * 0.618;
    let cell = floor(q);
    let h = chance(cell, seed);
    var at = q - cell - 0.5;
    at -= (vec2f(fract(h * 57.0), fract(h * 131.0)) - 0.5) * (1.0 - 2.0 * vec2f(size.x, 1.3 * size.y + 0.46 * size.x));
    let turn = 0.9 * (fract(h * 31.0) - 0.5);
    at = vec2f(at.x + turn * at.y, at.y - turn * at.x) / (size * (0.5 + 0.5 * fract(h * 17.0)));
    let soft = 0.10 + min(pixel * scale / size.y, 0.9);
    let across = mix(abs(at.y) * max(1.25 + 0.85 * at.x, 0.4), at.y * at.y, pebble);
    return vec3f(1.0 - smoothstep(1.0 - soft, 1.0 + soft, at.x * at.x + across), h, at.y);
}

fn ledge(c: vec2f) -> f32 { return floor(4.0 * sheet(c * 0.37 + 5.0, 2.0) + 0.6 * chance(c, 7.0)); }
// The map's broken rock (`crag` in `scene.TERRAIN_BODY`): how far the cell's edge is, how far the ground
// drops across it, how much that side faces the sun, and the cell's height.
fn crag(q: vec2f) -> vec4f {
    let cell = floor(q);
    var near = 9.0;
    var next = 9.0;
    var own = vec2f(0.0);
    var other = vec2f(0.0);
    var here = vec2f(0.0);
    var there = vec2f(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = cell + vec2f(f32(x), f32(y));
            let h = chance(c, 3.0);
            let at = c + 0.1 + 0.8 * vec2f(h, fract(h * 57.0));
            let r = dot(q - at, q - at);
            if r < near {
                next = near;
                other = own;
                there = here;
                near = r;
                own = c;
                here = at;
            } else if r < next {
                next = r;
                other = c;
                there = at;
            }
        }
    }
    let height = ledge(own);
    return vec4f(sqrt(next) - sqrt(near), height - ledge(other), dot(normalize(there - here), normalize(u.sun.xy)), height);
}

fn land(v: Scene, tint: vec3f) -> vec3f {
    let p = v.world.xy;
    let n = normalize(v.nrm.xyz);
    let pixel = groundPixel(v, n);
    let soft = 0.006 + min(0.4 * pixel, 0.10);
    let broadly = 0.3 * soft;
    let stony = v.uv.x - 1.0 + 0.5 * smoothstep(0.30, 0.55, 1.0 - n.z);
    let broad = brush(p, vec2f(0.80, 0.60), vec2f(0.045), 11.0);
    let patches = brush(p, vec2f(0.28, 0.96), vec2f(0.13), 12.0);
    let ragged = brush(p, vec2f(0.96, 0.28), vec2f(0.45), 13.0);
    let stroke = brush(p, vec2f(0.92, 0.39), vec2f(0.30, 0.85), 14.0);
    let edge = 0.50 * patches + 0.35 * ragged + 0.15 * stroke - 0.5;

    // Broad washes of sun-dried and lush grass in the region's own colour, and short slanting
    // dabs of the brush, in loose drifts rather than everywhere. Road shoulders and yards fade
    // into the plain grass colour and its soft mottling, so the washes stay close to both.
    let warm = smoothstep(0.38, 0.62, 0.5 * broad + 0.5 * patches);
    var grass = tint * mix(vec3f(0.92, 0.975, 0.98), vec3f(1.05, 1.015, 0.91), warm) * (0.93 + 0.16 * sheet(p * 0.24, 0.0));
    grass *= 1.0 + keep(1.2, pixel) * (0.05 * cut(0.62, stroke, soft) - 0.05 * cut(0.62, 1.0 - stroke, soft));
    // Skip what can't show: dabs under solid rock, and any too small to draw (`keep` at 0).
    let bed = stony + 0.6 * edge;
    let solid = bed > 0.70 + broadly;
    if !solid && pixel < 0.32 {
        let tuft = dab(p, vec2f(0.89, 0.45), 0.62, vec2f(0.42, 0.055), 0.0, 15.0, pixel);
        grass *= 1.0 + tuft.x * keep(0.40, pixel) * cut(0.46, ragged, 0.08) * select(0.15, -0.13, tuft.y < 0.4);
    }
    if !solid && pixel < 0.128 {
        let tuft = dab(p, vec2f(0.97, 0.24), 1.9, vec2f(0.42, 0.065), 0.0, 16.0, pixel);
        grass *= 1.0 + tuft.x * keep(0.16, pixel) * cut(0.44, 0.5 * patches + 0.5 * stroke, 0.06) * select(0.13, -0.12, tuft.y < 0.5);
    }
    var c = grass;

    let sandy = cut(0.48, v.uv.y + 0.65 * edge, broadly) * (1.0 - smoothstep(0.35, 0.6, stony));
    if sandy > 0.0 {
        // Dry sand, with low wind marks and a few pebbles lying together.
        var sand = vec3f(0.77, 0.68, 0.49) * (0.93 + 0.13 * broad);
        let wind = brush(p, vec2f(0.97, -0.24), vec2f(0.30, 1.9), 17.0);
        sand *= 1.0 + keep(0.55, pixel) * (0.05 * cut(0.60, wind, 0.04 + soft) - 0.07 * cut(0.64, 1.0 - wind, 0.04 + soft));
        var stone = dab(p, vec2f(0.55, 0.84), 1.15, vec2f(0.30, 0.24), 1.0, 18.0, pixel);
        stone.x *= cut(0.70, brush(p, vec2f(0.60, 0.80), vec2f(0.24), 25.0), 0.02) * step(0.45, stone.y) * keep(0.5, pixel);
        let pebble = mix(vec3f(0.60, 0.58, 0.54), vec3f(0.88, 0.84, 0.75), fract(stone.y * 83.0));
        // Darker along one side, where it sits in the sand.
        sand = mix(sand, pebble * select(1.0, 0.68, stone.z > 0.45), stone.x);
        c = mix(c, sand, sandy);
    }

    // Snow lies in the hollows of the rock first, and deep enough it hides them.
    let level = v.uv.x - 2.0 + 0.6 * edge;
    var rough = 0.0;
    if stony > 0.05 && level < 0.80 + broadly {
        let s = crag(p * vec2f(0.125, 0.15) + 0.35 * vec2f(ragged, patches));
        rough = (s.w - 1.8) * 0.10;
        let bare = cut(0.50, bed + rough, broadly);
        let drop = clamp(abs(s.y), 0.0, 1.0);
        let crack = (1.0 - cut(0.05, s.x, 0.5 * soft + 0.01)) * keep(0.7, pixel);
        let rim = (1.0 - cut(0.16, s.x, 0.02 + soft)) * keep(1.5, pixel) * drop;
        // The region shifts the rock a third as far as its grass.
        var rock = vec3f(0.59, 0.57, 0.51) + 0.35 * (tint - vec3f(0.54, 0.64, 0.345));
        rock *= (0.80 + 0.11 * s.w) * mix(vec3f(0.94, 0.96, 1.0), vec3f(1.05, 1.01, 0.94), warm);
        rock *= 1.0 + keep(1.2, pixel) * 0.08 * (cut(0.58, stroke, soft) - cut(0.62, 1.0 - stroke, soft));
        rock *= 1.0 + rim * (0.30 * s.z * step(0.5, s.y) - 0.28 * max(s.z, 0.0) * step(s.y, -0.5));
        let turf = 1.0 - smoothstep(0.55, 0.95, stony + 0.5 * edge);
        rock = mix(rock, mix(vec3f(0.30, 0.28, 0.26), grass * 0.85, turf), crack * (0.08 + 0.55 * drop));
        if pixel < 0.32 {
            let chip = dab(p, vec2f(0.77, 0.64), 0.90, vec2f(0.20, 0.13), 1.0, 19.0, pixel);
            rock *= 1.0 + chip.x * step(0.4, chip.y) * keep(0.4, pixel) * cut(0.56, ragged, 0.03) * select(0.18, -0.25, chip.z > 0.2);
        }
        c = mix(c, rock, bare);
    }

    let deep = level - 0.5 * rough;
    if deep > 0.50 - broadly {
        // Blue where it is thin or drifted, white on top.
        var drifts = 0.6 * broad + 0.4 * brush(p, vec2f(0.94, 0.34), vec2f(0.07, 0.19), 20.0);
        drifts = cut(0.46, drifts + 0.10 * (stroke - 0.5), broadly) * cut(0.60, deep + 0.15 * (ragged - 0.5), 0.01 + broadly);
        var snow = mix(vec3f(0.71, 0.77, 0.86), vec3f(0.82, 0.86, 0.90), drifts);
        // Low ridges the wind has carved, each with a shaded side.
        let carve = brush(p, vec2f(0.90, 0.44), vec2f(0.13, 0.75), 24.0);
        snow *= 1.0 - keep(1.4, pixel) * vec3f(0.09, 0.065, 0.025) * (cut(0.60, carve, soft) - 0.6 * cut(0.64, 1.0 - carve, soft));
        // Moonlight would otherwise leave it glowing in the dark.
        snow *= mix(vec3f(1.0), vec3f(0.97, 0.90, 0.80), u.day.w);
        c = mix(c, snow, cut(0.50, deep, broadly));
    }
    return c;
}

// Open water: a quiet body under broad bands of reflected sky, with a few soft glints nearby.
// It knows nothing of the bank or the depth.
fn lake(v: Scene, body: vec3f) -> vec3f {
    let p = v.world.xy;
    let facing = abs(normalize(u.eye - v.world).z);
    let pixel = groundPixel(v, vec3f(0.0, 0.0, 1.0));
    let sky = mix(mix(vec3f(0.60, 0.76, 0.84), vec3f(0.93, 0.72, 0.62), u.day.z), vec3f(0.36, 0.47, 0.58), u.day.w);
    let swell = 0.62 * brush(p, vec2f(0.98, 0.17), vec2f(0.022, 0.050), 21.0) + 0.38 * brush(p, vec2f(0.94, 0.34), vec2f(0.060, 0.150), 22.0);
    let band = mix(0.5, smoothstep(0.40, 0.62, swell), keep(9.0, pixel));
    let glance = pow(1.0 - facing, 4.0);
    let c = mix(body * (0.94 + 0.10 * band), sky, glance * (0.10 + 0.34 * band));
    let glint = brush(p, vec2f(0.97, 0.26), vec2f(0.22, 1.05), 23.0) * (0.75 + 0.35 * band);
    return mix(c, sky, 0.26 * smoothstep(0.66, 0.76, glint) * keep(0.9, pixel));
}

fn ground(v: Scene, colour: vec3f) -> vec3f {
    var c = colour;
    // Only the terrain's own faces carry a material (`terrain_cells`).
    let terrain = abs(v.uv.x) > 0.5;
    if v.uv.x > 0.5 { c = land(v, c); } else if terrain { c = lake(v, c); }
    let n = v.nrm.xyz;
    let lit = saturate(length(n));
    if lit > 0.001 { c *= mix(1.0, 0.70 + 0.36 * max(0.0, dot(n / lit, u.sun)), lit); }
    if u.ruin.w > 0.0 && abs(v.nrm.w + 2.0) > 0.5 {
        c *= 1.0 - 0.36 * u.day.y * u.ruin.w * (1.0 - ruinLight(v, vec3f(0, 0, 1)));
    }
    // Raised cap and stone sides only; terrain already receives this cast.
    if v.nrm.w < -1.5 && u.day.y > 0.0 && v.distanceToEye < 155.0 {
        c *= 1.0 - 0.34 * u.day.y * (1.0 - groveLight(v));
    }
    if abs(v.nrm.w + 2.0) < 0.5 {
        let row = floor(v.world.z / 0.9);
        let along = dot(v.world.xy, vec2f(-n.y, n.x)) / 1.7 + row * 0.5;
        let cell = vec2f(fract(along), fract(v.world.z / 0.9));
        let joint = smoothstep(0.0, 0.06, min(cell.x, 1.0 - cell.x)) * smoothstep(0.0, 0.1, min(cell.y, 1.0 - cell.y));
        c *= (0.62 + 0.38 * joint) * (0.86 + 0.18 * hash(vec3f(floor(along), row, 3.0)));
    }
    if terrain { return c; }
    return c * (0.88 + 0.16 * noise(vec3f(v.world.xy * 0.24, 0.0)) + 0.10 * noise(vec3f(v.world.xy * 4.0, 0.0)));
}

fn weather(v: Scene, k: i32, colour: vec3f) -> vec3f {
    var c = colour;
    let q = v.pos + vec3f(u.condition.y, -u.condition.y, 0);
    let damp = 1.0 - smoothstep(0.0, 3.2, v.pos.z);
    let mottling = noise(q * 0.76) * 0.68 + noise(q * 3.7) * 0.32;
    let age = u.condition.x;
    if k == 1 {
        let grey = dot(c, vec3f(0.30, 0.56, 0.14));
        c = mix(c, vec3f(grey * 1.08, grey, grey * 0.88), age * (0.25 + 0.6 * mottling));
    } else if k == 4 {
        let drip = noise(q * vec3f(2.4, 2.4, 0.28));
        c *= 1.0 - age * (0.24 * smoothstep(0.39, 0.85, drip) + 0.14 * damp);
    } else {
        let moss = smoothstep(0.83 - age * 0.28, 0.98 - age * 0.28, mottling + 0.21 * damp);
        let exposure = select(0.24 + 0.74 * damp, 0.64 + 0.35 * v.nrm.z, k == 3);
        c = mix(c, vec3f(0.34, 0.42, 0.16) * (0.68 + mottling * 0.40), moss * exposure * age * 0.78);
        c *= 1.0 - age * (0.08 + 0.16 * damp);
    }
    return c;
}

fn leaves(v: Scene, k: i32, leaf: vec3f, shadow: f32) -> vec3f {
    let n = v.nrm.xyz;
    let near = select(1.0, 0.14, k == 23) * (1.0 - smoothstep(45.0, 140.0, v.distanceToEye));
    let c = leaf_light(leaf, n, v.uv, v.tu, v.tv, u.sun, shadow, v.seen, v.pos, near);
    // Sun coming through the sides of crowns is only visible from below.
    let look = normalize(v.world - u.eye);
    let deep = mix(0.4, 1.0, v.seen);
    let side = 1.0 - abs(n.z);
    let lit = max(dot(n, u.sun), 0.0) * shadow;
    let away = max(-dot(n, u.sun), 0.0) * (0.6 + 0.4 * pow(max(dot(look, u.sun), 0.0), 3.0));
    var glow = side * (0.35 * (1.0 - lit) + 0.4 * away);
    if u.occluded > 3.5 && u.occluded < 4.5 { glow *= mix(0.3, 1.0, u.day.y); }
    return c * (1.0 - 0.5 * max(-n.z, 0.0)) + leaf * deep * vec3f(0.50, 0.60, 0.28) * glow;
}

const ink = vec3f(0.204, 0.118, 0.078);
fn material(v: Scene, k: i32, colour: vec3f, shadow: f32) -> vec3f {
    var n = v.nrm.xyz;
    var g = grain(k, v.uv, v.pos);
    if k == 2 && u.occluded > 0.5 && (u.occluded < 1.5 || u.occluded > 2.5) { g *= 1.12; }
    var c = colour * g;
    if u.occluded > 1.5 && u.occluded < 2.5 && u.condition.x > 0.0 && k >= 1 && k <= 4 {
        c = weather(v, k, c);
    }
    if k == 9 || k == 23 { return leaves(v, k, c, shadow); }
    if k == 19 { return ring_meadow(v.albedo, v.uv, shadow, v.seen); }
    if k == 18 || k == 20 {
        return ring_light(v.albedo, v.pos, n, u.sun, shadow, v.seen, select(vec2f(0, -1), v.uv, k == 20));
    }
    if (k >= 13 && k <= 17) || k == 21 || k == 22 {
        return highland_light(v.albedo, v.pos, k, v.uv.x, n, u.sun, shadow, v.seen);
    }
    if k == 12 { return v.albedo * (1.08 + 0.22 * noise(v.pos * 1.7 + vec3f(0, 0, 3))); }
    if k == 24 {
        let flame = (0.93 + 0.07 * u.condition.w + 0.06 * noise(v.pos * 2.3)) * (0.48 + v.albedo.r);
        let lamplight = vec3f(1, 0.61, 0.20) * (0.43 + 0.72 * u.day.w) * flame;
        return mix(v.albedo * 0.50, lamplight, u.condition.z);
    }
    if k == 6 { return c * (1.0 + 0.4 * noise(v.pos * 3.0)); }

    var through = 0.0;
    if k == 10 {
        if dot(n, u.eye - v.world) < 0.0 { n = -n; }
        through = max(-dot(n, u.sun), 0.0) * shadow * (0.55 + 0.45 * pow(max(dot(normalize(v.world - u.eye), u.sun), 0.0), 2.0));
    }
    let sun = max(dot(n, u.sun), 0.0) * shadow;
    let up = 0.5 + 0.5 * n.z;
    let fill = mix(vec3f(0.58, 0.50, 0.50), vec3f(0.68, 0.68, 0.74), up) * mix(vec3f(0.22, 0.17, 0.15), vec3f(1), v.seen);
    var light = min(fill + vec3f(0.72, 0.64, 0.50) * sun * mix(0.55, 1.0, v.seen), vec3f(1.15));
    light += (vec3f(0.45, 0.38, 0.22) + 0.5 * colour) * through * 0.75;
    if u.lamp.w > 0.0 {
        let d = u.lamp.xyz - v.world;
        let dist = max(length(d), 0.001);
        light += vec3f(1, 0.72, 0.40) * u.lamp.w * max(dot(n, d / dist), 0.0) / (1.0 + 0.07 * dist * dist);
    }
    c *= light * mix(0.82, 1.0, select(smoothstep(0.0, 1.4, v.pos.z), 1.0, u.aloft > 0.5));
    let l = dot(c, vec3f(0.299, 0.587, 0.114));
    c = mix(vec3f(l), c, 1.12 + 0.25 * (1.0 - sun));
    if k == 10 {
        // Ease bright cloth and grain down without clipping a channel, back to their own hue
        // and a little creamier.
        let peak = max(max(c.r, max(c.g, c.b)), 0.001);
        let high = max(peak - 0.7, 0.0);
        let eased = min(peak, 0.7) + high / (1.0 + 2.0 * high);
        let hue = mix(colour / max(max(colour.r, max(colour.g, colour.b)), 0.001), vec3f(1), min(high * 0.5, 0.2));
        c = mix(c / peak, hue, min(high * 2.5, 1.0)) * eased;
    }
    if k == 8 {
        let h = normalize(u.sun + normalize(u.eye - v.world));
        c += v.albedo * vec3f(0.9, 0.8, 0.6) * pow(max(dot(n, h), 0.0), 28.0) * sun;
    }
    var outline = 0.0;
    if u.occluded > 0.5 {
        let facing = abs(dot(n, normalize(u.eye - v.world)));
        outline = (1.0 - smoothstep(0.08, 0.42, facing)) * 0.6;
    }
    return mix(c, ink, outline * (1.0 - smoothstep(45.0, 140.0, v.distanceToEye)));
}

@fragment fn walk(v: Scene) -> @location(0) vec4f {
    let kind = v.nrm.w;
    // Evaluate derivatives before depth cuts and the placement stipple.
    let dx = dpdx(v.uv);
    let dy = dpdy(v.uv);
    if kind > 10.5 && kind < 11.5 {
        return vec4f(mix(ink, haze(), smoothstep(45, 160, v.distanceToEye) * u.haze), 1);
    }
    if v.pos.z > u.cut { discard; }
    if u.ghost.a > 0.5 && (floor(v.screen.x) + floor(v.screen.y)) % 2.0 < 1.0 { discard; }
    let texel = textureSampleGrad(image, paintSampler, v.uv, dx, dy);
    if texel.a < 0.45 { discard; }
    var c = v.albedo * texel.rgb;
    var emissive = 0.0;
    if kind < -0.5 {
        c = ground(v, c);
    } else if length(v.nrm.xyz) > 0.1 {
        let k = i32(kind + 0.5);
        var shadow = saturate(1.0 + (kind - f32(k)) / 0.45);
        if u.occluded > 4.5 {
            shadow = mix(shadow, ruinLight(v, v.nrm.xyz), u.ruin.w);
        } else if u.ruin.w > 0.0 && u.occluded > 0.5 && u.occluded < 1.5 {
            shadow *= mix(1.0, ruinLight(v, v.nrm.xyz), u.ruin.w);
        }
        if (u.occluded == 2.0 || u.occluded == 4.0) && u.day.y > 0.0 && v.distanceToEye < 155.0 {
            shadow = min(shadow, groveLight(v));
        }
        c = material(v, k, c, shadow * u.day.y);
        if k == 12 { emissive = 1.0; }
    }
    let solid = abs(kind - 6.0) > 0.5 && (kind < 23.5 || kind > 24.5);
    if solid && emissive < 0.5 {
        c *= mix(vec3f(1), vec3f(1.12, 0.88, 0.68), u.day.z);
        c *= mix(vec3f(1), vec3f(0.54, 0.68, 0.96), u.day.w);
        if u.lamp.w > 0.0 {
            let delta = u.lamp.xyz - v.world;
            c += u.day.w * u.lamp.w * vec3f(0.32, 0.13, 0.034) / (1.0 + dot(delta, delta));
        }
    }
    if u.ghost.a > 0.5 { c = mix(c, u.ghost.rgb, 0.45); }
    let surface = u.occluded > 1.5 && u.occluded < 2.5 && solid;
    if surface {
        let high = max(c - 0.68, vec3f(0));
        c = min(c, vec3f(0.68)) + high / (1.0 + 2.8 * high);
        c += vec3f(0.022, 0.018, 0.014) * (1.0 - smoothstep(0.0, 0.26, max(c.r, max(c.g, c.b))));
    }
    // Cloth and grain wait for their own limit below, or each channel would be cut off here.
    let thin = kind > 9.5 && kind < 10.5;
    c = clamp(c, vec3f(0), vec3f(select(1.0, 4.0, thin)));
    c += c * smoothstep(0.78, 1.0, max(c.r, max(c.g, c.b))) * select(0.25, 0.10, surface);
    let lum = dot(c, vec3f(0.299, 0.587, 0.114));
    c = mix(c, c * vec3f(0.90, 0.97, 1.10), (1.0 - smoothstep(0.0, 0.45, lum)) * 0.6);
    c = mix(c, c * vec3f(1.05, 1.00, 0.93), smoothstep(0.55, 1.0, lum) * 0.5);
    c = mix(vec3f(lum), c, 1.12);
    c = (c - 0.5) * 1.05 + 0.5;
    // Scale them back below white, hue and all, paling to cream the further they went.
    if thin {
        let over = max(1.0, max(c.r, max(c.g, c.b)));
        c = mix(c / over, vec3f(1.0, 0.95, 0.70), min((over - 1.0) * 1.5, 0.4));
    }
    let fade = smoothstep(65.0, 205.0, v.distanceToEye) * u.haze * (1.0 - 0.5 * emissive);
    return vec4f(mix(saturate(c), haze(), fade), 1.0);
}

struct Sprite {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) data: vec4f,
    @location(2) fade: f32,
}
@vertex fn dotsVertex(v: Vertex) -> Sprite {
    let p = u.projection * u.model * vec4f(v.pos, 1);
    return Sprite(clip(p), v.uv, vec4f(v.colour) / 255.0, 1);
}
@fragment fn dots(v: Sprite) -> @location(0) vec4f {
    return v.data * textureSample(image, paintSampler, v.uv);
}

@vertex fn contactVertex(v: Vertex) -> Sprite {
    var p = u.projection * u.model * vec4f(v.pos, 1);
    p.z -= 0.003;
    let fade = 1.0 - smoothstep(55.0, 115.0, distance(v.pos.xy, u.eye.xy));
    return Sprite(clip(p), v.uv, vec4f(0), fade);
}
@fragment fn contact(v: Sprite) -> @location(0) vec4f {
    let a = max(0.0, 1.0 - dot(v.uv, v.uv));
    let dark = u.strength * v.fade * a * a * (0.6 + 0.4 * a);
    return vec4f(vec3f(0.94, 1.0, 0.88) * dark, 0);
}

@vertex fn shadeVertex(v: Vertex) -> Sprite {
    let p = u.projection * u.model * vec4f(v.pos, 1);
    return Sprite(clip(p), v.uv, v.normal, 1.0 - smoothstep(65.0, 155.0, p.w));
}
fn layer(p: vec2f, i: f32) -> f32 {
    if any(abs(p - 0.5) >= vec2f(0.499)) { return 0.0; }
    let at = vec2f((p.x + floor(i * 0.25)) * 0.2, p.y);
    return textureSampleLevel(image, paintSampler, at, 0)[u32(i) % 4u];
}
@fragment fn shade(v: Sprite) -> @location(0) vec4f {
    let d = abs(v.uv - 0.5);
    let uv = v.data.xyz;
    let tree = uv.z > 1.5;
    if tree && max(d.x, d.y) > 0.2 && (uv.x > 0.7 || uv.x < 0.0 || abs(uv.y - 0.5) > 0.2) { discard; }
    if !tree && max(d.x, d.y) < uv.z { discard; }
    var near = 0.0;
    var sun = 0.0;
    if tree {
        let bearing = max(0.0, uv.z - 2.0);
        near = treeLayer(image, paintSampler, u.horizon, v.uv, 17.0);
        sun = treeCast(image, paintSampler, u.horizon, uv.xy, bearing, v.data.w) * u.day.y;
    } else {
        near = layer(v.uv, 17.0);
        let i = floor(u.day.x);
        sun = mix(layer(uv.xy, i), layer(uv.xy, i + 1.0), fract(u.day.x)) * u.day.y;
    }
    let shadow = 0.50 * near + 0.34 * sun;
    var earth = 0.0;
    if uv.z < 0.0 {
        let q = (v.uv - 0.5) / -uv.z;
        let rim = length(q) + 0.046 * sin(q.x * 17.0 + q.y * 5.0) + 0.036 * sin(q.y * 21.0);
        earth = 0.70 * (1.0 - smoothstep(0.45, 0.98, rim));
    }
    let alpha = shadow + (1.0 - shadow) * earth;
    var tint = mix(vec3f(0.63, 0.50, 0.31), vec3f(0.115, 0.073, 0.085), shadow / max(alpha, 0.001));
    tint *= mix(vec3f(1), vec3f(0.42, 0.55, 0.84), u.day.w);
    return vec4f(tint, v.fade * alpha);
}
