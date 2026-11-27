//! Scripted 3D art (the `vox` crate), baked into sprites when the game starts, in three styles:
//! the voxel catalog, and the same models as shapes either rendered smooth or built from voxels a
//! third the size. `V` cycles through them and the painted art; `--art <style>` picks one at the
//! start, and `--voxel-sheet out.png` writes every model of the chosen style to a sheet.

use macroquad::prelude::*;
use sim::{BuildingKind, NodeId};
use vox::bake::{bake_tinted, bake_with, BakeOpts, Baked};
use vox::shape::{self, Scene};
use vox::models::{Pose, POSE_FRAMES, SAW_CYCLE, SAW_FRAMES};
use vox::nature::{self, Decor, DECOR_SEEDS, GRAZE, RUBBLE_SEEDS, STONE_SIZES, WALK_FRAMES};
use vox::props::{self, FIELD_STAGES, FLAG_FRAMES, SAIL_FRAMES, WARES, WARE_DETAIL};
use vox::{build, catalog, models, Mat, Model, Theme};
use std::cell::RefCell;
use std::collections::HashMap;

use crate::art::Sprite;

/// Baked pixels per world pixel (at one voxel per model unit). One voxel step is 4 px across, so a
/// 16-voxel footprint (small building) is about 46 world px wide, like the painted sprites.
pub const PX_PER_WORLD: f32 = 2.75;

/// Voxels per model unit in the fine style.
const FINE: i32 = 3;

/// How buildings, trees and people are drawn.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Style {
    /// The painted building sprites, with drawn trees and people.
    Painted,
    /// Chunky illustrated sprites from the settlement concept.
    Illustrated,
    /// The voxel catalog.
    Voxel,
    /// The shape models rendered smooth.
    Smooth,
    /// The shape models built from voxels a third the size.
    Fine,
}

impl Style {
    pub const ALL: [Style; 5] = [Style::Painted, Style::Voxel, Style::Smooth, Style::Fine, Style::Illustrated];
    /// The styles made from 3D models.
    pub const MODELLED: [Style; 3] = [Style::Voxel, Style::Smooth, Style::Fine];

    pub fn name(self) -> &'static str {
        match self {
            Style::Painted => "painted",
            Style::Illustrated => "illustrated",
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
}

impl Bake {
    fn sprite(&self) -> Sprite {
        Sprite::from_rgba(self.b.width, self.b.height, &self.b.rgba, self.b.anchor, PX_PER_WORLD)
    }

    fn layer(&self, rgba: &[u8]) -> Sprite {
        Sprite::from_rgba(self.b.width, self.b.height, rgba, self.b.anchor, PX_PER_WORLD)
    }
}

/// A model as voxels (the catalog) and as shapes, so either can be baked.
struct Source {
    voxel: fn() -> Model,
    shape: fn(Theme) -> Scene,
}

impl Source {
    /// The voxel model in `theme`: the hand-made catalog model for the default theme, the shape
    /// model turned into voxels of the normal size for the others.
    fn voxel_in(&self, theme: Theme) -> impl FnOnce() -> Model + Send {
        let (voxel, shape) = (self.voxel, self.shape);
        move || if theme == Theme::Default { voxel() } else { shape::voxelize(&shape(theme), 1) }
    }

