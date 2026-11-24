//! The East Asian theme: halls of posts and tie beams on stone bases, plaster or board infill,
//! brackets under deep eaves, curved roofs of dark tile whose corners turn up (hipped, gabled,
//! tiered), lattice screens of paper, bamboo fences and tall cloth banners. The parts here are what
//! [`crate::parts`] switches to when a scene's theme is [`crate::Theme::Asian`]; the landmarks with
//! models of their own and the trees follow.

use crate::kit::Side;
use crate::parts::on_wall;
use crate::shape::{roof_height, RoofShape, Scene, V3};
use crate::Mat::{self, *};
use crate::Theme;

/// Positions from `a` to `b` at most `step` apart, both ends included.
fn spread(a: f32, b: f32, step: f32) -> Vec<f32> {
    let n = ((b - a) / step).round().max(1.0) as i32;
    (0..=n).map(|k| a + (b - a) * k as f32 / n as f32).collect()
}

impl Scene {
    /// Walls of `body` on `a..b` in a frame of `post`: posts at the corners and every three units
    /// or so on the visible sides, a head beam and a tie beam across them, brackets on the post
    /// heads; with `stone`, the lower two units are stone. Returns `body` for the gable ends.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn asian_walls(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), z0: f32, z1: f32, body: Mat, post: Mat, stone: bool) -> Mat {
        let (x0, y0, x1, y1) = (x0 as f32, y0 as f32, x1 as f32, y1 as f32);
        self.cube(body, [x0, y0, z0], [x1, y1, z1]);
        let mid = if stone {
            self.cube(Stone, [x0 - 0.08, y0 - 0.08, z0], [x1 + 0.08, y1 + 0.08, z0 + 2.0]);
            self.cube(Stone, [x0 - 0.14, y0 - 0.14, z0 + 1.8], [x1 + 0.14, y1 + 0.14, z0 + 2.05]).tone(3);
            z0 + 2.0 + (z1 - z0 - 2.0) * 0.45
        } else {
            z0 + (z1 - z0) * 0.5
        };
        let p = 0.12;
        for (za, zb) in [(z1 - 0.5, z1), (mid - 0.16, mid + 0.16)] {
            self.cube(post, [x0, y1 - 0.2, za], [x1 + p, y1 + p, zb]).tone(1);
            self.cube(post, [x1 - 0.2, y0, za], [x1 + p, y1 + p, zb]).tone(1);
        }
        let zp = if stone { z0 + 2.0 } else { z0 };
        let xs = spread(x0 + 0.25, x1 - 0.25, 3.0);
        let ys = spread(y0 + 0.25, y1 - 0.25, 3.0);
        for &u in &xs {
            self.cube(post, [u - 0.25, y1 - 0.2, zp], [u + 0.25, y1 + p + 0.03, z1]);
            self.cube(post, [u - 0.2, y1, z1 - 0.3], [u + 0.2, y1 + 0.8, z1 + 0.05]).tone(2);
        }
        for &u in &ys {
            self.cube(post, [x1 - 0.2, u - 0.25, zp], [x1 + p + 0.03, u + 0.25, z1]);
            self.cube(post, [x1, u - 0.2, z1 - 0.3], [x1 + 0.8, u + 0.2, z1 + 0.05]).tone(2);
        }
        body
    }

    /// A curved roof of dark tile (or thatch) with its ridge pieces: the ridge cap, ridges down the
    /// hips following the curve, and upturned ends. Eaves `lo..hi`, from `z0`.
    #[allow(clippy::too_many_arguments)]
    pub fn curved_roof(&mut self, mat: Mat, (lo, hi): ((f32, f32), (f32, f32)), z0: f32, along_x: bool, rise: f32, t: f32, shape: RoofShape) -> &mut Scene {
        self.shaped_roof(mat, lo, hi, z0, along_x, rise, t, shape);
        let ridge = if mat == Thatch { Beam } else { mat };
        let (a0, a1, c0, c1) = if along_x { (lo.0, hi.0, lo.1, hi.1) } else { (lo.1, hi.1, lo.0, hi.0) };
        let half = (c1 - c0) / 2.0;
        let cm = (c0 + c1) / 2.0;
        let pt = |a: f32, c: f32, z: f32| -> V3 { if along_x { [a, c, z] } else { [c, a, z] } };
        let top = z0 + rise;
        let (r0, r1) = if shape.hip { (a0 + half, a1 - half) } else { (a0 + 0.1, a1 - 0.1) };
        if r1 > r0 + 0.1 {
            let axis = if along_x { 0 } else { 1 };
            self.cyl(ridge, axis, (cm, top + 0.05), 0.36, r0 - 0.15, r1 + 0.15).tone(0);
            // Upturned ridge ends.
            for (e, dir) in [(r0, -1.0), (r1, 1.0)] {
                self.rod(ridge, pt(e, cm, top + 0.1), pt(e + dir * 0.55, cm, top + 0.95), 0.24).tone(0);
            }
        } else {
            // A pyramid: a finial at the peak.
            let (pa, pc) = ((a0 + a1) / 2.0, cm);
            self.cyl(ridge, 2, if along_x { (pa, pc) } else { (pc, pa) }, 0.32, top - 0.3, top + 0.6).tone(0);
            self.ellipsoid(Gold, pt(pa, pc, top + 0.9), [0.32, 0.32, 0.4]).tone(1);
        }
        if shape.hip {
            // Ridges down the four hips, riding on the curved surface.
            let ends = [(r0.min((a0 + a1) / 2.0), -1.0), (r1.max((a0 + a1) / 2.0), 1.0)];
            for (e, da) in ends {
                for dc in [-1.0, 1.0] {
                    let pts: Vec<V3> = (0..=4)
                        .map(|k| {
                            let s = 1.0 - k as f32 / 4.0;
                            let inset = s * half;
                            let a = if da < 0.0 { a0 + inset } else { a1 - inset };
                            let c = cm + dc * (half - inset);
                            let a = if k == 0 { e } else { a };
                            let (h, _) = roof_height(a, c, (a0, a1, c0, c1), rise, shape);
                            pt(a, c, z0 + h + 0.12)
                        })
                        .collect();
                    for w in pts.windows(2) {
                        self.rod(ridge, w[0], w[1], 0.22).tone(0);
                    }
                }
            }
        }
        self
    }

    /// What a gable roof over the walls `lo..hi` becomes in the East Asian theme: thatch or sod
    /// gives a steep thatched hip roof, wooden shingles and narrow roofs a curved gable of dark
    /// tile with its ends filled (`gable`), anything else a curved hip roof of dark tile.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn asian_roof(&mut self, (x0, y0): (f32, f32), (x1, y1): (f32, f32), z0: f32, along_x: bool, oh: f32, mat: Mat, gable: Mat) -> &mut Scene {
        let narrow = (x1 - x0).min(y1 - y0) <= 3.5;
        let oh = oh + if narrow { 0.2 } else { 0.45 };
        let (lo, hi) = ((x0 - oh, y0 - oh), (x1 + oh, y1 + oh));
        let half = if along_x { hi.1 - lo.1 } else { hi.0 - lo.0 } / 2.0;
        match mat {
            Thatch | Leaves => {
                let sh = RoofShape { hip: true, curve: 0.12, curl: 0.0, solid: false };
                self.curved_roof(Thatch, (lo, hi), z0 - 0.4, along_x, half * 1.05, 1.0, sh)
            }
            _ if mat == Shingle || narrow => {
                let rise = half * 0.9;
                let sh = RoofShape { hip: false, curve: 0.45, curl: 0.45, solid: false };
                // The gable ends, under the roof: the same curve over the walls.
                let wall_half = if along_x { y1 - y0 } else { x1 - x0 } / 2.0;
                let fill = RoofShape { curl: 0.0, solid: true, ..sh };
                self.shaped_roof(gable, (x0, y0), (x1, y1), z0 - 0.3, along_x, rise * wall_half / half * 0.8, 0.2, fill);
                self.curved_roof(DarkTile, (lo, hi), z0 - 0.2, along_x, rise, 0.5, sh)
            }
            _ => {
                let sh = RoofShape { hip: true, curve: 0.5, curl: 0.9, solid: false };
                self.curved_roof(DarkTile, (lo, hi), z0 - 0.15, along_x, half * 0.92, 0.55, sh)
            }
        }
    }

    /// A curved pyramid roof over the square of half-size `r` round `c` (towers, pavilions).
    pub(crate) fn pavilion_roof(&mut self, c: (f32, f32), r: f32, z0: f32, mat: Mat) -> &mut Scene {
        let m = if mat == Thatch { Thatch } else { DarkTile };
        let sh = RoofShape { hip: true, curve: 0.5, curl: 0.8, solid: false };
        self.curved_roof(m, ((c.0 - r, c.1 - r), (c.0 + r, c.1 + r)), z0 - 0.1, true, r * 0.95, 0.5, sh)
    }

    /// A little tiled roof capping the wall ring `lo..hi` (`t` thick) at `z`.
    pub(crate) fn wall_coping(&mut self, (x0, y0): (f32, f32), (x1, y1): (f32, f32), z: f32, t: f32) -> &mut Scene {
        let sh = RoofShape { hip: false, curve: 0.3, curl: 0.15, solid: false };
        let e = 0.45;
        self.ring_walls(Plaster, (x0, y0), (x1, y1), z - 0.6, z, t).tone(2);
        for (lo, hi, along_x) in [
            ((x0 - 0.2, y0 - e), (x1 + 0.2, y0 + t + e), true),
            ((x0 - 0.2, y1 - t - e), (x1 + 0.2, y1 + e), true),
            ((x0 - e, y0 + t), (x0 + t + e, y1 - t), false),
            ((x1 - t - e, y0 + t), (x1 + e, y1 - t), false),
        ] {
            self.shaped_roof(DarkTile, lo, hi, z, along_x, 0.8, 0.35, sh);
            let (a0, a1) = if along_x { (lo.0, hi.0) } else { (lo.1, hi.1) };
            let cm = if along_x { (lo.1 + hi.1) / 2.0 } else { (lo.0 + hi.0) / 2.0 };
            self.cyl(DarkTile, if along_x { 0 } else { 1 }, (cm, z + 0.82), 0.2, a0, a1).tone(0);
        }
        self
    }

    /// A doorway of sliding lattice screens: paper over a lattice, board kick panels, a proud frame
    /// and head beam.
    pub(crate) fn asian_door(&mut self, side: Side, face: f32, at: i32, z0: i32, w: i32, h: i32) -> &mut Scene {
        let (a0, a1, zb, zt) = (at as f32, (at + w) as f32, z0 as f32, (z0 + h) as f32);
        let (lo, hi) = on_wall(side, face, 0.6, 0.3, (a0, a1), (zb, zt));
        self.carve(lo, hi);
        let zk = zb + 0.8;
        let (lo, hi) = on_wall(side, face, 1.0, -0.4, (a0, a1), (zk, zt));
        self.cube(Paper, lo, hi).tone(1);
        let (lo, hi) = on_wall(side, face, 1.0, -0.36, (a0, a1), (zb, zk));
        self.cube(Beam, lo, hi).tone(2);
        let mut u = a0 + 0.5;
        while u < a1 - 0.2 {
            let half = if (u - (a0 + a1) / 2.0).abs() < 0.01 { 0.12 } else { 0.06 };
            let (lo, hi) = on_wall(side, face, 0.6, -0.3, (u - half, u + half), (zk, zt));
            self.cube(Beam, lo, hi).tone(0);
            u += 0.5;
        }
        let mut z = zk;
        while z < zt - 0.2 {
            let (lo, hi) = on_wall(side, face, 0.6, -0.3, (a0, a1), (z - 0.06, z + 0.06));
            self.cube(Beam, lo, hi).tone(0);
            z += 0.6;
        }
        for (p, q) in [(a0 - 0.3, a0), (a1, a1 + 0.3)] {
            let (lo, hi) = on_wall(side, face, 0.3, 0.15, (p, q), (zb, zt));
            self.cube(Beam, lo, hi).tone(1);
        }
        let (lo, hi) = on_wall(side, face, 0.3, 0.2, (a0 - 0.5, a1 + 0.5), (zt, zt + 0.4));
        self.cube(Beam, lo, hi).tone(0)
    }

    /// A lattice window: a paper screen set back behind a square lattice in a proud frame.
    pub(crate) fn asian_window(&mut self, side: Side, face: f32, at: i32, z0: i32, w: i32, h: i32) -> &mut Scene {
        let (a0, a1, zb, zt) = (at as f32, (at + w) as f32, z0 as f32, (z0 + h) as f32);
        let (lo, hi) = on_wall(side, face, 0.35, 0.3, (a0, a1), (zb, zt));
        self.carve(lo, hi);
        let (lo, hi) = on_wall(side, face, 0.6, -0.28, (a0, a1), (zb, zt));
        self.cube(Paper, lo, hi).tone(2);
        for k in 1..(w * 2) {
            let u = a0 + k as f32 * 0.5;
            let (lo, hi) = on_wall(side, face, 0.4, -0.18, (u - 0.06, u + 0.06), (zb, zt));
            self.cube(Beam, lo, hi).tone(0);
        }
        for k in 1..(h * 2) {
            let z = zb + k as f32 * 0.5;
            let (lo, hi) = on_wall(side, face, 0.4, -0.18, (a0, a1), (z - 0.06, z + 0.06));
            self.cube(Beam, lo, hi).tone(0);
        }
        for (p, q, zp, zq) in [(a0 - 0.2, a0, zb - 0.2, zt + 0.2), (a1, a1 + 0.2, zb - 0.2, zt + 0.2), (a0, a1, zt, zt + 0.2), (a0, a1, zb - 0.2, zb)] {
            let (lo, hi) = on_wall(side, face, 0.3, 0.12, (p, q), (zp, zq));
            self.cube(Beam, lo, hi).tone(1);
        }
        self
    }

    /// A stone flue under a little tiled hood.
    pub(crate) fn asian_flue(&mut self, x: i32, y: i32, z0: i32, z1: i32) -> &mut Scene {
        let (x, y, z1) = (x as f32, y as f32, z1 as f32);
        self.cube(Stone, [x + 0.1, y + 0.1, z0 as f32], [x + 0.9, y + 0.9, z1 - 0.4]);
        for (cx, cy) in [(x + 0.15, y + 0.15), (x + 0.85, y + 0.85), (x + 0.15, y + 0.85), (x + 0.85, y + 0.15)] {
            self.cyl(Beam, 2, (cx, cy), 0.08, z1 - 0.5, z1 - 0.1).tone(0);
        }
        let sh = RoofShape { hip: true, curve: 0.3, curl: 0.25, solid: false };
        self.shaped_roof(DarkTile, (x - 0.4, y - 0.4), (x + 1.4, y + 1.4), z1 - 0.2, true, 0.8, 0.3, sh)
    }

    /// A tall narrow banner hanging from a crossbar at the top of its pole.
    pub(crate) fn asian_banner(&mut self, (x, y, z0): (i32, i32, i32), pole: i32, (cw, ch): (i32, i32)) -> &mut Scene {
        let (x, y, z0, top) = (x as f32 + 0.5, y as f32 + 0.5, z0 as f32, (z0 + pole) as f32);
        let wide = (cw as f32 * 0.55).max(1.0);
        self.cyl(Lacquer, 2, (x, y), 0.18, z0, top + 0.3).tone(1);
        self.rod(Lacquer, [x, y, top], [x + wide + 0.5, y, top], 0.1).tone(1);
        self.ellipsoid(Gold, [x, y, top + 0.45], [0.25, 0.25, 0.3]).tone(1);
        let low = top - ch as f32 - 2.2;
        self.cube(Banner, [x + 0.3, y - 0.08, low], [x + 0.3 + wide, y + 0.08, top - 0.05]).tone(1);
        self.cube(Gold, [x + 0.3, y - 0.1, top - 0.7], [x + 0.3 + wide, y + 0.1, top - 0.45]).tone(0);
        self.cube(Gold, [x + 0.3 + wide * 0.35, y - 0.1, low + 0.6], [x + 0.3 + wide * 0.65, y + 0.1, top - 1.2]).tone(0)
    }

    /// A raised platform of stone on `a..b`, `h` high, with steps up on the +x side round `at`.
    pub(crate) fn platform(&mut self, (x0, y0): (f32, f32), (x1, y1): (f32, f32), h: f32, at: f32) -> &mut Scene {
        self.cube(Stone, [x0, y0, 0.0], [x1, y1, h]);
        self.cube(Stone, [x0 - 0.15, y0 - 0.15, h - 0.3], [x1 + 0.15, y1 + 0.15, h]).tone(3);
        let steps = (h / 0.5).round() as i32;
        for k in 0..steps {
            let z = h - (k + 1) as f32 * 0.5;
            let out = 0.6 * (k + 1) as f32;
            self.cube(Stone, [x1, at - 1.5, 0.0], [x1 + out, at + 1.5, z + 0.5]).tone(2);
        }
        self
    }
}

