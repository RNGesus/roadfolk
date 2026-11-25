//! Scripted voxel art: every model is built in code from a small kit of parts ([`kit`]), coloured from
//! one shared palette ([`Mat`]), and baked into isometric sprites by a CPU ray caster ([`bake`]).
//!
//! Sharing the palette, the voxel size and the light is what keeps buildings, trees and people
//! looking like they belong to the same world.
//!
//! The same models also exist as smooth shapes ([`models`], built from [`parts`]), which
//! [`shape`] renders smooth or turns into finer voxels.

pub mod asian;
pub mod bake;
pub mod build;
pub mod catalog;
pub mod desert;
pub mod kit;
pub mod look;
pub mod models;
pub mod nature;
pub mod parts;
pub mod props;
pub mod shape;
pub mod theme;

pub use theme::Theme;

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
    /// Packed earth of a yard, like the roads (used on the ground layer).
    Yard,
    Water,
    Grain,
    /// Iron ore: rusty red-brown lumps.
    Ore,
    Pig,
    /// Embers and flame (furnace and oven mouths).
    Fire,
    Slate,
    Copper,
    /// Natural rock (outcrops, mine knolls): stone without courses.
    Rock,
    /// Sun-dried mud brick and mud render (desert walls).
    Adobe,
    /// Dressed sandstone in courses (desert foundations, towers).
    Sandstone,
    /// Wind-blown sand (desert yards and paths).
    Sand,
    /// Warm desert rock (outcrops, mine knolls in the desert).
    Sandrock,
    /// Glazed tile, blue-green (domes and trim in the desert).
    Glaze,
    /// Palm fronds (desert trees, frond-mat roofs and shades).
    Palm,
    /// Palm trunk: ringed fibrous wood (desert beams, posts, trunks).
    PalmWood,
    /// Awning and tent cloth.
    Canvas,
    /// Red lacquered wood (East Asian posts, rails, brackets).
    Lacquer,
    /// Dark fired roof tile laid in channels (East Asian roofs).
    DarkTile,
    /// Bamboo (fences, poles, screens).
    Bamboo,
    /// Paper screens in a lattice.
    Paper,
    /// Red-orange foliage (maples).
    Maple,
    /// A deer's red-brown summer coat.
    Coat,
    /// A donkey's grey hide.
    Hide,
    /// Cloth in its owner's colour (flags, banners): neutral greys, tinted when drawn like
    /// [`Mat::Shirt`].
    Dye,
}

