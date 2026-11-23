//! The models, each a few lines of kit calls. Grid sizes set the scale: a small building stands on a
//! 16 × 16 footprint, a medium one on 18 × 18, the headquarters on 24 × 24; a person is 8 voxels tall.

use crate::kit::*;
use crate::{hash, Mat, Model};
use Mat::*;

/// Every model by name, for the contact sheet.
pub fn all() -> Vec<(String, Model)> {
    let mut v = vec![
        ("woodcutter".to_owned(), woodcutter()),
        ("sawmill".to_owned(), sawmill()),
        ("headquarters".to_owned(), headquarters()),
    ];
    for s in 0..3 {
        v.push((format!("tree {s}"), leafy_tree(s)));
    }
    for s in 0..2 {
        v.push((format!("pine {s}"), pine_tree(s)));
    }
    for f in 0..4 {
        v.push((format!("walk {f}"), person(f)));
    }
    v
}

pub fn woodcutter() -> Model {
    let mut m = Model::new(16, 16, 16);
    let (a, b) = ((2, 2), (11, 10));
    fill(&mut m, (1, 1, 0), (12, 11, 1), Stone, Pat::Masonry);
    walls(&mut m, a, b, 1, 7, Plank, Pat::Boards);
    corner_posts(&mut m, a, b, 1, 7);
    door(&mut m, Side::PosX, 10, 5, 1, 2, 4);
    window(&mut m, Side::PosY, 9, 5, 3, 2, 2);
    gable_roof(&mut m, a, b, 7, true, 1, Shingle, (Plank, Pat::Boards));
    chimney(&mut m, 4, 3, 1, 13);
    // The yard: a pile of logs and the chopping block.
    log_pile(&mut m, (3, 12, 0), 7, true, 3);
    chopping_block(&mut m, (13, 11));
    m
}

pub fn sawmill() -> Model {
    let mut m = Model::new(18, 18, 18);
    // The workshop at the back, gable towards the left.
    let (a, b) = ((1, 1), (9, 8));
    fill(&mut m, (1, 1, 0), (9, 8, 1), Stone, Pat::Masonry);
    walls(&mut m, a, b, 1, 6, Plank, Pat::Battens);
    corner_posts(&mut m, a, b, 1, 6);
    window(&mut m, Side::PosX, 8, 3, 3, 2, 2);
    door(&mut m, Side::PosY, 7, 3, 1, 2, 4);
    gable_roof(&mut m, a, b, 6, false, 1, Shingle, (Plank, Pat::Battens));
    // Logs waiting behind the yard.
    log_pile(&mut m, (11, 1, 0), 6, true, 3);
    // The saw bench in the yard: legs, a top, a log feeding into the big blade.
    for (x, y) in [(4, 11), (4, 13), (15, 11), (15, 13)] {
        put(&mut m, x, y, 0, Beam, Pat::Noise);
    }
    fill(&mut m, (4, 11, 1), (16, 14, 2), Beam, Pat::Battens);
    log(&mut m, (4, 12, 2), 6, true);
    // Axle post behind the blade.
    for z in 0..4 {
        put(&mut m, 10, 10, z, Beam, Pat::Flat(1));
    }
    for y in 10..12 {
        m.set(10, y, 3, Dark.idx(0));
    }
    saw_blade(&mut m, 10.5, 12, 4.0, 3.9);
    // Fresh planks and sawdust at the front.
    plank_stack(&mut m, (12, 15, 0), (5, 2), 2);
    for (x, y) in [(9, 15), (10, 15), (9, 16), (8, 15)] {
        put(&mut m, x, y, 0, LogEnd, Pat::Noise);
    }
    m
}

pub fn headquarters() -> Model {
    let mut m = Model::new(24, 24, 30);
    // Courtyard and a curtain wall two voxels thick with battlements.
    fill(&mut m, (3, 3, 0), (21, 21, 1), Dirt, Pat::Noise);
    walls(&mut m, (2, 2), (22, 22), 0, 7, Stone, Pat::Masonry);
    walls(&mut m, (3, 3), (21, 21), 0, 7, Stone, Pat::Masonry);
    battlements(&mut m, (2, 2), (22, 22), 7, Stone);
    // The gate faces the flag (lower right).
    door(&mut m, Side::PosX, 21, 10, 0, 4, 5);
    // The keep: stone ground floor, a half-timbered upper floor, a red roof and the banner.
    let (a, b) = ((7, 7), (17, 17));
    fill(&mut m, (7, 7, 0), (17, 17, 12), Stone, Pat::Masonry);
    half_timber(&mut m, a, b, 12, 18);
    for (at, z) in [(9, 7), (13, 7), (9, 13), (13, 13)] {
        window(&mut m, Side::PosX, 16, at, z + 1, 2, 2);
        window(&mut m, Side::PosY, 16, at, z + 1, 2, 2);
    }
    gable_roof(&mut m, a, b, 18, true, 1, Tile, (Plaster, Pat::Noise));
    chimney(&mut m, 9, 9, 18, 24);
    banner(&mut m, (12, 12, 24), 4, (3, 2));
    // Round towers on the corners with pointed roofs.
    for (cx, cy) in [(3.5, 3.5), (3.5, 20.5), (20.5, 3.5), (20.5, 20.5)] {
        cylinder(&mut m, (cx, cy), 3.0, 0, 11, Stone, Pat::Masonry);
        cylinder(&mut m, (cx, cy), 3.4, 11, 12, Beam, Pat::Noise);
        cone_roof(&mut m, (cx, cy), 3.4, 12, Tile);
    }
    // Arrow slits in the front tower.
    for z in 6..8 {
        m.set(23, 20, z, Dark.idx(0));
        m.set(20, 23, z, Dark.idx(0));
    }
    m
}