// ------------------------------------------------------------------ landmarks

fn site(w: i32, d: i32, h: i32, margin: i32) -> Scene {
    Scene::new(w, d, h, margin).with_yard().themed(Theme::Asian)
}

/// The seat of the realm: a stone-walled court with tiled copings, watchtowers at the corners, a
/// gatehouse, and a two-tiered hall on a stone platform.
pub fn headquarters() -> Scene {
    let mut s = site(24, 24, 30, 3);
    s.cube(Yard, [2.0, 2.0, 0.0], [22.0, 22.0, 0.3]).tone(3);
    s.ring_walls(Stone, (2.0, 2.0), (22.0, 22.0), 0.0, 4.0, 1.4);
    s.ring_walls(Plaster, (2.0, 2.0), (22.0, 22.0), 4.0, 6.0, 1.2);
    s.wall_coping((2.0, 2.0), (22.0, 22.0), 6.0, 1.2);
    // The gatehouse over the front gate.
    s.cube(Stone, [19.6, 9.0, 0.0], [22.4, 15.0, 4.0]);
    s.asian_walls((20, 9), (22, 15), 4.0, 8.0, Plaster, Lacquer, false);
    s.cube(Dark, [22.0, 10.6, 0.0], [22.6, 13.4, 3.4]).tone(0);
    s.cube(Lacquer, [22.0, 10.3, 0.0], [22.7, 10.7, 3.8]).tone(1);
    s.cube(Lacquer, [22.0, 13.3, 0.0], [22.7, 13.7, 3.8]).tone(1);
    s.cube(Lacquer, [22.0, 10.3, 3.4], [22.7, 13.7, 3.9]).tone(0);
    s.window(Side::PosX, 21, 11, 5, 2, 2);
    s.asian_roof((20.0, 9.0), (22.0, 15.0), 8.0, false, 0.8, Tile, Plaster);
    // Watchtowers.
    for (cx, cy) in [(3.5, 3.5), (3.5, 20.5), (20.5, 3.5), (20.5, 20.5)] {
        s.cube(Stone, [cx - 2.4, cy - 2.4, 0.0], [cx + 2.4, cy + 2.4, 6.0]);
        let (a, b) = (((cx - 1.6) as i32, (cy - 1.6) as i32), ((cx + 1.6) as i32 + 1, (cy + 1.6) as i32 + 1));
        s.asian_walls(a, b, 6.0, 9.5, Plaster, Beam, false);
        s.window(Side::PosX, b.0 - 1, a.1 + 1, 7, 2, 2);
        s.window(Side::PosY, b.1 - 1, a.0 + 1, 7, 2, 2);
        s.pavilion_roof((cx + 0.5, cy + 0.5), 3.2, 9.5, Tile);
    }
    // The hall: a stone platform, a lacquered lower storey under a skirt roof, a smaller upper
    // storey under the main roof.
    s.platform((6.5, 6.5), (17.5, 17.5), 1.5, 12.0);
    s.asian_walls((7, 7), (17, 17), 1.5, 7.5, Plaster, Lacquer, false);
    s.door(Side::PosX, 16, 11, 2, 2, 4);
    for at in [8, 14] {
        s.window(Side::PosX, 16, at, 3, 2, 3);
    }
    for at in [8, 11, 14] {
        s.window(Side::PosY, 16, at, 3, 2, 3);
    }
    let skirt = RoofShape { hip: true, curve: 0.45, curl: 0.8, solid: false };
    s.curved_roof(DarkTile, ((5.0, 5.0), (19.0, 19.0)), 7.2, true, 4.0, 0.5, skirt);
    s.asian_walls((9, 9), (15, 15), 9.5, 14.0, Plaster, Lacquer, false);
    s.window(Side::PosX, 14, 11, 11, 2, 2);
    s.window(Side::PosY, 14, 11, 11, 2, 2);
    s.curved_roof(DarkTile, ((7.2, 7.2), (16.8, 16.8)), 13.8, true, 4.6, 0.55, skirt);
    s.banner((4, 13, 6), 9, (3, 3));
    s.path((25, 13), 4, true);
    s
}

