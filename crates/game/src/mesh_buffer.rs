//! Immutable indexed geometry shared by the map and walk renderers.
use crate::live3d::Geo;
use macroquad::miniquad::{
    self as mq, BufferSource, BufferType, BufferUsage, RenderingBackend, TextureId,
};
use macroquad::prelude::*;

pub(crate) struct MeshBuffer {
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

    pub(crate) fn draw(&self, ctx: &mut dyn RenderingBackend, fallback: Option<TextureId>) {
        let texture = self.texture.or(fallback);
        ctx.apply_bindings_from_slice(&[self.vertices], self.indices, texture.as_slice());
        ctx.draw(0, self.count, 1);
    }

    fn upload<I>(vertices: &[Vertex], indices: &[I], texture: Option<Texture2D>) -> Self {
        let count = i32::try_from(indices.len()).expect("mesh index count fits GLsizei");
        let raw_texture = texture.as_ref().map(Texture2D::raw_miniquad_id);
        let ctx = unsafe { get_internal_gl() }.quad_context;
        let vertices = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(vertices),
        );
        let indices = ctx.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(indices),
        );
        Self {
            vertices,
            indices,
            count,
            texture: raw_texture,
            _texture_owner: texture,
        }
    }
}

impl Drop for MeshBuffer {
    fn drop(&mut self) {
        let ctx = unsafe { get_internal_gl() }.quad_context;
        ctx.delete_buffer(self.vertices);
        ctx.delete_buffer(self.indices);
    }
}
