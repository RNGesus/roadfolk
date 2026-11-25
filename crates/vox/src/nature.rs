//! What lives and lies about the land, as shape scenes: loose stones a quarry works away, roe deer
//! and pack donkeys. The animals face +x on a square footprint so [`Scene::turned`] gives the other
//! facings, and walk in four frames like [`crate::models::person`]. Their legs stand on cell
//! centres (x.5, y.5). The voxel style draws the animals from hand-placed voxels instead
//! ([`crate::catalog::deer`], [`crate::catalog::pack_donkey`]): one cell per unit is too coarse for
//! legs and heads.

use crate::hash;
use crate::shape::Scene;
use crate::Mat::*;
use crate::Theme;

/// Sizes of a stone pile, from a few stones left to a full heap.
pub const STONE_SIZES: usize = 4;
/// Different pieces of [`rubble`].
pub const RUBBLE_SEEDS: u32 = 4;
/// Walk frames of an animal; deer have one more, grazing.
pub const WALK_FRAMES: usize = 4;
/// The deer frame with its head down in the grass.
pub const GRAZE: usize = 4;
/// Footprint of the animals (square, so they turn in place).
const PEN: i32 = 8;

fn r(i: i32, seed: u32) -> f32 {
    (hash(i, 7, 0, seed) % 1000) as f32 / 1000.0
}

/// How far a leg reaches forward in walk frame `frame` (0..4): out, under, back, under.
fn stride(frame: usize) -> f32 {
    match frame % 4 {
        0 => 1.0,
        2 => -1.0,
        _ => 0.0,
    }
}

/// A pile of stones of `size` (0 = a few stones left, up to [`STONE_SIZES`] - 1 = a full heap):
/// rounded blocks leaning on a big one at the back, a few pebbles at the foot, moss on top.
pub fn stones(t: Theme, size: usize, seed: u32) -> Scene {
    let k = size.min(STONE_SIZES - 1) as f32;
    let n = 4 + size.min(STONE_SIZES - 1) as i32;
    let mut s = Scene::new(n, n, 4 + size as i32 * 2, 0).themed(t);
    let c = n as f32 / 2.0;
    let fit = |v: f32, half: f32| v.clamp(half, n as f32 - half);
    // The big stone, toward the back, tallest.
    let big = 1.1 + 0.3 * k;
    let (bx, by) = (fit(c - 0.3 * k, big), fit(c - 0.25 * k, big * 0.9));
    // At least two units high, so even the smallest pile is more than a slab as voxels.
    let top = 2.1 + 0.7 * k;
    s.rounded(Rock, [bx - big, by - big * 0.9, 0.0], [bx + big, by + big * 0.9, top], 0.55 + 0.1 * k);
    s.rounded(Rock, [bx - big * 0.6, by - big * 0.5, top - 0.4], [bx + big * 0.5, by + big * 0.6, top + 0.5], 0.4);
    // Smaller blocks around it, lower toward the front.
    let blocks = 2 + size * 2;
    for i in 0..blocks as i32 {
        let a = (i as f32 / blocks as f32 + r(i, seed) * 0.3) * std::f32::consts::TAU;
        let half = 0.55 + 0.3 * r(i + 20, seed) + 0.1 * k;
        let dist = big * 0.8 + 0.4 * r(i + 40, seed);
        let (x, y) = (fit(bx + a.cos() * dist + 0.3 * k, half), fit(by + a.sin() * dist + 0.3 * k, half * 0.85));
        let h = (0.9 + 0.7 * r(i + 60, seed)) * (0.7 + 0.18 * k);
        s.rounded(Rock, [x - half, y - half * 0.85, 0.0], [x + half, y + half * 0.85, h], 0.3);
    }
    // Pebbles at the foot.
    for i in 0..(2 + size) as i32 {
        let (x, y) = (fit(0.6 + (n as f32 - 1.2) * r(i + 80, seed), 0.35), fit(n as f32 - 0.5 - 0.6 * r(i + 90, seed), 0.35));
        s.ellipsoid(Rock, [x, y, 0.3], [0.42, 0.36, 0.34]);
    }
    if size > 0 {
        s.ellipsoid(Leaves, [bx - big * 0.3, by - big * 0.1, top + 0.45], [big * 0.45, big * 0.4, 0.3]);
    }
    s
}

