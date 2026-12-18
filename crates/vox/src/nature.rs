//! Pig and donkey poses shared by the pixel atlas and the first-person walk.

use crate::Mat::*;
use crate::shape::Scene;

/// Walk frames of an animal; deer have one more, grazing.
pub const WALK_FRAMES: usize = 4;
/// The deer frame with its head down in the grass.
pub const GRAZE: usize = 4;
/// Footprint of the animals (square, so they turn in place).
const PEN: i32 = 8;

/// How far a leg reaches forward in walk frame `frame` (0..4): out, under, back, under.
fn stride(frame: usize) -> f32 {
    match frame % 4 {
        0 => 1.0,
        2 => -1.0,
        _ => 0.0,
    }
}

/// The height (model units) of the top of a pack donkey's pack frame, where the game sets the ware
/// it carries.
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
    let mut s = Scene::new(PEN, PEN, 9);
    let k = Scaled(if young { YOUNG } else { 1.0 });
    let st = stride(frame) * 0.8;
    let y = 4.0;
    for (hx, ly, swing) in [
        (2.5, 3.5, st),
        (2.5, 4.5, -st),
        (5.0, 3.5, -st),
        (5.0, 4.5, st),
    ] {
        let foot = [hx + swing, ly, 0.35];
        s.rod(Hide, k.p([hx, ly, 2.8]), k.p(foot), 0.38 * k.0);
        s.ellipsoid(Dark, k.p([foot[0] + 0.1, ly, 0.3]), k.r([0.42, 0.36, 0.32]))
            .tone(0);
    }
    s.ellipsoid(Hide, k.p([3.7, y, 3.3]), k.r([2.35, 1.1, 1.05]));
    s.ellipsoid(Hide, k.p([3.7, y, 2.8]), k.r([1.9, 0.9, 0.6]))
        .tone(3);
    // Neck with its dark mane, the head, a pale muzzle, ears.
    s.rod(Hide, k.p([5.4, y, 3.7]), k.p([6.1, y, 4.9]), 0.6 * k.0);
    s.rod(Dark, k.p([5.2, y, 4.3]), k.p([5.9, y, 5.5]), 0.24 * k.0)
        .tone(1);
    s.ellipsoid(Hide, k.p([6.55, y, 4.85]), k.r([0.9, 0.58, 0.58]));
    s.ellipsoid(Plaster, k.p([7.25, y, 4.65]), k.r([0.42, 0.48, 0.42]))
        .tone(0);
    for side in [-1.0, 1.0] {
        s.rod(
            Hide,
            k.p([6.1, y + side * 0.35, 5.3]),
            k.p([5.8, y + side * 0.75, 6.6]),
            0.2 * k.0,
        )
        .tone(1);
    }
    s.rod(Dark, k.p([1.45, y, 3.5]), k.p([1.05, y, 2.1]), 0.15 * k.0)
        .tone(1);
    s
}

/// A pink pig facing +x in walk frame `frame` (0..4), trotting on short legs; a `young` one (a
/// piglet) smaller. Kept in the pig farm's pens.
pub fn pig(frame: usize, young: bool) -> Scene {
    let mut s = Scene::new(PEN, PEN, 4);
    let k = Scaled(if young { YOUNG } else { 1.0 });
    let st = stride(frame) * 0.45;
    let y = 4.0;
    for (hx, ly, swing) in [
        (2.6, 3.45, st),
        (2.6, 4.55, -st),
        (5.0, 3.45, -st),
        (5.0, 4.55, st),
    ] {
        let foot = [hx + swing, ly, 0.2];
        s.rod(Pig, k.p([hx, ly, 1.3]), k.p(foot), 0.28 * k.0)
            .tone(0);
        s.ellipsoid(
            Dark,
            k.p([foot[0] + 0.05, ly, 0.15]),
            k.r([0.28, 0.25, 0.18]),
        )
        .tone(1);
    }
    s.ellipsoid(Pig, k.p([3.8, y, 1.7]), k.r([2.0, 1.05, 0.95]))
        .tone(2);
    s.ellipsoid(Pig, k.p([5.8, y, 1.85]), k.r([0.75, 0.75, 0.7]))
        .tone(2);
    s.rod(Pig, k.p([6.2, y, 1.72]), k.p([6.75, y, 1.68]), 0.32 * k.0)
        .tone(0);
    for dy in [-0.5, 0.5] {
        s.ellipsoid(Pig, k.p([5.6, y + dy, 2.5]), k.r([0.2, 0.25, 0.3]))
            .tone(1);
    }
    s.rod(Pig, k.p([1.85, y, 2.0]), k.p([1.55, y, 2.3]), 0.1 * k.0)
        .tone(1);
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::voxelize;

    #[test]
    fn pack_donkey_walk_frames_are_solid_and_reach_the_ground() {
        for f in 0..WALK_FRAMES {
            let m = voxelize(&pack_donkey(f), 3);
            assert!(m.count() > 15, "donkey frame {f}: {}", m.count());
            for west in [false, true] {
                for south in [false, true] {
                    let x = if west { 0..m.w / 2 } else { m.w / 2..m.w };
                    let y = if south { 0..m.d / 2 } else { m.d / 2..m.d };
                    assert!(
                        x.into_iter().any(|x| y.clone().any(|y| m.solid(x, y, 0))),
                        "donkey frame {f}: missing grounded hoof"
                    );
                }
            }
        }
    }
}
