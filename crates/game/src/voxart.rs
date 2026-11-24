//! Scripted 3D art (the `vox` crate), baked into sprites when the game starts, in three styles:
//! the voxel catalog, and the same models as shapes either rendered smooth or built from voxels a
//! third the size. `V` cycles through them and the painted art; `--art <style>` picks one at the
//! start, and `--voxel-sheet out.png` writes every model of the chosen style to a sheet.

use macroquad::prelude::*;
use sim::{BuildingKind, NodeId};
use vox::bake::{bake_tinted, bake_with, BakeOpts, Baked};
use vox::shape::{self, Scene};
use vox::{catalog, models, Mat, Model};

use crate::art::Sprite;

/// Baked pixels per world pixel (at one voxel per model unit). One voxel step is 4 px across, so a
/// 16-voxel footprint (small building) is about 46 world px wide, like the painted sprites.
pub const PX_PER_WORLD: f32 = 2.75;

/// Voxels per model unit in the fine style.
const FINE: i32 = 3;

/// How buildings, trees and people are drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    /// The painted building sprites, with drawn trees and people.
    Painted,
    /// The voxel catalog.
    Voxel,
    /// The shape models rendered smooth.
    Smooth,
    /// The shape models built from voxels a third the size.
    Fine,
}

impl Style {
    pub const ALL: [Style; 4] = [Style::Painted, Style::Voxel, Style::Smooth, Style::Fine];
    /// The styles made from 3D models.
    pub const MODELLED: [Style; 3] = [Style::Voxel, Style::Smooth, Style::Fine];

    pub fn name(self) -> &'static str {
        match self {
            Style::Painted => "painted",
            Style::Voxel => "voxel",
            Style::Smooth => "smooth",
            Style::Fine => "fine",
        }
    }

    pub fn parse(s: &str) -> Option<Style> {
        Style::ALL.into_iter().find(|st| st.name() == s)
    }

    pub fn next(self) -> Style {
        Style::ALL[(Style::ALL.iter().position(|&s| s == self).unwrap_or(0) + 1) % Style::ALL.len()]
    }

}

/// One model baked. Every style gives images of the same size for the same model (fine voxels are
/// smaller, not more pixels).
struct Bake {
    b: Baked,
    /// Sail hub and radius in pixels (the mill).
    sails: Option<((f32, f32), f32)>,
}

impl Bake {
    fn sprite(&self) -> Sprite {
        let s = Sprite::from_rgba(self.b.width, self.b.height, &self.b.rgba, self.b.anchor, PX_PER_WORLD);
        match self.sails {
            Some((hub, r)) => s.with_sails(hub, r),
            None => s,
        }
    }

    fn layer(&self, rgba: &[u8]) -> Sprite {
        Sprite::from_rgba(self.b.width, self.b.height, rgba, self.b.anchor, PX_PER_WORLD)
    }
}

/// A model as voxels (the catalog) and as shapes, so either can be baked.
struct Source {
    voxel: fn() -> Model,
    shape: fn() -> Scene,
}

/// The voxel and shape model of each kind of building.
fn source(kind: BuildingKind) -> Source {
    use BuildingKind::*;
    macro_rules! both {
        ($f:ident) => {
            Source { voxel: catalog::$f, shape: models::$f }
        };
    }
    match kind {
        Headquarters => both!(headquarters),
        Storehouse => both!(storehouse),
        Woodcutter => both!(woodcutter),
        Forester => both!(forester),
        Quarry => both!(quarry),
        Sawmill => both!(sawmill),
        Fisher => both!(fisher),
        Hunter => both!(hunter),
        Well => both!(well),
        Farm => both!(farm),
        Mill => both!(mill),
        Bakery => both!(bakery),
        PigFarm => both!(pig_farm),
        Slaughterhouse => both!(slaughterhouse),
        Brewery => both!(brewery),
        DonkeyBreeder => both!(donkey_breeder),
        CoalMine => both!(coal_mine),
        IronMine => both!(iron_mine),
        GoldMine => both!(gold_mine),
        GraniteMine => both!(granite_mine),
        IronSmelter => both!(iron_smelter),
        Toolmaker => both!(toolmaker),
        Armory => both!(armory),
        Mint => both!(mint),
    }
}

