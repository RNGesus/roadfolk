// The fullscreen passes from pkg/scene/shaders.blood.
struct Params {
    projection: mat4x4f,
    step: vec2f, // Texel, Dir, or Aspect
    y: f32,
    color: vec4f, // Tint or Day
}
@group(0) @binding(0) var<uniform> u: Params;
@group(0) @binding(1) var image: texture_2d<f32>;
@group(0) @binding(2) var linear: sampler;
@group(0) @binding(3) var bloom: texture_2d<f32>;
@group(0) @binding(4) var glow: sampler;

struct Quad {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}
@vertex fn cover(@location(0) p: vec3f, @location(1) uv: vec2f) -> Quad {
    let q = u.projection * vec4f(p, 1);
    return Quad(vec4f(q.x, u.y * q.y, 0.5, 1), uv);
}
fn read(uv: vec2f) -> vec4f { return textureSampleLevel(image, linear, uv, 0); }
@fragment fn plain(v: Quad) -> @location(0) vec4f { return read(v.uv); }

@fragment fn shadow(v: Quad) -> @location(0) vec4f {
    var a = 0.0;
    var w = 0.0;
    for (var x = -2; x <= 2; x++) {
        for (var y = -2; y <= 2; y++) {
            let k = 1.0 / (1.0 + f32(x * x + y * y));
            a += read(v.uv + vec2f(f32(x), f32(y)) * u.step * 1.2).a * k;
            w += k;
        }
    }
    return vec4f(u.color.rgb, u.color.a * a / w);
}
@fragment fn extract(v: Quad) -> @location(0) vec4f {
    let c = (read(v.uv + u.step * vec2f(-1, -1)).rgb +
             read(v.uv + u.step * vec2f( 1, -1)).rgb +
             read(v.uv + u.step * vec2f(-1,  1)).rgb +
             read(v.uv + u.step * vec2f( 1,  1)).rgb) * 0.25;
    let l = max(c.r, max(c.g, c.b));
    return vec4f(c * smoothstep(0.78, 1.0, l), 1);
}
@fragment fn blur(v: Quad) -> @location(0) vec4f {
    var c = read(v.uv).rgb * 0.2270;
    c += (read(v.uv + u.step * 1.3846).rgb + read(v.uv - u.step * 1.3846).rgb) * 0.3162;
    c += (read(v.uv + u.step * 3.2308).rgb + read(v.uv - u.step * 3.2308).rgb) * 0.0703;
    return vec4f(c, 1);
}
@fragment fn composite(v: Quad) -> @location(0) vec4f {
    let day = u.color;
    var c = read(v.uv).rgb + textureSampleLevel(bloom, glow, v.uv, 0).rgb * 0.45;
    let sv = vec2f(mix(v.uv.x, 1.0 - v.uv.x, smoothstep(8.0, 14.0, day.x)), 1.0 - v.uv.y);
    let sunward = saturate(1.0 - (sv.x + (1.0 - sv.y)) * 0.5);
    c *= mix(vec3f(0.96, 0.98, 1.04), vec3f(1.07, 1.03, 0.95), sunward);
    let l = dot(c, vec3f(0.299, 0.587, 0.114));
    c = mix(c, c * vec3f(0.90, 0.97, 1.10), (1.0 - smoothstep(0.0, 0.45, l)) * 0.6);
    c = mix(c, c * vec3f(1.05, 1.00, 0.93), smoothstep(0.55, 1.0, l) * 0.5);
    c = mix(vec3f(l), c, 1.12);
    c = (c - 0.5) * 1.05 + 0.5;
    c *= mix(vec3f(1), vec3f(1.08, 0.87, 0.68), day.z);
    let lit = smoothstep(0.94, 1.12, c.r) * smoothstep(0.26, 0.46, c.g - c.b);
    c *= mix(vec3f(1), vec3f(0.48, 0.61, 0.92), day.w * (1.0 - 0.84 * lit));
    let d = (v.uv - 0.5) * u.step;
    c *= mix(0.70, 1.0, 1.0 - smoothstep(0.30, 0.95, length(d)));
    return vec4f(c, 1);
}
