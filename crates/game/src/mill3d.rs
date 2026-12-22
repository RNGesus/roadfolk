//! Live mill in the illustrated settlement. A depth attachment resolves its own
//! geometry; the resulting image occupies one slot in the map's sprite order.
mod geometry;

use geometry::MillGeometry;
#[cfg(test)]
pub(crate) use geometry::TOWER_VERTEX;
use macroquad::prelude::*;

use crate::live3d::{UNIT, VIEW, mill, shadow_matrix};

const FRAME: f32 = 42.0;
const CENTRE_Z: f32 = 11.0;

pub struct Mill {
    geometry: MillGeometry,
    camera: Camera3D,
    apron: Mesh,
}

impl Mill {
    pub fn new() -> Self {
        let look = vec3(0., 0., CENTRE_Z);
        let camera = Camera3D {
            target: look,
            position: look + VIEW * 49.,
            up: Vec3::Z,
            projection: Projection::Orthographics,
            fovy: FRAME,
            z_near: 15.0,
            z_far: 90.0,

            ..Default::default()
        };
        Self {
            geometry: MillGeometry::new(),
            camera,
            apron: Self::apron_mesh(),
        }
    }

    pub fn prepare(&mut self, zoom: f32) {
        // Zoom is logical pixels per world unit. Round physical pixels up in buckets
        // so wheel events within a bucket can reuse the same multisampled target.
        let pixels = (FRAME * UNIT * zoom * screen_dpi_scale()).ceil() as u32;
        // Give normal gameplay zoom extra samples without multiplying the HiDPI allocation.
        let side = pixels
            .max(pixels.saturating_mul(2).min(640))
            .max(1)
            .div_ceil(64)
            * 64;
        if self
            .camera
            .render_target
            .as_ref()
            .is_some_and(|rt| rt.texture.width() as u32 == side)
        {
            return;
        }
        let rt = render_target_ex(
            side,
            side,
            RenderTargetParams {
                depth: true,
                sample_count: 4,
            },
        );
        rt.texture.set_filter(FilterMode::Linear);
        self.camera.render_target = Some(rt);
    }

    pub fn draw(
        &self,
        node: Vec2,
        zoom: f32,
        angle: f32,
        light: crate::sunlight::Light,
        condition: Vec4,
    ) {
        push_camera_state();
        // This camera switch flushes the last mill composite before its target is reused.
        set_camera(&self.camera);
        self.geometry.draw(angle, light, condition);
        pop_camera_state();
        let size = Vec2::splat(FRAME * UNIT * zoom);
        let pos = node - size * 0.5 - vec2(0., CENTRE_Z * 0.8660254 * UNIT * zoom);
        // The live mill bypasses the sprite lighting pass.
        let dusk = light.phase.w;
        draw_texture_ex(
            &self
                .camera
                .render_target
                .as_ref()
                .expect("prepared mill target")
                .texture,
            pos.x,
            pos.y,
            Color::new(1. - 0.27 * dusk, 1. - 0.23 * dusk, 1. - 0.12 * dusk, 1.),
            DrawTextureParams {
                dest_size: Some(size),
                flip_y: true,
                ..Default::default()
            },
        );
    }

    fn ground_point(node: Vec2, zoom: f32, x: f32, y: f32) -> Vec2 {
        node + vec2(
            (y - x) * std::f32::consts::FRAC_1_SQRT_2,
            (x + y) * 0.5 * std::f32::consts::FRAC_1_SQRT_2,
        ) * (zoom * UNIT)
    }

    pub fn approach(node: Vec2, zoom: f32, flag: Vec2) -> [Vec2; 3] {
        let tread = mill::FRONT_TREAD;
        // The path overlaps the bottom step, then leaves square to the door before
        // turning along the apron toward the flag.
        let step = Self::ground_point(node, zoom, tread.x - 0.25, tread.y);
        let outward = Self::ground_point(node, zoom, tread.x + 3.2, tread.y);
        [step, outward, flag]
    }

    // Local footprint in projected world units, drawn under the road and its shadows.
    fn apron_mesh() -> Mesh {
        let edge = [
            (-7.1, -7.5),
            (-2.4, -8.7),
            (3.4, -8.4),
            (7.4, -6.5),
            (9.5, -4.6),
            (10.4, -1.5),
            (9.7, 2.6),
            (7.5, 6.7),
            (4.9, 8.8),
            (0.0, 9.3),
            (-4.2, 8.5),
            (-7.9, 6.6),
            (-8.4, 0.1),
        ];
        let mut mesh = Mesh {
            vertices: Vec::new(),
            indices: Vec::new(),
            texture: None,
        };
        let mut polygon = |points: &[(Vec2, Color)]| {
            let start = mesh.vertices.len() as u16;
            for &(p, color) in points {
                let q = Self::ground_point(Vec2::ZERO, 1., p.x, p.y);
                mesh.vertices.push(Vertex::new(q.x, q.y, 0., 0., 0., color));
            }
            for i in 1..points.len() - 1 {
                mesh.indices
                    .extend([start, start + i as u16, start + i as u16 + 1]);
            }
        };
        let edge = edge.map(|(x, y)| vec2(x, y));
        let earth = Color::from_rgba(166, 139, 94, 255);
        let fringe = Color::new(earth.r, earth.g, earth.b, 0.0);
        polygon(&edge.map(|p| (p, earth)));
        // Let packed soil thin into the meadow between the edge stones.
        let stone = [
            (180, 155, 120),
            (169, 144, 110),
            (190, 166, 130),
            (176, 150, 114),
        ];
        for (i, (a, b)) in edge.iter().zip(edge.iter().cycle().skip(1)).enumerate() {
            polygon(&[
                (*a, earth),
                (*b, earth),
                (*b * 1.16, fringe),
                (*a * 1.16, fringe),
            ]);
            for (j, (lo, hi)) in [(0.04, 0.44), (0.50, 0.93)].into_iter().enumerate() {
                let (r, g, bcol) = stone[(i * 3 + j) % stone.len()];
                let color = Color::from_rgba(r, g, bcol, 255);
                let left = a.lerp(*b, lo);
                let right = a.lerp(*b, hi);
                polygon(&[
                    (left * 0.98, color),
                    (right * 0.96, color),
                    (right * 0.80, color),
                    (left * 0.83, color),
                ]);
            }
        }
        mesh
    }

    pub fn yard(&self, node: Vec2, zoom: f32) {
        let transform = Mat4::from_scale_rotation_translation(
            vec3(zoom, zoom, 1.),
            Quat::IDENTITY,
            node.extend(0.),
        );
        unsafe { get_internal_gl().quad_gl.push_model_matrix(transform) };
        draw_mesh(&self.apron);
        unsafe { get_internal_gl().quad_gl.pop_model_matrix() };
    }

    pub fn shadow(&self, node: Vec2, zoom: f32, angle: f32, offset: Vec2) {
        let matrix = shadow_matrix(node, zoom, offset);
        self.geometry.shadow(matrix, angle);
    }
}
