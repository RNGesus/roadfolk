//! Live mill in the illustrated settlement. A depth attachment resolves its own
//! geometry; the resulting image occupies one slot in the map's sprite order.
use macroquad::prelude::*;

use crate::live3d::{mill, shadow_matrix, UNIT, VIEW};

const FRAME: f32 = 42.0;
const CENTRE_Z: f32 = 11.0;

// Project toward the sun onto the turning rotor. Evaluating in tower space keeps
// the soft sail shadow attached to the masonry and projecting eaves at every zoom.
const TOWER_VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
uniform mat4 Model;
uniform mat4 Projection;
varying highp vec3 local;
varying highp vec2 uv;
varying lowp vec3 albedo;
varying highp vec4 nrm;
void main() {
    local = position;
    uv = texcoord;
    albedo = color0.rgb / 255.0;
    nrm = normal;
    gl_Position = Projection * Model * vec4(position, 1.0);
}"#;

const TOWER_FRAGMENT: &str = concat!(
    r#"#version 100
precision highp float;
varying highp vec3 local;
varying highp vec2 uv;
varying lowp vec3 albedo;
varying highp vec4 nrm;
uniform vec3 Hub;
uniform vec2 Turn;
uniform vec4 Sun;
uniform float Age;
"#,
    crate::live3d::paint_noise!(),
    crate::live3d::finish!(),
    r#"
void main() {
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
    float sun = max(dot(n, Sun.xyz), 0.0) * Sun.w * (1.0 - 0.75 * shade);
    float up = 0.5 + 0.5 * n.z;
    vec3 fill = mix(vec3(0.65, 0.57, 0.53), vec3(0.75, 0.73, 0.77), up);
    vec3 light = min(fill + vec3(0.72, 0.64, 0.50) * sun, vec3(1.15));
    float contact = mix(0.82, 1.0, smoothstep(0.0, 1.4, local.z));
    int kind = int(nrm.w + 0.5);
    float grain = 1.0;
    if (kind == 1) {
        grain = (0.90 + 0.14 * noise(vec3(uv.x * 0.7, uv.y * 9.0, 0.0))) * grime(local);
    } else if (kind == 2) {
        grain = (0.92 + 0.10 * noise(local * 2.2)) * grime(local);
    } else if (kind == 3 || kind == 4) {
        grain = finish(kind, local);
    }
    float damp = 1.0 - smoothstep(0.0, 5.0, local.z + 0.6 * sin(local.x * 2.0 + local.y));
    vec3 age = mix(vec3(1.0), vec3(0.62, 0.75, 0.51), Age * (0.2 + 0.8 * damp));
    gl_FragColor = vec4(albedo * grain * light * contact * age, 1.0);
}"#
);

pub struct Mill {
    tower: Vec<Mesh>,
    rotor: Mesh,
    cloth: Mesh,
    tower_material: Material,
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
        let tower_material = load_material(
            ShaderSource::Glsl {
                vertex: TOWER_VERTEX,
                fragment: TOWER_FRAGMENT,
            },
            MaterialParams {
                uniforms: vec![
                    UniformDesc::new("Hub", UniformType::Float3),
                    UniformDesc::new("Turn", UniformType::Float2),
                    UniformDesc::new("Sun", UniformType::Float4),
                    UniformDesc::new("Age", UniformType::Float1),
                ],
                pipeline_params: PipelineParams {
                    depth_test: Comparison::LessOrEqual,
                    depth_write: true,
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .expect("mill paint shader");
        let mut tower = mill::model().geo.meshes();
        // The kit stores part IDs in alpha. The map's ground shadow needs an opaque silhouette.
        for vertex in tower.iter_mut().flat_map(|mesh| &mut mesh.vertices) {
            vertex.color[3] = 255;
        }
        Self {
            tower,
            tower_material,
            rotor: mill::rotor(),
            cloth: mill::sailcloth(),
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

    /// The sails at `angle` round the shared bearing.
    fn draw_rotor(&self, angle: f32) {
        let transform = mill::rotor_transform(angle);
        unsafe { get_internal_gl().quad_gl.push_model_matrix(transform) };
        draw_mesh(&self.rotor);
        draw_mesh(&self.cloth);
        unsafe { get_internal_gl().quad_gl.pop_model_matrix() };
    }

    pub fn draw(&self, node: Vec2, zoom: f32, angle: f32, light: crate::sunlight::Light, age: f32) {
        push_camera_state();
        // This camera switch flushes the last mill composite before its target is reused.
        set_camera(&self.camera);
        clear_background(BLANK);
        self.tower_material.set_uniform("Hub", mill::HUB);
        self.tower_material
            .set_uniform("Sun", light.sun.extend(light.phase.y));
        self.tower_material.set_uniform("Age", age);
        self.tower_material
            .set_uniform("Turn", vec2(angle.cos(), angle.sin()));
        gl_use_material(&self.tower_material);
        for mesh in &self.tower {
            draw_mesh(mesh);
        }
        gl_use_default_material();
        self.draw_rotor(angle);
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
        unsafe { get_internal_gl().quad_gl.push_model_matrix(matrix) };
        for mesh in &self.tower {
            draw_mesh(mesh);
        }
        self.draw_rotor(angle);
        unsafe { get_internal_gl().quad_gl.pop_model_matrix() };
    }
}
