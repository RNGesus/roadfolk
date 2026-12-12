//! GLSL sources for the terrain, soft shadows and the post-processing chain.
//! All shaders are GLSL 100 so they run on every backend macroquad supports on desktop and web.

/// Shared vertex shader: passes macroquad's standard attributes through untouched.
pub const PASS_VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;

varying highp vec2 uv;
varying highp vec4 attr;
varying highp vec4 nrm;

uniform mat4 Model;
uniform mat4 Projection;

void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    uv = texcoord;
    attr = color0 / 255.0;
    nrm = normal;
}
"#;

/// Value noise / fbm helpers, prepended to the fragment shaders that need them.
const NOISE: &str = r#"
float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}
float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
float fbm(vec2 p) {
    float s = 0.0;
    float a = 0.5;
    for (int i = 0; i < 5; i++) {
        s += a * noise(p);
        p = p * 2.03 + vec2(17.1, 9.2);
        a *= 0.5;
    }
    return s;
}
"#;

/// Terrain: texcoord = ground-plane world position, color0 = (sand, rock, snow, water depth),
/// normal = (surface normal xy, height above the nearest water's level, water mask); the normal
/// points up, so its z is rebuilt. Everything else is procedural.
const TERRAIN_BODY: &str = r#"
varying highp vec2 uv;
varying highp vec4 attr;
varying highp vec4 nrm;

uniform float Time;
uniform float Zoom;

uniform vec3 Light;
const vec3 SUN = vec3(1.0, 0.95, 0.84);
const vec3 SKY = vec3(0.62, 0.72, 0.92);

