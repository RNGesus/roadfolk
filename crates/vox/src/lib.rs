//! The shape models and voxel sampling used by the game's pixel folk and walk animals.
//! Buildings and scenery use the separate `roadfolk::live3d` kit.

pub mod look;
pub mod models;
pub mod nature;
pub mod props;
pub mod shape;

/// A material: a short ramp of shades from dark to light. Cells store a palette index, see [`Mat::idx`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mat {
    Plank,
    Beam,
    Stone,
    Plaster,
    Thatch,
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
    Water,
    Grain,
    Ore,
    Pig,
    Copper,
    Rock,
    Canvas,
    Lacquer,
    Paper,
    Coat,
    Hide,
}

impl Mat {
    const ALL: [Mat; 28] = [
        Mat::Plank,
        Mat::Beam,
        Mat::Stone,
        Mat::Plaster,
        Mat::Thatch,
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
        Mat::Water,
        Mat::Grain,
        Mat::Ore,
        Mat::Pig,
        Mat::Copper,
        Mat::Rock,
        Mat::Canvas,
        Mat::Lacquer,
        Mat::Paper,
        Mat::Coat,
        Mat::Hide,
    ];

    /// Stable seed for voxel shade variation; keep these values to preserve existing shading.
    pub(crate) fn seed(self) -> u32 {
        match self {
            Mat::Plank => 0,
            Mat::Beam => 1,
            Mat::Stone => 2,
            Mat::Plaster => 3,
            Mat::Thatch => 4,
            Mat::Bark => 9,
            Mat::LogEnd => 10,
            Mat::Skin => 11,
            Mat::Hair => 12,
            Mat::Shirt => 13,
            Mat::Trousers => 14,
            Mat::Boots => 15,
            Mat::Iron => 16,
            Mat::Dark => 17,
            Mat::Banner => 18,
            Mat::Gold => 19,
            Mat::Dirt => 20,
            Mat::Water => 22,
            Mat::Grain => 23,
            Mat::Ore => 24,
            Mat::Pig => 25,
            Mat::Copper => 28,
            Mat::Rock => 29,
            Mat::Canvas => 37,
            Mat::Lacquer => 38,
            Mat::Paper => 41,
            Mat::Coat => 43,
            Mat::Hide => 44,
        }
    }

    /// Shades from dark to light (sRGB).
    pub fn ramp(self) -> &'static [[u8; 3]] {
        match self {
            Mat::Plank => &[[120, 80, 46], [142, 96, 56], [162, 112, 66], [182, 130, 80]],
            Mat::Beam => &[[70, 46, 30], [84, 56, 36], [98, 66, 42]],
            Mat::Stone => &[
                [108, 106, 102],
                [126, 124, 118],
                [144, 141, 133],
                [164, 160, 150],
            ],
            Mat::Plaster => &[[206, 196, 172], [222, 213, 190], [234, 227, 207]],
            Mat::Thatch => &[
                [166, 128, 64],
                [186, 148, 78],
                [204, 168, 94],
                [220, 186, 112],
            ],
            Mat::Bark => &[[82, 56, 36], [100, 68, 42]],
            Mat::LogEnd => &[[190, 150, 96], [212, 174, 118]],
            Mat::Skin => &[[220, 170, 132], [238, 192, 154]],
            Mat::Hair => &[[92, 60, 36], [112, 76, 46]],
            // Neutral: shirts are tinted per trade when drawn.
            Mat::Shirt => &[[200, 200, 200], [228, 228, 228]],
            Mat::Trousers => &[[70, 64, 62], [86, 78, 74]],
            Mat::Boots => &[[54, 40, 30]],
            Mat::Iron => &[
                [78, 86, 98],
                [108, 116, 128],
                [146, 154, 166],
                [206, 212, 220],
            ],
            Mat::Dark => &[[34, 30, 34], [48, 42, 44]],
            Mat::Banner => &[[178, 36, 36], [206, 52, 46]],
            Mat::Gold => &[[200, 156, 40], [232, 196, 70]],
            Mat::Dirt => &[[118, 94, 64], [136, 110, 76]],
            Mat::Water => &[[48, 92, 130], [60, 110, 150], [84, 136, 172]],
            Mat::Grain => &[[180, 146, 60], [204, 170, 76], [226, 196, 100]],
            Mat::Ore => &[[110, 58, 42], [136, 74, 50], [160, 92, 60]],
            Mat::Pig => &[[214, 146, 140], [234, 170, 162]],
            Mat::Copper => &[[150, 82, 42], [184, 108, 56], [214, 140, 80]],
            Mat::Rock => &[
                [100, 98, 92],
                [118, 116, 108],
                [136, 133, 124],
                [154, 150, 140],
            ],
            Mat::Canvas => &[[204, 186, 148], [222, 206, 170], [236, 224, 194]],
            Mat::Lacquer => &[[118, 30, 26], [150, 42, 32], [176, 58, 40], [198, 80, 52]],
            Mat::Paper => &[[206, 196, 168], [226, 218, 194], [242, 236, 216]],
            Mat::Coat => &[[112, 66, 38], [138, 84, 48], [162, 102, 60], [184, 122, 76]],
            Mat::Hide => &[
                [98, 92, 88],
                [120, 114, 108],
                [140, 134, 126],
                [160, 154, 146],
            ],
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

/// A grid of voxel palette indices: `w` along x, `d` along y, `h` up (z).
pub struct Model {
    pub w: i32,
    pub d: i32,
    pub h: i32,
    cells: Vec<u8>,
}

impl Model {
    fn new(w: i32, d: i32, h: i32) -> Model {
        Model {
            w,
            d,
            h,
            cells: vec![0; (w * d * h) as usize],
        }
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
    fn set(&mut self, x: i32, y: i32, z: i32, v: u8) {
        if self.inside(x, y, z) {
            let i = ((z * self.d + y) * self.w + x) as usize;
            self.cells[i] = v;
        }
    }

    #[cfg(test)]
    fn count(&self) -> usize {
        self.cells.iter().filter(|&&c| c != 0).count()
    }
}

/// Small deterministic hash for shade choices.
pub fn hash(x: i32, y: i32, z: i32, salt: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ (z as u32).wrapping_mul(0xcb1a_b31f);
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
}
