//! Road pennants. Both cameras use the same turned post and the same folds in walk units.
//! The map widens the post a little so it still reads among the pixel wares.
use super::{Mat, nature::WALK_THIN};
use crate::{FLAG_BLUE, clock, shade};
use macroquad::prelude::*;
use std::sync::LazyLock;

const BOTTOM: f32 = 2.70;
const TOP: f32 = 4.20;
const HOIST: f32 = 0.24;
const SHAFT: f32 = 0.11;

// Height, radius and material up to the next ring. Sink the stone socket through the
// road surface, then taper the oak, bind the two corners and finish with an ochre cap.
type Ring = (f32, f32, Mat);
const POST: [Ring; 15] = [
    (-0.16, 0.30, Mat::Brownstone),
    (0.235, 0.27, Mat::Granite),
    (0.33, 0.16, Mat::Iron),
    (0.43, 0.16, Mat::DarkWood),
    (0.475, 0.13, Mat::Oak),
    (BOTTOM - 0.05, 0.115, Mat::DarkWood),
    (BOTTOM, 0.15, Mat::Sack),
    (BOTTOM + 0.10, 0.15, Mat::Wicker),
    (BOTTOM + 0.14, SHAFT, Mat::Oak),
    (TOP - 0.14, SHAFT, Mat::DarkWood),
    (TOP - 0.10, 0.15, Mat::Sack),
    (TOP, 0.15, Mat::DarkWood),
    (TOP + 0.055, 0.12, Mat::Copper),
    (TOP + 0.14, 0.175, Mat::Wicker),
    (TOP + 0.25, 0., Mat::Wicker),
];

fn colour(mat: Mat) -> Color {
    let [r, g, b] = mat.rgb();
    Color::from_rgba(r, g, b, 255)
}

// Pairs of vertices joined along a strip. Only the six-sided post wraps back round.
const STRIP: [u16; 36] = [
    0, 2, 1, 1, 2, 3, 2, 4, 3, 3, 4, 5, 4, 6, 5, 5, 6, 7, 6, 8, 7, 7, 8, 9, 8, 10, 9, 9, 10, 11,
    10, 0, 11, 11, 0, 1,
];

/// Leave these small untextured surfaces in the current batch in both views.
fn draw(vertices: &[Vertex], indices: &[u16]) {
    let gl = unsafe { get_internal_gl() }.quad_gl;
    gl.texture(None);
    gl.draw_mode(DrawMode::Triangles);
    gl.geometry(vertices, indices);
}

// Cache the two views of the post. Translate its vertices on the stack so adjacent
// flags batch together without changing the model matrix or rebuilding the rings.
const BANDS: usize = POST.len() - 1;
struct Post<const N: usize, const I: usize> {
    vertices: [[[Vertex; 2]; N]; BANDS],
    indices: [[u16; I]; BANDS],
}

impl<const N: usize, const I: usize> Post<N, I> {
    fn new(band: impl Fn(Ring, Ring) -> [[Vertex; 2]; N]) -> Self {
        Self {
            vertices: std::array::from_fn(|i| band(POST[i], POST[i + 1])),
            indices: std::array::from_fn(|i| {
                std::array::from_fn(|k| STRIP[k] + (2 * N * i) as u16)
            }),
        }
    }

    fn draw(&self, p: Vec3, scale: f32) {
        let mut bands = self.vertices;
        let vertices = bands.as_flattened_mut().as_flattened_mut();
        for v in vertices.iter_mut() {
            v.position = p + v.position * scale;
        }
        draw(vertices, self.indices.as_flattened());
    }
}

fn on_map(v: Vec3) -> Vec3 {
    // Keep the map's six-pixel hoist at nine pixels above the road.
    let up = 3.35 * v.z + 0.55 * (v.z - BOTTOM).max(0.) + 1.9 * v.y;
    vec3(3.8 * v.x, -up, 0.)
}

