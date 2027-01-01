// Map terrain and every sheet, including the HUD and menu. Render targets
// keep row zero at v=0. Only the canvas uses WebGPU's on-screen y direction.
struct MapParams {
    projection: mat4x4f,
    day: vec4f,
    light: vec4f,
    time: f32,
    zoom: f32,
    y: f32,
}
@group(0) @binding(0) var<uniform> u: MapParams;
@group(0) @binding(1) var models: texture_2d<f32>;
@group(0) @binding(2) var modelSampler: sampler;
@group(0) @binding(3) var surfaces: texture_2d<f32>;
@group(0) @binding(4) var surfaceSampler: sampler;
@group(0) @binding(5) var figures: texture_2d<f32>;
@group(0) @binding(6) var figureSampler: sampler;
@group(0) @binding(7) var font: texture_2d<f32>;
@group(0) @binding(8) var fontSampler: sampler;
@group(0) @binding(9) var live: texture_2d<f32>;
@group(0) @binding(10) var liveSampler: sampler;
@group(0) @binding(11) var mills: texture_2d<f32>;
@group(0) @binding(12) var millSampler: sampler;
@group(0) @binding(13) var shades: texture_2d<f32>;
@group(0) @binding(14) var shadeSampler: sampler;

struct Vertex {
    @location(0) position: vec3f,
    @location(1) uv: vec2f,
    @location(2) color: vec4u,
    @location(3) normal: vec4f,
}
struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
    @location(2) extra: vec4f,
    @location(3) @interpolate(flat) sheet: u32,
}
fn project(p: vec3f) -> vec4f {
    let v = u.projection * vec4f(p, 1.0);
    return vec4f(v.x, v.y * u.y, (v.z + v.w) * 0.5, v.w);
}
@vertex fn terrainVertex(v: Vertex) -> Varyings {
    return Varyings(project(v.position), v.uv, vec4f(v.color) / 255.0, v.normal, 0u);
}
@vertex fn sheetVertex(v: Vertex) -> Varyings {
    var xy = v.position.xy;
    // The canvas and GL use opposite vertical fill conventions at
    // pixel-centred horizontal edges. Break only exact screen-space ties.
    if u.y > 0.0 && v.position.z == 3.0 && fract(xy.y) == 0.5 {
        xy.y += 1.0 / 256.0;
    }
    return Varyings(project(vec3f(xy, 0.0)), v.uv, vec4f(v.color) / 255.0, v.normal, u32(v.position.z));
}

fn hash(point: vec2f) -> f32 {
    var p = fract(point * vec2f(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}
fn noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2f(1, 0)), w.x),
               mix(hash(i + vec2f(0, 1)), hash(i + vec2f(1, 1)), w.x), w.y);
}
fn fbm(point: vec2f) -> f32 {
    var p = point;
    var s = 0.0;
    var a = 0.5;
    for (var i = 0; i < 5; i++) {
        s += a * noise(p);
        p = p * 2.03 + vec2f(17.1, 9.2);
        a *= 0.5;
    }
    return s;
}

// Broken rock at a point. Small angular cells stand at one of a few heights, and neighbours at the
// same height join into one ledge. Gives how far the cell's edge is, how far the ground drops
// across it, how much that side faces the sun, and the cell's height.
fn ledge(c: vec2f) -> f32 { return floor(4.0 * noise(c * 0.37 + 5.0) + 0.6 * hash(c + 7.3)); }
fn crag(q: vec2f, sun: vec2f) -> vec4f {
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
            let h = hash(c);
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
    return vec4f(sqrt(next) - sqrt(near), height - ledge(other), dot(normalize(there - here), sun), height);
}

