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
    Tree {
        age: u32,
    },
    Rock {
        amount: u8,
    },
    /// A grain field, ripe at `GRAIN_RIPE`.
    Field {
        age: u32,
    },
    Flag(u32),
    Building(u32),
}

/// Ticks until a sapling can be cut.
pub const TREE_MATURE: u32 = 1600;
/// Ticks until a sown field can be harvested.
pub const GRAIN_RIPE: u32 = 1000;

/// What can be taken out of a node: fish in water, ore and granite in mountains.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Deposit {
    None,
    Fish,
    Coal,
    Iron,
    Gold,
    Granite,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Resource {
    pub kind: Deposit,
    pub amount: u8,
}

impl Resource {
    pub const NONE: Resource = Resource {
        kind: Deposit::None,
        amount: 0,
    };
}

// Direction indices.
pub const E: usize = 0;
pub const SE: usize = 1;
pub const SW: usize = 2;
pub const W: usize = 3;
pub const NW: usize = 4;
pub const NE: usize = 5;

/// The map's object grid. Young plants are normally sparse. Remember their indices
/// between ticks, and track a derived layout revision for tree/field/rock occupancy
/// changes, invalidating on *any* external write including direct tile edits.
/// Both indices are derived, never serialized or included in the world checksum.
pub struct MapObjects {
    cells: Vec<Object>,
    growing: Option<Vec<usize>>,
    layout_revision: u64,
}

fn next_layout_revision() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[inline]
fn is_growing(object: Object) -> bool {
    match object {
        Object::Tree { age } => age < TREE_MATURE,
        Object::Field { age } => age < GRAIN_RIPE,
        _ => false,
    }
}

#[inline]
fn layout_extent(object: Object) -> Option<u16> {
    match object {
        Object::Tree { .. } => Some(256),
        Object::Field { .. } => Some(257),
        Object::Rock { amount } => Some(u16::from(amount)),
        _ => None,
    }
}

impl Clone for MapObjects {
    fn clone(&self) -> Self {
        Self {
            cells: self.cells.clone(),
            growing: self.growing.clone(),
            layout_revision: next_layout_revision(),
        }
    }
}

impl From<Vec<Object>> for MapObjects {
    fn from(cells: Vec<Object>) -> Self {
        Self {
            cells,
            growing: None,
            layout_revision: next_layout_revision(),
        }
    }
}

impl std::ops::Deref for MapObjects {
    type Target = Vec<Object>;

    fn deref(&self) -> &Self::Target {
        &self.cells
    }
}

impl std::ops::DerefMut for MapObjects {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.growing = None;
        self.layout_revision = next_layout_revision();
        &mut self.cells
    }
}

