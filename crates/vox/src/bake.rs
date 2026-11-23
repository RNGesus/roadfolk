//! CPU baker: one ray per pixel through the voxel grid (2:1 isometric, +x to the lower right, +y to
//! the lower left, z up), so visibility is exact and every pixel knows which face it shows.
//!
//! Shading, the same for every model:
//! - fixed face brightness: tops brightest, the left (+y) faces a little darker, the right (+x)
//!   faces darkest, i.e. light from the upper left like the rest of the scene;
//! - ambient occlusion from the neighbouring voxels of each face corner, blended across the face;
//! - shadows the model casts on itself (a second ray towards the sun);
//! - a dark line along the silhouette and a softer one where a nearer part overlaps a farther one.

use crate::{Mat, Model};

/// Screen pixels per voxel step: half the width of a voxel's top diamond...
pub const A: f32 = 4.0;
/// ...and the height of one voxel layer.
pub const H: f32 = 5.0;

/// Towards the sun (upper left on screen, so shadows fall to the right).
const SUN: [f32; 3] = [-0.6, 0.2, 0.78];

pub struct Baked {
    pub width: usize,
    pub height: usize,
    /// Straight RGBA, top row first.
    pub rgba: Vec<u8>,
    /// Only the pixels of the tint material (see [`bake_tinted`]), otherwise transparent.
    pub tint: Option<Vec<u8>>,
    /// Pixel position of the ground centre of the model's footprint (x = w/2, y = d/2, z = 0).
    pub anchor: (f32, f32),
}

impl Baked {
    /// Pixel position of the voxel-space point (x, y, z).
    pub fn project(&self, model: &Model, p: [f32; 3]) -> (f32, f32) {
        project(model, p)
    }
}

pub fn size_of(m: &Model) -> (usize, usize) {
    let w = ((m.w + m.d) as f32 * A) as usize;
    let h = ((m.w + m.d) as f32 * A / 2.0 + m.h as f32 * H) as usize;
    (w, h)
}

pub fn project(m: &Model, p: [f32; 3]) -> (f32, f32) {
    let sx = (p[0] - p[1]) * A + m.d as f32 * A;
    let sy = (p[0] + p[1]) * A / 2.0 - p[2] * H + m.h as f32 * H;
    (sx, sy)
}

pub fn bake(m: &Model) -> Baked {
    bake_tinted(m, None)
}