    fn shape_in(&self, theme: Theme) -> impl FnOnce() -> Scene + Send {
        let shape = self.shape;
        move || shape(theme)
    }
}

/// The voxel model of a tree (`pine` or broadleaf) in `theme`, as [`Source::voxel_in`].
fn tree_voxel(theme: Theme, pine: bool, seed: u32) -> Model {
    match (theme, pine) {
        (Theme::Default, false) => catalog::leafy_tree(seed),
        (Theme::Default, true) => catalog::pine_tree(seed),
        (t, false) => shape::voxelize(&models::tree(t, seed), 1),
        (t, true) => shape::voxelize(&models::pine(t, seed), 1),
    }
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
        // Live animals walk in the pens (see `herds`); the menu icons show the full ones.
        PigFarm => Source { voxel: catalog::pig_farm_pens, shape: models::pig_farm_pens },
        Slaughterhouse => both!(slaughterhouse),
        Brewery => both!(brewery),
        DonkeyBreeder => Source { voxel: catalog::donkey_breeder_pens, shape: models::donkey_breeder_pens },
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
/// shape scene is only built for the shape styles.
fn bake(style: Style, voxel: impl FnOnce() -> Model, scene: impl FnOnce() -> Scene, tint: Option<Mat>) -> Bake {
    let b = match style {
        Style::Smooth => shape::render(&scene(), tint),
        Style::Fine => bake_with(&shape::voxelize(&scene(), FINE), tint, BakeOpts { scale: FINE as f32, flat: false }),
        _ => bake_tinted(&voxel(), tint),
    };
    Bake { b }
}

/// The [`STAGES`] construction stages of a building of `kind`, each shown from the middle of its
/// share of the work.
fn bake_stages(style: Style, theme: Theme, kind: BuildingKind) -> Vec<Bake> {
    type Job<'a> = Box<dyn FnOnce() -> Bake + Send + 'a>;
    let src = source(kind);
    let ts = (0..STAGES).map(|i| (i as f32 + 0.5) / STAGES as f32);
    let fine = BakeOpts { scale: FINE as f32, flat: false };
    let bake = |b: Baked| Bake { b };
    let jobs: Vec<Job> = match style {
        Style::Smooth => {
            let sc = (src.shape)(theme);
            ts.map(|t| -> Job {
                let sc = sc.clone();
                Box::new(move || bake(shape::render(&build::stage_scene(&sc, t), None)))
            }).collect()
        }
        Style::Fine => {
            let m = shape::voxelize(&(src.shape)(theme), FINE);
            ts.map(|t| -> Job {
                let m = m.clone();
                Box::new(move || bake(bake_with(&build::stage_model(&m, t, FINE, theme), None, fine)))
            }).collect()
        }
        _ => {
            let m = src.voxel_in(theme)();
            ts.map(|t| -> Job {
                let m = m.clone();
                Box::new(move || bake(bake_tinted(&build::stage_model(&m, t, 1, theme), None)))
            }).collect()
        }
    };
    parallel(jobs)
}

/// Runs the jobs one after another, results in order (the browser build has no threads).
#[cfg(target_arch = "wasm32")]
pub(crate) fn parallel<T: Send>(jobs: Vec<Box<dyn FnOnce() -> T + Send + '_>>) -> Vec<T> {
    jobs.into_iter().map(|job| job()).collect()
}

/// Runs the jobs on all cores, results in order.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn parallel<T: Send>(jobs: Vec<Box<dyn FnOnce() -> T + Send + '_>>) -> Vec<T> {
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
/// Different stone piles of each size.
const STONE_SEEDS: u32 = 2;
/// Deer frames: walking, then grazing.
const DEER_FRAMES: usize = GRAZE + 1;

/// Construction stages of each building (see [`vox::build`]).
pub const STAGES: usize = 8;

/// How much larger than true to scale wares are drawn in the world.
const WARE_ENLARGE: f32 = 1.35;

/// Frames per second of a waving flag.
const FLAG_FPS: f32 = 5.0;

/// Everything baked in one modelled style and theme.
pub struct ModelArt {
    style: Style,
    theme: Theme,
    pub buildings: KindSprites,
    pub yards: KindSprites,
    leafy: Vec<Sprite>,
    pines: Vec<Sprite>,
    /// `[facing][frame]`: the figure, and its shirt alone (drawn tinted on top).
    person: Vec<Vec<(Sprite, Sprite)>>,
    /// `[seed][size]`: stone piles, from a few stones to a full heap.
    stones: Vec<Vec<Sprite>>,
    /// Pieces of rubble laid between neighbouring stone piles.
    rubble: Vec<Sprite>,
    /// `[stag][facing][frame]`: hinds and stags, walking or grazing.
    deer: Vec<Vec<Vec<Sprite>>>,
    /// `[facing][frame]`: the carriers' pack donkeys.
    donkey: Vec<Vec<Sprite>>,
    /// The wares at the game's size, by [`WARES`] index, and larger for the HUD.
    wares: Vec<Sprite>,
    ware_icons: Vec<Sprite>,
    /// [`FLAG_FRAMES`] frames of a waving flag: the flag, and its cloth alone (drawn in the owner's
    /// colour on top).
    flags: Vec<(Sprite, Sprite)>,
    /// [`FIELD_STAGES`] grain fields growing: the plants, and the soil (drawn under roads).
    fields: Vec<(Sprite, Sprite)>,
    /// [`SAIL_FRAMES`] frames of the mill's sails turning by one blade, laid over the mill.
    sails: Vec<Sprite>,
    /// Blades of the sails (the turn the frames cover is one blade's).
    blades: usize,
    /// [`SAW_FRAMES`] frames of the whole sawmill with its blade turned by a quarter turn (the
    /// bench and log stand in front of the blade, so it can't be laid over like the sails).
    saw: Vec<Sprite>,
    /// `[donkey * 2 + young][facing][frame]`: pigs and donkeys walking in their pens.
    herd: Vec<Vec<Vec<Sprite>>>,
    /// `[pose][facing][frame]`: workers at work, and their shirts.
    workers: Vec<Vec<Vec<(Sprite, Sprite)>>>,
    /// `[kind][seed]`: decoration on open land, by [`Decor::ALL`] index.
    decor: Vec<Vec<Sprite>>,
    /// [`STAGES`] sprites of each kind of building going up, baked when one is first built.
    stages: RefCell<HashMap<BuildingKind, Vec<Sprite>>>,
}

/// A shape scene baked in `style`, voxelized one cell per unit for the voxel style (stones have no
/// hand-made catalog model).
fn bake_scene(style: Style, scene: impl Fn() -> Scene + Send) -> Bake {
    bake(style, || shape::voxelize(&scene(), 1), &scene, None)
}

/// Like [`bake_scene`], with the pixels of `tint` separately (a worker's shirt, a flag's cloth).
fn bake_scene_tinted(style: Style, scene: impl Fn() -> Scene + Send, tint: Mat) -> Bake {
    bake(style, || shape::voxelize(&scene(), 1), &scene, Some(tint))
}

/// The style to bake thin things in (flag cloth, sails, the tools of workers at work): whole
/// voxels lose them, so the voxel style builds them from fine voxels like wares.
fn thin(style: Style) -> Style {
    if style == Style::Voxel { Style::Fine } else { style }
}

/// Ware `i` in `theme` (modelled [`WARE_DETAIL`] times finer): at the game's pixel density, or for
/// an `icon` at the density of its detail (sharper when drawn large in the HUD). Wares are too small
/// for voxels of a whole unit, so the voxel and fine styles both build them from voxels of one
/// detail unit.
fn bake_ware(style: Style, theme: Theme, i: usize, icon: bool) -> Bake {
    let sc = props::ware(theme, i);
    // In the world a little larger than true to scale, so they read next to the people.
    let scale = if icon { 1.0 } else { WARE_DETAIL / WARE_ENLARGE };
    let b = match style {
        Style::Smooth => shape::render_at(&sc, None, scale),
        _ => bake_with(&shape::voxelize(&sc, 1), None, BakeOpts { scale, flat: false }),
    };
    Bake { b }
}

/// Facing index of a walker heading along `dir` (screen space): lower right (+x), lower left (+y),
/// upper left (-x), upper right (-y), as [`FACINGS`].
pub(crate) fn facing(dir: Vec2) -> usize {
    match (dir.x >= 0.0, dir.y < -0.05) {
        (true, false) => 0,
        (false, false) => 1,
        (false, true) => 2,
        (true, true) => 3,
    }
}

/// The walk phase (0..1 per stride pair: two steps between nodes) of a walker `progress` (0..1)
/// of the way through a step with `left` steps of its path to go after it. The steps left
/// count down by one a step, so the feet alternate on every step, whichever way the road runs
/// (node ids don't: a step can change one by an even number).
pub(crate) fn walk_phase(left: usize, progress: f32) -> f32 {
    ((left % 2) as f32 + progress) / 2.0
}

/// The walk frame at `phase` (0..1 per stride pair); standing still uses the passing pose.
pub(crate) fn walk_frame(moving: bool, phase: f32) -> usize {
    if moving {
        (phase.rem_euclid(1.0) * WALK_FRAMES as f32) as usize % WALK_FRAMES
    } else {
        1
    }
}

/// Bakes every model of `style` (the slow part, on all cores; sprites are made afterwards on the
/// main thread).
fn bake_all(style: Style, theme: Theme) -> Vec<Bake> {
    type Job<'a> = Box<dyn FnOnce() -> Bake + Send + 'a>;
    let mut jobs: Vec<Job> = Vec::new();
    for k in BuildingKind::ALL {
        let src = source(k);
        jobs.push(Box::new(move || bake(style, src.voxel_in(theme), src.shape_in(theme), None)));
    }
    for s in 0..LEAFY {
        jobs.push(Box::new(move || bake(style, || tree_voxel(theme, false, s), || models::tree(theme, s), None)));
    }
    for s in 0..PINES {
        jobs.push(Box::new(move || bake(style, || tree_voxel(theme, true, s), || models::pine(theme, s), None)));
    }
    for f in 0..FACINGS as u32 {
        for i in 0..FRAMES {
            jobs.push(Box::new(move || bake(style, || catalog::person(i).rotated(f), || models::person(i).turned(f), Some(Mat::Shirt))));
        }
    }
    for seed in 0..STONE_SEEDS {
        for size in 0..STONE_SIZES {
            jobs.push(Box::new(move || bake_scene(style, move || nature::stones(theme, size, seed))));
        }
    }
    for seed in 0..RUBBLE_SEEDS {
        jobs.push(Box::new(move || bake_scene(style, move || nature::rubble(theme, seed))));
    }
    for stag in [false, true] {
        for f in 0..FACINGS as u32 {
            for i in 0..DEER_FRAMES {
                jobs.push(Box::new(move || bake(style, || catalog::deer(i, stag).rotated(f), || nature::deer(i, stag).turned(f), None)));
            }
        }
    }
    for f in 0..FACINGS as u32 {
        for i in 0..WALK_FRAMES {
            jobs.push(Box::new(move || bake(style, || catalog::pack_donkey(i).rotated(f), || nature::pack_donkey(i).turned(f), None)));
        }
    }
    // The small things of the settlement (see `ModelArt::load` for the order).
    for icon in [false, true] {
        for i in 0..WARES.len() {
            jobs.push(Box::new(move || bake_ware(style, theme, i, icon)));
        }
    }
    for f in 0..FLAG_FRAMES {
        jobs.push(Box::new(move || bake_scene_tinted(thin(style), move || props::flag(theme, f), Mat::Dye)));
    }
    for k in 0..FIELD_STAGES {
        jobs.push(Box::new(move || bake_scene(style, move || props::field(theme, k))));
    }
    for f in 0..SAIL_FRAMES {
        jobs.push(Box::new(move || bake_scene(thin(style), move || props::sails(theme, f))));
    }
    for pose in Pose::ALL {
        for f in 0..FACINGS as u32 {
            for i in 0..POSE_FRAMES {
                jobs.push(Box::new(move || bake_scene_tinted(thin(style), move || models::worker(pose, i).turned(f), Mat::Shirt)));
            }
        }
    }
    for kind in Decor::ALL {
        for seed in 0..DECOR_SEEDS {
            jobs.push(Box::new(move || bake_scene(style, move || nature::decor(theme, kind, seed))));
        }
    }
    // The sawmill's blade turning (frame 0 is the sawmill itself, baked above).
    for f in 1..SAW_FRAMES {
        let voxel = move || if theme == Theme::Default { catalog::sawmill_frame(f) } else { shape::voxelize(&models::sawmill_frame(theme, f), 1) };
        jobs.push(Box::new(move || bake(style, voxel, move || models::sawmill_frame(theme, f), None)));
    }
    // The pig farm and donkey breeder with their animals, for the menu icons.
    jobs.push(Box::new(move || bake(style, Source { voxel: catalog::pig_farm, shape: models::pig_farm }.voxel_in(theme), move || models::pig_farm(theme), None)));
    jobs.push(Box::new(move || bake(style, Source { voxel: catalog::donkey_breeder, shape: models::donkey_breeder }.voxel_in(theme), move || models::donkey_breeder(theme), None)));
    // Pigs and donkeys in their pens, grown and young.
    for donkey in [false, true] {
        for young in [false, true] {
            for f in 0..FACINGS as u32 {
                for i in 0..WALK_FRAMES {
                    jobs.push(Box::new(move || {
                        let voxel = move || if donkey { catalog::pen_donkey(i, young) } else { catalog::pen_pig(i, young) }.rotated(f);
                        let scene = move || if donkey { nature::donkey(i, young) } else { nature::pig(i, young) }.turned(f);
                        bake(style, voxel, scene, None)
                    }));
                }
            }
        }
    }
    parallel(jobs)
}

impl ModelArt {
    pub fn load(style: Style, theme: Theme) -> ModelArt {
        let bakes = bake_all(style, theme);
        let mut it = bakes.iter();
        let mut buildings = Vec::new();
        let mut yards = Vec::new();
        for k in BuildingKind::ALL {
            let b = it.next().unwrap();
            if let Some(g) = &b.b.ground {
                yards.push((k, b.layer(g)));
            }
            // Smoke, steam, sparks and glow come from where the shape model marks them.
            let sc = source(k).shape_in(theme)();
            let probe = Model::new(sc.w, sc.d, sc.h);
            let emitters = sc.emitters.iter().map(|e| (e.kind, vox::bake::project(&probe, e.at)));
            let size = (b.b.width as f32, b.b.height as f32);
            let ground = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]].map(|p| vox::bake::project(&probe, p));
            buildings.push((k, b.sprite().with_emitters(size, emitters).with_ground(size, ground, sc.pens.clone())));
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
        let mut take = |n: usize| it.by_ref().take(n).map(Bake::sprite).collect::<Vec<_>>();
        let stones = (0..STONE_SEEDS).map(|_| take(STONE_SIZES)).collect();
        let rubble = take(RUBBLE_SEEDS as usize);
        let deer = (0..2).map(|_| (0..FACINGS).map(|_| take(DEER_FRAMES)).collect()).collect();
        let donkey = (0..FACINGS).map(|_| take(WALK_FRAMES)).collect();
        let wares = take(WARES.len());
        let ware_icons = take(WARES.len());
        let with_tint = |b: &Bake| (b.sprite(), b.layer(b.b.tint.as_ref().expect("baked with its tinted layer")));
        let flags = it.by_ref().take(FLAG_FRAMES).map(with_tint).collect();
        let fields = it.by_ref().take(FIELD_STAGES).map(|b| (b.sprite(), b.layer(b.b.ground.as_ref().expect("fields have soil")))).collect();
        let sails: Vec<Sprite> = it.by_ref().take(SAIL_FRAMES).map(Bake::sprite).collect();
        let workers = Pose::ALL.iter().map(|_| (0..FACINGS).map(|_| it.by_ref().take(POSE_FRAMES).map(with_tint).collect()).collect()).collect();
        let decor = Decor::ALL.iter().map(|_| it.by_ref().take(DECOR_SEEDS as usize).map(Bake::sprite).collect()).collect();
        let sawmill = buildings.iter().find(|(k, _)| *k == BuildingKind::Sawmill).map(|(_, s)| s.clone()).expect("a sawmill");
        let saw = std::iter::once(sawmill).chain(it.by_ref().take(SAW_FRAMES - 1).map(Bake::sprite)).collect();
        for kind in [BuildingKind::PigFarm, BuildingKind::DonkeyBreeder] {
            let full = it.next().expect("baked").sprite();
            if let Some((_, s)) = buildings.iter_mut().find(|(k, _)| *k == kind) {
                *s = s.clone().with_overlay(full);
            }
        }
        let herd = (0..4).map(|_| (0..FACINGS).map(|_| it.by_ref().take(WALK_FRAMES).map(Bake::sprite).collect()).collect()).collect();
        // The mill's icon shows its sails.
        if let Some((_, mill)) = buildings.iter_mut().find(|(k, _)| *k == BuildingKind::Mill) {
            *mill = mill.clone().with_overlay(sails[0].clone());
        }
        let blades = props::sail_blades(theme);
        ModelArt {
            style,
            theme,
            buildings,
            yards,
            leafy,
            pines,
            person,
            stones,
            rubble,
            deer,
            donkey,
            wares,
            ware_icons,
            flags,
            fields,
            sails,
            blades,
            saw,
            herd,
            workers,
            decor,
            stages: RefCell::default(),
        }
    }

    /// A building of `kind` with `frac` (0..1) of its construction done: the stage it has reached,
    /// with scaffolding. The kind's stages are baked the first time one is asked for.
    pub fn stage(&self, kind: BuildingKind, frac: f32) -> Sprite {
        let i = ((frac * STAGES as f32) as usize).min(STAGES - 1);
        let mut stages = self.stages.borrow_mut();
        let set = stages.entry(kind).or_insert_with(|| bake_stages(self.style, self.theme, kind).iter().map(Bake::sprite).collect());
        set[i].clone()
    }

    pub fn tree(&self, n: NodeId, pine: bool) -> &Sprite {
        let set = if pine { &self.pines } else { &self.leafy };
        &set[(n.wrapping_mul(2654435761) >> 7) as usize % set.len()]
    }

    /// The figure for a walker heading along `dir` (screen space), at walk phase `phase` (0..1 per
    /// stride pair); standing still uses the passing pose.
    pub fn person(&self, dir: Vec2, moving: bool, phase: f32) -> &(Sprite, Sprite) {
        &self.person[facing(dir)][walk_frame(moving, phase)]
    }

    /// The stone pile at node `n` with `amount` stones left to quarry (1 to 8).
    pub fn stones(&self, n: NodeId, amount: u8) -> &Sprite {
        let set = &self.stones[(n.wrapping_mul(2246822519) >> 9) as usize % self.stones.len()];
        &set[((amount.max(1) as usize - 1) / 2).min(STONE_SIZES - 1)]
    }

    /// A piece of rubble between stone piles, picked by `seed`.
    pub fn rubble(&self, seed: u32) -> &Sprite {
        &self.rubble[seed as usize % self.rubble.len()]
    }

    /// A deer heading along `dir`, as [`ModelArt::person`]; standing deer may be grazing.
    pub fn deer(&self, dir: Vec2, moving: bool, phase: f32, stag: bool, grazing: bool) -> &Sprite {
        let frame = if !moving && grazing { GRAZE } else { walk_frame(moving, phase) };
        &self.deer[stag as usize][facing(dir)][frame]
    }

    /// A pack donkey heading along `dir`, as [`ModelArt::person`].
    pub fn donkey(&self, dir: Vec2, moving: bool, phase: f32) -> &Sprite {
        &self.donkey[facing(dir)][walk_frame(moving, phase)]
    }

    /// Ware `i` (by [`WARES`] index) at the game's size.
    pub fn ware(&self, i: usize) -> &Sprite {
        &self.wares[i]
    }

    /// Ware `i` baked larger, for the HUD.
    pub fn ware_icon(&self, i: usize) -> &Sprite {
        &self.ware_icons[i]
    }

    /// The flag and its cloth at time `t` (seconds), each flag `seed` waving out of step.
    pub fn flag(&self, t: f32, seed: u32) -> &(Sprite, Sprite) {
        let f = (t * FLAG_FPS + (seed.wrapping_mul(2654435761) >> 24) as f32 / 64.0) as usize;
        &self.flags[f % FLAG_FRAMES]
    }

    /// A grain field `growth` (0..1) of the way to ripe (1 and over is ripe): the plants and the soil.
    pub fn field(&self, growth: f32) -> &(Sprite, Sprite) {
        let k = if growth >= 1.0 { FIELD_STAGES - 1 } else { ((growth.max(0.0) * (FIELD_STAGES - 1) as f32) as usize).min(FIELD_STAGES - 2) };
        &self.fields[k]
    }

    /// A pig or `donkey` in a pen (`young`: a piglet or foal), heading `dir` on screen.
    pub fn pen_animal(&self, donkey: bool, young: bool, dir: Vec2, moving: bool, phase: f32) -> &Sprite {
        &self.herd[donkey as usize * 2 + young as usize][facing(dir)][walk_frame(moving, phase)]
    }

    /// The whole sawmill with its blade turned to `angle` (radians), drawn in place of the sawmill.
    /// Emitters stay on the sawmill's own sprite.
    pub fn saw(&self, angle: f32) -> &Sprite {
        let f = (angle.rem_euclid(SAW_CYCLE) / SAW_CYCLE * SAW_FRAMES as f32) as usize;
        &self.saw[f.min(SAW_FRAMES - 1)]
    }

    /// The mill's sails turned to `angle` (radians), laid over the mill like its yard.
    pub fn sails(&self, angle: f32) -> &Sprite {
        let turn = std::f32::consts::TAU / self.blades as f32;
        let f = (angle.rem_euclid(turn) / turn * SAIL_FRAMES as f32) as usize;
        &self.sails[f.min(SAIL_FRAMES - 1)]
    }

    /// A worker at work in `pose`, facing along `dir` (screen space), in frame `frame`: the figure
    /// and its shirt.
    pub fn worker(&self, pose: Pose, dir: Vec2, frame: usize) -> &(Sprite, Sprite) {
        let p = Pose::ALL.iter().position(|&q| q == pose).expect("every pose is baked");
        &self.workers[p][facing(dir)][frame % POSE_FRAMES]
    }

    /// A piece of decoration of `kind`, picked by `seed`.
    pub fn decor(&self, kind: Decor, seed: u32) -> &Sprite {
        let set = &self.decor[Decor::ALL.iter().position(|&d| d == kind).expect("every kind is baked")];
        &set[seed as usize % set.len()]
    }
}

/// Every model of `style` in `theme` on one sheet (no window needed):
/// `roadfolk --art fine --theme desert --voxel-sheet out.png`.
pub fn write_sheet(path: &str, style: Style, theme: Theme) {
    let style = if style == Style::Painted { Style::Voxel } else { style };
    let t = std::time::Instant::now();
    let mut names: Vec<String> = catalog::all().into_iter().map(|(n, _)| n).collect();
    names.extend((1..FACINGS).map(|f| format!("facing {f}")));
    let nature_names = nature_sheet_names();
    names.extend(nature_names.iter().cloned());
    let bakes: Vec<Baked> = {
        let mut v: Vec<Baked> = bake_all(style, theme).into_iter().map(|b| b.b).collect();
        // bake_all gives buildings, trees, people [facing][frame], then stones and animals: keep the
        // frames of facing 0, then frame 0 of the other facings.
        let mut people = v.split_off(BuildingKind::ALL.len() + (LEAFY + PINES) as usize);
        let rest = people.split_off(FACINGS * FRAMES);
        let mut people: Vec<Option<Baked>> = people.into_iter().map(Some).collect();
        v.extend((0..FRAMES).map(|i| people[i].take().unwrap()));
        v.extend((1..FACINGS).map(|f| people[f * FRAMES].take().unwrap()));
        v.extend(nature_sheet(rest));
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
    println!("wrote {path} ({width}x{height}, {} style, {} theme, baked in {:.2}s): {}", style.name(), theme.name(), baked_in.as_secs_f32(), names.join(", "));
}

/// What [`nature_sheet`] shows, in order.
fn nature_sheet_names() -> Vec<String> {
    let mut v: Vec<String> = (0..STONE_SEEDS).flat_map(|s| (0..STONE_SIZES).map(move |k| format!("stones {s}/{k}"))).collect();
    v.extend((0..RUBBLE_SEEDS).map(|s| format!("rubble {s}")));
    v.extend((0..DEER_FRAMES).map(|i| format!("deer {i}")));
    v.push("stag".into());
    v.extend((1..FACINGS).map(|f| format!("deer facing {f}")));
    v.extend((0..WALK_FRAMES).map(|i| format!("donkey {i}")));
    v.extend((1..FACINGS).map(|f| format!("donkey facing {f}")));
    v
}

/// Picks from the stones and animals at the end of [`bake_all`] (all stones and rubble; the deer's frames, a
/// stag and the deer's other facings; the same for the donkey) for a sheet.
fn nature_sheet<T>(rest: Vec<T>) -> Vec<T> {
    let mut rest: Vec<Option<T>> = rest.into_iter().map(Some).collect();
    let stones = (STONE_SEEDS as usize) * STONE_SIZES + RUBBLE_SEEDS as usize;
    let deer = |stag: usize, f: usize, i: usize| stones + (stag * FACINGS + f) * DEER_FRAMES + i;
    let donkey = |f: usize, i: usize| stones + 2 * FACINGS * DEER_FRAMES + f * WALK_FRAMES + i;
    let mut pick: Vec<usize> = (0..stones).collect();
    pick.extend((0..DEER_FRAMES).map(|i| deer(0, 0, i)));
    pick.push(deer(1, 0, 1));
    pick.extend((1..FACINGS).map(|f| deer(0, f, 1)));
    pick.extend((0..WALK_FRAMES).map(|i| donkey(0, i)));
    pick.extend((1..FACINGS).map(|f| donkey(f, 1)));
    pick.into_iter().map(|i| rest[i].take().expect("each picked once")).collect()
}

/// The buildings a theme sheet shows when none are named.
const THEME_SHEET_KINDS: [BuildingKind; 6] =
    [BuildingKind::Headquarters, BuildingKind::Storehouse, BuildingKind::Mill, BuildingKind::Bakery, BuildingKind::Woodcutter, BuildingKind::PigFarm];

/// The same buildings (`kinds`, or a default few) and both trees in every theme, one theme per row:
/// `roadfolk --art smooth --theme-sheet out.png [--kinds Mill,Well]`.
pub fn write_theme_sheet(path: &str, style: Style, kinds: &[BuildingKind]) {
    let style = if style == Style::Painted { Style::Smooth } else { style };
    let kinds = if kinds.is_empty() { &THEME_SHEET_KINDS[..] } else { kinds };
    type Job<'a> = Box<dyn FnOnce() -> Bake + Send + 'a>;
    let mut jobs: Vec<Job> = Vec::new();
    for t in Theme::ALL {
        for &k in kinds {
            let src = source(k);
            jobs.push(Box::new(move || bake(style, src.voxel_in(t), src.shape_in(t), None)));
        }
        jobs.push(Box::new(move || bake(style, move || tree_voxel(t, false, 0), move || models::tree(t, 0), None)));
        jobs.push(Box::new(move || bake(style, move || tree_voxel(t, true, 0), move || models::pine(t, 0), None)));
    }
    let bakes: Vec<Baked> = parallel(jobs).into_iter().map(|b| b.b).collect();
    let rows: Vec<Vec<&Baked>> = bakes.chunks(kinds.len() + 2).map(|r| r.iter().collect()).collect();
    let (width, height, _) = compose(&rows, 0, SCALE, path);
    let names: Vec<String> = kinds.iter().map(|k| format!("{k:?}")).collect();
    println!("wrote {path} ({width}x{height}, {} style): rows {:?}; columns {}, tree, pine", style.name(), Theme::ALL.map(Theme::name), names.join(", "));
}

/// `top` laid over `base`, their anchors on one point (a mill and its sails).
fn overlay(base: &Baked, top: &Baked) -> Baked {
    let (ax, ay) = (base.anchor.0.max(top.anchor.0), base.anchor.1.max(top.anchor.1));
    let off = |b: &Baked| ((ax - b.anchor.0).round() as usize, (ay - b.anchor.1).round() as usize);
    let (w, h) = [base, top].iter().fold((0, 0), |(w, h), b| {
        let (x, y) = off(b);
        (w.max(x + b.width), h.max(y + b.height))
    });
    let mut out = Baked { width: w, height: h, rgba: vec![0; w * h * 4], tint: None, ground: None, anchor: (ax, ay) };
    for b in [base, top] {
        let (x0, y0) = off(b);
        for y in 0..b.height {
            for x in 0..b.width {
                let s = (y * b.width + x) * 4;
                let a = b.rgba[s + 3] as u32;
                let d = ((y0 + y) * w + x0 + x) * 4;
                for c in 0..4 {
                    let v = if c == 3 { 255 } else { b.rgba[s + c] as u32 };
                    out.rgba[d + c] = ((v * a + out.rgba[d + c] as u32 * (255 - a)) / 255) as u8;
                }
            }
        }
    }
    out
}

/// The tinted pixels of `b` (a shirt, a flag's cloth) dyed `rgb`, as the game draws them.
fn dyed(mut b: Baked, rgb: [u8; 3]) -> Baked {
    if let Some(t) = b.tint.take() {
        for (px, tp) in b.rgba.chunks_mut(4).zip(t.chunks(4)) {
            if tp[3] > 0 {
                for c in 0..3 {
                    px[c] = (tp[c] as f32 * (rgb[c] as f32 / 255.0 / 0.88).min(1.0)) as u8;
                }
            }
        }
    }
    b
}

/// The flag's cloth and work shirts on the sheets.
const SHEET_BLUE: [u8; 3] = [40, 90, 200];
const SHEET_SHIRT: [u8; 3] = [190, 60, 50];

/// Wares, flags, grain fields, decoration, workers at work and the mill's sails, larger than in
/// the game, one sheet per theme (`<path>-<theme>.png`), and all themes at the game's size
/// (`<path>-game.png`): `roadfolk --art smooth --props-sheet out.png`.
pub fn write_props_sheet(path: &str, style: Style) {
    let style = if style == Style::Painted { Style::Smooth } else { style };
    let stem = path.strip_suffix(".png").unwrap_or(path).to_string();
    let mut written = Vec::new();
    let mut small: Vec<Vec<Baked>> = Vec::new();
    for t in Theme::ALL {
        let mut v: Vec<Option<Baked>> = bake_all(style, t).into_iter().map(|b| Some(b.b)).collect();
        let mut take = |i: usize| v[i].take().expect("each picked once");
        let people = BuildingKind::ALL.len() + (LEAFY + PINES) as usize;
        let wares = people + FACINGS * FRAMES + (STONE_SEEDS as usize) * STONE_SIZES + RUBBLE_SEEDS as usize + 2 * FACINGS * DEER_FRAMES + FACINGS * WALK_FRAMES;
        let icons = wares + WARES.len();
        let flags = icons + WARES.len();
        let fields = flags + FLAG_FRAMES;
        let sails = fields + FIELD_STAGES;
        let poses = sails + SAIL_FRAMES;
        let decor = poses + Pose::ALL.len() * FACINGS * POSE_FRAMES;
        let mill = BuildingKind::ALL.iter().position(|&k| k == BuildingKind::Mill).expect("a mill");
        let person = take(people + 1);
        let world_wares: Vec<Baked> = (0..WARES.len()).map(|i| take(wares + i)).collect();
        let icon_row: Vec<Baked> = (0..WARES.len()).map(|i| take(icons + i)).collect();
        let mut land: Vec<Baked> = (0..FLAG_FRAMES).map(|f| dyed(take(flags + f), SHEET_BLUE)).collect();
        land.extend((0..FIELD_STAGES).map(|k| take(fields + k)));
        land.extend((0..Decor::ALL.len() * DECOR_SEEDS as usize).map(|i| take(decor + i)));
        // Each pose's frames facing lower right, then frame 1 facing lower left.
        let mut work: Vec<Baked> = Vec::new();
        for p in 0..Pose::ALL.len() {
            let at = |f: usize, i: usize| poses + (p * FACINGS + f) * POSE_FRAMES + i;
            work.extend((0..POSE_FRAMES).map(|i| dyed(take(at(0, i)), SHEET_SHIRT)));
            work.push(dyed(take(at(1, 1)), SHEET_SHIRT));
        }
        let mill = take(mill);
        let mut mills: Vec<Baked> = [0, SAIL_FRAMES / 3, 2 * SAIL_FRAMES / 3].iter().map(|&f| overlay(&mill, v[sails + f].as_ref().expect("not taken"))).collect();
        mills.push(mill);
        let mut wares_row = vec![person];
        wares_row.extend(world_wares);
        small.push(wares_row);
        small.push(land.iter().chain(&mills).cloned().collect());
        small.push(work.clone());
        let (half, rest) = work.split_at(4 * (POSE_FRAMES + 1));
        let (fl, rest_land) = land.split_at(FLAG_FRAMES + FIELD_STAGES);
        let big: Vec<Vec<&Baked>> =
            vec![icon_row.iter().collect(), fl.iter().chain(&mills).collect(), rest_land.iter().collect(), half.iter().collect(), rest.iter().collect()];
        let file = format!("{stem}-{}.png", t.name());
        // PROPS_ZOOM=4 PROPS_ROWS=3,4: closer, only those rows.
        let zoom = std::env::var("PROPS_ZOOM").ok().and_then(|z| z.parse().ok()).unwrap_or(SCALE);
        let big: Vec<Vec<&Baked>> = match std::env::var("PROPS_ROWS") {
            Ok(r) => big.into_iter().enumerate().filter(|(i, _)| r.split(',').any(|n| n == i.to_string())).map(|(_, r)| r).collect(),
            Err(_) => big,
        };
        compose(&big, 0, zoom, &file);
        written.push(file);
    }
    let game = format!("{stem}-game.png");
    let refs: Vec<Vec<&Baked>> = small.iter().map(|r| r.iter().collect()).collect();
    compose_scaled(&refs, GAME_SCALE, &game);
    written.push(game);
    println!(
        "wrote {}, {} style: ware icons {}; flags, field stages, the mill turning and without sails; decor {:?} x{DECOR_SEEDS}; poses {:?} (frames, then facing lower left)",
        written.join(", "),
        style.name(),
        WARES.join(", "),
        Decor::ALL,
        Pose::ALL,
    );
}

/// Screen pixels per baked pixel in the game at zoom 1 on a HiDPI screen (1.6 world-to-screen,
/// over [`PX_PER_WORLD`]).
const GAME_SCALE: f32 = 0.58;

/// Every building and tree of `style` in each theme (one block of rows per theme) at the size the
/// game draws them, smoothed the way the mipmapped textures are: `roadfolk --art fine --game-sheet out.png`.
pub fn write_game_sheet(path: &str, style: Style) {
    let style = if style == Style::Painted { Style::Smooth } else { style };
    let mut rows: Vec<Vec<Baked>> = Vec::new();
    for t in Theme::ALL {
        let mut v: Vec<Baked> = bake_all(style, t).into_iter().map(|b| b.b).collect();
        let mut people = v.split_off(BuildingKind::ALL.len() + (LEAFY + PINES) as usize);
        let rest = people.split_off(FACINGS * FRAMES);
        let second = v.split_off(12);
        rows.push(v);
        rows.push(second);
        // A person for scale, then the stones and animals.
        let mut third = vec![people.swap_remove(1)];
        third.extend(nature_sheet(rest));
        rows.push(third);
    }
    let refs: Vec<Vec<&Baked>> = rows.iter().map(|r| r.iter().collect()).collect();
    let (width, height) = compose_scaled(&refs, GAME_SCALE, path);
    println!("wrote {path} ({width}x{height}, {} style at {GAME_SCALE} px per sprite px): three rows per theme (buildings, trees, then a person, stones and animals), {:?}", style.name(), Theme::ALL.map(Theme::name));
}

/// Like [`compose`] but at a fractional `scale`, each output pixel the average of the sprite
/// pixels it covers (4 × 4 samples, alpha-weighted), with the sprites' ground layers under them.
fn compose_scaled(rows: &[Vec<&Baked>], scale: f32, path: &str) -> (usize, usize) {
    let gap = 6usize;
    let sz = |b: &Baked| (((b.width as f32) * scale).ceil() as usize, ((b.height as f32) * scale).ceil() as usize);
    let row_w = |r: &[&Baked]| r.iter().map(|b| sz(b).0 + gap).sum::<usize>() + gap;
    let row_h = |r: &[&Baked]| r.iter().map(|b| sz(b).1).max().unwrap_or(0) + gap;
    let width = rows.iter().map(|r| row_w(r)).max().unwrap_or(0);
    let height = rows.iter().map(|r| row_h(r)).sum::<usize>() + gap;
    let mut px = vec![0u8; width * height * 4];
    for p in px.chunks_mut(4) {
        p.copy_from_slice(&[96, 138, 64, 255]);
    }
    let mut bottom = gap;
    for r in rows {
        bottom += row_h(r);
        let mut x0 = gap;
        for b in r {
            let (w, h) = sz(b);
            let y0 = bottom - h;
            for layer in b.ground.iter().chain([&b.rgba]) {
                for y in 0..h {
                    for x in 0..w {
                        let mut acc = [0f32; 4];
                        for sy in 0..4 {
                            for sx in 0..4 {
                                let u = ((x as f32 + (sx as f32 + 0.5) / 4.0) / scale) as usize;
                                let v = ((y as f32 + (sy as f32 + 0.5) / 4.0) / scale) as usize;
                                if u >= b.width || v >= b.height {
                                    continue;
                                }
                                let s = (v * b.width + u) * 4;
                                let a = layer[s + 3] as f32 / 255.0;
                                for c in 0..3 {
                                    acc[c] += layer[s + c] as f32 * a;
                                }
                                acc[3] += a;
                            }
                        }
                        let a = acc[3] / 16.0;
                        if a <= 0.0 {
                            continue;
                        }
                        let d = ((y0 + y) * width + x0 + x) * 4;
                        for c in 0..3 {
                            let col = acc[c] / acc[3];
                            px[d + c] = (col * a + px[d + c] as f32 * (1.0 - a)).round() as u8;
                        }
                    }
                }
            }
            x0 += w + gap;
        }
    }
    let row = width * 4;
    let flipped: Vec<u8> = px.chunks(row).rev().flatten().copied().collect();
    Image { bytes: flipped, width: width as u16, height: height as u16 }.export_png(path);
    (width, height)
}

/// The same few models in each candidate style, one style per row: `roadfolk --style-sheet out.png`.
pub fn write_style_sheet(path: &str) {
    use vox::bake::bake;
    let voxel = [catalog::woodcutter(), catalog::mill(), catalog::leafy_tree(0), catalog::pine_tree(0), catalog::person(1)];
    let d = Theme::Default;
    let scenes = [("woodcutter", models::woodcutter(d)), ("mill", models::mill(d)), ("tree", models::leafy_tree(0)), ("pine", models::pine_tree(0)), ("person", models::person(1))];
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

    /// Close-ups of chosen models in each modelled style: `FOCUS=out.png cargo test focus -- --ignored`
    /// (`FOCUS_THEME=desert` for another theme).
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
                let theme = std::env::var("FOCUS_THEME").ok().and_then(|t| Theme::parse(&t)).unwrap_or_default();
                let mut r: Vec<Baked> = kinds.iter().map(|&k| { let s = source(k); bake(st, s.voxel_in(theme), s.shape_in(theme), None).b }).collect();
                for i in 0..if close { 0 } else { 2 } {
                    r.push(bake(st, move || catalog::leafy_tree(i), move || models::leafy_tree(i), None).b);
                }
                r
            })
            .collect();
        let refs: Vec<Vec<&Baked>> = rows.iter().map(|r| r.iter().collect()).collect();
        compose(&refs, 0, if close { 5 } else { 3 }, &path);
    }

    /// Every construction stage, then the finished building, one row per style and building:
    /// `STAGE_SHEET=out.png STAGE_KINDS=Bakery,Mill cargo test stage_sheet -- --ignored`
    /// (`FOCUS_THEME=desert` for another theme).
    #[test]
    #[ignore]
    fn stage_sheet() {
        let Ok(path) = std::env::var("STAGE_SHEET") else { return };
        let names = std::env::var("STAGE_KINDS").unwrap_or_else(|_| "Woodcutter,Storehouse".into());
        let theme = std::env::var("FOCUS_THEME").ok().and_then(|t| Theme::parse(&t)).unwrap_or_default();
        let kinds = BuildingKind::ALL.iter().copied().filter(|k| names.split(',').any(|n| n == format!("{k:?}")));
        let rows: Vec<Vec<Baked>> = kinds
            .flat_map(|k| Style::MODELLED.map(|st| (k, st)))
            .map(|(k, st)| {
                let s = source(k);
                let mut r: Vec<Baked> = bake_stages(st, theme, k).into_iter().map(|b| b.b).collect();
                r.push(bake(st, s.voxel_in(theme), s.shape_in(theme), None).b);
                r
            })
            .collect();
        let refs: Vec<Vec<&Baked>> = rows.iter().map(|r| r.iter().collect()).collect();
        compose(&refs, 0, 2, &path);
    }
}

#[cfg(test)]
mod tests {
    /// Each step of a path takes the other half of the walk cycle from the last, so the frames
    /// run 0, 1, 2, 3 over every two steps.
    #[test]
    fn steps_alternate_halves_of_the_walk() {
        let frames: Vec<usize> = (0..6usize).rev().flat_map(|left| [0.1, 0.6].map(|p| super::walk_frame(true, super::walk_phase(left, p)))).collect();
        for pair in frames.windows(2) {
            assert_eq!(pair[1], (pair[0] + 1) % super::WALK_FRAMES, "walk frames {frames:?}");
        }
    }

    #[test]
    fn modelled_wares_follow_the_sim_order() {
        assert_eq!(vox::props::WARES.len(), sim::Ware::ALL.len());
        for (name, w) in vox::props::WARES.iter().zip(sim::Ware::ALL) {
            assert_eq!(*name, format!("{w:?}"));
        }
    }
}
