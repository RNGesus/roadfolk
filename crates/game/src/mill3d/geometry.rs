//! The map windmill’s immutable geometry, depth-tested lighting and projected ground shadow.
use crate::{live3d::mill, mesh_buffer::MeshBuffer, sunlight::Light, walk::BuildingLightTrace};
use macroquad::miniquad::{
    self as mq, BlendFactor, BlendState, BlendValue, BufferLayout, CullFace, Equation, PassAction,
    ShaderMeta, UniformBlockLayout, UniformsSource, VertexAttribute, VertexFormat,
};
use macroquad::prelude::*;

// Project toward the sun onto the turning rotor. Evaluating in tower space keeps
// the soft sail shadow attached to the masonry and projecting eaves at every zoom.
const TOWER_VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec4 Day;
varying highp vec3 local;
varying highp vec2 uv;
varying lowp vec3 albedo;
varying highp vec4 nrm;
varying lowp vec2 exposure;
void main() {
    local = position;
    uv = texcoord;
    albedo = color0.rgb / 255.0;
    // The light trace packs the material under the 17 directional sun visibility bits.
    nrm = vec4(normal.xyz, mod(normal.w, 32.0));
    float bits = floor(normal.w / 32.0);
    float pair = floor(bits / exp2(floor(Day.x)));
    exposure = vec2(color0.a / 255.0, mix(mod(pair, 2.0), mod(floor(pair * 0.5), 2.0), fract(Day.x)));
    gl_Position = Projection * Model * vec4(position, 1.0);
}"#;

const TOWER_FRAGMENT: &str = concat!(
    r#"#version 100
precision highp float;
varying highp vec3 local;
varying highp vec2 uv;
varying lowp vec3 albedo;
varying highp vec4 nrm;
varying lowp vec2 exposure;
uniform vec3 Hub;
uniform vec2 Turn;
uniform vec3 Sun;
uniform vec4 Day;
uniform vec4 Condition;
uniform vec4 Walls;
uniform float Mode;
uniform sampler2D Texture;
"#,
    crate::live3d::paint_noise!(),
    crate::live3d::finish!(),
    r#"
void main() {
    if (Mode > 0.5) {
        vec4 paint = texture2D(Texture, uv);
        if (Mode > 1.5) {
            gl_FragColor = vec4(1.0, 1.0, 1.0, paint.a);
        } else {
            // Keep the painted linen and oiled wood readable after sunset.
            vec3 tint = mix(vec3(1.0), vec3(0.65, 0.73, 0.89), Day.w);
            gl_FragColor = vec4(albedo * paint.rgb * tint, paint.a);
        }
        return;
    }
    int kind = int(nrm.w + 0.5);
    if (kind == 24) {
        // A timber lining receives its light from the occupied room.
        float flame = (0.93 + 0.07 * Condition.w + 0.06 * noise(local * 2.3)) * (0.48 + albedo.r);
        vec3 lamplight = vec3(1.0, 0.61, 0.25) * (0.43 + 0.72 * Day.w) * flame;
        gl_FragColor = vec4(mix(albedo * 0.50, lamplight, Condition.z), 1.0);
        return;
    }

    // Trace from the wall toward the sun and into the rotating sail plane.
    float gap = Hub.x + 0.45 - local.x;
    vec2 hit = local.yz - Hub.yz + gap * Sun.yz / max(Sun.x, 0.05);
    vec2 arm = vec2(dot(hit, Turn), dot(hit, vec2(-Turn.y, Turn.x)));
    float cloth = 0.0;
    for (int i = 0; i < 4; ++i) {
        vec2 d = abs(arm - vec2(7.175, 1.7)) - vec2(4.175, 1.45);
        cloth = max(cloth, 1.0 - smoothstep(-0.18, 0.36, max(d.x, d.y)));
        arm = vec2(arm.y, -arm.x);
    }
    float shade = cloth * step(0.0, gap) * smoothstep(0.0, 0.15, Sun.x);

    vec3 n = normalize(nrm.xyz);
    // The recess behind the jamb only sees light through the window opening.
    // Dampen the shelf and books there without dimming the shutters or sill.
    float wall = mix(Walls.x, Walls.y, step(Walls.z, local.z));
    float depth = wall - max(abs(local.x), abs(local.y));
    float recess = smoothstep(0.65, 1.35, depth) * step(local.z, Walls.w);
    float sun = max(dot(n, Sun), 0.0) * Day.y * mix(0.18, 1.0, exposure.y) * (1.0 - 0.75 * shade);
    sun *= 1.0 - 0.85 * recess;
    float up = 0.5 + 0.5 * n.z;
    vec3 fill = mix(vec3(0.58, 0.50, 0.50), vec3(0.68, 0.68, 0.74), up);
    fill *= mix(vec3(0.22, 0.17, 0.15), vec3(1.0), exposure.x);
    fill *= 1.0 - 0.48 * recess;
    // Ambient light keeps a gentle distinction between the two map-facing walls after sunset.
    fill *= 1.0 + Day.w * 0.11 * (n.x - n.y);
    vec3 light = fill + vec3(0.72, 0.64, 0.50) * sun * mix(0.55, 1.0, exposure.x);
    float contact = mix(0.82, 1.0, smoothstep(0.0, 1.4, local.z));
    float grain = 1.0;
    if (kind == 1) {
        grain = (0.90 + 0.14 * noise(vec3(uv.x * 0.7, uv.y * 9.0, 0.0)) + 0.05 * noise(vec3(uv * 3.0, 4.0))) * grime(local);
    } else if (kind == 2) {
        grain = (0.92 + 0.10 * noise(local * 2.2) + 0.05 * noise(local * 7.0)) * grime(local);
    } else if (kind == 3 || kind == 4) {
        grain = finish(kind, local);
    } else if (kind == 5) {
        grain = 0.94 + 0.08 * noise(local * 1.6) + 0.04 * noise(vec3(uv * 14.0, 1.0));
    }
    float damp = 1.0 - smoothstep(0.0, 5.0, local.z + 0.6 * sin(local.x * 2.0 + local.y));
    vec3 age = mix(vec3(1.0), vec3(0.62, 0.75, 0.51), Condition.x * (0.2 + 0.8 * damp));
    vec3 color = albedo * grain * light * contact * age;
    float luminance = dot(color, vec3(0.299, 0.587, 0.114));
    color = mix(vec3(luminance), color, mix(1.12 + 0.25 * (1.0 - sun), 0.55, recess));
    // Keep detail where noon light catches the limestone. The map grades and blooms afterward.
    vec3 high = max(color - 0.68, vec3(0.0));
    color = min(color, vec3(0.68)) + high / (1.0 + 2.8 * high);
    gl_FragColor = vec4(color, 1.0);
}"#
);

