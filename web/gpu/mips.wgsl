// Adapted from Anomaly Bloodshot 43c4445, src/linux/stamp/mips.wgsl.inc.
// Copyright (c) 2026 Anomaly, MIT (see LICENSE in this directory).
// One-level views of disjoint subresources. Average RGBA8 code values,
// including straight alpha or independent surface data channels, as uploaded.
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var dst: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(2) var<uniform> region: vec4u; // half-open destination rectangle

@compute @workgroup_size(8, 8)
fn mip(@builtin(global_invocation_id) id: vec3u) {
    let q = region.xy + id.xy;
    if any(q >= region.zw) { return; }
    let a = textureDimensions(src);
    let b = textureDimensions(dst);
    if all(a == b * 2u) {
        let p = vec2i(q * 2u);
        let c = textureLoad(src, p, 0) + textureLoad(src, p + vec2i(1, 0), 0)
              + textureLoad(src, p + vec2i(0, 1), 0) + textureLoad(src, p + vec2i(1, 1), 0);
        textureStore(dst, q, c * 0.25);
        return;
    }
    // A non-power-of-two footprint can straddle three source rows or
    // columns. Weight by overlap so the last row/column isn't dropped.
    let scale = vec2f(a) / vec2f(b);
    let low = vec2f(q) * scale;
    let high = vec2f(q + 1u) * scale;
    var c = vec4f(0);
    for (var y = u32(low.y); y < min(a.y, u32(ceil(high.y))); y++) {
        for (var x = u32(low.x); x < min(a.x, u32(ceil(high.x))); x++) {
            let p = vec2f(vec2u(x, y));
            let k = min(p + 1.0, high) - max(p, low);
            c += textureLoad(src, vec2u(x, y), 0) * k.x * k.y;
        }
    }
    textureStore(dst, q, c / (scale.x * scale.y));
}
