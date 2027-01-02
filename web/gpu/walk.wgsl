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
    @location(9) paintFade: f32,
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
    out.paintFade = f32(v.colour.a) / 255.0;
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
    // Ground normals are already in world space and fade the sunlight at worn edges.
    if v.normal.w < -0.5 { out.nrm = v.normal; }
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
fn keep(size: f32, pixel: f32) -> f32 { return 1.0 - smoothstep(0.25, 0.8, pixel / size); }
// The edge of a patch of paint: crisp at the feet, softer where pixels run out.
fn cut(at: f32, x: f32, soft: f32) -> f32 { return smoothstep(at - soft, at + soft, x); }
// Separate dabs of the brush or pebbles, at most one in each cell of a loose, staggered grid that
// `sway` bends out of its rows. Gives how much of one covers this point, its own random number and
// how far across it we are. A dab is pressed down at one end and lifted off at the other; a pebble
// is round.
fn dab(p: vec2f, dir: vec2f, scale: f32, size: vec2f, pebble: f32, sway: f32, seed: f32, pixel: f32) -> vec3f {
    var q = along(p, dir) * scale + vec2f(0.0, sway);
    q.x += floor(q.y) * 0.618;
    let cell = floor(q);
    let h = chance(cell, seed);
    var at = q - cell - 0.5;
    at -= (vec2f(fract(h * 57.0), fract(h * 131.0)) - 0.5) * (1.0 - 2.0 * vec2f(size.x, 1.3 * size.y + 0.46 * size.x));
    let turn = 0.9 * (fract(h * 31.0) - 0.5);
    at = vec2f(at.x + turn * at.y, at.y - turn * at.x) / (size * (0.5 + 0.5 * fract(h * 17.0)));
    let soft = 0.16 + min(pixel * scale / size.y, 0.8);
    let across = mix(abs(at.y) * max(1.25 + 0.85 * at.x, 0.4), at.y * at.y, pebble);
    return vec3f(1.0 - smoothstep(1.0 - soft, 1.0 + soft, at.x * at.x + across), h, at.y);
}

fn ledge(c: vec2f) -> f32 { return floor(4.0 * sheet(c * 0.37 + 5.0, 2.0) + 0.6 * chance(c, 7.0)); }
// The map's broken rock (`crag` in `scene.TERRAIN_BODY`): how far the cell's edge is, how far the ground
// drops across it (0 further in than `reach`), how much that side faces the sun, and the cell's height.
fn crag(q: vec2f, reach: f32) -> vec4f {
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
            // Points keep to the middle of their cells. Skip a cell too far off to matter.
            let away = max(abs(q - c - 0.5) - 0.4, vec2f(0.0));
            if dot(away, away) < next {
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
    }
    let height = ledge(own);
    let gap = sqrt(next) - sqrt(near);
    if gap > reach {
        return vec4f(gap, 0.0, 0.0, height);
    }
    return vec4f(gap, height - ledge(other), dot(normalize(there - here), normalize(u.sun.xy)), height);
}