/// A thick-walled store on a stone base under a heavy curved gable, a tiled hood over each door.
pub fn storehouse() -> Scene {
    let mut s = site(18, 18, 16, 2);
    let (a, b) = ((1, 3), (17, 11));
    s.rounded(Stone, [0.65, 2.65, 0.0], [17.35, 11.35, 1.0], 0.1);
    s.asian_walls(a, b, 1.0, 6.0, Plaster, Beam, true);
    s.asian_roof((1.0, 3.0), (17.0, 11.0), 6.0, true, 1.0, Shingle, Plaster);
    for at in [4, 11] {
        s.door(Side::PosY, 10, at, 1, 3, 4);
        let sh = RoofShape { hip: false, curve: 0.3, curl: 0.3, solid: false };
        let (x0, x1) = (at as f32 - 0.8, at as f32 + 3.8);
        s.shaped_roof(DarkTile, (x0, 10.6), (x1, 12.2), 5.4, false, 0.5, 0.3, sh);
        for x in [x0 + 0.3, x1 - 0.3] {
            s.rod(Beam, [x, 11.0, 5.5], [x, 12.0, 5.5], 0.1).tone(0);
        }
    }
    s.window(Side::PosX, 16, 6, 3, 2, 2);
    for (x, y) in [(1, 12), (2, 13), (1, 14)] {
        s.sack((x, y, 0));
    }
    s.crate_box((3, 13, 0), 1);
    for (x, y) in [(15, 12), (16, 13), (15, 14)] {
        s.barrel((x, y, 0));
    }
    s.sack((9, 12, 0));
    s.sack((9, 13, 0));
    s.path((6, 13), 3, false);
    s
}

