//! The windmill rotor in hub-local coordinates.
use macroquad::prelude::*;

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

pub(crate) fn sailcloth() -> Mesh {
    let image = Image::from_file_with_format(
        include_bytes!("../../../../../assets/buildings/mill3d/linen.png"),
        Some(ImageFormat::Png),
    )
    .unwrap();
    let mut mesh = Mesh {
        vertices: Vec::new(),
        indices: Vec::new(),
        texture: Some(crate::art::mip_texture(
            image.width as u32,
            image.height as u32,
            &image.bytes,
            false,
        )),
    };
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
                let base = mesh.vertices.len() as u16;
                for (u, v) in corners {
                    let p = point(u, v);
                    let t = uv(u, v) / vec2(130., 151.);
                    let mut vertex = Vertex::new(p.x, p.y, p.z, t.x, t.y, WHITE);
                    // The walk lights the cloth from both sides. The map uses the painted light.
                    let d = 0.01;
                    let normal = (point(u + d, v) - p).cross(point(u, v + d) - p).normalize();
                    vertex.normal = normal.extend(crate::live3d::nature::WALK_THIN);
                    mesh.vertices.push(vertex);
                }
                mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
            }
        }
    }
    mesh
}

pub(crate) fn rotor() -> Mesh {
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
