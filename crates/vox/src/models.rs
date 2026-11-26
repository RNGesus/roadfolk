//! Every catalog model again as shapes ([`crate::shape`]), for the smooth and fine styles: the same
//! layout as its voxel version in [`crate::catalog`], in the same units, so the two read as the same
//! building. Coordinates are those of the catalog model before its yard margin; paths (as in the
//! catalog) are in the grown footprint.

use crate::kit::{Side, Wall};
use crate::shape::{Emit, Scene, V3};
use crate::{asian, desert, hash, Mat::*, Theme};

/// Every building by its name in `t`, as [`crate::catalog::buildings`].
pub fn buildings(t: Theme) -> Vec<(&'static str, Scene)> {
    vec![
        ("headquarters", headquarters(t)),
        ("storehouse", storehouse(t)),
        ("woodcutter", woodcutter(t)),
        ("forester", forester(t)),
        ("quarry", quarry(t)),
        ("sawmill", sawmill(t)),
        ("fisher", fisher(t)),
        ("hunter", hunter(t)),
        ("well", well(t)),
        ("farm", farm(t)),
        ("mill", mill(t)),
        ("bakery", bakery(t)),
        ("pig_farm", pig_farm(t)),
        ("slaughterhouse", slaughterhouse(t)),
        ("brewery", brewery(t)),
        ("donkey_breeder", donkey_breeder(t)),
        ("coal_mine", coal_mine(t)),
        ("iron_mine", iron_mine(t)),
        ("gold_mine", gold_mine(t)),
        ("granite_mine", granite_mine(t)),
        ("iron_smelter", iron_smelter(t)),
        ("toolmaker", toolmaker(t)),
        ("armory", armory(t)),
        ("mint", mint(t)),
    ]
}

/// Every model by name in `t`, like [`crate::catalog::all`].
pub fn all(t: Theme) -> Vec<(String, Scene)> {
    let mut v: Vec<(String, Scene)> = buildings(t).into_iter().map(|(n, s)| (n.to_owned(), s)).collect();
    for s in 0..3 {
        v.push((format!("tree {s}"), tree(t, s)));
    }
    for s in 0..2 {
        v.push((format!("pine {s}"), pine(t, s)));
    }
    for f in 0..4 {
        v.push((format!("walk {f}"), person(f)));
    }
    v
}

/// A building scene on a `w` × `d` footprint grown by `margin`, standing in a yard, drawn in `t`.
fn site(t: Theme, w: i32, d: i32, h: i32, margin: i32) -> Scene {
    Scene::new(w, d, h, margin).with_yard().themed(t)
}

/// The broadleaf tree of `t`: oak-like, a date palm, a maple.
pub fn tree(t: Theme, seed: u32) -> Scene {
    match t {
        Theme::Default => leafy_tree(seed),
        Theme::Desert => desert::palm(seed),
        Theme::Asian => asian::maple(seed),
    }
}

/// The conifer of `t`: a pine, an umbrella thorn, a windswept pine.
pub fn pine(t: Theme, seed: u32) -> Scene {
    match t {
        Theme::Default => pine_tree(seed),
        Theme::Desert => desert::thorn_tree(seed),
        Theme::Asian => asian::cloud_pine(seed),
    }
}

pub fn woodcutter(t: Theme) -> Scene {
    let mut s = site(t, 16, 16, 16, 2);
    let (a, b) = ((2, 2), (11, 10));
    s.rounded(Stone, [0.85, 0.85, 0.0], [12.15, 11.15, 1.0], 0.1);
    let gable = s.house_walls(a, b, 1.0, 7.0, Wall::Planks);
    s.door(Side::PosX, 10, 5, 1, 2, 4);
    s.window(Side::PosY, 9, 5, 3, 2, 2);
    s.gable_roof(a, b, 7.0, true, 1.0, Shingle, gable);
    s.chimney(4, 3, 1, 13);
    s.log_pile((3, 12, 0), 7, true, 3);
    s.chopping_block((13, 11));
    s.path((13, 6), 3, true);
    s
}

/// Frames of the sawmill's blade turning through a quarter turn (the blade looks the same every
/// quarter turn: 16 teeth, 4 slots).
pub const SAW_FRAMES: usize = 8;

/// The turn [`SAW_FRAMES`] cover, in radians.
pub const SAW_CYCLE: f32 = std::f32::consts::FRAC_PI_2;

pub fn sawmill(t: Theme) -> Scene {
    sawmill_turned(t, 0.0)
}

/// The sawmill with its blade at frame `f` of [`SAW_FRAMES`] (the whole building, so the bench and
/// log in front of the blade still hide it).
pub fn sawmill_frame(t: Theme, f: usize) -> Scene {
    sawmill_turned(t, f as f32 / SAW_FRAMES as f32 * SAW_CYCLE)
}

fn sawmill_turned(t: Theme, turn: f32) -> Scene {
    let mut s = site(t, 18, 18, 18, 2);
    s.cottage((1, 1), (9, 8), 5, Wall::Battens, Shingle, false);
    s.window(Side::PosX, 8, 3, 3, 2, 2);
    s.door(Side::PosY, 7, 3, 1, 2, 4);
    s.log_pile((11, 1, 0), 6, true, 3);
    // The saw bench: legs, a top, a log feeding into the big blade.
    for (x, y) in [(4.5, 11.4), (4.5, 13.6), (15.5, 11.4), (15.5, 13.6)] {
        s.cyl(Beam, 2, (x, y), 0.25, 0.0, 1.5);
    }
    s.cube(Beam, [4.0, 11.0, 1.4], [16.0, 14.0, 1.95]);
    s.log((4.0, 12.0, 1.5), 6.0, true);
    s.cube(Beam, [10.1, 10.1, 0.0], [10.9, 10.9, 4.2]);
    s.cyl(Dark, 1, (10.5, 4.0), 0.25, 10.5, 12.5).tone(0);
    s.saw_blade_turned(10.5, 12, 4.0, 3.9, turn);
    s.emit(Emit::Dust, [7.1, 12.5, 2.4]);
    s.plank_stack((12, 15, 0), (5, 2), 2);
    for (x, y) in [(9.0, 15.5), (10.3, 16.0), (8.4, 16.2)] {
        s.ellipsoid(LogEnd, [x, y, 0.0], [0.9, 0.7, 0.3]).tone(2);
    }
    s.path((4, 11), 3, false);
    s
}

pub fn headquarters(t: Theme) -> Scene {
    match t {
        Theme::Desert => desert::headquarters(),
        Theme::Asian => asian::headquarters(),
        Theme::Default => headquarters_in(t),
    }
}

