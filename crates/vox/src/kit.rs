//! The kit of parts every model is assembled from. Boxes are half-open: `x0..x1`, `y0..y1`, `z0..z1`.
//!
//! The visible sides of a model are +x (lower right on screen) and +y (lower left); doors, windows
//! and signs go there.

use crate::{hash, Mat, Model};

/// How shades of a material are spread over a surface.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pat {
    /// One shade (clamped to the ramp).
    Flat(usize),
    /// Random shade per voxel.
    Noise,
    /// Horizontal boards: one shade per board row and length of board.
    Boards,
    /// Vertical boards with darker gaps.
    Battens,
    /// Stone courses two voxels high with staggered joints.
    Masonry,
    /// Roof rows: alternating shades per layer, with a little noise.
    Rows,
    /// Lumps a few voxels across, one shade each, for rock built from small voxels.
    Lumps,
    /// Random shade per voxel from the middle of the ramp only, for broad even surfaces (mud
    /// render, glazed domes) that should not look speckled.
    Soft,
}

pub(crate) fn shade(mat: Mat, pat: Pat, x: i32, y: i32, z: i32, salt: u32) -> usize {
    let n = mat.ramp().len();
    let r = |a: i32, b: i32, c: i32| hash(a, b, c, salt) as usize;
    match pat {
        Pat::Flat(s) => s.min(n - 1),
        Pat::Noise => r(x, y, z) % n,
        Pat::Soft => (1 + r(x, y, z) % 2).min(n - 1),
        Pat::Boards => {
            let along = x + y + z * 5;
            1 + r(z, along.div_euclid(7), 0) % (n - 1).max(1)
        }
        Pat::Battens => {
            if (x + y).rem_euclid(3) == 0 {
                0
            } else {
                1 + r(x + y, 0, z / 4) % (n - 1).max(1)
            }
        }
        Pat::Masonry => {
            let course = z.div_euclid(2);
            let run = x + y + course * 2;
            if run.rem_euclid(3) == 0 && z.rem_euclid(2) == 0 && r(run, course, 1) % 3 != 0 {
                0
            } else {
                1 + r(run.div_euclid(3), course, 2) % (n - 1).max(1)
            }
        }
        Pat::Lumps => {
            let lump = r(x.div_euclid(3) + z.div_euclid(3), y.div_euclid(3) - z.div_euclid(3), z.div_euclid(3));
            if r(x, y, z) % 7 == 0 { lump.wrapping_add(1) % n } else { lump % n }
        }
        Pat::Rows => {
            let base = if z.rem_euclid(2) == 0 { n - 1 } else { n.saturating_sub(2) };
            if r(x, y, z) % 5 == 0 {
                base.saturating_sub(1)
            } else {
                base
            }
        }
    }
}

/// The usual pattern of a material: boards, masonry, roof rows, or noise.
pub fn pat_for(mat: Mat) -> Pat {
    match mat {
        Mat::Plank => Pat::Boards,
        Mat::Stone | Mat::Sandstone => Pat::Masonry,
        Mat::Tile | Mat::Shingle | Mat::Slate | Mat::Thatch | Mat::DarkTile => Pat::Rows,
        Mat::Rock | Mat::Sandrock => Pat::Lumps,
        Mat::Adobe | Mat::Glaze | Mat::Canvas | Mat::Paper => Pat::Soft,
        _ => Pat::Noise,
    }
}

/// One voxel of `mat`, shaded by `pat`.
pub fn put(m: &mut Model, x: i32, y: i32, z: i32, mat: Mat, pat: Pat) {
    m.set(x, y, z, mat.idx(shade(mat, pat, x, y, z, mat as u32)));
}

pub fn fill(m: &mut Model, (x0, y0, z0): (i32, i32, i32), (x1, y1, z1): (i32, i32, i32), mat: Mat, pat: Pat) {
    for z in z0..z1 {
        for y in y0..y1 {
            for x in x0..x1 {
                put(m, x, y, z, mat, pat);
            }
        }
    }
}