/// Bakes a model in `style` (not [`Style::Painted`]), with the pixels of `tint` separately. The
/// shape scene is only built for the shape styles. `hub` is a voxel-space point to locate in the
/// image (the mill's sails).
fn bake(style: Style, voxel: impl FnOnce() -> Model, scene: impl FnOnce() -> Scene, tint: Option<Mat>, hub: Option<[f32; 3]>) -> Bake {
    let (b, size) = match style {
        Style::Smooth => {
            let sc = scene();
            (shape::render(&sc, tint), (sc.w, sc.d, sc.h))
        }
        Style::Fine => {
            let sc = scene();
            (bake_with(&shape::voxelize(&sc, FINE), tint, BakeOpts { scale: FINE as f32, flat: false }), (sc.w, sc.d, sc.h))
        }
        _ => {
            let m = voxel();
            (bake_tinted(&m, tint), (m.w, m.d, m.h))
        }
    };
    // The sails reach most of the way down the tower.
    let sails = hub.map(|h| (vox::bake::project(&Model::new(size.0, size.1, size.2), h), 12.0 * vox::bake::H));
    Bake { b, sails }
}

/// Runs the jobs on all cores, results in order.
fn parallel<T: Send>(jobs: Vec<Box<dyn FnOnce() -> T + Send + '_>>) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let queue = std::sync::Mutex::new(jobs.into_iter().enumerate().collect::<Vec<_>>());
    let done = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let Some((i, job)) = queue.lock().unwrap().pop() else { break };
                let r = job();
                done.lock().unwrap().push((i, r));
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, r)| r).collect()
}

/// The buildings, and the yards (ground layers) of those that have one.
pub type KindSprites = Vec<(BuildingKind, Sprite)>;

/// Facings of a person, by the quarter turn of the model: lower right, lower left, upper left, upper right.
pub const FACINGS: usize = 4;
pub const FRAMES: usize = 4;
const LEAFY: u32 = 3;
const PINES: u32 = 2;

/// Everything baked in one modelled style.
pub struct ModelArt {
    pub buildings: KindSprites,
    pub yards: KindSprites,
    leafy: Vec<Sprite>,
    pines: Vec<Sprite>,
    /// `[facing][frame]`: the figure, and its shirt alone (drawn tinted on top).
    person: Vec<Vec<(Sprite, Sprite)>>,
}

/// Bakes every model of `style` (the slow part, on all cores; sprites are made afterwards on the
/// main thread).
fn bake_all(style: Style) -> Vec<Bake> {
    type Job<'a> = Box<dyn FnOnce() -> Bake + Send + 'a>;
    let mut jobs: Vec<Job> = Vec::new();
    for k in BuildingKind::ALL {
        let src = source(k);
        let hub = (k == BuildingKind::Mill).then_some(catalog::MILL_HUB);
        jobs.push(Box::new(move || bake(style, src.voxel, src.shape, None, hub)));
    }
    for s in 0..LEAFY {
        jobs.push(Box::new(move || bake(style, || catalog::leafy_tree(s), || models::leafy_tree(s), None, None)));
    }
    for s in 0..PINES {
        jobs.push(Box::new(move || bake(style, || catalog::pine_tree(s), || models::pine_tree(s), None, None)));
    }
    for f in 0..FACINGS as u32 {
        for i in 0..FRAMES {
            jobs.push(Box::new(move || bake(style, || catalog::person(i).rotated(f), || models::person(i).turned(f), Some(Mat::Shirt), None)));
        }
    }
    parallel(jobs)
}