/// Rubble that joins neighbouring stone piles into one outcrop: a low bed of rock with a few
/// blocks lying on and around it. The game lays a couple along the edge between two piles.
pub fn rubble(t: Theme, seed: u32) -> Scene {
    const N: f32 = 6.0;
    let mut s = Scene::new(N as i32, N as i32, 4, 0).themed(t);
    let fit = |v: f32, half: f32| v.clamp(half, N - half);
    // The bed: one wide, low slab, so pieces overlap into a continuous ridge.
    s.rounded(Rock, [0.6, 0.9, 0.0], [N - 0.6, N - 0.9, 1.1 + 0.3 * r(99, seed)], 0.5);
    for i in 0..3 {
        let half = 0.8 + 0.4 * r(i + 100, seed);
        let a = (i as f32 / 3.0 + 0.2 * r(i + 105, seed)) * std::f32::consts::TAU;
        let (x, y) = (fit(N / 2.0 + a.cos() * 1.4, half), fit(N / 2.0 + a.sin() * 1.4, half * 0.8));
        let h = 1.6 + 1.0 * r(i + 130, seed);
        s.rounded(Rock, [x - half, y - half * 0.8, 0.0], [x + half, y + half * 0.8, h], 0.35);
    }
    for i in 0..2 {
        let (x, y) = (fit(N * r(i + 140, seed), 0.45), fit(N - 0.6 * r(i + 150, seed), 0.45));
        s.ellipsoid(Rock, [x, y, 0.3], [0.45, 0.38, 0.36]);
    }
    s
}

/// A roe deer facing +x in walk frame `frame` (0..4), or grazing ([`GRAZE`]); a `stag` has antlers.
pub fn deer(frame: usize, stag: bool) -> Scene {
    let mut s = Scene::new(PEN, PEN, 10, 0);
    let graze = frame == GRAZE;
    let st = if graze { 0.0 } else { stride(frame) * 0.8 };
    let y = 4.0;
    // Legs in diagonal pairs (near hind with far fore), slim with dark hooves.
    for (hx, ly, swing) in [(2.5, 3.5, st), (2.5, 4.5, -st), (5.5, 3.5, -st), (5.5, 4.5, st)] {
        let foot = [hx + swing, ly, 0.35];
        s.rod(Coat, [hx, ly, 3.6], foot, 0.32);
        s.ellipsoid(Dark, [foot[0] + 0.1, ly, 0.3], [0.38, 0.32, 0.32]).tone(0);
    }
    // Body and the pale rump patch with its stub of a tail.
    s.ellipsoid(Coat, [4.0, y, 4.1], [2.45, 1.0, 1.05]);
    s.ellipsoid(Coat, [3.9, y, 3.6], [2.0, 0.85, 0.6]).tone(3);
    s.ellipsoid(Plaster, [1.75, y, 4.35], [0.45, 0.7, 0.75]).tone(2);
    // Neck and head: up and alert, or down in the grass.
    let head = if graze { [7.0, y, 1.3] } else { [6.6, y, 6.9] };
    s.rod(Coat, [5.6, y, 4.6], [head[0] - 0.3, y, head[2] - 0.1], 0.5);
    s.ellipsoid(Coat, head, [0.85, 0.5, 0.55]);
    s.ellipsoid(Dark, [head[0] + 0.75, y, head[2] - 0.15], [0.22, 0.25, 0.22]).tone(0);
    for side in [-1.0, 1.0] {
        let ear = [head[0] - 0.45, y + side * 0.5, head[2] + 0.55];
        s.ellipsoid(Coat, ear, [0.2, 0.18, 0.4]).tone(1);
        if stag {
            // Short antlers, up and back, each with a tine forward.
            let base = [head[0] - 0.1, y + side * 0.25, head[2] + 0.45];
            let tip = [base[0] - 0.45, base[1] + side * 0.35, base[2] + 1.6];
            s.rod(Bark, base, tip, 0.13).tone(1);
            s.rod(Bark, [base[0] - 0.15, base[1] + side * 0.12, base[2] + 0.75], [base[0] + 0.35, base[1] + side * 0.2, base[2] + 1.3], 0.11).tone(1);
        }
    }
    s
}

