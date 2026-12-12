//! A pair of soft footprints, cached once with each walk building. The near-ground
//! geometry gives contact shade even on the sunny side. The whole silhouette casts
//! away from the sun, including the overhangs of open sheds.
use super::ground;
use crate::live3d::{Geo, SUN};
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Comparison, Equation};
use macroquad::prelude::*;
use sim::{Map, NodeId};

const SIDE: usize = 192;
const MARGIN: f32 = 2.0;

pub(super) struct Shade {
    texture: Texture2D,
    half: f32,
}

fn project(p: Vec3) -> Vec2 {
    p.truncate() - SUN.truncate() * (p.z / SUN.z)
}

fn mask(geo: &Geo) -> (f32, Vec<u8>) {
    let half = geo.vertices.iter().map(|v| project(v.position).abs().max(v.position.truncate().abs()).max_element()).fold(0., f32::max) + MARGIN;
    let scale = SIDE as f32 / (2. * half);
    let mut contact = vec![0.; SIDE * SIDE];
    let mut cast = vec![0.; SIDE * SIDE];
    for tri in geo.indices.as_chunks::<3>().0 {
        let p = [0, 1, 2].map(|i| geo.vertices[tri[i] as usize].position);
        let pixel = |q: Vec2| (q + half) * scale;
        if p.iter().all(|v| v.z <= 1.25) {
            fill(&mut contact, p.map(|v| pixel(v.truncate())));
        }
        fill(&mut cast, p.map(|v| pixel(project(v))));
    }
    blur(&mut contact, (scale * 0.38).round() as usize);
    blur(&mut cast, (scale * 0.22).round() as usize);
    let mut pixels = Vec::with_capacity(SIDE * SIDE * 4);
    for (a, b) in contact.into_iter().zip(cast) {
        pixels.extend([(a * 255.) as u8, (b * 255.) as u8, 0, 255]);
    }
    (half, pixels)
}

// Scanline union, so overlapping roof tiles never darken the shadow twice.
fn fill(buffer: &mut [f32], [a, b, c]: [Vec2; 3]) {
    let row = |y: f32| (y + 0.5).floor() as usize;
    for y in row(a.y.min(b.y).min(c.y))..row(a.y.max(b.y).max(c.y)) {
        let mid = y as f32 + 0.5;
        let (mut lo, mut hi) = (SIDE as f32, 0.0f32);
        for (u, v) in [(a, b), (b, c), (c, a)] {
            if (u.y < mid) != (v.y < mid) {
                let x = u.x + (mid - u.y) * (v.x - u.x) / (v.y - u.y);
                lo = lo.min(x);
                hi = hi.max(x);
            }
        }
        if lo < hi {
            buffer[y * SIDE + row(lo)..y * SIDE + row(hi)].fill(1.);
        }
    }
}

// Two separable box passes approximate a soft penumbra. Transpose on each pass.
fn blur(buffer: &mut [f32], radius: usize) {
    let radius = radius.max(1);
    let mut temp = vec![0.; buffer.len()];
    for _ in 0..4 {
        for (y, row) in buffer.as_chunks::<SIDE>().0.iter().enumerate() {
            let mut sum = row[..radius].iter().sum::<f32>();
            for x in 0..SIDE {
                if x + radius < SIDE {
                    sum += row[x + radius];
                }
                if x > radius {
                    sum -= row[x - radius - 1];
                }
                temp[x * SIDE + y] = sum / (2 * radius + 1) as f32;
            }
        }
        buffer.copy_from_slice(&temp);
    }
}

impl Shade {
    pub fn new(geo: &Geo) -> Self {
        let (half, pixels) = mask(geo);
        let texture = Texture2D::from_rgba8(SIDE as u16, SIDE as u16, &pixels);
        texture.set_filter(FilterMode::Linear);
        Self { texture, half }
    }

