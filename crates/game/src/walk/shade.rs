//! Project the shared building shadow atlas onto level yards and rolling ground.
use super::ground;
use crate::sunlight::{self, Light, Shade};
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Comparison, Equation};
use macroquad::prelude::*;
use sim::{Map, NodeId};

impl Shade {
    /// The portrait has a level lawn. In play, follow the actual terrain triangles
    /// outside the raised yard. Sample the sun mask further uphill on a falling slope.
    pub fn draw(
        &self,
        material: &Material,
        light: Light,
        base: Vec3,
        yaw: f32,
        yard: f32,
        land: Option<(&Map, NodeId)>,
    ) {
        gl_use_material(material);
        material.set_uniform("Day", light.phase);
        // The sign separates the flat yard from the hillside. Both pieces
        // meet at the same distance from the building in texture space.
        let extent = yard / (2. * self.half);
        let vertex = |p: Vec3, outside: bool| {
            self.vertex(light, base, yaw, p, if outside { extent } else { -extent })
        };
        let corners = [vec2(-1., -1.), vec2(1., -1.), vec2(1., 1.), vec2(-1., 1.)];
        let lift = if land.is_some() { 0.13 } else { 0. };
        self.triangles(
            &corners.map(|q| {
                vertex(
                    base + Vec2::from_angle(yaw).rotate(q * yard).extend(lift),
                    false,
                )
            }),
            &[0, 1, 2, 0, 2, 3],
        );
        if let Some((map, node)) = land {
            ground::nearby_faces(map, node, self.half, |tri| {
                self.triangles(&tri.map(|p| vertex(p + Vec3::Z * lift, true)), &[0, 1, 2]);
            });
        }
    }

    /// The shade on earth banked up round a building, given as triangles. Shades aren't depth
    /// tested: draw the land's first, then the bank over it, then this.
    pub fn draw_bank(
        &self,
        material: &Material,
        light: Light,
        base: Vec3,
        yaw: f32,
        bank: &[[Vec3; 3]],
    ) {
        gl_use_material(material);
        material.set_uniform("Day", light.phase);
        for tri in bank {
            let v = tri.map(|p| self.vertex(light, base, yaw, p, 0.));
            self.triangles(&v, &[0, 1, 2]);
        }
    }

    fn vertex(&self, light: Light, base: Vec3, yaw: f32, p: Vec3, extent: f32) -> Vertex {
        let d = p - base;
        let xy = Vec2::from_angle(-yaw).rotate(d.truncate());
        let uv = |q: Vec2| q / (2. * self.half) + 0.5;
        let mut v = Vertex::new2(p, uv(xy), WHITE);
        let cast = uv(sunlight::project(xy.extend(d.z), light.sun));
        v.normal = vec4(cast.x, cast.y, extent, 0.);
        v
    }

    fn triangles(&self, vertices: &[Vertex], indices: &[u16]) {
        unsafe {
            let gl = get_internal_gl().quad_gl;
            gl.texture(Some(&self.texture));
            gl.draw_mode(DrawMode::Triangles);
            gl.geometry(vertices, indices);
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
"#;
    let fragment = [
        fragment,
        sunlight::SAMPLE,
        r#"
varying highp vec2 uv;
varying highp vec3 projectionUV;
varying lowp float fade;
void main() {
    vec2 d = abs(uv - 0.5);
    if (max(d.x, d.y) < projectionUV.z) discard;
    float contact = layer(uv, 17.0);
    float sun = castShade(projectionUV.xy);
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
    tint *= mix(vec3(1.0), vec3(0.42, 0.55, 0.84), Day.w);
    gl_FragColor = vec4(tint, fade * alpha);
}"#,
    ]
    .concat();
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
    load_material(
        ShaderSource::Glsl {
            vertex,
            fragment: &fragment,
        },
        MaterialParams {
            uniforms: vec![UniformDesc::new("Day", UniformType::Float4)],
            pipeline_params,
            ..Default::default()
        },
    )
    .expect("building shade")
}
