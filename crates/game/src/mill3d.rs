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
}

// UV landmarks are in the 152 × 256 reference cutout so neighbouring faces
// share painted mortar courses, eaves and timber joints at their edges.
struct Surface {
    mesh: Mesh,
    reference: Vec2,
}

impl Surface {
    fn new(png: &[u8], reference: Vec2) -> Self {
        let image = Image::from_file_with_format(png, Some(ImageFormat::Png)).unwrap();
        let texture =
            crate::art::mip_texture(image.width as u32, image.height as u32, &image.bytes, false);
        Self {
            mesh: Mesh {
                vertices: Vec::new(),
                indices: Vec::new(),
                texture: Some(texture),
            },
            reference,
        }
    }

    fn face(&mut self, points: [Vec3; 4], pixels: [Vec2; 4], shade: f32) {
        let base = self.mesh.vertices.len() as u16;
        for (p, pixel) in points.into_iter().zip(pixels) {
            let uv = pixel / self.reference;
            self.mesh.vertices.push(Vertex::new(
                p.x,
                p.y,
                p.z,
                uv.x,
                uv.y,
                Color::new(shade, shade, shade, 1.0),
            ));
        }
        self.mesh
            .indices
            .extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }

    // Preserve the painted coordinates as the masonry turns into the jambs
    // and sill. Neighbouring courses share the throat of the same doorway.
    fn recessed_course(&mut self, low: Tier, high: Tier, opening: Rect, depth: f32) {
        self.course_sides(low, high, 1);
        let face = |u: f32, z: f32| {
            let t = (z - low.z) / (high.z - low.z);
            let on = |tier: Tier| {
                let [l, r, ..] = tier.corners();
                (l.lerp(r, u), tier.uv[0].lerp(tier.uv[1], u))
            };
            let (a, au) = on(low);
            let (b, bu) = on(high);
            (a.lerp(b, t), au.lerp(bu, t))
        };
        let (l, r) = (opening.x, opening.x + opening.w);
        let (bottom, top) = (opening.y.max(low.z), (opening.y + opening.h).min(high.z));
        let mut patch = |u0, u1, z0, z1, inset: f32| {
            if z0 >= z1 {
                return;
            }
            let pts = [face(u0, z0), face(u1, z0), face(u1, z1), face(u0, z1)];
            self.face(
                pts.map(|(p, _)| p - Vec3::X * inset),
                pts.map(|(_, uv)| uv),
                1.,
            );
        };
        patch(0., l, low.z, high.z, 0.);
        patch(r, 1., low.z, high.z, 0.);
        patch(l, r, low.z, bottom, 0.);
        patch(l, r, top, high.z, 0.);
        patch(l, r, bottom, top, depth);
        let edges = [
            (face(l, bottom), face(l, top), true),
            (face(r, top), face(r, bottom), true),
            (face(l, bottom), face(r, bottom), bottom == opening.y),
            (face(r, top), face(l, top), top == opening.y + opening.h),
        ];
        for ((a, au), (b, bu), visible) in edges {
            if visible {
                let inset = Vec3::X * depth;
                self.face(
                    [a, b, b - inset, a - inset],
                    [au, bu, bu + vec2(1., 1.), au + vec2(1., 1.)],
                    1.,
                );
            }
        }
    }

    // Wrap a full course. The two rear walls reuse the corresponding facade.
    fn course(&mut self, low: Tier, high: Tier) {
        self.course_sides(low, high, 0);
    }

    fn course_sides(&mut self, low: Tier, high: Tier, first: usize) {
        let a = low.corners();
        let b = high.corners();
        for (i, (u, v)) in [(0, 1), (1, 2), (2, 1), (1, 0)]
            .into_iter()
            .enumerate()
            .skip(first)
        {
            let j = (i + 1) % 4;
            self.face(
                [a[i], a[j], b[j], b[i]],
                [low.uv[u], low.uv[v], high.uv[v], high.uv[u]],
                1.,
            );
        }
    }
}

#[derive(Clone, Copy)]
struct Tier {
    radius: Vec2,
    z: f32,
    uv: [Vec2; 3],
}

impl Tier {
    fn corners(self) -> [Vec3; 4] {
        let (x, y) = (self.radius.x, self.radius.y);
        [
            vec3(x, -y, self.z),
            vec3(x, y, self.z),
            vec3(-x, y, self.z),
            vec3(-x, -y, self.z),
        ]
    }
}