void main() {
    vec2 wp = uv;
    vec2 p = wp / 32.0; // in node units
    vec3 n = vec3(nrm.xy, sqrt(max(1.0 - dot(nrm.xy, nrm.xy), 0.0)));
    // Fine detail fades out when zoomed out so it doesn't shimmer.
    float fine = clamp((Zoom - 0.6) / 1.2, 0.0, 1.0);

    float macro = fbm(p * 0.35);
    float detail = noise(wp * 0.35);
    float edge = fbm(p * 2.2) - 0.5;

    // --- Grass: patchy meadow, dry spots, blade streaks, the odd flower
    vec3 grass = mix(vec3(0.24, 0.47, 0.16), vec3(0.40, 0.60, 0.20), smoothstep(0.30, 0.72, macro));
    grass = mix(grass, vec3(0.60, 0.60, 0.30), smoothstep(0.60, 0.80, fbm(p * 0.18 + 5.0)) * 0.55);
    grass *= 1.0 + fine * (0.14 * (detail - 0.5) + 0.10 * (noise(vec2(wp.x * 1.4, wp.y * 0.4)) - 0.5));
    // Flowers: sparse round dots, clustered in the lusher patches
    vec2 cell = floor(wp / 5.0);
    float fl = hash(cell);
    vec2 jit = vec2(hash(cell + 3.1), hash(cell + 7.7)) * 0.6 + 0.2;
    float dotMask = smoothstep(0.75, 0.45, length((fract(wp / 5.0) - jit) * 5.0));
    if (fl > 0.975 - 0.02 * smoothstep(0.5, 0.7, macro) && macro > 0.45) {
        vec3 petal = fl > 0.99 ? vec3(0.98, 0.86, 0.36) : (fl > 0.982 ? vec3(0.92, 0.55, 0.75) : vec3(0.97, 0.96, 0.99));
        grass = mix(grass, petal, 0.85 * fine * dotMask);
    }

    // --- Sand: wind ripples
    vec3 sand = vec3(0.82, 0.74, 0.53);
    sand *= 1.0 + fine * (0.05 * sin(wp.x * 0.25 + wp.y * 0.12 + fbm(p * 1.5) * 6.0) + 0.08 * (detail - 0.5));

    // --- Rock: strata bands and cracks
    vec3 rock = mix(vec3(0.42, 0.39, 0.36), vec3(0.60, 0.56, 0.51), fbm(p * 1.2));
    rock *= 0.92 + 0.10 * sin(wp.y * 0.18 + fbm(p * 0.8) * 8.0);
    float crack = smoothstep(0.045, 0.0, abs(noise(wp * 0.08) - 0.5));
    rock *= 1.0 - 0.35 * crack * fine;

    // --- Snow
    vec3 snow = vec3(0.93, 0.95, 0.99) * (0.96 + 0.06 * detail);

    // The illustrated look: golden meadow broken into broad patches with short, directional
    // brush marks, and warmer rock.
    {
        float patch = smoothstep(0.28, 0.73, macro);
        float stroke = noise(vec2(wp.x * 0.37 + wp.y * 0.21, wp.y * 0.65));
        grass = mix(vec3(0.48, 0.54, 0.22), vec3(0.72, 0.70, 0.32), patch);
        grass += fine * (smoothstep(0.56, 0.76, stroke) - 0.25) * vec3(0.06, 0.055, 0.022);
        grass = mix(grass, vec3(0.98, 0.87, 0.52), dotMask * step(0.974, fl) * fine);
        rock = mix(vec3(0.49, 0.46, 0.39), vec3(0.67, 0.62, 0.51), smoothstep(0.32, 0.72, macro));
    }

    float slope = 1.0 - n.z;
    // Beaches hug the shoreline: driven by the (noisy) water mask, not a free-floating field.
    // Water is flat: where a bank rises more than a height step above the water's level, the
    // water and its beach end, so they never climb a slope up the screen.
    float bank = nrm.z - 1.0 - edge * 1.6;
    float waterN = nrm.w + edge * 0.28 - max(bank, 0.0) * 0.6;
    float sandW = max(smoothstep(0.13, 0.30, waterN), smoothstep(0.55, 0.75, attr.x + edge * 0.25)) * (1.0 - smoothstep(0.4, 0.7, attr.y));
    float rockW = smoothstep(0.40, 0.60, attr.y + edge * 0.5 + smoothstep(0.30, 0.55, slope) * 0.5);
    float snowW = smoothstep(0.40, 0.60, attr.z + edge * 0.5 - slope * 0.3);
    vec3 col = mix(grass, sand, sandW);
    col = mix(col, rock, rockW);
    col = mix(col, snow, snowW);

    // --- Lighting: sun + sky, drifting cloud shadows
    float diff = max(dot(n, Light), 0.0);
    float cloud = smoothstep(0.52, 0.78, fbm(wp * 0.0022 + Time * vec2(0.010, 0.004)));
    vec3 light = SKY * 0.55 + SUN * 0.75 * diff * (1.0 - 0.55 * cloud);

    // --- Water: the mask is interpolated between nodes, so the shoreline curves between them
    float water = waterN;
    float wet = smoothstep(0.32, 0.50, water);
    col *= 1.0 - 0.25 * wet * (1.0 - snowW); // darker damp ground at the shore
    vec3 landCol = col * light;

    if (water > 0.5) {
        float t = Time;
        vec2 q = wp * 0.055;
        vec2 e = vec2(0.15, 0.0);
        vec2 f1 = vec2(t * 0.22, t * 0.09);
        vec2 f2 = vec2(-t * 0.17, t * 0.21);
        float hx = noise(q + e.xy + f1) - noise(q - e.xy + f1) + 0.6 * (noise(q * 2.3 + e.xy + f2) - noise(q * 2.3 - e.xy + f2));
        float hy = noise(q + e.yx + f1) - noise(q - e.yx + f1) + 0.6 * (noise(q * 2.3 + e.yx + f2) - noise(q * 2.3 - e.yx + f2));
        vec3 wn = normalize(vec3(-hx * 0.55, -hy * 0.55, 1.0));

        float shore = water - 0.5;                       // 0 at the shoreline
        float depth = clamp(attr.w * 1.3 + shore * 0.8, 0.0, 1.0);
        vec3 shallow = vec3(0.22, 0.64, 0.66);
        vec3 deep = vec3(0.09, 0.28, 0.50);
        vec3 wc = mix(shallow, deep, smoothstep(0.0, 0.9, depth));
        wc = mix(sand * 0.85, wc, smoothstep(0.0, 0.10, shore)); // see the sand through the shallows
        wc *= 0.85 + 0.25 * (1.0 - 0.5 * cloud);

        vec3 view = vec3(0.0, 0.55, 0.835);
        vec3 h = normalize(Light + view);
        float spec = pow(max(dot(wn, h), 0.0), 400.0) * 1.4 * (1.0 - 0.8 * cloud);
        float sky = pow(1.0 - max(dot(wn, view), 0.0), 3.0);
        wc += SKY * sky * 0.25 + SUN * spec;

        // Foam: a crisp line at the shore and waves rolling in
        float waves = sin(shore * 70.0 - t * 1.8 + fbm(p * 3.0) * 5.0) * 0.5 + 0.5;
        float foam = smoothstep(0.18, 0.0, shore) * smoothstep(0.6, 0.95, waves * 0.7 + noise(wp * 0.25 + t * 0.6) * 0.5);
        foam += smoothstep(0.025, 0.0, shore) * 0.9;
        // Surf where a bank rises out of the water (the cut above leaves only a sliver of shore).
        foam += smoothstep(-0.7, 0.0, bank) * 0.8;
        wc = mix(wc, vec3(0.96, 0.98, 1.0), clamp(foam, 0.0, 1.0) * 0.85);

        // Soften the transition so the coast isn't aliased
        col = mix(landCol, wc, smoothstep(0.0, 0.012, shore));
    } else {
        col = landCol;
    }
    gl_FragColor = vec4(col, 1.0);
}
"#;