/// A square timber tower mill on a stone base, a skirt roof half way up and a curved pyramid
/// roof on top; the sail hub where every theme has it.
pub fn mill() -> Scene {
    let mut s = site(18, 18, 24, 2);
    s.cube(Stone, [4.6, 4.6, 0.0], [13.4, 13.4, 2.0]);
    s.cube(Stone, [4.45, 4.45, 1.7], [13.55, 13.55, 2.0]).tone(3);
    s.asian_walls((5, 5), (13, 13), 2.0, 7.0, Plaster, Beam, false);
    let skirt = RoofShape { hip: true, curve: 0.4, curl: 0.6, solid: false };
    s.shaped_roof(DarkTile, (3.6, 3.6), (14.4, 14.4), 6.8, true, 2.6, 0.45, skirt);
    s.asian_walls((6, 6), (12, 12), 8.0, 14.0, Plank, Beam, false);
    s.pavilion_roof((9.0, 9.0), 4.4, 14.0, Tile);
    s.cyl(Beam, 1, (9.5, 14.5), 0.45, 11.0, 15.0).tone(0);
    s.door(Side::PosY, 12, 8, 2, 2, 4);
    s.window(Side::PosX, 12, 8, 3, 2, 2);
    s.window(Side::PosX, 11, 8, 10, 2, 2);
    for (x, y, z) in [(3, 13, 0), (4, 14, 0), (3, 15, 0), (3, 14, 1)] {
        s.sack((x, y, z));
    }
    s.path((10, 16), 2, false);
    s
}