/// The headquarters as the shared parts draw it in `t`.
pub(crate) fn headquarters_in(t: Theme) -> Scene {
    let mut s = site(t, 24, 24, 30, 3);
    s.cube(Dirt, [2.0, 2.0, 0.0], [22.0, 22.0, 0.3]);
    s.ring_walls(Stone, (2.0, 2.0), (22.0, 22.0), 0.0, 7.0, 2.0);
    s.cube(Stone, [1.85, 1.85, 6.6], [22.15, 22.15, 7.0]).tone(3);
    s.battlements((2.0, 2.0), (22.0, 22.0), 7.0, 1.0, Stone);
    s.door(Side::PosX, 21, 10, 0, 4, 5);
    // The keep: stone below, a half-timbered upper floor, a red roof and the banner.
    let (a, b) = ((7, 7), (17, 17));
    s.cube(Stone, [7.0, 7.0, 0.0], [17.0, 17.0, 12.0]);
    s.cube(Stone, [6.85, 6.85, 11.5], [17.15, 17.15, 12.0]).tone(3);
    s.half_timber(a, b, 12.0, 18.0);
    for (at, z) in [(9, 7), (13, 7), (9, 13), (13, 13)] {
        s.window(Side::PosX, 16, at, z + 1, 2, 2);
        s.window(Side::PosY, 16, at, z + 1, 2, 2);
    }
    s.gable_roof(a, b, 18.0, true, 1.0, Tile, Plaster);
    s.chimney(9, 9, 18, 24);
    s.banner((12, 12, 24), 4, (3, 2));
    for (cx, cy) in [(3.5, 3.5), (3.5, 20.5), (20.5, 3.5), (20.5, 20.5)] {
        s.tower(Stone, (cx, cy), 3.0, 0.0, 11.0);
        s.tower(Beam, (cx, cy), 3.4, 11.0, 12.0);
        s.cone_roof((cx, cy), 3.4, 12.0, Tile);
    }
    // Arrow slits in the front tower.
    s.cube(Dark, [23.35, 20.25, 5.6], [23.75, 20.75, 7.8]).tone(0);
    s.cube(Dark, [20.25, 23.35, 5.6], [20.75, 23.75, 7.8]).tone(0);
    s.path((25, 13), 4, true);
    s
}

pub fn storehouse(t: Theme) -> Scene {
    match t {
        Theme::Desert => desert::storehouse(),
        Theme::Asian => asian::storehouse(),
        Theme::Default => storehouse_in(t),
    }
}

/// The storehouse as the shared parts draw it in `t`.
pub(crate) fn storehouse_in(t: Theme) -> Scene {
    let mut s = site(t, 18, 18, 16, 2);
    s.cottage((1, 3), (17, 11), 5, Wall::Timber, Tile, true);
    s.door(Side::PosY, 10, 4, 1, 3, 4);
    s.door(Side::PosY, 10, 11, 1, 3, 4);
    s.window(Side::PosX, 16, 6, 3, 2, 2);
    s.crate_box((1, 12, 0), 2);
    s.crate_box((3, 13, 0), 1);
    s.crate_box((1, 14, 0), 1);
    for (x, y) in [(15, 12), (16, 13), (15, 14)] {
        s.barrel((x, y, 0));
    }
    s.sack((9, 12, 0));
    s.sack((9, 13, 0));
    s.path((6, 13), 3, false);
    s
}

/// A sapling for the forester's nursery, `h` units tall.
fn sapling(s: &mut Scene, x: i32, y: i32, h: i32) {
    let (x, y, h) = (x as f32 + 0.5, y as f32 + 0.5, h as f32);
    s.rod(Bark, [x, y, 0.0], [x, y, h * 0.55], 0.12);
    s.ellipsoid(Leaves, [x, y, h * 0.55 + 0.35], [0.45 + 0.15 * h, 0.45 + 0.15 * h, 0.35 + 0.3 * h]);
}

pub fn forester(t: Theme) -> Scene {
    let mut s = site(t, 16, 16, 15, 2);
    s.cottage((2, 2), (10, 10), 5, Wall::Timber, Leaves, false);
    s.door(Side::PosY, 9, 4, 1, 2, 4);
    s.window(Side::PosX, 9, 4, 3, 2, 2);
    s.fence((11, 2), (16, 14), |x, y| x == 11 && (9..11).contains(&y));
    for (i, (x, y)) in [(12, 3), (14, 4), (12, 6), (14, 7), (12, 9), (14, 11), (13, 12)].into_iter().enumerate() {
        sapling(&mut s, x, y, 2 + (i as i32 % 3));
    }
    s.path((6, 12), 2, false);
    s
}

pub fn quarry(t: Theme) -> Scene {
    let mut s = site(t, 16, 16, 12, 2);
    s.rock_mass((4.0, 5.0, 1.0), (6.5, 6.5, 8.0), 11);
    // Terraces cut into the front of the rock.
    s.carve([6.0, 5.0, 5.0], [14.0, 14.0, 12.0]);
    s.carve([8.0, 8.0, 2.0], [14.0, 14.0, 12.0]);
    for (x, y, z) in [(9.0, 12.0, 0.0), (11.2, 12.1, 0.0), (9.1, 14.2, 0.0), (10.1, 13.0, 0.95), (13.3, 13.2, 0.0)] {
        s.rounded(Stone, [x, y, z], [x + 1.9, y + 1.8, z + 0.95], 0.12).tone(3);
    }
    s.cottage((11, 2), (16, 7), 3, Wall::Planks, Slate, false);
    s.door(Side::PosY, 6, 12, 1, 2, 3);
    s.cart((3, 12), Stone);
    s.path((13, 9), 3, false);
    s
}

pub fn fisher(t: Theme) -> Scene {
    let mut s = site(t, 16, 16, 14, 2);
    // Kept inside the yard: lobes for an uneven shore, under the jetty's end and the boat.
    s.pond_lobes(&[((12.8, 12.3), 4.3), ((14.6, 8.4), 2.9), ((10.4, 14.4), 2.6), ((15.4, 14.6), 2.2)]);
    s.cottage((2, 2), (9, 9), 4, Wall::Planks, Thatch, false);
    s.door(Side::PosX, 8, 4, 1, 2, 4);
    s.window(Side::PosY, 8, 4, 3, 2, 2);
    // A jetty out over the water on stilts.
    for x in [10.5, 12.5, 14.5] {
        for y in [3.5, 6.5] {
            s.cyl(Beam, 2, (x, y), 0.22, 0.0, 1.3);
        }
    }
    s.cube(Plank, [9.0, 3.0, 1.15], [15.0, 7.0, 1.55]);
    // A rowing boat beside it.
    s.ellipsoid(Plank, [13.0, 11.0, 0.75], [3.0, 1.6, 0.95]).tone(2);
    s.carve([9.5, 8.9, 1.3], [16.5, 13.1, 3.0]);
    s.ellipsoid(Beam, [13.0, 11.0, 0.9], [2.6, 1.25, 0.42]).tone(0);
    s.cube(Plank, [12.7, 9.8, 0.8], [13.3, 12.2, 1.25]).tone(1);
    // Fish drying on a rack.
    for x in [2.5, 7.5] {
        s.cyl(Beam, 2, (x, 12.5), 0.2, 0.0, 3.8);
    }
    s.rod(Beam, [2.5, 12.5, 3.5], [7.5, 12.5, 3.5], 0.14).tone(0);
    for x in [3.5, 4.7, 5.9, 7.0] {
        s.ellipsoid(Iron, [x, 12.5, 2.7], [0.18, 0.12, 0.55]).tone(3);
    }
    s.barrel((4, 10, 0));
    s
}

pub fn hunter(t: Theme) -> Scene {
    let mut s = site(t, 16, 16, 14, 2);
    s.cottage((2, 2), (11, 10), 5, Wall::Logs, Leaves, true);
    s.door(Side::PosY, 9, 4, 1, 2, 4);
    s.window(Side::PosX, 10, 4, 3, 2, 2);
    // A hide stretched on the wall and another on a frame in the yard.
    s.rounded(Plank, [7.1, 9.85, 2.1], [9.9, 10.2, 4.9], 0.1).tone(3);
    for y in [5.5, 10.5] {
        s.cyl(Beam, 2, (13.5, y), 0.22, 0.0, 5.6);
    }
    for z in [1.0, 5.2] {
        s.rod(Beam, [13.5, 5.5, z], [13.5, 10.5, z], 0.16).tone(0);
    }
    s.rounded(Plank, [13.38, 6.0, 1.2], [13.62, 10.0, 5.0], 0.1).tone(3);
    s.ellipsoid(Hair, [13.6, 7.6, 3.4], [0.1, 0.9, 0.8]).tone(1);
    s.log_pile((2, 12, 0), 5, true, 2);
    s.chopping_block((9, 12));
    s.path((6, 12), 2, false);
    s
}