impl ModelArt {
    pub fn load(style: Style) -> ModelArt {
        let bakes = bake_all(style);
        let mut it = bakes.iter();
        let mut buildings = Vec::new();
        let mut yards = Vec::new();
        for k in BuildingKind::ALL {
            let b = it.next().unwrap();
            if let Some(g) = &b.b.ground {
                yards.push((k, b.layer(g)));
            }
            buildings.push((k, b.sprite()));
        }
        let leafy = it.by_ref().take(LEAFY as usize).map(Bake::sprite).collect();
        let pines = it.by_ref().take(PINES as usize).map(Bake::sprite).collect();
        let person = (0..FACINGS)
            .map(|_| {
                it.by_ref()
                    .take(FRAMES)
                    .map(|b| (b.sprite(), b.layer(b.b.tint.as_ref().expect("people are baked with their shirt"))))
                    .collect()
            })
            .collect();
        ModelArt { buildings, yards, leafy, pines, person }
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

/// Every model of `style` on one sheet (no window needed): `roadfolk --art fine --voxel-sheet out.png`.
pub fn write_sheet(path: &str, style: Style) {
    let style = if style == Style::Painted { Style::Voxel } else { style };
    let t = std::time::Instant::now();
    let mut names: Vec<String> = catalog::all().into_iter().map(|(n, _)| n).collect();
    names.extend((1..FACINGS).map(|f| format!("facing {f}")));
    let bakes: Vec<Baked> = {
        let mut v: Vec<Baked> = bake_all(style).into_iter().map(|b| b.b).collect();
        // bake_all gives buildings, trees, then people [facing][frame]: keep the frames of facing 0,
        // then frame 0 of the other facings.
        let people = v.split_off(BuildingKind::ALL.len() + (LEAFY + PINES) as usize);
        let mut people: Vec<Option<Baked>> = people.into_iter().map(Some).collect();
        v.extend((0..FRAMES).map(|i| people[i].take().unwrap()));
        v.extend((1..FACINGS).map(|f| people[f * FRAMES].take().unwrap()));
        v
    };
    let baked_in = t.elapsed();
    let scale = SCALE;
    // Wrap into rows no wider than the sheet.
    const MAX_W: usize = 2400;
    let mut rows: Vec<Vec<&Baked>> = vec![vec![]];
    let mut x = GAP;
    for b in &bakes {
        let w = b.width * scale + GAP;
        if x + w > MAX_W && !rows.last().unwrap().is_empty() {
            rows.push(vec![]);
            x = GAP;
        }
        rows.last_mut().unwrap().push(b);
        x += w;
    }
    let (width, height, _) = compose(&rows, 0, scale, path);
    println!("wrote {path} ({width}x{height}, {} style, baked in {:.2}s): {}", style.name(), baked_in.as_secs_f32(), names.join(", "));
}

/// The same few models in each candidate style, one style per row: `roadfolk --style-sheet out.png`.
pub fn write_style_sheet(path: &str) {
    use vox::bake::bake;
    let voxel = [catalog::woodcutter(), catalog::mill(), catalog::leafy_tree(0), catalog::pine_tree(0), catalog::person(1)];
    let scenes = [("woodcutter", models::woodcutter()), ("mill", models::mill()), ("tree", models::leafy_tree(0)), ("pine", models::pine_tree(0)), ("person", models::person(1))];
    let flat = BakeOpts { scale: 1.0, flat: true };
    let finer = |s: i32| scenes.iter().map(|(_, sc)| bake_with(&shape::voxelize(sc, s), None, BakeOpts { scale: s as f32, flat: false })).collect::<Vec<_>>();
    let styles: Vec<(&str, Vec<Baked>)> = vec![
        ("current", voxel.iter().map(bake).collect()),
        ("A flat colour", voxel.iter().map(|m| bake_with(m, None, flat)).collect()),
        ("B slopes", scenes.iter().map(|(_, sc)| bake_with(&shape::voxelize_sloped(sc), None, flat)).collect()),
        ("C smooth", scenes.iter().map(|(_, sc)| shape::render(sc, None)).collect()),
        ("D 2x voxels", finer(2)),
        ("D 3x voxels", finer(3)),
    ];
    let rows: Vec<Vec<&Baked>> = styles.iter().map(|(_, r)| r.iter().collect()).collect();
    let (width, height, bottoms) = compose(&rows, 220, SCALE, path);
    println!("wrote {path} ({width}x{height})");
    for ((name, _), b) in styles.iter().zip(bottoms) {
        println!("row {name}: bottom at y = {b}");
    }
}

const SCALE: usize = 2;
const GAP: usize = 12;

/// Draws the rows (bottoms aligned, `left` pixels free for labels) at `scale` and writes a PNG.
/// Returns its size and the bottom of each row.
fn compose(rows: &[Vec<&Baked>], left: usize, scale: usize, path: &str) -> (usize, usize, Vec<usize>) {
    let row_w = |r: &[&Baked]| r.iter().map(|b| b.width * scale + GAP).sum::<usize>() + GAP + left;
    let row_h = |r: &[&Baked]| r.iter().map(|b| b.height * scale).max().unwrap_or(0) + GAP;
    let width = rows.iter().map(|r| row_w(r)).max().unwrap_or(0);
    let height = rows.iter().map(|r| row_h(r)).sum::<usize>() + GAP;
    let mut px = vec![0u8; width * height * 4];
    for p in px.chunks_mut(4) {
        p.copy_from_slice(&[96, 138, 64, 255]);
    }
    let mut bottoms = Vec::new();
    let mut bottom = GAP;
    for r in rows {
        bottom += row_h(r);
        bottoms.push(bottom);
        let mut x0 = GAP + left;
        for b in r {
            let y0 = bottom - b.height * scale;
            // The ground layer first, then the model over it (both blended by alpha).
            for layer in b.ground.iter().chain([&b.rgba]) {
                for y in 0..b.height * scale {
                    for x in 0..b.width * scale {
                        let s = ((y / scale) * b.width + x / scale) * 4;
                        let a = layer[s + 3] as u32;
                        let d = ((y0 + y) * width + x0 + x) * 4;
                        for c in 0..3 {
                            px[d + c] = ((layer[s + c] as u32 * a + px[d + c] as u32 * (255 - a)) / 255) as u8;
                        }
                    }
                }
            }
            x0 += b.width * scale + GAP;
        }
    }
    // Image::export_png flips rows (it expects GL screen data), so hand it the image upside down.
    let row = width * 4;
    let flipped: Vec<u8> = px.chunks(row).rev().flatten().copied().collect();
    Image { bytes: flipped, width: width as u16, height: height as u16 }.export_png(path);
    (width, height, bottoms)
}

#[cfg(test)]
mod focus {
    use super::*;

    /// Close-ups of chosen models in each modelled style: `FOCUS=out.png cargo test focus -- --ignored`.
    #[test]
    #[ignore]
    fn focus_sheet() {
        let Ok(path) = std::env::var("FOCUS") else { return };
        // FOCUS_CLOSE=Bakery,Fisher: only those buildings, larger, no trees.
        let only = std::env::var("FOCUS_CLOSE").ok();
        let close = only.is_some();
        let kinds: Vec<BuildingKind> = match &only {
            Some(names) => BuildingKind::ALL.iter().copied().filter(|k| names.split(',').any(|n| n == format!("{k:?}"))).collect(),
            None => vec![BuildingKind::GraniteMine, BuildingKind::Quarry, BuildingKind::Bakery, BuildingKind::Fisher],
        };
        let rows: Vec<Vec<Baked>> = Style::MODELLED
            .iter()
            .map(|&st| {
                let mut r: Vec<Baked> = kinds.iter().map(|&k| { let s = source(k); bake(st, s.voxel, s.shape, None, None).b }).collect();
                for i in 0..if close { 0 } else { 2 } {
                    r.push(bake(st, move || catalog::leafy_tree(i), move || models::leafy_tree(i), None, None).b);
                }
                r
            })
            .collect();
        let refs: Vec<Vec<&Baked>> = rows.iter().map(|r| r.iter().collect()).collect();
        compose(&refs, 0, if close { 5 } else { 3 }, &path);
    }
}