/// A broadleaf tree: a trunk and a crown of overlapping leaf blobs, lighter on top.
pub fn leafy_tree(seed: u32) -> Model {
    let mut m = Model::new(7, 7, 14);
    let r = |i: i32| (hash(i, 0, 0, seed) % 1000) as f32 / 1000.0;
    let trunk = 4 + (seed % 2) as i32;
    for z in 0..trunk + 2 {
        put(&mut m, 3, 3, z, Bark, Pat::Noise);
    }
    let top = trunk as f32 + 3.2;
    let blobs = [
        (3.5, 3.5, top, 2.9),
        (3.5 + (r(1) - 0.5) * 1.6, 3.5 + (r(2) - 0.5) * 1.6, top - 1.2, 2.3),
        (3.5 + (r(3) - 0.5) * 1.2, 3.5 + (r(4) - 0.5) * 1.2, top + 1.6, 2.0),
    ];
    for z in 0..m.h {
        for y in 0..m.d {
            for x in 0..m.w {
                let p = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
                let mut best = f32::MAX;
                for &(cx, cy, cz, rad) in &blobs {
                    let d = ((p.0 - cx).powi(2) + (p.1 - cy).powi(2) + ((p.2 - cz) * 1.1).powi(2)).sqrt() - rad;
                    best = best.min(d);
                }
                if best > 0.0 {
                    continue;
                }
                let h = hash(x, y, z, seed + 77);
                // A ragged surface: a few holes in the outer layer.
                if best > -0.8 && h.is_multiple_of(6) {
                    continue;
                }
                let lift = ((p.2 - top) / 1.6).round() as i32 + 2 + (h % 3) as i32 - 1;
                m.set(x, y, z, Leaves.idx(lift.clamp(0, 4) as usize));
            }
        }
    }
    m
}

/// A pine: a short trunk under four stacked skirts of needles.
pub fn pine_tree(seed: u32) -> Model {
    let mut m = Model::new(7, 7, 17);
    for z in 0..3 {
        put(&mut m, 3, 3, z, Bark, Pat::Noise);
    }
    let shrink = (seed % 3) as f32 * 0.15;
    for tier in 0..4 {
        let base = 2 + tier * 3;
        let rb = 3.3 - tier as f32 * 0.6 - shrink;
        for k in 0..4 {
            let rk = rb * (1.0 - k as f32 / 4.0) + 0.45;
            let z = base + k;
            for y in 0..7 {
                for x in 0..7 {
                    let (dx, dy) = (x as f32 + 0.5 - 3.5, y as f32 + 0.5 - 3.5);
                    if dx * dx + dy * dy <= rk * rk {
                        let s = (k as usize / 2) + (hash(x, y, z, seed) % 2) as usize + (tier as usize / 2);
                        m.set(x, y, z, Pine.idx(s));
                    }
                }
            }
        }
    }
    m.set(3, 3, 14, Pine.idx(3));
    m.set(3, 3, 15, Pine.idx(3));
    m
}

/// A person facing +x (lower right on screen), in walk frame 0..4 (0 and 2 mid-stride, 1 and 3
/// passing). The shirt uses [`Mat::Shirt`] so it can be tinted per trade.
pub fn person(frame: usize) -> Model {
    let mut m = Model::new(4, 4, 8);
    let stride = match frame % 4 {
        0 => 1,
        2 => -1,
        _ => 0,
    };
    // Legs: the left one (y = 1) and the right one (y = 2) swing opposite ways.
    for (y, off) in [(1, stride), (2, -stride)] {
        for x in 1 + off.min(0)..3 + off.max(0) {
            m.set(x, y, 0, Boots.idx(0));
        }
        for x in 1..3 {
            m.set(x, y, 1, Trousers.idx(((x + y) % 2) as usize));
        }
    }
    // Body and the arms, swinging against the legs.
    fill(&mut m, (1, 1, 2), (3, 3, 5), Shirt, Pat::Noise);
    for (y, swing) in [(0, -stride), (3, stride)] {
        for z in 3..5 {
            m.set(1, y, z, Shirt.idx(0));
            m.set(2, y, z, Shirt.idx(1));
        }
        m.set((1 + swing).clamp(0, 3), y, 2, Skin.idx(0));
    }
    // Head with hair on top and at the back.
    fill(&mut m, (1, 1, 5), (3, 3, 7), Skin, Pat::Noise);
    fill(&mut m, (1, 1, 7), (3, 3, 8), Hair, Pat::Noise);
    for z in 5..7 {
        for y in 1..3 {
            m.set(1, y, z, Hair.idx(0));
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_not_empty_and_fit_their_grids() {
        for (name, m) in all() {
            assert!(m.count() > 10, "{name} is nearly empty");
        }
    }

    #[test]
    fn walk_frames_differ() {
        let a = crate::bake::bake(&person(0)).rgba;
        let b = crate::bake::bake(&person(1)).rgba;
        assert_ne!(a, b);
    }
}
