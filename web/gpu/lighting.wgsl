// Roadfolk model baker and live windmill. The paint functions are shared
// with the walker. Keep raw target rows in the order expected by Blood.
struct Params {
    camera: mat4x4f,
    model: mat4x4f,
    sun: vec4f, // w = DebugParts
    lamp: vec4f,
    sunMatrix: mat4x4f,
    views: array<mat4x4f, 24>,
    dirs: array<vec4f, 24>,
    hub: vec4f, // w = Mode
    turn: vec4f,
    day: vec4f,
    condition: vec4f,
    walls: vec4f,
}
@group(0) @binding(0) var<uniform> u: Params;
@group(0) @binding(0) var<uniform> projection: mat4x4f;
@group(0) @binding(1) var shadowMap: texture_2d<f32>;
@group(0) @binding(2) var point: sampler;
@group(0) @binding(3) var aoMap: texture_2d<f32>;
@group(0) @binding(4) var aoPoint: sampler;
@group(0) @binding(5) var cloth: texture_2d<f32>;
@group(0) @binding(6) var fabric: sampler;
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
@vertex fn depthVertex(@location(0) pos: vec3f) -> Depth {
    let p = projection * vec4f(pos, 1);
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
    let p = projection * vec4f(pos, 1);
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
    @location(4) part: f32,
}
@vertex fn lighting(@location(0) pos: vec3f, @location(1) uv: vec2f,
                    @location(2) colour: vec4u, @location(3) n: vec4f) -> Lit {
    return Lit(clip(u.camera * u.model * vec4f(pos, 1)), pos, uv, vec3f(colour.rgb) / 255.0, n, f32(colour.a));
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
        // Preserve the reference renderer's clamped right edge at views
        // 6, 12 and 18. Fixed arithmetic, no device sniffing or GL probe.
        let row = max(0, i - 1) / 6;
        let cell = vec2f(f32(i - row * 6), f32(row));
        let at = (cell + clamp(q.xy, vec2f(0.002), vec2f(0.998))) / AoGrid;
        var v = 0.0;
        for (var k = 0; k < 4; k++) {
            let o = vec2f(f32(k - (k / 2) * 2) - 0.5, f32(k / 2) - 0.5) * texel * 1.5;
            let t = textureSampleLevel(aoMap, aoPoint, at + o, 0);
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
    if u.sun.w > 0.5 {
        let h = fract(input.part * 0.6180339);
        let hue = saturate(abs((h * 6.0 + vec3f(0.0, 4.0, 2.0)) % 6.0 - 3.0) - 1.0);
        return vec4f(mix(vec3f(0.35), hue, 0.8) * (0.55 + 0.45 * max(dot(n, sunDir), 0.0)), 1.0);
    }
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

// pkg/bake/mill_shader.blood. The tower samples a fixed sky and a moving
// shadow map. Sails and spokes are transformed by Model.
@fragment fn mill(input: Lit) -> @location(0) vec4f {
    let pos = input.pos;
    let albedo = input.albedo;
    let uv = input.uv;
    let texel = textureSample(cloth, fabric, uv);
    let mode = u.hub.w;
    if mode > 1.5 { return vec4f(1, 1, 1, texel.a); }
    if mode > 0.5 {
        let tint = mix(vec3f(1), vec3f(0.65, 0.73, 0.89), u.day.w);
        return vec4f(albedo * texel.rgb * tint, texel.a);
    }
    let kind = i32(input.nrm.w + 0.5);
    if kind == 24 {
        let flame = (0.93 + 0.07 * u.condition.w + 0.06 * noise(pos * 2.3)) * (0.48 + albedo.r);
        let lamp = vec3f(1, 0.61, 0.25) * (0.43 + 0.72 * u.day.w) * flame;
        return vec4f(mix(albedo * 0.5, lamp, u.condition.z), 1.0);
    }
    let gap = u.hub.x + 0.45 - pos.x;
    let hit = pos.yz - u.hub.yz + gap * u.sun.yz / max(u.sun.x, 0.05);
    var arm = vec2f(dot(hit, u.turn.xy), dot(hit, vec2f(-u.turn.y, u.turn.x)));
    var sails = 0.0;
    for (var i = 0; i < 4; i++) {
        let d = abs(arm - vec2f(7.175, 1.7)) - vec2f(4.175, 1.45);
        sails = max(sails, 1.0 - smoothstep(-0.18, 0.36, max(d.x, d.y)));
        arm = vec2f(arm.y, -arm.x);
    }
    let shade = sails * step(0.0, gap) * smoothstep(0.0, 0.15, u.sun.x);
    let n = normalize(input.nrm.xyz);
    let wall = mix(u.walls.x, u.walls.y, step(u.walls.z, pos.z));
    let depth = wall - max(abs(pos.x), abs(pos.y));
    let recess = smoothstep(0.65, 1.35, depth) * step(pos.z, u.walls.w);
    let sky = sky_seen(pos, n);
    var sun = max(dot(n, u.sun.xyz), 0.0) * u.day.y * mix(0.18, 1.0, lit(pos, n)) * (1.0 - 0.75 * shade);
    sun *= 1.0 - 0.85 * recess;
    var fill = mix(vec3f(0.58, 0.50, 0.50), vec3f(0.68, 0.68, 0.74), 0.5 + 0.5 * n.z);
    fill *= mix(vec3f(0.22, 0.17, 0.15), vec3f(1), sky);
    fill *= 1.0 - 0.48 * recess;
    fill *= 1.0 + u.day.w * 0.11 * (n.x - n.y);
    let light = fill + vec3f(0.72, 0.64, 0.50) * sun * mix(0.55, 1.0, sky);
    let contact = mix(0.82, 1.0, smoothstep(0.0, 1.4, pos.z));
    var grain = 1.0;
    if kind == 1 {
        grain = (0.90 + 0.14 * noise(vec3f(uv.x * 0.7, uv.y * 9.0, 0.0)) + 0.05 * noise(vec3f(uv * 3.0, 4.0))) * grime(pos);
    } else if kind == 2 {
        grain = (0.92 + 0.10 * noise(pos * 2.2) + 0.05 * noise(pos * 7.0)) * grime(pos);
    } else if kind == 3 || kind == 4 {
        grain = finish(kind, pos);
    } else if kind == 5 {
        grain = 0.94 + 0.08 * noise(pos * 1.6) + 0.04 * noise(vec3f(uv * 14.0, 1.0));
    }
    let damp = 1.0 - smoothstep(0.0, 5.0, pos.z + 0.6 * sin(pos.x * 2.0 + pos.y));
    let age = mix(vec3f(1), vec3f(0.62, 0.75, 0.51), u.condition.x * (0.2 + 0.8 * damp));
    var c = albedo * grain * light * contact * age;
    let l = dot(c, vec3f(0.299, 0.587, 0.114));
    c = mix(vec3f(l), c, mix(1.12 + 0.25 * (1.0 - sun), 0.55, recess));
    let high = max(c - 0.68, vec3f(0));
    return vec4f(min(c, vec3f(0.68)) + high / (1.0 + 2.8 * high), 1);
}
