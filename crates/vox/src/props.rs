//! Small things of the settlement as shape scenes: the wares carriers bring along the roads, the
//! flags at the road junctions, grain fields as they grow and the mill's turning sails.
//!
//! Wares are tiny on the map (about two units of the normal grid across), so they are modelled
//! [`WARE_DETAIL`] times finer and baked at the normal pixel density
//! ([`crate::shape::render_at`], or voxels of one unit baked with that scale): their pixels match
//! the buildings', with outlines one pixel wide. Each theme has its own containers and wares
//! where a tradition would differ (buckets or jars, barrels or amphorae, loaves or flat bread).
//!
//! Flags carry the owner's colour in [`Mat::Dye`], baked as a separate layer the game tints.

use crate::shape::{Scene, V3};
use crate::Mat::{self, *};
use crate::{hash, Theme};
use std::f32::consts::TAU;

/// Ware scenes are modelled this many units to one unit of the normal grid.
pub const WARE_DETAIL: f32 = 3.0;
/// Footprint and height of a ware scene, in detail units.
const WARE_BOX: i32 = 6;

/// The wares by name, in the order of the game's wares.
pub const WARES: [&str; 20] = [
    "Log", "Plank", "Stone", "Tools", "Grain", "Flour", "Water", "Bread", "Fish", "Meat", "Pig", "Beer", "Coal", "IronOre",
    "Iron", "Gold", "Coin", "Sword", "Shield", "Donkey",
];

/// Frames of a waving flag.
pub const FLAG_FRAMES: usize = 4;
/// Stages of a grain field: just sown, sprouting, young, tall and green, ripe.
pub const FIELD_STAGES: usize = 5;
/// Frames of the mill's sails turning by one blade.
pub const SAIL_FRAMES: usize = 12;
/// How far the sails reach from the hub (model units).
pub const SAIL_RADIUS: f32 = 12.0;
/// The mill's sail scenes extend its footprint by this much on every side, so the blades fit.
pub const SAIL_PAD: i32 = 2;

/// 0..1 from a hash, for jitter.
fn rnd(i: i32, k: i32, seed: u32) -> f32 {
    (hash(i, k, 3, seed) % 1000) as f32 / 1000.0
}