pub fn well(t: Theme) -> Scene {
    match t {
        Theme::Desert => desert::well(),
        Theme::Asian => well_in(Theme::Asian),
        Theme::Default => well_in(t),
    }
}

/// The well as the shared parts draw it in `t`.
pub(crate) fn well_in(t: Theme) -> Scene {
    let mut s = site(t, 10, 10, 12, 3);
    s.tower(Stone, (5.0, 5.0), 3.0, 0.0, 3.0);
    s.carve_cyl((5.0, 5.0), 2.0, 1.0, 3.2);
    s.cyl(Water, 2, (5.0, 5.0), 2.05, 0.9, 1.35).tone(1);
    for x in [1.5, 8.5] {
        s.cyl(Beam, 2, (x, 5.5), 0.3, 0.0, 8.0);
    }
    s.rod(Beam, [1.5, 5.5, 6.5], [8.5, 5.5, 6.5], 0.24).tone(1);
    s.rod(Dark, [5.5, 5.5, 6.3], [5.5, 5.5, 4.8], 0.06).tone(0);
    s.cyl(Plank, 2, (5.5, 5.5), 0.42, 3.9, 4.8).tone(1);
    s.gable_roof((1, 4), (9, 7), 8.0, true, 1.0, Shingle, Plank);
    s
}

pub fn farm(t: Theme) -> Scene {
    let mut s = site(t, 24, 24, 16, 2);
    s.grain_field((1, 12), (12, 23));
    s.grain_field((15, 13), (23, 23));
    s.cottage((3, 2), (14, 9), 5, Wall::Timber, Thatch, true);
    s.door(Side::PosX, 13, 4, 1, 2, 4);
    s.window(Side::PosY, 8, 5, 3, 2, 2);
    s.window(Side::PosY, 8, 9, 3, 2, 2);
    s.heap((20.0, 9.0), 2.8, 5, Thatch);
    // A hay cart.
    s.cube(Plank, [15.0, 2.0, 0.9], [20.0, 4.0, 1.3]);
    s.rounded(Thatch, [15.1, 2.05, 1.2], [19.0, 3.95, 3.6], 0.6);
    for y in [2.5, 3.5] {
        s.rod(Beam, [20.0, y, 1.1], [22.8, y, 0.9], 0.12).tone(1);
    }
    s.wheel(17.5, 4, 1.0, 1.0, Beam);
    s.path((16, 7), 2, true);
    s
}

pub fn mill(t: Theme) -> Scene {
    match t {
        Theme::Desert => desert::mill(),
        Theme::Asian => asian::mill(),
        Theme::Default => mill_in(t),
    }
}

/// The mill as the shared parts draw it in `t`.
pub(crate) fn mill_in(t: Theme) -> Scene {
    let mut s = site(t, 18, 18, 24, 2);
    s.cube(Stone, [4.0, 3.0, 0.0], [14.0, 13.0, 8.0]);
    s.cube(Stone, [3.6, 2.6, 0.0], [14.4, 13.4, 1.2]).tone(1);
    s.door_at(Side::PosY, 13.0, 8, 0, 3, 5);
    s.window_at(Side::PosX, 14.0, 6, 4, 2, 2);
    // A projecting timber storey carries the axle. Keep even the eaves behind the sail plane.
    s.cube(Beam, [3.6, 2.6, 7.5], [14.4, 13.4, 8.5]);
    s.half_timber((4, 3), (14, 13), 8.5, 16.0);
    s.window_at(Side::PosX, 14.0, 6, 11, 2, 3);
    s.gable_roof((4, 3), (14, 13), 16.0, false, 1.0, Tile, Plaster);
    s.cyl(Beam, 1, (9.5, 14.5), 0.75, 12.8, 15.0).tone(0);
    for (x, y, z) in [(3, 13, 0), (4, 14, 0), (3, 15, 0), (3, 14, 1)] {
        s.sack((x, y, z));
    }
    s.path((10, 16), 2, false);
    s
}

pub fn bakery(t: Theme) -> Scene {
    let mut s = site(t, 18, 18, 16, 2);
    s.cottage((2, 2), (11, 13), 5, Wall::Plaster, Tile, false);
    s.corner_posts((2, 2), (11, 13), 1.0, 6.0);
    s.door(Side::PosY, 12, 4, 1, 2, 4);
    s.window(Side::PosY, 12, 8, 3, 2, 2);
    s.window(Side::PosX, 10, 4, 3, 2, 2);
    // The clay oven against the side wall on a stone plinth: one even clay shade, a lighter arch
    // round the glowing mouth, and its flue.
    if t == Theme::Default {
        // An exposed tile course gives the long eave a solid lip above the oven.
        s.cube(Tile, [10.9, 1.0, 5.7], [12.0, 14.0, 6.35]).tone(1);
        s.cube(Stone, [10.7, 4.3, 0.0], [17.0, 12.8, 1.5]);
        s.ellipsoid(Sandstone, [13.6, 8.3, 1.5], [3.4, 4.2, 4.7]).tone(2);
        // The arched entry projects toward the road; the fire sits inside the opening.
        s.cyl(Sandstone, 1, (13.6, 2.4), 2.0, 9.0, 13.0).tone(3);
        s.cube(Sandstone, [11.6, 9.0, 1.4], [15.6, 13.0, 2.4]);
        s.carve_along(1, (13.6, 2.4), 1.35, 11.5, 13.2);
        s.carve([12.25, 11.5, 1.4], [14.95, 13.2, 2.4]);
        s.cyl(Dark, 1, (13.6, 2.4), 1.34, 11.5, 11.7).tone(0);
        s.cube(Dark, [12.3, 11.5, 1.45], [14.9, 11.7, 2.4]).tone(0);
        s.ellipsoid(Fire, [13.6, 12.3, 1.75], [1.1, 0.45, 0.8]).tone(2);
        s.emit(Emit::Glow, [13.6, 12.2, 1.9]);
        s.chimney(13, 7, 5, 9);
    } else {
        s.rounded(Stone, [10.8, 4.6, 0.0], [16.6, 11.4, 1.0], 0.2).tone(1);
        s.ellipsoid(Copper, [13.5, 8.0, 1.0], [3.2, 3.2, 3.0]).tone(1);
        s.cyl(Copper, 0, (8.0, 1.9), 1.35, 15.4, 16.5).tone(2);
        s.carve([15.6, 7.15, 1.0], [17.5, 8.85, 2.0]);
        s.carve_along(0, (8.0, 2.0), 0.85, 15.6, 17.5);
        s.cube(Dark, [15.5, 7.1, 1.0], [15.7, 8.9, 2.9]).tone(0);
        s.ellipsoid(Fire, [15.8, 8.0, 1.1], [0.45, 0.75, 0.55]).tone(2);
        s.ellipsoid(Fire, [16.0, 8.0, 1.0], [0.35, 0.6, 0.3]).tone(1);
        s.emit(Emit::Glow, [16.0, 8.0, 1.1]);
        s.chimney(13, 8, 3, 8);
    }
    let counter_x = if t == Theme::Default { 8 } else { 13 };
    s.crate_box((counter_x, 13, 0), 2);
    for (dx, y) in [(0.5, 13.5), (1.5, 14.3), (1.4, 13.4)] {
        s.ellipsoid(LogEnd, [counter_x as f32 + dx, y, 1.95], [0.42, 0.3, 0.22]).tone(1);
    }
    s.barrel(if t == Theme::Default { (2, 14, 0) } else { (16, 12, 0) });
    s.path((6, 15), 2, false);
    s
}

