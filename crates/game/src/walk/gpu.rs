//! Immutable walk geometry. Macroquad still batches roads, flags and billboards; each raw
//! pass flushes that work first and loads the same color/depth buffers without clearing them.
use crate::{live3d::Geo, sunlight::Light};
use macroquad::miniquad::{
    self as mq, BufferLayout, BufferSource, BufferType, BufferUsage, Comparison, CullFace,
    PassAction, PipelineParams, RenderingBackend, ShaderMeta, TextureId, UniformBlockLayout,
    UniformsSource, VertexAttribute, VertexFormat,
};
use macroquad::prelude::*;

pub(super) struct MeshBuffer {
    vertices: mq::BufferId,
    indices: mq::BufferId,
    count: i32,
    texture: Option<TextureId>,
    _texture_owner: Option<Texture2D>,
}

impl MeshBuffer {
    pub fn from_mesh(mesh: Mesh) -> Self {
        Self::upload(&mesh.vertices, &mesh.indices, mesh.texture)
    }

    pub fn from_geo(geo: &Geo) -> Self {
        // WebGL 2 and desktop GL support u32 elements: keep the original triangle order and
        // avoid remapping and splitting models into macroquad's small batcher-sized chunks.
        Self::upload(&geo.vertices, &geo.indices, None)
    }

    fn upload<I>(vertices: &[Vertex], indices: &[I], texture: Option<Texture2D>) -> Self {
        let count = i32::try_from(indices.len()).expect("walk mesh index count fits GLsizei");
        let raw_texture = texture.as_ref().map(Texture2D::raw_miniquad_id);
        let ctx = unsafe { get_internal_gl() }.quad_context;
        let vertices = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(vertices));
        let indices = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(indices));
        Self { vertices, indices, count, texture: raw_texture, _texture_owner: texture }
    }
}

impl Drop for MeshBuffer {
    fn drop(&mut self) {
        let ctx = unsafe { get_internal_gl() }.quad_context;
        ctx.delete_buffer(self.vertices);
        ctx.delete_buffer(self.indices);
    }
}

pub(super) const OPEN_CUT: f32 = 10_000.;

pub(super) const INSTANCE_UNIFORMS: [(&str, UniformType); 10] = [
    ("Cut", UniformType::Float1),
    ("Sun", UniformType::Float3),
    ("Eye", UniformType::Float3),
    ("Lamp", UniformType::Float4),
    ("Ghost", UniformType::Float4),
    ("Occluded", UniformType::Float1),
    ("Aloft", UniformType::Float1),
    ("Haze", UniformType::Float1),
    ("Day", UniformType::Float4),
    ("Condition", UniformType::Float4),
];

pub(super) fn pipeline_params(cull_face: CullFace) -> PipelineParams {
    PipelineParams { depth_test: Comparison::LessOrEqual, depth_write: true, cull_face, ..Default::default() }
}

pub(super) struct View {
    projection: Mat4,
    pass: Option<mq::RenderPass>,
    viewport: Option<(i32, i32, i32, i32)>,
    sun: Vec3,
    pub eye: Vec3,
    pub light: Light,
    /// How much the distance hazes what is drawn: 1 in the walk, 0 for portraits.
    pub haze: f32,
}

impl View {
    /// Call after `set_camera` so both renderers use exactly the same projection and target.
    pub fn new(cam: &Camera3D, sun: Vec3) -> Self {
        let gl = unsafe { get_internal_gl() }.quad_gl;
        let pass = gl.get_active_render_pass();
        let projection = gl.get_projection_matrix();
        Self { projection, pass, viewport: cam.viewport, sun, eye: cam.position, haze: 1., light: Light::at(0) }
    }
}

/// Values of the Occluded uniform. Both baked modes use the vertex sky
/// visibility. Architecture has a separate highlight response to full sun.
#[derive(Clone, Copy)]
pub(super) enum Lighting {
    Open = 0,
    Scenery = 1,
    Building = 2,
}

#[derive(Clone, Copy)]
pub(super) struct Instance {
    pub model: Mat4,
    pub cut: f32,
    pub lamp: Vec4,
    pub ghost: Vec4,
    pub lighting: Lighting,
    pub condition: Vec4,
    pub aloft: bool,
}

impl Instance {
    pub fn at(model: Mat4) -> Self {
        Self { model, cut: OPEN_CUT, lamp: Vec4::ZERO, ghost: Vec4::ZERO, lighting: Lighting::Open, condition: Vec4::ZERO, aloft: false }
    }
}

