//! Wares carried along the roads, modelled at [`WARE_DETAIL`] times normal scale for pixel art.

use crate::Mat::{self, *};
use crate::hash;
use crate::shape::Scene;
use std::f32::consts::TAU;

/// Ware scenes are modelled this many units to one unit of the normal grid.
pub const WARE_DETAIL: f32 = 3.0;
/// Footprint and height of a ware scene, in detail units.
const WARE_BOX: i32 = 6;

/// The wares by name, in the order of the game's wares.
pub const WARES: [&str; 20] = [
    "Log", "Plank", "Stone", "Tools", "Grain", "Flour", "Water", "Bread", "Fish", "Meat", "Pig",
    "Beer", "Coal", "IronOre", "Iron", "Gold", "Coin", "Sword", "Shield", "Donkey",
];

/// 0..1 from a hash, for jitter.
fn rnd(i: i32, k: i32, seed: u32) -> f32 {
    (hash(i, k, 3, seed) % 1000) as f32 / 1000.0
}

/// Ware number `i` ([`WARES`]) in detail units ([`WARE_DETAIL`]), lying on a
/// footprint whose centre the game sets where the ware goes.
pub fn ware(i: usize) -> Scene {
    let mut s = Scene::new(WARE_BOX, WARE_BOX, WARE_BOX);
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
    s.cyl(Bark, 1, (3.0, 1.25), 1.2, 0.4, 5.5);
    s.cyl(LogEnd, 1, (3.0, 1.25), 1.0, 5.3, 5.53).tone(1);
    s.cyl(LogEnd, 1, (3.0, 1.25), 0.5, 5.4, 5.56).tone(0);
    s.rod(Bark, [3.2, 2.4, 2.1], [3.9, 1.9, 2.9], 0.28);
    s.cyl(LogEnd, 1, (3.0, 1.25), 1.0, 0.37, 0.6).tone(1);
}

/// Three boards stacked crosswise of each other, their end grain showing.
fn planks(s: &mut Scene) {
    for (k, (dx, z)) in [(0.0, 0.0), (0.3, 0.55), (-0.2, 1.1)]
        .into_iter()
        .enumerate()
    {
        let (x0, x1) = (1.5 + dx, 4.5 + dx);
        s.rounded(Plank, [x0, 0.4, z], [x1, 5.5, z + 0.5], 0.08)
            .tone([1, 2, 3][k]);
        s.cube(
            LogEnd,
            [x0 + 0.1, 5.42, z + 0.05],
            [x1 - 0.1, 5.56, z + 0.45],
        )
        .tone(1);
    }
}

/// A dressed block with a smaller one on it.
fn stone(s: &mut Scene) {
    s.rounded(Stone, [0.9, 1.1, 0.0], [5.1, 4.9, 2.5], 0.45)
        .tone(2);
    s.rounded(Stone, [1.7, 1.8, 2.3], [3.9, 3.9, 3.9], 0.35)
        .tone(3);
}

/// A tool chest with a hammer and a saw sticking out.
fn tools(s: &mut Scene) {
    s.rounded(Plank, [0.9, 1.6, 0.0], [5.1, 4.4, 1.5], 0.1)
        .tone(1);
    s.cube(Plank, [0.8, 1.5, 1.25], [5.2, 4.5, 1.55]).tone(2);
    s.rod(Beam, [1.4, 2.4, 1.4], [3.6, 3.4, 3.4], 0.2).tone(2);
    s.rounded(Iron, [3.0, 2.9, 3.1], [4.4, 3.9, 3.9], 0.12)
        .tone(2);
    s.obox(
        Iron,
        [3.6, 2.4, 2.4],
        [1.0, -0.4, 0.7],
        [1.2, 0.07, 0.45],
        0.0,
    )
    .tone(3);
    s.rod(Beam, [2.5, 2.8, 1.6], [2.8, 2.6, 2.3], 0.22).tone(1);
}

/// A sheaf of grain tied in the middle, its ears fanning out on top.
fn sheaf(s: &mut Scene) {
    s.frustum(Grain, (3.0, 3.0), 0.0, 2.4, 1.15, 0.75).tone(1);
    s.ellipsoid(Grain, [3.0, 3.0, 3.5], [1.25, 1.25, 1.0])
        .tone(1);
    for k in 0..9 {
        let a = k as f32 / 9.0 * TAU + rnd(k, 0, 5) * 0.4;
        let tip = [
            3.0 + a.cos() * 1.7,
            3.0 + a.sin() * 1.7,
            3.8 + rnd(k, 1, 5) * 0.7,
        ];
        s.rod(Grain, [3.0, 3.0, 2.4], tip, 0.22).tone(2);
        s.ellipsoid(Grain, tip, [0.38, 0.38, 0.5]).tone(2);
    }
    s.cyl(Thatch, 2, (3.0, 3.0), 0.88, 1.6, 2.05).tone(0);
}