static MAP_POST: LazyLock<Post<3, 12>> = LazyLock::new(|| {
    // Two facets, with the sun catching the left edge.
    Post::new(|(z0, r0, mat), (z1, r1, _)| {
        let face = |x, brightness| {
            [(z0, r0), (z1, r1)].map(|(z, r)| {
                let at = on_map(vec3(x * r * 1.45, 0., z.max(0.)));
                Vertex::new2(at, Vec2::ZERO, shade(colour(mat), brightness))
            })
        };
        [face(-1., 0.39), face(-0.3, 1.04), face(1., 0.28)]
    })
});

static WALK_POST: LazyLock<Post<6, 36>> = LazyLock::new(|| {
    const RIM: [Vec2; 6] = [
        Vec2::X,
        vec2(0.5, 0.8660254),
        vec2(-0.5, 0.8660254),
        Vec2::NEG_X,
        vec2(-0.5, -0.8660254),
        vec2(0.5, -0.8660254),
    ];
    Post::new(|(z0, r0, mat), (z1, r1, _)| {
        let slope = vec2(z1 - z0, r0 - r1).normalize();
        let tint = match mat {
            Mat::Granite | Mat::Brownstone => 0.79,
            Mat::Oak | Mat::Wicker => 0.90,
            _ => 1.,
        };
        RIM.map(|dir| {
            let normal = (dir * slope.x).extend(slope.y);
            [(z0, r0), (z1, r1)].map(|(z, r)| {
                // Wood grain runs up the shaft.
                let uv = vec2(z, dir.x * 0.45 + dir.y * 0.32);
                let mut at = (dir * r).extend(z);
                // The socket has one low, chipped shoulder, still sunk into the road.
                if r > 0.2 {
                    at.x += 0.045 * dir.y;
                    at.y *= 0.91;
                    at.z += 0.043 * dir.x;
                }
                let mut v = Vertex::new2(at, uv, shade(colour(mat), tint));
                v.normal = normal.extend(mat.grain() as u8 as f32);
                v
            })
        })
    })
});

pub fn map(p: Vec2, zoom: f32, seed: f32) {
    let at = p.extend(0.);
    cloth(seed, |v| at + on_map(v) * zoom);
    MAP_POST.draw(at, zoom);
}

pub fn walk(p: Vec3, seed: f32) {
    WALK_POST.draw(p, 1.);
    cloth(seed, |v| p + v);
}

/// The breeze reaches the fly after the hoist. The belly bows out between the two
/// hems, so the upper fold catches the light even from the far side of the road.
fn fold(t: f32, u: f32) -> [Vec3; 5] {
    let (wave, lift) = (t - 5.2 * u).sin_cos();
    let bow = 4. * u * (1. - u);
    let centre = vec3(
        HOIST + 1.92 * u,
        0.12 * bow + 0.255 * u * wave,
        (BOTTOM + TOP) * 0.5 - 0.052 * bow + u * (0.145 * lift - 0.065),
    );
    let half = (TOP - BOTTOM) * 0.5 * (1. - u) * (1. + 0.26 * u);
    let top = centre + Vec3::Z * half;
    let ridge = centre + vec3(0., -0.070 * bow, half * (0.30 - 0.48 * u));
    let tuck = centre + vec3(0., 0.018 * bow, -0.56 * half);
    [
        top,
        top.lerp(ridge, 0.15),
        ridge,
        tuck,
        centre - Vec3::Z * half,
    ]
}