/// The armory: a stone tower with a timber upper storey under a curved roof.
pub fn armory() -> Scene {
    let mut s = site(18, 18, 18, 2);
    s.cube(Stone, [3.0, 3.0, 0.0], [14.0, 14.0, 7.0]);
    s.cube(Stone, [2.85, 2.85, 6.7], [14.15, 14.15, 7.0]).tone(3);
    s.asian_walls((4, 4), (13, 13), 7.0, 11.0, Plaster, Lacquer, false);
    s.window(Side::PosX, 12, 6, 8, 2, 2);
    s.window(Side::PosX, 12, 9, 8, 2, 2);
    s.window(Side::PosY, 12, 7, 8, 2, 2);
    s.asian_roof((4.0, 4.0), (13.0, 13.0), 11.0, true, 1.0, Tile, Plaster);
    s.door(Side::PosY, 13, 5, 0, 3, 5);
    s.cyl(Gold, 0, (9.5, 4.0), 1.3, 13.95, 14.12).tone(0);
    s.cyl(Banner, 0, (9.5, 4.0), 1.0, 14.0, 14.17).tone(1);
    s.banner((1, 15, 0), 9, (2, 3));
    // A rack of spears and a suit of armour on its stand.
    s.cyl(Beam, 2, (16.5, 9.5), 0.2, 0.0, 2.2);
    s.rounded(Iron, [16.1, 9.05, 2.0], [16.9, 9.95, 4.4], 0.3).tone(2);
    s.rod(Lacquer, [16.5, 8.9, 4.1], [16.5, 10.1, 4.1], 0.25).tone(1);
    s.ellipsoid(Iron, [16.5, 9.5, 4.9], [0.42, 0.42, 0.45]).tone(3);
    s.rod(Beam, [16.5, 3.2, 1.6], [16.5, 6.8, 1.6], 0.12);
    for y in [3.5, 4.5, 5.5, 6.5] {
        s.rod(Bamboo, [16.5, y, 0.0], [16.5, y, 3.4], 0.08).tone(1);
        s.frustum(Iron, (16.5, y), 3.3, 4.1, 0.16, 0.0).tone(3);
    }
    s.path((7, 16), 3, false);
    s
}