/// A sack of flour tied at the neck.
fn flour(s: &mut Scene) {
    s.rounded(Paper, [1.3, 1.5, 0.0], [4.7, 4.5, 1.6], 0.8)
        .tone(2);
    s.ellipsoid(Paper, [3.0, 3.0, 1.9], [1.75, 1.55, 1.55])
        .tone(2);
    s.ellipsoid(Paper, [3.0, 3.0, 3.75], [0.6, 0.6, 0.55])
        .tone(1);
    s.cyl(Bark, 2, (3.0, 3.0), 0.45, 3.2, 3.45).tone(0);
    s.ellipsoid(Paper, [3.0, 4.45, 1.7], [0.8, 0.12, 0.6])
        .tone(0);
}

/// Water in an iron-banded bucket.
fn water(s: &mut Scene) {
    let c = (3.0, 3.0);
    let r = |z: f32| 1.45 + 0.4 * z / 3.0;
    s.frustum(Plank, c, 0.0, 3.0, r(0.0), r(3.0)).tone(1);
    s.carve_cyl(c, r(3.0) - 0.25, 2.3, 3.2);
    s.cyl(Water, 2, c, r(2.4), 2.2, 2.5).tone(2);
    for z in [0.45, 2.35] {
        s.frustum(Iron, c, z, z + 0.3, r(z) + 0.07, r(z + 0.3) + 0.07)
            .tone(0);
    }
    s.rod(Iron, [1.2, 3.0, 2.9], [3.0, 3.0, 4.6], 0.1).tone(1);
    s.rod(Iron, [3.0, 3.0, 4.6], [4.8, 3.0, 2.9], 0.1).tone(1);
}

/// A long and a round loaf, scored.
fn bread(s: &mut Scene) {
    s.ellipsoid(Copper, [2.4, 3.0, 1.05], [1.45, 2.4, 1.05])
        .tone(2);
    for y in [2.0, 3.0, 4.0] {
        s.rod(Copper, [1.6, y - 0.3, 1.95], [3.1, y + 0.3, 1.95], 0.13)
            .tone(0);
    }
    s.ellipsoid(Copper, [4.4, 1.9, 1.0], [1.15, 1.15, 0.95])
        .tone(1);
    s.rod(Copper, [3.9, 1.9, 1.88], [4.9, 1.9, 1.88], 0.12)
        .tone(0);
}

/// Two fish, one across the other.
fn fish(s: &mut Scene) {
    let one = |s: &mut Scene, along_x: bool, (u0, v): (f32, f32), z: f32| {
        // u runs head to tail along the fish, v across it.
        let p = |u: f32, w: f32, zz: f32| {
            if along_x {
                [u, v + w, zz]
            } else {
                [v + w, u, zz]
            }
        };
        let r = |a: f32, b: f32, c: f32| if along_x { [a, b, c] } else { [b, a, c] };
        s.ellipsoid(Iron, p(u0, 0.0, z), r(2.0, 0.6, 0.55)).tone(3);
        s.ellipsoid(Iron, p(u0, -0.1, z + 0.2), r(1.8, 0.4, 0.35))
            .tone(1);
        s.bar(
            Iron,
            p(u0 - 1.8, 0.0, z),
            p(u0 - 2.5, 0.0, z + 0.45),
            0.12,
            0.5,
        )
        .tone(1);
        s.bar(
            Iron,
            p(u0 - 1.8, 0.0, z),
            p(u0 - 2.5, 0.0, z - 0.35),
            0.12,
            0.5,
        )
        .tone(1);
        s.ellipsoid(Dark, p(u0 + 1.55, 0.45, z + 0.15), [0.13, 0.13, 0.13])
            .tone(0);
    };
    one(s, true, (3.2, 2.0), 0.55);
    one(s, false, (3.0, 3.6), 1.15);
}

