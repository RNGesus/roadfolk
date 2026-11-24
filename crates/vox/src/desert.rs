//! The desert theme: thick mud-brick walls with soft corners, whitewash, palm-trunk beams whose
//! ends show under the roof line, flat roofs behind parapets, barrel vaults and domes, arched
//! openings with wooden grilles, cloth awnings, clay jars and low mud walls round the pens. The
//! parts here are what [`crate::parts`] switches to when a scene's theme is
//! [`crate::Theme::Desert`]; the landmarks with models of their own and the trees follow.

use crate::kit::Side;
use crate::parts::on_wall;
use crate::shape::{Scene, V3};
use crate::Mat::{self, *};
use crate::Theme;

impl Scene {
    /// Walls of `mat` (mud brick, whitewash or sandstone) on `a..b`: soft corners, a darker
    /// footing, and the ends of the palm-trunk roof beams poking out under the roof line on the
    /// visible sides. Returns the material for the roof's parapet.
    pub(crate) fn desert_walls(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), z0: f32, z1: f32, mat: Mat) -> Mat {
        let (x0, y0, x1, y1) = (x0 as f32, y0 as f32, x1 as f32, y1 as f32);
        self.rounded(mat, [x0, y0, z0 - 0.3], [x1, y1, z1 + 0.2], 0.3);
        self.rounded(mat, [x0 - 0.1, y0 - 0.1, z0 - 0.3], [x1 + 0.1, y1 + 0.1, z0 + 0.5], 0.2).tone(0);
        self.vigas((x0, y0), (x1, y1), z1 - 0.45);
        mat
    }

    /// Beam ends along the two visible faces of `lo..hi` at height `z`.
    pub(crate) fn vigas(&mut self, (x0, y0): (f32, f32), (x1, y1): (f32, f32), z: f32) -> &mut Scene {
        let mut u = x0 + 1.1;
        while u < x1 - 0.8 {
            self.cyl(PalmWood, 1, (u, z), 0.2, y1 - 0.3, y1 + 0.5);
            u += 1.6;
        }
        let mut u = y0 + 1.1;
        while u < y1 - 0.8 {
            self.cyl(PalmWood, 0, (u, z), 0.2, x1 - 0.3, x1 + 0.5);
            u += 1.6;
        }
        self
    }

    /// What a gable roof over `lo..hi` becomes in the desert, chosen by its roof material: tile
    /// gives a whitewashed barrel vault, thatch or sod a flat roof with a palm-frond shade on it,
    /// slate a flat roof with stepped merlons, anything else a flat roof behind a plain parapet
    /// with rain spouts. Narrow roofs over posts (wells, adits) become a deck of palm beams under
    /// frond matting. `gable` is the wall material, used for the parapet.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn desert_roof(&mut self, (x0, y0): (f32, f32), (x1, y1): (f32, f32), z0: f32, along_x: bool, oh: f32, mat: Mat, gable: Mat) -> &mut Scene {
        if (x1 - x0).min(y1 - y0) <= 3.5 {
            let o = oh * 0.6;
            let (span, n) = if along_x { (x1 - x0 + 2.0 * o, ((x1 - x0) / 1.2) as i32) } else { (y1 - y0 + 2.0 * o, ((y1 - y0) / 1.2) as i32) };
            for k in 0..=n {
                let t = k as f32 / n.max(1) as f32;
                if along_x {
                    let x = x0 - o + 0.3 + t * (span - 0.6);
                    self.cyl(PalmWood, 1, (x, z0 + 0.22), 0.22, y0 - o - 0.3, y1 + o + 0.3);
                } else {
                    let y = y0 - o + 0.3 + t * (span - 0.6);
                    self.cyl(PalmWood, 0, (y, z0 + 0.22), 0.22, x0 - o - 0.3, x1 + o + 0.3);
                }
            }
            return self.rounded(Thatch, [x0 - o, y0 - o, z0 + 0.35], [x1 + o, y1 + o, z0 + 0.9], 0.25).tone(1);
        }
        let (lo, hi) = ((x0, y0), (x1, y1));
        match mat {
            Tile => {
                // A barrel vault, whitewashed, its lip proud of the walls.
                self.rounded(Plaster, [x0 - 0.15, y0 - 0.15, z0 - 0.1], [x1 + 0.15, y1 + 0.15, z0 + 0.35], 0.12).tone(1);
                if along_x {
                    let r = (y1 - y0) / 2.0;
                    self.cyl(Plaster, 0, ((y0 + y1) / 2.0, z0), r * 0.98, x0 - 0.05, x1 + 0.05);
                    self.cyl(Plaster, 0, ((y0 + y1) / 2.0, z0), r * 1.02, x1 - 0.3, x1 + 0.12).tone(1)
                } else {
                    let r = (x1 - x0) / 2.0;
                    self.cyl(Plaster, 1, ((x0 + x1) / 2.0, z0), r * 0.98, y0 - 0.05, y1 + 0.05);
                    self.cyl(Plaster, 1, ((x0 + x1) / 2.0, z0), r * 1.02, y1 - 0.3, y1 + 0.12).tone(1)
                }
            }
            Thatch | Leaves => {
                self.flat_roof(lo, hi, z0, gable, false);
                // A frond shade on four poles over the back half of the roof.
                let (xm, ym) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
                let (a, b) = ((x0 + 0.8, y0 + 0.8), (if along_x { xm + 1.0 } else { x1 - 0.8 }, if along_x { y1 - 0.8 } else { ym + 1.0 }));
                for (x, y) in [(a.0, a.1), (b.0, a.1), (a.0, b.1), (b.0, b.1)] {
                    self.cyl(PalmWood, 2, (x, y), 0.17, z0 + 0.4, z0 + 2.9);
                }
                self.rounded(Thatch, [a.0 - 0.6, a.1 - 0.6, z0 + 2.8], [b.0 + 0.6, b.1 + 0.6, z0 + 3.25], 0.2).tone(1);
                // The ends of the fronds sticking out over the edges.
                let mut u = a.0 - 0.2;
                while u < b.0 + 0.3 {
                    self.bar(Thatch, [u, b.1, z0 + 3.1], [u + 0.25, b.1 + 1.1, z0 + 2.8], 0.35, 0.12).tone(0);
                    u += 0.8;
                }
                let mut u = a.1 - 0.2;
                while u < b.1 + 0.3 {
                    self.bar(Thatch, [b.0, u, z0 + 3.1], [b.0 + 1.1, u + 0.25, z0 + 2.8], 0.35, 0.12).tone(0);
                    u += 0.8;
                }
                self
            }
            Slate | Canvas => self.flat_roof(lo, hi, z0, gable, true),
            _ => {
                self.flat_roof(lo, hi, z0, gable, false);
                // Rain spouts out of the parapet on the visible sides.
                for t in [0.3, 0.7] {
                    let (x, y) = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
                    self.cyl(PalmWood, 1, (x, z0 + 0.75), 0.16, y1 - 0.2, y1 + 1.0).tone(1);
                    self.cyl(PalmWood, 0, (y, z0 + 0.75), 0.16, x1 - 0.2, x1 + 1.0).tone(1);
                }
                self
            }
        }
    }

    /// A flat roof on `lo..hi` at `z0` behind a parapet of `mat`, with stepped merlons if `merlons`.
    pub(crate) fn flat_roof(&mut self, (x0, y0): (f32, f32), (x1, y1): (f32, f32), z0: f32, mat: Mat, merlons: bool) -> &mut Scene {
        let e = 0.15;
        self.rounded(mat, [x0 - e, y0 - e, z0 - 0.2], [x1 + e, y1 + e, z0 + 0.45], 0.12);
        self.cube(mat, [x0 + 0.3, y0 + 0.3, z0 + 0.3], [x1 - 0.3, y1 - 0.3, z0 + 0.46]).tone(1);
        let (lo, hi) = ((x0 - e, y0 - e), (x1 + e, y1 + e));
        self.ring_walls(mat, lo, hi, z0 + 0.4, z0 + 1.2, 0.45);
        if merlons {
            self.stepped_merlons(lo, hi, z0 + 1.2, 0.45, mat);
        }
        self
    }

    /// Stepped merlons along the ring `lo..hi`, `t` thick, from `z`.
    pub(crate) fn stepped_merlons(&mut self, (x0, y0): (f32, f32), (x1, y1): (f32, f32), z: f32, t: f32, mat: Mat) -> &mut Scene {
        let merlon = |s: &mut Scene, lo: (f32, f32), hi: (f32, f32), along_x: bool| {
            s.cube(mat, [lo.0, lo.1, z], [hi.0, hi.1, z + 0.6]);
            let (i0, i1) = if along_x { ((lo.0 + 0.22, lo.1), (hi.0 - 0.22, hi.1)) } else { ((lo.0, lo.1 + 0.22), (hi.0, hi.1 - 0.22)) };
            s.cube(mat, [i0.0, i0.1, z + 0.6], [i1.0, i1.1, z + 1.05]);
        };
        let mut u = x0;
        while u + 1.0 <= x1 + 0.01 {
            merlon(self, (u, y0), (u + 1.0, y0 + t), true);
            merlon(self, (u, y1 - t), (u + 1.0, y1), true);
            u += 2.0;
        }
        let mut u = y0 + 2.0;
        while u + 1.0 <= y1 - 1.0 {
            merlon(self, (x0, u), (x0 + t, u + 1.0), false);
            merlon(self, (x1 - t, u), (x1, u + 1.0), false);
            u += 2.0;
        }
        self
    }

    /// An arch in the wall of `side` (face at `face`): an upright opening `a0..a1` from `z0` whose
    /// round head springs at `zs`, from `inn` inside the face to `out` outside. `None` carves it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn arch(&mut self, mat: Option<Mat>, side: Side, face: f32, inn: f32, out: f32, (a0, a1): (f32, f32), z0: f32, zs: f32) -> &mut Scene {
        let (lo, hi) = on_wall(side, face, inn, out, (a0, a1), (z0, zs));
        match mat {
            Some(m) => self.cube(m, lo, hi),
            None => self.carve(lo, hi),
        };
        let tone = self.prims.last().and_then(|p| p.tone);
        self.wall_cyl(mat, side, face, inn, out, (a0 + a1) / 2.0, zs, (a1 - a0) / 2.0);
        if let Some(t) = tone {
            self.tone(t);
        }
        self
    }

    /// An arched doorway: a whitewashed surround, the opening, a plank door set deep in it.
    pub(crate) fn desert_door(&mut self, side: Side, face: f32, at: i32, z0: i32, w: i32, h: i32) -> &mut Scene {
        let (a0, a1, zb, zt) = (at as f32, (at + w) as f32, z0 as f32, (z0 + h) as f32);
        let zs = zt - (a1 - a0) / 2.0;
        self.arch(Some(Plaster), side, face, 0.3, 0.1, (a0 - 0.35, a1 + 0.35), zb, zs).tone(2);
        self.arch(None, side, face, 0.6, 0.3, (a0, a1), zb, zs);
        self.arch(Some(PalmWood), side, face, 1.0, -0.42, (a0, a1), zb, zs).tone(1);
        let mut u = a0 + 0.5;
        while u < a1 - 0.1 {
            let (lo, hi) = on_wall(side, face, 0.6, -0.4, (u - 0.05, u + 0.05), (zb, zs));
            self.cube(PalmWood, lo, hi).tone(0);
            u += 0.5;
        }
        // Iron studs across the middle.
        for k in 0..w * 2 {
            let (lo, hi) = on_wall(side, face, 0.5, -0.36, (a0 + 0.2 + k as f32 * 0.5, a0 + 0.32 + k as f32 * 0.5), (zb + 1.4, zb + 1.55));
            self.cube(Iron, lo, hi).tone(1);
        }
        self
    }

    /// A small arched window with a wooden grille and a whitewashed sill.
    pub(crate) fn desert_window(&mut self, side: Side, face: f32, at: i32, z0: i32, w: i32, h: i32) -> &mut Scene {
        let (a0, a1, zb, zt) = (at as f32, (at + w) as f32, z0 as f32, (z0 + h) as f32);
        let zs = zt - (a1 - a0) / 2.0;
        self.arch(Some(Plaster), side, face, 0.3, 0.06, (a0 - 0.25, a1 + 0.25), zb, zs).tone(2);
        self.arch(None, side, face, 0.35, 0.3, (a0, a1), zb, zs);
        self.arch(Some(Dark), side, face, 0.6, -0.3, (a0, a1), zb, zs).tone(1);
        let bars = if w >= 2 { 2 } else { 1 };
        for k in 1..=bars {
            let u = a0 + (a1 - a0) * k as f32 / (bars + 1) as f32;
            let (lo, hi) = on_wall(side, face, 0.4, -0.2, (u - 0.08, u + 0.08), (zb, zt));
            self.cube(PalmWood, lo, hi).tone(1);
        }
        let (lo, hi) = on_wall(side, face, 0.4, -0.2, (a0, a1), (zs - 0.08, zs + 0.08));
        self.cube(PalmWood, lo, hi).tone(1);
        let (lo, hi) = on_wall(side, face, 0.3, 0.22, (a0 - 0.3, a1 + 0.3), (zb - 0.3, zb));
        self.cube(Plaster, lo, hi).tone(2)
    }

    /// A clay flue with a dark mouth.
    pub(crate) fn desert_flue(&mut self, x: i32, y: i32, z0: i32, z1: i32) -> &mut Scene {
        let c = (x as f32 + 0.5, y as f32 + 0.5);
        self.frustum(Adobe, c, z0 as f32, z1 as f32, 0.75, 0.5);
        self.cyl(Adobe, 2, c, 0.62, z1 as f32 - 0.35, z1 as f32).tone(3);
        self.cyl(Dark, 2, c, 0.35, z1 as f32 - 0.3, z1 as f32 + 0.02).tone(0)
    }

    /// A wind tower on `x..x+s, y..y+s` from `z0` to `z1`: tall slots near the top on every side
    /// catch the breeze, a flat cap over them.
    pub fn windcatcher(&mut self, (x, y): (f32, f32), s: f32, z0: f32, z1: f32, mat: Mat) -> &mut Scene {
        self.rounded(mat, [x, y, z0], [x + s, y + s, z1], 0.15);
        self.rounded(mat, [x - 0.15, y - 0.15, z1 - 0.35], [x + s + 0.15, y + s + 0.15, z1 + 0.15], 0.1).tone(3);
        let n = ((s - 0.4) / 0.7).floor().max(1.0) as i32;
        let step = (s - 0.4) / n as f32;
        for k in 0..n {
            let a = x + 0.2 + step * k as f32 + 0.15;
            let b = y + 0.2 + step * k as f32 + 0.15;
            let (za, zb) = (z1 - 2.6, z1 - 0.6);
            self.cube(Dark, [a, y + s - 0.25, za], [a + step - 0.3, y + s + 0.02, zb]).tone(0);
            self.cube(Dark, [x + s - 0.25, b, za], [x + s + 0.02, b + step - 0.3, zb]).tone(0);
        }
        self
    }

    /// A dome of `mat` over a ring of radius `r` at `z0`, on a drum, with a finial.
    pub fn dome(&mut self, c: (f32, f32), r: f32, z0: f32, mat: Mat) -> &mut Scene {
        self.cyl(Plaster, 2, c, r + 0.1, z0 - 0.3, z0 + 0.3).tone(1);
        self.ellipsoid(mat, [c.0, c.1, z0 + 0.25], [r, r, r * 0.95]);
        if mat == Plaster {
            self.tone(2);
        }
        let top = z0 + 0.25 + r * 0.95;
        self.cyl(Gold, 2, c, 0.12, top - 0.2, top + 1.0).tone(0);
        self.ellipsoid(Gold, [c.0, c.1, top + 0.55], [0.28, 0.28, 0.28]).tone(1)
    }

    /// A clay water jar in place of a barrel.
    pub(crate) fn jar(&mut self, (x, y, z): (i32, i32, i32)) -> &mut Scene {
        let (c, z) = ((x as f32 + 0.5, y as f32 + 0.5), z as f32 * 0.88);
        self.ellipsoid(Copper, [c.0, c.1, z + 1.05], [0.58, 0.58, 0.95]).tone(1);
        self.cyl(Copper, 2, c, 0.27, z + 1.7, z + 2.35).tone(1);
        self.cyl(Copper, 2, c, 0.36, z + 2.25, z + 2.45).tone(2);
        self.cyl(Dark, 2, c, 0.2, z + 2.3, z + 2.47).tone(0)
    }

    /// A low mud wall for a pen, over the run of fence cells `a..=b`.
    pub(crate) fn mud_wall(&mut self, a: (i32, i32), b: (i32, i32), along_x: bool) -> &mut Scene {
        let (lo, hi) = if along_x {
            ([a.0 as f32 + 0.05, a.1 as f32 + 0.2], [b.0 as f32 + 0.95, a.1 as f32 + 0.8])
        } else {
            ([a.0 as f32 + 0.2, a.1 as f32 + 0.05], [a.0 as f32 + 0.8, b.1 as f32 + 0.95])
        };
        self.rounded(Adobe, [lo[0], lo[1], 0.0], [hi[0], hi[1], 1.5], 0.25);
        // Rounded pillars at the ends.
        for (x, y) in [(a.0, a.1), (b.0, b.1)] {
            self.rounded(Adobe, [x as f32 + 0.05, y as f32 + 0.05, 0.0], [x as f32 + 0.95, y as f32 + 0.95, 2.0], 0.35).tone(2);
        }
        self
    }

    /// A striped cloth awning over `lo..hi`, high edge at `z1` against the wall on the low-x / low-y
    /// side, sloping down `drop` towards +x (`along_x` false) or +y, on two poles at the front.
    pub fn awning(&mut self, (x0, y0): (f32, f32), (x1, y1): (f32, f32), z1: f32, drop: f32, toward_x: bool) -> &mut Scene {
        let stripes = if toward_x { ((y1 - y0) / 0.7).round() as i32 } else { ((x1 - x0) / 0.7).round() as i32 };
        for k in 0..stripes.max(1) {
            let t0 = k as f32 / stripes as f32;
            let t1 = (k + 1) as f32 / stripes as f32;
            let mat = if k % 2 == 0 { Canvas } else { Banner };
            let (a, b, w) = if toward_x {
                let y = y0 + (y1 - y0) * (t0 + t1) / 2.0;
                ([x0, y, z1], [x1, y, z1 - drop], (y1 - y0) / stripes as f32 + 0.02)
            } else {
                let x = x0 + (x1 - x0) * (t0 + t1) / 2.0;
                ([x, y0, z1], [x, y1, z1 - drop], (x1 - x0) / stripes as f32 + 0.02)
            };
            self.bar(mat, a, b, w, 0.16).tone(1);
        }
        // A scalloped valance along the front edge and two poles.
        let poles = if toward_x { [(x1 - 0.3, y0 + 0.3), (x1 - 0.3, y1 - 0.3)] } else { [(x0 + 0.3, y1 - 0.3), (x1 - 0.3, y1 - 0.3)] };
        if toward_x {
            self.cube(Banner, [x1 - 0.12, y0, z1 - drop - 0.55], [x1 + 0.02, y1, z1 - drop]).tone(0);
        } else {
            self.cube(Banner, [x0, y1 - 0.12, z1 - drop - 0.55], [x1, y1 + 0.02, z1 - drop]).tone(0);
        }
        for (x, y) in poles {
            self.cyl(PalmWood, 2, (x, y), 0.14, 0.0, z1 - drop + 0.05);
        }
        self
    }
}