// `stony` and `sand` are the terrain's cover (`Look`), and `pixel` the ground one pixel covers.
fn land(v: Scene, tint: vec3f, stony: f32, sand: f32, pixel: f32) -> vec3f {
    let p = v.world.xy;
    let soft = 0.01 + min(0.4 * pixel, 0.10);
    let broad = brush(p, vec2f(0.80, 0.60), vec2f(0.045), 11.0);
    let patches = brush(p, vec2f(0.28, 0.96), vec2f(0.13), 12.0);
    let ragged = brush(p, vec2f(0.96, 0.28), vec2f(0.45), 13.0);
    let stroke = brush(p, vec2f(0.92, 0.39), vec2f(0.30, 0.85), 14.0);
    // A few bristles stray over every border between two materials.
    var bristle = 0.0;
    if pixel < 0.30 {
        bristle = (smoothstep(0.28, 0.72, brush(p, vec2f(0.88, 0.47), vec2f(1.20, 2.70), 16.0)) - 0.5) * keep(0.37, pixel);
    }
    let edge = 0.50 * patches + 0.35 * ragged + 0.15 * stroke - 0.5 + 0.13 * bristle;

    // How deep the snow lies. Its colour follows this and never the ledges beneath, whose heights
    // jump from one to the next.
    let level = stony - 1.0 + 0.6 * edge;
    var snow = vec3f(0.0);
    if level > 0.33 {
        // Sunlit white over soft blue-grey hollows, a little thinner towards its edge.
        let drifts = 0.30 * broad + 0.28 * patches + 0.28 * ragged + 0.14 * stroke;
        snow = mix(vec3f(0.755, 0.795, 0.852), vec3f(0.85, 0.868, 0.885), smoothstep(0.26, 0.66, drifts));
        snow *= 0.97 + 0.03 * smoothstep(0.40, 0.75, level);
        // Moonlight would otherwise leave it glowing in the dark.
        snow *= mix(vec3f(1.0), vec3f(0.97, 0.90, 0.80), u.day.w);
        // From here on even the highest ledge (`rough` 0.22) is covered.
        if level > 0.65 {
            return snow;
        }
    }

    // Broad washes of sun-dried and lush grass in the region's own colour, and short slanting
    // dabs of the brush, in loose drifts rather than everywhere.
    let warm = smoothstep(0.36, 0.64, 0.5 * broad + 0.5 * patches);
    var grass = tint * mix(vec3f(0.89, 0.96, 0.96), vec3f(1.07, 1.025, 0.88), warm);
    grass *= 1.0 + 0.045 * bristle + keep(1.2, pixel) * 0.05 * (cut(0.62, stroke, 0.03 + soft) - cut(0.62, 1.0 - stroke, 0.03 + soft));
    // Skip what can't show: dabs under solid rock, and any too small to draw (`keep` at 0).
    let bed = stony + 0.6 * edge;
    if bed < 0.75 && pixel < 0.32 {
        var tuft = dab(p, vec2f(0.89, 0.45), 0.66, vec2f(0.40, 0.055), 0.0, 2.5 * patches, 15.0, pixel);
        grass *= 1.0 + tuft.x * keep(0.40, pixel) * cut(0.46, ragged, 0.08) * mix(-0.09, 0.08, step(0.45, tuft.y));
        if pixel < 0.15 {
            tuft = dab(p, vec2f(0.97, 0.24), 1.7, vec2f(0.36, 0.06), 0.0, 5.0 * patches, 17.0, pixel);
            grass *= 1.0 + tuft.x * keep(0.18, pixel) * cut(0.47, 0.5 * patches + 0.5 * stroke, 0.08) * mix(-0.09, 0.075, step(0.5, tuft.y));
        }
    }
    var c = grass;

    let sandy = sand + 0.65 * edge - 0.5 * smoothstep(0.2, 0.6, stony);
    if sandy > 0.36 {
        // Dry sand, with short wind marks here and there and a few pebbles lying together.
        var dune = vec3f(0.77, 0.68, 0.49) * (0.93 + 0.13 * broad + 0.03 * bristle);
        let wind = sheet(along(p, vec2f(0.97, -0.24)) * vec2f(0.62, 1.7) + vec2f(0.0, 1.5 * patches), 18.0);
        dune *= 1.0 + keep(0.6, pixel) * cut(0.50, ragged, 0.14) * (0.045 * cut(0.62, wind, 0.12) - 0.07 * cut(0.62, 1.0 - wind, 0.12));
        if pixel < 0.4 {
            var stone = dab(p, vec2f(0.55, 0.84), 1.15, vec2f(0.28, 0.22), 1.0, 3.0 * patches, 19.0, pixel);
            stone.x *= 0.85 * cut(0.66, 0.6 * patches + 0.4 * ragged, 0.03) * step(0.45, stone.y) * keep(0.5, pixel);
            let pebble = mix(vec3f(0.62, 0.55, 0.44), vec3f(0.84, 0.77, 0.63), fract(stone.y * 83.0));
            // Darker along one side, where it sits in the sand.
            dune = mix(dune, pebble * (1.0 - 0.26 * smoothstep(0.1, 0.8, stone.z)), stone.x);
        }
        // Thin, sun-bleached grass gives way to sand.
        c = mix(c, mix(c, dune, 0.45), smoothstep(0.37, 0.47, sandy));
        c = mix(c, dune, smoothstep(0.45, 0.53, sandy));
    }

    // Snow lies in the hollows of the rock first, and deep enough it hides them.
    // Below this, turf covers even the highest ledge.
    if bed > 0.23 {
        let s = crag(p * vec2f(0.125, 0.15) + 0.35 * vec2f(ragged, patches), 0.20 + soft);
        let rough = (s.w - 1.8) * 0.10;
        let bare = cut(0.50, bed + rough, 0.015 + 0.3 * soft);
        let drop = clamp(abs(s.y), 0.0, 1.0);
        // Snow fills the cracks before it covers the faces.
        let filled = 1.0 - smoothstep(0.20, 0.44, level - 0.5 * rough);
        let crack = (1.0 - cut(0.05, s.x, 0.01 + 0.5 * soft)) * keep(0.7, pixel) * filled;
        let rim = (1.0 - cut(0.16, s.x, 0.03 + soft)) * keep(1.5, pixel) * drop * filled;
        // The region shifts the rock a third as far as its grass.
        var rock = vec3f(0.59, 0.57, 0.51) + 0.35 * (tint - vec3f(0.54, 0.64, 0.345));
        rock *= (0.80 + 0.11 * s.w + 0.03 * bristle) * mix(vec3f(0.94, 0.96, 1.0), vec3f(1.05, 1.01, 0.94), warm);
        rock *= 1.0 + keep(1.2, pixel) * 0.07 * (cut(0.58, stroke, 0.03 + soft) - cut(0.62, 1.0 - stroke, 0.03 + soft));
        rock *= 1.0 + rim * (0.30 * s.z * step(0.5, s.y) - 0.28 * max(s.z, 0.0) * step(s.y, -0.5));
        let turf = 1.0 - smoothstep(0.55, 0.95, stony + 0.5 * edge);
        rock = mix(rock, mix(vec3f(0.30, 0.28, 0.26), grass * 0.85, turf), crack * (0.08 + 0.55 * drop));
        c = mix(c, rock, bare);
        c = mix(c, snow, smoothstep(0.44, 0.54, level - 0.5 * rough));
    }
    return c;
}