@fragment fn terrain(v: Varyings) -> @location(0) vec4f {
    let wp = v.uv;
    let p = wp / 32.0;
    let attr = v.color;
    let nrm = v.extra;
    let n = vec3f(nrm.xy, sqrt(max(1.0 - dot(nrm.xy, nrm.xy), 0.0)));
    let fine = saturate((u.zoom - 0.6) / 1.2);
    let meadow = fbm(p * 0.35);
    let detail = noise(wp * 0.35);
    let edge = fbm(p * 2.2) - 0.5;
    let cell = floor(wp / 5.0);
    let fl = hash(cell);
    let jit = vec2f(hash(cell + 3.1), hash(cell + 7.7)) * 0.6 + 0.2;
    let dotMask = 1.0 - smoothstep(0.45, 0.75, length((fract(wp / 5.0) - jit) * 5.0));
    var sand = vec3f(0.82, 0.74, 0.53);
    sand *= 1.0 + fine * (0.05 * sin(wp.x * 0.25 + wp.y * 0.12 + fbm(p * 1.5) * 6.0) + 0.08 * (detail - 0.5));
    let snow = vec3f(0.93, 0.95, 0.99) * (0.96 + 0.06 * detail);
    let patchiness = smoothstep(0.28, 0.73, meadow);
    let stroke = noise(vec2f(wp.x * 0.37 + wp.y * 0.21, wp.y * 0.65));
    var grass = mix(vec3f(0.48, 0.54, 0.22), vec3f(0.72, 0.70, 0.32), patchiness);
    grass += fine * (smoothstep(0.56, 0.76, stroke) - 0.25) * vec3f(0.06, 0.055, 0.022);
    grass = mix(grass, vec3f(0.98, 0.87, 0.52), dotMask * step(0.974, fl) * fine);
    let slope = 1.0 - n.z;
    let stony = attr.y + smoothstep(0.30, 0.55, slope) * 0.5;
    var rock = mix(vec3f(0.52, 0.48, 0.40), vec3f(0.69, 0.63, 0.52), smoothstep(0.32, 0.72, meadow));
    var ragged = 0.0;
    if stony > 0.02 {
        let s = crag(wp * vec2f(0.058, 0.070) + 0.25 * vec2f(noise(wp * 0.13), 2.0 * edge), normalize(u.light.xy));
        let drop = clamp(abs(s.y), 0.0, 1.0);
        let crack = (1.0 - smoothstep(0.03, 0.10, s.x)) * fine;
        let rim = (1.0 - smoothstep(0.08, 0.36, s.x)) * fine * drop;
        ragged = (s.w - 1.8) * 0.10 * fine;
        rock *= 0.84 + 0.10 * s.w;
        rock *= 1.0 + fine * (0.07 * (detail - 0.5) + 0.07 * (smoothstep(0.52, 0.74, stroke) - 0.3));
        rock *= 1.0 + rim * (0.30 * s.z * step(0.5, s.y) - 0.24 * max(s.z, 0.0) * step(s.y, -0.5));
        let turf = 1.0 - smoothstep(0.62, 0.95, attr.y + edge * 0.5);
        rock = mix(rock, mix(vec3f(0.31, 0.28, 0.24), grass * 0.85, turf), crack * (0.10 + 0.55 * drop));
        rock = mix(rock, mix(vec3f(0.37, 0.34, 0.29), vec3f(0.80, 0.75, 0.64), step(0.955, fl)), dotMask * step(0.91, fl) * 0.65 * fine);
    }
    let bank = nrm.z - 1.0 - edge * 1.6;
    let water = nrm.w + edge * 0.28 - max(bank, 0.0) * 0.6;
    let sandW = max(smoothstep(0.13, 0.30, water), smoothstep(0.55, 0.75, attr.x + edge * 0.25)) * (1.0 - smoothstep(0.4, 0.7, attr.y));
    let soft = 0.10 - 0.06 * fine;
    let rockW = smoothstep(0.50 - soft, 0.50 + soft, stony + edge * 0.5 + ragged);
    let snowW = smoothstep(0.50 - soft, 0.50 + soft, attr.z + edge * 0.5 - slope * 0.3 + ragged * 0.4);
    var col = mix(mix(mix(grass, sand, sandW), rock, rockW), snow, snowW);
    let sun = vec3f(1.0, 0.95, 0.84);
    let sky = vec3f(0.62, 0.72, 0.92);
    let diff = max(dot(n, u.light.xyz), 0.0);
    let cloud = smoothstep(0.52, 0.78, fbm(wp * 0.0022 + u.time * vec2f(0.010, 0.004)));
    let light = sky * 0.55 + sun * 0.75 * diff * (1.0 - 0.55 * cloud);
    let wet = smoothstep(0.32, 0.50, water);
    col *= 1.0 - 0.25 * wet * (1.0 - snowW);
    let land = col * light;
    if water <= 0.5 { return vec4f(land, 1); }

    let t = u.time;
    let q = wp * 0.055;
    let e = vec2f(0.15, 0.0);
    let f1 = vec2f(t * 0.22, t * 0.09);
    let f2 = vec2f(-t * 0.17, t * 0.21);
    let hx = noise(q + e.xy + f1) - noise(q - e.xy + f1) + 0.6 * (noise(q * 2.3 + e.xy + f2) - noise(q * 2.3 - e.xy + f2));
    let hy = noise(q + e.yx + f1) - noise(q - e.yx + f1) + 0.6 * (noise(q * 2.3 + e.yx + f2) - noise(q * 2.3 - e.yx + f2));
    let wn = normalize(vec3f(-hx * 0.55, -hy * 0.55, 1.0));
    let shore = water - 0.5;
    let depth = saturate(attr.w * 1.3 + shore * 0.8);
    var wc = mix(vec3f(0.22, 0.64, 0.66), vec3f(0.09, 0.28, 0.50), smoothstep(0.0, 0.9, depth));
    wc = mix(sand * 0.85, wc, smoothstep(0.0, 0.10, shore));
    wc *= 0.85 + 0.25 * (1.0 - 0.5 * cloud);
    let view = vec3f(0.0, 0.55, 0.835);
    let h = normalize(u.light.xyz + view);
    let spec = pow(max(dot(wn, h), 0.0), 400.0) * 1.4 * (1.0 - 0.8 * cloud);
    wc += sky * pow(1.0 - max(dot(wn, view), 0.0), 3.0) * 0.25 + sun * spec;
    let waves = sin(shore * 70.0 - t * 1.8 + fbm(p * 3.0) * 5.0) * 0.5 + 0.5;
    var foam = (1.0 - smoothstep(0.0, 0.18, shore)) * smoothstep(0.6, 0.95, waves * 0.7 + noise(wp * 0.25 + t * 0.6) * 0.5);
    foam += (1.0 - smoothstep(0.0, 0.025, shore)) * 0.9;
    foam += smoothstep(-0.7, 0.0, bank) * 0.8;
    wc = mix(wc, vec3f(0.96, 0.98, 1.0), saturate(foam) * 0.85);
    return vec4f(mix(land, wc, smoothstep(0.0, 0.012, shore)), 1.0);
}