// ------------------------------------------------------------------ landmarks

fn site(w: i32, d: i32, h: i32, margin: i32) -> Scene {
    Scene::new(w, d, h, margin).with_yard().themed(Theme::Desert)
}

/// The seat of the realm: a walled compound with tapering corner towers, a domed hall with an
/// arcade, a wind tower, and a palm in the court.
pub fn headquarters() -> Scene {
    let mut s = site(24, 24, 30, 3);
    s.cube(Sand, [2.0, 2.0, 0.0], [22.0, 22.0, 0.3]).tone(2);
    // Battered outer walls with stepped merlons.
    s.ring_walls(Adobe, (2.0, 2.0), (22.0, 22.0), 0.0, 7.0, 2.0);
    s.rounded(Adobe, [1.8, 1.8, 0.0], [22.2, 22.2, 1.2], 0.3).tone(0);
    s.carve([4.0, 4.0, 0.5], [20.0, 20.0, 8.0]);
    s.vigas((2.0, 2.0), (22.0, 22.0), 6.3);
    s.stepped_merlons((2.0, 2.0), (22.0, 22.0), 7.0, 1.0, Adobe);
    // The gate: a tall arch in a whitewashed frame.
    s.arch(Some(Plaster), Side::PosX, 22.0, 0.3, 0.12, (9.6, 14.4), 0.0, 5.0).tone(2);
    s.arch(None, Side::PosX, 22.0, 2.5, 0.3, (10.4, 13.6), 0.0, 4.4);
    s.arch(Some(PalmWood), Side::PosX, 22.0, 2.2, -0.6, (10.4, 13.6), 0.0, 4.4).tone(1);
    // The hall: a cube under a glazed dome on a drum, an arcade on its two visible sides.
    s.rounded(Plaster, [7.0, 7.0, 0.0], [17.0, 17.0, 12.0], 0.3);
    s.cube(Plaster, [6.8, 6.8, 11.4], [17.2, 17.2, 12.2]).tone(1);
    for k in 0..3 {
        let a = 7.8 + k as f32 * 3.0;
        s.arch(None, Side::PosX, 17.0, 0.9, 0.3, (a, a + 2.2), 0.0, 4.6);
        s.arch(None, Side::PosY, 17.0, 0.9, 0.3, (a, a + 2.2), 0.0, 4.6);
        s.arch(Some(Dark), Side::PosX, 17.0, 1.4, -0.9, (a, a + 2.2), 0.0, 4.6).tone(1);
        s.arch(Some(Dark), Side::PosY, 17.0, 1.4, -0.9, (a, a + 2.2), 0.0, 4.6).tone(1);
    }
    for (at, z) in [(9, 7), (13, 7)] {
        s.window(Side::PosX, 16, at, z, 2, 3);
        s.window(Side::PosY, 16, at, z, 2, 3);
    }
    s.cyl(Plaster, 2, (12.0, 12.0), 4.3, 12.0, 14.0);
    s.cyl(Glaze, 2, (12.0, 12.0), 4.45, 13.6, 14.0).tone(0);
    s.dome((12.0, 12.0), 4.2, 14.0, Glaze);
    s.windcatcher((7.6, 7.6), 2.2, 12.0, 20.0, Adobe);
    s.banner((15, 8, 12), 7, (3, 2));
    // Tapering round towers at the corners, domed.
    for (cx, cy) in [(3.5, 3.5), (3.5, 20.5), (20.5, 3.5), (20.5, 20.5)] {
        s.frustum(Adobe, (cx, cy), 0.0, 10.0, 3.4, 2.7);
        s.cyl(Adobe, 2, (cx, cy), 3.0, 9.6, 10.3).tone(3);
        s.dome((cx, cy), 2.4, 10.3, Plaster);
    }
    // Arrow slits in the front tower.
    s.cube(Dark, [23.35, 20.25, 5.6], [23.75, 20.75, 7.8]).tone(0);
    s.cube(Dark, [20.25, 23.35, 5.6], [20.75, 23.75, 7.8]).tone(0);
    palm_at(&mut s, (5.5, 15.5), 11.0, 3);
    s.path((25, 13), 4, true);
    s
}

