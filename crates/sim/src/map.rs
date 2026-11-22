//! Terrain on a 6-neighbour node lattice ("odd-r" layout: odd rows are shifted half a node right).
//! Every node is a possible spot for a flag, a tree, a building or a road segment.

use crate::rng::Rng;

pub type NodeId = u32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Terrain {
    Water,
    Grass,
    Mountain,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Object {
    None,
    Tree { age: u32 },
    Rock { amount: u8 },
    Flag(u32),
    Building(u32),
}

/// Ticks until a sapling can be cut.
pub const TREE_MATURE: u32 = 1600;

// Direction indices.
pub const E: usize = 0;
pub const SE: usize = 1;
pub const SW: usize = 2;
pub const W: usize = 3;
pub const NW: usize = 4;
pub const NE: usize = 5;

pub struct Map {
    pub w: u32,
    pub h: u32,
    pub height: Vec<i32>,
    pub terrain: Vec<Terrain>,
    pub object: Vec<Object>,
    /// Road id occupying the node (interior road nodes only; flags are not marked).
    pub road: Vec<Option<u32>>,
}

impl Map {
    pub fn len(&self) -> usize {
        (self.w * self.h) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn node(&self, x: u32, y: u32) -> NodeId {
        y * self.w + x
    }

    pub fn xy(&self, n: NodeId) -> (u32, u32) {
        (n % self.w, n / self.w)
    }

    pub fn neighbor(&self, n: NodeId, dir: usize) -> Option<NodeId> {
        let (x, y) = self.xy(n);
        let (x, y) = (x as i32, y as i32);
        let odd = y & 1;
        let (dx, dy) = match dir {
            E => (1, 0),
            W => (-1, 0),
            SE => (odd, 1),
            SW => (odd - 1, 1),
            NE => (odd, -1),
            NW => (odd - 1, -1),
            _ => unreachable!(),
        };
        let (nx, ny) = (x + dx, y + dy);
        if nx < 0 || ny < 0 || nx >= self.w as i32 || ny >= self.h as i32 {
            None
        } else {
            Some(self.node(nx as u32, ny as u32))
        }
    }

    pub fn neighbors(&self, n: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        (0..6).filter_map(move |d| self.neighbor(n, d))
    }

    /// Not on the map border (all six neighbours exist).
    pub fn is_interior(&self, n: NodeId) -> bool {
        let (x, y) = self.xy(n);
        x > 0 && y > 0 && x + 1 < self.w && y + 1 < self.h
    }

    /// Exact step distance on the lattice (integer, so it is safe to use in the simulation).
    pub fn dist(&self, a: NodeId, b: NodeId) -> u32 {
        let axial = |n: NodeId| {
            let (x, y) = self.xy(n);
            let (x, y) = (x as i32, y as i32);
            (x - (y - (y & 1)) / 2, y)
        };
        let (aq, ar) = axial(a);
        let (bq, br) = axial(b);
        let (dq, dr) = (aq - bq, ar - br);
        ((dq.abs() + dr.abs() + (dq + dr).abs()) / 2) as u32
    }

    pub fn generate(w: u32, h: u32, seed: u64) -> Map {
        let mut rng = Rng::new(seed);
        let elev = noise_field(&mut rng, w, h, &[(14, 1.0), (6, 0.45), (3, 0.15)]);
        let forest = noise_field(&mut rng, w, h, &[(9, 1.0), (4, 0.35)]);
        let n = (w * h) as usize;
        let mut map = Map {
            w,
            h,
            height: vec![0; n],
            terrain: vec![Terrain::Grass; n],
            object: vec![Object::None; n],
            road: vec![None; n],
        };
        let center = map.node(w / 2, h / 2);

        for i in 0..n {
            let d = map.dist(i as NodeId, center) as f32;
            let mut e = elev[i];
            // Blend the start area into pleasant, flat grassland.
            if d < 9.0 {
                let t = 1.0 - d / 9.0;
                e = e * (1.0 - t) + 0.5 * t;
            }
            let (terrain, height) = if e < 0.30 {
                (Terrain::Water, 2)
            } else if e > 0.72 {
                (Terrain::Mountain, ((e - 0.30) * 30.0 + (e - 0.72) * 30.0) as i32 + 2)
            } else {
                (Terrain::Grass, ((e - 0.30) * 30.0) as i32 + 2)
            };
            map.terrain[i] = terrain;
            map.height[i] = height;

            if d < 4.0 {
                continue;
            }
            map.object[i] = match terrain {
                Terrain::Grass => {
                    let f = forest[i];
                    let p = if f > 0.6 { 55 } else if f > 0.5 { 14 } else { 2 };
                    if rng.chance(p) {
                        let age = if rng.chance(85) { TREE_MATURE } else { rng.range(TREE_MATURE) };
                        Object::Tree { age }
                    } else if e > 0.64 && rng.chance(8) {
                        Object::Rock { amount: 3 + rng.range(3) as u8 }
                    } else {
                        Object::None
                    }
                }
                Terrain::Mountain if rng.chance(30) => Object::Rock { amount: 4 + rng.range(4) as u8 },
                _ => Object::None,
            };
        }

        // Guarantee at least one forest and one rock field within reach of the start.
        clump(&mut map, &mut rng, center, false);
        clump(&mut map, &mut rng, center, true);
        map
    }
}

fn clump(map: &mut Map, rng: &mut Rng, center: NodeId, rock: bool) {
    let (cx, cy) = map.xy(center);
    for _ in 0..500 {
        let x = (cx as i32 + rng.range(19) as i32 - 9) as u32;
        let y = (cy as i32 + rng.range(19) as i32 - 9) as u32;
        let c = map.node(x, y);
        if !(7..=8).contains(&map.dist(c, center)) {
            continue;
        }
        for n in 0..map.len() as NodeId {
            let i = n as usize;
            if map.dist(n, c) > 3 || map.dist(n, center) < 4 {
                continue;
            }
            if map.terrain[i] == Terrain::Water || map.object[i] != Object::None {
                continue;
            }
            if rock {
                if rng.chance(45) {
                    map.object[i] = Object::Rock { amount: 4 + rng.range(3) as u8 };
                }
            } else if rng.chance(65) {
                map.object[i] = Object::Tree { age: TREE_MATURE };
            }
        }
        return;
    }
}

/// Multi-octave value noise, normalised to 0..1. Only used at map generation time.
fn noise_field(rng: &mut Rng, w: u32, h: u32, octaves: &[(u32, f32)]) -> Vec<f32> {
    let mut out = vec![0f32; (w * h) as usize];
    for &(scale, amp) in octaves {
        let gw = w / scale + 3;
        let gh = h / scale + 3;
        let grid: Vec<f32> = (0..gw * gh).map(|_| rng.range(10_000) as f32 / 10_000.0).collect();
        let g = |gx: u32, gy: u32| grid[(gy.min(gh - 1) * gw + gx.min(gw - 1)) as usize];
        for y in 0..h {
            for x in 0..w {
                let fx = (x as f32 + if y & 1 == 1 { 0.5 } else { 0.0 }) / scale as f32;
                let fy = y as f32 * 0.866 / scale as f32;
                let (x0, y0) = (fx.floor() as u32, fy.floor() as u32);
                let (tx, ty) = (smooth(fx - x0 as f32), smooth(fy - y0 as f32));
                let top = lerp(g(x0, y0), g(x0 + 1, y0), tx);
                let bot = lerp(g(x0, y0 + 1), g(x0 + 1, y0 + 1), tx);
                out[(y * w + x) as usize] += lerp(top, bot, ty) * amp;
            }
        }
    }
    let (lo, hi) = out.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    for v in &mut out {
        *v = (*v - lo) / (hi - lo).max(1e-6);
    }
    out
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