pub fn clear(m: &mut Model, (x0, y0, z0): (i32, i32, i32), (x1, y1, z1): (i32, i32, i32)) {
    for z in z0..z1 {
        for y in y0..y1 {
            for x in x0..x1 {
                m.set(x, y, z, 0);
            }
        }
    }
}

/// Hollow walls around `x0..x1 × y0..y1`, one voxel thick.
pub fn walls(m: &mut Model, (x0, y0): (i32, i32), (x1, y1): (i32, i32), z0: i32, z1: i32, mat: Mat, pat: Pat) {
    for z in z0..z1 {
        for x in x0..x1 {
            put(m, x, y0, z, mat, pat);
            put(m, x, y1 - 1, z, mat, pat);
        }
        for y in y0..y1 {
            put(m, x0, y, z, mat, pat);
            put(m, x1 - 1, y, z, mat, pat);
        }
    }
}

/// Dark posts at the four corners.
pub fn corner_posts(m: &mut Model, (x0, y0): (i32, i32), (x1, y1): (i32, i32), z0: i32, z1: i32) {
    for z in z0..z1 {
        for (x, y) in [(x0, y0), (x1 - 1, y0), (x0, y1 - 1), (x1 - 1, y1 - 1)] {
            put(m, x, y, z, Mat::Beam, Pat::Noise);
        }
    }
}

/// Plastered walls in a dark timber frame: corner posts, sill and head beams, a post every few
/// voxels and diagonal braces in the end bays.
pub fn half_timber(m: &mut Model, (x0, y0): (i32, i32), (x1, y1): (i32, i32), z0: i32, z1: i32) {
    walls(m, (x0, y0), (x1, y1), z0, z1, Mat::Plaster, Pat::Noise);
    let beam = |m: &mut Model, x: i32, y: i32, z: i32| put(m, x, y, z, Mat::Beam, Pat::Noise);
    // Perimeter cells in order, as (x, y, position along the wall, wall length).
    let sides: [Vec<(i32, i32)>; 4] = [
        (x0..x1).map(|x| (x, y0)).collect(),
        (x0..x1).map(|x| (x, y1 - 1)).collect(),
        (y0..y1).map(|y| (x0, y)).collect(),
        (y0..y1).map(|y| (x1 - 1, y)).collect(),
    ];
    let h = z1 - z0;
    for side in sides {
        let len = side.len() as i32;
        for (i, &(x, y)) in side.iter().enumerate() {
            let i = i as i32;
            beam(m, x, y, z0);
            beam(m, x, y, z1 - 1);
            if i == 0 || i == len - 1 || (i % 5 == 0 && len - 1 - i >= 3) {
                for z in z0..z1 {
                    beam(m, x, y, z);
                }
            }
            // Braces rising from the corners.
            let from_end = i.min(len - 1 - i);
            if (1..h - 1).contains(&from_end) && from_end <= 2 {
                beam(m, x, y, z0 + from_end);
            }
        }
    }
}

/// A gable roof over `x0..x1 × y0..y1` starting at height `z0`, ridge along x (`along_x`) or y.
/// The roof overhangs by `oh`; the triangular gable ends are filled with `gable`.
#[allow(clippy::too_many_arguments)]
pub fn gable_roof(
    m: &mut Model,
    (x0, y0): (i32, i32),
    (x1, y1): (i32, i32),
    z0: i32,
    along_x: bool,
    oh: i32,
    mat: Mat,
    gable: (Mat, Pat),
) {
    // Work in (along, across) and map back.
    let (a0, a1, c0, c1) = if along_x { (x0, x1, y0, y1) } else { (y0, y1, x0, x1) };
    let xy = |a: i32, c: i32| if along_x { (a, c) } else { (c, a) };
    let ridge_dark = mat.ramp().len().saturating_sub(4);
    for k in 0.. {
        let (lo, hi) = (c0 - oh + k, c1 + oh - k);
        if lo >= hi {
            break;
        }
        let z = z0 + k;
        for a in a0 - oh..a1 + oh {
            for c in lo..hi {
                let (x, y) = xy(a, c);
                let edge = c == lo || c == hi - 1;
                if hi - lo <= 2 {
                    m.set(x, y, z, mat.idx(ridge_dark));
                } else if edge {
                    put(m, x, y, z, mat, Pat::Rows);
                } else if (a0..a1).contains(&a) && (c0..c1).contains(&c) {
                    put(m, x, y, z, gable.0, gable.1);
                }
            }
        }
    }
}