/// The pig farm with its pigs, as in the build menu.
pub fn pig_farm(t: Theme) -> Scene {
    let mut s = pig_farm_pens(t);
    s.pig((11, 3));
    s.pig((11, 12));
    s.pig((3, 13));
    s
}

/// The pig farm with empty pens: the game keeps live pigs in them.
pub fn pig_farm_pens(t: Theme) -> Scene {
    let mut s = site(t, 18, 18, 14, 2);
    s.cottage((1, 1), (9, 9), 5, Wall::Timber, Shingle, true);
    s.door(Side::PosX, 8, 4, 1, 2, 4);
    s.window(Side::PosY, 8, 4, 3, 2, 2);
    // Two muddy pens.
    s.ground_rect(Dirt, 0.5, (10.0, 1.0), (17.0, 17.0), true);
    s.ground_rect(Dirt, 0.5, (1.0, 10.0), (10.0, 17.0), true);
    s.fence((10, 1), (17, 17), |x, y| PIG_GATES(x, y) || x == 10 && (4..6).contains(&y));
    s.fence((1, 10), (11, 17), |x, y| x == 10 && y > 10 && y < 16);
    s.cube(Plank, [15.1, 6.0, 0.0], [15.9, 10.0, 0.7]).tone(0);
    s.carve([15.25, 6.15, 0.4], [15.75, 9.85, 1.0]);
    s.cube(Water, [15.2, 6.1, 0.0], [15.8, 9.9, 0.5]).tone(2);
    // The long pen by the road (pigs leave from it for the flag) and the one in front.
    // Clear of the trough, which stands by the fence.
    s.pen([11.0, 2.0], [15.0, 16.0], Some([16.5, 12.0]));
    s.pen([2.0, 11.0], [10.0, 16.0], None);
    s
}

/// The gap in the pig farm's front fence that faces its flag (shared with the voxel model).
pub const PIG_GATES: fn(i32, i32) -> bool = |x, y| x == 16 && (11..13).contains(&y);

/// The gap in the donkey breeder's paddock fence that faces its flag.
pub const DONKEY_GATES: fn(i32, i32) -> bool = |x, y| y == 16 && (9..11).contains(&x);

pub fn slaughterhouse(t: Theme) -> Scene {
    let mut s = site(t, 18, 18, 16, 2);
    s.cottage((2, 2), (12, 12), 6, Wall::Stone, Slate, true);
    s.door(Side::PosY, 11, 4, 1, 3, 5);
    s.window(Side::PosY, 11, 9, 4, 1, 2);
    // A lean-to on the side: posts, a slate roof, meat on hooks and a table.
    for y in [3.5, 10.5] {
        s.cyl(Beam, 2, (15.5, y), 0.25, 0.0, 5.0);
    }
    s.cube(Slate, [12.0, 1.8, 5.0], [16.3, 12.2, 5.4]);
    for y in [4.5, 6.5, 8.5] {
        s.rod(Iron, [13.5, y, 5.0], [13.5, y, 4.0], 0.06).tone(2);
        s.ellipsoid(Banner, [13.5, y, 3.1], [0.35, 0.35, 0.8]).tone(1);
    }
    s.cube(Plank, [14.0, 5.0, 1.0], [15.0, 9.0, 1.3]).tone(2);
    for y in [5.5, 8.5] {
        s.cyl(Beam, 2, (14.5, y), 0.15, 0.0, 1.0);
    }
    s.fence((11, 13), (17, 17), |_, _| false);
    s.pig((12, 14));
    s.path((6, 14), 3, false);
    s
}

pub fn brewery(t: Theme) -> Scene {
    let mut s = site(t, 18, 18, 16, 2);
    s.cottage((2, 2), (11, 11), 5, Wall::Timber, Shingle, false);
    s.door(Side::PosY, 10, 7, 1, 2, 4);
    s.window(Side::PosY, 10, 3, 3, 2, 2);
    s.window(Side::PosX, 10, 5, 3, 2, 2);
    // The copper kettle with its pipe into the brewhouse, a fire under it.
    s.tower(Copper, (14.0, 6.0), 2.2, 0.0, 4.0);
    s.ellipsoid(Copper, [14.0, 6.0, 4.0], [2.4, 2.4, 1.6]);
    s.cyl(Copper, 2, (14.0, 6.0), 2.45, 1.0, 1.3).tone(0);
    s.cyl(Copper, 2, (14.0, 6.0), 0.35, 5.0, 6.3).tone(2);
    s.rod(Copper, [14.0, 6.0, 6.2], [10.8, 6.0, 6.2], 0.25).tone(2);
    s.cube(Stone, [13.2, 7.8, 0.0], [14.8, 9.0, 1.0]);
    s.ellipsoid(Fire, [14.0, 9.0, 0.35], [0.45, 0.2, 0.35]).tone(2);
    s.emit(Emit::Glow, [14.0, 9.0, 0.4]).emit(Emit::Steam, [14.0, 6.0, 6.4]);
    for (x, y, z) in [(13, 12, 0), (14, 12, 0), (15, 12, 0), (13, 13, 0), (14, 13, 0), (13, 12, 3), (14, 12, 3)] {
        s.barrel((x, y, z));
    }
    s.log_pile((1, 13, 0), 5, true, 2);
    s.path((9, 13), 2, false);
    s
}

/// The donkey breeder with its donkeys, as in the build menu.
pub fn donkey_breeder(t: Theme) -> Scene {
    let mut s = donkey_breeder_pens(t);
    s.donkey((3, 12));
    s.donkey((11, 6));
    s
}

/// The donkey breeder with an empty paddock: the game keeps live donkeys in it.
pub fn donkey_breeder_pens(t: Theme) -> Scene {
    let mut s = site(t, 18, 18, 16, 2);
    s.cottage((2, 2), (10, 9), 6, Wall::Timber, Shingle, true);
    s.cube(Stone, [1.9, 1.9, 1.0], [10.15, 9.15, 3.0]);
    s.door(Side::PosY, 8, 4, 1, 2, 4);
    s.window(Side::PosX, 9, 4, 4, 2, 2);
    s.fence((1, 10), (17, 17), |x, y| DONKEY_GATES(x, y) || y == 10 && ((4..6).contains(&x) || x >= 12));
    s.fence((11, 1), (17, 11), |x, y| y == 10 && x > 11 && x < 16);
    s.cube(Plank, [13.0, 3.0, 0.0], [16.0, 5.0, 0.8]).tone(1);
    s.carve([13.2, 3.2, 0.5], [15.8, 4.8, 1.0]);
    s.cube(Water, [13.1, 3.1, 0.0], [15.9, 4.9, 0.6]).tone(2);
    s.heap((14.5, 14.0), 2.2, 4, Thatch);
    // The paddock (donkeys leave from it for the flag) and the pen with the trough behind.
    // Clear of the hay, which the donkeys only reach with their heads.
    s.pen([2.0, 11.0], [13.0, 16.0], Some([10.0, 16.5]));
    s.pen([12.0, 2.0], [16.0, 10.0], None);
    s
}