fn tier(radius: f32, z: f32, landmarks: [[f32; 2]; 3]) -> Tier {
    Tier {
        radius: vec2(radius * 0.93, radius),
        z,
        uv: landmarks.map(Vec2::from),
    }
}

fn tower() -> Mesh {
    let mut s = Surface::new(
        include_bytes!("../../../assets/buildings/mill3d/tower.png"),
        vec2(152., 256.),
    );
    let foot = tier(6.3, 0., [[3., 219.], [85., 247.], [143., 221.]]);
    let knee = tier(6.15, 4.5, [[8., 183.], [86., 207.], [140., 181.]]);
    let sill = tier(5.55, 10.2, [[18., 146.], [85., 161.], [134., 145.]]);
    let doorway = Rect::new(0.41, 1.45, 0.27, 5.1);
    s.recessed_course(foot, knee, doorway, 0.9);
    s.recessed_course(knee, sill, doorway, 0.9);
    let lip = tier(6.05, 10.35, [[12., 143.], [85., 159.], [140., 142.]]);
    let belt = tier(6.05, 11.05, [[12., 134.], [85., 150.], [140., 133.]]);
    s.course(sill, lip);
    s.course(lip, belt);
    let wall = tier(5.7, 11.05, [[17., 133.], [85., 149.], [136., 133.]]);
    let lintel = tier(5.7, 18.8, [[17., 84.], [85., 101.], [136., 84.]]);
    s.recessed_course(wall, lintel, Rect::new(0.59, 12.65, 0.22, 2.9), 0.52);
    // Wide lips and short vertical risers give the hip roof a stepped silhouette.
    let courses = [
        (
            6.95,
            18.85,
            [[4., 78.], [84., 99.], [148., 79.]],
            [[4., 71.], [84., 92.], [148., 71.]],
        ),
        (
            5.64,
            20.35,
            [[17., 63.], [82., 80.], [136., 62.]],
            [[18., 57.], [82., 75.], [135., 56.]],
        ),
        (
            4.34,
            21.85,
            [[32., 47.], [80., 63.], [123., 47.]],
            [[34., 42.], [80., 58.], [121., 41.]],
        ),
        (
            3.10,
            23.35,
            [[45., 36.], [79., 47.], [111., 35.]],
            [[46., 31.], [79., 42.], [110., 30.]],
        ),
    ];
    let mut previous = lintel;
    for (r, z, bottom, top) in courses {
        let eave = tier(r, z, bottom);
        s.course(previous, eave);
        let rim = tier(r, z + 0.48, top);
        s.course(eave, rim);
        previous = rim;
    }
    // A few individual tile ends sit proud of the long, straight lower course.
    let rim = tier(courses[0].0, courses[0].1 + 0.48, courses[0].3);
    let above = tier(courses[1].0, courses[1].1, courses[1].2);
    for (side, t, overhang) in [
        (0, 0.19, 0.25),
        (0, 0.68, 0.38),
        (1, 0.32, 0.32),
        (1, 0.75, 0.2),
    ] {
        let j = side + 1;
        let tile = |f: f32, up: f32| {
            let edge = |tier: Tier| tier.corners()[side].lerp(tier.corners()[j], f);
            let uv = |tier: Tier| tier.uv[side].lerp(tier.uv[j], f);
            let outward = if side == 0 { Vec3::X } else { Vec3::Y };
            (
                edge(rim).lerp(edge(above), up) + outward * overhang * (1. - up) + Vec3::Z * 0.05,
                uv(rim).lerp(uv(above), up),
            )
        };
        let corners = [
            tile(t, 0.),
            tile(t + 0.11, 0.),
            tile(t + 0.11, 0.78),
            tile(t, 0.78),
        ];
        s.face(corners.map(|c| c.0), corners.map(|c| c.1), 1.);
        let [(a, au), (b, bu), ..] = corners;
        s.face(
            [a, b, b - Vec3::Z * 0.34, a - Vec3::Z * 0.34],
            [au, bu, bu + Vec2::Y * 2., au + Vec2::Y * 2.],
            1.,
        );
    }
    let crown = tier(1.38, 25.1, [[63., 28.], [79., 34.], [91., 27.]]);
    s.course(previous, crown);
    let stack = tier(1.38, 27.55, [[64., 16.], [78., 20.], [91., 16.]]);
    s.course(crown, stack);
    let cap = tier(1.63, 28., [[61., 12.], [78., 16.], [94., 12.]]);
    s.course(stack, cap);
    s.face(
        cap.corners(),
        [
            vec2(62., 11.),
            vec2(78., 15.),
            vec2(92., 11.),
            vec2(77., 6.),
        ],
        1.,
    );
    // Roof above the door, stone treads, and a crate beside the tower.
    let porch = [
        vec3(7.5, -3.1, 6.2),
        vec3(7.5, 2.9, 6.2),
        vec3(5.3, 2.9, 7.8),
        vec3(5.3, -3.1, 7.8),
    ];
    s.face(
        porch,
        [
            vec2(23., 171.),
            vec2(62., 183.),
            vec2(75., 165.),
            vec2(35., 155.),
        ],
        1.,
    );
    s.face(
        [
            porch[0] - Vec3::Z * 0.52,
            porch[1] - Vec3::Z * 0.52,
            porch[1],
            porch[0],
        ],
        [
            vec2(23., 175.),
            vec2(62., 186.),
            vec2(62., 181.),
            vec2(23., 171.),
        ],
        1.,
    );
    for step in 0..3 {
        let riser = 0.50;
        let x = 8.7 - step as f32 * 0.9;
        let z = (step + 1) as f32 * riser;
        let a = vec3(x, -2.25, z);
        let b = vec3(x, 2.25, z);
        s.face(
            [a, b, b - Vec3::X * 0.95, a - Vec3::X * 0.95],
            [
                vec2(13., 239.),
                vec2(51., 251.),
                vec2(58., 246.),
                vec2(20., 234.),
            ],
            1.,
        );
        s.face(
            [a - Vec3::Z * riser, b - Vec3::Z * riser, b, a],
            [
                vec2(13., 244.),
                vec2(51., 255.),
                vec2(51., 251.),
                vec2(13., 239.),
            ],
            1.,
        );
        // Close the exposed cheeks all the way down to grade.
        for edge in [a, b] {
            let back = edge - Vec3::X * 0.95;
            s.face(
                [edge, back, back - Vec3::Z * z, edge - Vec3::Z * z],
                [
                    vec2(56., 246.),
                    vec2(61., 242.),
                    vec2(61., 249.),
                    vec2(56., 253.),
                ],
                1.,
            );
        }
    }
    let a = vec3(4.5, 6.3, 0.0);
    let b = a + Vec3::Y * 2.7;
    let c = b - Vec3::X * 2.8;
    let up = Vec3::Z * 2.9;
    s.face(
        [a, b, b + up, a + up],
        [
            vec2(95., 248.),
            vec2(111., 255.),
            vec2(111., 239.),
            vec2(95., 233.),
        ],
        1.,
    );
    s.face(
        [b, c, c + up, b + up],
        [
            vec2(111., 255.),
            vec2(126., 247.),
            vec2(126., 232.),
            vec2(111., 239.),
        ],
        1.,
    );
    s.face(
        [a + up, b + up, c + up, c + up - (b - a)],
        [
            vec2(95., 232.),
            vec2(111., 239.),
            vec2(126., 232.),
            vec2(110., 226.),
        ],
        1.,
    );
    // Map the painted barrel continuously around a bulging, faceted shell.
    let center = vec3(-1.8, 7.35, 0.);
    for i in 0..16 {
        let radial = |j| {
            let a = j as f32 * std::f32::consts::TAU / 16.;
            vec3(a.cos(), a.sin(), 0.)
        };
        let r = radial(i);
        let q = radial(i + 1);
        let uv = |v: Vec3, y: f32| vec2(132. + (v.y - v.x) * 9.6, y + (v.x + v.y) * 2.);
        for ((z0, w0, y0), (z1, w1, y1)) in [
            ((0., 1.35, 238.), (0.65, 1.58, 232.)),
            ((0.65, 1.58, 232.), (2.8, 1.75, 216.)),
            ((2.8, 1.75, 216.), (4., 1.48, 204.)),
        ] {
            s.face(
                [
                    center + r * w0 + Vec3::Z * z0,
                    center + q * w0 + Vec3::Z * z0,
                    center + q * w1 + Vec3::Z * z1,
                    center + r * w1 + Vec3::Z * z1,
                ],
                [uv(r, y0), uv(q, y0), uv(q, y1), uv(r, y1)],
                1.,
            );
        }
        let lid = center + Vec3::Z * 4.;
        s.face(
            [lid, lid + r * 1.48, lid + q * 1.48, lid],
            [vec2(132., 201.), uv(r, 201.), uv(q, 201.), vec2(132., 201.)],
            1.,
        );
    }
    s.mesh
}