/// A solid upright cylinder of radius `r` around (`cx`, `cy`) (cell coordinates, may be fractional).
pub fn cylinder(m: &mut Model, (cx, cy): (f32, f32), r: f32, z0: i32, z1: i32, mat: Mat, pat: Pat) {
    for z in z0..z1 {
        disc(m, (cx, cy), r, z, |m, x, y| put(m, x, y, z, mat, pat));
    }
}

fn disc(m: &mut Model, (cx, cy): (f32, f32), r: f32, _z: i32, mut f: impl FnMut(&mut Model, i32, i32)) {
    let (lo_x, hi_x) = ((cx - r).floor() as i32, (cx + r).ceil() as i32);
    let (lo_y, hi_y) = ((cy - r).floor() as i32, (cy + r).ceil() as i32);
    for y in lo_y..hi_y {
        for x in lo_x..hi_x {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            if dx * dx + dy * dy <= r * r {
                f(m, x, y);
            }
        }
    }
}

/// A pointed cone roof: radius `r` at `z0`, narrowing to a point.
pub fn cone_roof(m: &mut Model, c: (f32, f32), r: f32, z0: i32, mat: Mat) {
    let levels = (r * 1.6).ceil() as i32;
    for k in 0..levels {
        let rk = r * (1.0 - k as f32 / levels as f32) + 0.35;
        let z = z0 + k;
        disc(m, c, rk, z, |m, x, y| put(m, x, y, z, mat, Pat::Rows));
    }
}

/// Battlements: every other voxel of the outer ring of the `x0..x1 × y0..y1` box raised at `z`.
pub fn battlements(m: &mut Model, (x0, y0): (i32, i32), (x1, y1): (i32, i32), z: i32, mat: Mat) {
    for x in x0..x1 {
        for y in y0..y1 {
            let ring = x == x0 || y == y0 || x == x1 - 1 || y == y1 - 1;
            if ring && (x + y).rem_euclid(2) == 0 {
                put(m, x, y, z, mat, Pat::Masonry);
            }
        }
    }
}

/// Battlements on a round tower.
pub fn round_battlements(m: &mut Model, c: (f32, f32), r: f32, z: i32, mat: Mat) {
    disc(m, c, r, z, |m, x, y| {
        let (dx, dy) = (x as f32 + 0.5 - c.0, y as f32 + 0.5 - c.1);
        if (dx * dx + dy * dy).sqrt() > r - 1.0 && (x + y).rem_euclid(2) == 0 {
            put(m, x, y, z, mat, Pat::Masonry);
        }
    });
}

/// Which visible wall: the +x face (lower right) or the +y face (lower left).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    PosX,
    PosY,
}

/// Cell on the wall plane `plane` of `side`, at position `along` and height `z`.
fn wall_cell(side: Side, plane: i32, along: i32) -> (i32, i32) {
    match side {
        Side::PosX => (plane, along),
        Side::PosY => (along, plane),
    }
}

/// A door set one voxel into the wall whose outer plane is `plane`: battened planks in a dark frame.
pub fn door(m: &mut Model, side: Side, plane: i32, at: i32, z0: i32, w: i32, h: i32) {
    let inward = |(x, y): (i32, i32)| match side {
        Side::PosX => (x - 1, y),
        Side::PosY => (x, y - 1),
    };
    for z in z0..z0 + h {
        for a in at..at + w {
            let (x, y) = wall_cell(side, plane, a);
            m.set(x, y, z, 0);
            let (ix, iy) = inward((x, y));
            put(m, ix, iy, z, Mat::Beam, Pat::Battens);
        }
    }
    // Lintel
    for a in at - 1..at + w + 1 {
        let (x, y) = wall_cell(side, plane, a);
        put(m, x, y, z0 + h, Mat::Beam, Pat::Flat(0));
    }
}