/// The height (model units) of the top of a pack donkey's pack frame, where the game sets the ware
/// it carries: between the voxel donkey's (6) and the shape donkey's (4.8).
pub const DONKEY_LOAD_Z: f32 = 5.4;

/// A pack donkey facing +x in walk frame `frame` (0..4): grey with a pale muzzle, dark mane and
/// long ears, a red blanket and a pack frame on its back for the load.
pub fn pack_donkey(frame: usize) -> Scene {
    let mut s = donkey(frame, false);
    let y = 4.0;
    // Blanket and pack frame.
    s.rounded(Banner, [2.6, y - 1.2, 3.6], [4.6, y + 1.2, 4.45], 0.3);
    s.rounded(Beam, [2.9, y - 0.75, 4.3], [4.3, y + 0.75, 4.8], 0.15);
    s
}

/// How much smaller than grown a `young` animal is.
const YOUNG: f32 = 0.6;

/// Points and sizes of an animal scaled by `k` toward the middle of its footprint, on the ground.
struct Scaled(f32);

impl Scaled {
    fn p(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let c = PEN as f32 / 2.0;
        [c + (x - c) * self.0, c + (y - c) * self.0, z * self.0]
    }

    fn r(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        [x * self.0, y * self.0, z * self.0]
    }
}

/// A grey donkey facing +x in walk frame `frame` (0..4), a pale muzzle, dark mane and long ears;
/// a `young` one (a foal) smaller. Kept in the breeder's paddock.
pub fn donkey(frame: usize, young: bool) -> Scene {
    let mut s = Scene::new(PEN, PEN, 9, 0);
    let k = Scaled(if young { YOUNG } else { 1.0 });
    let st = stride(frame) * 0.8;
    let y = 4.0;
    for (hx, ly, swing) in [(2.5, 3.5, st), (2.5, 4.5, -st), (5.0, 3.5, -st), (5.0, 4.5, st)] {
        let foot = [hx + swing, ly, 0.35];
        s.rod(Hide, k.p([hx, ly, 2.8]), k.p(foot), 0.38 * k.0);
        s.ellipsoid(Dark, k.p([foot[0] + 0.1, ly, 0.3]), k.r([0.42, 0.36, 0.32])).tone(0);
    }
    s.ellipsoid(Hide, k.p([3.7, y, 3.3]), k.r([2.35, 1.1, 1.05]));
    s.ellipsoid(Hide, k.p([3.7, y, 2.8]), k.r([1.9, 0.9, 0.6])).tone(3);
    // Neck with its dark mane, the head, a pale muzzle, ears.
    s.rod(Hide, k.p([5.4, y, 3.7]), k.p([6.1, y, 4.9]), 0.6 * k.0);
    s.rod(Dark, k.p([5.2, y, 4.3]), k.p([5.9, y, 5.5]), 0.24 * k.0).tone(1);
    s.ellipsoid(Hide, k.p([6.55, y, 4.85]), k.r([0.9, 0.58, 0.58]));
    s.ellipsoid(Plaster, k.p([7.25, y, 4.65]), k.r([0.42, 0.48, 0.42])).tone(0);
    for side in [-1.0, 1.0] {
        s.rod(Hide, k.p([6.1, y + side * 0.35, 5.3]), k.p([5.8, y + side * 0.75, 6.6]), 0.2 * k.0).tone(1);
    }
    s.rod(Dark, k.p([1.45, y, 3.5]), k.p([1.05, y, 2.1]), 0.15 * k.0).tone(1);
    s
}

