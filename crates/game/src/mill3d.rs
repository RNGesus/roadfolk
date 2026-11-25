//! Live mill in the illustrated settlement. A depth attachment resolves its own
//! geometry; the resulting image occupies one slot in the map's sprite order.
use macroquad::prelude::*;

const FRAME: f32 = 42.0;
const CENTRE_Z: f32 = 11.0;
const WORLD_SCALE: f32 = 2.45;
const HUB: Vec3 = Vec3::new(6.9, 0.0, 17.0);

struct Geometry(Mesh);

impl Geometry {
    fn new() -> Self {
        Self(Mesh {
            vertices: Vec::new(),
            indices: Vec::new(),
            texture: None,
        })
    }

    fn quad(&mut self, points: [Vec3; 4], rgb: [u8; 3]) {
        let normal = (points[1] - points[0])
            .cross(points[2] - points[0])
            .normalize_or_zero();
        let light = 0.76 + 0.24 * normal.dot(vec3(0.52, -0.22, 0.82)).max(0.0);
        let [r, g, b] = rgb.map(|c| c as f32 / 255.0 * light);
        let base = self.0.vertices.len() as u16;
        for p in points {
            self.0
                .vertices
                .push(Vertex::new(p.x, p.y, p.z, 0., 0., Color::new(r, g, b, 1.)));
        }
        self.0.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }

    // Parallelepipeds also cover sloping tiles, diagonal timbers and pitched sail cloth.
    fn block(&mut self, origin: Vec3, a: Vec3, b: Vec3, c: Vec3, color: [u8; 3]) {
        if a.cross(b).dot(c) < 0.0 {
            self.block(origin + b, a, -b, c, color);
            return;
        }
        let o = origin;
        self.quad([o, o + b, o + a + b, o + a], color);
        self.quad([o + c, o + a + c, o + a + b + c, o + b + c], color);
        self.quad([o, o + a, o + a + c, o + c], color);
        self.quad([o + a, o + a + b, o + a + b + c, o + a + c], color);
        self.quad([o + b, o + b + c, o + a + b + c, o + a + b], color);
        self.quad([o, o + c, o + b + c, o + b], color);
    }

    fn cuboid(&mut self, at: [f32; 3], size: [f32; 3], color: [u8; 3]) {
        self.block(
            at.into(),
            Vec3::X * size[0],
            Vec3::Y * size[1],
            Vec3::Z * size[2],
            color,
        );
    }
}