// apps/native/batch.blood. A weathered sprite and its overlay are one
// straight-alpha source. The mill targets, in contrast, are premultiplied.
fn weathered(v: Varyings, base: vec4f, s: vec4f) -> vec4f {
    let at = v.color.rg;
    let shift = (u.day.x - 8.0) * 0.125 * (s.r * 2.0 - 1.0) * u.day.y;
    let p = at * 21.0 + v.extra.y;
    let growth = 0.67 * noise(p) + 0.33 * noise(p * 3.9);
    let age = v.extra.x;
    let moss = smoothstep(0.83 - 0.28 * age, 0.98 - 0.28 * age, growth + 0.12 * at.y);
    let stain = s.g * age * (0.08 + 0.41 * moss);
    var tint = select(vec3f(0.12, 0.08, 0.10), vec3f(1.0, 0.79, 0.52), shift > 0.0);
    var strength = abs(shift) * 0.27;
    let wear = mix(vec3f(0.23, 0.15, 0.10), vec3f(0.31, 0.39, 0.15), moss);
    tint = mix(tint, wear, stain / max(strength + stain, 0.001));
    let dusk = 0.27 * u.day.w;
    strength += stain;
    tint = mix(tint, vec3f(0.04, 0.07, 0.14), dusk / max(strength + dusk, 0.001));
    let glow = min(1.0, s.b * v.extra.z * (0.28 + 1.38 * u.day.w + 0.06 * v.extra.w));
    tint = mix(tint, vec3f(1.0, 0.68, 0.24), glow);
    let over = s.a * min(1.0, strength + dusk + glow);
    let alpha = 1.0 - (1.0 - base.a) * (1.0 - over);
    return vec4f((base.rgb * base.a * (1.0 - over) + tint * over) / max(alpha, 0.001), alpha);
}
fn straight(c: vec4f) -> vec4f { return vec4f(c.rgb / max(c.a, 0.001), c.a); }

fn layer(v: Varyings, i: f32) -> f32 {
    if any(abs(v.uv - 0.5) >= vec2f(0.499)) { return 0.0; }
    let p = vec2f((v.uv.x + floor(i * 0.25)) * 0.2, v.uv.y);
    let c = textureSampleLevel(shades, shadeSampler, v.extra.xy + p / vec2f(5, 13), 0);
    return c[u32(i) % 4u];
}

@fragment fn sheets(v: Varyings) -> @location(0) vec4f {
    // Derivatives must be taken before branching on the sheet index.
    let dx = dpdx(v.uv);
    let dy = dpdy(v.uv);
    switch v.sheet {
        case 0u: { return v.color * textureSampleGrad(models, modelSampler, v.uv, dx, dy); }
        case 1u: {
            let base = textureSampleGrad(models, modelSampler, v.uv, dx, dy);
            let surface = textureSampleGrad(surfaces, surfaceSampler, v.uv, dx, dy);
            return weathered(v, base, surface);
        }
        case 2u: { return v.color * textureSampleGrad(figures, figureSampler, v.uv, dx, dy); }
        case 3u: { return v.color * textureSampleGrad(font, fontSampler, v.uv, dx, dy); }
        case 4u: { return v.color * straight(textureSampleGrad(live, liveSampler, v.uv, dx, dy)); }
        case 5u: { return v.color * straight(textureSampleGrad(mills, millSampler, v.uv, dx, dy)); }
        default: {
            let i = floor(u.day.x);
            let shade = mix(layer(v, i), layer(v, i + 1.0), fract(u.day.x)) * u.day.y;
            return vec4f(1, 1, 1, max(shade, 0.6 * layer(v, 17.0)));
        }
    }
}
