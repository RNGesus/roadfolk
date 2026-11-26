//! The kit of parts the shape models ([`crate::models`]) are built from: the same parts as
//! [`crate::kit`], at the same coordinates (a voxel `(x, y, z)` of the kit is the unit box from
//! `(x, y, z)` here), but drawn as shapes: round logs, recessed windows, beams standing proud of the
//! wall, sloped roofs.

use crate::hash;
use crate::kit::{Side, Wall};
use crate::shape::{Emit, Scene, V3};
use crate::Mat::{self, *};
use crate::Theme;

/// 0..1 from a hash, for jitter.
fn rnd(a: i32, b: i32, salt: u32) -> f32 {
    (hash(a, b, 0, salt) % 1000) as f32 / 1000.0
}

/// A box on the wall of `side` whose outer face is at `face`, from `inn` units inside it to `out`
/// units outside, `a0..a1` along the wall, `z0..z1`.
pub(crate) fn on_wall(side: Side, face: f32, inn: f32, out: f32, (a0, a1): (f32, f32), (z0, z1): (f32, f32)) -> (V3, V3) {
    match side {
        Side::PosX => ([face - inn, a0, z0], [face + out, a1, z1]),
        Side::PosY => ([a0, face - inn, z0], [a1, face + out, z1]),
    }
}

