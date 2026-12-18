//! The same odd-row triangles as the map renderer, in horizontal model units: +x east, +y north
//! (map rows grow south, so their y is negated) and +z up, a right-handed frame like the camera's,
//! so the ground is not seen mirrored.
use super::regions::Look;
use macroquad::prelude::*;
use sim::{Map, NodeId, Terrain};

pub const STEP: f32 = 18.0;
pub(super) const ROW: f32 = STEP * 0.8660254;

pub fn point(map: &Map, n: NodeId) -> Vec3 {
    let (x, y) = map.xy(n);
    vec3(
        (x as f32 + (y % 2) as f32 * 0.5) * STEP,
        -(y as f32) * ROW,
        map.height[n as usize] as f32 * 1.3,
    )
}

/// Where a building on `n` stands: on the highest ground under its square footprint, `half`
/// out from the node and turned as the models are (`yaw`), so on a slope no corner hangs in the
/// air; the walk lays a stone footing down to the ground round it ([`rim`]).
pub fn footing(map: &Map, n: NodeId, half: f32, yaw: f32) -> Vec3 {
    let center = point(map, n);
    let top = rim(map, center.truncate(), half, yaw)
        .iter()
        .fold(center.z, |z, p| z.max(p.z));
    center.truncate().extend(top)
}

/// The ground round the square `half` out from `center` turned by `yaw`, sampled finely enough to
/// follow the terrain's creases. A square no wider than a node's ring of faces peaks at its node
/// or on this rim.
/// A fixed array, not a `Vec`: the walk samples it for every building every frame.
pub fn rim(map: &Map, center: Vec2, half: f32, yaw: f32) -> [Vec3; 4 * RIM_PER_SIDE] {
    let turn = Vec2::from_angle(yaw);
    let corners = [vec2(-1., -1.), vec2(1., -1.), vec2(1., 1.), vec2(-1., 1.)];
    std::array::from_fn(|i| {
        let (side, t) = (
            i / RIM_PER_SIDE,
            (i % RIM_PER_SIDE) as f32 / RIM_PER_SIDE as f32,
        );
        let p = center + turn.rotate(corners[side].lerp(corners[(side + 1) % 4], t) * half);
        p.extend(surface(map, p).map_or(0., |(_, z)| z))
    })
}

const RIM_PER_SIDE: usize = 6;

fn corners(map: &Map, x: u32, y: u32) -> [NodeId; 4] {
    let a = map.node(x, y);
    [a, a + 1, a + map.w, a + map.w + 1]
}

/// The node nearest `p` and the height of the land drawn there (sunk to the bed under water).
pub fn surface(map: &Map, p: Vec2) -> Option<(NodeId, f32)> {
    let tri = face(map, p)?;
    // Equilateral faces: the nearest corner has the largest barycentric weight.
    let nearest = tri.iter().max_by(|a, b| a.1.total_cmp(&b.1))?.0;
    Some((
        nearest,
        tri.iter().map(|&(n, w)| ground(map, n).z * w).sum(),
    ))
}

/// The level of the water over `p`, if it lies under water: walking, picking and drawing
/// agree where the shore is.
pub fn water(map: &Map, p: Vec2) -> Option<f32> {
    let tri = face(map, p)?;
    let level = level(map, tri.map(|(n, _)| n))?;
    let land: f32 = tri.iter().map(|&(n, w)| ground(map, n).z * w).sum();
    (land < level).then_some(level)
}

fn wet(map: &Map, n: NodeId) -> bool {
    map.terrain[n as usize] == Terrain::Water
}

/// A node as the ground is drawn: water nodes sunk to their bed.
fn ground(map: &Map, n: NodeId) -> Vec3 {
    point(map, n)
        - if wet(map, n) {
            Vec3::Z * BED
        } else {
            Vec3::ZERO
        }
}

/// The water's level over a face that touches water: at the surface of its lowest water node.
fn level(map: &Map, t: [NodeId; 3]) -> Option<f32> {
    t.iter()
        .filter(|&&n| wet(map, n))
        .map(|&n| point(map, n).z - SURFACE)
        .reduce(f32::min)
}