impl<'a> IntoIterator for &'a MapObjects {
    type Item = &'a Object;
    type IntoIter = std::slice::Iter<'a, Object>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a> IntoIterator for &'a mut MapObjects {
    type Item = &'a mut Object;
    type IntoIter = std::slice::IterMut<'a, Object>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl MapObjects {
    /// Write one cell while keeping the derived growing-plant index and layout revision up to date.
    pub fn set(&mut self, index: usize, object: Object) {
        let old = self.cells[index];
        if old == object {
            return;
        }
        self.cells[index] = object;
        if layout_extent(old) != layout_extent(object) {
            self.layout_revision = next_layout_revision();
        }
        if let Some(active) = &mut self.growing {
            let was = is_growing(old);
            let now = is_growing(object);
            if !was && now {
                active.push(index);
            } else if was
                && !now
                && let Some(pos) = active.iter().position(|&i| i == index)
            {
                active.swap_remove(pos);
            }
        }
    }

    /// Derived revision incremented when tree/field/rock occupancy or rock amount changes
    /// (unchanged by growth age ticks). Never serialized or included in the world checksum.
    pub fn layout_revision(&self) -> u64 {
        self.layout_revision
    }

    pub(crate) fn grow(&mut self) {
        // Advance exactly one tick, returning whether another tick is needed.
        fn advance(object: &mut Object) -> bool {
            let (age, limit) = match object {
                Object::Tree { age } => (age, TREE_MATURE),
                Object::Field { age } => (age, GRAIN_RIPE),
                _ => return false,
            };
            if *age < limit {
                *age += 1;
            }
            *age < limit
        }

        if let Some(active) = &mut self.growing {
            active.retain(|&i| advance(&mut self.cells[i]));
        } else {
            self.growing = Some(
                self.cells
                    .iter_mut()
                    .enumerate()
                    .filter_map(|(i, object)| advance(object).then_some(i))
                    .collect(),
            );
        }
    }
}

#[derive(Clone)]
pub struct Map {
    pub w: u32,
    pub h: u32,
    pub height: Vec<i32>,
    pub terrain: Vec<Terrain>,
    pub object: MapObjects,
    /// Road id occupying the node (interior road nodes only; flags are not marked).
    pub road: Vec<Option<u32>>,
    pub resource: Vec<Resource>,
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
        let (elev, forest) = landscape_noise(&mut rng, w, h);
        let ore_a = noise_field(&mut rng, w, h, &[(5, 1.0), (2, 0.3)]);
        let ore_b = noise_field(&mut rng, w, h, &[(4, 1.0), (2, 0.3)]);
        let n = (w * h) as usize;
        let mut map = Map {
            w,
            h,
            height: vec![0; n],
            terrain: vec![Terrain::Grass; n],
            object: vec![Object::None; n].into(),
            road: vec![None; n],
            resource: vec![Resource::NONE; n],
        };
        let center = map.node(w / 2, h / 2);
        // Every start gets a mountain with all four deposits and a fishing lake within reach.
        let ring = |map: &Map, r: u32| {
            (0..n as NodeId)
                .filter(|&i| map.dist(i, center) == r)
                .collect::<Vec<_>>()
        };
        let hills = ring(&map, 12);
        let hill = hills[rng.range(hills.len() as u32) as usize];
        let shores: Vec<NodeId> = ring(&map, 10)
            .into_iter()
            .filter(|&i| map.dist(i, hill) >= 16)
            .collect();
        let lake = shores[rng.range(shores.len() as u32) as usize];

        for i in 0..n {
            let d = map.dist(i as NodeId, center) as f32;
            let mut e = elev[i];
            // Blend the start area into pleasant, flat grassland.
            // Flat out to distance 5, fading into the natural terrain by distance 11.
            let t = ((11.0 - d) / 6.0).clamp(0.0, 1.0);
            e = e * (1.0 - t) + 0.5 * t;
            let dh = map.dist(i as NodeId, hill) as f32;
            if dh <= 5.0 {
                e = e.max(0.77 - 0.009 * dh); // stays below the snow line (height 17)
            }
            let dl = map.dist(i as NodeId, lake) as f32;
            if dl <= 3.0 {
                e = e.min(0.16 + 0.06 * dl);
            }
            let (terrain, height) = if e < 0.30 {
                (Terrain::Water, 2)
            } else if e > 0.72 {
                (
                    Terrain::Mountain,
                    ((e - 0.30) * 30.0 + (e - 0.72) * 30.0) as i32 + 2,
                )
            } else {
                (Terrain::Grass, ((e - 0.30) * 30.0) as i32 + 2)
            };
            map.terrain[i] = terrain;
            map.height[i] = height;
            map.resource[i] = match terrain {
                Terrain::Water => Resource {
                    kind: Deposit::Fish,
                    amount: 4 + rng.range(5) as u8,
                },
                Terrain::Mountain => {
                    let (a, b) = (ore_a[i], ore_b[i]);
                    let kind = if dh <= 3.0 {
                        // The start mountain: one quarter per deposit.
                        let ((x, y), (hx, hy)) = (map.xy(i as NodeId), map.xy(hill));
                        match (y <= hy, x < hx) {
                            (true, true) => Deposit::Coal,
                            (true, false) => Deposit::Iron,
                            (false, true) => Deposit::Granite,
                            (false, false) => Deposit::Gold,
                        }
                    } else if a > 0.55 {
                        if b > 0.5 {
                            Deposit::Coal
                        } else {
                            Deposit::Iron
                        }
                    } else if b > 0.7 {
                        Deposit::Gold
                    } else {
                        Deposit::Granite
                    };
                    Resource {
                        kind,
                        amount: 6 + rng.range(6) as u8,
                    }
                }
                Terrain::Grass => Resource::NONE,
            };

            if d < 4.0 {
                continue;
            }
            map.object[i] = match terrain {
                Terrain::Grass => {
                    let f = forest[i];
                    let p = if f > 0.6 {
                        55
                    } else if f > 0.5 {
                        14
                    } else {
                        2
                    };
                    // Keep the land around the headquarters open enough to build on.
                    let p = if d < 7.0 { p.min(14) } else { p };
                    if rng.chance(p) {
                        let age = if rng.chance(85) {
                            TREE_MATURE
                        } else {
                            rng.range(TREE_MATURE)
                        };
                        Object::Tree { age }
                    } else if e > 0.64 && rng.chance(8) {
                        Object::Rock {
                            amount: 3 + rng.range(3) as u8,
                        }
                    } else {
                        Object::None
                    }
                }
                Terrain::Mountain if dh > 3.0 && rng.chance(25) => Object::Rock {
                    amount: 4 + rng.range(4) as u8,
                },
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
                    map.object[i] = Object::Rock {
                        amount: 4 + rng.range(3) as u8,
                    };
                }
            } else if rng.chance(65) {
                map.object[i] = Object::Tree { age: TREE_MATURE };
            }
        }
        return;
    }
}