/// Like [`bake`], and also returns the pixels showing `tint` separately (rendered from the
/// material's neutral shades), so the game can colour them per use, e.g. a worker's shirt.
pub fn bake_tinted(m: &Model, tint: Option<Mat>) -> Baked {
    let (w, h) = size_of(m);
    let k = H / A;
    let dir = [-k, -k, -1.0];
    let sun = normalize(SUN);
    let mut color = vec![[0f32; 3]; w * h];
    let mut depth = vec![f32::INFINITY; w * h];
    let mut tinted = vec![false; w * h];
    for py in 0..h {
        for px in 0..w {
            // Start on the top plane of the box, at this pixel's centre.
            let sx = px as f32 + 0.5 - m.d as f32 * A;
            let sy = py as f32 + 0.5 - m.h as f32 * H;
            let top = m.h as f32;
            let sum = 2.0 * (sy + top * H) / A;
            let diff = sx / A;
            let origin = [(sum + diff) / 2.0, (sum - diff) / 2.0, top];
            let Some(hit) = trace(m, origin, dir) else { continue };
            let axis = hit.axis.unwrap_or(2);
            let p = [origin[0] + dir[0] * hit.t, origin[1] + dir[1] * hit.t, origin[2] + dir[2] * hit.t];
            let c = hit.cell;
            let Some((mat, rgb)) = crate::Mat::of(m.get(c[0], c[1], c[2])) else { continue };
            let mut n = [0i32; 3];
            n[axis] = 1;
            // Face-local coordinates and tangent axes.
            let (t1, t2) = match axis {
                0 => (1, 2),
                1 => (0, 2),
                _ => (0, 1),
            };
            let u = (p[t1] - c[t1] as f32).clamp(0.0, 1.0);
            let v = (p[t2] - c[t2] as f32).clamp(0.0, 1.0);
            let ao = ambient(m, c, n, t1, t2, u, v);
            let face = match axis {
                2 => 1.0,
                1 => 0.84,
                _ => 0.68,
            };
            let eps = 1e-3;
            let start = [p[0] + n[0] as f32 * eps, p[1] + n[1] as f32 * eps, p[2] + n[2] as f32 * eps];
            let lit = if dot(n, sun) > 0.0 && trace(m, start, sun).is_some() { 0.72 } else { 1.0 };
            let s = face * (0.62 + 0.38 * ao) * lit;
            let i = py * w + px;
            color[i] = [rgb[0] as f32 * s, rgb[1] as f32 * s, rgb[2] as f32 * s];
            depth[i] = hit.t;
            tinted[i] = Some(mat) == tint;
        }
    }
    // Lines: the silhouette, and creases where a nearer surface overlaps a farther one.
    let mut rgba = vec![0u8; w * h * 4];
    let mut tint_rgba = tint.map(|_| vec![0u8; w * h * 4]);
    for py in 0..h {
        for px in 0..w {
            let i = py * w + px;
            if !depth[i].is_finite() {
                continue;
            }
            let mut edge = false;
            let mut crease = false;
            for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                let (nx, ny) = (px as i32 + dx, py as i32 + dy);
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    edge = true;
                    continue;
                }
                let d = depth[ny as usize * w + nx as usize];
                if !d.is_finite() {
                    edge = true;
                } else if d < depth[i] - 1.5 {
                    crease = true;
                }
            }
            let k = if edge {
                0.45
            } else if crease {
                0.74
            } else {
                1.0
            };
            let c = color[i];
            let px4 = [(c[0] * k).min(255.0) as u8, (c[1] * k).min(255.0) as u8, (c[2] * k).min(255.0) as u8, 255];
            rgba[i * 4..i * 4 + 4].copy_from_slice(&px4);
            if let (Some(t), true) = (tint_rgba.as_mut(), tinted[i]) {
                t[i * 4..i * 4 + 4].copy_from_slice(&px4);
            }
        }
    }
    let anchor = project(m, [m.w as f32 / 2.0, m.d as f32 / 2.0, 0.0]);
    Baked { width: w, height: h, rgba, tint: tint_rgba, anchor }
}

/// 0 (corner fully enclosed) .. 1 (open), blended across the face.
fn ambient(m: &Model, c: [i32; 3], n: [i32; 3], t1: usize, t2: usize, u: f32, v: f32) -> f32 {
    let o = [c[0] + n[0], c[1] + n[1], c[2] + n[2]];
    let at = |a: i32, b: i32| {
        let mut q = o;
        q[t1] += a;
        q[t2] += b;
        m.solid(q[0], q[1], q[2]) as i32
    };
    let corner = |a: i32, b: i32| {
        let (s1, s2, cc) = (at(a, 0), at(0, b), at(a, b));
        if s1 == 1 && s2 == 1 {
            0.0
        } else {
            (3 - s1 - s2 - cc) as f32 / 3.0
        }
    };
    let (c00, c10, c01, c11) = (corner(-1, -1), corner(1, -1), corner(-1, 1), corner(1, 1));
    let top = c00 + (c10 - c00) * u;
    let bottom = c01 + (c11 - c01) * u;
    top + (bottom - top) * v
}

struct Hit {
    cell: [i32; 3],
    t: f32,
    /// The axis whose boundary the ray crossed into `cell` (`None` if it started there).
    axis: Option<usize>,
}