/// A domed granary behind an arcaded front, with jars and sacks under an awning.
pub fn storehouse() -> Scene {
    let mut s = site(18, 18, 16, 2);
    let (a, b) = ((1, 3), (17, 11));
    s.rounded(Sandstone, [0.85, 2.85, 0.0], [17.15, 11.15, 1.0], 0.1);
    s.desert_walls(a, b, 1.0, 6.0, Adobe);
    s.flat_roof((1.0, 3.0), (17.0, 11.0), 6.0, Adobe, false);
    // Three low domes over the store rooms.
    for x in [4.5, 9.0, 13.5] {
        s.dome((x, 7.0), 2.3, 6.4, Plaster);
    }
    s.door(Side::PosY, 10, 4, 1, 3, 4);
    s.door(Side::PosY, 10, 11, 1, 3, 4);
    s.window(Side::PosX, 16, 6, 3, 2, 2);
    s.awning((8.0, 11.0), (10.5, 14.5), 5.0, 1.6, false);
    for (x, y) in [(1, 12), (2, 13), (1, 14), (3, 12)] {
        s.jar((x, y, 0));
    }
    for (x, y) in [(15, 12), (16, 13), (15, 14)] {
        s.jar((x, y, 0));
    }
    s.sack((9, 12, 0));
    s.sack((9, 13, 0));
    s.path((6, 13), 3, false);
    s
}