pub fn terrain_fragment() -> String {
    format!("#version 100\nprecision highp float;\n{NOISE}{TERRAIN_BODY}")
}

/// Shadow layer composite: blurs the white-on-transparent shadow mask and tints it.
pub const SHADOW_FRAGMENT: &str = r#"#version 100
precision mediump float;
varying highp vec2 uv;
uniform sampler2D Texture;
uniform vec2 Texel;
uniform vec4 Tint;
void main() {
    float a = 0.0;
    float w = 0.0;
    for (int x = -2; x <= 2; x++) {
        for (int y = -2; y <= 2; y++) {
            float k = 1.0 / (1.0 + float(x * x + y * y));
            a += texture2D(Texture, uv + vec2(float(x), float(y)) * Texel * 1.2).a * k;
            w += k;
        }
    }
    gl_FragColor = vec4(Tint.rgb, Tint.a * a / w);
}
"#;

/// Bloom bright-pass with a 4-tap box downsample.
pub const BRIGHT_FRAGMENT: &str = r#"#version 100
precision mediump float;
varying highp vec2 uv;
uniform sampler2D Texture;
uniform vec2 Texel;
void main() {
    vec3 c = (texture2D(Texture, uv + Texel * vec2(-1.0, -1.0)).rgb +
              texture2D(Texture, uv + Texel * vec2( 1.0, -1.0)).rgb +
              texture2D(Texture, uv + Texel * vec2(-1.0,  1.0)).rgb +
              texture2D(Texture, uv + Texel * vec2( 1.0,  1.0)).rgb) * 0.25;
    float l = max(c.r, max(c.g, c.b));
    gl_FragColor = vec4(c * smoothstep(0.78, 1.0, l), 1.0);
}
"#;

/// Separable 9-tap gaussian.
pub const BLUR_FRAGMENT: &str = r#"#version 100
precision mediump float;
varying highp vec2 uv;
uniform sampler2D Texture;
uniform vec2 Dir;
void main() {
    vec3 c = texture2D(Texture, uv).rgb * 0.2270;
    c += (texture2D(Texture, uv + Dir * 1.3846).rgb + texture2D(Texture, uv - Dir * 1.3846).rgb) * 0.3162;
    c += (texture2D(Texture, uv + Dir * 3.2308).rgb + texture2D(Texture, uv - Dir * 3.2308).rgb) * 0.0703;
    gl_FragColor = vec4(c, 1.0);
}
"#;