/// A small window: dark glass under a beam lintel, over a light sill.
pub fn window(m: &mut Model, side: Side, plane: i32, at: i32, z0: i32, w: i32, h: i32) {
    for a in at..at + w {
        for z in z0..z0 + h {
            let (x, y) = wall_cell(side, plane, a);
            m.set(x, y, z, Mat::Dark.idx(((a + z) % 2) as usize));
        }
        let (x, y) = wall_cell(side, plane, a);
        put(m, x, y, z0 + h, Mat::Beam, Pat::Flat(1));
        put(m, x, y, z0 - 1, Mat::Plank, Pat::Flat(3));
    }
}

/// A stone chimney with a dark mouth.
pub fn chimney(m: &mut Model, x: i32, y: i32, z0: i32, z1: i32) {
    for z in z0..z1 {
        put(m, x, y, z, Mat::Stone, Pat::Masonry);
    }
    m.set(x, y, z1, Mat::Dark.idx(0));
}

/// One log lying along x or y: bark with light cut ends.
pub fn log(m: &mut Model, (x, y, z): (i32, i32, i32), len: i32, along_x: bool) {
    for i in 0..len {
        let (lx, ly) = if along_x { (x + i, y) } else { (x, y + i) };
        let end = i == 0 || i == len - 1;
        if end {
            put(m, lx, ly, z, Mat::LogEnd, Pat::Noise);
        } else {
            put(m, lx, ly, z, Mat::Bark, Pat::Noise);
        }
    }
}

/// A stacked pyramid of logs, `rows` logs wide at the bottom.
pub fn log_pile(m: &mut Model, (x, y, z): (i32, i32, i32), len: i32, along_x: bool, rows: i32) {
    for layer in 0..rows {
        for i in 0..rows - layer {
            let off = i + layer / 2;
            let p = if along_x { (x, y + off, z + layer) } else { (x + off, y, z + layer) };
            log(m, p, len, along_x);
        }
    }
}

/// A neat stack of sawn planks.
pub fn plank_stack(m: &mut Model, (x, y, z): (i32, i32, i32), (w, d): (i32, i32), layers: i32) {
    for k in 0..layers {
        for j in 0..d {
            for i in 0..w {
                m.set(x + i, y + j, z + k, Mat::Plank.idx(if k % 2 == 0 { 3 } else { 2 }));
            }
        }
    }
}

/// A big circular saw blade standing upright in the x–z plane at `y`, centred on (`cx`, `cz`),
/// with teeth around the rim, four slots and a dark hub.
pub fn saw_blade(m: &mut Model, cx: f32, y: i32, cz: f32, r: f32) {
    saw_blade_turned(m, cx, y, cz, r, 0.0);
}

/// [`saw_blade`] turned by `turn` radians (the frames of a spinning saw).
pub fn saw_blade_turned(m: &mut Model, cx: f32, y: i32, cz: f32, r: f32, turn: f32) {
    let (lo, hi) = ((cx - r - 1.0).floor() as i32, (cx + r + 1.0).ceil() as i32);
    let (zlo, zhi) = ((cz - r - 1.0).floor() as i32, (cz + r + 1.0).ceil() as i32);
    for z in zlo..zhi {
        for x in lo..hi {
            let (dx, dz) = (x as f32 + 0.5 - cx, z as f32 + 0.5 - cz);
            let d = (dx * dx + dz * dz).sqrt();
            let angle = dz.atan2(dx) - turn;
            let tooth = ((angle / std::f32::consts::TAU * 16.0).rem_euclid(1.0)) < 0.5;
            // Expansion slots: four short dark cuts in from the rim, so the turning shows.
            let quarter = (angle / std::f32::consts::TAU * 4.0).rem_euclid(1.0);
            let slot = (quarter < 0.06 || quarter > 0.94) && d > r - 2.6 && d < r - 0.6;
            if d < 0.8 || slot {
                m.set(x, y, z, Mat::Dark.idx(0));
            } else if d <= r {
                // Steel body with a polished rim.
                let s = if d > r - 0.9 { 3 } else { 2 - ((x + z).rem_euclid(5) == 0) as usize };
                m.set(x, y, z, Mat::Iron.idx(s));
            } else if d <= r + 0.9 && tooth {
                m.set(x, y, z, Mat::Iron.idx(3));
            }
        }
    }
}