/// The face under `p` and each corner's barycentric weight.
pub(super) fn face(map: &Map, p: Vec2) -> Option<[(NodeId, f32); 3]> {
    let row = -p.y / ROW;
    let y = row.floor() as i32;
    if !(0..map.h as i32 - 1).contains(&y) {
        return None;
    }
    let v = row.fract();
    let odd = y % 2 == 1;
    let col = p.x / STEP - 0.5 * if odd { 1.0 - v } else { v };
    let x = col.floor() as i32;
    if !(0..map.w as i32 - 1).contains(&x) {
        return None;
    }
    let u = col.fract();
    let [a, b, c, d] = corners(map, x as u32, y as u32);
    Some(if odd && u > v {
        [(a, 1. - u), (b, u - v), (d, v)]
    } else if odd {
        [(a, 1. - v), (c, v - u), (d, u)]
    } else if u + v < 1. {
        [(a, 1. - u - v), (b, u), (c, v)]
    } else {
        [(b, 1. - v), (c, 1. - u), (d, u + v - 1.)]
    })
}

/// How far below its node a water node's bed lies, and the water's surface: under the lowest
/// shore (water and the grass beside it share a height), so the water meets the bank on the
/// slope down to the bed, and no blue runs up the bank.
const BED: f32 = 1.3;
const SURFACE: f32 = 0.25;

fn triangles(map: &Map, x: u32, y: u32) -> [[NodeId; 3]; 2] {
    let [a, b, c, d] = corners(map, x, y);
    if y.is_multiple_of(2) {
        [[a, b, c], [b, d, c]]
    } else {
        [[a, d, c], [a, b, d]]
    }
}

/// Terrain receivers for a building shadow, including triangles across a row boundary.
pub(super) fn nearby_faces(map: &Map, node: NodeId, half: f32, mut draw: impl FnMut([Vec3; 3])) {
    let (cx, cy) = map.xy(node);
    let at = point(map, node).truncate();
    let reach = half * std::f32::consts::SQRT_2;
    let r = (reach / ROW).ceil() as u32 + 1;
    for y in cy.saturating_sub(r)..(cy + r).min(map.h - 1) {
        for x in cx.saturating_sub(r)..(cx + r).min(map.w - 1) {
            for nodes in triangles(map, x, y) {
                let tri = nodes.map(|n| ground(map, n));
                let centre = (tri[0] + tri[1] + tri[2]).truncate() / 3.;
                if centre.distance_squared(at) < (reach + STEP * 0.6).powi(2) {
                    draw(tri);
                }
            }
        }
    }
}

pub(super) fn meshes(map: &Map, looks: &[Look]) -> Vec<Mesh> {
    let mut out = Vec::new();
    let mut land = Meshes::default();
    let mut water = Meshes::default();
    for y in 0..map.h - 1 {
        for x in 0..map.w - 1 {
            for t in triangles(map, x, y) {
                let ground = |n: NodeId| ground(map, n);
                let [a, b, c] = t.map(ground);
                // Rows run south, so the winding is clockwise seen from above: take the upward side.
                let normal = (b - a).cross(c - a).normalize();
                let normal = if normal.z < 0. { -normal } else { normal };
                for n in t {
                    land.push(&mut out, ground(n), tint(map, looks, n), normal);
                }
                // The water over every face that touches it, level, at the surface of its
                // lowest water node.
                if let Some(level) = level(map, t) {
                    for n in t {
                        let ripple = 0.95 + crate::hash01(n.wrapping_mul(31)) * 0.08;
                        water.push(
                            &mut out,
                            point(map, n).truncate().extend(level),
                            crate::shade(Color::from_rgba(77, 148, 161, 255), ripple),
                            Vec3::ZERO,
                        );
                    }
                }
            }
        }
    }
    land.finish(&mut out);
    water.finish(&mut out);
    out
}