/// A cured ham, its cut face and bone showing.
fn meat(s: &mut Scene) {
    s.ellipsoid(Ore, [3.0, 3.0, 1.4], [1.9, 1.55, 1.4]).tone(1);
    s.ellipsoid(Ore, [1.5, 3.0, 1.2], [1.0, 1.0, 0.95]).tone(1);
    s.ellipsoid(Pig, [4.75, 3.0, 1.4], [0.22, 1.3, 1.2]).tone(1);
    s.ellipsoid(Lacquer, [4.85, 3.0, 1.35], [0.2, 0.95, 0.85])
        .tone(3);
    s.rod(Plaster, [1.4, 3.0, 1.3], [0.45, 3.0, 1.65], 0.28)
        .tone(2);
    s.ellipsoid(Plaster, [0.45, 3.0, 1.7], [0.42, 0.42, 0.42])
        .tone(2);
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
        s.ellipsoid(
            Dark,
            [5.5, y + if y < 3.0 { 0.15 } else { -0.15 }, 2.45],
            [0.1, 0.1, 0.1],
        )
        .tone(0);
    }
    s.rod(Pig, [0.95, 3.0, 2.3], [0.55, 3.0, 2.8], 0.12).tone(0);
}

/// Beer in an iron-banded barrel.
fn beer(s: &mut Scene) {
    let c = (3.0, 3.0);
    s.frustum(Plank, c, 0.0, 1.8, 1.5, 1.85).tone(1);
    s.frustum(Plank, c, 1.8, 3.6, 1.85, 1.5).tone(1);
    for (z, r) in [(0.35, 1.62), (1.65, 1.9), (2.95, 1.62)] {
        s.cyl(Iron, 2, c, r, z, z + 0.25).tone(0);
    }
    s.cyl(Plank, 2, c, 1.35, 3.5, 3.62).tone(3);
    s.cyl(Beam, 2, c, 0.25, 3.5, 3.75).tone(0);
    s.rod(Beam, [3.0, 4.6, 0.8], [3.0, 5.3, 0.8], 0.16).tone(1);
}

/// Coal heaped in a basket.
fn coal(s: &mut Scene) {
    let c = (3.0, 3.0);
    s.frustum(Thatch, c, 0.0, 1.7, 1.8, 2.25).tone(1);
    s.cyl(Thatch, 2, c, 2.3, 1.5, 1.8).tone(0);
    s.carve_cyl(c, 2.0, 1.0, 1.9);
    for k in 0..9 {
        let a = k as f32 * 2.4;
        let d = if k == 0 {
            0.0
        } else {
            0.7 + 0.6 * rnd(k, 0, 21)
        };
        let r = 0.55 + 0.25 * rnd(k, 1, 21);
        let z = 1.6 + (1.0 - d / 1.4).max(0.0) * 1.0;
        s.ellipsoid(
            Dark,
            [3.0 + a.cos() * d, 3.0 + a.sin() * d, z],
            [r * 1.1, r, r * 0.85],
        )
        .tone((k % 2) as u8);
    }
}

/// A heap of lumps of `mat` (ore, gold nuggets) with a little rock among them; `seed` varies it.
fn lumps(s: &mut Scene, mat: Mat, seed: u32) {
    for k in 0..8 {
        let a = k as f32 * 2.2 + seed as f32;
        let d = if k == 0 {
            0.0
        } else {
            1.0 + 0.7 * rnd(k, 0, seed)
        };
        let r = if mat == Gold {
            0.55 + 0.3 * rnd(k, 1, seed)
        } else {
            0.8 + 0.35 * rnd(k, 1, seed)
        };
        let z = r * 0.7 + if k == 0 { 0.9 } else { 0.0 };
        let m = if k % 4 == 3 { Rock } else { mat };
        s.ellipsoid(
            m,
            [3.0 + a.cos() * d, 3.0 + a.sin() * d, z],
            [r * 1.15, r, r * 0.85],
        )
        .tone(1 + (k % 2) as u8);
    }
}

/// Two bars of iron with a third across them.
fn ingots(s: &mut Scene) {
    s.rounded(Iron, [1.0, 1.2, 0.0], [5.0, 2.7, 1.0], 0.18)
        .tone(2);
    s.rounded(Iron, [1.0, 3.3, 0.0], [5.0, 4.8, 1.0], 0.18)
        .tone(2);
    s.rounded(Iron, [2.25, 0.9, 1.0], [3.75, 5.1, 2.0], 0.18)
        .tone(3);
}