/// A banner on a pole, the cloth hanging towards +x.
pub fn banner(m: &mut Model, (x, y, z0): (i32, i32, i32), pole: i32, cloth: (i32, i32)) {
    for z in z0..z0 + pole {
        put(m, x, y, z, Mat::Beam, Pat::Flat(0));
    }
    m.set(x, y, z0 + pole, Mat::Gold.idx(1));
    for dz in 0..cloth.1 {
        for dx in 1..=cloth.0 {
            m.set(x + dx, y, z0 + pole - 1 - dz, Mat::Banner.idx(((dx + dz) % 2) as usize));
        }
    }
}

/// A chopping block with an axe stuck in it.
pub fn chopping_block(m: &mut Model, (x, y): (i32, i32)) {
    put(m, x, y, 0, Mat::Bark, Pat::Noise);
    put(m, x, y, 1, Mat::LogEnd, Pat::Flat(1));
    m.set(x, y, 2, Mat::Iron.idx(2));
    m.set(x, y + 1, 2, Mat::Beam.idx(2));
    m.set(x, y + 2, 3, Mat::Beam.idx(2));
}

/// A yard of packed earth on the ground layer: the box `(x0, y0)..(x1, y1)` with its corners rounded
/// by `round` and a ragged rim, mottled, with a few darker scuffs. Ground already laid (fields,
/// rails, water) is kept.
pub fn yard(m: &mut Model, (x0, y0): (i32, i32), (x1, y1): (i32, i32), round: f32, seed: u32) {
    let (cx, cy) = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
    let (hx, hy) = ((x1 - x0) as f32 / 2.0 - round, (y1 - y0) as f32 / 2.0 - round);
    for y in y0..y1 {
        for x in x0..x1 {
            // Distance outside the inner box, i.e. a rounded rectangle of radius `round`.
            let dx = ((x as f32 + 0.5 - cx).abs() - hx).max(0.0);
            let dy = ((y as f32 + 0.5 - cy).abs() - hy).max(0.0);
            let out = (dx * dx + dy * dy).sqrt() - round;
            let h = hash(x, y, 0, seed);
            if m.get_ground(x, y) != 0 || out > 0.0 || (out > -1.0 && h.is_multiple_of(3)) {
                continue;
            }
            let shade = match h % 11 {
                0 if out < -2.0 => 0,
                1..=3 => 1,
                4 if out < -2.0 => 3,
                _ => 2,
            };
            m.set_ground(x, y, Mat::Yard.idx(shade));
        }
    }
}

/// A lighter, well-trodden path on the ground layer from `(x, y)` along +x (`along_x`) or +y to the
/// edge of the model, `w` cells wide: where the door leads to the flag.
pub fn trodden_path(m: &mut Model, (x, y): (i32, i32), w: i32, along_x: bool) {
    let len = if along_x { m.w - x } else { m.d - y };
    for i in 0..len {
        for j in 0..w {
            let (px, py) = if along_x { (x + i, y + j) } else { (x + j, y + i) };
            let edge = j == 0 || j == w - 1;
            if edge && hash(px, py, 1, 9).is_multiple_of(3) {
                continue;
            }
            m.set_ground(px, py, Mat::Yard.idx(if edge { 2 } else { 3 }));
        }
    }
}