/// A mine dug into a rocky knoll: a timber-framed adit with rails and a loaded cart, a hut beside.
fn mine(t: Theme, load: crate::Mat, seed: u32) -> Scene {
    let mut s = site(t, 18, 18, 16, 2);
    s.rock_mass((5.0, 6.0, 1.0), (7.5, 7.5, 9.5), seed);
    s.carve([10.0, 6.0, 0.0], [16.0, 12.0, 7.0]);
    s.cube(Dark, [9.0, 7.0, 0.0], [10.3, 11.0, 5.0]).tone(0);
    for y in [6.0, 11.0] {
        s.rounded(Beam, [12.0, y, 0.0], [13.0, y + 1.0, 6.0], 0.08);
    }
    s.cube(Beam, [11.9, 6.0, 6.0], [13.1, 12.0, 7.0]).tone(0);
    s.gable_roof((10, 6), (13, 12), 7.0, false, 1.0, Shingle, Plank);
    s.rails((10, 8), true);
    s.cart((14, 8), load);
    s.heap((15.0, 14.0), 2.0, 3, load);
    s.cottage((13, 1), (17, 6), 3, Wall::Planks, Shingle, false);
    s.door(Side::PosY, 5, 14, 1, 2, 3);
    s
}

pub fn coal_mine(t: Theme) -> Scene {
    mine(t, Dark, 21)
}

pub fn iron_mine(t: Theme) -> Scene {
    mine(t, Ore, 22)
}

pub fn gold_mine(t: Theme) -> Scene {
    mine(t, Gold, 23)
}

pub fn granite_mine(t: Theme) -> Scene {
    mine(t, Stone, 24)
}

pub fn iron_smelter(t: Theme) -> Scene {
    let mut s = site(t, 18, 18, 18, 2);
    // The furnace: a tapering stone stack, fire in its mouth (facing the lower left) and at its top.
    s.frustum(Stone, (7.0, 7.0), 0.0, 13.0, 5.0, 3.2);
    s.carve_cyl((7.0, 7.0), 1.6, 11.0, 13.5);
    s.cyl(Fire, 2, (7.0, 7.0), 1.65, 10.4, 11.1).tone(2);
    s.carve([6.0, 10.2, 0.0], [8.0, 13.0, 2.6]);
    s.cube(Fire, [6.0, 10.0, 0.0], [8.0, 10.4, 2.5]).tone(2);
    s.ellipsoid(Fire, [7.0, 10.9, 0.0], [0.95, 0.6, 0.45]).tone(1);
    s.cube(Beam, [5.0, 10.6, 2.6], [9.0, 11.9, 3.2]).tone(0);
    s.emit(Emit::Soot, [7.0, 7.0, 11.2]).emit(Emit::Sparks, [7.0, 7.0, 11.2]).emit(Emit::Glow, [7.0, 7.0, 11.0]);
    s.emit(Emit::Glow, [7.0, 10.8, 0.8]);
    s.cottage((12, 1), (17, 7), 3, Wall::Planks, Shingle, false);
    s.door(Side::PosY, 6, 13, 1, 2, 3);
    s.heap((14.5, 12.5), 2.8, 4, Dark);
    s.heap((3.0, 14.0), 2.5, 3, Ore);
    s.log_pile((12, 8, 0), 4, true, 2);
    s.path((8, 14), 2, false);
    s
}

pub fn toolmaker(t: Theme) -> Scene {
    let mut s = site(t, 18, 18, 16, 2);
    s.cottage((2, 2), (13, 12), 5, Wall::Stone, Tile, true);
    // An open workshop front: the wall gives way to posts, the grindstone and bench inside.
    s.carve([3.0, 8.0, 1.0], [12.0, 12.5, 5.8]);
    for x in [2.0, 7.0, 12.0] {
        s.cube(Beam, [x, 11.0, 1.0], [x + 1.0, 12.05, 6.0]);
    }
    s.cube(Beam, [2.0, 11.0, 5.4], [13.0, 12.1, 6.0]).tone(0);
    s.wheel(5.0, 9, 3.0, 2.0, Stone);
    s.emit(Emit::Sparks, [5.0, 10.6, 1.6]);
    s.cube(Beam, [4.7, 10.0, 1.0], [5.3, 10.6, 3.2]);
    s.cube(Plank, [8.0, 8.0, 2.0], [12.0, 10.0, 2.4]).tone(2);
    for (x, y) in [(8.4, 8.4), (11.6, 8.4), (8.4, 9.6), (11.6, 9.6)] {
        s.cyl(Beam, 2, (x, y), 0.15, 1.0, 2.0);
    }
    s.cube(Iron, [9.0, 9.0, 2.4], [9.8, 9.4, 2.6]).tone(2);
    s.cube(Iron, [10.8, 8.4, 2.4], [11.2, 9.5, 2.55]).tone(3);
    // The anvil outside.
    s.cyl(Beam, 2, (15.5, 6.5), 0.5, 0.0, 1.0);
    s.rounded(Iron, [14.4, 6.15, 1.0], [16.6, 6.85, 1.75], 0.1).tone(1);
    s.frustum(Iron, (16.85, 6.5), 1.35, 1.75, 0.0, 0.0);
    s.rod(Iron, [16.5, 6.5, 1.55], [17.3, 6.5, 1.6], 0.14).tone(1);
    s.emit(Emit::Sparks, [15.5, 6.5, 1.8]);
    s.crate_box((14, 9, 0), 2);
    s.path((8, 14), 3, false);
    s
}

pub fn armory(t: Theme) -> Scene {
    match t {
        Theme::Desert => desert::armory(),
        Theme::Asian => asian::armory(),
        Theme::Default => armory_in(t),
    }
}

/// The armory as the shared parts draw it in `t`.
pub(crate) fn armory_in(t: Theme) -> Scene {
    let mut s = site(t, 18, 18, 18, 2);
    s.cube(Stone, [3.0, 3.0, 0.0], [14.0, 14.0, 11.0]);
    s.cube(Stone, [2.85, 2.85, 10.6], [14.15, 14.15, 11.0]).tone(3);
    s.ring_walls(Stone, (3.0, 3.0), (14.0, 14.0), 11.0, 12.0, 1.0);
    s.battlements((3.0, 3.0), (14.0, 14.0), 12.0, 1.0, Stone);
    s.door(Side::PosY, 13, 5, 0, 3, 5);
    // Shields on the walls: red with a gold rim.
    s.cyl(Gold, 0, (7.5, 7.0), 1.5, 13.95, 14.12).tone(0);
    s.cyl(Banner, 0, (7.5, 7.0), 1.15, 14.0, 14.17).tone(1);
    s.cyl(Gold, 1, (10.5, 7.0), 1.5, 13.95, 14.12).tone(0);
    s.cyl(Banner, 1, (10.5, 7.0), 1.15, 14.0, 14.17).tone(1);
    s.window(Side::PosX, 13, 10, 8, 1, 2);
    s.window(Side::PosY, 13, 6, 8, 1, 2);
    s.banner((4, 4, 12), 4, (2, 2));
    // A suit of armour on a stand, and a rack of spears.
    s.cyl(Beam, 2, (16.5, 9.5), 0.2, 0.0, 2.2);
    s.rounded(Iron, [16.1, 9.05, 2.0], [16.9, 9.95, 4.4], 0.3).tone(2);
    s.rod(Iron, [16.5, 8.9, 4.1], [16.5, 10.1, 4.1], 0.25).tone(2);
    s.ellipsoid(Iron, [16.5, 9.5, 4.9], [0.42, 0.42, 0.45]).tone(3);
    s.rod(Beam, [16.5, 3.2, 1.6], [16.5, 6.8, 1.6], 0.12);
    for y in [3.5, 4.5, 5.5, 6.5] {
        s.rod(Beam, [16.5, y, 0.0], [16.5, y, 3.4], 0.08).tone(1);
        s.frustum(Iron, (16.5, y), 3.3, 4.1, 0.16, 0.0).tone(3);
    }
    s.path((7, 16), 3, false);
    s
}