fn cloth(seed: f32, project: impl Fn(Vec3) -> Vec3) {
    let t = clock::now() as f32 * 4. + seed;
    let folds: [_; 6] = std::array::from_fn(|i| fold(t, i as f32 / 5.));
    let vertex = |at, n: Vec3, color: Color| Vertex {
        position: project(at),
        normal: n.extend(WALK_THIN),
        color: color.into(),
        uv: Vec2::ZERO,
    };
    let tape = colour(Mat::Bone);
    let binding = [SHAFT, HOIST].map(|x| {
        [
            vertex(vec3(x, 0., TOP), Vec3::Y, tape),
            vertex(vec3(x, 0., BOTTOM), Vec3::Y, shade(tape, 0.82)),
        ]
    });
    draw(binding.as_flattened(), &STRIP[..6]);
    // Share normals along the roll. Break them across the diagonal crease, where
    // the cloth turns under. At the point take the last fold's cross-section.
    let columns: [_; 6] = std::array::from_fn(|i| {
        let [top, rim, ridge, tuck, bottom] = folds[i];
        let along = folds[(i + 1).min(5)][2] - folds[i.saturating_sub(1)][2];
        let [a, _, b, c, d] = folds[i.min(4)];
        let up = along.cross(b - a).normalize();
        let down = along.cross(c - b).normalize();
        let under = along.cross(d - c).normalize();
        let blue = shade(FLAG_BLUE, 1.04 - 0.24 * along.y / along.x);
        let edge = Color::from_vec(blue.to_vec().lerp(WHITE.to_vec(), 0.43));
        [
            [vertex(top, up, edge), vertex(rim, up, shade(edge, 0.91))],
            [
                vertex(rim, up, shade(blue, 1.18)),
                vertex(ridge, up, shade(blue, 1.07)),
            ],
            [
                vertex(ridge, down, shade(blue, 0.93)),
                vertex(tuck, down, shade(blue, 0.82)),
            ],
            [
                vertex(tuck, under, shade(blue, 0.88)),
                vertex(bottom, under, shade(blue, 1.09)),
            ],
        ]
    });
    for i in 0..4 {
        // Four quads and one triangle, tapering to a single point.
        draw(columns.map(|column| column[i]).as_flattened(), &STRIP[..27]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    #[test]
    fn both_posts_reach_the_ground_and_stay_within_the_marker() {
        for (vertices, indices, min, max) in [
            (
                MAP_POST.vertices.as_flattened().as_flattened(),
                MAP_POST.indices.as_flattened(),
                vec3(-1.7, -16., 0.),
                vec3(1.7, 0., 0.),
            ),
            (
                WALK_POST.vertices.as_flattened().as_flattened(),
                WALK_POST.indices.as_flattened(),
                vec3(-0.32, -0.32, -0.21),
                vec3(0.32, 0.32, 4.5),
            ),
        ] {
            assert!(indices.iter().all(|&i| (i as usize) < vertices.len()));
            assert!(vertices.iter().all(|v| {
                v.position.cmpge(min).all() && v.position.cmple(max).all() && v.normal.is_finite()
            }));
        }
        assert!(MAP_POST.vertices[0][0][0].position.y == 0.);
        assert!(WALK_POST.vertices[0].iter().all(|v| v[0].position.z < 0.));
    }

    #[test]
    fn breeze_keeps_the_hoist_fixed_and_the_fly_pointed() {
        let start = fold(0., 0.);
        assert!((start[0].z - TOP).abs() < 1e-5);
        assert!((start[4].z - BOTTOM).abs() < 1e-5);
        for frame in 0..64 {
            let t = frame as f32 * TAU / 64.;
            assert_eq!(fold(t, 0.), start);
            let mut left = start;
            for i in 1..=5 {
                let right = fold(t, i as f32 / 5.);
                assert!(
                    right
                        .iter()
                        .all(|v| v.is_finite() && v.z <= 4.3 && v.z >= 2.7)
                );
                assert!(right[0].x > left[0].x && right[0].x < 2.25);
                assert!(right[0].z - right[4].z < left[0].z - left[4].z);
                assert!(left.windows(2).all(|pair| pair[0].z > pair[1].z));
                left = right;
            }
            assert_eq!(left, [left[0]; 5]);
        }
        assert!(fold(0., 1.)[0].distance(fold(TAU / 2., 1.)[0]) > 0.3);
    }
}