/// A pink pig facing +x in walk frame `frame` (0..4), trotting on short legs; a `young` one (a
/// piglet) smaller. Kept in the pig farm's pens.
pub fn pig(frame: usize, young: bool) -> Scene {
    let mut s = Scene::new(PEN, PEN, 4, 0);
    let k = Scaled(if young { YOUNG } else { 1.0 });
    let st = stride(frame) * 0.45;
    let y = 4.0;
    for (hx, ly, swing) in [(2.6, 3.45, st), (2.6, 4.55, -st), (5.0, 3.45, -st), (5.0, 4.55, st)] {
        let foot = [hx + swing, ly, 0.2];
        s.rod(Pig, k.p([hx, ly, 1.3]), k.p(foot), 0.28 * k.0).tone(0);
        s.ellipsoid(Dark, k.p([foot[0] + 0.05, ly, 0.15]), k.r([0.28, 0.25, 0.18])).tone(1);
    }
    s.ellipsoid(Pig, k.p([3.8, y, 1.7]), k.r([2.0, 1.05, 0.95])).tone(2);
    s.ellipsoid(Pig, k.p([5.8, y, 1.85]), k.r([0.75, 0.75, 0.7])).tone(2);
    s.rod(Pig, k.p([6.2, y, 1.72]), k.p([6.75, y, 1.68]), 0.32 * k.0).tone(0);
    for dy in [-0.5, 0.5] {
        s.ellipsoid(Pig, k.p([5.6, y + dy, 2.5]), k.r([0.2, 0.25, 0.3])).tone(1);
    }
    s.rod(Pig, k.p([1.85, y, 2.0]), k.p([1.55, y, 2.3]), 0.1 * k.0).tone(1);
    s
}

/// Kinds of decoration scattered over open land ([`decor`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Decor {
    /// A shrub on grass: a leafy bush, dry scrub in the desert, a clipped flowering shrub in the
    /// East Asian theme.
    Bush,
    /// Flowers in a tuft of grass; a rosette of thick leaves in the desert.
    Flowers,
    /// Reeds at the water's edge: with cattails, papyrus in the desert, with pale plumes in the East
    /// Asian theme.
    Reeds,
    /// Bare rock on a mountainside: a blocky outcrop, a layered mesa in the desert, mossy boulders
    /// in the East Asian theme.
    Outcrop,
}

impl Decor {
    pub const ALL: [Decor; 4] = [Decor::Bush, Decor::Flowers, Decor::Reeds, Decor::Outcrop];
}

/// Different pieces of each kind of [`Decor`].
pub const DECOR_SEEDS: u32 = 3;

/// A piece of decoration of `kind` in `t`, varied by `seed`, standing on the centre of its
/// footprint.
pub fn decor(t: Theme, kind: Decor, seed: u32) -> Scene {
    match kind {
        Decor::Bush => bush(t, seed),
        Decor::Flowers => flowers(t, seed),
        Decor::Reeds => reeds(t, seed),
        Decor::Outcrop => outcrop(t, seed),
    }
}

fn bush(t: Theme, seed: u32) -> Scene {
    let mut s = Scene::new(5, 5, 4, 0).themed(t);
    let c = 2.5;
    match t {
        Theme::Desert => {
            // Dry scrub: a tangle of twigs with a few tufts of grey-green and dry grass at the foot.
            for k in 0..9 {
                let a = k as f32 * 2.3 + r(k, seed) * 0.8;
                let d = 1.0 + 0.9 * r(k + 10, seed);
                s.rod(Bark, [c, c, 0.2], [c + a.cos() * d, c + a.sin() * d, 1.2 + 1.3 * r(k + 20, seed)], 0.09).tone(1);
            }
            for k in 0..6 {
                let a = k as f32 * 1.1 + r(k + 30, seed);
                let d = 0.5 + 0.9 * r(k + 40, seed);
                s.ellipsoid(Palm, [c + a.cos() * d, c + a.sin() * d, 1.3 + 0.9 * r(k + 50, seed)], [0.55, 0.55, 0.4]).tone(1);
            }
            for k in 0..4 {
                let a = k as f32 * 1.6 + 0.5;
                s.ellipsoid(Thatch, [c + a.cos() * 1.3, c + a.sin() * 1.3, 0.25], [0.5, 0.45, 0.35]).tone(1);
            }
        }
        Theme::Asian => {
            // A clipped, rounded shrub with a scatter of red blossoms.
            s.ellipsoid(Leaves, [c, c, 1.15], [1.9, 1.75, 1.2]);
            s.ellipsoid(Leaves, [c - 0.3, c - 0.2, 1.75], [1.3, 1.2, 0.9]);
            for k in 0..9 {
                let a = k as f32 * 2.4 + r(k, seed);
                let up = 0.4 + 0.5 * r(k + 10, seed);
                s.ellipsoid(Maple, [c + a.cos() * 1.55 * (1.0 - up * 0.4), c + a.sin() * 1.45 * (1.0 - up * 0.4), 1.0 + up * 1.2], [0.28, 0.28, 0.22]).tone(3);
            }
        }
        Theme::Default => {
            for k in 0..5 {
                let a = k as f32 * 1.3 + r(k, seed);
                let d = if k == 0 { 0.0 } else { 0.8 + 0.4 * r(k + 10, seed) };
                let rad = if k == 0 { 1.35 } else { 0.85 + 0.3 * r(k + 20, seed) };
                let x = (c + a.cos() * d).clamp(rad, 5.0 - rad);
                let y = (c + a.sin() * d).clamp(rad, 5.0 - rad);
                s.ellipsoid(Leaves, [x, y, rad * 0.95 + 0.2], [rad, rad, rad * 0.9]);
            }
        }
    }
    s
}

