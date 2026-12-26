// pkg/bake/shaders.blood PARTS_VERTEX, PARTS_FRAGMENT. This offscreen pass
// feeds GL-order raw bytes to Blood; it is NOT the screen transform.
struct Matrices {
    projection: mat4x4f,
    model: mat4x4f,
}
@group(0) @binding(0) var<uniform> matrices: Matrices;

struct Part {
    @builtin(position) clip: vec4f,
    @location(0) depth: f32,
    @location(1) id: f32,
    @location(2) code: f32,
}

fn encode(p: vec4f, id: u32, normal: vec4f) -> Part {
    let clip = vec4f(p.x, -p.y, (p.z + p.w) * 0.5, p.w);
    var grain = clamp(normal.w, 0.0, 8.0);
    if normal.w == 24.0 { grain = 9.0; }
    if normal.w == 25.0 { grain = 2.0; }
    let side = clamp((normal.y - normal.x) * 2.0 + 2.0, 0.0, 4.0);
    let code = select(200.0 + grain * 5.0 + side, 128.0, normal.w == 9.0);
    return Part(clip, p.z * 0.5 + 0.5, f32(id) / 255.0, code);
}

@vertex fn parts(@location(0) position: vec3f, @location(2) color: vec4u,
                 @location(3) normal: vec4f) -> Part {
    return encode(matrices.projection * matrices.model * vec4f(position, 1), color.a, normal);
}

@fragment fn pack(p: Part) -> @location(0) vec4f {
    let hi = floor(p.depth * 255.0) / 255.0;
    return vec4f(p.id, hi, (p.depth - hi) * 255.0, floor(p.code + 0.5) / 255.0);
}

// State fixtures only. Draw near first, then a different part behind it.
@vertex fn triangle(@builtin(vertex_index) i: u32) -> Part {
    let xy = array(vec2f(-1, -1), vec2f(1, -1), vec2f(0, 1))[i % 3u];
    let near = i % 6u < 3u;
    let grain = array(9.0, 2.0, 24.0)[i / 6u];
    return encode(vec4f(xy, select(0.5, -0.5, near), 1), select(255u, 177u, near), vec4f(0, 1, 0, grain));
}

@fragment fn shadow(p: Part) -> @location(0) vec4f {
    return vec4f(0.2, 0.4, 0.6, 0.8);
}