fn add(a: V3, b: V3, k: f32) -> V3 {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

// ------------------------------------------------------------------ wares

/// Ware number `i` ([`WARES`]) as it looks in `t`, in detail units ([`WARE_DETAIL`]), lying on a
/// footprint whose centre the game sets where the ware goes.
pub fn ware(t: Theme, i: usize) -> Scene {
    let mut s = Scene::new(WARE_BOX, WARE_BOX, WARE_BOX, 0).themed(t);
    match WARES[i] {
        "Log" => log(&mut s),
        "Plank" => planks(&mut s),
        "Stone" => stone(&mut s),
        "Tools" => tools(&mut s),
        "Grain" => sheaf(&mut s),
        "Flour" => flour(&mut s),
        "Water" => water(&mut s),
        "Bread" => bread(&mut s),
        "Fish" => fish(&mut s),
        "Meat" => meat(&mut s),
        "Pig" => piglet(&mut s),
        "Beer" => beer(&mut s),
        "Coal" => coal(&mut s),
        "IronOre" => lumps(&mut s, Ore, 1),
        "Iron" => ingots(&mut s),
        "Gold" => lumps(&mut s, Gold, 2),
        "Coin" => coins(&mut s),
        "Sword" => sword(&mut s),
        "Shield" => shield(&mut s),
        "Donkey" => foal(&mut s),
        other => unreachable!("no ware {other}"),
    }
    s
}

/// A log lying with its cut end to the lower left, a stub of a branch on top.
fn log(s: &mut Scene) {
    let bark = if s.theme == Theme::Desert { PalmWood } else { Bark };
    s.cyl(bark, 1, (3.0, 1.25), 1.2, 0.4, 5.5);
    s.cyl(LogEnd, 1, (3.0, 1.25), 1.0, 5.3, 5.53).tone(1);
    s.cyl(LogEnd, 1, (3.0, 1.25), 0.5, 5.4, 5.56).tone(0);
    s.rod(bark, [3.2, 2.4, 2.1], [3.9, 1.9, 2.9], 0.28);
    s.cyl(LogEnd, 1, (3.0, 1.25), 1.0, 0.37, 0.6).tone(1);
}

/// Three boards stacked crosswise of each other, their end grain showing.
fn planks(s: &mut Scene) {
    for (k, (dx, z)) in [(0.0, 0.0), (0.3, 0.55), (-0.2, 1.1)].into_iter().enumerate() {
        let (x0, x1) = (1.5 + dx, 4.5 + dx);
        s.rounded(Plank, [x0, 0.4, z], [x1, 5.5, z + 0.5], 0.08).tone([1, 2, 3][k]);
        s.cube(LogEnd, [x0 + 0.1, 5.42, z + 0.05], [x1 - 0.1, 5.56, z + 0.45]).tone(1);
    }
}

/// A dressed block with a smaller one on it.
fn stone(s: &mut Scene) {
    s.rounded(Stone, [0.9, 1.1, 0.0], [5.1, 4.9, 2.5], 0.45).tone(2);
    s.rounded(Stone, [1.7, 1.8, 2.3], [3.9, 3.9, 3.9], 0.35).tone(3);
}

/// A tool chest with a hammer and a saw sticking out.
fn tools(s: &mut Scene) {
    let box_mat = if s.theme == Theme::Asian { Lacquer } else { Plank };
    s.rounded(box_mat, [0.9, 1.6, 0.0], [5.1, 4.4, 1.5], 0.1).tone(1);
    s.cube(box_mat, [0.8, 1.5, 1.25], [5.2, 4.5, 1.55]).tone(2);
    s.rod(Beam, [1.4, 2.4, 1.4], [3.6, 3.4, 3.4], 0.2).tone(2);
    s.rounded(Iron, [3.0, 2.9, 3.1], [4.4, 3.9, 3.9], 0.12).tone(2);
    s.obox(Iron, [3.6, 2.4, 2.4], [1.0, -0.4, 0.7], [1.2, 0.07, 0.45], 0.0).tone(3);
    s.rod(Beam, [2.5, 2.8, 1.6], [2.8, 2.6, 2.3], 0.22).tone(1);
}

/// A sheaf of grain tied in the middle, its ears fanning out on top.
fn sheaf(s: &mut Scene) {
    s.frustum(Grain, (3.0, 3.0), 0.0, 2.4, 1.15, 0.75).tone(1);
    s.ellipsoid(Grain, [3.0, 3.0, 3.5], [1.25, 1.25, 1.0]).tone(1);
    for k in 0..9 {
        let a = k as f32 / 9.0 * TAU + rnd(k, 0, 5) * 0.4;
        let tip = [3.0 + a.cos() * 1.7, 3.0 + a.sin() * 1.7, 3.8 + rnd(k, 1, 5) * 0.7];
        s.rod(Grain, [3.0, 3.0, 2.4], tip, 0.22).tone(2);
        s.ellipsoid(Grain, tip, [0.38, 0.38, 0.5]).tone(2);
    }
    s.cyl(Thatch, 2, (3.0, 3.0), 0.88, 1.6, 2.05).tone(0);
}

/// A sack of flour tied at the neck.
fn flour(s: &mut Scene) {
    s.rounded(Paper, [1.3, 1.5, 0.0], [4.7, 4.5, 1.6], 0.8).tone(2);
    s.ellipsoid(Paper, [3.0, 3.0, 1.9], [1.75, 1.55, 1.55]).tone(2);
    s.ellipsoid(Paper, [3.0, 3.0, 3.75], [0.6, 0.6, 0.55]).tone(1);
    s.cyl(Bark, 2, (3.0, 3.0), 0.45, 3.2, 3.45).tone(0);
    s.ellipsoid(Paper, [3.0, 4.45, 1.7], [0.8, 0.12, 0.6]).tone(0);
}

/// Water: a bucket, a clay jar in the desert, a bucket with bamboo hoops and a bar handle in the
/// East Asian theme.
fn water(s: &mut Scene) {
    let c = (3.0, 3.0);
    if s.theme == Theme::Desert {
        s.ellipsoid(Adobe, [3.0, 3.0, 1.75], [1.65, 1.65, 1.75]).tone(3);
        s.cyl(Adobe, 2, c, 0.7, 3.0, 4.2).tone(2);
        s.cyl(Adobe, 2, c, 0.9, 4.0, 4.35).tone(3);
        s.carve_cyl(c, 0.55, 3.6, 4.5);
        s.cyl(Water, 2, c, 0.6, 3.9, 4.1).tone(2);
        s.cyl(Adobe, 2, c, 1.72, 1.6, 1.85).tone(1);
        return;
    }
    let r = |z: f32| 1.45 + 0.4 * z / 3.0;
    s.frustum(Plank, c, 0.0, 3.0, r(0.0), r(3.0)).tone(1);
    s.carve_cyl(c, r(3.0) - 0.25, 2.3, 3.2);
    s.cyl(Water, 2, c, r(2.4), 2.2, 2.5).tone(2);
    let hoop = if s.theme == Theme::Asian { Bamboo } else { Iron };
    for z in [0.45, 2.35] {
        s.frustum(hoop, c, z, z + 0.3, r(z) + 0.07, r(z + 0.3) + 0.07).tone(0);
    }
    if s.theme == Theme::Asian {
        for y in [1.3, 4.7] {
            s.rod(Plank, [3.0, y, 2.7], [3.0, y, 4.3], 0.18).tone(2);
        }
        s.rod(Plank, [3.0, 1.2, 4.3], [3.0, 4.8, 4.3], 0.2).tone(3);
    } else {
        s.rod(Iron, [1.2, 3.0, 2.9], [3.0, 3.0, 4.6], 0.1).tone(1);
        s.rod(Iron, [3.0, 3.0, 4.6], [4.8, 3.0, 2.9], 0.1).tone(1);
    }
}

/// Bread: a long and a round loaf, scored; flat breads stacked in the desert; steamed buns in a
/// bamboo steamer in the East Asian theme.
fn bread(s: &mut Scene) {
    match s.theme {
        Theme::Desert => {
            for (k, z) in [0.0, 0.4, 0.8].into_iter().enumerate() {
                let (dx, dy) = ([0.0, 0.25, -0.2][k], [0.0, -0.2, 0.15][k]);
                s.cyl(Thatch, 2, (3.0 + dx, 3.0 + dy), 2.2, z, z + 0.3).tone(1);
                s.cyl(Thatch, 2, (3.0 + dx, 3.0 + dy), 2.0, z + 0.25, z + 0.38).tone(3);
            }
            for k in 0..7 {
                let a = k as f32 * 0.9 + 0.3;
                let d = 0.6 + 1.1 * rnd(k, 2, 9);
                s.ellipsoid(Copper, [3.0 + a.cos() * d, 3.0 + a.sin() * d, 1.2], [0.25, 0.25, 0.08]).tone(1);
            }
        }
        Theme::Asian => {
            s.cyl(Bamboo, 2, (3.0, 3.0), 2.5, 0.0, 1.2).tone(1);
            s.carve_cyl((3.0, 3.0), 2.25, 0.4, 1.3);
            s.cyl(Bamboo, 2, (3.0, 3.0), 2.55, 0.9, 1.15).tone(0);
            for (x, y) in [(2.2, 2.3), (3.9, 2.6), (2.8, 3.9)] {
                s.ellipsoid(Paper, [x, y, 1.15], [0.95, 0.95, 0.8]).tone(2);
                s.ellipsoid(Paper, [x, y, 1.85], [0.22, 0.22, 0.15]).tone(1);
            }
        }
        Theme::Default => {
            s.ellipsoid(Copper, [2.4, 3.0, 1.05], [1.45, 2.4, 1.05]).tone(2);
            for y in [2.0, 3.0, 4.0] {
                s.rod(Copper, [1.6, y - 0.3, 1.95], [3.1, y + 0.3, 1.95], 0.13).tone(0);
            }
            s.ellipsoid(Copper, [4.4, 1.9, 1.0], [1.15, 1.15, 0.95]).tone(1);
            s.rod(Copper, [3.9, 1.9, 1.88], [4.9, 1.9, 1.88], 0.12).tone(0);
        }
    }
}

/// Two fish, one across the other.
fn fish(s: &mut Scene) {
    let one = |s: &mut Scene, along_x: bool, (u0, v): (f32, f32), z: f32| {
        // u runs head to tail along the fish, v across it.
        let p = |u: f32, w: f32, zz: f32| if along_x { [u, v + w, zz] } else { [v + w, u, zz] };
        let r = |a: f32, b: f32, c: f32| if along_x { [a, b, c] } else { [b, a, c] };
        s.ellipsoid(Iron, p(u0, 0.0, z), r(2.0, 0.6, 0.55)).tone(3);
        s.ellipsoid(Iron, p(u0, -0.1, z + 0.2), r(1.8, 0.4, 0.35)).tone(1);
        s.bar(Iron, p(u0 - 1.8, 0.0, z), p(u0 - 2.5, 0.0, z + 0.45), 0.12, 0.5).tone(1);
        s.bar(Iron, p(u0 - 1.8, 0.0, z), p(u0 - 2.5, 0.0, z - 0.35), 0.12, 0.5).tone(1);
        s.ellipsoid(Dark, p(u0 + 1.55, 0.45, z + 0.15), [0.13, 0.13, 0.13]).tone(0);
    };
    one(s, true, (3.2, 2.0), 0.55);
    one(s, false, (3.0, 3.6), 1.15);
}

/// A cured ham, its cut face and bone showing.
fn meat(s: &mut Scene) {
    s.ellipsoid(Ore, [3.0, 3.0, 1.4], [1.9, 1.55, 1.4]).tone(1);
    s.ellipsoid(Ore, [1.5, 3.0, 1.2], [1.0, 1.0, 0.95]).tone(1);
    s.ellipsoid(Pig, [4.75, 3.0, 1.4], [0.22, 1.3, 1.2]).tone(1);
    s.ellipsoid(Lacquer, [4.85, 3.0, 1.35], [0.2, 0.95, 0.85]).tone(3);
    s.rod(Plaster, [1.4, 3.0, 1.3], [0.45, 3.0, 1.65], 0.28).tone(2);
    s.ellipsoid(Plaster, [0.45, 3.0, 1.7], [0.42, 0.42, 0.42]).tone(2);
    s.cyl(Canvas, 0, (3.0, 1.4), 1.6, 2.2, 2.45).tone(0);
}

/// A piglet facing +x.
fn piglet(s: &mut Scene) {
    for (x, y) in [(1.8, 2.3), (1.8, 3.7), (4.1, 2.3), (4.1, 3.7)] {
        s.rod(Pig, [x, y, 1.4], [x, y, 0.25], 0.32).tone(0);
    }
    s.ellipsoid(Pig, [3.0, 3.0, 1.95], [2.1, 1.3, 1.2]).tone(1);
    s.ellipsoid(Pig, [4.95, 3.0, 2.2], [0.8, 0.9, 0.85]).tone(1);
    s.cyl(Pig, 0, (3.0, 2.0), 0.42, 5.55, 5.95).tone(0);
    for y in [2.45, 3.55] {
        s.ellipsoid(Pig, [4.65, y, 3.0], [0.25, 0.3, 0.38]).tone(0);
        s.ellipsoid(Dark, [5.5, y + if y < 3.0 { 0.15 } else { -0.15 }, 2.45], [0.1, 0.1, 0.1]).tone(0);
    }
    s.rod(Pig, [0.95, 3.0, 2.3], [0.55, 3.0, 2.8], 0.12).tone(0);
}

/// Beer: a barrel with a tap; an amphora in the desert; a glazed jar with a paper cap in the East
/// Asian theme.
fn beer(s: &mut Scene) {
    let c = (3.0, 3.0);
    match s.theme {
        Theme::Desert => {
            s.ellipsoid(Adobe, [3.0, 3.0, 2.0], [1.55, 1.55, 1.95]).tone(3);
            s.cyl(Adobe, 2, c, 0.6, 3.6, 4.9).tone(2);
            s.cyl(Adobe, 2, c, 0.8, 4.7, 5.0).tone(3);
            for y in [2.15, 3.85] {
                s.rod(Adobe, [3.0, y, 4.5], [3.0, y + (y - 3.0) * 0.9, 3.5], 0.16).tone(2);
            }
            s.ellipsoid(Canvas, [3.0, 3.0, 5.05], [0.62, 0.62, 0.3]).tone(1);
        }
        Theme::Asian => {
            s.ellipsoid(Copper, [3.0, 3.0, 1.8], [1.75, 1.75, 1.8]).tone(0);
            s.cyl(Copper, 2, c, 0.85, 3.2, 3.9).tone(0);
            s.ellipsoid(Paper, [3.0, 3.0, 3.95], [1.1, 1.1, 0.4]).tone(2);
            s.cyl(Bark, 2, c, 0.92, 3.55, 3.75).tone(0);
            s.rounded(Paper, [2.3, 4.55, 1.2], [3.7, 4.75, 2.6], 0.05).tone(2);
        }
        Theme::Default => {
            s.frustum(Plank, c, 0.0, 1.8, 1.5, 1.85).tone(1);
            s.frustum(Plank, c, 1.8, 3.6, 1.85, 1.5).tone(1);
            for (z, r) in [(0.35, 1.62), (1.65, 1.9), (2.95, 1.62)] {
                s.cyl(Iron, 2, c, r, z, z + 0.25).tone(0);
            }
            s.cyl(Plank, 2, c, 1.35, 3.5, 3.62).tone(3);
            s.cyl(Beam, 2, c, 0.25, 3.5, 3.75).tone(0);
            s.rod(Beam, [3.0, 4.6, 0.8], [3.0, 5.3, 0.8], 0.16).tone(1);
        }
    }
}

/// Coal heaped in a basket.
fn coal(s: &mut Scene) {
    let c = (3.0, 3.0);
    s.frustum(Thatch, c, 0.0, 1.7, 1.8, 2.25).tone(1);
    s.cyl(Thatch, 2, c, 2.3, 1.5, 1.8).tone(0);
    s.carve_cyl(c, 2.0, 1.0, 1.9);
    for k in 0..9 {
        let a = k as f32 * 2.4;
        let d = if k == 0 { 0.0 } else { 0.7 + 0.6 * rnd(k, 0, 21) };
        let r = 0.55 + 0.25 * rnd(k, 1, 21);
        let z = 1.6 + (1.0 - d / 1.4).max(0.0) * 1.0;
        s.ellipsoid(Dark, [3.0 + a.cos() * d, 3.0 + a.sin() * d, z], [r * 1.1, r, r * 0.85]).tone((k % 2) as u8);
    }
}

/// A heap of lumps of `mat` (ore, gold nuggets) with a little rock among them; `seed` varies it.
fn lumps(s: &mut Scene, mat: Mat, seed: u32) {
    for k in 0..8 {
        let a = k as f32 * 2.2 + seed as f32;
        let d = if k == 0 { 0.0 } else { 1.0 + 0.7 * rnd(k, 0, seed) };
        let r = if mat == Gold { 0.55 + 0.3 * rnd(k, 1, seed) } else { 0.8 + 0.35 * rnd(k, 1, seed) };
        let z = r * 0.7 + if k == 0 { 0.9 } else { 0.0 };
        let m = if k % 4 == 3 { Rock } else { mat };
        s.ellipsoid(m, [3.0 + a.cos() * d, 3.0 + a.sin() * d, z], [r * 1.15, r, r * 0.85]).tone(1 + (k % 2) as u8);
    }
}

/// Two bars of iron with a third across them.
fn ingots(s: &mut Scene) {
    s.rounded(Iron, [1.0, 1.2, 0.0], [5.0, 2.7, 1.0], 0.18).tone(2);
    s.rounded(Iron, [1.0, 3.3, 0.0], [5.0, 4.8, 1.0], 0.18).tone(2);
    s.rounded(Iron, [2.25, 0.9, 1.0], [3.75, 5.1, 2.0], 0.18).tone(3);
}

/// Coins: stacks of gold; in the East Asian theme a string of holed bronze coins and two loose ones.
fn coins(s: &mut Scene) {
    if s.theme == Theme::Asian {
        s.cyl(Copper, 0, (3.4, 1.0), 1.0, 0.9, 4.8).tone(1);
        for k in 0..8 {
            let x = 1.1 + k as f32 * 0.5;
            s.cyl(Copper, 0, (3.4, 1.0), 1.02, x, x + 0.1).tone(0);
        }
        s.rod(Canvas, [0.4, 3.4, 1.0], [0.95, 3.4, 1.0], 0.12).tone(0);
        s.rod(Canvas, [4.75, 3.4, 1.0], [5.5, 3.6, 0.3], 0.12).tone(0);
        for (x, y) in [(1.6, 1.3), (4.0, 1.5)] {
            s.cyl(Copper, 2, (x, y), 0.85, 0.0, 0.25).tone(2);
            s.carve([x - 0.22, y - 0.22, 0.0], [x + 0.22, y + 0.22, 0.4]);
        }
        return;
    }
    for (k, ((x, y), n)) in [((2.0, 2.2), 6), ((3.9, 2.4), 4), ((2.9, 4.0), 8)].into_iter().enumerate() {
        for i in 0..n {
            let z = i as f32 * 0.3;
            let j = (rnd(i, k as i32, 4) - 0.5) * 0.15;
            s.cyl(Gold, 2, (x + j, y), 0.9, z, z + 0.27).tone(1);
            s.cyl(Gold, 2, (x + j, y), 0.75, z + 0.24, z + 0.3).tone(0);
        }
    }
    s.obox(Gold, [4.3, 4.2, 0.8], [1.0, 0.2, 0.6], [0.12, 0.85, 0.85], 0.0).tone(1);
}

/// A sword: straight with a cross guard; a curved blade in the desert; a slightly curved blade
/// with a round guard in the East Asian theme.
fn sword(s: &mut Scene) {
    let (curve, guard_round) = match s.theme {
        Theme::Desert => (0.5, false),
        Theme::Asian => (0.18, true),
        Theme::Default => (0.0, false),
    };
    // The blade from the tip (y = 0.3) to the guard (y = 3.9), bending toward +x.
    let x = |y: f32| 2.6 + curve * ((3.9 - y) / 3.6).powi(2) * 2.0;
    let n = 6;
    for k in 0..n {
        let (y0, y1) = (0.3 + 3.6 * k as f32 / n as f32, 0.3 + 3.6 * (k + 1) as f32 / n as f32);
        let w = if k == 0 { 0.35 } else { 0.6 };
        s.bar(Iron, [x(y0), y0, 0.5], [x(y1), y1, 0.5], w, 0.22).tone(3);
        s.bar(Iron, [x(y0) + 0.1, y0, 0.62], [x(y1) + 0.1, y1, 0.62], w * 0.35, 0.05).tone(2);
    }
    if guard_round {
        s.cyl(Dark, 1, (2.6, 0.5), 0.75, 3.85, 4.1).tone(1);
        s.rod(Dark, [2.6, 4.1, 0.5], [2.6, 5.5, 0.5], 0.25).tone(0);
        s.cyl(Gold, 1, (2.6, 0.5), 0.27, 5.4, 5.6).tone(1);
    } else {
        s.rounded(Gold, [1.6, 3.85, 0.3], [3.6, 4.2, 0.75], 0.1).tone(1);
        s.rod(Beam, [2.6, 4.2, 0.5], [2.6, 5.2, 0.5], 0.24).tone(1);
        s.ellipsoid(Gold, [2.6, 5.35, 0.5], [0.3, 0.3, 0.3]).tone(1);
    }
}

/// A shield standing upright and facing the lower left: round, red with an iron rim and boss; round
/// leather with copper studs in the desert; tall and lacquered in the East Asian theme.
fn shield(s: &mut Scene) {
    // The plate stands just in front of the middle, across cell centres, so it holds together as voxels.
    let c = (3.0, 2.7);
    match s.theme {
        Theme::Asian => {
            s.rounded(Lacquer, [1.4, 3.20, 0.0], [4.6, 3.80, 5.4], 0.2).tone(2);
            s.rounded(Dark, [1.3, 3.15, 0.0], [4.7, 3.70, 5.5], 0.2).tone(1);
            s.rounded(Lacquer, [1.5, 3.22, 0.1], [4.5, 3.85, 5.3], 0.2).tone(2);
            s.cyl(Gold, 1, (3.0, 3.4), 0.7, 3.80, 3.95).tone(1);
            s.cyl(Lacquer, 1, (3.0, 3.4), 0.4, 3.85, 4.00).tone(1);
        }
        Theme::Desert => {
            s.cyl(Copper, 1, c, 2.5, 3.35, 3.75).tone(0);
            s.cyl(Coat, 1, c, 2.3, 3.30, 3.90).tone(2);
            for k in 0..10 {
                let a = k as f32 / 10.0 * TAU;
                s.ellipsoid(Copper, [3.0 + a.cos() * 1.85, 3.90, 2.7 + a.sin() * 1.85], [0.17, 0.12, 0.17]).tone(2);
            }
            s.ellipsoid(Copper, [3.0, 3.95, 2.7], [0.65, 0.4, 0.65]).tone(2);
        }
        Theme::Default => {
            s.cyl(Iron, 1, c, 2.5, 3.35, 3.75).tone(1);
            s.cyl(Banner, 1, c, 2.28, 3.30, 3.90).tone(1);
            s.cube(Gold, [2.7, 3.85, 0.5], [3.3, 3.96, 4.9]).tone(1);
            s.ellipsoid(Iron, [3.0, 3.95, 2.7], [0.65, 0.45, 0.65]).tone(2);
        }
    }
}

/// A young donkey facing +x.
fn foal(s: &mut Scene) {
    for (x, y) in [(1.6, 2.45), (1.6, 3.55), (3.9, 2.45), (3.9, 3.55)] {
        s.rod(Hide, [x, y, 1.9], [x, y, 0.25], 0.26).tone(1);
        s.ellipsoid(Dark, [x + 0.05, y, 0.18], [0.27, 0.24, 0.2]).tone(0);
    }
    s.ellipsoid(Hide, [2.75, 3.0, 2.35], [1.75, 0.95, 0.9]).tone(2);
    s.rod(Hide, [4.0, 3.0, 2.7], [4.6, 3.0, 3.6], 0.45).tone(2);
    s.rod(Dark, [3.85, 3.0, 3.1], [4.45, 3.0, 4.0], 0.17).tone(1);
    s.ellipsoid(Hide, [5.05, 3.0, 3.6], [0.75, 0.48, 0.48]).tone(2);
    s.ellipsoid(Plaster, [5.6, 3.0, 3.45], [0.32, 0.38, 0.34]).tone(0);
    for y in [2.75, 3.25] {
        s.rod(Hide, [4.7, y, 3.95], [4.4, y + (y - 3.0) * 1.6, 5.3], 0.15).tone(1);
    }
    s.rod(Dark, [1.0, 3.0, 2.5], [0.65, 3.0, 1.4], 0.12).tone(1);
}

// ------------------------------------------------------------------ flags

/// A flag at a road junction in `t`, waving in frame `frame` (0..[`FLAG_FRAMES`]); its cloth is
/// [`Mat::Dye`]. The pole stands on the centre of the footprint: a pole with a knob and a square
/// flag; a palm-wood pole with a long pennant in the desert; a tall bamboo pole with a banner hung
/// from a crossbar in the East Asian theme.
pub fn flag(t: Theme, frame: usize) -> Scene {
    // An odd footprint, so the pole stands on cell centres and holds together as voxels.
    let mut s = Scene::new(9, 9, 11, 0).themed(t);
    let (px, py) = (4.5, 4.5);
    let phase = frame as f32 / FLAG_FRAMES as f32 * TAU;
    let base = |s: &mut Scene| {
        for k in 0..4 {
            let a = k as f32 * 1.7 + 0.4;
            s.ellipsoid(Stone, [px + a.cos() * 0.45, py + a.sin() * 0.45, 0.12], [0.32, 0.28, 0.22]).tone((k % 3) as u8);
        }
    };
    match t {
        Theme::Asian => {
            s.frustum(Bamboo, (px, py), 0.0, 9.4, 0.17, 0.12);
            s.rod(Bamboo, [px, py, 9.0], [px + 1.7, py, 9.0], 0.08).tone(1);
            // The banner hangs from the crossbar along the pole; its free edge ripples.
            let (len, top, bottom) = (1.6, 8.9, 3.4);
            let n = 5;
            for k in 0..n {
                let (f0, f1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
                let y = |f: f32| py + 0.22 * (phase + f * 3.0).sin() * f;
                let (x0, x1) = (px + 0.12 + f0 * len, px + 0.12 + f1 * len);
                let c = [(x0 + x1) / 2.0, (y(f0) + y(f1)) / 2.0, (top + bottom) / 2.0];
                s.obox(Dye, c, [x1 - x0, y(f1) - y(f0), 0.0], [(x1 - x0) / 2.0 + 0.04, 0.17, (top - bottom) / 2.0], 0.0);
            }
            s.ellipsoid(Gold, [px, py, 9.5], [0.2, 0.2, 0.25]).tone(1);
            base(&mut s);
        }
        Theme::Desert => {
            s.frustum(PalmWood, (px, py), 0.0, 8.6, 0.2, 0.15);
            s.ellipsoid(Copper, [px, py, 8.8], [0.28, 0.28, 0.3]).tone(2);
            wave(&mut s, (px, py), 3.8, 8.4, |f| 2.3 * (1.0 - 0.9 * f), 0.55, phase);
            base(&mut s);
        }
        Theme::Default => {
            s.frustum(Beam, (px, py), 0.0, 8.6, 0.2, 0.15);
            s.ellipsoid(Gold, [px, py, 8.8], [0.26, 0.26, 0.26]).tone(1);
            wave(&mut s, (px, py), 3.2, 8.4, |_| 2.2, 0.45, phase);
            base(&mut s);
        }
    }
    s
}

/// Cloth flying from the pole at `p` along +x, `len` long, its top edge at `top`, `height(f)` high
/// at `f` (0 at the pole, 1 at the free end), waving across by up to `amp` at `phase`.
fn wave(s: &mut Scene, (px, py): (f32, f32), len: f32, top: f32, height: impl Fn(f32) -> f32, amp: f32, phase: f32) {
    let n = 8;
    let y = |f: f32| py + amp * (phase - f * 4.2).sin() * f;
    // The free end droops a little.
    let drop = |f: f32| 0.3 * f * f;
    for k in 0..n {
        let (f0, f1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
        let fm = (f0 + f1) / 2.0;
        let (x0, x1) = (px + 0.14 + f0 * len, px + 0.14 + f1 * len);
        let h = height(fm);
        let c = [(x0 + x1) / 2.0, (y(f0) + y(f1)) / 2.0, top - drop(fm) - h / 2.0];
        s.obox(Dye, c, [x1 - x0, y(f1) - y(f0), 0.0], [(x1 - x0) / 2.0 + 0.04, 0.17, h / 2.0], 0.0);
    }
}

// ------------------------------------------------------------------ grain fields

/// A grain field in `t` at growth stage `stage` (0..[`FIELD_STAGES`]: sown, sprouting, young, tall,
/// ripe), on an 8 × 8 footprint centred on its node: furrowed soil; in the desert inside a low earth
/// bank with an irrigation channel; in the East Asian theme a flooded paddy of rice.
pub fn field(t: Theme, stage: usize) -> Scene {
    let mut s = Scene::new(8, 8, 5, 0).themed(t);
    let stage = stage.min(FIELD_STAGES - 1);
    if t == Theme::Asian {
        s.ground_rect(Dirt, 1.0, (0.3, 0.3), (7.7, 7.7), true);
        s.ground_rect(Water, 1.3, (0.9, 0.9), (7.1, 7.1), false);
        bank(&mut s, 0.5, 7.5, 0.3);
        for (i, y) in [1.6, 2.8, 4.0, 5.2, 6.4].into_iter().enumerate() {
            for (j, x) in [1.6, 2.8, 4.0, 5.2, 6.4].into_iter().enumerate() {
                let seed = (i * 7 + j) as i32;
                rice(&mut s, [x + (rnd(seed, 0, 31) - 0.5) * 0.3, y + (rnd(seed, 1, 31) - 0.5) * 0.3], stage, seed);
            }
        }
        return s;
    }
    let desert = t == Theme::Desert;
    s.ground_rect(Dirt, 0.9, (0.4, 0.4), (7.6, 7.6), true);
    let rows: Vec<f32> = if desert { vec![2.2, 3.4, 4.6, 5.8] } else { vec![1.3, 2.6, 3.9, 5.2, 6.5] };
    for &y in &rows {
        s.ground_rect(Dirt, 0.0, (0.8, y + 0.35), (7.2, y + 0.65), false);
    }
    if desert {
        bank(&mut s, 0.4, 7.6, 0.35);
        s.ground_rect(Water, 1.4, (0.9, 0.9), (7.1, 1.4), false);
    }
    for (i, &y) in rows.iter().enumerate() {
        let mut x = 1.1;
        let mut k = 0;
        while x < 7.0 {
            let seed = (i * 13) as i32 + k;
            grain(&mut s, [x + (rnd(seed, 0, 37) - 0.5) * 0.35, y + (rnd(seed, 1, 37) - 0.5) * 0.25], stage, seed);
            x += 0.95;
            k += 1;
        }
    }
    s
}

/// A low earth bank around `lo..hi` (both axes), `h` high.
fn bank(s: &mut Scene, lo: f32, hi: f32, h: f32) {
    let w = 0.45;
    for (a, b) in [([lo, lo], [hi, lo + w]), ([lo, hi - w], [hi, hi]), ([lo, lo], [lo + w, hi]), ([hi - w, lo], [hi, hi])] {
        s.rounded(Dirt, [a[0], a[1], 0.0], [b[0], b[1], h], 0.15).tone(1);
    }
}

/// One clump of grain at `p` at `stage`: a tuft (so it holds together as voxels) with stalks.
fn grain(s: &mut Scene, p: [f32; 2], stage: usize, seed: i32) {
    let lean = |k: i32| [(rnd(seed, 10 + k, 41) - 0.5) * 0.7, (rnd(seed, 20 + k, 41) - 0.5) * 0.5];
    match stage {
        0 => {}
        1 => {
            s.ellipsoid(Leaves, [p[0], p[1], 0.2], [0.28, 0.24, 0.3]).tone(3);
        }
        2 => {
            s.ellipsoid(Leaves, [p[0], p[1], 0.45], [0.42, 0.36, 0.6]).tone(3);
            for k in 0..2 {
                let l = lean(k);
                s.rod(Leaves, [p[0], p[1], 0.3], [p[0] + l[0], p[1] + l[1], 1.2], 0.08).tone(4);
            }
        }
        _ if stage == FIELD_STAGES - 1 && s.theme == Theme::Default => {
            s.wheat_clump(p[0], p[1], 2.3 + 0.65 * rnd(seed, 30, 41));
        }
        _ => {
            let ripe = stage == FIELD_STAGES - 1;
            let (mat, body, stalk, head) = if ripe { (Grain, 1, 2, 2) } else { (Leaves, 2, 3, 4) };
            let h = if ripe { 2.4 } else { 2.0 };
            s.ellipsoid(mat, [p[0], p[1], h * 0.45], [0.5, 0.42, h * 0.48]).tone(body);
            for k in 0..3 {
                let l = lean(k);
                let tip = [p[0] + l[0], p[1] + l[1], h + rnd(seed, 30 + k, 41) * 0.3];
                s.rod(mat, [p[0], p[1], 0.4], tip, 0.07).tone(stalk);
                // Ripe ears nod over.
                let nod = if ripe { [l[0] * 0.5 + 0.15, l[1] * 0.5, -0.2] } else { [0.0, 0.0, 0.0] };
                s.ellipsoid(mat, add(tip, nod, 1.0), [0.15, 0.15, 0.3]).tone(head);
            }
        }
    }
}

/// One hill of rice at `p` at `stage`, standing in water: blades fanning out of a tuft, golden and
/// nodding when ripe.
fn rice(s: &mut Scene, p: [f32; 2], stage: usize, seed: i32) {
    if stage == 0 {
        return;
    }
    let ripe = stage == FIELD_STAGES - 1;
    let mat = if ripe { Grain } else { Leaves };
    let h = [0.0, 0.6, 1.1, 1.8, 2.0][stage];
    s.ellipsoid(mat, [p[0], p[1], h * 0.4], [0.32 + 0.05 * stage as f32, 0.3 + 0.05 * stage as f32, h * 0.45]).tone(if ripe { 1 } else { 2 });
    let blades = 2 + stage as i32;
    for k in 0..blades {
        let a = k as f32 / blades as f32 * TAU + rnd(seed, k, 43);
        let spread = 0.25 + 0.1 * stage as f32;
        let tip = [p[0] + a.cos() * spread, p[1] + a.sin() * spread, h];
        s.rod(mat, [p[0], p[1], 0.1], tip, 0.06).tone(if ripe { 2 } else { 3 });
        if ripe {
            s.ellipsoid(Grain, [tip[0] + a.cos() * 0.25, tip[1] + a.sin() * 0.25, h - 0.35], [0.16, 0.16, 0.3]).tone(2);
        }
    }
}

// ------------------------------------------------------------------ mill sails

/// Blades of the mill's sails in `t`: four lattice sails; six triangular cloth sails in the desert;
/// four mat sails with bamboo battens in the East Asian theme.
pub fn sail_blades(t: Theme) -> usize {
    match t {
        Theme::Desert => 6,
        _ => 4,
    }
}

/// The mill's sails alone in `t`, turned to frame `frame` (0..[`SAIL_FRAMES`]) of one blade's
/// turn. The scene is the mill's footprint grown by [`SAIL_PAD`] on every side, centred on the
/// same point, so the sprite lays over the mill's; the blades turn about
/// [`crate::catalog::MILL_HUB`] in the plane just in front of the hub stub.
pub fn sails(t: Theme, frame: usize) -> Scene {
    // Builder coordinates are the mill's (its yard margin is 2): MILL_HUB less the margin.
    let mut s = Scene::new(18, 18, 27, 2 + SAIL_PAD).themed(t);
    let [hx, hy, hz] = crate::catalog::MILL_HUB;
    let (hx, hy) = (hx - 2.0, hy - 2.0);
    let ys = hy + 0.5;
    let n = sail_blades(t);
    let r = SAIL_RADIUS;
    let turn = frame as f32 / SAIL_FRAMES as f32 * TAU / n as f32;
    for b in 0..n {
        let th = turn + b as f32 / n as f32 * TAU + 0.35;
        let (sn, c) = th.sin_cos();
        // `along` the blade from the hub, `across` it toward the trailing side, `dy` toward the viewer.
        let at = |along: f32, across: f32, dy: f32| -> V3 { [hx + along * c - across * sn, ys + dy, hz + along * sn + across * c] };
        match t {
            Theme::Desert => {
                s.bar(PalmWood, at(0.0, 0.0, 0.0), at(r * 0.97, 0.0, 0.0), 0.3, 0.32).tone(1);
                // A triangle of cloth from the spar to a point tied back toward the next spar.
                let apex = at(r * 0.2, 0.0, -0.05);
                let (b0, b1) = (at(r * 0.92, 0.0, -0.05), {
                    let a = th + 0.62;
                    [hx + r * 0.7 * a.cos(), ys - 0.05, hz + r * 0.7 * a.sin()]
                });
                let fan = 7;
                for k in 0..fan {
                    let f = k as f32 / (fan - 1) as f32;
                    let p = [b0[0] + (b1[0] - b0[0]) * f, b0[1], b0[2] + (b1[2] - b0[2]) * f];
                    s.bar(Canvas, apex, p, 0.16, 1.25).tone(1 + (k % 2) as u8);
                }
                // The rope from this spar's tip to the next one's.
                let a2 = th + TAU / n as f32;
                let next = [hx + r * 0.97 * a2.cos(), ys + 0.1, hz + r * 0.97 * a2.sin()];
                s.rod(Beam, at(r * 0.97, 0.0, 0.1), next, 0.07).tone(0);
            }
            Theme::Asian => {
                s.bar(Bamboo, at(0.0, 0.0, 0.0), at(r, 0.0, 0.0), 0.34, 0.36).tone(1);
                let (q0, q1) = (0.05 * r, 0.26 * r);
                s.bar(Thatch, at(0.2 * r, (q0 + q1) / 2.0, -0.05), at(r, (q0 + q1) / 2.0, -0.05), 0.18, q1 - q0).tone(1);
                for j in 0..7 {
                    let a = 0.2 * r + (0.8 * r) * j as f32 / 6.0;
                    s.bar(Bamboo, at(a, q0, 0.12), at(a, q1 + 0.15, 0.12), 0.2, 0.16).tone(2);
                }
                s.bar(Bamboo, at(0.2 * r, q1, 0.12), at(r, q1, 0.12), 0.2, 0.14).tone(0);
            }
            Theme::Default => {
                s.bar(Beam, at(0.0, 0.0, 0.0), at(r, 0.0, 0.0), 0.34, 0.4).tone(1);
                let (q0, q1) = (0.035 * r, 0.24 * r);
                s.bar(Canvas, at(0.22 * r, (q0 + q1) / 2.0, -0.05), at(r, (q0 + q1) / 2.0, -0.05), 0.16, q1 - q0).tone(2);
                for j in 0..7 {
                    let a = 0.22 * r + (0.78 * r) * j as f32 / 6.0;
                    s.bar(Beam, at(a, q0, 0.1), at(a, q1, 0.1), 0.22, 0.13).tone(0);
                }
                for q in [0.13 * r, q1] {
                    s.bar(Beam, at(0.22 * r, q, 0.1), at(r, q, 0.1), 0.22, 0.12).tone(0);
                }
            }
        }
    }
    let cap = if t == Theme::Desert { Copper } else { Beam };
    s.cyl(cap, 1, (hx, hz), 0.8, hy - 0.2, hy + 0.9).tone(1);
    s.cyl(cap, 1, (hx, hz), 0.4, hy + 0.85, hy + 1.1).tone(0);
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::{voxelize, Field};

    #[test]
    fn every_ware_fits_its_box_and_has_something() {
        for t in Theme::ALL {
            for (i, name) in WARES.iter().enumerate() {
                let sc = ware(t, i);
                assert!(voxelize(&sc, 1).count() > 4, "{name} ({t:?}) is nearly empty");
                for p in sc.prims.iter().filter(|p| p.mat.is_some()) {
                    let (lo, hi) = p.sdf.aabb();
                    assert!((0..3).all(|k| lo[k] >= -0.3 && hi[k] <= WARE_BOX as f32 + 0.3), "{name} ({t:?}): {:?} sticks out", p.sdf);
                }
            }
        }
    }

    #[test]
    fn flags_fields_and_sails_have_something() {
        for t in Theme::ALL {
            for f in 0..FLAG_FRAMES {
                let sc = flag(t, f);
                assert!(sc.prims.iter().any(|p| p.mat == Some(Mat::Dye)), "{t:?} flag has no cloth");
                assert!(voxelize(&sc, 1).count() > 8, "{t:?} flag frame {f}");
            }
            for k in 1..FIELD_STAGES {
                assert!(voxelize(&field(t, k), 1).count() >= voxelize(&field(t, k - 1), 1).count(), "{t:?} field stage {k} shrinks");
            }
            assert!(field(t, 0).ground.len() > 1, "{t:?}: a sown field shows its soil");
            for f in [0, SAIL_FRAMES / 2] {
                let sc = sails(t, f);
                // The cap sits on the hub, in the grown footprint.
                let [x, y, z] = crate::catalog::MILL_HUB;
                let p = (SAIL_PAD) as f32;
                assert!(Field::new(&sc).mat_at([x + p, y + p + 0.3, z]).is_some(), "{t:?}: no cap on the hub");
                for q in sc.prims.iter().filter(|q| q.mat.is_some()) {
                    let (lo, hi) = q.sdf.aabb();
                    assert!(lo[0] >= -0.5 && lo[1] >= -0.5 && hi[0] <= sc.w as f32 + 0.5 && hi[2] <= sc.h as f32 + 0.5, "{t:?}: a sail leaves the box: {:?}", q.sdf);
                }
            }
        }
    }
}