/// The colour the ground is drawn in at node `n`.
fn tint(map: &Map, looks: &[Look], n: NodeId) -> Color {
    let i = n as usize;
    let grass = looks[i].grass;
    let tint = grass - vec3(138., 164., 88.);
    let rgb = match map.terrain[i] {
        // Keep the wet bed, sandy bank and rock readable under the regional tint.
        Terrain::Water => vec3(146., 146., 104.),
        Terrain::Grass if map.neighbors(n).any(|m| wet(map, m)) => {
            vec3(177., 177., 117.) + tint * 0.35
        }
        Terrain::Grass => grass,
        Terrain::Mountain => vec3(151., 146., 129.) + tint * 0.35,
    } / 255.;
    crate::shade(
        Color::new(rgb.x, rgb.y, rgb.z, 1.),
        0.94 + crate::hash01(n) * 0.11,
    )
}

/// The ground's colour at `p` as drawn (blended between its face's corners) and that face's
/// normal, so what lies on the ground can fade into it without a seam.
pub(super) fn color_at(map: &Map, looks: &[Look], p: Vec2) -> Option<(Vec3, Vec3)> {
    let tri = face(map, p)?;
    let rgb = tri.iter().fold(Vec3::ZERO, |sum, &(n, w)| {
        let c = tint(map, looks, n);
        sum + vec3(c.r, c.g, c.b) * w
    });
    let [a, b, c] = tri.map(|(n, _)| ground(map, n));
    let normal = (b - a).cross(c - a).normalize_or_zero();
    Some((rgb, if normal.z < 0. { -normal } else { normal }))
}

/// Ground faces, a vertex each corner (flat shaded), split into meshes small enough for the
/// batcher.
#[derive(Default)]
struct Meshes(Option<Mesh>);

impl Meshes {
    fn push(&mut self, out: &mut Vec<Mesh>, at: Vec3, color: Color, normal: Vec3) {
        let mesh = self.0.get_or_insert_with(|| Mesh {
            vertices: vec![],
            indices: vec![],
            texture: None,
        });
        mesh.indices.push(mesh.vertices.len() as u16);
        let mut v = Vertex::new2(at, Vec2::ZERO, color);
        v.normal = normal.extend(-1.); // Ground grain in the scene material.
        mesh.vertices.push(v);
        if mesh.indices.len() >= 4800 {
            out.extend(self.0.take());
        }
    }

    fn finish(&mut self, out: &mut Vec<Mesh>) {
        out.extend(self.0.take().filter(|m| !m.indices.is_empty()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picking_and_eye_height_follow_both_diagonals_of_the_rendered_ground() {
        let map = Map::generate(32, 32, 7);
        for row in [10, 11] {
            let [a, b, c, d] = corners(&map, 12, row);
            let faces = if row % 2 == 0 {
                [[a, b, c], [b, d, c]]
            } else {
                [[a, b, d], [a, d, c]]
            };
            for face in faces {
                for k in 0..3 {
                    let [first, second, third] = [0, 1, 2].map(|i| point(&map, face[(k + i) % 3]));
                    let p = first * 0.58 + second * 0.3 + third * 0.12;
                    let (nearest, z) = surface(&map, p.truncate()).unwrap();
                    assert_eq!(nearest, face[k]);
                    assert!((z - p.z).abs() < 0.001);
                }
            }
        }
        assert!(surface(&map, vec2(-2., 30.)).is_none());
    }

    /// East on the map is +x and north +y: with z up that is the camera's right-handed frame, so
    /// facing north puts east on the right of the screen.
    #[test]
    fn the_ground_is_not_mirrored() {
        let map = Map::generate(32, 32, 7);
        let (here, east, south) = (map.node(10, 10), map.node(11, 10), map.node(10, 12));
        assert!(point(&map, east).x > point(&map, here).x);
        assert!(point(&map, south).y < point(&map, here).y);
        let facing = Vec3::Y;
        // macroquad's look_at_rh: the screen's right is forward × up.
        assert!(
            facing
                .cross(Vec3::Z)
                .dot(point(&map, east) - point(&map, here))
                > 0.
        );
    }
}