/// A tapering mud-brick tower mill under a dome, the sail hub where every theme has it.
pub fn mill() -> Scene {
    let mut s = site(18, 18, 24, 2);
    s.frustum(Sandstone, (9.0, 9.0), 0.0, 2.0, 5.0, 4.8);
    s.frustum(Adobe, (9.0, 9.0), 2.0, 14.0, 4.7, 3.7);
    s.cyl(Adobe, 2, (9.0, 9.0), 4.0, 13.6, 14.6).tone(0);
    // Palm beams through the top of the tower, ends showing.
    for k in 0..10 {
        let a = k as f32 / 10.0 * std::f32::consts::TAU;
        let (c, sn) = (a.cos(), a.sin());
        s.rod(PalmWood, [9.0 + c * 3.4, 9.0 + sn * 3.4, 13.2], [9.0 + c * 4.4, 9.0 + sn * 4.4, 13.2], 0.17);
    }
    s.dome((9.0, 9.0), 4.1, 14.6, Plaster);
    s.cyl(PalmWood, 1, (9.5, 14.5), 0.45, 11.0, 15.0).tone(0);
    s.door_at(Side::PosY, 13.6, 8, 0, 2, 4);
    s.window_at(Side::PosX, 13.1, 8, 6, 2, 2);
    s.window_at(Side::PosY, 12.85, 9, 9, 1, 2);
    for (x, y, z) in [(3, 13, 0), (4, 14, 0), (3, 15, 0), (3, 14, 1)] {
        s.sack((x, y, z));
    }
    s.jar((14, 14, 0));
    s.path((10, 16), 2, false);
    s
}