pub fn mint(t: Theme) -> Scene {
    let mut s = site(t, 18, 18, 16, 2);
    s.cottage((2, 2), (12, 12), 5, Wall::Stone, Slate, true);
    s.door(Side::PosY, 11, 4, 1, 2, 4);
    s.window(Side::PosY, 11, 8, 3, 2, 2);
    s.window(Side::PosX, 11, 5, 3, 2, 2);
    // A porch over the coin press, and the day's coins.
    for y in [3.5, 10.5] {
        s.cyl(Beam, 2, (15.5, y), 0.25, 0.0, 4.0);
    }
    s.cube(Slate, [12.0, 1.8, 4.0], [16.3, 12.2, 4.4]);
    s.cube(Iron, [13.1, 4.1, 0.0], [13.9, 4.9, 3.0]).tone(1);
    s.rod(Iron, [12.6, 4.5, 3.2], [14.4, 4.5, 3.2], 0.12).tone(3);
    s.heap((14.0, 7.5), 1.6, 2, Gold);
    s.crate_box((14, 13, 0), 2);
    for (x, y) in [(14.6, 13.6), (15.2, 14.3), (14.4, 14.6)] {
        s.cyl(Gold, 2, (x, y), 0.3, 1.84, 1.95).tone(1);
    }
    s.path((6, 14), 2, false);
    s
}

/// 0..1 from a hash of `i`, for tree shapes.
fn r(i: i32, seed: u32) -> f32 {
    (hash(i, 0, 0, seed) % 1000) as f32 / 1000.0
}

/// A broadleaf tree: a short trunk forking into a few branches under a broad crown of lumpy blobs,
/// with an uneven underside where clumps hang lower at the sides.
pub fn leafy_tree(seed: u32) -> Scene {
    let mut s = Scene::new(9, 9, 18, 0);
    let trunk = 3.0 + (seed % 2) as f32 * 0.6;
    let j = |i: i32, k: f32| (r(i, seed) - 0.5) * k;
    s.frustum(Bark, (4.5, 4.5), 0.0, trunk + 2.5, 0.7, 0.4);
    // Branches forking out and up into the crown, visible under it.
    for k in 0..3 {
        let a = (k as f32 / 3.0 + r(60 + k, seed) * 0.2) * std::f32::consts::TAU;
        let (x, y) = (4.5 + a.cos() * 2.3, 4.5 + a.sin() * 2.3);
        s.rod(Bark, [4.5, 4.5, trunk - 0.4], [x, y, trunk + 2.0], 0.24);
    }
    let top = trunk + 4.6;
    let blobs = [
        (4.5, 4.5, top, 3.7),
        (4.5 + j(1, 1.6), 4.5 + j(2, 1.6), top + 1.8, 2.7),
        // Lower, wider lobes at the sides, so the crown hangs down unevenly.
        (4.5 + 1.7 + j(3, 0.8), 4.5 - 0.8 + j(4, 0.8), top - 1.9, 2.5),
        (4.5 - 1.0 + j(5, 0.8), 4.5 + 1.7 + j(6, 0.8), top - 2.2, 2.4),
        (4.5 - 1.6 + j(7, 0.6), 4.5 - 1.4 + j(8, 0.6), top - 1.2, 2.3),
    ];
    for &(x, y, z, rad) in &blobs {
        s.ellipsoid(Leaves, [x, y, z], [rad, rad, rad * 0.85]);
    }
    // Clumps bulging out of the crown, some low at the rim.
    for k in 0..10 {
        let a = r(10 + k, seed) * std::f32::consts::TAU;
        let up = (r(30 + k, seed) - 0.45) * 1.5;
        let (x, y) = (4.5 + a.cos() * up.cos() * 3.4, 4.5 + a.sin() * up.cos() * 3.4);
        let z = top + up.sin() * 2.8;
        let rad = 1.1 + 0.5 * r(50 + k, seed);
        s.ellipsoid(Leaves, [x.clamp(rad, 9.0 - rad), y.clamp(rad, 9.0 - rad), z], [rad, rad, rad * 0.85]);
    }
    s
}

/// A pine: a short trunk under five stacked, overlapping skirts of needles.
pub fn pine_tree(seed: u32) -> Scene {
    let mut s = Scene::new(9, 9, 22, 0);
    s.frustum(Bark, (4.5, 4.5), 0.0, 4.5, 0.5, 0.4);
    let shrink = (seed % 3) as f32 * 0.2;
    for tier in 0..5 {
        let base = 3.0 + tier as f32 * 3.0;
        let rb = 4.3 - tier as f32 * 0.7 - shrink;
        s.frustum(Pine, (4.5, 4.5), base, base + 4.0, rb + 0.45, rb * 0.22 + 0.25);
    }
    s.frustum(Pine, (4.5, 4.5), 17.0, 21.0, 0.8, 0.0);
    s
}

/// A person facing +x in walk frame 0..4, as [`crate::catalog::person`]; the shirt is
/// [`crate::Mat::Shirt`] so it can be tinted.
pub fn person(frame: usize) -> Scene {
    let mut s = Scene::new(4, 4, 8, 0);
    let stride = match frame % 4 {
        0 => 1.0,
        2 => -1.0,
        _ => 0.0,
    };
    for (y, off) in [(1.5, stride), (2.5, -stride)] {
        let foot = [2.0 + off * 0.75, y, 0.45];
        s.rod(Trousers, [2.0, y, 2.3], foot, 0.42);
        s.ellipsoid(Boots, [foot[0] + 0.2, y, 0.3], [0.62, 0.42, 0.32]);
    }
    s.rounded(Shirt, [1.05, 1.0, 2.1], [2.95, 3.0, 5.0], 0.4);
    for (y, swing) in [(0.65, -stride), (3.35, stride)] {
        let hand = [2.0 + swing * 0.7, y, 2.7];
        s.rod(Shirt, [2.0, y, 4.5], hand, 0.38);
        s.ellipsoid(Skin, [hand[0], y, hand[2] - 0.2], [0.3, 0.3, 0.3]);
    }
    s.ellipsoid(Skin, [2.05, 2.0, 6.0], [0.95, 0.92, 1.05]);
    s.ellipsoid(Hair, [1.8, 2.0, 6.45], [0.98, 0.98, 0.82]);
    s
}

/// What a worker does out of doors, each shown in [`POSE_FRAMES`] frames by [`worker`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Pose {
    /// Swinging an axe at a tree.
    Chop,
    /// Swinging a pick at stone.
    Pick,
    /// Digging with a spade (planting a tree).
    Dig,
    /// Holding a rod over the water.
    Fish,
    /// Mowing grain with a scythe.
    Reap,
    /// Scattering seed from a bag.
    Sow,
    /// Drawing a bow.
    Shoot,
}

impl Pose {
    pub const ALL: [Pose; 7] = [Pose::Chop, Pose::Pick, Pose::Dig, Pose::Fish, Pose::Reap, Pose::Sow, Pose::Shoot];
}

/// Frames of each [`Pose`].
pub const POSE_FRAMES: usize = 3;