fn flowers(t: Theme, seed: u32) -> Scene {
    let mut s = Scene::new(5, 5, 3, 0).themed(t);
    let c = 2.5;
    if t == Theme::Desert {
        // A rosette of thick, pointed leaves.
        s.ellipsoid(Palm, [c, c, 0.45], [1.0, 1.0, 0.6]).tone(2);
        for k in 0..9 {
            let a = k as f32 / 9.0 * std::f32::consts::TAU + r(k, seed) * 0.4;
            let (rise, out) = (0.8 + 1.2 * r(k + 10, seed), 1.4 + 0.5 * r(k + 20, seed));
            s.rod(Palm, [c, c, 0.4], [c + a.cos() * out, c + a.sin() * out, rise], 0.26).tone(2 + (k % 2) as u8);
        }
        for k in 0..3 {
            s.ellipsoid(Rock, [0.7 + 3.6 * r(k + 30, seed), 4.2 + 0.4 * r(k + 40, seed), 0.15], [0.3, 0.25, 0.2]);
        }
        return s;
    }
    let colours: [(crate::Mat, u8); 3] = match t {
        Theme::Asian => [(Paper, 2), (Lacquer, 3), (Maple, 4)],
        _ => [(Plaster, 2), (Gold, 1), (Banner, 1)],
    };
    for k in 0..6 {
        let a = k as f32 * 1.9 + r(k, seed);
        let d = 0.4 + 1.3 * r(k + 10, seed);
        s.ellipsoid(Leaves, [c + a.cos() * d, c + a.sin() * d, 0.35], [0.8, 0.72, 0.55]).tone(3);
    }
    for k in 0..11 {
        let a = k as f32 * 2.5 + r(k + 30, seed);
        let d = 0.3 + 1.6 * r(k + 40, seed);
        let (x, y) = (c + a.cos() * d, c + a.sin() * d);
        let h = 0.7 + 0.8 * r(k + 50, seed);
        s.rod(Leaves, [x, y, 0.2], [x, y, h], 0.05).tone(2);
        let (m, tone) = colours[(hash(k, 3, 0, seed) % 3) as usize];
        s.ellipsoid(m, [x, y, h], [0.2, 0.2, 0.15]).tone(tone);
    }
    s
}

fn reeds(t: Theme, seed: u32) -> Scene {
    let mut s = Scene::new(5, 5, 5, 0).themed(t);
    let c = 2.5;
    let stem = if t == Theme::Desert { Palm } else { Leaves };
    s.ellipsoid(stem, [c, c, 0.3], [1.2, 1.0, 0.45]).tone(1);
    for k in 0..13 {
        let a = k as f32 * 2.4 + r(k, seed);
        let d = 0.2 + 1.2 * r(k + 10, seed);
        let (x, y) = (c + a.cos() * d, c + a.sin() * d);
        let h = 2.2 + 2.0 * r(k + 20, seed);
        let lean = [(r(k + 30, seed) - 0.5) * 0.8, (r(k + 40, seed) - 0.5) * 0.8];
        let tip = [(x + lean[0]).clamp(0.3, 4.7), (y + lean[1]).clamp(0.3, 4.7), h];
        s.rod(stem, [x, y, 0.1], tip, 0.07).tone(1 + (k % 3) as u8);
        match t {
            // Papyrus: a little umbrella of threads on every stem.
            Theme::Desert => {
                s.ellipsoid(Palm, [tip[0], tip[1], h + 0.1], [0.45, 0.45, 0.2]).tone(3);
            }
            Theme::Asian if k % 3 == 0 => {
                s.ellipsoid(Canvas, [tip[0], tip[1], h + 0.2], [0.18, 0.18, 0.5]).tone(2);
            }
            Theme::Default if k % 4 == 0 => {
                s.ellipsoid(Bark, [tip[0], tip[1], h - 0.5], [0.15, 0.15, 0.45]).tone(0);
            }
            _ => {}
        }
    }
    s
}