fn sailcloth() -> Mesh {
    let mut m = Surface::new(
        include_bytes!("../../../assets/buildings/mill3d/linen.png"),
        vec2(130., 151.),
    );
    for blade in 0..4 {
        let (s, c) = (blade as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
        let radial = vec3(0., c, s);
        let across = vec3(0., -s, c);
        // A shallow belly in each panel catches the light between the laths.
        for i in 0..4 {
            for j in 0..2 {
                let point = |u: f32, v: f32| {
                    let swell = (std::f32::consts::PI * u).sin() * (std::f32::consts::PI * v).sin();
                    radial * (3.0 + 8.35 * u)
                        + across * (0.25 + 2.9 * v)
                        + Vec3::X * (0.23 + 0.46 * v + 0.42 * swell)
                };
                let uv = |u: f32, v: f32| {
                    vec2(81., 137.)
                        .lerp(vec2(11., 39.), u)
                        .lerp(vec2(119., 113.).lerp(vec2(48., 13.), u), v)
                };
                let (u, v) = (i as f32 / 4., j as f32 / 2.);
                let corners = [(u, v), (u + 0.25, v), (u + 0.25, v + 0.5), (u, v + 0.5)];
                m.face(
                    corners.map(|(u, v)| point(u, v)),
                    corners.map(|(u, v)| uv(u, v)),
                    1.,
                );
                for (vertex, (u, v)) in m.mesh.vertices.iter_mut().rev().take(4).rev().zip(corners)
                {
                    let slack = (std::f32::consts::PI * v).sin()
                        * (std::f32::consts::PI * 3. * u).sin().powi(2);
                    vertex.normal = vec4(vertex.position.x, slack * c, slack * s, 0.);
                }
            }
        }
    }
    m.mesh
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
            radial * 3.2 + across * 3.12 + axle * 0.48,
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
                across * 3.25 + axle * 0.48,
                wood,
            );
        }
    }
    // Turned timber boss and iron washer. The rear collar reaches into the tower.
    for segment in 0..12 {
        let rim = |i: usize| {
            let (s, c) = (i as f32 * std::f32::consts::TAU / 12.).sin_cos();
            vec3(0., c, s)
        };
        let (p, q) = (rim(segment), rim(segment + 1));
        for (back, front, radius, color) in [
            (-1.8, -1.45, 1.28, [99, 78, 57]),
            (-1.46, 0.8, 0.88, [160, 107, 59]),
            (0.78, 1.06, 0.97, [125, 89, 56]),
            (1.05, 1.28, 0.72, [188, 132, 76]),
        ] {
            let a = Vec3::X * back;
            let b = Vec3::X * front;
            g.quad(
                [
                    a + p * radius,
                    a + q * radius,
                    b + q * radius,
                    b + p * radius,
                ],
                color,
            );
            g.quad([b, b + p * radius, b + q * radius, b], color);
        }
    }
    g.0
}