/// Stacks of gold coins.
fn coins(s: &mut Scene) {
    for (k, ((x, y), n)) in [((2.0, 2.2), 6), ((3.9, 2.4), 4), ((2.9, 4.0), 8)]
        .into_iter()
        .enumerate()
    {
        for i in 0..n {
            let z = i as f32 * 0.3;
            let j = (rnd(i, k as i32, 4) - 0.5) * 0.15;
            s.cyl(Gold, 2, (x + j, y), 0.9, z, z + 0.27).tone(1);
            s.cyl(Gold, 2, (x + j, y), 0.75, z + 0.24, z + 0.3).tone(0);
        }
    }
    s.obox(
        Gold,
        [4.3, 4.2, 0.8],
        [1.0, 0.2, 0.6],
        [0.12, 0.85, 0.85],
        0.0,
    )
    .tone(1);
}

/// A straight sword with a cross guard.
fn sword(s: &mut Scene) {
    let n = 6;
    let blade_x = 2.6;
    for k in 0..n {
        let (y0, y1) = (
            0.3 + 3.6 * k as f32 / n as f32,
            0.3 + 3.6 * (k + 1) as f32 / n as f32,
        );
        let w = if k == 0 { 0.35 } else { 0.6 };
        s.bar(Iron, [blade_x, y0, 0.5], [blade_x, y1, 0.5], w, 0.22)
            .tone(3);
        s.bar(
            Iron,
            [blade_x + 0.1, y0, 0.62],
            [blade_x + 0.1, y1, 0.62],
            w * 0.35,
            0.05,
        )
        .tone(2);
    }
    s.rounded(Gold, [1.6, 3.85, 0.3], [3.6, 4.2, 0.75], 0.1)
        .tone(1);
    s.rod(Beam, [2.6, 4.2, 0.5], [2.6, 5.2, 0.5], 0.24).tone(1);
    s.ellipsoid(Gold, [2.6, 5.35, 0.5], [0.3, 0.3, 0.3]).tone(1);
}

/// A round red shield with an iron rim and boss.
fn shield(s: &mut Scene) {
    let c = (3.0, 2.7);
    s.cyl(Iron, 1, c, 2.5, 3.35, 3.75).tone(1);
    s.cyl(Banner, 1, c, 2.28, 3.30, 3.90).tone(1);
    s.cube(Gold, [2.7, 3.85, 0.5], [3.3, 3.96, 4.9]).tone(1);
    s.ellipsoid(Iron, [3.0, 3.95, 2.7], [0.65, 0.45, 0.65])
        .tone(2);
}

/// A young donkey facing +x.
fn foal(s: &mut Scene) {
    for (x, y) in [(1.6, 2.45), (1.6, 3.55), (3.9, 2.45), (3.9, 3.55)] {
        s.rod(Hide, [x, y, 1.9], [x, y, 0.25], 0.26).tone(1);
        s.ellipsoid(Dark, [x + 0.05, y, 0.18], [0.27, 0.24, 0.2])
            .tone(0);
    }
    s.ellipsoid(Hide, [2.75, 3.0, 2.35], [1.75, 0.95, 0.9])
        .tone(2);
    s.rod(Hide, [4.0, 3.0, 2.7], [4.6, 3.0, 3.6], 0.45).tone(2);
    s.rod(Dark, [3.85, 3.0, 3.1], [4.45, 3.0, 4.0], 0.17)
        .tone(1);
    s.ellipsoid(Hide, [5.05, 3.0, 3.6], [0.75, 0.48, 0.48])
        .tone(2);
    s.ellipsoid(Plaster, [5.6, 3.0, 3.45], [0.32, 0.38, 0.34])
        .tone(0);
    for y in [2.75, 3.25] {
        s.rod(Hide, [4.7, y, 3.95], [4.4, y + (y - 3.0) * 1.6, 5.3], 0.15)
            .tone(1);
    }
    s.rod(Dark, [1.0, 3.0, 2.5], [0.65, 3.0, 1.4], 0.12).tone(1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::voxelize;

    #[test]
    fn every_ware_fits_its_box_and_has_something() {
        for (i, name) in WARES.iter().enumerate() {
            let sc = ware(i);
            assert!(voxelize(&sc, 3).count() > 4, "{name} is nearly empty");
            for p in sc.prims.iter().filter(|p| p.mat.is_some()) {
                let (lo, hi) = p.sdf.aabb();
                assert!(
                    (0..3).all(|k| lo[k] >= -0.3 && hi[k] <= WARE_BOX as f32 + 0.3),
                    "{name}: {:?} sticks out",
                    p.sdf
                );
            }
        }
    }
}