// Miniquad packs GL uniforms in declaration order.
#[derive(Default)]
#[repr(C)]
struct Uniforms {
    projection: [f32; 16],
    model: [f32; 16],
    hub: [f32; 3],
    turn: [f32; 2],
    sun: [f32; 3],
    day: [f32; 4],
    condition: [f32; 4],
    walls: [f32; 4],
    mode: f32,
}

pub(super) struct MillGeometry {
    tower: MeshBuffer,
    rotor: [MeshBuffer; 2],
    white: mq::TextureId,
    shader: mq::ShaderId,
    surface: mq::Pipeline,
    sails: mq::Pipeline,
    shadow: mq::Pipeline,
}

impl MillGeometry {
    pub fn new() -> Self {
        let mut geo = mill::model().geo;
        let mut trace = BuildingLightTrace::building(&geo);
        while !trace.step(&mut geo) {}
        // The kit also draws two-sided meshes. Orient this copy to its authored
        // normals so back-face culling keeps the visible sides of the pantiles.
        for triangle in geo.indices.as_chunks_mut::<3>().0 {
            let [a, b, c] = triangle.map(|index| geo.vertices[index as usize]);
            let normal = a.normal.truncate() + b.normal.truncate() + c.normal.truncate();
            if (b.position - a.position)
                .cross(c.position - a.position)
                .dot(normal)
                < 0.0
            {
                triangle.swap(1, 2);
            }
        }
        let tower = MeshBuffer::from_geo(&geo);
        let rotor = [mill::rotor(), mill::sailcloth()].map(MeshBuffer::from_mesh);
        let ctx = unsafe { get_internal_gl() }.quad_context;
        let uniforms = [
            ("Projection", UniformType::Mat4),
            ("Model", UniformType::Mat4),
            ("Hub", UniformType::Float3),
            ("Turn", UniformType::Float2),
            ("Sun", UniformType::Float3),
            ("Day", UniformType::Float4),
            ("Condition", UniformType::Float4),
            ("Walls", UniformType::Float4),
            ("Mode", UniformType::Float1),
        ]
        .into_iter()
        .map(|(name, ty)| UniformDesc::new(name, ty))
        .collect();
        let shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: TOWER_VERTEX,
                    fragment: TOWER_FRAGMENT,
                },
                ShaderMeta {
                    uniforms: UniformBlockLayout { uniforms },
                    images: vec!["Texture".into()],
                },
            )
            .expect("map mill tower shader");
        let layout = [BufferLayout::default()];
        let attributes = [
            VertexAttribute::new("position", VertexFormat::Float3),
            VertexAttribute::new("texcoord", VertexFormat::Float2),
            VertexAttribute::new("color0", VertexFormat::Byte4),
            VertexAttribute::new("normal", VertexFormat::Float4),
        ];
        let surface = ctx.new_pipeline(
            &layout,
            &attributes,
            shader,
            PipelineParams {
                cull_face: CullFace::Back,
                depth_test: Comparison::LessOrEqual,
                depth_write: true,
                ..Default::default()
            },
        );
        let blend = Some(BlendState::new(
            Equation::Add,
            BlendFactor::Value(BlendValue::SourceAlpha),
            BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
        ));
        let sails = ctx.new_pipeline(
            &layout,
            &attributes,
            shader,
            PipelineParams {
                depth_test: Comparison::LessOrEqual,
                depth_write: true,
                color_blend: blend,
                ..Default::default()
            },
        );
        // Both sides contribute to the flattened ground silhouette.
        let shadow = ctx.new_pipeline(
            &layout,
            &attributes,
            shader,
            PipelineParams {
                color_blend: blend,
                ..Default::default()
            },
        );
        let white = ctx.new_texture_from_rgba8(1, 1, &[255; 4]);
        Self {
            tower,
            rotor,
            white,
            shader,
            surface,
            sails,
            shadow,
        }
    }

    pub fn draw(&self, angle: f32, light: Light, condition: Vec4) {
        self.pass(
            angle,
            PassAction::clear_color(0., 0., 0., 0.),
            Uniforms {
                model: Mat4::IDENTITY.to_cols_array(),
                hub: mill::HUB.to_array(),
                turn: [angle.cos(), angle.sin()],
                sun: light.sun.to_array(),
                day: light.phase.to_array(),
                condition: condition.to_array(),
                walls: mill::WALL_ENVELOPE.to_array(),
                ..Default::default()
            },
        );
    }

    pub fn shadow(&self, matrix: Mat4, angle: f32) {
        self.pass(
            angle,
            PassAction::Nothing,
            Uniforms {
                model: matrix.to_cols_array(),
                mode: 2.,
                ..Default::default()
            },
        );
    }

    fn pass(&self, angle: f32, action: PassAction, mut uniforms: Uniforms) {
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        uniforms.projection = gl.quad_gl.get_projection_matrix().to_cols_array();
        let pass = gl.quad_gl.get_active_render_pass();
        let ctx = gl.quad_context;
        let shadow = uniforms.mode > 1.5;
        ctx.begin_pass(pass, action);
        ctx.apply_pipeline(if shadow { &self.shadow } else { &self.surface });
        ctx.apply_uniforms(UniformsSource::table(&uniforms));
        self.tower.draw(ctx, Some(self.white));
        if !shadow {
            uniforms.mode = 1.;
            ctx.apply_pipeline(&self.sails);
        }
        uniforms.model =
            (Mat4::from_cols_array(&uniforms.model) * mill::rotor_transform(angle)).to_cols_array();
        ctx.apply_uniforms(UniformsSource::table(&uniforms));
        for mesh in &self.rotor {
            mesh.draw(ctx, Some(self.white));
        }
        ctx.end_render_pass();
    }
}

impl Drop for MillGeometry {
    fn drop(&mut self) {
        let ctx = unsafe { get_internal_gl() }.quad_context;
        ctx.delete_pipeline(self.shadow);
        ctx.delete_pipeline(self.sails);
        ctx.delete_pipeline(self.surface);
        ctx.delete_shader(self.shader);
        ctx.delete_texture(self.white);
    }
}