/// Wall finishes for [`cottage`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wall {
    /// Horizontal boards with dark corner posts.
    Planks,
    /// Vertical boards with dark corner posts.
    Battens,
    /// Plaster in a timber frame.
    Timber,
    /// Whitewashed plaster.
    Plaster,
    Stone,
    /// Stacked logs with their ends showing at the corners.
    Logs,
}

/// The common house: a stone footing, walls `wall_h` high on `a..b`, and a gable roof of `roof`
/// with its ridge along x or y. Returns the height where the roof starts.
pub fn cottage(m: &mut Model, a: (i32, i32), b: (i32, i32), wall_h: i32, wall: Wall, roof: Mat, along_x: bool) -> i32 {
    fill(m, (a.0, a.1, 0), (b.0, b.1, 1), Mat::Stone, Pat::Masonry);
    let top = 1 + wall_h;
    let gable = match wall {
        Wall::Planks => {
            walls(m, a, b, 1, top, Mat::Plank, Pat::Boards);
            corner_posts(m, a, b, 1, top);
            (Mat::Plank, Pat::Boards)
        }
        Wall::Battens => {
            walls(m, a, b, 1, top, Mat::Plank, Pat::Battens);
            corner_posts(m, a, b, 1, top);
            (Mat::Plank, Pat::Battens)
        }
        Wall::Timber => {
            half_timber(m, a, b, 1, top);
            (Mat::Plaster, Pat::Noise)
        }
        Wall::Plaster => {
            walls(m, a, b, 1, top, Mat::Plaster, Pat::Noise);
            (Mat::Plaster, Pat::Noise)
        }
        Wall::Stone => {
            walls(m, a, b, 1, top, Mat::Stone, Pat::Masonry);
            (Mat::Stone, Pat::Masonry)
        }
        Wall::Logs => {
            walls(m, a, b, 1, top, Mat::Bark, Pat::Noise);
            for z in 1..top {
                for (x, y) in [(a.0, a.1), (b.0 - 1, a.1), (a.0, b.1 - 1), (b.0 - 1, b.1 - 1)] {
                    put(m, x, y, z, if z % 2 == 0 { Mat::LogEnd } else { Mat::Bark }, Pat::Noise);
                }
            }
            (Mat::Bark, Pat::Noise)
        }
    };
    gable_roof(m, a, b, top, along_x, 1, roof, gable);
    top
}

/// A rail fence around `a..b` at ground level: posts every third cell and a rail between them.
/// Cells where `gate(x, y)` is true are left open.
pub fn fence(m: &mut Model, (x0, y0): (i32, i32), (x1, y1): (i32, i32), gate: impl Fn(i32, i32) -> bool) {
    for y in y0..y1 {
        for x in x0..x1 {
            let ring = x == x0 || y == y0 || x == x1 - 1 || y == y1 - 1;
            if !ring || gate(x, y) {
                continue;
            }
            let corner = (x == x0 || x == x1 - 1) && (y == y0 || y == y1 - 1);
            if corner || (x + y).rem_euclid(3) == 0 {
                put(m, x, y, 0, Mat::Beam, Pat::Noise);
                put(m, x, y, 1, Mat::Beam, Pat::Noise);
                put(m, x, y, 2, Mat::Beam, Pat::Flat(0));
            } else {
                put(m, x, y, 1, Mat::Plank, Pat::Flat(1));
            }
        }
    }
}

/// A barrel standing at (x, y, z): two voxels of staves with a dark hoop between.
pub fn barrel(m: &mut Model, (x, y, z): (i32, i32, i32)) {
    m.set(x, y, z, Mat::Plank.idx(1));
    m.set(x, y, z + 1, Mat::Beam.idx(0));
    m.set(x, y, z + 2, Mat::Plank.idx(2));
}

/// A wooden crate, `s` voxels on a side.
pub fn crate_box(m: &mut Model, (x, y, z): (i32, i32, i32), s: i32) {
    fill(m, (x, y, z), (x + s, y + s, z + s), Mat::Plank, Pat::Battens);
}