/// Final composite: bloom, colour grade, sun gradient, vignette.
pub const COMPOSITE_FRAGMENT: &str = r#"#version 100
precision mediump float;
varying highp vec2 uv;
uniform sampler2D Texture;
uniform sampler2D Bloom;
uniform vec2 Aspect;
uniform vec4 Day;
void main() {
    vec3 c = texture2D(Texture, uv).rgb;
    c += texture2D(Bloom, uv).rgb * 0.45;

    // Warm light falling in from the top-left, cooler bottom-right
    vec2 sv = vec2(mix(uv.x, 1.0 - uv.x, smoothstep(8.0, 14.0, Day.x)), 1.0 - uv.y);
    float sunward = clamp(1.0 - (sv.x + (1.0 - sv.y)) * 0.5, 0.0, 1.0);
    c *= mix(vec3(0.96, 0.98, 1.04), vec3(1.07, 1.03, 0.95), sunward);

    // Split toning: cool shadows, warm highlights; a little extra saturation and contrast
    float l = dot(c, vec3(0.299, 0.587, 0.114));
    c = mix(c, c * vec3(0.90, 0.97, 1.10), smoothstep(0.45, 0.0, l) * 0.6);
    c = mix(c, c * vec3(1.05, 1.00, 0.93), smoothstep(0.55, 1.0, l) * 0.5);
    c = mix(vec3(l), c, 1.12);
    c = (c - 0.5) * 1.05 + 0.5;

    c *= mix(vec3(1.0), vec3(1.08, 0.87, 0.68), Day.z);
    // Keep windows and furnaces luminous in the cool evening grade.
    float lit = smoothstep(0.94, 1.12, c.r) * smoothstep(0.26, 0.46, c.g - c.b);
    c *= mix(vec3(1.0), vec3(0.48, 0.61, 0.92), Day.w * (1.0 - 0.84 * lit));
    // Vignette
    vec2 d = (uv - 0.5) * Aspect;
    c *= mix(0.70, 1.0, smoothstep(0.95, 0.30, length(d)));
    gl_FragColor = vec4(c, 1.0);
}
"#;

pub fn surface_fragment() -> String {
    ["#version 100\nprecision highp float;\n", NOISE, r#"
uniform sampler2D Texture;
uniform vec4 Condition, Day;
varying highp vec2 uv;
void main() {
    vec4 s = texture2D(Texture, uv);
    float shift = (Day.x - 8.0) * 0.125 * (s.r * 2.0 - 1.0) * Day.y;
    vec2 p = uv * 21.0 + Condition.y;
    float patch = 0.67 * noise(p) + 0.33 * noise(p * 3.9);
    float age = Condition.x;
    float moss = smoothstep(0.83 - 0.28 * age, 0.98 - 0.28 * age, patch + 0.12 * uv.y);
    float stain = s.g * age * (0.08 + 0.41 * moss);
    vec3 tint = shift > 0.0 ? vec3(1.0, 0.79, 0.52) : vec3(0.12, 0.08, 0.10);
    float strength = abs(shift) * 0.27;
    vec3 wear = mix(vec3(0.23, 0.15, 0.10), vec3(0.31, 0.39, 0.15), moss);
    tint = mix(tint, wear, stain / max(strength + stain, 0.001));
    // Cool the baked highlights before grading. Fire and lamps have no
    // surface overlay, and occupied windows replace this layer below.
    float dusk = 0.27 * Day.w;
    strength += stain;
    tint = mix(tint, vec3(0.04, 0.07, 0.14), dusk / max(strength + dusk, 0.001));
    float glow = min(1.0, s.b * Condition.z * (0.28 + 1.38 * Day.w + 0.06 * Condition.w));
    gl_FragColor = vec4(mix(tint, vec3(1.0, 0.68, 0.24), glow), s.a * min(1.0, strength + dusk + glow));
}"#].concat()
}
