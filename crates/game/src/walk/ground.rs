//! The same odd-row triangles as the map renderer, in horizontal model units: +x east, +y north
//! (map rows grow south, so their y is negated) and +z up, a right-handed frame like the camera's,
//! so the ground is not seen mirrored.
use macroquad::prelude::*;
use sim::{Map, NodeId, Terrain};

pub const STEP: f32 = 18.0;
const ROW: f32 = STEP * 0.8660254;

pub fn point(map: &Map, n: NodeId) -> Vec3 {
    let (x, y) = map.xy(n);
    vec3(
        (x as f32 + (y % 2) as f32 * 0.5) * STEP,
        -(y as f32) * ROW,
        map.height[n as usize] as f32 * 1.3,
    )
}

fn corners(map: &Map, x: u32, y: u32) -> [NodeId; 4] {
    let a = map.node(x, y);
    [a, a + 1, a + map.w, a + map.w + 1]
}

pub fn surface(map: &Map, p: Vec2) -> Option<(NodeId, f32)> {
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
    let tri = if odd && u > v {
        [(a, 1. - u), (b, u - v), (d, v)]
    } else if odd {
        [(a, 1. - v), (c, v - u), (d, u)]
    } else if u + v < 1. {
        [(a, 1. - u - v), (b, u), (c, v)]
    } else {
        [(b, 1. - v), (c, 1. - u), (d, u + v - 1.)]
    };
    // Equilateral faces: the nearest corner has the largest barycentric weight.
    let nearest = tri.iter().max_by(|a, b| a.1.total_cmp(&b.1))?.0;
    Some((nearest, tri.iter().map(|&(n, w)| point(map, n).z * w).sum()))
}

pub fn meshes(map: &Map) -> Vec<Mesh> {
    let mut out = Vec::new();
    let mut mesh = Mesh {
        vertices: vec![],
        indices: vec![],
        texture: None,
    };
    for y in 0..map.h - 1 {
        for x in 0..map.w - 1 {
            let [a, b, c, d] = corners(map, x, y);
            let tris = if y % 2 == 0 {
                [[a, b, c], [b, d, c]]
            } else {
                [[a, d, c], [a, b, d]]
            };
            for t in tris {
                let [a, b, c] = t.map(|n| point(map, n));
                // Rows run south, so the winding is clockwise seen from above: take the upward side.
                let normal = (b - a).cross(c - a).normalize();
                let normal = if normal.z < 0. { -normal } else { normal };
                for n in t {
                    let i = n as usize;
                    let rgb = match map.terrain[i] {
                        Terrain::Water => [77, 148, 161],
                        Terrain::Grass if map.neighbors(n).any(|m| map.terrain[m as usize] == Terrain::Water) => [177, 177, 117],
                        Terrain::Grass => [138, 164, 88],
                        Terrain::Mountain => [151, 146, 129],
                    };
                    let col = Color::from_rgba(rgb[0], rgb[1], rgb[2], 255);
                    let light = 0.76 + normal.dot(super::scene::SUN).max(0.) * 0.22 + crate::hash01(n) * 0.11;
                    mesh.indices.push(mesh.vertices.len() as u16);
                    let mut v = Vertex::new2(point(map, n), Vec2::ZERO, crate::shade(col, light));
                    v.normal.w = -1.; // Ground grain in the scene material.
                    mesh.vertices.push(v);
                }
                if mesh.indices.len() >= 4800 {
                    out.push(mesh);
                    mesh = Mesh {
                        vertices: vec![],
                        indices: vec![],
                        texture: None,
                    };
                }
            }
        }
    }
    if !mesh.indices.is_empty() {
        out.push(mesh);
    }
    out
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
        assert!(facing.cross(Vec3::Z).dot(point(&map, east) - point(&map, here)) > 0.);
    }
}