// Project toward the sun onto the turning rotor. Evaluating in tower space keeps
// the soft sail shadow attached to the masonry and projecting eaves at every zoom.
const TOWER_VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
uniform mat4 Model;
uniform mat4 Projection;
varying highp vec3 local;
varying highp vec2 uv;
void main() {
    local = position;
    uv = texcoord;
    gl_Position = Projection * Model * vec4(position, 1.0);
}"#;

const TOWER_FRAGMENT: &str = r#"#version 100
precision highp float;
varying highp vec3 local;
varying highp vec2 uv;
uniform sampler2D Texture;
uniform vec3 Hub;
uniform vec2 Turn;
void main() {
    vec4 paint = texture2D(Texture, uv);
    if (paint.a < 0.25) discard;
    float gap = Hub.x - local.x;
    vec2 hit = local.yz - Hub.yz + gap * vec2(-0.42, 1.35);
    vec2 arm = vec2(dot(hit, Turn), dot(hit, vec2(-Turn.y, Turn.x)));
    float cloth = 0.0;
    for (int i = 0; i < 4; ++i) {
        vec2 d = abs(arm - vec2(7.15, 1.68)) - vec2(4.15, 1.47);
        cloth = max(cloth, 1.0 - smoothstep(-0.18, 0.36, max(d.x, d.y)));
        arm = vec2(arm.y, -arm.x);
    }
    float shade = cloth * step(0.0, gap);
    gl_FragColor = vec4(paint.rgb * mix(vec3(1.0), vec3(0.70,0.72,0.77), shade), paint.a);
}"#;