/// A domed cistern over a well head, its draw arch open to the front, a trough beside it.
pub fn well() -> Scene {
    let mut s = site(10, 10, 12, 3);
    s.rounded(Sandstone, [1.0, 1.0, 0.0], [9.0, 9.0, 1.0], 0.2).tone(1);
    s.rounded(Plaster, [1.6, 1.6, 0.8], [8.4, 8.4, 5.2], 0.4);
    s.dome((5.0, 5.0), 3.4, 5.0, Plaster);
    s.arch(None, Side::PosX, 8.4, 6.0, 0.3, (3.6, 6.4), 1.0, 3.8);
    s.arch(None, Side::PosY, 8.4, 6.0, 0.3, (3.6, 6.4), 1.0, 3.8);
    s.tower(Sandstone, (5.0, 5.0), 1.5, 0.5, 2.2);
    s.carve_cyl((5.0, 5.0), 1.0, 1.0, 2.4);
    s.cyl(Water, 2, (5.0, 5.0), 1.05, 1.5, 1.8).tone(1);
    s.rod(PalmWood, [5.0, 3.6, 3.7], [5.0, 6.4, 3.7], 0.12).tone(0);
    s.rod(Dark, [5.0, 5.0, 3.6], [5.0, 5.0, 2.6], 0.05).tone(0);
    s.cyl(Copper, 2, (5.0, 5.0), 0.35, 2.3, 2.9).tone(1);
    s
}