// ------------------------------------------------------------------ trees

fn r(i: i32, seed: u32) -> f32 {
    (crate::hash(i, 0, 0, seed) % 1000) as f32 / 1000.0
}

/// A maple: a short trunk branching into a crown of layered, flattened pads; red in autumn colour
/// for seed 0, green with turning pads otherwise.
pub fn maple(seed: u32) -> Scene {
    let mut s = Scene::new(9, 9, 18, 0).themed(Theme::Asian);
    let trunk = 3.2 + (seed % 2) as f32 * 0.5;
    s.frustum(Bark, (4.5, 4.5), 0.0, trunk + 1.5, 0.6, 0.35);
    for k in 0..4 {
        let a = (k as f32 / 4.0 + r(k, seed) * 0.2) * std::f32::consts::TAU;
        s.rod(Bark, [4.5, 4.5, trunk - 0.3], [4.5 + a.cos() * 2.6, 4.5 + a.sin() * 2.6, trunk + 2.6 + r(5 + k, seed)], 0.2);
    }
    let main = if seed.is_multiple_of(3) { Maple } else { Leaves };
    let pads: [(f32, f32, f32, f32); 7] = [(0.0, 0.0, 3.2, 3.4), (1.6, -1.0, 2.2, 2.4), (-1.4, 1.5, 2.0, 2.2), (-1.5, -1.6, 2.5, 2.0), (1.2, 1.8, 2.8, 1.9), (0.2, 0.0, 5.0, 2.4), (0.6, -0.4, 6.4, 1.5)];
    for (k, &(dx, dy, dz, rad)) in pads.iter().enumerate() {
        let mat = if seed % 3 == 2 && k % 3 == 1 { Maple } else { main };
        let rad: f32 = rad + (r(20 + k as i32, seed) - 0.5) * 0.4;
        let (x, y) = ((4.5 + dx).clamp(rad, 9.0 - rad), (4.5 + dy).clamp(rad, 9.0 - rad));
        s.ellipsoid(mat, [x, y, trunk + dz], [rad, rad, rad * 0.5]);
    }
    s
}