/// First solid voxel along `origin + t * dir` (t >= 0), clipped to the model's box.
fn trace(m: &Model, origin: [f32; 3], dir: [f32; 3]) -> Option<Hit> {
    let size = [m.w, m.d, m.h];
    let (mut t0, mut t1) = (f32::NEG_INFINITY, f32::INFINITY);
    let mut axis = None;
    for i in 0..3 {
        if dir[i].abs() < 1e-9 {
            if origin[i] < 0.0 || origin[i] > size[i] as f32 {
                return None;
            }
            continue;
        }
        let a = (0.0 - origin[i]) / dir[i];
        let b = (size[i] as f32 - origin[i]) / dir[i];
        let (near, far) = if a < b { (a, b) } else { (b, a) };
        if near > t0 {
            t0 = near;
            axis = Some(i);
        }
        t1 = t1.min(far);
    }
    if t0 < 0.0 {
        t0 = 0.0;
        axis = None;
    }
    if t0 >= t1 {
        return None;
    }
    let mut cell = [0i32; 3];
    let mut next = [f32::INFINITY; 3];
    let mut delta = [f32::INFINITY; 3];
    let mut step = [0i32; 3];
    for i in 0..3 {
        let p = origin[i] + dir[i] * (t0 + 1e-4);
        cell[i] = (p.floor() as i32).clamp(0, size[i] - 1);
        if dir[i] > 0.0 {
            step[i] = 1;
            next[i] = (cell[i] as f32 + 1.0 - origin[i]) / dir[i];
            delta[i] = 1.0 / dir[i];
        } else if dir[i] < 0.0 {
            step[i] = -1;
            next[i] = (cell[i] as f32 - origin[i]) / dir[i];
            delta[i] = -1.0 / dir[i];
        }
    }
    let mut t = t0;
    loop {
        if m.solid(cell[0], cell[1], cell[2]) {
            return Some(Hit { cell, t, axis });
        }
        let i = if next[0] < next[1] && next[0] < next[2] {
            0
        } else if next[1] < next[2] {
            1
        } else {
            2
        };
        if next[i] > t1 {
            return None;
        }
        t = next[i];
        cell[i] += step[i];
        if cell[i] < 0 || cell[i] >= size[i] {
            return None;
        }
        next[i] += delta[i];
        axis = Some(i);
    }
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / l, v[1] / l, v[2] / l]
}

fn dot(n: [i32; 3], v: [f32; 3]) -> f32 {
    n[0] as f32 * v[0] + n[1] as f32 * v[1] + n[2] as f32 * v[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_voxel_shows_three_faces_and_its_outline() {
        let mut m = Model::new(1, 1, 1);
        m.set(0, 0, 0, Mat::Stone.idx(3));
        let b = bake(&m);
        assert_eq!((b.width, b.height), (8, 9));
        let px = |x: usize, y: usize| &b.rgba[(y * b.width + x) * 4..(y * b.width + x) * 4 + 4];
        // Top centre is the brightest face; the left face is lighter than the right one.
        let (top, left, right) = (px(4, 2)[0], px(2, 6)[0], px(5, 6)[0]);
        assert!(top > left && left > right, "{top} {left} {right}");
        // Corners of the image are outside the cube.
        assert_eq!(px(0, 0)[3], 0);
        assert_eq!(b.anchor, (4.0, 9.0 - 2.0));
    }

    #[test]
    fn hidden_voxels_do_not_show() {
        // A wall in front (high x+y) hides a different-coloured voxel behind it.
        let mut m = Model::new(2, 2, 2);
        m.set(0, 0, 0, Mat::Banner.idx(0));
        for (x, y, z) in [(1, 0, 0), (0, 1, 0), (1, 1, 0), (0, 0, 1), (1, 0, 1), (0, 1, 1), (1, 1, 1)] {
            m.set(x, y, z, Mat::Stone.idx(0));
        }
        let b = bake(&m);
        let red = b.rgba.chunks(4).any(|p| p[3] > 0 && p[0] > p[1] + 60);
        assert!(!red, "the enclosed red voxel must be invisible");
    }
}