/// The first two draws of map generation, shared with the derived geography so a
/// cleared or replanted forest doesn't rename the land. Keep their order for old seeds.
pub(crate) fn landscape_noise(rng: &mut Rng, w: u32, h: u32) -> (Vec<f32>, Vec<f32>) {
    let elev = noise_field(rng, w, h, &[(14, 1.0), (6, 0.45), (3, 0.15)]);
    let forest = noise_field(rng, w, h, &[(9, 1.0), (4, 0.35)]);
    (elev, forest)
}

/// Multi-octave value noise, normalised to 0..1.
fn noise_field(rng: &mut Rng, w: u32, h: u32, octaves: &[(u32, f32)]) -> Vec<f32> {
    let mut out = vec![0f32; (w * h) as usize];
    for &(scale, amp) in octaves {
        let gw = w / scale + 3;
        let gh = h / scale + 3;
        let grid: Vec<f32> = (0..gw * gh)
            .map(|_| rng.range(10_000) as f32 / 10_000.0)
            .collect();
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
    let (lo, hi) = out
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_objects_set_tracks_growing_and_layout_revision() {
        let mut objects = MapObjects::from(vec![
            Object::None,
            Object::Tree {
                age: TREE_MATURE - 2,
            },
            Object::Rock { amount: 2 },
        ]);
        let rev0 = objects.layout_revision();

        // First grow populates the growing index without bumping layout_revision.
        objects.grow();
        assert_eq!(objects.layout_revision(), rev0);
        assert_eq!(
            objects[1],
            Object::Tree {
                age: TREE_MATURE - 1
            }
        );
        assert!(objects.growing.is_some());

        // Planting a young field updates both the growing index and layout_revision incrementally.
        objects.set(
            0,
            Object::Field {
                age: GRAIN_RIPE - 1,
            },
        );
        let rev1 = objects.layout_revision();
        assert_ne!(rev1, rev0);
        assert!(objects.growing.is_some());

        // Maturing both cells drains the growing list without touching layout_revision.
        objects.grow();
        assert_eq!(objects.layout_revision(), rev1);
        assert_eq!(objects[0], Object::Field { age: GRAIN_RIPE });
        assert_eq!(objects[1], Object::Tree { age: TREE_MATURE });
        assert_eq!(objects.growing.as_deref(), Some(&[][..]));

        // Quarrying rock changes rock amount and bumps layout_revision; no-op set does not.
        objects.set(2, Object::Rock { amount: 1 });
        let rev2 = objects.layout_revision();
        assert_ne!(rev2, rev1);
        objects.set(2, Object::Rock { amount: 1 });
        assert_eq!(objects.layout_revision(), rev2);

        // Replacing a mature tree with a young tree keeps the same layout extent (Tree) while
        // re-registering it in the growing index, and cutting removes it cleanly.
        objects.set(1, Object::Tree { age: 0 });
        assert_eq!(objects.layout_revision(), rev2);
        assert_eq!(objects.growing.as_deref(), Some(&[1][..]));
        objects.set(1, Object::None);
        let rev3 = objects.layout_revision();
        assert_ne!(rev3, rev2);
        assert_eq!(objects.growing.as_deref(), Some(&[][..]));

        // Clones get distinct revisions so caches cannot collide across world instances.
        let cloned = objects.clone();
        assert_ne!(cloned.layout_revision(), rev3);

        // DerefMut falls back to invalidating the growing index and bumping layout_revision.
        objects[0] = Object::None;
        assert!(objects.growing.is_none());
        assert_ne!(objects.layout_revision(), rev3);
    }
}