pub struct Mill {
    tower: Mesh,
    rotor: Mesh,
    cloth: std::cell::RefCell<Mesh>,
    tower_material: Material,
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
        let tower_material = load_material(
            ShaderSource::Glsl {
                vertex: TOWER_VERTEX,
                fragment: TOWER_FRAGMENT,
            },
            MaterialParams {
                uniforms: vec![
                    UniformDesc::new("Hub", UniformType::Float3),
                    UniformDesc::new("Turn", UniformType::Float2),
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
        Self {
            tower: tower(),
            tower_material,
            rotor: rotor(),
            cloth: std::cell::RefCell::new(sailcloth()),
            camera,
            target,
        }
    }

    fn draw_rotor(&self, angle: f32) {
        let transform = Mat4::from_translation(HUB) * Mat4::from_rotation_x(angle);
        unsafe { get_internal_gl().quad_gl.push_model_matrix(transform) };
        draw_mesh(&self.rotor);
        let (sin, cos) = angle.sin_cos();
        let mut cloth = self.cloth.borrow_mut();
        for vertex in &mut cloth.vertices {
            let rest = vertex.normal;
            vertex.position.x = rest.x + 0.21 * (rest.y * sin + rest.z * cos);
        }
        draw_mesh(&cloth);
        unsafe { get_internal_gl().quad_gl.pop_model_matrix() };
    }

    pub fn draw(&self, node: Vec2, zoom: f32, angle: f32) {
        push_camera_state();
        set_camera(&self.camera);
        clear_background(BLANK);
        self.tower_material.set_uniform("Hub", HUB);
        self.tower_material
            .set_uniform("Turn", vec2(angle.cos(), angle.sin()));
        gl_use_material(&self.tower_material);
        draw_mesh(&self.tower);
        gl_use_default_material();
        self.draw_rotor(angle);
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

    fn ground_point(node: Vec2, zoom: f32, x: f32, y: f32) -> Vec2 {
        node + vec2(
            (y - x) * std::f32::consts::FRAC_1_SQRT_2,
            (x + y) * 0.5 * std::f32::consts::FRAC_1_SQRT_2,
        ) * (zoom * WORLD_SCALE)
    }

    pub fn approach(node: Vec2, zoom: f32, flag: Vec2) -> [Vec2; 3] {
        let step = Self::ground_point(node, zoom, 8.7, 0.);
        let outward = Self::ground_point(node, zoom, 10.6, 0.);
        [step, outward.lerp(flag, 0.23), flag]
    }

    /// Feather the beaten earth into the terrain beneath the foundation and props.
    pub fn yard(node: Vec2, zoom: f32) {
        const EDGE: [(f32, f32); 12] = [
            (-6.0, -6.9),
            (1., -7.3),
            (5.8, -7.),
            (7.1, -5.4),
            (9.4, -2.7),
            (9.8, 2.1),
            (7.4, 6.8),
            (4.6, 9.7),
            (1.4, 9.4),
            (-2.9, 9.5),
            (-6.7, 6.4),
            (-7.4, -0.5),
        ];
        let mut mesh = Mesh {
            vertices: Vec::with_capacity(25),
            indices: Vec::with_capacity(108),
            texture: None,
        };
        let vertex = |p: Vec2, c| Vertex::new(p.x, p.y, 0., 0., 0., c);
        mesh.vertices
            .push(vertex(node, Color::from_rgba(164, 132, 86, 255)));
        for (i, (x, y)) in EDGE.into_iter().enumerate() {
            let p = Self::ground_point(node, zoom, x, y);
            mesh.vertices
                .push(vertex(p, Color::from_rgba(169, 140, 90, 195)));
            mesh.vertices.push(vertex(
                node + (p - node) * 1.18,
                Color::from_rgba(155, 133, 78, 0),
            ));
            let a = (1 + 2 * i) as u16;
            let b = (1 + 2 * ((i + 1) % EDGE.len())) as u16;
            mesh.indices.extend([0, a, b, a, a + 1, b, b, a + 1, b + 1]);
        }
        draw_mesh(&mesh);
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
        draw_mesh(&self.tower);
        self.draw_rotor(angle);
        unsafe { get_internal_gl().quad_gl.pop_model_matrix() };
    }
}