fn outcrop(t: Theme, seed: u32) -> Scene {
    let mut s = Scene::new(7, 7, 6, 0).themed(t);
    let c = 3.5;
    match t {
        Theme::Desert => {
            // A small mesa: slabs stacked and stepping in, banded light and dark.
            let mut lo = [0.8 + 0.4 * r(1, seed), 0.9 + 0.4 * r(2, seed)];
            let mut hi = [6.2 - 0.4 * r(3, seed), 6.1 - 0.4 * r(4, seed)];
            let mut z = 0.0;
            for k in 0..4 {
                let h = 0.8 + 0.5 * r(k + 10, seed);
                s.rounded(Rock, [lo[0], lo[1], z], [hi[0], hi[1], z + h], 0.25).tone(1 + (k % 3) as u8);
                z += h;
                lo = [lo[0] + 0.35 + 0.4 * r(k + 20, seed), lo[1] + 0.3 + 0.4 * r(k + 30, seed)];
                hi = [hi[0] - 0.3 - 0.4 * r(k + 40, seed), hi[1] - 0.35 - 0.4 * r(k + 50, seed)];
                if hi[0] - lo[0] < 1.2 || hi[1] - lo[1] < 1.2 {
                    break;
                }
            }
            s.rounded(Rock, [5.0, 5.2, 0.0], [6.4, 6.5, 0.9], 0.3).tone(2);
        }
        Theme::Asian => {
            // Rounded boulders with moss on their tops.
            for k in 0..3 {
                let a = k as f32 * 2.1 + r(k, seed);
                let d = if k == 0 { 0.0 } else { 1.7 };
                let rad = if k == 0 { 1.9 } else { 1.1 + 0.3 * r(k + 10, seed) };
                let (x, y) = ((c + a.cos() * d).clamp(rad, 7.0 - rad), (c + a.sin() * d).clamp(rad, 7.0 - rad));
                s.ellipsoid(Rock, [x, y, rad * 0.7], [rad, rad * 0.9, rad * 0.95]);
                s.ellipsoid(Leaves, [x - 0.2, y - 0.2, rad * 1.45], [rad * 0.6, rad * 0.55, rad * 0.22]).tone(1);
            }
        }
        Theme::Default => {
            s.rock_mass((c - 0.2, c - 0.2, 0.0), (2.6, 2.4, 3.6 + 1.2 * r(5, seed)), seed);
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::voxelize;

    #[test]
    fn stones_grow_and_animals_stand() {
        let count = |sc: &Scene| voxelize(sc, 1).count();
        for t in Theme::ALL {
            let sizes: Vec<usize> = (0..STONE_SIZES).map(|k| count(&stones(t, k, 1))).collect();
            assert!(sizes.windows(2).all(|w| w[0] < w[1]), "{t:?}: stone piles should grow: {sizes:?}");
        }
        for seed in 0..RUBBLE_SEEDS {
            assert!(count(&rubble(Theme::Default, seed)) >= 3, "rubble {seed}");
        }
        for f in 0..=GRAZE {
            assert!(count(&deer(f, true)) > 15, "deer frame {f}: {}", count(&deer(f, true)));
        }
        for f in 0..WALK_FRAMES {
            assert!(count(&pack_donkey(f)) > 15, "donkey frame {f}: {}", count(&pack_donkey(f)));
        }
        for t in Theme::ALL {
            for kind in Decor::ALL {
                for seed in 0..DECOR_SEEDS {
                    assert!(count(&decor(t, kind, seed)) >= 3, "{kind:?} {seed} ({t:?}) is nearly empty");
                }
            }
        }
        // Every leg reaches the ground in every frame, in voxels too.
        for m in [voxelize(&deer(0, false), 1), voxelize(&pack_donkey(2), 1)] {
            let feet = (0..m.w).flat_map(|x| (0..m.d).map(move |y| (x, y))).filter(|&(x, y)| m.solid(x, y, 0)).count();
            assert!(feet >= 4, "only {feet} cells on the ground");
        }
    }
}