    /// The portrait has a level lawn. In play, follow the actual terrain triangles
    /// outside the raised yard. Sample the sun mask further uphill on a falling slope.
    pub fn draw(&self, material: &Material, base: Vec3, yaw: f32, yard: f32, land: Option<(&Map, NodeId)>) {
        gl_use_material(material);
        let inverse = Vec2::from_angle(-yaw);
        let vertex = |p: Vec3, outside: bool| {
            let d = p - base;
            let xy = inverse.rotate(d.truncate());
            let uv = |q: Vec2| q / (2. * self.half) + 0.5;
            let mut v = Vertex::new2(p, uv(xy), WHITE);
            let cast = uv(project(xy.extend(d.z)));
            // The sign separates the flat yard from the hillside. Both pieces
            // meet at the same distance from the building in texture space.
            let extent = yard / (2. * self.half);
            v.normal = vec4(cast.x, cast.y, if outside { extent } else { -extent }, 0.);
            v
        };
        let draw = |vertices: &[Vertex], indices: &[u16]| unsafe {
            let gl = get_internal_gl().quad_gl;
            gl.texture(Some(&self.texture));
            gl.draw_mode(DrawMode::Triangles);
            gl.geometry(vertices, indices);
        };
        let corners = [vec2(-1., -1.), vec2(1., -1.), vec2(1., 1.), vec2(-1., 1.)];
        let lift = if land.is_some() { 0.13 } else { 0. };
        draw(&corners.map(|q| vertex(base + Vec2::from_angle(yaw).rotate(q * yard).extend(lift), false)), &[0, 1, 2, 0, 2, 3]);
        if let Some((map, node)) = land {
            ground::nearby_faces(map, node, self.half, |tri| {
                draw(&tri.map(|p| vertex(p + Vec3::Z * lift, true)), &[0, 1, 2]);
            });
        }
    }
}

pub(super) fn material() -> Material {
    let vertex = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 normal;
uniform mat4 Projection, Model;
varying highp vec2 uv;
varying highp vec3 projectionUV;
varying lowp float fade;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    uv = texcoord;
    projectionUV = normal.xyz;
    fade = 1.0 - smoothstep(65.0, 155.0, gl_Position.w);
}"#;
    let fragment = r#"#version 100
precision highp float;
uniform sampler2D Texture;
varying highp vec2 uv;
varying highp vec3 projectionUV;
varying lowp float fade;
void main() {
    vec2 d = abs(uv - 0.5);
    if (max(d.x, d.y) < projectionUV.z) discard;
    float contact = texture2D(Texture, uv).r;
    float sun = texture2D(Texture, projectionUV.xy).g;
    float shade = 0.50 * contact + 0.34 * sun;
    // Wear the grass down around walls and props. Fade into the original
    // terrain rather than cutting a regular polygon out of the meadow.
    float earth = 0.0;
    if (projectionUV.z < 0.0) {
        vec2 q = (uv - 0.5) / -projectionUV.z;
        float rim = length(q) + 0.046 * sin(q.x * 17.0 + q.y * 5.0) + 0.036 * sin(q.y * 21.0);
        earth = 0.70 * (1.0 - smoothstep(0.45, 0.98, rim));
    }
    float alpha = shade + (1.0 - shade) * earth;
    vec3 tint = mix(vec3(0.63, 0.50, 0.31), vec3(0.115, 0.073, 0.085), shade / max(alpha, 0.001));
    gl_FragColor = vec4(tint, fade * alpha);
}"#;
    let pipeline_params = PipelineParams {
        depth_test: Comparison::LessOrEqual,
        depth_write: false,
        color_blend: Some(BlendState::new(
            Equation::Add,
            BlendFactor::Value(BlendValue::SourceAlpha),
            BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
        )),
        ..Default::default()
    };
    load_material(ShaderSource::Glsl { vertex, fragment }, MaterialParams { pipeline_params, ..Default::default() }).expect("building shade")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live3d::{kit, Mat};

    #[test]
    fn low_stones_touch_ground_and_a_high_canopy_casts_only_down_sun() {
        let mut geo = Geo::default();
        kit::block(&mut geo, Mat::Rock, 1., vec3(-1., -1., 0.), vec3(1., 1., 0.6), 0.);
        kit::block(&mut geo, Mat::Tile, 1., vec3(-1., -1., 8.), vec3(1., 1., 8.3), 0.);
        let (half, pixels) = mask(&geo);
        let sample = |at: Vec2| {
            let p = ((at / (half * 2.) + 0.5) * SIDE as f32).as_uvec2();
            let i = (p.y as usize * SIDE + p.x as usize) * 4;
            (pixels[i], pixels[i + 1])
        };
        let away = project(Vec3::Z * 8.);
        assert_eq!(sample(Vec2::ZERO), (255, 255));
        assert_eq!(sample(away), (0, 255));
        assert_eq!(sample(-away), (0, 0));
        assert!((1..255).contains(&sample(Vec2::X).0));
    }
}