impl Mat {
    pub const ALL: [Mat; 46] = [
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
        Mat::Yard,
        Mat::Water,
        Mat::Grain,
        Mat::Ore,
        Mat::Pig,
        Mat::Fire,
        Mat::Slate,
        Mat::Copper,
        Mat::Rock,
        Mat::Adobe,
        Mat::Sandstone,
        Mat::Sand,
        Mat::Sandrock,
        Mat::Glaze,
        Mat::Palm,
        Mat::PalmWood,
        Mat::Canvas,
        Mat::Lacquer,
        Mat::DarkTile,
        Mat::Bamboo,
        Mat::Paper,
        Mat::Maple,
        Mat::Coat,
        Mat::Hide,
        Mat::Dye,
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
            Mat::Yard => &[[158, 128, 86], [172, 142, 96], [186, 156, 106], [198, 170, 120]],
            Mat::Water => &[[48, 92, 130], [60, 110, 150], [84, 136, 172]],
            Mat::Grain => &[[180, 146, 60], [204, 170, 76], [226, 196, 100]],
            Mat::Ore => &[[110, 58, 42], [136, 74, 50], [160, 92, 60]],
            Mat::Pig => &[[214, 146, 140], [234, 170, 162]],
            Mat::Fire => &[[226, 98, 30], [250, 160, 50], [255, 222, 120]],
            Mat::Slate => &[[64, 70, 82], [78, 86, 98], [92, 100, 112]],
            Mat::Copper => &[[150, 82, 42], [184, 108, 56], [214, 140, 80]],
            Mat::Rock => &[[100, 98, 92], [118, 116, 108], [136, 133, 124], [154, 150, 140]],
            Mat::Adobe => &[[160, 112, 74], [180, 130, 88], [198, 148, 102], [214, 166, 118]],
            Mat::Sandstone => &[[160, 128, 88], [180, 148, 104], [198, 168, 122], [214, 186, 140]],
            Mat::Sand => &[[192, 162, 110], [206, 178, 126], [218, 192, 142], [228, 206, 160]],
            Mat::Sandrock => &[[140, 96, 66], [162, 114, 78], [182, 134, 94], [200, 154, 112]],
            Mat::Glaze => &[[30, 96, 110], [42, 122, 134], [64, 150, 156], [104, 182, 178]],
            Mat::Palm => &[[58, 86, 34], [76, 106, 42], [98, 128, 52], [124, 150, 66], [150, 168, 84]],
            Mat::PalmWood => &[[96, 70, 44], [118, 88, 56], [140, 106, 70]],
            Mat::Canvas => &[[204, 186, 148], [222, 206, 170], [236, 224, 194]],
            Mat::Lacquer => &[[118, 30, 26], [150, 42, 32], [176, 58, 40], [198, 80, 52]],
            Mat::DarkTile => &[[46, 52, 60], [58, 66, 76], [72, 80, 92], [88, 96, 108]],
            Mat::Bamboo => &[[120, 128, 58], [146, 152, 72], [172, 174, 94]],
            Mat::Paper => &[[206, 196, 168], [226, 218, 194], [242, 236, 216]],
            Mat::Maple => &[[130, 38, 28], [162, 54, 34], [192, 78, 42], [216, 108, 56], [232, 140, 72]],
            Mat::Coat => &[[112, 66, 38], [138, 84, 48], [162, 102, 60], [184, 122, 76]],
            Mat::Hide => &[[98, 92, 88], [120, 114, 108], [140, 134, 126], [160, 154, 146]],
            // Neutral: tinted per owner when drawn.
            Mat::Dye => &[[176, 176, 176], [206, 206, 206], [230, 230, 230]],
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
    /// A flat layer on the ground (z = 0 plane, no thickness), `w` × `d` palette indices: yards and
    /// paths. Baked into its own image so it lies under shadows and walkers.
    ground: Vec<u8>,
    /// Sloped cells (see [`Model::set_cut`]); empty until one is set. Not kept by `rotated` or
    /// `padded`.
    cuts: Vec<[f32; 4]>,
}

impl Model {
    pub fn new(w: i32, d: i32, h: i32) -> Model {
        Model { w, d, h, cells: vec![0; (w * d * h) as usize], ground: vec![0; (w * d) as usize], cuts: Vec::new() }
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

    pub fn get_ground(&self, x: i32, y: i32) -> u8 {
        if self.inside(x, y, 0) {
            self.ground[(y * self.w + x) as usize]
        } else {
            0
        }
    }

    /// Sets a ground cell (0 clears it); cells outside the footprint are ignored.
    pub fn set_ground(&mut self, x: i32, y: i32, v: u8) {
        if self.inside(x, y, 0) {
            self.ground[(y * self.w + x) as usize] = v;
        }
    }

    /// Makes the cell a slope: only its part where `n · p <= d` is solid (`n` a unit normal pointing
    /// out of the solid, `p` in voxel coordinates).
    pub fn set_cut(&mut self, x: i32, y: i32, z: i32, n: [f32; 3], d: f32) {
        if self.inside(x, y, z) {
            if self.cuts.is_empty() {
                self.cuts = vec![[0.0; 4]; self.cells.len()];
            }
            self.cuts[((z * self.d + y) * self.w + x) as usize] = [n[0], n[1], n[2], d];
        }
    }

    pub fn get_cut(&self, x: i32, y: i32, z: i32) -> Option<([f32; 3], f32)> {
        if self.cuts.is_empty() || !self.inside(x, y, z) {
            return None;
        }
        let c = self.cuts[((z * self.d + y) * self.w + x) as usize];
        (c[0] != 0.0 || c[1] != 0.0 || c[2] != 0.0).then_some(([c[0], c[1], c[2]], c[3]))
    }

    pub fn has_ground(&self) -> bool {
        self.ground.iter().any(|&g| g != 0)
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
            for y in 0..m.d {
                for x in 0..m.w {
                    r.set_ground(m.d - 1 - y, x, m.get_ground(x, y));
                }
            }
            m = r;
        }
        m
    }

    /// The same model on a footprint `margin` cells larger on every side (open land around it).
    pub fn padded(&self, margin: i32) -> Model {
        let mut r = Model::new(self.w + 2 * margin, self.d + 2 * margin, self.h);
        for y in 0..self.d {
            for x in 0..self.w {
                r.set_ground(x + margin, y + margin, self.get_ground(x, y));
                for z in 0..self.h {
                    r.set(x + margin, y + margin, z, self.get(x, y, z));
                }
            }
        }
        r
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

    #[test]
    fn ground_layer_turns_and_pads_with_the_model() {
        let mut m = Model::new(3, 5, 2);
        m.set_ground(0, 4, 9);
        assert_eq!(m.rotated(1).get_ground(0, 0), 9);
        assert_eq!(m.rotated(4).ground, m.ground);
        let p = m.padded(2);
        assert_eq!((p.w, p.d, p.h), (7, 9, 2));
        assert_eq!(p.get_ground(2, 6), 9);
        assert!(p.has_ground() && !Model::new(2, 2, 2).has_ground());
    }
}
