//! Scripted voxel art: every model is built in code from a small kit of parts ([`kit`]), coloured from
//! one shared palette ([`Mat`]), and baked into isometric sprites by a CPU ray caster ([`bake`]).
//!
//! Sharing the palette, the voxel size and the light is what keeps buildings, trees and people
//! looking like they belong to the same world.

pub mod bake;
pub mod catalog;
pub mod kit;

/// A material: a short ramp of shades from dark to light. Cells store a palette index, see [`Mat::idx`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mat {
    Plank,
    Beam,
    Stone,
    Plaster,
    Thatch,
    Tile,
    Shingle,
    Leaves,
    Pine,
    Bark,
    LogEnd,
    Skin,
    Hair,
    Shirt,
    Trousers,
    Boots,
    Iron,
    Dark,
    Banner,
    Gold,
    Dirt,
}

impl Mat {
    pub const ALL: [Mat; 21] = [
        Mat::Plank,
        Mat::Beam,
        Mat::Stone,
        Mat::Plaster,
        Mat::Thatch,
        Mat::Tile,
        Mat::Shingle,
        Mat::Leaves,
        Mat::Pine,
        Mat::Bark,
        Mat::LogEnd,
        Mat::Skin,
        Mat::Hair,
        Mat::Shirt,
        Mat::Trousers,
        Mat::Boots,
        Mat::Iron,
        Mat::Dark,
        Mat::Banner,
        Mat::Gold,
        Mat::Dirt,
    ];

    /// Shades from dark to light (sRGB).
    pub fn ramp(self) -> &'static [[u8; 3]] {
        match self {
            Mat::Plank => &[[120, 80, 46], [142, 96, 56], [162, 112, 66], [182, 130, 80]],
            Mat::Beam => &[[70, 46, 30], [84, 56, 36], [98, 66, 42]],
            Mat::Stone => &[[108, 106, 102], [126, 124, 118], [144, 141, 133], [164, 160, 150]],
            Mat::Plaster => &[[206, 196, 172], [222, 213, 190], [234, 227, 207]],
            Mat::Thatch => &[[166, 128, 64], [186, 148, 78], [204, 168, 94], [220, 186, 112]],
            Mat::Tile => &[[142, 50, 38], [166, 62, 44], [188, 78, 54], [206, 96, 66]],
            Mat::Shingle => &[[96, 62, 42], [114, 74, 48], [132, 88, 56]],
            Mat::Leaves => &[[44, 92, 38], [58, 112, 44], [76, 134, 52], [98, 156, 62], [124, 176, 74]],
            Mat::Pine => &[[30, 70, 44], [38, 86, 52], [50, 102, 60], [64, 118, 68]],
            Mat::Bark => &[[82, 56, 36], [100, 68, 42]],
            Mat::LogEnd => &[[190, 150, 96], [212, 174, 118]],
            Mat::Skin => &[[220, 170, 132], [238, 192, 154]],
            Mat::Hair => &[[92, 60, 36], [112, 76, 46]],
            // Neutral: shirts are tinted per trade when drawn.
            Mat::Shirt => &[[200, 200, 200], [228, 228, 228]],
            Mat::Trousers => &[[70, 64, 62], [86, 78, 74]],
            Mat::Boots => &[[54, 40, 30]],
            Mat::Iron => &[[78, 86, 98], [108, 116, 128], [146, 154, 166], [206, 212, 220]],
            Mat::Dark => &[[34, 30, 34], [48, 42, 44]],
            Mat::Banner => &[[178, 36, 36], [206, 52, 46]],
            Mat::Gold => &[[200, 156, 40], [232, 196, 70]],
            Mat::Dirt => &[[118, 94, 64], [136, 110, 76]],
        }
    }

    /// Palette index of shade `shade` (clamped to the ramp). 0 is "empty".
    pub fn idx(self, shade: usize) -> u8 {
        let mut i = 1;
        for m in Mat::ALL {
            if m == self {
                return (i + shade.min(m.ramp().len() - 1)) as u8;
            }
            i += m.ramp().len();
        }
        unreachable!()
    }

    /// The material and colour of a palette index (`None` for 0).
    pub fn of(idx: u8) -> Option<(Mat, [u8; 3])> {
        let mut i = idx as usize;
        if i == 0 {
            return None;
        }
        i -= 1;
        for m in Mat::ALL {
            let r = m.ramp();
            if i < r.len() {
                return Some((m, r[i]));
            }
            i -= r.len();
        }
        None
    }
}

/// A box of voxels: `w` along x, `d` along y, `h` up (z). In the baked view +x runs to the lower
/// right, +y to the lower left, so the +x and +y faces are the ones you see.
#[derive(Clone)]
pub struct Model {
    pub w: i32,
    pub d: i32,
    pub h: i32,
    cells: Vec<u8>,
}

impl Model {
    pub fn new(w: i32, d: i32, h: i32) -> Model {
        Model { w, d, h, cells: vec![0; (w * d * h) as usize] }
    }

    fn inside(&self, x: i32, y: i32, z: i32) -> bool {
        x >= 0 && y >= 0 && z >= 0 && x < self.w && y < self.d && z < self.h
    }

    pub fn get(&self, x: i32, y: i32, z: i32) -> u8 {
        if self.inside(x, y, z) {
            self.cells[((z * self.d + y) * self.w + x) as usize]
        } else {
            0
        }
    }

    pub fn solid(&self, x: i32, y: i32, z: i32) -> bool {
        self.get(x, y, z) != 0
    }

    /// Sets a cell (0 clears it); cells outside the box are ignored.
    pub fn set(&mut self, x: i32, y: i32, z: i32, v: u8) {
        if self.inside(x, y, z) {
            let i = ((z * self.d + y) * self.w + x) as usize;
            self.cells[i] = v;
        }
    }

    /// Turned by `quarters` × 90° about the vertical axis (counter-clockwise seen from above).
    pub fn rotated(&self, quarters: u32) -> Model {
        let mut m = self.clone();
        for _ in 0..quarters % 4 {
            let mut r = Model::new(m.d, m.w, m.h);
            for z in 0..m.h {
                for y in 0..m.d {
                    for x in 0..m.w {
                        // (x, y) -> (d-1-y, x)
                        r.set(m.d - 1 - y, x, z, m.get(x, y, z));
                    }
                }
            }
            m = r;
        }
        m
    }

    pub fn count(&self) -> usize {
        self.cells.iter().filter(|&&c| c != 0).count()
    }
}

/// Small deterministic hash for shade choices.
pub fn hash(x: i32, y: i32, z: i32, salt: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h ^= salt.wrapping_mul(0x2545_f491);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_round_trips() {
        for m in Mat::ALL {
            for s in 0..m.ramp().len() {
                let (back, rgb) = Mat::of(m.idx(s)).unwrap();
                assert_eq!(back, m);
                assert_eq!(rgb, m.ramp()[s]);
            }
        }
        assert!(Mat::of(0).is_none());
    }

    #[test]
    fn rotating_four_times_is_identity() {
        let mut m = Model::new(3, 5, 2);
        m.set(0, 4, 1, 7);
        m.set(2, 0, 0, 3);
        let r = m.rotated(1);
        assert_eq!((r.w, r.d), (5, 3));
        let back = m.rotated(4);
        assert_eq!(back.cells, m.cells);
    }
}