/// A windswept pine: a leaning trunk with level branches, each ending in a flat pad of needles.
pub fn cloud_pine(seed: u32) -> Scene {
    let mut s = Scene::new(9, 9, 22, 0).themed(Theme::Asian);
    let lean = if seed.is_multiple_of(2) { 1.0 } else { -1.0 };
    let trunk: Vec<V3> = vec![[4.5, 4.5, 0.0], [4.5 + lean * 0.9, 4.3, 3.0], [4.5 - lean * 0.1, 4.7, 6.5], [4.5 + lean * 0.4, 4.4, 9.5], [4.5, 4.5, 12.0]];
    for (k, w) in trunk.windows(2).enumerate() {
        s.rod(Bark, w[0], w[1], 0.62 - k as f32 * 0.1);
    }
    // Level branches ending in broad, flat pads of needles, the top one widest.
    let pads: [(f32, f32, f32, f32); 5] = [(3.8, -2.3, 1.0, 2.4), (6.0, 2.0, -1.2, 2.6), (8.4, -1.5, -1.5, 2.4), (10.2, 1.4, 1.4, 2.3), (12.6, 0.0, 0.0, 3.0)];
    for (k, &(z, dx, dy, rad)) in pads.iter().enumerate() {
        let base = trunk[((z / 3.0) as usize).min(4)];
        let (x, y) = ((4.5 + dx * lean).clamp(rad, 9.0 - rad), (4.5 + dy).clamp(rad, 9.0 - rad));
        if k < 4 {
            s.rod(Bark, [base[0], base[1], z - 0.8], [x, y, z - 0.3], 0.22);
        }
        s.ellipsoid(Pine, [x, y, z], [rad, rad * 0.92, 0.95]);
        s.ellipsoid(Pine, [x - 0.2, y + 0.2, z + 0.65], [rad * 0.72, rad * 0.68, 0.7]);
        let a = crate::hash(k as i32, 3, 0, seed) as f32 / u32::MAX as f32 * std::f32::consts::TAU;
        s.ellipsoid(Pine, [(x + a.cos() * rad * 0.6).clamp(1.2, 7.8), (y + a.sin() * rad * 0.6).clamp(1.2, 7.8), z + 0.2], [1.2, 1.2, 0.75]);
    }
    s
}