fn tower() -> Mesh {
    let mut g = Geometry::new();
    let timber = [125, 75, 37];
    let stone = [
        [196, 168, 128],
        [214, 183, 142],
        [184, 151, 115],
        [206, 175, 136],
    ];
    g.cuboid([-5.9, -5.9, 0.], [11.8, 11.8, 8.], [143, 116, 92]);
    // Offset the masonry joints every other course.
    for row in 0..5 {
        let mut start: f32 = -6.;
        for col in 0..5 {
            let end = (start + if col == 0 && row % 2 == 1 { 1.5 } else { 3. }).min(6.);
            if end <= start {
                break;
            }
            let length = end - start - 0.09;
            let color = stone[(row * 3 + col) % 4];
            g.cuboid([5.86, start, row as f32 * 1.6], [0.23, length, 1.53], color);
            g.cuboid([start, 5.86, row as f32 * 1.6], [length, 0.23, 1.53], color);
            start = end;
        }
    }
    g.cuboid([6.11, -1.75, 0.4], [0.22, 3.5, 4.8], [68, 44, 31]);
    for i in 0..4 {
        g.cuboid(
            [6.34, -1.48 + i as f32 * 0.75, 0.45],
            [0.14, 0.67, 4.35],
            timber,
        );
    }
    g.cuboid([5.9, -2.0, 5.1], [1.8, 4., 0.43], [168, 82, 42]);
    g.cuboid([6.0, -1.9, 0.], [1.75, 3.8, 0.42], stone[1]);
    g.cuboid([-6.25, -6.25, 7.9], [12.5, 12.5, 1.1], timber);
    g.cuboid([-5.85, -5.85, 9.], [11.7, 11.7, 9.7], [244, 215, 168]);
    for p in [-5.85, -0.4, 5.2] {
        g.cuboid([5.82, p, 9.], [0.4, 0.68, 9.7], timber);
        g.cuboid([p, 5.82, 9.], [0.68, 0.4, 9.7], timber);
    }
    for p in [-5.1, 0.4] {
        g.block(
            vec3(p, 5.88, 9.4),
            vec3(0.65, 0., 0.),
            vec3(0., 0.34, 0.),
            vec3(4.15, 0., 6.),
            timber,
        );
    }
    g.cuboid([-6.2, -6.2, 18.2], [12.4, 12.4, 0.85], timber);
    g.cuboid([1.25, 6.01, 13.4], [2.45, 0.4, 2.8], [63, 53, 43]);
    g.cuboid([1.04, 6.02, 13.15], [2.9, 0.65, 0.4], timber);
    let tiles = [[199, 87, 45], [225, 106, 52], [187, 77, 38], [215, 94, 46]];
    // Tiles follow the pitched roof as overlapping solid courses.
    for side in [-1., 1.] {
        for row in 0..4 {
            let y = side * (6.9 - row as f32 * 1.72);
            for col in 0..6 {
                let x = -6.7 + col as f32 * 2.24;
                g.block(
                    vec3(x, y, 18.85 + row as f32 * 1.2),
                    vec3(2.2, 0., 0.),
                    vec3(0., -side * 1.9, 1.32),
                    vec3(0., 0., 0.48),
                    tiles[(row + col * 3) % 4],
                );
            }
        }
    }
    for x in [-6.55, 6.55] {
        let gable = [
            vec3(x, -6.6, 18.85),
            vec3(x, 6.6, 18.85),
            vec3(x, 0., 23.65),
        ];
        g.quad([gable[0], gable[1], gable[2], gable[2]], [220, 184, 138]);
    }
    g.cuboid([-6.8, -0.47, 23.65], [13.6, 0.94, 0.62], tiles[1]);
    g.cuboid([-4.2, 1.2, 21.], [1.9, 2.0, 4.9], stone[1]);
    g.cuboid([-4.4, 1., 25.5], [2.3, 2.4, 0.65], stone[0]);
    g.cuboid([5.8, -0.55, 16.45], [1.55, 1.1, 1.1], timber);
    g.0
}