// Miniquad's GL uniforms are tightly packed in ShaderMeta order (not a std140 block).
#[repr(C)]
struct Uniforms {
    projection: [f32; 16],
    model: [f32; 16],
    cut: f32,
    sun: [f32; 3],
    eye: [f32; 3],
    lamp: [f32; 4],
    ghost: [f32; 4],
    occluded: f32,
    aloft: f32,
    haze: f32,
    day: [f32; 4],
    condition: [f32; 4],
}

pub(super) struct Renderer {
    shader: mq::ShaderId,
    opaque: mq::Pipeline,
    ink: mq::Pipeline,
    white: TextureId,
}

impl Renderer {
    pub fn new(vertex: &str, fragment: &str) -> Self {
        let ctx = unsafe { get_internal_gl() }.quad_context;
        let uniforms = [("Projection", UniformType::Mat4), ("Model", UniformType::Mat4)]
            .into_iter()
            .chain(INSTANCE_UNIFORMS)
            .map(|(name, ty)| UniformDesc::new(name, ty))
            .collect();
        let shader = ctx.new_shader(
            ShaderSource::Glsl { vertex, fragment },
            ShaderMeta { uniforms: UniformBlockLayout { uniforms }, images: vec!["Texture".into()] },
        ).expect("walk mesh shader");
        let layout = [BufferLayout::default()];
        let attributes = [
            VertexAttribute::new("position", VertexFormat::Float3),
            VertexAttribute::new("texcoord", VertexFormat::Float2),
            VertexAttribute::new("color0", VertexFormat::Byte4),
            VertexAttribute::new("normal", VertexFormat::Float4),
        ];
        let opaque = ctx.new_pipeline(&layout, &attributes, shader, pipeline_params(CullFace::Nothing));
        // Only the far side of the ink shell should show around a trunk or stone.
        let ink = ctx.new_pipeline(&layout, &attributes, shader, pipeline_params(CullFace::Front));
        let white = ctx.new_texture_from_rgba8(1, 1, &[255; 4]);
        Self { shader, opaque, ink, white }
    }

    pub fn draw<'a>(&self, view: &View, meshes: impl IntoIterator<Item = &'a MeshBuffer>, instance: Instance) {
        let mut meshes = meshes.into_iter().peekable();
        if meshes.peek().is_some() {
            self.pass(view, false, |pass| pass.draw(meshes, instance));
        }
    }

    pub fn pass(&self, view: &View, ink: bool, draw: impl FnOnce(&mut Pass<'_>)) {
        // Flush before borrowing the backend; the closure must only issue raw pass draws.
        unsafe { get_internal_gl() }.flush();
        let ctx = unsafe { get_internal_gl() }.quad_context;
        ctx.begin_pass(view.pass, PassAction::Nothing);
        ctx.apply_pipeline(if ink { &self.ink } else { &self.opaque });
        if let Some((x, y, w, h)) = view.viewport {
            ctx.apply_viewport(x, y, w, h);
        }
        draw(&mut Pass { ctx, view, white: self.white });
        // Miniquad restores the default framebuffer and clears binding caches at pass end.
        // The next macroquad draw re-applies its own pipeline, viewport and scissor.
        ctx.end_render_pass();
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        let ctx = unsafe { get_internal_gl() }.quad_context;
        ctx.delete_pipeline(self.ink);
        ctx.delete_pipeline(self.opaque);
        ctx.delete_shader(self.shader);
        ctx.delete_texture(self.white);
    }
}

pub(super) struct Pass<'a> {
    ctx: &'a mut dyn RenderingBackend,
    view: &'a View,
    white: TextureId,
}

impl Pass<'_> {
    pub fn draw<'a>(&mut self, meshes: impl IntoIterator<Item = &'a MeshBuffer>, instance: Instance) {
        let uniforms = Uniforms {
            projection: self.view.projection.to_cols_array(),
            model: instance.model.to_cols_array(),
            cut: instance.cut,
            sun: self.view.sun.to_array(),
            eye: self.view.eye.to_array(),
            lamp: instance.lamp.to_array(),
            ghost: instance.ghost.to_array(),
            occluded: instance.lighting as u8 as f32,
            aloft: if instance.aloft { 1. } else { 0. },
            haze: self.view.haze,
            day: self.view.light.phase.to_array(),
            condition: instance.condition.to_array(),
        };
        self.ctx.apply_uniforms(UniformsSource::table(&uniforms));
        for mesh in meshes {
            self.ctx.apply_bindings_from_slice(&[mesh.vertices], mesh.indices, &[mesh.texture.unwrap_or(self.white)]);
            self.ctx.draw(0, mesh.count, 1);
        }
    }
}