/// The armory: a sandstone tower with stepped merlons, a glazed shield frieze and a rack of spears.
pub fn armory() -> Scene {
    let mut s = crate::models::armory_in(Theme::Desert);
    // A wind tower rising from the back corner.
    s.windcatcher((3.2, 3.2), 2.2, 11.0, 16.5, Sandstone);
    s
}

// ------------------------------------------------------------------ trees

/// 0..1 from a hash of `i`.
fn r(i: i32, seed: u32) -> f32 {
    (crate::hash(i, 0, 0, seed) % 1000) as f32 / 1000.0
}

/// A date palm with its foot at `base`, `h` tall: a ringed trunk bending a little, a crown of
/// arching fronds and clusters of dates.
pub(crate) fn palm_at(s: &mut Scene, base: (f32, f32), h: f32, seed: u32) {
    let lean = (r(1, seed) - 0.5) * 1.6;
    let dir = r(2, seed) * std::f32::consts::TAU;
    let (lx, ly) = (dir.cos() * lean, dir.sin() * lean);
    let pts: Vec<V3> = (0..=4)
        .map(|k| {
            let t = k as f32 / 4.0;
            [base.0 + lx * t * t, base.1 + ly * t * t, h * t]
        })
        .collect();
    for (k, w) in pts.windows(2).enumerate() {
        s.rod(PalmWood, w[0], w[1], 0.5 - k as f32 * 0.04);
    }
    let top = pts[4];
    s.ellipsoid(PalmWood, [top[0], top[1], top[2] - 0.2], [0.65, 0.65, 0.6]).tone(0);
    let n = 12;
    for k in 0..n {
        let a = (k as f32 + r(10 + k, seed) * 0.6) / n as f32 * std::f32::consts::TAU;
        let (c, sn) = (a.cos(), a.sin());
        let reach = 3.3 + r(20 + k, seed) * 0.8;
        let up = [1.5, 0.7, 0.2][k as usize % 3];
        let mid = [top[0] + c * reach * 0.5, top[1] + sn * reach * 0.5, top[2] + up];
        let tip = [top[0] + c * reach, top[1] + sn * reach, top[2] + up - 2.0];
        s.rod(Palm, top, mid, 0.16).tone(1);
        s.rod(Palm, mid, tip, 0.14).tone(1);
        // The leaflets: flattened blades along the stem, widest a third of the way out.
        let blade = |s: &mut Scene, p: V3, q: V3, wide: f32| {
            let c = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0, (p[2] + q[2]) / 2.0];
            let u = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
            let len = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
            s.obox(Palm, c, u, [len / 2.0 + 0.2, wide, 0.12], 0.1);
        };
        blade(s, top, mid, 0.95);
        blade(s, mid, tip, 0.7);
    }
    for k in 0..3 {
        let a = r(40 + k, seed) * std::f32::consts::TAU;
        s.ellipsoid(Copper, [top[0] + a.cos() * 0.7, top[1] + a.sin() * 0.7, top[2] - 0.9], [0.35, 0.35, 0.5]).tone(0);
    }
}

