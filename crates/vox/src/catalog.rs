//! The models, each a few lines of kit calls. Grid sizes set the scale: a small building is built on a
//! 16 × 16 footprint, a medium one on 18 × 18, the headquarters on 24 × 24, each then set in a yard a
//! few cells wider all round; a person is 8 voxels tall.

use crate::kit::*;
use crate::{hash, Mat, Model};
use Mat::*;

/// Every model by name, for the contact sheet.
pub fn all() -> Vec<(String, Model)> {
    let mut v: Vec<(String, Model)> = buildings().into_iter().map(|(n, m)| (n.to_owned(), m)).collect();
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

/// Every building by its name (the `snake_case` of the game's building kind).
pub fn buildings() -> Vec<(&'static str, Model)> {
    vec![
        ("headquarters", headquarters()),
        ("storehouse", storehouse()),
        ("woodcutter", woodcutter()),
        ("forester", forester()),
        ("quarry", quarry()),
        ("sawmill", sawmill()),
        ("fisher", fisher()),
        ("hunter", hunter()),
        ("well", well()),
        ("farm", farm()),
        ("mill", mill()),
        ("bakery", bakery()),
        ("pig_farm", pig_farm()),
        ("slaughterhouse", slaughterhouse()),
        ("brewery", brewery()),
        ("donkey_breeder", donkey_breeder()),
        ("coal_mine", coal_mine()),
        ("iron_mine", iron_mine()),
        ("gold_mine", gold_mine()),
        ("granite_mine", granite_mine()),
        ("iron_smelter", iron_smelter()),
        ("toolmaker", toolmaker()),
        ("armory", armory()),
        ("mint", mint()),
    ]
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
    with_yard(m, 2, 1, |m| trodden_path(m, (13, 6), 3, true))
}

/// The model on a footprint grown by `margin`, standing in a yard that fills it; `path` adds the
/// trodden way out (in the grown model's coordinates).
fn with_yard(m: Model, margin: i32, seed: u32, path: impl FnOnce(&mut Model)) -> Model {
    let mut m = m.padded(margin);
    let (w, d) = (m.w, m.d);
    yard(&mut m, (0, 0), (w, d), w.min(d) as f32 * 0.3, seed);
    path(&mut m);
    m
}

pub fn sawmill() -> Model {
    sawmill_turned(0.0)
}

/// The sawmill with its blade at frame `f` of [`crate::models::SAW_FRAMES`].
pub fn sawmill_frame(f: usize) -> Model {
    sawmill_turned(f as f32 / crate::models::SAW_FRAMES as f32 * crate::models::SAW_CYCLE)
}

fn sawmill_turned(turn: f32) -> Model {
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
    saw_blade_turned(&mut m, 10.5, 12, 4.0, 3.9, turn);
    // Fresh planks and sawdust at the front.
    plank_stack(&mut m, (12, 15, 0), (5, 2), 2);
    for (x, y) in [(9, 15), (10, 15), (9, 16), (8, 15)] {
        put(&mut m, x, y, 0, LogEnd, Pat::Noise);
    }
    with_yard(m, 2, 2, |m| trodden_path(m, (4, 11), 3, false))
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
    with_yard(m, 3, 3, |m| trodden_path(m, (25, 13), 4, true))
}

pub fn storehouse() -> Model {
    let mut m = Model::new(18, 18, 16);
    cottage(&mut m, (1, 3), (17, 11), 5, Wall::Timber, Tile, true);
    door(&mut m, Side::PosY, 10, 4, 1, 3, 4);
    door(&mut m, Side::PosY, 10, 11, 1, 3, 4);
    window(&mut m, Side::PosX, 16, 6, 3, 2, 2);
    crate_box(&mut m, (1, 12, 0), 2);
    crate_box(&mut m, (3, 13, 0), 1);
    crate_box(&mut m, (1, 14, 0), 1);
    for (x, y) in [(15, 12), (16, 13), (15, 14)] {
        barrel(&mut m, (x, y, 0));
    }
    sack(&mut m, (9, 12, 0));
    sack(&mut m, (9, 13, 0));
    with_yard(m, 2, 4, |m| trodden_path(m, (6, 13), 3, false))
}

/// A sapling for the forester's nursery.
fn sapling(m: &mut Model, x: i32, y: i32, h: i32) {
    put(m, x, y, 0, Bark, Pat::Noise);
    for z in 1..h {
        m.set(x, y, z, Leaves.idx(1 + (z as usize % 3)));
    }
}

pub fn forester() -> Model {
    let mut m = Model::new(16, 16, 15);
    cottage(&mut m, (2, 2), (10, 10), 5, Wall::Timber, Leaves, false);
    door(&mut m, Side::PosY, 9, 4, 1, 2, 4);
    window(&mut m, Side::PosX, 9, 4, 3, 2, 2);
    fence(&mut m, (11, 2), (16, 14), |x, y| x == 11 && (9..11).contains(&y));
    for (i, (x, y)) in [(12, 3), (14, 4), (12, 6), (14, 7), (12, 9), (14, 11), (13, 12)].into_iter().enumerate() {
        sapling(&mut m, x, y, 2 + (i as i32 % 3));
    }
    with_yard(m, 2, 5, |m| trodden_path(m, (6, 12), 2, false))
}

pub fn quarry() -> Model {
    let mut m = Model::new(16, 16, 12);
    rock_mass(&mut m, (4.0, 5.0, 1.0), (6.5, 6.5, 8.0), 11);
    // Cut terraces into the front of the rock.
    clear(&mut m, (6, 5, 5), (12, 12, 12));
    clear(&mut m, (8, 8, 2), (12, 12, 12));
    for (x, y, z) in [(9, 12, 0), (11, 12, 0), (9, 14, 0), (10, 13, 1), (13, 13, 0)] {
        fill(&mut m, (x, y, z), (x + 2, y + 2, z + 1), Stone, Pat::Flat(3));
    }
    cottage(&mut m, (11, 2), (16, 7), 3, Wall::Planks, Slate, false);
    door(&mut m, Side::PosY, 6, 12, 1, 2, 3);
    cart(&mut m, (3, 12), Stone);
    with_yard(m, 2, 6, |m| trodden_path(m, (13, 9), 3, false))
}

pub fn fisher() -> Model {
    let mut m = Model::new(16, 16, 14);
    cottage(&mut m, (2, 2), (9, 9), 4, Wall::Planks, Thatch, false);
    door(&mut m, Side::PosX, 8, 4, 1, 2, 4);
    window(&mut m, Side::PosY, 8, 4, 3, 2, 2);
    // A jetty out over the water on stilts.
    fill(&mut m, (9, 3, 1), (15, 7, 2), Plank, Pat::Boards);
    for x in [10, 12, 14] {
        put(&mut m, x, 3, 0, Beam, Pat::Noise);
        put(&mut m, x, 6, 0, Beam, Pat::Noise);
    }
    // A rowing boat beside it.
    fill(&mut m, (11, 10, 0), (15, 12, 1), Beam, Pat::Noise);
    for x in 10..16 {
        for y in 9..13 {
            let rim = x == 10 || x == 15 || y == 9 || y == 12;
            let corner = (x == 10 || x == 15) && (y == 9 || y == 12);
            if rim && !corner {
                put(&mut m, x, y, 1, Plank, Pat::Flat(2));
            }
        }
    }
    // Fish drying on a rack.
    for x in [2, 7] {
        for z in 0..4 {
            put(&mut m, x, 12, z, Beam, Pat::Noise);
        }
    }
    for x in 2..8 {
        put(&mut m, x, 12, 3, Beam, Pat::Flat(0));
        if x % 2 == 1 {
            m.set(x, 12, 2, Iron.idx(3));
        }
    }
    barrel(&mut m, (4, 10, 0));
    // The pond in the grown footprint so it stays round inside the yard (as in the shape model).
    with_yard(m, 2, 7, |m| pond(m, &[((14.8, 14.3), 4.3), ((16.6, 10.4), 2.9), ((12.4, 16.4), 2.6), ((17.4, 16.6), 2.2)]))
}

pub fn hunter() -> Model {
    let mut m = Model::new(16, 16, 14);
    cottage(&mut m, (2, 2), (11, 10), 5, Wall::Logs, Leaves, true);
    door(&mut m, Side::PosY, 9, 4, 1, 2, 4);
    window(&mut m, Side::PosX, 10, 4, 3, 2, 2);
    // A hide stretched on the wall and another on a frame in the yard.
    for x in 7..10 {
        for z in 2..5 {
            m.set(x, 9, z, Plank.idx(2 + ((x + z) % 2) as usize));
        }
    }
    for y in [5, 10] {
        for z in 0..5 {
            put(&mut m, 13, y, z, Beam, Pat::Noise);
        }
    }
    for y in 5..11 {
        put(&mut m, 13, y, 5, Beam, Pat::Flat(0));
    }
    for y in 6..10 {
        for z in 1..5 {
            m.set(13, y, z, if (y + z) % 3 == 0 { Hair.idx(1) } else { Plank.idx(3) });
        }
    }
    log_pile(&mut m, (2, 12, 0), 5, true, 2);
    chopping_block(&mut m, (9, 12));
    with_yard(m, 2, 8, |m| trodden_path(m, (6, 12), 2, false))
}

pub fn well() -> Model {
    let mut m = Model::new(10, 10, 12);
    cylinder(&mut m, (5.0, 5.0), 3.0, 0, 3, Stone, Pat::Masonry);
    cylinder(&mut m, (5.0, 5.0), 2.0, 1, 3, Stone, Pat::Masonry);
    disc_clear(&mut m, (5.0, 5.0), 2.0, 1, 3);
    for x in 4..6 {
        for y in 4..6 {
            m.set(x, y, 1, Water.idx(((x + y) % 2) as usize + 1));
        }
    }
    // Two posts, a crank beam with the rope and bucket, and a little roof.
    for x in [1, 8] {
        for z in 0..8 {
            put(&mut m, x, 5, z, Beam, Pat::Noise);
        }
    }
    for x in 1..9 {
        put(&mut m, x, 5, 6, Beam, Pat::Flat(1));
    }
    m.set(5, 5, 5, Dark.idx(0));
    m.set(5, 5, 4, Plank.idx(1));
    gable_roof(&mut m, (1, 4), (9, 7), 8, true, 1, Shingle, (Plank, Pat::Boards));
    with_yard(m, 3, 9, |_| {})
}

pub fn farm() -> Model {
    let mut m = Model::new(24, 24, 16);
    grain_field(&mut m, (1, 12), (12, 23));
    grain_field(&mut m, (15, 13), (23, 23));
    cottage(&mut m, (3, 2), (14, 9), 5, Wall::Timber, Thatch, true);
    door(&mut m, Side::PosX, 13, 4, 1, 2, 4);
    window(&mut m, Side::PosY, 8, 5, 3, 2, 2);
    window(&mut m, Side::PosY, 8, 9, 3, 2, 2);
    heap(&mut m, (20.0, 9.0), 2.8, 5, Thatch);
    // A hay cart.
    fill(&mut m, (15, 2, 1), (20, 4, 2), Plank, Pat::Boards);
    fill(&mut m, (15, 2, 2), (19, 4, 4), Thatch, Pat::Noise);
    for x in [21, 22] {
        put(&mut m, x, 3, 1, Beam, Pat::Flat(1));
    }
    wheel(&mut m, 17.5, 4, 1.0, 1.0, Beam);
    with_yard(m, 2, 10, |m| trodden_path(m, (16, 7), 2, true))
}

/// Where the mill's sail hub sits, in voxels (the game turns the sails around it).
pub const MILL_HUB: [f32; 3] = [11.5, 17.0, 14.5];

pub fn mill() -> Model {
    let mut m = Model::new(18, 18, 24);
    for z in 0..14 {
        let r = 4.6 - z as f32 * 0.09;
        let (mat, pat) = if z < 2 { (Stone, Pat::Masonry) } else { (Plaster, Pat::Noise) };
        cylinder(&mut m, (9.0, 9.0), r, z, z + 1, mat, pat);
    }
    cylinder(&mut m, (9.0, 9.0), 4.2, 14, 15, Beam, Pat::Noise);
    cone_roof(&mut m, (9.0, 9.0), 4.2, 15, Shingle);
    // The hub stub on the side facing the lower left (MILL_HUB, before the yard margin).
    for y in 12..15 {
        put(&mut m, 9, y, 14, Beam, Pat::Flat(0));
    }
    door(&mut m, Side::PosY, 13, 8, 0, 2, 4);
    window(&mut m, Side::PosX, 13, 8, 6, 2, 2);
    window(&mut m, Side::PosY, 12, 9, 9, 1, 2);
    for (x, y, z) in [(3, 13, 0), (4, 14, 0), (3, 15, 0), (3, 14, 2)] {
        sack(&mut m, (x, y, z));
    }
    with_yard(m, 2, 11, |m| trodden_path(m, (10, 16), 2, false))
}

pub fn bakery() -> Model {
    let mut m = Model::new(18, 18, 16);
    cottage(&mut m, (2, 2), (11, 13), 5, Wall::Plaster, Tile, false);
    corner_posts(&mut m, (2, 2), (11, 13), 1, 6);
    door(&mut m, Side::PosY, 12, 4, 1, 2, 4);
    window(&mut m, Side::PosY, 12, 8, 3, 2, 2);
    window(&mut m, Side::PosX, 10, 4, 3, 2, 2);
    // The clay oven against the side wall, glowing, with its flue.
    for z in 0..4 {
        disc_put(&mut m, (13.5, 8.0), (12.25 - (z as f32 * 1.1).powi(2)).max(0.0).sqrt(), z, Copper);
    }
    for y in 7..9 {
        m.set(16, y, 0, Fire.idx(1));
        m.set(16, y, 1, Fire.idx(2));
        m.set(15, y, 0, Fire.idx(0));
    }
    for z in 3..8 {
        put(&mut m, 13, 8, z, Stone, Pat::Masonry);
    }
    m.set(13, 8, 8, Dark.idx(0));
    crate_box(&mut m, (13, 13, 0), 2);
    for (x, y) in [(13, 13), (14, 14), (14, 13)] {
        m.set(x, y, 2, LogEnd.idx(1));
    }
    barrel(&mut m, (16, 12, 0));
    with_yard(m, 2, 12, |m| trodden_path(m, (6, 15), 2, false))
}

/// The pig farm with its pigs, as in the build menu.
pub fn pig_farm() -> Model {
    pig_farm_with(true)
}

/// The pig farm with empty pens, as [`crate::models::pig_farm_pens`].
pub fn pig_farm_pens() -> Model {
    pig_farm_with(false)
}

fn pig_farm_with(pigs: bool) -> Model {
    let mut m = Model::new(18, 18, 14);
    cottage(&mut m, (1, 1), (9, 9), 5, Wall::Timber, Shingle, true);
    door(&mut m, Side::PosX, 8, 4, 1, 2, 4);
    window(&mut m, Side::PosY, 8, 4, 3, 2, 2);
    // Two muddy pens.
    for y in 1..17 {
        for x in 1..17 {
            if x >= 10 || y >= 10 {
                m.set_ground(x, y, Dirt.idx(((x * 3 + y) % 2) as usize));
            }
        }
    }
    fence(&mut m, (10, 1), (17, 17), |x, y| crate::models::PIG_GATES(x, y) || x == 10 && (4..6).contains(&y));
    fence(&mut m, (1, 10), (11, 17), |x, y| x == 10 && y > 10 && y < 16);
    for y in 6..10 {
        put(&mut m, 15, y, 0, Plank, Pat::Flat(0));
    }
    if pigs {
        pig(&mut m, (11, 3));
        pig(&mut m, (11, 12));
        pig(&mut m, (3, 13));
    }
    with_yard(m, 2, 13, |_| {})
}

pub fn slaughterhouse() -> Model {
    let mut m = Model::new(18, 18, 16);
    cottage(&mut m, (2, 2), (12, 12), 6, Wall::Stone, Slate, true);
    door(&mut m, Side::PosY, 11, 4, 1, 3, 5);
    window(&mut m, Side::PosY, 11, 9, 4, 1, 2);
    // A lean-to on the side: posts, a slate roof, meat on hooks and a table.
    for y in [3, 10] {
        for z in 0..5 {
            put(&mut m, 15, y, z, Beam, Pat::Noise);
        }
    }
    fill(&mut m, (12, 2, 5), (16, 12, 6), Slate, Pat::Rows);
    for y in [4, 6, 8] {
        m.set(13, y, 4, Iron.idx(2));
        m.set(13, y, 3, Banner.idx(0));
        m.set(13, y, 2, Banner.idx(1));
    }
    fill(&mut m, (14, 5, 1), (15, 9, 2), Plank, Pat::Boards);
    put(&mut m, 14, 5, 0, Beam, Pat::Noise);
    put(&mut m, 14, 8, 0, Beam, Pat::Noise);
    fence(&mut m, (11, 13), (17, 17), |_, _| false);
    pig(&mut m, (12, 14));
    with_yard(m, 2, 14, |m| trodden_path(m, (6, 14), 3, false))
}

pub fn brewery() -> Model {
    let mut m = Model::new(18, 18, 16);
    cottage(&mut m, (2, 2), (11, 11), 5, Wall::Timber, Shingle, false);
    door(&mut m, Side::PosY, 10, 7, 1, 2, 4);
    window(&mut m, Side::PosY, 10, 3, 3, 2, 2);
    window(&mut m, Side::PosX, 10, 5, 3, 2, 2);
    // The copper kettle with its pipe into the brewhouse.
    cylinder(&mut m, (14.0, 6.0), 2.2, 0, 4, Copper, Pat::Noise);
    cone_roof(&mut m, (14.0, 6.0), 1.6, 4, Copper);
    for x in 11..14 {
        m.set(x, 6, 5, Copper.idx(2));
    }
    put(&mut m, 14, 9, 0, Stone, Pat::Masonry);
    m.set(14, 9, 0, Fire.idx(1));
    for (x, y, z) in [(13, 12, 0), (14, 12, 0), (15, 12, 0), (13, 13, 0), (14, 13, 0), (13, 12, 3), (14, 12, 3)] {
        barrel(&mut m, (x, y, z));
    }
    log_pile(&mut m, (1, 13, 0), 5, true, 2);
    with_yard(m, 2, 15, |m| trodden_path(m, (9, 13), 2, false))
}

/// A grey donkey facing +x: pale muzzle, dark mane and long ears.
fn donkey(m: &mut Model, (x, y): (i32, i32)) {
    for (dx, dy) in [(0, 0), (3, 0), (0, 1), (3, 1)] {
        m.set(x + dx, y + dy, 0, Dark.idx(1));
        m.set(x + dx, y + dy, 1, Stone.idx(0));
    }
    fill(m, (x, y, 2), (x + 4, y + 2, 4), Stone, Pat::Flat(1));
    for z in 4..6 {
        m.set(x + 4, y, z, Stone.idx(1));
        m.set(x + 4, y + 1, z, Stone.idx(1));
        m.set(x + 3, y, z, Dark.idx(1));
    }
    m.set(x + 5, y, 4, Plaster.idx(0));
    m.set(x + 5, y + 1, 4, Plaster.idx(0));
    m.set(x + 4, y, 6, Dark.idx(1));
    m.set(x + 4, y + 1, 6, Dark.idx(1));
    m.set(x + 4, y, 7, Dark.idx(1));
    m.set(x + 4, y + 1, 7, Dark.idx(1));
    m.set(x - 1, y, 2, Dark.idx(1));
}

/// The donkey breeder with its donkeys, as in the build menu.
pub fn donkey_breeder() -> Model {
    donkey_breeder_with(true)
}

/// The donkey breeder with an empty paddock, as [`crate::models::donkey_breeder_pens`].
pub fn donkey_breeder_pens() -> Model {
    donkey_breeder_with(false)
}

fn donkey_breeder_with(donkeys: bool) -> Model {
    let mut m = Model::new(18, 18, 16);
    cottage(&mut m, (2, 2), (10, 9), 6, Wall::Timber, Shingle, true);
    walls(&mut m, (2, 2), (10, 9), 1, 3, Stone, Pat::Masonry);
    door(&mut m, Side::PosY, 8, 4, 1, 2, 4);
    window(&mut m, Side::PosX, 9, 4, 4, 2, 2);
    fence(&mut m, (1, 10), (17, 17), |x, y| crate::models::DONKEY_GATES(x, y) || y == 10 && ((4..6).contains(&x) || x >= 12));
    fence(&mut m, (11, 1), (17, 11), |x, y| y == 10 && x > 11 && x < 16);
    fill(&mut m, (13, 3, 0), (16, 5, 1), Plank, Pat::Flat(1));
    m.set(14, 3, 0, Water.idx(2));
    m.set(14, 4, 0, Water.idx(1));
    heap(&mut m, (14.5, 14.0), 2.2, 4, Thatch);
    if donkeys {
        donkey(&mut m, (3, 12));
        donkey(&mut m, (11, 6));
    }
    with_yard(m, 2, 16, |_| {})
}

/// A mine dug into a rocky knoll: a timber-framed adit with rails and a loaded cart, a hut beside.
fn mine(load: Mat, seed: u32) -> Model {
    let mut m = Model::new(18, 18, 16);
    rock_mass(&mut m, (5.0, 6.0, 1.0), (7.5, 7.5, 9.5), seed);
    // The adit: cut back into the rock, dark inside, framed in beams, under a small roof.
    clear(&mut m, (10, 6, 0), (14, 12, 7));
    fill(&mut m, (9, 7, 0), (10, 11, 5), Dark, Pat::Noise);
    for y in [6, 11] {
        for z in 0..6 {
            put(&mut m, 12, y, z, Beam, Pat::Noise);
        }
    }
    for y in 6..12 {
        put(&mut m, 12, y, 6, Beam, Pat::Flat(0));
    }
    gable_roof(&mut m, (10, 6), (13, 12), 7, false, 1, Shingle, (Plank, Pat::Battens));
    rails(&mut m, (10, 8), true);
    cart(&mut m, (14, 8), load);
    heap(&mut m, (15.0, 14.0), 2.0, 3, load);
    cottage(&mut m, (13, 1), (17, 6), 3, Wall::Planks, Shingle, false);
    door(&mut m, Side::PosY, 5, 14, 1, 2, 3);
    with_yard(m, 2, seed, |_| {})
}

pub fn coal_mine() -> Model {
    mine(Dark, 21)
}

pub fn iron_mine() -> Model {
    mine(Ore, 22)
}

pub fn gold_mine() -> Model {
    mine(Gold, 23)
}

pub fn granite_mine() -> Model {
    mine(Stone, 24)
}

pub fn iron_smelter() -> Model {
    let mut m = Model::new(18, 18, 18);
    // The furnace: a tapering stone stack, fire in its mouth (facing the lower left) and at its top.
    for z in 0..13 {
        cylinder(&mut m, (7.0, 7.0), 4.8 - z as f32 * 0.15, z, z + 1, Stone, Pat::Masonry);
    }
    disc_clear(&mut m, (7.0, 7.0), 1.6, 11, 13);
    for x in 6..8 {
        for y in 6..8 {
            m.set(x, y, 10, Fire.idx(2));
        }
    }
    for x in 6..8 {
        for z in 0..3 {
            m.set(x, 11, z, Fire.idx(if z == 0 { 1 } else { 0 }));
            m.set(x, 10, z, Fire.idx(2));
        }
    }
    for x in 5..9 {
        put(&mut m, x, 11, 3, Beam, Pat::Flat(0));
    }
    cottage(&mut m, (12, 1), (17, 7), 3, Wall::Planks, Shingle, false);
    door(&mut m, Side::PosY, 6, 13, 1, 2, 3);
    heap(&mut m, (14.5, 12.5), 2.8, 4, Dark);
    heap(&mut m, (3.0, 14.0), 2.5, 3, Ore);
    log_pile(&mut m, (12, 8, 0), 4, true, 2);
    with_yard(m, 2, 17, |m| trodden_path(m, (8, 14), 2, false))
}

pub fn toolmaker() -> Model {
    let mut m = Model::new(18, 18, 16);
    cottage(&mut m, (2, 2), (13, 12), 5, Wall::Stone, Tile, true);
    // An open workshop front: the wall gives way to two posts.
    clear(&mut m, (3, 11, 1), (12, 12, 5));
    for x in [2, 7, 12] {
        for z in 1..6 {
            put(&mut m, x, 11, z, Beam, Pat::Noise);
        }
    }
    wheel(&mut m, 5.0, 9, 3.0, 2.0, Stone);
    for z in 1..3 {
        put(&mut m, 5, 10, z, Beam, Pat::Noise);
    }
    fill(&mut m, (8, 8, 2), (12, 10, 3), Plank, Pat::Boards);
    m.set(9, 9, 3, Iron.idx(2));
    m.set(11, 8, 3, Iron.idx(3));
    // The anvil outside.
    put(&mut m, 15, 6, 0, Beam, Pat::Noise);
    fill(&mut m, (14, 6, 1), (17, 7, 2), Iron, Pat::Flat(1));
    crate_box(&mut m, (14, 9, 0), 2);
    with_yard(m, 2, 18, |m| trodden_path(m, (8, 14), 3, false))
}

pub fn armory() -> Model {
    let mut m = Model::new(18, 18, 18);
    fill(&mut m, (3, 3, 0), (14, 14, 11), Stone, Pat::Masonry);
    walls(&mut m, (3, 3), (14, 14), 11, 12, Stone, Pat::Masonry);
    battlements(&mut m, (3, 3), (14, 14), 12, Stone);
    door(&mut m, Side::PosY, 13, 5, 0, 3, 5);
    // Shields on the walls: red with a gold rim.
    for (side, at) in [(Side::PosX, 6), (Side::PosY, 9)] {
        for a in at..at + 3 {
            for z in 5..9 {
                let rim = a == at || a == at + 2 || z == 5 || z == 8;
                let (x, y) = if side == Side::PosX { (13, a) } else { (a, 13) };
                m.set(x, y, z, if rim { Gold.idx(0) } else { Banner.idx(1) });
            }
        }
    }
    window(&mut m, Side::PosX, 13, 10, 8, 1, 2);
    window(&mut m, Side::PosY, 13, 6, 8, 1, 2);
    banner(&mut m, (4, 4, 12), 4, (2, 2));
    // A suit of armour on a stand, and a rack of spears.
    put(&mut m, 16, 9, 0, Beam, Pat::Noise);
    put(&mut m, 16, 9, 1, Beam, Pat::Noise);
    fill(&mut m, (16, 9, 2), (17, 10, 5), Iron, Pat::Noise);
    m.set(16, 9, 5, Iron.idx(3));
    for y in 3..7 {
        m.set(16, y, 0, Beam.idx(1));
        m.set(16, y, 1, Beam.idx(1));
        m.set(16, y, 2, Beam.idx(1));
        m.set(16, y, 3, Iron.idx(3));
    }
    with_yard(m, 2, 19, |m| trodden_path(m, (7, 16), 3, false))
}

pub fn mint() -> Model {
    let mut m = Model::new(18, 18, 16);
    cottage(&mut m, (2, 2), (12, 12), 5, Wall::Stone, Slate, true);
    door(&mut m, Side::PosY, 11, 4, 1, 2, 4);
    window(&mut m, Side::PosY, 11, 8, 3, 2, 2);
    window(&mut m, Side::PosX, 11, 5, 3, 2, 2);
    // A porch over the coin press, and the day's coins.
    for y in [3, 10] {
        for z in 0..4 {
            put(&mut m, 15, y, z, Beam, Pat::Noise);
        }
    }
    fill(&mut m, (12, 2, 4), (16, 12, 5), Slate, Pat::Rows);
    fill(&mut m, (13, 4, 0), (14, 5, 3), Iron, Pat::Flat(1));
    m.set(13, 4, 3, Iron.idx(3));
    heap(&mut m, (14.0, 7.5), 1.6, 2, Gold);
    crate_box(&mut m, (14, 13, 0), 2);
    m.set(14, 13, 2, Gold.idx(1));
    m.set(15, 14, 2, Gold.idx(0));
    with_yard(m, 2, 20, |m| trodden_path(m, (6, 14), 2, false))
}

/// A broadleaf tree: a trunk and a full crown of overlapping leaf blobs, lighter on top.
pub fn leafy_tree(seed: u32) -> Model {
    let mut m = Model::new(9, 9, 18);
    let r = |i: i32| (hash(i, 0, 0, seed) % 1000) as f32 / 1000.0;
    let trunk = 5 + (seed % 2) as i32;
    for z in 0..trunk + 3 {
        put(&mut m, 4, 4, z, Bark, Pat::Noise);
    }
    let top = trunk as f32 + 4.2;
    let j = |i: i32, k: f32| (r(i) - 0.5) * k;
    let blobs = [
        (4.5, 4.5, top, 3.8),
        (4.5 + j(1, 2.0), 4.5 + j(2, 2.0), top - 1.6, 3.1),
        (4.5 + j(3, 1.6), 4.5 + j(4, 1.6), top + 2.0, 2.7),
        (4.5 + 1.3 + j(5, 1.0), 4.5 - 0.6, top - 0.4, 2.5),
        (4.5 - 0.6, 4.5 + 1.3 + j(6, 1.0), top + 0.2, 2.5),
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
                // A slightly ragged surface: the odd hole in the outermost layer.
                if best > -0.5 && h.is_multiple_of(11) {
                    continue;
                }
                let lift = ((p.2 - top) / 2.0).round() as i32 + 2 + (h % 3) as i32 - 1;
                m.set(x, y, z, Leaves.idx(lift.clamp(0, 4) as usize));
            }
        }
    }
    m
}

