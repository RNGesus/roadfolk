//! Surface looks shared by the bakers: how bright a face is for its direction, and the "flat"
//! colouring, i.e. one even colour per material with detail drawn at pixel scale (board seams,
//! stone courses, roof rows) instead of a different shade on every voxel.

use crate::{hash, Mat};

/// Brightness of a surface facing `n` (unit, outward): tops brightest, the left (+y) faces a
/// little darker, the right (+x) faces darkest, blended smoothly for slanted and curved surfaces.
/// Axis-aligned faces get exactly the voxel baker's values.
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

/// The flat colour of `mat` at the point `p` (model units) on a surface facing `n`. Materials
/// without a pattern of their own (glass, cloth, metal, skin...) keep `voxel`, the colour the model
/// gave that voxel, so deliberate shade choices survive.
pub fn flat_color(mat: Mat, voxel: [u8; 3], p: [f32; 3], n: [f32; 3]) -> [f32; 3] {
    let len = mat.ramp().len() as f32;
    let base = (len - 1.0) * 0.6;
    let rnd = |a: f32, b: f32, c: f32| (hash(a.floor() as i32, b.floor() as i32, c.floor() as i32, mat as u32 + 101) % 1000) as f32 / 1000.0 - 0.5;
    let upright = n[2].abs() < 0.6;
    // Horizontal position along the face (along y on an x-facing face, along x otherwise).
    let u = if n[0].abs() > n[1].abs() { p[1] } else { p[0] };
    let (z, fz) = (p[2], p[2].rem_euclid(1.0));
    let (i, k) = match mat {
        Mat::Plank if upright => {
            // Boards one unit high, a dark seam under each, each board a little different.
            let row = z.floor();
            (base + rnd(row, ((u + row * 1.7) / 3.0).floor(), 0.0) * 1.2, if fz < 0.2 { 0.8 } else { 1.0 })
        }
        Mat::Plank => (base + rnd(p[0] * 0.5, p[1], 1.0) * 0.8, if p[1].rem_euclid(1.0) < 0.2 { 0.85 } else { 1.0 }),
        Mat::Stone | Mat::Sandstone => {
            // Courses one unit high of stones 1.6 long, joints staggered.
            let (row, along) = if upright { (z.floor(), u + z.floor() * 0.8) } else { (p[1].floor(), p[0] + p[1].floor() * 0.8) };
            let joint = (if upright { fz } else { p[1].rem_euclid(1.0) }) < 0.18 || (along / 1.6).rem_euclid(1.0) < 0.1;
            (base + rnd(row, (along / 1.6).floor(), 2.0) * 1.4, if joint { 0.82 } else { 1.0 })
        }
        Mat::DarkTile => {
            // Channels of round tiles running down the slope, a dark gap between them, and a
            // faint break every row.
            let along = u / 0.55;
            let gap = along.rem_euclid(1.0) < 0.22;
            let row = (z / 0.9).rem_euclid(1.0) < 0.12;
            (base + rnd(along, z / 0.9, 3.0) * 0.5, if gap { 0.78 } else if row { 0.9 } else { 1.0 })
        }
        Mat::Tile | Mat::Shingle | Mat::Slate | Mat::Thatch => {
            // Rows down the slope; tiles and shingles also break across, staggered.
            let rz = z / 0.7;
            let row = rz.floor();
            let seam = rz.rem_euclid(1.0) < 0.25;
            if mat == Mat::Thatch {
                (base + rnd(u * 2.5, row, 3.0) * 1.0, if seam { 0.86 } else { 1.0 })
            } else {
                let along = u + row * 0.5;
                let brk = along.rem_euclid(1.0) < 0.15;
                (base + rnd(along, row, 3.0) * 0.9, if seam { 0.8 } else if brk { 0.9 } else { 1.0 })
            }
        }
        Mat::Leaves | Mat::Pine | Mat::Palm | Mat::Maple => {
            // Lighter where the foliage faces up, in clumps, with a few dark gaps.
            let clump = rnd(p[0] * 1.3, p[1] * 1.3, p[2] * 1.3);
            let i = (len - 1.0) * (0.3 + 0.45 * n[2].max(0.0)) + clump * 1.4;
            (i, if clump < -0.42 { 0.78 } else { 1.0 })
        }
        Mat::Rock | Mat::Sandrock => {
            // Irregular stones about a unit across, split by dark cracks.
            let (v, gap) = rock_cell(p);
            (base + v * 2.4, if gap < 0.045 { 0.86 } else { 1.0 })
        }
        Mat::Bark | Mat::Beam => (base + rnd(u * 3.0, z * 0.3, 4.0) * 0.9, 1.0),
        // Ringed trunks and jointed canes: a darker band every so often up the stem.
        Mat::PalmWood => (base + rnd(u * 3.0, z * 2.0, 4.0) * 0.6, if z.rem_euclid(0.6) < 0.14 { 0.84 } else { 1.0 }),
        Mat::Bamboo => (base + rnd(u * 3.0, z, 4.0) * 0.4, if z.rem_euclid(1.3) < 0.12 { 0.82 } else { 1.0 }),
        Mat::Adobe => {
            // Mud render: broad soft patches, and here and there a brick showing through.
            let patch = rnd(u * 0.7, z * 0.7, 6.0);
            let brick = rnd((u + (z * 2.0).floor() * 0.5) * 1.0, z * 2.0, 8.0) > 0.42 && upright;
            (base + patch * 0.7 - if brick { 0.55 } else { 0.0 }, 1.0)
        }
        Mat::Plaster => (base + rnd(u * 2.0, z * 2.0, 5.0) * 0.3, 1.0),
        Mat::Yard | Mat::Dirt | Mat::Grain | Mat::Sand => (base + rnd(p[0] * 2.0, p[1] * 2.0, z * 2.0) * 1.0, 1.0),
        _ => return voxel.map(|c| c as f32),
    };
    ramp_at(mat, i).map(|c| c * k)
}

/// The irregular cell of natural rock at `p` (model units): a value from -0.5 to 0.5 for the stone
/// it belongs to, and how far `p` is from the crack to the next stone (0 on the crack). The cells
/// are jittered points about 1.1 units apart, slightly squashed so stones lie a little flat.
pub fn rock_cell(p: [f32; 3]) -> (f32, f32) {
    const CELL: f32 = 1.1;
    let q = [p[0] / CELL, p[1] / CELL, p[2] / (CELL * 0.8)];
    let base = q.map(|v| v.floor() as i32);
    let (mut d1, mut d2, mut id) = (f32::MAX, f32::MAX, 0u32);
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let c = [base[0] + dx, base[1] + dy, base[2] + dz];
                let h = hash(c[0], c[1], c[2], 977);
                let j = |k: u32| ((h >> (k * 8)) & 255) as f32 / 255.0;
                let f = [c[0] as f32 + j(0), c[1] as f32 + j(1), c[2] as f32 + j(2)];
                let d = ((q[0] - f[0]).powi(2) + (q[1] - f[1]).powi(2) + (q[2] - f[2]).powi(2)).sqrt();
                if d < d1 {
                    (d2, d1, id) = (d1, d, h);
                } else if d < d2 {
                    d2 = d;
                }
            }
        }
    }
    ((id >> 24) as f32 / 255.0 - 0.5, (d2 - d1) * 0.5 * CELL)
}