impl Scene {
    /// A disc-ended cylinder through the wall of `side` (axis along the wall's normal) from `inn`
    /// inside the face at `face` to `out` outside, centred `a` along the wall at height `z`: arches,
    /// round windows, beam ends. `None` carves it away.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn wall_cyl(&mut self, mat: Option<Mat>, side: Side, face: f32, inn: f32, out: f32, a: f32, z: f32, r: f32) -> &mut Scene {
        let axis = match side {
            Side::PosX => 0,
            Side::PosY => 1,
        };
        self.cyl(mat.unwrap_or(Dark), axis, (a, z), r, face - inn, face + out);
        if mat.is_none() {
            self.prims.last_mut().unwrap().mat = None;
        }
        self
    }

    /// Posts at the four corners: dark and a little proud; none on soft mud walls; round columns
    /// in the East Asian theme.
    pub fn corner_posts(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), z0: f32, z1: f32) -> &mut Scene {
        match self.theme {
            Theme::Desert => return self,
            Theme::Asian => {
                for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
                    self.cyl(Beam, 2, (x as f32, y as f32), 0.42, z0, z1);
                }
                return self;
            }
            Theme::Default => {}
        }
        for (x, y) in [(x0, y0), (x1 - 1, y0), (x0, y1 - 1), (x1 - 1, y1 - 1)] {
            let (x, y) = (x as f32, y as f32);
            self.cube(Beam, [x - 0.06, y - 0.06, z0], [x + 1.06, y + 1.06, z1]);
        }
        self
    }

    /// Hollow walls `t` thick around `a..b` (for courtyards; closed buildings are solid blocks).
    pub fn ring_walls(&mut self, mat: Mat, (x0, y0): (f32, f32), (x1, y1): (f32, f32), z0: f32, z1: f32, t: f32) -> &mut Scene {
        self.cube(mat, [x0, y0, z0], [x1, y0 + t, z1]);
        self.cube(mat, [x0, y1 - t, z0], [x1, y1, z1]);
        self.cube(mat, [x0, y0, z0], [x0 + t, y1, z1]);
        self.cube(mat, [x1 - t, y0, z0], [x1, y1, z1])
    }

    /// The timber frame on the two visible walls of the block `a..b`: sill and head beams, posts at
    /// the corners and every few units, braces rising from the corners. The block itself (plaster)
    /// is laid first.
    pub fn half_timber(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), z0: f32, z1: f32) -> &mut Scene {
        match self.theme {
            Theme::Desert => {
                self.desert_walls((x0, y0), (x1, y1), z0, z1, Adobe);
                return self;
            }
            Theme::Asian => {
                self.asian_walls((x0, y0), (x1, y1), z0, z1, Plaster, Beam, false);
                return self;
            }
            Theme::Default => {}
        }
        let (x0, y0, x1, y1) = (x0 as f32, y0 as f32, x1 as f32, y1 as f32);
        self.cube(Plaster, [x0, y0, z0], [x1, y1, z1]);
        let p = 0.1;
        // Along x on the +y face, and along y on the +x face: (fixed coordinate, from, to, on x face).
        for (along_y, face, from, to) in [(false, y1, x0, x1), (true, x1, y0, y1)] {
            let strip = |s: &mut Scene, a0: f32, a1: f32, za: f32, zb: f32| {
                let (lo, hi) = if along_y { ([face - 0.3, a0, za], [face + p, a1, zb]) } else { ([a0, face - 0.3, za], [a1, face + p, zb]) };
                s.cube(Beam, lo, hi);
            };
            strip(self, from, to, z0, z0 + 0.55);
            strip(self, from, to, z1 - 0.55, z1);
            let len = to - from;
            let mut at = 5.0;
            while len - at >= 3.5 {
                strip(self, from + at, from + at + 0.7, z0, z1);
                at += 5.0;
            }
            // Braces from the corner posts.
            for (base, dir) in [(from + 0.7, 1.0), (to - 0.7, -1.0)] {
                let pt = |a: f32, z: f32| if along_y { [face, a, z] } else { [a, face, z] };
                let h = (z1 - z0 - 1.1).min(2.4);
                self.rod(Beam, pt(base, z0 + 0.55), pt(base + dir * h, z0 + 0.55 + h), 0.26);
            }
        }
        self.corner_posts((x0 as i32, y0 as i32), (x1 as i32, y1 as i32), z0, z1)
    }

    /// A gable roof as in [`crate::kit::gable_roof`], with a darker ridge.
    #[allow(clippy::too_many_arguments)]
    pub fn gable_roof(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), z0: f32, along_x: bool, oh: f32, mat: Mat, gable: Mat) -> &mut Scene {
        let rect = ((x0 as f32, y0 as f32), (x1 as f32, y1 as f32));
        match self.theme {
            Theme::Desert => return self.desert_roof(rect.0, rect.1, z0, along_x, oh, mat, gable),
            Theme::Asian => return self.asian_roof(rect.0, rect.1, z0, along_x, oh, mat, gable),
            Theme::Default => {}
        }
        let (lo, hi) = ((x0 as f32, y0 as f32), (x1 as f32, y1 as f32));
        self.roof(mat, gable, lo, hi, z0, along_x, oh);
        let half = if along_x { hi.1 - lo.1 } else { hi.0 - lo.0 } / 2.0;
        let top = z0 + half + oh;
        let dark = (mat.ramp().len() as u8).saturating_sub(4);
        if along_x {
            let y = (lo.1 + hi.1) / 2.0;
            self.cyl(mat, 0, (y, top - 0.2), 0.42, lo.0 - oh - 0.05, hi.0 + oh + 0.05).tone(dark)
        } else {
            let x = (lo.0 + hi.0) / 2.0;
            self.cyl(mat, 1, (x, top - 0.2), 0.42, lo.1 - oh - 0.05, hi.1 + oh + 0.05).tone(dark)
        }
    }

    /// The common house of [`crate::kit::cottage`]. Returns the height where the roof starts.
    #[allow(clippy::too_many_arguments)]
    pub fn cottage(&mut self, a: (i32, i32), b: (i32, i32), wall_h: i32, wall: Wall, roof: Mat, along_x: bool) -> f32 {
        let (x0, y0, x1, y1) = (a.0 as f32, a.1 as f32, b.0 as f32, b.1 as f32);
        let wide = if self.theme == Theme::Asian { 0.35 } else { 0.15 };
        self.rounded(Stone, [x0 - wide, y0 - wide, 0.0], [x1 + wide, y1 + wide, 1.0], 0.1);
        let top = 1.0 + wall_h as f32;
        let gable = self.house_walls(a, b, 1.0, top, wall);
        self.gable_roof(a, b, top, along_x, 1.0, roof, gable);
        top
    }

    /// The walls of a house on `a..b` from `z0` to `top` in the finish `wall` (as the theme draws
    /// it). Returns the material for the gable ends.
    pub fn house_walls(&mut self, a: (i32, i32), b: (i32, i32), z0: f32, top: f32, wall: Wall) -> Mat {
        let (x0, y0, x1, y1) = (a.0 as f32, a.1 as f32, b.0 as f32, b.1 as f32);
        match self.theme {
            Theme::Desert => {
                let mat = match wall {
                    Wall::Stone => Stone,
                    Wall::Plaster => Plaster,
                    _ => Adobe,
                };
                return self.desert_walls(a, b, z0, top, mat);
            }
            Theme::Asian => {
                return match wall {
                    Wall::Planks | Wall::Battens | Wall::Logs => self.asian_walls(a, b, z0, top, Plank, Beam, false),
                    Wall::Timber | Wall::Plaster => self.asian_walls(a, b, z0, top, Plaster, Beam, false),
                    Wall::Stone => self.asian_walls(a, b, z0, top, Plaster, Beam, true),
                };
            }
            Theme::Default => {}
        }
        match wall {
            Wall::Planks | Wall::Battens => {
                self.cube(Plank, [x0, y0, z0], [x1, y1, top]);
                if wall == Wall::Battens {
                    // Battens over the seams of the vertical boards.
                    let mut u = 1.5;
                    while u < (x1 - x0) - 0.5 {
                        self.cube(Plank, [x0 + u, y1 - 0.2, z0], [x0 + u + 0.25, y1 + 0.08, top]).tone(0);
                        u += 1.5;
                    }
                    let mut u = 1.5;
                    while u < (y1 - y0) - 0.5 {
                        self.cube(Plank, [x1 - 0.2, y0 + u, z0], [x1 + 0.08, y0 + u + 0.25, top]).tone(0);
                        u += 1.5;
                    }
                }
                self.corner_posts(a, b, z0, top);
                Plank
            }
            Wall::Timber => {
                self.half_timber(a, b, z0, top);
                Plaster
            }
            Wall::Plaster => {
                self.cube(Plaster, [x0, y0, z0], [x1, y1, top]);
                Plaster
            }
            Wall::Stone => {
                self.cube(Stone, [x0, y0, z0], [x1, y1, top]);
                Stone
            }
            Wall::Logs => {
                self.cube(Bark, [x0 + 0.3, y0 + 0.3, z0], [x1 - 0.3, y1 - 0.3, top]);
                for z in z0 as i32..top as i32 {
                    let zc = z as f32 + 0.5;
                    // Logs on alternate courses run past the corners.
                    let (ox, oy) = if z % 2 == 0 { (0.35, 0.0) } else { (0.0, 0.35) };
                    for y in [y0 + 0.5, y1 - 0.5] {
                        self.cyl(Bark, 0, (y, zc), 0.52, x0 - ox, x1 + ox);
                    }
                    for x in [x0 + 0.5, x1 - 0.5] {
                        self.cyl(Bark, 1, (x, zc), 0.52, y0 - oy, y1 + oy);
                    }
                    if z % 2 == 0 {
                        self.cyl(LogEnd, 0, (y1 - 0.5, zc), 0.42, x1 + ox - 0.1, x1 + ox + 0.02);
                    } else {
                        self.cyl(LogEnd, 1, (x1 - 0.5, zc), 0.42, y1 + oy - 0.1, y1 + oy + 0.02);
                    }
                }
                Bark
            }
        }
    }

    /// A door set into the wall whose outer cells are at `plane`, like [`crate::kit::door`]: an
    /// opening, battened planks inside it, a lintel over it.
    pub fn door(&mut self, side: Side, plane: i32, at: i32, z0: i32, w: i32, h: i32) -> &mut Scene {
        self.door_at(side, plane as f32 + 1.0, at, z0, w, h)
    }

    /// A door in a wall whose face is at `face` (for round walls).
    pub fn door_at(&mut self, side: Side, plane: f32, at: i32, z0: i32, w: i32, h: i32) -> &mut Scene {
        match self.theme {
            Theme::Desert => return self.desert_door(side, plane, at, z0, w, h),
            Theme::Asian => return self.asian_door(side, plane, at, z0, w, h),
            Theme::Default => {}
        }
        let (a0, a1, z0, z1) = (at as f32, (at + w) as f32, z0 as f32, (z0 + h) as f32);
        let (lo, hi) = on_wall(side, plane, 0.6, 0.3, (a0, a1), (z0, z1));
        self.carve(lo, hi);
        let (lo, hi) = on_wall(side, plane, 1.0, -0.55, (a0, a1), (z0, z1));
        self.cube(Beam, lo, hi).tone(2);
        // Boards: dark seams down the door.
        let mut u = a0 + 0.5;
        while u < a1 - 0.1 {
            let (lo, hi) = on_wall(side, plane, 0.6, -0.52, (u, u + 0.12), (z0, z1));
            self.cube(Beam, lo, hi).tone(0);
            u += 0.5;
        }
        let (lo, hi) = on_wall(side, plane, 0.3, 0.15, (a0 - 0.8, a1 + 0.8), (z1, z1 + 0.5));
        self.cube(Beam, lo, hi).tone(0)
    }

    /// A small window in the wall whose outer cells are at `plane`, like [`crate::kit::window`]:
    /// dark glass set into the wall with a cross bar, a lintel and a light sill.
    pub fn window(&mut self, side: Side, plane: i32, at: i32, z0: i32, w: i32, h: i32) -> &mut Scene {
        self.window_at(side, plane as f32 + 1.0, at, z0, w, h)
    }

    /// A window in a wall whose face is at `face` (for round walls).
    pub fn window_at(&mut self, side: Side, plane: f32, at: i32, z0: i32, w: i32, h: i32) -> &mut Scene {
        match self.theme {
            Theme::Desert => return self.desert_window(side, plane, at, z0, w, h),
            Theme::Asian => return self.asian_window(side, plane, at, z0, w, h),
            Theme::Default => {}
        }
        let (a0, a1, z0, z1) = (at as f32, (at + w) as f32, z0 as f32, (z0 + h) as f32);
        let (lo, hi) = on_wall(side, plane, 0.35, 0.3, (a0, a1), (z0, z1));
        self.carve(lo, hi);
        let (lo, hi) = on_wall(side, plane, 0.6, -0.3, (a0, a1), (z0, z1));
        self.cube(Dark, lo, hi).tone(1);
        if w >= 2 {
            let m = (a0 + a1) / 2.0;
            let (lo, hi) = on_wall(side, plane, 0.4, -0.2, (m - 0.12, m + 0.12), (z0, z1));
            self.cube(Beam, lo, hi).tone(1);
            let (lo, hi) = on_wall(side, plane, 0.4, -0.2, (a0, a1), ((z0 + z1) / 2.0 - 0.1, (z0 + z1) / 2.0 + 0.1));
            self.cube(Beam, lo, hi).tone(1);
        }
        let (lo, hi) = on_wall(side, plane, 0.3, 0.12, (a0 - 0.25, a1 + 0.25), (z1, z1 + 0.4));
        self.cube(Beam, lo, hi).tone(1);
        let (lo, hi) = on_wall(side, plane, 0.3, 0.25, (a0 - 0.25, a1 + 0.25), (z0 - 0.35, z0));
        self.cube(Plank, lo, hi).tone(3)
    }

    /// A stone chimney with a capstone and a dark mouth, smoking while the building works.
    pub fn chimney(&mut self, x: i32, y: i32, z0: i32, z1: i32) -> &mut Scene {
        self.emit(Emit::Smoke, [x as f32 + 0.5, y as f32 + 0.5, z1 as f32 + if self.theme == Theme::Asian { 0.6 } else { 0.0 }]);
        match self.theme {
            Theme::Desert => return self.desert_flue(x, y, z0, z1),
            Theme::Asian => return self.asian_flue(x, y, z0, z1),
            Theme::Default => {}
        }
        let (x, y) = (x as f32, y as f32);
        self.cube(Stone, [x, y, z0 as f32], [x + 1.0, y + 1.0, z1 as f32]);
        self.cube(Stone, [x - 0.12, y - 0.12, z1 as f32 - 0.4], [x + 1.12, y + 1.12, z1 as f32]).tone(3);
        self.cube(Dark, [x + 0.2, y + 0.2, z1 as f32 - 0.3], [x + 0.8, y + 0.8, z1 as f32 + 0.02]).tone(0)
    }

    /// A log lying along x or y with its axis through the centre of the kit's voxel row.
    pub fn log(&mut self, (x, y, z): (f32, f32, f32), len: f32, along_x: bool) -> &mut Scene {
        let (axis, c, lo) = if along_x { (0, (y + 0.5, z + 0.5), x) } else { (1, (x + 0.5, z + 0.5), y) };
        self.cyl(Bark, axis, c, 0.55, lo, lo + len);
        self.cyl(LogEnd, axis, c, 0.44, lo - 0.03, lo + 0.15);
        self.cyl(LogEnd, axis, c, 0.44, lo + len - 0.15, lo + len + 0.03)
    }

    /// A pyramid of logs, `rows` logs wide at the bottom, nested into each other.
    pub fn log_pile(&mut self, (x, y, z): (i32, i32, i32), len: i32, along_x: bool, rows: i32) -> &mut Scene {
        for layer in 0..rows {
            for i in 0..rows - layer {
                let off = i as f32 + layer as f32 * 0.5;
                let zz = z as f32 + layer as f32 * 0.88;
                let p = if along_x { (x as f32, y as f32 + off, zz) } else { (x as f32 + off, y as f32, zz) };
                self.log(p, len as f32, along_x);
            }
        }
        self
    }

    /// A stack of sawn planks, each layer a few boards with gaps.
    pub fn plank_stack(&mut self, (x, y, z): (i32, i32, i32), (w, d): (i32, i32), layers: i32) -> &mut Scene {
        let (x, y) = (x as f32, y as f32);
        for k in 0..layers {
            let z = z as f32 + k as f32 * 0.5;
            let mut j = 0.0;
            while j < d as f32 - 0.1 {
                self.cube(Plank, [x, y + j, z], [x + w as f32, y + j + 0.62, z + 0.45]).tone(if k % 2 == 0 { 3 } else { 2 });
                j += 0.7;
            }
        }
        self
    }

    /// A big circular saw blade upright in the x–z plane at `y`, teeth round the rim, four slots.
    pub fn saw_blade(&mut self, cx: f32, y: i32, cz: f32, r: f32) -> &mut Scene {
        self.saw_blade_turned(cx, y, cz, r, 0.0)
    }

    /// [`Scene::saw_blade`] turned by `turn` radians (the frames of a spinning saw).
    pub fn saw_blade_turned(&mut self, cx: f32, y: i32, cz: f32, r: f32, turn: f32) -> &mut Scene {
        use std::f32::consts::TAU;
        let yc = y as f32 + 0.5;
        for k in 0..16 {
            let a = k as f32 / 16.0 * TAU + turn;
            self.ellipsoid(Iron, [cx + a.cos() * (r + 0.2), yc, cz + a.sin() * (r + 0.2)], [0.38, 0.12, 0.38]).tone(3);
        }
        self.cyl(Iron, 1, (cx, cz), r, yc - 0.12, yc + 0.12).tone(2);
        self.cyl(Iron, 1, (cx, cz), r - 0.9, yc - 0.13, yc + 0.13).tone(3);
        self.cyl(Iron, 1, (cx, cz), r - 1.1, yc - 0.14, yc + 0.14).tone(2);
        // Expansion slots: four short dark cuts in from the rim, so the turning shows.
        for k in 0..4 {
            let a = k as f32 / 4.0 * TAU + turn;
            let at = |d: f32| [cx + a.cos() * d, yc, cz + a.sin() * d];
            self.bar(Dark, at(r - 2.4), at(r - 0.5), 0.34, 0.32).tone(0);
        }
        self.cyl(Dark, 1, (cx, cz), 0.7, yc - 0.35, yc + 0.35).tone(0)
    }

    /// A banner on a pole, the cloth hanging towards +x.
    pub fn banner(&mut self, (x, y, z0): (i32, i32, i32), pole: i32, (cw, ch): (i32, i32)) -> &mut Scene {
        if self.theme == Theme::Asian {
            return self.asian_banner((x, y, z0), pole, (cw, ch));
        }
        let (x, y, z0, top) = (x as f32 + 0.5, y as f32 + 0.5, z0 as f32, (z0 + pole) as f32);
        self.cyl(Beam, 2, (x, y), 0.2, z0, top + 0.2).tone(0);
        self.ellipsoid(Gold, [x, y, top + 0.35], [0.3, 0.3, 0.3]).tone(1);
        self.cube(Banner, [x + 0.15, y - 0.1, top - ch as f32 - 0.1], [x + 0.5 + cw as f32, y + 0.1, top - 0.1]).tone(1);
        self.cube(Banner, [x + 0.15, y - 0.12, top - 0.7], [x + 0.5 + cw as f32, y + 0.12, top - 0.4]).tone(0)
    }

    /// A chopping block with an axe stuck in it.
    pub fn chopping_block(&mut self, (x, y): (i32, i32)) -> &mut Scene {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        self.cyl(Bark, 2, (x, y), 0.6, 0.0, 1.1);
        self.cyl(LogEnd, 2, (x, y), 0.5, 1.0, 1.12).tone(1);
        self.cube(Iron, [x - 0.1, y - 0.35, 1.05], [x + 0.1, y + 0.25, 1.55]).tone(2);
        self.rod(Beam, [x, y + 0.1, 1.4], [x, y + 1.6, 2.5], 0.12).tone(2)
    }

    /// A rail fence around `a..b`: posts every third cell and at the corners, two rails between them.
    /// Cells where `gate(x, y)` is true are left open.
    pub fn fence(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), gate: impl Fn(i32, i32) -> bool) -> &mut Scene {
        let sides: [Vec<(i32, i32)>; 4] = [
            (x0..x1).map(|x| (x, y0)).collect(),
            (x0..x1).map(|x| (x, y1 - 1)).collect(),
            (y0..y1).map(|y| (x0, y)).collect(),
            (y0..y1).map(|y| (x1 - 1, y)).collect(),
        ];
        for (n, side) in sides.iter().enumerate() {
            let along_x = n < 2;
            // Runs of cells without a gate get rails.
            let mut run: Vec<(i32, i32)> = Vec::new();
            for &(x, y) in side.iter().chain([&(i32::MIN, i32::MIN)]) {
                if x != i32::MIN && !gate(x, y) {
                    run.push((x, y));
                    continue;
                }
                if let (Some(&a), Some(&b)) = (run.first(), run.last()) {
                    if self.theme != Theme::Default {
                        self.fence_run(a, b, along_x);
                        run.clear();
                        continue;
                    }
                    for z in [0.55, 1.35] {
                        let (lo, hi) = if along_x {
                            ([a.0 as f32 + 0.2, a.1 as f32 + 0.38, z], [b.0 as f32 + 0.8, a.1 as f32 + 0.62, z + 0.3])
                        } else {
                            ([a.0 as f32 + 0.38, a.1 as f32 + 0.2, z], [a.0 as f32 + 0.62, b.1 as f32 + 0.8, z + 0.3])
                        };
                        self.cube(Plank, lo, hi).tone(1);
                    }
                }
                run.clear();
            }
        }
        for y in y0..y1 {
            for x in x0..x1 {
                let ring = x == x0 || y == y0 || x == x1 - 1 || y == y1 - 1;
                let corner = (x == x0 || x == x1 - 1) && (y == y0 || y == y1 - 1);
                if ring && !gate(x, y) && (corner || (x + y).rem_euclid(3) == 0) {
                    match self.theme {
                        Theme::Default => self.cyl(Beam, 2, (x as f32 + 0.5, y as f32 + 0.5), 0.24, 0.0, 2.1),
                        Theme::Asian => self.cyl(Bamboo, 2, (x as f32 + 0.5, y as f32 + 0.5), 0.2, 0.0, 2.3),
                        Theme::Desert => self,
                    };
                }
            }
        }
        self
    }

    /// One run of fence between gates (cells `a..=b`) in the theme's way: a low mud wall in the
    /// desert, bamboo rails in the East Asian theme.
    pub(crate) fn fence_run(&mut self, a: (i32, i32), b: (i32, i32), along_x: bool) -> &mut Scene {
        if self.theme == Theme::Desert {
            return self.mud_wall(a, b, along_x);
        }
        for z in [0.6, 1.3, 2.0] {
            let (p, q) = if along_x {
                ([a.0 as f32 + 0.1, a.1 as f32 + 0.5, z], [b.0 as f32 + 0.9, a.1 as f32 + 0.5, z])
            } else {
                ([a.0 as f32 + 0.5, a.1 as f32 + 0.1, z], [a.0 as f32 + 0.5, b.1 as f32 + 0.9, z])
            };
            self.rod(Bamboo, p, q, 0.11).tone(1);
        }
        self
    }

    /// A barrel standing at (x, y, z): bulging staves with dark hoops.
    pub fn barrel(&mut self, (x, y, z): (i32, i32, i32)) -> &mut Scene {
        if self.theme == Theme::Desert {
            return self.jar((x, y, z));
        }
        // Stacked barrels sit on the ones below (a kit barrel is 3 high, these 2.6).
        let (c, z) = ((x as f32 + 0.5, y as f32 + 0.5), z as f32 * 0.88);
        self.frustum(Plank, c, z, z + 1.3, 0.42, 0.53).tone(1);
        self.frustum(Plank, c, z + 1.3, z + 2.6, 0.53, 0.42).tone(1);
        for h in [0.35, 2.15] {
            self.cyl(Beam, 2, c, 0.5, z + h, z + h + 0.18).tone(0);
        }
        self.cyl(Plank, 2, c, 0.36, z + 2.5, z + 2.62).tone(3)
    }

    /// A wooden crate, `s` units on a side, its edges framed.
    pub fn crate_box(&mut self, (x, y, z): (i32, i32, i32), s: i32) -> &mut Scene {
        let (x, y, z, s) = (x as f32, y as f32, z as f32, s as f32 * 0.92);
        self.rounded(Plank, [x, y, z], [x + s, y + s, z + s], 0.05).tone(2);
        self.cube(Plank, [x + s - 0.15, y + 0.1, z + 0.1], [x + s + 0.04, y + s - 0.1, z + s - 0.1]).tone(1);
        self.cube(Plank, [x + 0.1, y + s - 0.15, z + 0.1], [x + s - 0.1, y + s + 0.04, z + s - 0.1]).tone(1);
        self.rod(Plank, [x + s + 0.02, y + 0.2, z + 0.2], [x + s + 0.02, y + s - 0.2, z + s - 0.2], 0.1).tone(3);
        self.rod(Plank, [x + 0.2, y + s + 0.02, z + 0.2], [x + s - 0.2, y + s + 0.02, z + s - 0.2], 0.1).tone(3)
    }

    /// A sack of grain or flour, tied at the top.
    pub fn sack(&mut self, (x, y, z): (i32, i32, i32)) -> &mut Scene {
        let (x, y, z) = (x as f32 + 0.5, y as f32 + 0.5, z as f32);
        self.ellipsoid(Plaster, [x, y, z + 0.8], [0.6, 0.55, 0.85]).tone(1);
        self.ellipsoid(Plaster, [x, y, z + 1.7], [0.22, 0.22, 0.25]).tone(0)
    }

    /// A rough heap of `mat`, radius `r`, `h` high, with a few lumps.
    pub fn heap(&mut self, (cx, cy): (f32, f32), r: f32, h: i32, mat: Mat) -> &mut Scene {
        let h = h as f32 * 0.85;
        self.ellipsoid(mat, [cx, cy, 0.0], [r + 0.3, r + 0.3, h]);
        for k in 0..5 {
            let a = rnd(k, 1, mat as u32) * std::f32::consts::TAU;
            let d = (r + 0.3) * (0.35 + 0.4 * rnd(k, 2, mat as u32));
            let z = h * (1.0 - (d / (r + 0.3)).powi(2)).max(0.0).sqrt();
            let s = 0.35 + 0.3 * rnd(k, 3, mat as u32);
            self.ellipsoid(mat, [cx + a.cos() * d, cy + a.sin() * d, z - s * 0.4], [s * 1.3, s * 1.3, s]);
        }
        self
    }

    /// A lumpy rock outcrop around `c` with radii `r`, tufts of grass on top.
    pub fn rock_mass(&mut self, c: (f32, f32, f32), r: (f32, f32, f32), seed: u32) -> &mut Scene {
        use std::f32::consts::TAU;
        let (m, w, d) = (self.margin, self.w as f32, self.d as f32);
        let fit = |x: f32, y: f32, s: f32| (x.clamp(s - m, w - m - s), y.clamp(s - m, d - m - s));
        // A low base with sloping sides, then outcrops of different heights standing on it: tall at
        // the back (low x and y), stepping down toward the front, each with a flat, tilted-looking top.
        let rb = r.0.min(r.1);
        self.frustum(Rock, (c.0, c.1), 0.0, c.2 + r.2 * 0.3, rb * 0.98, rb * 0.82);
        let mut tops = Vec::new();
        for k in 0..6 {
            let a = rnd(k, 1, seed) * TAU;
            let dist = 0.3 + 0.35 * rnd(k, 2, seed);
            let rad = rb * (0.38 + 0.18 * rnd(k, 4, seed));
            let (x, y) = fit(c.0 + a.cos() * dist * r.0, c.1 + a.sin() * dist * r.1, rad * 1.2);
            let back = ((c.0 - x) / r.0 + (c.1 - y) / r.1) * 0.5;
            let top = c.2 + r.2 * (0.5 + 0.35 * back + 0.2 * rnd(k, 3, seed)).min(0.85);
            self.frustum(Rock, (x, y), 0.0, top, rad * 1.2, rad * 0.62);
            // A slab on top, offset a little, so the tops are not flat discs.
            let (sx, sy) = (x + (rnd(k, 5, seed) - 0.5) * rad * 0.6, y + (rnd(k, 6, seed) - 0.5) * rad * 0.6);
            let sr = rad * 0.55;
            self.rounded(Rock, [sx - sr, sy - sr * 0.8, top - 1.2], [sx + sr, sy + sr * 0.8, top + 0.7], 0.5);
            tops.push((sx, sy, top + 0.7, sr));
        }
        // Boulders fallen around the foot.
        for k in 0..6 {
            let a = rnd(k, 7, seed) * TAU;
            let s = 0.8 + 0.8 * rnd(k, 8, seed);
            let (x, y) = fit(c.0 + a.cos() * r.0 * 0.92, c.1 + a.sin() * r.1 * 0.92, s);
            self.rounded(Rock, [x - s, y - s * 0.9, 0.0], [x + s, y + s * 0.9, s * 1.3], s * 0.45);
        }
        // Moss and grass on the highest tops.
        tops.sort_by(|p, q| q.2.total_cmp(&p.2));
        for (k, &(x, y, z, sr)) in tops.iter().take(3).enumerate() {
            let o = (rnd(k as i32, 9, seed) - 0.5) * sr;
            self.ellipsoid(Leaves, [x + o, y - o * 0.5, z - 0.15], [sr * 0.5, sr * 0.45, 0.35]);
        }
        self
    }

    /// A close bunch of ripe ears. Offset tips give the crown a stepped silhouette.
    pub(crate) fn wheat_clump(&mut self, x: f32, y: f32, h: f32) {
        self.rounded(Grain, [x - 0.38, y - 0.28, 0.0], [x + 0.38, y + 0.28, h - 0.45], 0.12).tone(1);
        for (dx, dy, step) in [(-0.27, 0.04, -0.35), (0.0, -0.14, 0.15), (0.29, 0.1, -0.12)] {
            self.rounded(Grain, [x + dx - 0.18, y + dy - 0.17, h - 0.85],
                [x + dx + 0.18, y + dy + 0.17, h + step], 0.08).tone(3);
        }
    }

    /// A grain field on `a..b`: earth on the ground layer and rows of stalks across y.
    pub fn grain_field(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32)) -> &mut Scene {
        self.ground_rect(Dirt, 0.6, (x0 as f32, y0 as f32), (x1 as f32, y1 as f32), true);
        let mut y = y0;
        while y < y1 {
            let mut x = x0 as f32 + 0.5;
            let mut k = 0;
            while x <= x1 as f32 - 0.5 {
                self.wheat_clump(x, y as f32 + 0.5, 1.9 + 0.65 * rnd(k, y, 18));
                x += 1.18;
                k += 1;
            }
            y += 2;
        }
        self
    }

    /// Mine rails from (x, y) along +x or +y out to the edge: ballast and sleepers on the ground
    /// layer, two raised iron rails.
    pub fn rails(&mut self, (x, y): (i32, i32), along_x: bool) -> &mut Scene {
        let end = if along_x { self.w } else { self.d } as f32 - self.margin;
        let (x, y) = (x as f32, y as f32);
        let start = if along_x { x } else { y };
        let mut i = start;
        if along_x {
            self.ground_rect(Yard, 0.8, (x, y), (end, y + 3.0), true);
        } else {
            self.ground_rect(Yard, 0.8, (x, y), (x + 3.0, end), true);
        }
        while i < end {
            if along_x {
                self.ground_rect(Beam, 1.0, (i + 0.2, y + 0.1), (i + 0.8, y + 2.9), false);
            } else {
                self.ground_rect(Beam, 1.0, (x + 0.1, i + 0.2), (x + 2.9, i + 0.8), false);
            }
            i += 1.2;
        }
        for j in [0.6, 2.4] {
            if along_x {
                self.cube(Iron, [x, y + j - 0.12, 0.0], [end, y + j + 0.12, 0.2]).tone(2);
            } else {
                self.cube(Iron, [x + j - 0.12, y, 0.0], [x + j + 0.12, end, 0.2]).tone(2);
            }
        }
        self
    }

    /// A mine cart, 3 × 3 on dark wheels, heaped with `load`.
    pub fn cart(&mut self, (x, y): (i32, i32), load: Mat) -> &mut Scene {
        let (x, y) = (x as f32, y as f32);
        for (wx, wy) in [(x + 0.8, y), (x + 2.2, y), (x + 0.8, y + 2.8), (x + 2.2, y + 2.8)] {
            self.cyl(Dark, 1, (wx, 0.55), 0.55, wy, wy + 0.25).tone(0);
        }
        self.rounded(Beam, [x, y + 0.15, 0.5], [x + 3.0, y + 2.85, 2.6], 0.1);
        self.carve([x + 0.25, y + 0.4, 1.3], [x + 2.75, y + 2.6, 2.8]);
        for (a, b) in [(0.0, 0.25), (2.75, 3.0)] {
            self.cube(Iron, [x + a - 0.03, y + 0.1, 0.5], [x + b + 0.03, y + 2.9, 2.65]).tone(1);
        }
        self.ellipsoid(load, [x + 1.5, y + 1.5, 2.2], [1.35, 1.25, 1.1])
    }

    /// An upright wheel in the x–z plane at `y` (grindstone, cart wheel) with a dark hub.
    pub fn wheel(&mut self, cx: f32, y: i32, cz: f32, r: f32, mat: Mat) -> &mut Scene {
        let y = y as f32;
        self.cyl(mat, 1, (cx, cz), r, y + 0.25, y + 0.75);
        self.cyl(Dark, 1, (cx, cz), 0.35, y + 0.1, y + 0.9).tone(0)
    }

    /// A pig facing +x, its back at about z = 2.6.
    pub fn pig(&mut self, (x, y): (i32, i32)) -> &mut Scene {
        let (x, y) = (x as f32, y as f32);
        for (dx, dy) in [(0.6, 0.4), (3.2, 0.4), (0.6, 1.6), (3.2, 1.6)] {
            self.cyl(Pig, 2, (x + dx, y + dy), 0.28, 0.0, 1.2).tone(0);
        }
        self.ellipsoid(Pig, [x + 1.9, y + 1.0, 1.7], [2.0, 1.05, 0.95]).tone(2);
        self.ellipsoid(Pig, [x + 3.9, y + 1.0, 1.85], [0.75, 0.75, 0.7]).tone(2);
        self.cyl(Pig, 0, (y + 1.0, 1.7), 0.32, x + 4.3, x + 4.85).tone(0);
        for dy in [0.5, 1.5] {
            self.ellipsoid(Pig, [x + 3.7, y + dy, 2.5], [0.2, 0.25, 0.3]).tone(1);
        }
        self.rod(Pig, [x - 0.05, y + 1.0, 2.0], [x - 0.35, y + 1.0, 2.3], 0.1).tone(1)
    }

    /// A grey donkey facing +x: pale muzzle, dark mane and long ears.
    pub fn donkey(&mut self, (x, y): (i32, i32)) -> &mut Scene {
        let (x, y) = (x as f32, y as f32);
        for (dx, dy) in [(0.5, 0.45), (3.4, 0.45), (0.5, 1.55), (3.4, 1.55)] {
            self.cyl(Hide, 2, (x + dx, y + dy), 0.25, 0.4, 2.2).tone(0);
            self.cyl(Dark, 2, (x + dx, y + dy), 0.27, 0.0, 0.45).tone(1);
        }
        self.ellipsoid(Hide, [x + 2.0, y + 1.0, 2.9], [2.2, 1.0, 1.0]).tone(1);
        self.rod(Hide, [x + 3.7, y + 1.0, 3.2], [x + 4.4, y + 1.0, 4.6], 0.55).tone(1);
        self.rod(Dark, [x + 3.6, y + 1.0, 3.7], [x + 4.2, y + 1.0, 5.1], 0.25).tone(1);
        self.ellipsoid(Hide, [x + 4.8, y + 1.0, 4.6], [0.9, 0.55, 0.55]).tone(1);
        self.ellipsoid(Plaster, [x + 5.5, y + 1.0, 4.45], [0.4, 0.45, 0.4]).tone(0);
        for dy in [0.7, 1.3] {
            self.rod(Dark, [x + 4.5, y + dy, 5.0], [x + 4.3, y + dy + (dy - 1.0) * 0.6, 6.3], 0.18).tone(1);
        }
        self.rod(Dark, [x - 0.1, y + 1.0, 3.2], [x - 0.5, y + 1.0, 1.9], 0.13).tone(1)
    }

    /// A pond on the ground layer, deeper in the middle.
    pub fn pond(&mut self, c: (f32, f32), r: f32) -> &mut Scene {
        self.pond_lobes(&[(c, r)])
    }

    /// A pond of overlapping round lobes (centre, radius), for an uneven shore: a muddy rim, then
    /// shallow water, then deeper toward each lobe's middle.
    pub fn pond_lobes(&mut self, lobes: &[((f32, f32), f32)]) -> &mut Scene {
        for &(c, r) in lobes {
            self.ground_disc(Dirt, 1.0, c, r + 0.5);
        }
        for &(c, r) in lobes {
            self.ground_disc(Water, 2.0, c, r);
        }
        for &(c, r) in lobes {
            self.ground_disc(Water, 1.0, c, r - 1.3);
        }
        for &(c, r) in lobes {
            self.ground_disc(Water, 0.0, c, r * 0.45);
        }
        self
    }

    /// A trodden path on the ground layer from (x, y) out to the edge along +x or +y, `w` wide.
    /// Coordinates are in the grown footprint (yard included), like [`crate::kit::trodden_path`].
    pub fn path(&mut self, (x, y): (i32, i32), w: i32, along_x: bool) -> &mut Scene {
        let m = self.margin;
        let (x, y) = (x as f32 - m, y as f32 - m);
        let (wd, dd) = (self.w as f32 - m, self.d as f32 - m);
        if along_x {
            self.ground_rect(Yard, 3.0, (x, y), (wd + 1.0, y + w as f32), true)
        } else {
            self.ground_rect(Yard, 3.0, (x, y), (x + w as f32, dd + 1.0), true)
        }
    }

    /// An upright cylinder as in [`crate::kit::cylinder`] (the kit fills cells whose centres lie
    /// within `r`, so the shape is a little wider).
    pub fn tower(&mut self, mat: Mat, c: (f32, f32), r: f32, z0: f32, z1: f32) -> &mut Scene {
        self.cyl(mat, 2, c, r + 0.2, z0, z1)
    }

    /// A pointed cone roof like [`crate::kit::cone_roof`].
    pub fn cone_roof(&mut self, c: (f32, f32), r: f32, z0: f32, mat: Mat) -> &mut Scene {
        match self.theme {
            Theme::Desert => return self.dome(c, r + 0.4, z0, if mat == Tile { Glaze } else { Plaster }),
            Theme::Asian => return self.pavilion_roof(c, r + 0.9, z0, mat),
            Theme::Default => {}
        }
        let levels = (r * 1.6).ceil();
        self.frustum(mat, c, z0, z0 + levels + 0.4, r + 0.55, 0.0)
    }

    /// Battlements on the ring of `a..b`, `t` thick: merlons a unit wide with gaps between.
    pub fn battlements(&mut self, (x0, y0): (f32, f32), (x1, y1): (f32, f32), z: f32, t: f32, mat: Mat) -> &mut Scene {
        match self.theme {
            Theme::Desert => return self.stepped_merlons((x0, y0), (x1, y1), z, t, mat),
            Theme::Asian => return self.wall_coping((x0, y0), (x1, y1), z, t),
            Theme::Default => {}
        }
        let mut u = x0;
        while u + 1.0 <= x1 {
            self.cube(mat, [u, y0, z], [u + 1.0, y0 + t, z + 1.0]);
            self.cube(mat, [u, y1 - t, z], [u + 1.0, y1, z + 1.0]);
            u += 2.0;
        }
        let mut u = y0 + 2.0;
        while u + 1.0 <= y1 - 1.0 {
            self.cube(mat, [x0, u, z], [x0 + t, u + 1.0, z + 1.0]);
            self.cube(mat, [x1 - t, u, z], [x1, u + 1.0, z + 1.0]);
            u += 2.0;
        }
        self
    }
}