/// A sack of grain or flour.
pub fn sack(m: &mut Model, (x, y, z): (i32, i32, i32)) {
    m.set(x, y, z, Mat::Plaster.idx(0));
    m.set(x, y, z + 1, Mat::Plaster.idx(1));
}

/// A rough cone-shaped heap of `mat` (coal, ore, hay, coins...), radius `r`, `h` high.
pub fn heap(m: &mut Model, (cx, cy): (f32, f32), r: f32, h: i32, mat: Mat) {
    for z in 0..h {
        let rz = r * (1.0 - z as f32 / h as f32) + 0.3;
        disc(m, (cx, cy), rz, z, |m, x, y| {
            if z == 0 || !hash(x, y, z, 31).is_multiple_of(5) {
                put(m, x, y, z, mat, Pat::Noise);
            }
        });
    }
}

/// A lumpy rock outcrop: an ellipsoid around `c` with radii `r`, its surface pushed in and out,
/// with tufts of grass on top.
pub fn rock_mass(m: &mut Model, c: (f32, f32, f32), r: (f32, f32, f32), seed: u32) {
    let (lo, hi) = ((c.0 - r.0 - 1.0) as i32, (c.0 + r.0 + 1.0) as i32);
    let (ylo, yhi) = ((c.1 - r.1 - 1.0) as i32, (c.1 + r.1 + 1.0) as i32);
    for z in 0..(c.2 + r.2 + 1.0) as i32 {
        for y in ylo..=yhi {
            for x in lo..=hi {
                // Lumps: the surface moves with a coarse hash of the position.
                let bump = (hash(x.div_euclid(3), y.div_euclid(3), z.div_euclid(3), seed) % 100) as f32 / 100.0;
                let d = ((x as f32 + 0.5 - c.0) / r.0).powi(2)
                    + ((y as f32 + 0.5 - c.1) / r.1).powi(2)
                    + ((z as f32 + 0.5 - c.2) / r.2).powi(2);
                if d <= 0.82 + 0.3 * bump {
                    put(m, x, y, z, Mat::Rock, Pat::Masonry);
                }
            }
        }
    }
    // Grass on the tops that see the sky.
    for y in ylo..=yhi {
        for x in lo..=hi {
            if let Some(z) = (0..m.h).rev().find(|&z| m.get(x, y, z) != 0) {
                if Mat::of(m.get(x, y, z)).is_some_and(|(mat, _)| mat == Mat::Stone) && hash(x, y, z, seed + 5).is_multiple_of(4) {
                    put(m, x, y, z, Mat::Leaves, Pat::Noise);
                }
            }
        }
    }
}

/// A grain field on `a..b`: rows of stalks two voxels high across y, earth between them on the
/// ground layer.
pub fn grain_field(m: &mut Model, (x0, y0): (i32, i32), (x1, y1): (i32, i32)) {
    for y in y0..y1 {
        for x in x0..x1 {
            m.set_ground(x, y, Mat::Dirt.idx(((x + y) % 2) as usize));
            if (y - y0) % 2 == 0 && !hash(x, y, 0, 17).is_multiple_of(7) {
                put(m, x, y, 0, Mat::Grain, Pat::Flat(0));
                let tip = 1 + (hash(x, y, 1, 17) % 2) as usize;
                m.set(x, y, 1, Mat::Grain.idx(tip));
            }
        }
    }
}

/// Mine rails on the ground layer: sleepers and two iron rails, three cells wide, from (x, y)
/// along +x (`along_x`) or +y to the edge of the model.
pub fn rails(m: &mut Model, (x, y): (i32, i32), along_x: bool) {
    let len = if along_x { m.w - x } else { m.d - y };
    for i in 0..len {
        for j in 0..3 {
            let (px, py) = if along_x { (x + i, y + j) } else { (x + j, y + i) };
            let v = if j != 1 { Mat::Iron.idx(1) } else if i % 2 == 0 { Mat::Beam.idx(1) } else { Mat::Yard.idx(1) };
            m.set_ground(px, py, v);
        }
    }
}