/// The figure of [`person`] at work, facing +x, in frame `frame` (0..[`POSE_FRAMES`]) of `pose`, with
/// its tool. The scene is larger than a walking person's so swung tools fit; the figure stands on
/// the centre of the footprint, like the walker. Its shirt is [`crate::Mat::Shirt`].
pub fn worker(pose: Pose, frame: usize) -> Scene {
    // Person coordinates (as in `person`, a 4 × 4 footprint) are moved by OFF into the 10 × 10 one.
    const OFF: f32 = 3.0;
    let mut s = Scene::new(10, 10, 11, 0);
    let o = |p: V3| [p[0] + OFF, p[1] + OFF, p[2]];
    let f = frame % POSE_FRAMES;
    let lerp = |a: V3, b: V3, k: f32| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
    let dir = |a: V3, b: V3| {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
        d.map(|v| v / l)
    };
    // Hands (far = right, near = left), the feet's stride, and the tool.
    let (hands, stride): ([V3; 2], f32) = match pose {
        Pose::Chop | Pose::Pick => {
            // The hands on the haft, the haft's direction (in x–z), from raised to the strike.
            let (h, u) = [([1.7, 2.0, 7.3], [-0.6, 0.0, 0.8]), ([3.0, 2.0, 6.2], [0.5, 0.0, 0.87]), ([3.3, 2.0, 3.7], [0.82, 0.0, -0.57])][f];
            let head = [h[0] + u[0] * 2.4, h[1], h[2] + u[2] * 2.4];
            s.rod(Beam, o([h[0] - u[0] * 0.4, h[1], h[2] - u[2] * 0.4]), o(head), 0.22).tone(2);
            // The cutting edge leads the swing: perpendicular to the haft, ahead of it.
            let e = [u[2], 0.0, -u[0]];
            if pose == Pose::Chop {
                s.obox(Iron, o([head[0] + e[0] * 0.3, head[1], head[2] + e[2] * 0.3]), u, [0.42, 0.13, 0.66], 0.0).tone(2);
            } else {
                for k in [1.0, -1.0] {
                    let tip = [head[0] + e[0] * 1.15 * k - u[0] * 0.3, head[1], head[2] + e[2] * 1.15 * k - u[2] * 0.3];
                    s.rod(Iron, o(head), o(tip), 0.19).tone(1);
                }
            }
            ([[h[0], 1.85, h[2]], [h[0] - u[0] * 0.5, 2.15, h[2] - u[2] * 0.5]], 0.5)
        }
        Pose::Dig => {
            // The blade in the ground, levering, lifting a clod.
            let (top, blade) = [([3.3, 2.1, 5.4], [4.0, 2.0, 0.7]), ([2.8, 2.1, 5.0], [4.4, 2.0, 0.9]), ([3.1, 2.0, 4.0], [5.3, 2.0, 2.4])][f];
            let u = dir(top, blade);
            s.rod(Beam, o(top), o(blade), 0.2).tone(2);
            s.rod(Beam, o(lerp(top, blade, -0.08)), o([top[0], top[1] + 0.001, top[2] + 0.05]), 0.28).tone(1);
            s.obox(Iron, o([blade[0] + u[0] * 0.45, blade[1], blade[2] + u[2] * 0.45]), u, [0.62, 0.52, 0.1], 0.0).tone(2);
            if f > 0 {
                s.ellipsoid(Dirt, o([blade[0] + u[0] * 0.5, blade[1], blade[2] + u[2] * 0.5 + 0.3]), [0.4, 0.38, 0.28]).tone(0);
            }
            ([lerp(top, blade, 0.05), lerp(top, blade, 0.4)], 0.4)
        }
        Pose::Fish => {
            let butt = [2.3, 2.1, 3.3];
            let tip = [[6.2, 2.2, 7.4], [6.3, 2.2, 6.9], [6.1, 2.2, 7.7]][f];
            s.rod(Beam, o(butt), o(tip), 0.15).tone(1);
            s.rod(Plaster, o(tip), o([tip[0] + 0.4, 2.2, 0.05]), 0.1).tone(2);
            ([lerp(butt, tip, 0.12), lerp(butt, tip, 0.3)], 0.25)
        }
        Pose::Reap => {
            // The scythe swung about the body from the right to the left.
            let a = [-0.75, 0.0, 0.75][f];
            let turn = |p: V3| {
                let (sn, c) = (a as f32).sin_cos();
                let (dx, dy) = (p[0] - 2.0, p[1] - 2.0);
                [2.0 + dx * c - dy * sn, 2.0 + dx * sn + dy * c, p[2]]
            };
            let (top, foot) = ([1.6, 1.4, 5.0], [3.9, 2.4, 0.7]);
            s.rod(Beam, o(turn(top)), o(turn(foot)), 0.19).tone(2);
            s.rod(Beam, o(turn(lerp(top, foot, 0.45))), o(turn([2.9, 2.6, 3.3])), 0.15).tone(1);
            // The blade runs off to the left of the snath, along the ground, curving back.
            let tip = turn([3.4, 4.6, 0.45]);
            let mid = turn([3.9, 3.6, 0.55]);
            s.bar(Iron, o(turn(foot)), o(mid), 0.45, 0.1).tone(3);
            s.bar(Iron, o(mid), o(tip), 0.32, 0.1).tone(3);
            ([turn(lerp(top, foot, 0.1)), turn([2.9, 2.6, 3.3])], 0.6)
        }
        Pose::Sow => {
            // The seed bag on the right hip; the left hand casts in an arc.
            s.ellipsoid(Canvas, o([2.3, 0.55, 3.0]), [0.6, 0.45, 0.7]).tone(1);
            s.rod(Bark, o([2.3, 0.7, 3.6]), o([2.0, 3.0, 5.0]), 0.06).tone(0);
            let hand = [[1.2, 3.6, 3.1], [3.0, 3.7, 3.9], [3.6, 4.2, 5.0]][f];
            if f == 2 {
                for k in 0..7 {
                    let (dx, dy, dz) = ((k % 3) as f32 * 0.55, (k / 3) as f32 * 0.5, -(k % 4) as f32 * 0.45);
                    s.ellipsoid(Grain, o([4.2 + dx, 4.0 + dy, 4.6 + dz]), [0.17, 0.17, 0.17]).tone(2);
                }
            }
            ([[2.3, 0.9, 3.4], hand], if f == 1 { 0.6 } else { -0.3 })
        }
        Pose::Shoot => {
            // Bow held out in the left hand, the right drawing the string to the chin.
            let grip = [4.1, 2.7, 5.0];
            let (upper, lower) = ([3.4, 2.7, 7.5], [3.4, 2.7, 2.5]);
            for (mid, end) in [([4.0, 2.7, 6.3], upper), ([4.0, 2.7, 3.7], lower)] {
                s.rod(Bark, o(grip), o(mid), 0.17).tone(1);
                s.rod(Bark, o(mid), o(end), 0.14).tone(1);
            }
            let draw = [[3.0, 2.7, 5.0], [2.3, 2.7, 5.1], [3.35, 2.7, 5.0]][f];
            s.rod(Plaster, o(upper), o(draw), 0.06).tone(2);
            s.rod(Plaster, o(draw), o(lower), 0.06).tone(2);
            if f < 2 {
                s.rod(Beam, o(draw), o([4.9, 2.7, 5.0]), 0.09).tone(2);
                s.ellipsoid(Iron, o([5.0, 2.7, 5.0]), [0.26, 0.13, 0.13]).tone(2);
            }
            let back = if f == 2 { [1.9, 2.3, 5.3] } else { draw };
            ([back, grip], 0.45)
        }
    };
    figure(&mut s, OFF, hands, stride);
    s
}

