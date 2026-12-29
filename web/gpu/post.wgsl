// pkg/bake/post.blood. Work in bytes: Blood truncates between operations.
struct Job {
    size: vec2i,
    origin: vec2i, // first interior pixel on the sheet
    extent: f32,
    fine: u32,
    weather: u32,
}
@group(0) @binding(0) var<uniform> job: Job;
@group(0) @binding(1) var lit: texture_2d<f32>;
@group(0) @binding(2) var parts: texture_2d<f32>;
@group(0) @binding(3) var<storage, read_write> reduced: array<u32>;
@group(0) @binding(4) var colour: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(5) var surface: texture_storage_2d<rgba8unorm, write>;
const ink = vec3f(52, 30, 20);

fn id(p: vec2i) -> vec4u { return vec4u(round(textureLoad(parts, p, 0) * 255.0)); }
fn depth(t: vec4u) -> f32 { return (f32(t.g) + f32(t.b) / 255.0) / 255.0 * job.extent; }
fn inked(p: vec2i) -> vec4u {
    let c = vec4u(round(textureLoad(lit, p, 0) * 255.0));
    let a = id(p);
    if a.a < 200u { return c; }
    let d = depth(a);
    var weight = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let q = p + vec2i(x, y);
            if any(q < vec2i(0)) || any(q >= job.size * 2) { continue; }
            let b = id(q);
            if b.a == 0u || b.r == a.r { continue; }
            let close = abs(x) <= 1 && abs(y) <= 1;
            let nd = depth(b);
            if nd < d - 0.35 { weight = max(weight, select(0.5, 0.78, close)); }
            else if close && abs(d - nd) <= 0.35 { weight = max(weight, 0.42); }
        }
    }
    let k = weight * select(1.0, 0.45, job.fine != 0u);
    return vec4u(vec3u(vec3f(c.rgb) * (1.0 - k) + ink * (f32(c.a) / 255.0) * k), c.a);
}

fn index(p: vec2i) -> i32 { return p.y * job.size.x + p.x; }
fn upper(p: vec2i) -> vec2i { return vec2i(p.x * 2, (job.size.y - p.y) * 2 - 1); }
@compute @workgroup_size(8, 8) fn reduce(@builtin(global_invocation_id) tid: vec3u) {
    let p = vec2i(tid.xy);
    if any(p >= job.size) { return; }
    let q = upper(p);
    let sum = inked(q) + inked(q + vec2i(1,0)) + inked(q + vec2i(0,-1)) + inked(q + vec2i(1,-1));
    var c = vec4u(0);
    if sum.a >= 4u { c = vec4u(min(sum.rgb * 255u / sum.a, vec3u(255)), sum.a / 4u); }
    reduced[index(p)] = pack4xU8(c);
}

fn material(code: u32) -> vec4u {
    if code < 200u { return vec4u(0); }
    let v = code - 200u;
    let grain = v / 5u;
    var green = 0u;
    if grain == 2u || grain == 3u { green = 255u; }
    if grain == 1u || grain == 4u { green = 110u; }
    return vec4u(v % 5u * 63u, green, select(0u, 255u, grain == 9u), select(255u, 0u, grain == 6u));
}

fn finishPixel(p: vec2i, q: vec2i) -> vec4u {
    let c = unpack4xU8(reduced[index(p)]);
    if c.a < 40u { return c; }
    var rgb = vec3f(c.rgb);
    var inside = all(p > vec2i(0)) && all(p < job.size - 1);
    if inside {
        var sum = vec3f(0);
        var n = 0.0;
        let offsets = array<i32, 4>(-1, 1, -job.size.x, job.size.x);
        for (var i = 0; i < 4; i++) {
            let t = unpack4xU8(reduced[index(p) + offsets[i]]);
            if t.a < 110u { inside = false; }
            if t.a >= 250u { sum += vec3f(t.rgb); n += 1.0; }
        }
        if c.a >= 250u && n > 0.0 {
            rgb = trunc(clamp(rgb + 0.45 * (rgb - sum / n), vec3f(0), vec3f(255)));
        }
    }
    if !inside {
        let tags = vec4u(id(q).a, id(q + vec2i(1,0)).a, id(q + vec2i(0,-1)).a, id(q + vec2i(1,-1)).a);
        let leaf = any((tags > vec4u(0)) & (tags < vec4u(200)));
        let k = select(0.7, 0.3, job.fine != 0u) * select(1.0, 0.3, leaf);
        rgb = rgb * (1.0 - k) + ink * k;
    }
    return vec4u(vec3u(rgb), c.a);
}

// Include the same eight replicated edge pixels as native.pad, without racing adjacent writes.
@compute @workgroup_size(8, 8) fn file(@builtin(global_invocation_id) tid: vec3u) {
    let offset = vec2i(tid.xy) - 8;
    if any(offset >= job.size + 8) { return; }
    let p = clamp(offset, vec2i(0), job.size - 1);
    let q = upper(p);
    textureStore(colour, job.origin + offset, vec4f(finishPixel(p, q)) / 255.0);
    if job.weather != 0u { textureStore(surface, job.origin + offset, vec4f(material(id(q).a)) / 255.0); }
}

// The still mill is rendered upside down and premultiplied. Only the four
// coordinates go back to Blood. Store inverse minima so zero initialises all.
@group(0) @binding(6) var<storage, read_write> bounds: array<atomic<u32>, 4>;

@compute @workgroup_size(8, 8)
fn crop(@builtin(global_invocation_id) id: vec3u) {
    let dim = textureDimensions(lit);
    if any(id.xy >= dim) { return; }
    if textureLoad(lit, vec2u(id.x, dim.y - 1u - id.y), 0).a < 8.0 / 255.0 { return; }
    atomicMax(&bounds[0], dim.x - id.x);
    atomicMax(&bounds[1], dim.y - id.y);
    atomicMax(&bounds[2], id.x + 1u);
    atomicMax(&bounds[3], id.y + 1u);
}

@compute @workgroup_size(8, 8)
fn photograph(@builtin(global_invocation_id) id: vec3u) {
    let offset = vec2i(id.xy) - 8;
    if any(offset >= job.size + 8) { return; }
    let p = job.origin + clamp(offset, vec2i(0), job.size - 1);
    let at = vec2i(p.x, i32(textureDimensions(lit).y) - 1 - p.y);
    let c = vec4u(round(textureLoad(lit, at, 0) * 255.0));
    let rgb = min(vec3u(255), c.rgb * 255u / max(c.a, 1u));
    let straight = vec4u(select(vec3u(0), rgb, c.a > 0u), c.a);
    textureStore(colour, id.xy, vec4f(straight) / 255.0);
}

// stonework.blood uses one bit per texel at alpha >= 128, in top-down
// interior order. Write whole words so neighbouring pixels never race.
@group(0) @binding(7) var<storage, read_write> bits: array<u32>;
@compute @workgroup_size(64)
fn mask(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(lit) - 16u;
    let n = size.x * size.y;
    if id.x * 32u >= n { return; }
    var word = 0u;
    for (var i = 0u; i < 32u; i++) {
        let j = id.x * 32u + i;
        if j >= n { break; }
        let p = vec2u(j % size.x, j / size.x) + 8u;
        if textureLoad(lit, p, 0).a >= 0.5 { word |= 1u << i; }
    }
    bits[id.x] = word;
}