/// A mine cart, 3 × 3 on dark wheels, heaped with `load`.
pub fn cart(m: &mut Model, (x, y): (i32, i32), load: Mat) {
    let (lx, ly) = (3, 3);
    for (dx, dy) in [(0, 0), (lx - 1, 0), (0, ly - 1), (lx - 1, ly - 1)] {
        m.set(x + dx, y + dy, 0, Mat::Dark.idx(0));
    }
    fill(m, (x, y, 1), (x + lx, y + ly, 3), Mat::Beam, Pat::Battens);
    for (dx, dy) in [(0, 0), (lx - 1, 0), (0, ly - 1), (lx - 1, ly - 1)] {
        m.set(x + dx, y + dy, 2, Mat::Iron.idx(1));
    }
    for dy in 0..ly {
        for dx in 0..lx {
            put(m, x + dx, y + dy, 3, load, Pat::Noise);
        }
    }
    put(m, x + 1, y + 1, 4, load, Pat::Noise);
}

/// An upright wheel in the x–z plane at `y` (grindstone, water wheel, cart wheel), dark hub.
pub fn wheel(m: &mut Model, cx: f32, y: i32, cz: f32, r: f32, mat: Mat) {
    let (lo, hi) = ((cx - r).floor() as i32, (cx + r).ceil() as i32);
    let (zlo, zhi) = ((cz - r).floor() as i32, (cz + r).ceil() as i32);
    for z in zlo..zhi {
        for x in lo..hi {
            let (dx, dz) = (x as f32 + 0.5 - cx, z as f32 + 0.5 - cz);
            let d = (dx * dx + dz * dz).sqrt();
            if d < 0.8 {
                m.set(x, y, z, Mat::Dark.idx(0));
            } else if d <= r {
                put(m, x, y, z, mat, Pat::Noise);
            }
        }
    }
}

/// A pig facing +x with its back at z = 2: legs, a body four long and two wide, a snout.
pub fn pig(m: &mut Model, (x, y): (i32, i32)) {
    for (dx, dy) in [(0, 0), (3, 0), (0, 1), (3, 1)] {
        m.set(x + dx, y + dy, 0, Mat::Pig.idx(0));
    }
    fill(m, (x, y, 1), (x + 4, y + 2, 3), Mat::Pig, Pat::Noise);
    m.set(x + 4, y, 2, Mat::Pig.idx(1));
    m.set(x + 4, y + 1, 2, Mat::Pig.idx(1));
    m.set(x + 4, y, 1, Mat::Pig.idx(0));
}

/// A pond of overlapping round lobes (centre, radius) on the ground layer, for an uneven shore: a
/// ragged muddy rim, shallow water, then deeper toward each lobe's middle.
pub fn pond(m: &mut Model, lobes: &[((f32, f32), f32)]) {
    for y in 0..m.d {
        for x in 0..m.w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let within = |k: f32, add: f32| lobes.iter().any(|&((cx, cy), r)| ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() < r * k + add);
            let cell = if within(0.45, 0.0) {
                Mat::Water.idx(0)
            } else if within(1.0, -1.3) {
                Mat::Water.idx(1)
            } else if within(1.0, 0.0) {
                Mat::Water.idx(2)
            } else if within(1.0, 0.7) && !hash(x, y, 2, 3).is_multiple_of(3) {
                Mat::Dirt.idx(1)
            } else {
                continue;
            };
            m.set_ground(x, y, cell);
        }
    }
}

/// Clears a disc of radius `r` around `c` on the layers `z0..z1` (hollowing a well or a stack).
pub fn disc_clear(m: &mut Model, c: (f32, f32), r: f32, z0: i32, z1: i32) {
    for z in z0..z1 {
        disc(m, c, r, z, |m, x, y| m.set(x, y, z, 0));
    }
}

/// One layer of `mat` in a disc of radius `r` around `c` at height `z`.
pub fn disc_put(m: &mut Model, c: (f32, f32), r: f32, z: i32, mat: Mat) {
    disc(m, c, r, z, |m, x, y| put(m, x, y, z, mat, Pat::Noise));
}