/// A date palm (the desert's broadleaf).
pub fn palm(seed: u32) -> Scene {
    let mut s = Scene::new(9, 9, 18, 0).themed(Theme::Desert);
    palm_at(&mut s, (4.5, 4.5), 12.0 + (seed % 3) as f32 * 1.0, seed);
    s
}

/// An umbrella thorn tree: a forked trunk under a wide, flat crown (the desert's pine).
pub fn thorn_tree(seed: u32) -> Scene {
    let mut s = Scene::new(9, 9, 22, 0).themed(Theme::Desert);
    let top = 8.0 + (seed % 2) as f32 * 1.5;
    s.frustum(Bark, (4.5, 4.5), 0.0, 4.0, 0.5, 0.35);
    for k in 0..3 {
        let a = (k as f32 / 3.0 + r(5 + k, seed) * 0.2) * std::f32::consts::TAU;
        s.rod(Bark, [4.5, 4.5, 3.6], [4.5 + a.cos() * 2.4, 4.5 + a.sin() * 2.4, top], 0.22);
    }
    s.ellipsoid(Palm, [4.5, 4.5, top + 0.6], [4.3, 4.3, 1.3]);
    for k in 0..6 {
        let a = r(20 + k, seed) * std::f32::consts::TAU;
        let d = 1.5 + r(30 + k, seed) * 1.4;
        s.ellipsoid(Palm, [4.5 + a.cos() * d, 4.5 + a.sin() * d, top + 1.2 + r(40 + k, seed) * 0.6], [1.6, 1.6, 0.7]);
    }
    s
}
