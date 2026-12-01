//! Face lighting and palette interpolation for the pixel atlas.

use crate::Mat;

/// Brightness of a surface facing `n` (unit, outward): tops brightest, the left (+y) faces a
/// little darker, the right (+x) faces darkest, blended smoothly for slanted and curved surfaces.
pub fn face_light(n: [f32; 3]) -> f32 {
    let part = |v: f32, pos: f32, neg: f32| v * v * if v > 0.0 { pos } else { neg };
    part(n[2], 1.0, 0.5) + part(n[1], 0.84, 0.75) + part(n[0], 0.68, 0.75)
}

/// A colour between the shades of a material's ramp (`i` from 0 to len - 1, clamped).
pub fn ramp_at(mat: Mat, i: f32) -> [f32; 3] {
    let r = mat.ramp();
    let i = i.clamp(0.0, (r.len() - 1) as f32);
    let (a, f) = (i.floor() as usize, i.fract());
    let b = (a + 1).min(r.len() - 1);
    [0, 1, 2].map(|c| r[a][c] as f32 * (1.0 - f) + r[b][c] as f32 * f)
}