// Open water: a quiet body under broad, soft patches of reflected sky, with a few glints nearby
// and mist over the far side. It knows nothing of the bank or the depth.
fn lake(v: Scene, body: vec3f, pixel: f32) -> vec3f {
    let p = v.world.xy;
    let facing = abs(normalize(u.eye - v.world).z);
    let sky = mix(mix(vec3f(0.60, 0.76, 0.84), vec3f(0.93, 0.72, 0.62), u.day.z), vec3f(0.36, 0.47, 0.58), u.day.w);
    let swell = 0.60 * brush(p, vec2f(0.98, 0.17), vec2f(0.030, 0.044), 21.0) + 0.40 * brush(p, vec2f(0.77, 0.64), vec2f(0.085, 0.120), 22.0);
    let band = mix(0.5, smoothstep(0.34, 0.68, swell), keep(9.0, pixel));
    let glance = pow(1.0 - facing, 4.0);
    var c = mix(body * (0.94 + 0.10 * band), sky, glance * (0.12 + 0.28 * band));
    c = mix(c, sky, 0.30 * smoothstep(40.0, 170.0, v.distanceToEye));
    if pixel < 0.72 {
        let glint = sheet(along(p, vec2f(0.97, 0.26)) * vec2f(0.42, 0.95) + 2.0 * swell, 23.0) * (0.75 + 0.35 * band);
        c = mix(c, sky, 0.22 * smoothstep(0.64, 0.80, glint) * keep(0.9, pixel));
    }
    return c;
}

fn mottled(v: Scene) -> f32 {
    return 0.88 + 0.16 * noise(vec3f(v.world.xy * 0.24, 0.0)) + 0.10 * noise(vec3f(v.world.xy * 4.0, 0.0));
}
fn ground(v: Scene, colour: vec3f, pixel: f32) -> vec3f {
    var c = colour;
    if v.nrm.w < -2.5 {
        // Worn earth on the level cap, measured across and towards the flag.
        let edge = abs(v.uv.x) + 0.42 * (noise(vec3f(v.world.xy * 1.7, 1.0)) - 0.5);
        let wear = smoothstep(0.0, 3.5, v.uv.y) * (1.0 - smoothstep(0.48, 1.16, edge));
        c = mix(c, vec3f(179.0, 151.0, 107.0) / 255.0, wear);
    }
    let n = v.nrm.xyz;
    let lit = saturate(length(n));
    // Cover is premultiplied by ground alpha. Blending different normals shortens them even on fully painted land.
    var painted = 0.0;
    if v.nrm.w > -1.5 && v.uv.x < -0.5 {
        painted = 1.0;
        c = lake(v, c, pixel);
    } else if v.nrm.w > -1.5 && v.uv.x > 0.0 && v.paintFade > 0.001 {
        // The fade runs into grass green, so cut it short on bare rock and snow.
        let stony = v.uv.x / v.paintFade - 1.0;
        painted = smoothstep(0.0, 0.9 - 0.5 * saturate(stony), v.paintFade);
        let cover = land(v, c, stony, v.uv.y / v.paintFade, pixel);
        if painted < 1.0 { c *= mottled(v); }
        c = mix(c, cover, painted);
    }
    if lit > 0.001 { c *= mix(1.0, 0.70 + 0.36 * max(0.0, dot(n / lit, u.sun)), lit); }
    if u.ruin.w > 0.0 && abs(v.nrm.w + 2.0) > 0.5 {
        c *= 1.0 - 0.36 * u.day.y * u.ruin.w * (1.0 - ruinLight(v, vec3f(0, 0, 1)));
    }
    // Raised cap and stone sides only; terrain already receives this cast.
    if v.nrm.w < -1.5 && u.day.y > 0.0 && v.distanceToEye < 155.0 {
        c *= 1.0 - 0.34 * u.day.y * (1.0 - groveLight(v));
    }
    if abs(v.nrm.w + 2.0) < 0.5 {
        // The same fitted courses run down the bevel and the wall.
        let hewn = noise(v.world * 2.2) - 0.5;
        let depth = v.uv.y + 0.06 * hewn;
        let row = floor(depth);
        let along = v.uv.x + 0.4 * (row % 2.0) - 0.2 + 0.03 * hewn;
        let cell = fract(vec2f(along, depth));
        let edge = min(cell, 1.0 - cell) * vec2f(1.9, 0.9);
        let face = smoothstep(0.008, 0.058, min(edge.x, edge.y));
        let glint = 1.0 - smoothstep(0.04, 0.1, min(edge.x, cell.y * 0.9));
        c *= mix(0.59, 1.0 + 0.16 * glint, face) * (0.86 + 0.22 * hash(vec3f(floor(along), row, 3.0)) + 0.13 * hewn);
    }
    if painted == 0.0 { c *= mottled(v); }
    return c;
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
    let spread = fwidth(v.world.xy);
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
        c = ground(v, c, max(spread.x, spread.y));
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