/// The body of [`person`] shifted by `off`, its hands at `hands` (right, left; person coordinates)
/// and its feet `stride` apart along x (the left one forward).
fn figure(s: &mut Scene, off: f32, hands: [V3; 2], stride: f32) {
    let o = |p: V3| [p[0] + off, p[1] + off, p[2]];
    for (y, st) in [(1.5, -stride), (2.5, stride)] {
        let foot = [2.0 + st * 0.75, y, 0.45];
        s.rod(Trousers, o([2.0, y, 2.3]), o(foot), 0.42);
        s.ellipsoid(Boots, o([foot[0] + 0.2, y, 0.3]), [0.62, 0.42, 0.32]);
    }
    s.rounded(Shirt, o([1.05, 1.0, 2.1]), o([2.95, 3.0, 5.0]), 0.4);
    for (y, hand) in [(0.65, hands[0]), (3.35, hands[1])] {
        // Upper arm and forearm, the elbow out to the side.
        let shoulder = [2.0, y, 4.5];
        let elbow = [(shoulder[0] + hand[0]) / 2.0 - 0.15, (shoulder[1] + hand[1]) / 2.0 + (y - 2.0) * 0.35, (shoulder[2] + hand[2]) / 2.0 - 0.2];
        s.rod(Shirt, o(shoulder), o(elbow), 0.38);
        s.rod(Shirt, o(elbow), o(hand), 0.34);
        s.ellipsoid(Skin, o(hand), [0.3, 0.3, 0.3]);
    }
    s.ellipsoid(Skin, o([2.05, 2.0, 6.0]), [0.95, 0.92, 1.05]);
    s.ellipsoid(Hair, o([1.8, 2.0, 6.45]), [0.98, 0.98, 0.82]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::voxelize;

    #[test]
    fn every_model_has_something_and_buildings_have_yards() {
        for t in Theme::ALL {
            for (name, sc) in all(t) {
                assert!(voxelize(&sc, 1).count() > 10, "{name} ({t:?}) is nearly empty");
            }
            for (name, sc) in buildings(t) {
                assert!(sc.yard.is_some(), "{name} ({t:?}) has no yard");
                assert_eq!(sc.theme, t, "{name}");
            }
        }
    }

    #[test]
    fn same_names_and_sizes_as_the_catalog() {
        for t in Theme::ALL {
            for ((n, sc), (m, model)) in buildings(t).iter().zip(crate::catalog::buildings()) {
                assert_eq!(*n, m);
                assert_eq!((sc.w, sc.d, sc.h), (model.w, model.d, model.h), "{n} ({t:?})");
                let default = buildings(Theme::Default).into_iter().find(|(d, _)| d == n).unwrap().1;
                assert_eq!(sc.margin, default.margin, "{n} ({t:?}) keeps the yard margin");
            }
        }
    }

    #[test]
    fn emitters_sit_on_what_gives_off_their_smoke_or_fire() {
        use crate::shape::{Emit, Field};
        for t in Theme::ALL {
            for (name, sc) in buildings(t) {
                let f = Field::new(&sc);
                for e in &sc.emitters {
                    let [x, y, z] = e.at;
                    assert!(x > 0.0 && y > 0.0 && x < sc.w as f32 && y < sc.d as f32 && z < sc.h as f32, "{name} ({t:?}): {e:?} outside the model");
                    match e.kind {
                        // Rising things leave from a solid top with open sky above.
                        Emit::Smoke | Emit::Soot | Emit::Steam => {
                            let under = [0.3, 0.6, 0.9, 1.2].iter().any(|dz| f.mat_at([x, y, z - dz]).is_some());
                            assert!(under, "{name} ({t:?}): nothing under {e:?}");
                            assert!(f.mat_at([x, y, z + 1.5]).is_none(), "{name} ({t:?}): {e:?} is covered");
                        }
                        // Fire, sparks and chips start at a surface.
                        Emit::Glow | Emit::Sparks | Emit::Dust => {
                            assert!(f.dist([x, y, z]).abs() < 1.0, "{name} ({t:?}): {e:?} floats ({})", f.dist([x, y, z]));
                        }
                    }
                }
            }
            let has = |n: &str, k: Emit| buildings(t).into_iter().any(|(m, sc)| m == n && sc.emitters.iter().any(|e| e.kind == k));
            for (n, k) in [("bakery", Emit::Smoke), ("bakery", Emit::Glow), ("iron_smelter", Emit::Soot), ("brewery", Emit::Steam), ("toolmaker", Emit::Sparks), ("sawmill", Emit::Dust)] {
                assert!(has(n, k), "{t:?}: the {n} gives off no {k:?}");
            }
        }
    }

    #[test]
    fn the_saw_blade_turns_and_comes_round_after_a_quarter_turn() {
        // Voxels (fine, as the game bakes the smooth styles) that differ between two models.
        fn differ(a: &crate::Model, b: &crate::Model) -> usize {
            let mut n = 0;
            for z in 0..a.h {
                for y in 0..a.d {
                    for x in 0..a.w {
                        n += (a.get(x, y, z) != b.get(x, y, z)) as usize;
                    }
                }
            }
            n
        }
        let fine = |sc: Scene| voxelize(&sc, 3);
        for t in Theme::ALL {
            let first = fine(sawmill_frame(t, 0));
            assert_eq!(differ(&first, &fine(sawmill(t))), 0, "{t:?}: frame 0 is not the sawmill");
            for f in 1..SAW_FRAMES {
                assert!(differ(&first, &fine(sawmill_frame(t, f))) > 20, "{t:?}: frame {f} looks like frame 0");
            }
            // A whole cycle on, the blade looks as it started, so the frames loop without a jump.
            let round = fine(sawmill_turned(t, SAW_CYCLE));
            assert!(differ(&first, &round) < 8, "{t:?}: the blade doesn't repeat after {SAW_CYCLE} rad");
        }
        let (a, b) = (crate::catalog::sawmill(), crate::catalog::sawmill_frame(SAW_FRAMES / 2));
        assert!(differ(&a, &b) > 0, "the voxel sawmill's blade doesn't turn");
        assert_eq!(differ(&a, &crate::catalog::sawmill_frame(0)), 0);
    }

    #[test]
    fn every_mill_has_its_hub_where_the_sails_turn() {
        // The game draws the sails round catalog::MILL_HUB; the stub must end just behind it.
        let [x, y, z] = crate::catalog::MILL_HUB;
        for t in Theme::ALL {
            let sc = mill(t);
            let f = crate::shape::Field::new(&sc);
            assert!(f.mat_at([x, y - 0.5, z]).is_some(), "{t:?}: no hub at the sails");
            assert!(f.mat_at([x, y + 0.6, z]).is_none(), "{t:?}: something in front of the sails' hub");
        }
    }

    #[test]
    fn workers_stand_and_hold_their_tools() {
        for pose in Pose::ALL {
            for f in 0..POSE_FRAMES {
                let sc = worker(pose, f);
                assert!(voxelize(&sc, 1).count() > 20, "{pose:?} {f}");
                for p in sc.prims.iter().filter(|p| p.mat.is_some()) {
                    let (lo, hi) = p.sdf.aabb();
                    let inside = (0..2).all(|i| lo[i] >= -0.3 && hi[i] <= 10.3) && hi[2] <= 11.3;
                    assert!(inside, "{pose:?} {f}: {:?} leaves the box", p.sdf);
                }
            }
        }
    }

    #[test]
    fn themes_parse_and_cycle() {
        for t in Theme::ALL {
            assert_eq!(Theme::parse(t.name()), Some(t));
        }
        assert_eq!(Theme::Asian.next(), Theme::Default);
    }

    #[test]
    fn shapes_fit_their_grids() {
        // Material poking out of the grid would be cut off by the index (below the ground is fine).
        let mut bad = Vec::new();
        for (name, sc) in Theme::ALL.into_iter().flat_map(|t| all(t).into_iter().map(move |(n, s)| (format!("{n} ({t:?})"), s))) {
            for p in sc.prims.iter().filter(|p| p.mat.is_some()) {
                let (lo, hi) = p.sdf.aabb();
                let size = [sc.w as f32, sc.d as f32, sc.h as f32];
                let inside = (0..3).all(|i| (i == 2 || lo[i] >= -0.6) && hi[i] <= size[i] + 0.6);
                if !inside {
                    bad.push(format!("{name}: {:?} sticks out of {}x{}x{}", p.sdf, sc.w, sc.d, sc.h));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
