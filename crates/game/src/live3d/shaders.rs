//! The one light model every live building is baked with.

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
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    depth = gl_Position.z * 0.5 + 0.5;
    id = color0.a / 255.0;
}"#;

pub const PARTS_FRAGMENT: &str = r#"#version 100
precision highp float;
varying highp float depth;
varying highp float id;
void main() {
    float hi = floor(depth * 255.0) / 255.0;
    float lo = (depth - hi) * 255.0;
    gl_FragColor = vec4(id, hi, lo, 1.0);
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
pub const LIT_FRAGMENT: &str = r#"#version 100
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
        if (c <= 0.02) continue;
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
    return total > 0.0 ? sum / total : 1.0;
}

void main() {
    vec3 n = normalize(nrm.xyz);
    int kind = int(nrm.w + 0.5);
    float g = 1.0;
    if (kind == 1) {
        // Wood: streaks along u, a few darker knots.
        g = 0.90 + 0.14 * noise(vec3(uv.x * 0.7, uv.y * 9.0, 0.0)) + 0.05 * noise(vec3(uv * 3.0, 4.0));
    } else if (kind == 2) {
        g = 0.92 + 0.10 * noise(pos * 2.2) + 0.05 * noise(pos * 7.0);
    } else if (kind == 3) {
        // Tile: matte fired clay, broad blotches and a fine speckle of darker grit.
        g = 0.92 + 0.10 * noise(pos * 1.3) + 0.05 * noise(pos * 6.0) - 0.07 * smoothstep(0.62, 0.9, noise(pos * 16.0));
    } else if (kind == 4) {
        g = 0.97 + 0.035 * noise(pos * 0.9) + 0.03 * noise(pos * 5.0);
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
    if (kind == 6) {
        gl_FragColor = vec4(base * (1.0 + 0.4 * noise(pos * 3.0)), 1.0);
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
}"#;
