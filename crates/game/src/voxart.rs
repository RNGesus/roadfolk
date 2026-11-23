//! Scripted voxel art (the `vox` crate), baked into sprites when the game starts.
//! Toggle with `V` or start with `--voxels`; `--voxel-sheet out.png` writes every model to a sheet.

use macroquad::prelude::*;
use sim::{BuildingKind, NodeId};
use vox::bake::{bake, bake_tinted, Baked};
use vox::{catalog, Mat};

use crate::art::Sprite;

/// Baked pixels per world pixel. One voxel step is 4 px across, so a 16-voxel footprint
/// (small building) is about 46 world px wide, like the painted sprites.
pub const PX_PER_WORLD: f32 = 2.75;

fn sprite(b: &Baked) -> Sprite {
    Sprite::from_rgba(b.width, b.height, &b.rgba, b.anchor)
}

pub fn building_sprites() -> Vec<(BuildingKind, Sprite)> {
    [
        (BuildingKind::Woodcutter, catalog::woodcutter()),
        (BuildingKind::Sawmill, catalog::sawmill()),
        (BuildingKind::Headquarters, catalog::headquarters()),
    ]
    .into_iter()
    .map(|(k, m)| (k, sprite(&bake(&m))))
    .collect()
}

/// Facings of a person, by the quarter turn of the model: lower right, lower left, upper left, upper right.
pub const FACINGS: usize = 4;
pub const FRAMES: usize = 4;

pub struct VoxArt {
    leafy: Vec<Sprite>,
    pines: Vec<Sprite>,
    /// `[facing][frame]`: the figure, and its shirt alone (drawn tinted on top).
    person: Vec<Vec<(Sprite, Sprite)>>,
}

impl VoxArt {
    pub fn load() -> VoxArt {
        let leafy = (0..3).map(|s| sprite(&bake(&catalog::leafy_tree(s)))).collect();
        let pines = (0..2).map(|s| sprite(&bake(&catalog::pine_tree(s)))).collect();
        let person = (0..FACINGS)
            .map(|f| {
                (0..FRAMES)
                    .map(|i| {
                        let b = bake_tinted(&catalog::person(i).rotated(f as u32), Some(Mat::Shirt));
                        let shirt = Sprite::from_rgba(b.width, b.height, b.tint.as_ref().unwrap(), b.anchor);
                        (sprite(&b), shirt)
                    })
                    .collect()
            })
            .collect();
        VoxArt { leafy, pines, person }
    }

    pub fn tree(&self, n: NodeId, pine: bool) -> &Sprite {
        let set = if pine { &self.pines } else { &self.leafy };
        &set[(n.wrapping_mul(2654435761) >> 7) as usize % set.len()]
    }

    /// The figure for a walker heading along `dir` (screen space), at walk phase `phase` (0..1 per
    /// stride pair); standing still uses the passing pose.
    pub fn person(&self, dir: Vec2, moving: bool, phase: f32) -> &(Sprite, Sprite) {
        let facing = match (dir.x >= 0.0, dir.y < -0.05) {
            (true, false) => 0, // lower right (+x)
            (false, false) => 1, // lower left (+y)
            (false, true) => 2, // upper left (-x)
            (true, true) => 3,  // upper right (-y)
        };
        let frame = if moving { (phase.rem_euclid(1.0) * FRAMES as f32) as usize % FRAMES } else { 1 };
        &self.person[facing][frame]
    }
}

/// Every model on one sheet (2× pixels, no window needed): `roadfolk --voxel-sheet out.png`.
pub fn write_sheet(path: &str) {
    let mut items: Vec<(String, Baked)> = catalog::all().into_iter().map(|(n, m)| (n, bake(&m))).collect();
    for f in 1..FACINGS {
        items.push((format!("facing {f}"), bake(&catalog::person(0).rotated(f as u32))));
    }
    const SCALE: usize = 2;
    const GAP: usize = 12;
    let width = items.iter().map(|(_, b)| b.width * SCALE + GAP).sum::<usize>() + GAP;
    let height = items.iter().map(|(_, b)| b.height * SCALE).max().unwrap_or(0) + 2 * GAP;
    let mut px = vec![0u8; width * height * 4];
    for p in px.chunks_mut(4) {
        p.copy_from_slice(&[96, 138, 64, 255]);
    }
    let mut x0 = GAP;
    for (_, b) in &items {
        let y0 = height - GAP - b.height * SCALE;
        for y in 0..b.height * SCALE {
            for x in 0..b.width * SCALE {
                let s = ((y / SCALE) * b.width + x / SCALE) * 4;
                let a = b.rgba[s + 3] as u32;
                if a == 0 {
                    continue;
                }
                let d = ((y0 + y) * width + x0 + x) * 4;
                px[d..d + 3].copy_from_slice(&b.rgba[s..s + 3]);
            }
        }
        x0 += b.width * SCALE + GAP;
    }
    // Image::export_png flips rows (it expects GL screen data), so hand it the image upside down.
    let row = width * 4;
    let flipped: Vec<u8> = px.chunks(row).rev().flatten().copied().collect();
    Image { bytes: flipped, width: width as u16, height: height as u16 }.export_png(path);
    let names: Vec<&str> = items.iter().map(|(n, _)| n.as_str()).collect();
    println!("wrote {path} ({width}x{height}): {}", names.join(", "));
}