/// Lay the original illustrator's masonry, joinery and tiles onto their matching
/// planes. The axle, projecting courses, steps, chimney and sail assembly retain depth.
fn painted_faces() -> Mesh {
    let png = include_bytes!("../../../assets/buildings/sprites/illustrated/mill.png");
    let image = Image::from_file_with_format(png, Some(ImageFormat::Png)).unwrap();
    let texture =
        crate::art::mip_texture(image.width as u32, image.height as u32, &image.bytes, false);
    let mut mesh = Mesh {
        vertices: Vec::new(),
        indices: Vec::new(),
        texture: Some(texture),
    };
    let mut face = |points: [[f32; 3]; 4], pixels: [[f32; 2]; 4]| {
        let base = mesh.vertices.len() as u16;
        for ([x, y, z], [u, v]) in points.into_iter().zip(pixels) {
            mesh.vertices.push(Vertex::new(
                x,
                y,
                z,
                u / image.width as f32,
                v / image.height as f32,
                WHITE,
            ));
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    };
    face(
        [
            [6.22, -5.85, 9.],
            [6.22, 5.85, 9.],
            [6.22, 5.85, 18.45],
            [6.22, -5.85, 18.45],
        ],
        [[48., 141.], [79., 148.], [79., 100.], [48., 93.]],
    );
    face(
        [
            [5.85, 6.35, 9.],
            [-5.85, 6.35, 9.],
            [-5.85, 6.35, 18.45],
            [5.85, 6.35, 18.45],
        ],
        [[87., 150.], [135., 132.], [135., 88.], [87., 100.]],
    );
    // Leave the modeled doorway proud of the painted masonry.
    face(
        [
            [6.10, -5.95, 0.],
            [6.10, 5.95, 0.],
            [6.10, 5.95, 7.95],
            [6.10, -5.95, 7.95],
        ],
        [[19., 211.], [74., 234.], [74., 170.], [22., 150.]],
    );
    face(
        [
            [5.95, 6.10, 0.],
            [-5.95, 6.10, 0.],
            [-5.95, 6.10, 7.95],
            [5.95, 6.10, 7.95],
        ],
        [[88., 228.], [119., 208.], [119., 153.], [88., 165.]],
    );
    // Keep the lip of each physical tile visible under its painted top.
    for side in [-1., 1.] {
        for row in 0..4 {
            let y = side * (6.9 - row as f32 * 1.72);
            let z = 19.34 + row as f32 * 1.2;
            for col in 0..6 {
                let x = -6.7 + col as f32 * 2.24;
                face(
                    [
                        [x, y, z],
                        [x + 2.2, y, z],
                        [x + 2.2, y - side * 1.9, z + 1.32],
                        [x, y - side * 1.9, z + 1.32],
                    ],
                    [[52., 70.], [65., 76.], [73., 69.], [60., 63.]],
                );
            }
        }
    }
    mesh
}

fn rotor() -> Mesh {
    let mut g = Geometry::new();
    let wood = [133, 81, 40];
    for i in 0..4 {
        let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
        let radial = vec3(0., c, s);
        let across = vec3(0., -s, c);
        let axle = Vec3::X;
        g.block(
            -across * 0.2,
            axle * 0.47,
            radial * 11.2,
            across * 0.4,
            wood,
        );
        g.block(
            radial * 3.3 + across * 0.23,
            axle * 0.15,
            radial * 7.7,
            across * 2.4 + axle * 0.48,
            [245, 221, 173],
        );
        g.block(
            radial * 3.2 + across * 2.59 + axle * 0.48,
            axle * 0.22,
            radial * 8.,
            across * 0.18,
            wood,
        );
        for r in [3.3, 5.8, 8.4, 10.9] {
            g.block(
                radial * r + axle * 0.16,
                axle * 0.18,
                radial * 0.2,
                across * 2.85 + axle * 0.48,
                wood,
            );
        }
    }
    g.cuboid([0., -0.68, -0.68], [0.95, 1.36, 1.36], [156, 99, 48]);
    g.0
}

pub struct Mill {
    tower: Mesh,
    rotor: Mesh,
    painted_faces: Mesh,
    camera: Camera3D,
    target: RenderTarget,
}

impl Mill {
    pub fn new() -> Self {
        let target = render_target_ex(
            320,
            320,
            RenderTargetParams {
                depth: true,
                sample_count: 4,
                ..Default::default()
            },
        );
        target.texture.set_filter(FilterMode::Linear);
        let look = vec3(0., 0., CENTRE_Z);
        let camera = Camera3D {
            target: look,
            position: look + vec3(30., 30., 24.495),
            up: Vec3::Z,
            projection: Projection::Orthographics,
            fovy: FRAME,
            z_near: 15.0,
            z_far: 90.0,
            render_target: Some(target.clone()),
            ..Default::default()
        };
        Self {
            tower: tower(),
            rotor: rotor(),
            painted_faces: painted_faces(),
            camera,
            target,
        }
    }

    fn geometry(&self, angle: f32) {
        draw_mesh(&self.tower);
        draw_mesh(&self.painted_faces);
        let transform = Mat4::from_translation(HUB) * Mat4::from_rotation_x(angle);
        unsafe { get_internal_gl().quad_gl.push_model_matrix(transform) };
        draw_mesh(&self.rotor);
        unsafe { get_internal_gl().quad_gl.pop_model_matrix() };
    }

    pub fn draw(&self, node: Vec2, zoom: f32, angle: f32) {
        push_camera_state();
        set_camera(&self.camera);
        clear_background(BLANK);
        self.geometry(angle);
        pop_camera_state();
        let size = Vec2::splat(FRAME * WORLD_SCALE * zoom);
        let pos = node - size * 0.5 - vec2(0., CENTRE_Z * 0.8660254 * WORLD_SCALE * zoom);
        draw_texture_ex(
            &self.target.texture,
            pos.x,
            pos.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(size),
                flip_y: true,
                ..Default::default()
            },
        );
    }

    pub fn shadow(&self, node: Vec2, zoom: f32, angle: f32) {
        let k = WORLD_SCALE * zoom;
        // Flatten along the game's sunlight vector into the existing ground shadow pass.
        let x = vec2(-0.707107, 0.353553) * k;
        let y = vec2(0.707107, 0.353553) * k;
        let h = crate::SUN_SHADOW * (0.8660254 * k);
        let matrix = Mat4::from_cols(
            x.extend(0.).extend(0.),
            y.extend(0.).extend(0.),
            h.extend(0.).extend(0.),
            node.extend(0.).extend(1.),
        );
        unsafe { get_internal_gl().quad_gl.push_model_matrix(matrix) };
        self.geometry(angle);
        unsafe { get_internal_gl().quad_gl.pop_model_matrix() };
    }
}