/// A pine: a short trunk under five stacked, overlapping skirts of needles.
pub fn pine_tree(seed: u32) -> Model {
    let mut m = Model::new(9, 9, 22);
    for z in 0..4 {
        put(&mut m, 4, 4, z, Bark, Pat::Noise);
    }
    let shrink = (seed % 3) as f32 * 0.2;
    for tier in 0..5 {
        let base = 3 + tier * 3;
        let rb = 4.3 - tier as f32 * 0.7 - shrink;
        for k in 0..4 {
            let rk = rb * (1.0 - k as f32 / 4.5) + 0.45;
            let z = base + k;
            for y in 0..9 {
                for x in 0..9 {
                    let (dx, dy) = (x as f32 + 0.5 - 4.5, y as f32 + 0.5 - 4.5);
                    if dx * dx + dy * dy <= rk * rk {
                        let s = (k as usize / 2) + (hash(x, y, z, seed) % 2) as usize + (tier as usize / 2);
                        m.set(x, y, z, Pine.idx(s));
                    }
                }
            }
        }
    }
    for z in 18..21 {
        m.set(4, 4, z, Pine.idx(3));
    }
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

/// The leg of a walking animal at `x` (hip) and `y`, standing `hip` voxels high with a dark hoof:
/// the lower part steps `off` (-1, 0 or 1) along x.
fn animal_leg(m: &mut Model, mat: Mat, (x, y): (i32, i32), hip: i32, off: i32) {
    m.set(x + off, y, 0, Dark.idx(0));
    for z in 1..hip {
        m.set(if z < hip / 2 + 1 { x + off } else { x }, y, z, mat.idx((z % 2) as usize));
    }
}

/// How far the legs step in walk frame `frame` (out, under, back, under), as in [`person`].
fn animal_stride(frame: usize) -> i32 {
    match frame % 4 {
        0 => 1,
        2 => -1,
        _ => 0,
    }
}

/// A roe deer facing +x on an 8 × 8 footprint, in walk frame `frame` (0..4) or grazing (4), as
/// [`crate::nature::deer`]; a `stag` has antlers.
pub fn deer(frame: usize, stag: bool) -> Model {
    let mut m = Model::new(8, 8, 10);
    let graze = frame == crate::nature::GRAZE;
    let st = if graze { 0 } else { animal_stride(frame) };
    for (x, y, off) in [(2, 3, st), (2, 4, -st), (5, 3, -st), (5, 4, st)] {
        animal_leg(&mut m, Coat, (x, y), 3, off);
    }
    fill(&mut m, (2, 3, 3), (6, 5, 5), Coat, Pat::Noise);
    for x in 2..6 {
        for y in 3..5 {
            m.set(x, y, 3, Coat.idx(3));
        }
    }
    // The pale rump and its tail.
    for y in 3..5 {
        m.set(1, y, 4, Plaster.idx(2));
    }
    if graze {
        for y in 3..5 {
            m.set(6, y, 3, Coat.idx(1));
            m.set(6, y, 2, Coat.idx(2));
            m.set(7, y, 1, Coat.idx(2));
        }
        m.set(7, 3, 2, Coat.idx(1));
        m.set(7, 4, 0, Dark.idx(0));
    } else {
        for y in 3..5 {
            m.set(6, y, 5, Coat.idx(1));
            m.set(6, y, 6, Coat.idx(2));
            m.set(7, y, 6, Coat.idx(2));
            m.set(6, y, 7, Coat.idx(1)); // ears
        }
        m.set(7, 3, 6, Dark.idx(0)); // nose
        if stag {
            for y in [3, 4] {
                m.set(5, y, 8, Bark.idx(1));
                m.set(5, y, 9, Bark.idx(1));
            }
            m.set(6, 3, 9, Bark.idx(0));
            m.set(6, 4, 9, Bark.idx(0));
        }
    }
    m
}

/// A pack donkey facing +x on an 8 × 8 footprint in walk frame `frame` (0..4), as
/// [`crate::nature::pack_donkey`]: grey, pale muzzle, long ears, a red blanket and a pack frame.
pub fn pack_donkey(frame: usize) -> Model {
    let mut m = pen_donkey(frame, false);
    // Blanket over the back, hanging down the sides, and the pack frame on it.
    for x in 3..5 {
        for y in 2..6 {
            let side = y == 2 || y == 5;
            m.set(x, y, if side { 3 } else { 4 }, Banner.idx((x + y) as usize % 2));
        }
        m.set(x, 3, 5, Beam.idx(1));
        m.set(x, 4, 5, Beam.idx(2));
    }
    m
}

/// A donkey without a pack, as [`crate::nature::donkey`]; a `young` one (a foal) smaller.
pub fn pen_donkey(frame: usize, young: bool) -> Model {
    let mut m = Model::new(8, 8, 9);
    let st = animal_stride(frame);
    if young {
        for (x, y, off) in [(3, 3, st), (3, 4, -st), (4, 3, -st), (4, 4, st)] {
            animal_leg(&mut m, Hide, (x, y), 2, off);
        }
        fill(&mut m, (3, 3, 2), (5, 5, 3), Hide, Pat::Noise);
        for y in 3..5 {
            m.set(2, y, 2, Dark.idx(1)); // tail
            m.set(5, y, 3, Hide.idx(1)); // neck
            m.set(6, y, 3, Plaster.idx(0)); // muzzle
            m.set(5, y, 4, Dark.idx(1)); // ears
        }
        return m;
    }
    for (x, y, off) in [(2, 3, st), (2, 4, -st), (5, 3, -st), (5, 4, st)] {
        animal_leg(&mut m, Hide, (x, y), 2, off);
    }
    fill(&mut m, (2, 3, 2), (6, 5, 4), Hide, Pat::Noise);
    for y in 3..5 {
        m.set(1, y, 3, Dark.idx(1)); // tail
        m.set(6, y, 4, Hide.idx(1)); // neck
        m.set(6, y, 5, Hide.idx(2)); // head
        m.set(7, y, 5, Hide.idx(2));
        m.set(7, y, 4, Plaster.idx(0)); // muzzle
        m.set(6, y, 6, Hide.idx(1)); // ears
        m.set(6, y, 7, Dark.idx(1));
        m.set(5, y, 5, Dark.idx(1)); // mane
    }
    m
}

/// A pig, as [`crate::nature::pig`]; a `young` one (a piglet) smaller.
pub fn pen_pig(frame: usize, young: bool) -> Model {
    let mut m = Model::new(8, 8, 4);
    let st = animal_stride(frame);
    let (x0, x1, len) = if young { (3, 4, 2) } else { (2, 5, 4) };
    for (x, y, off) in [(x0, 3, st), (x0, 4, -st), (x1, 3, -st), (x1, 4, st)] {
        m.set(x + off, y, 0, Dark.idx(1));
    }
    let top = if young { 2 } else { 3 };
    fill(&mut m, (x0, 3, 1), (x0 + len, 5, top), Mat::Pig, Pat::Noise);
    for y in 3..5 {
        m.set(x0 + len, y, top - 1, Mat::Pig.idx(1)); // head
        m.set(x0 - 1, y, top - 1, Mat::Pig.idx(1)); // tail end
    }
    if !young {
        m.set(x0 + len, 3, 1, Mat::Pig.idx(0)); // snout
        m.set(x0 + len, 4, 1, Mat::Pig.idx(0));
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
    fn every_building_stands_in_a_yard() {
        for (name, m) in buildings() {
            assert!(m.has_ground(), "{name} has no yard");
        }
    }

    #[test]
    fn walk_frames_differ() {
        let a = crate::bake::bake(&person(0)).rgba;
        let b = crate::bake::bake(&person(1)).rgba;
        assert_ne!(a, b);
    }
}
