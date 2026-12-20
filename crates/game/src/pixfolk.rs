//! Pixel folk: the settlers and animals as small pixel sprites in the manner of early-90s
//! isometric settlement games: chunky figures around 36 texels tall, four hue-shifted shades
//! per colour, warm top-left rim highlights, and crisp pixel outlines at whole-pixel steps.
//!
//! They are rendered from shape models designed to read at this size: [`figure`] builds a base
//! tunic with collar, belt, trousers, boots and cuffed or rolled sleeves, layered with per-trade
//! headgear and over-garments ([`Outfit`]) and shaded into [`VARIANTS`] appearance palettes from
//! one ray-march; workers keep `models::worker`'s tools and grips on their trade's body; deer
//! ([`deer`]) get bigger heads and ears, and turn the head out to the camera's side when grazing.
//! Then, at [`DENSITY`] texels per world pixel:
//! - every texel takes 4 × 4 rays and is one colour, never a blend: the nearest material that
//!   [`FRONT_RAYS`] of them hit (so a hand in front of the body keeps its texels), else the one
//!   most rays hit, or none when less than half hit anything;
//! - the light (face light and the model's own shadow) falls into four hue-shifted [`BANDS`]
//!   derived from the live models' palette (`live3d::Mat`), cooler in shadow and warmer in light,
//!   with a one-texel warm rim highlight on sun-facing top-left edges;
//! - a texel just behind a nearer part (an arm over the body, a leg past the other, the cap
//!   over the hair) takes a dark shade of its own material, which draws the parts apart;
//! - a one-texel outline runs round the silhouette (`INK`, softened to [`skin_ink`] where it
//!   borders only skin), and a 2D texel-space face pass paints readable eyes, brows and moustaches;
//! - the shirt comes again on its own layer in neutral greys, tinted per trade when drawn.
//!
//! Capped carriers and counter staff ([`Settlers`]) bake before the first frame. The
//! bare-headed carrier variant, trade walkers, work poses, animals and wares ray-march and upload
//! incrementally within a frame budget ([`PixelBake`]). Sprites from here are [`Sprite::pixel`]s:
//! `Sprite::place` scales them all by the same whole number of device pixels per texel
//! ([`crate::art::pixel_texel`]) and snaps them to the pixel grid.

use crate::art::Sprite;
use crate::figures::{FACINGS, PX_PER_WORLD, facing, walk_frame};
use crate::live3d::Mat as LMat;
use macroquad::prelude::Vec2;
use vox::models::{self, POSE_FRAMES, Pose};
use vox::nature::{self, GRAZE, WALK_FRAMES};
use vox::props::{self, WARE_DETAIL, WARES};
#[cfg(test)]
use vox::shape::Sdf;
use vox::shape::{Field, Paint, Scene, V3};
use vox::{Mat, look};

// Projection scale of one model unit, before converting to world pixels.
const A: f32 = 4.0;
pub(crate) const MODEL_H: f32 = 5.0;

/// Texels per world pixel. At zoom 2.0–2.8 one texel is one device pixel at 1× display scale
/// (two from zoom 3.0), and a walking figure stands about 35–36 texels tall.
pub const DENSITY: f32 = 2.0;

/// The zoom the pixel folk are really drawn at for zoom `z`: their texels snap to whole device
/// pixels (see [`crate::art::pixel_texel`]), so a load placed on a head must be lifted by this,
/// not `z`, or it floats above the cap or sinks into it.
pub fn zoom(z: f32) -> f32 {
    crate::art::pixel_texel(z, DENSITY, macroquad::prelude::screen_dpi_scale()) * DENSITY
}

/// A person's frame after the walk frames: standing, feet together and both soles down.
pub const STAND: usize = WALK_FRAMES;
/// A person's frames: walking, then standing.
const PERSON_FRAMES: usize = WALK_FRAMES + 1;

/// Where a person's image is among [`Settlers::person`]'s, in the order [`person_jobs`] renders them.
fn person_slot(carrying: bool, facing: usize, frame: usize) -> usize {
    (usize::from(carrying) * FACINGS + facing) * PERSON_FRAMES + frame
}

/// The frame of a person walking at `phase`, or standing.
fn person_frame(moving: bool, phase: f32) -> usize {
    if moving {
        walk_frame(true, phase)
    } else {
        STAND
    }
}

/// Rays per texel along each axis.
const SS: usize = 4;

/// Clear texels round the image, for the outline.
const MARGIN: f32 = 2.0;

/// Hue-shifted light bands, darkest first: `(upper bound of light, brightness factor, RGB shift,
/// saturation factor, tint mix, tint target)`. Shadows shift cooler and more saturated; highlights
/// shift warmer toward sunlight while the midtone stays faithful to `live3d::Mat`.
const BANDS: [(f32, f32, [f32; 3], f32, f32); 4] = [
    (0.58, 0.58, [0.88, 0.91, 1.08], 1.18, -0.10),
    (0.74, 0.78, [0.94, 0.96, 1.04], 1.08, -0.05),
    (0.89, 0.94, [1.00, 1.00, 1.00], 1.00, 0.00),
    (f32::INFINITY, 1.06, [1.06, 1.03, 0.88], 1.04, 0.08),
];

/// Index of the neutral midtone band in [`BANDS`] (used by 3D walk meshes that apply their own lighting).
pub(crate) const MID_BAND: usize = 2;

/// Cool shadow tint target (deep twilight indigo) for hue-shifted shadows.
const COOL_SHADOW: [f32; 3] = [38.0, 44.0, 96.0];
/// Warm sunlit tint target (golden sunlight) for highlights.
const WARM_SUN: [f32; 3] = [255.0, 232.0, 136.0];
/// Bright cream-gold target for sun-facing top rim lights (never darker than sunlit highlights).
const RIM_SUN: [f32; 3] = [255.0, 248.0, 212.0];

/// The inner line between a part and a nearer one in front of it (an arm over the body, one
/// leg past the other): the garment's own deep shadow shade darkened by this, keeping inner
/// seams in a dark tone of the garment rather than near-black ink.
const EDGE_DARK: f32 = 0.72;

/// How much nearer (model units, along the view) a different part must be to draw that line.
const EDGE_STEP: f32 = 0.3;

/// Of the 16 rays of a texel, how many the nearest material needs to win it over a majority
/// behind (so a hand or an arm in front of the body keeps its texels).
const FRONT_RAYS: usize = 5;

/// Distinguish a sleeve from the shirt underneath even at a shallow elbow angle.
const SLEEVE: u8 = 1;

/// The outline, `live3d::Mat::Void`'s warm near-black.
const INK: [u8; 3] = [40, 26, 20];

/// How much nearer (model units, along the view) a neighbour must be to drop a texel a band.
const STEP: f32 = 0.9;

/// Towards the sun: upper left on screen.
const SUN: V3 = [-0.6, 0.2, 0.78];

/// Where a carried ware sits above the ground, in world pixels: on the walker's cap, which
/// reaches [`CAP_TOP`] units.
pub const HEAD_TOP: f32 = (CAP_TOP - 0.3) / FOLK * MODEL_H / PX_PER_WORLD;

/// Where a carried ware sits above a settler of `trade`, lifting it slightly over taller hats
/// (straw hat crown and woodcutter's cap bobble) so the load doesn't bury the headgear.
pub fn head_top(trade: Trade) -> f32 {
    match trade {
        Trade::Farm | Trade::Woodcutter => HEAD_TOP + 0.45 / FOLK * MODEL_H / PX_PER_WORLD,
        _ => HEAD_TOP,
    }
}

/// The top of a pack donkey's pack frame, in world pixels.
pub const LOAD_TOP: f32 = nature::DONKEY_LOAD_Z * MODEL_H / PX_PER_WORLD - 0.4;

/// The carriers' blue shirt stands out from the roads.
pub const CARRIER_SHIRT: macroquad::prelude::Color =
    macroquad::prelude::Color::new(78.0 / 255.0, 104.0 / 255.0, 160.0 / 255.0, 1.0);

/// Number of appearance variants (skin, hair, accent/cap, face) baked per trade.
pub const VARIANTS: usize = 3;

/// Settler trade outfits rendered from distinct headgear and over-garment silhouettes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trade {
    Carrier,
    Farm,
    Woodcutter,
    Forester,
    Hunter,
    Fisher,
    Quarry,
}

impl Trade {
    #[cfg(test)]
    pub const ALL: [Trade; 7] = [
        Trade::Carrier,
        Trade::Farm,
        Trade::Woodcutter,
        Trade::Forester,
        Trade::Hunter,
        Trade::Fisher,
        Trade::Quarry,
    ];

    /// Non-carrier trades whose walkers bake in the background (`PixelBake`).
    const WORKER_TRADES: [Trade; 6] = [
        Trade::Farm,
        Trade::Woodcutter,
        Trade::Forester,
        Trade::Hunter,
        Trade::Fisher,
        Trade::Quarry,
    ];

    /// The outfit for a worker belonging to `kind`.
    pub fn of(kind: sim::BuildingKind) -> Trade {
        match kind {
            sim::BuildingKind::Farm => Trade::Farm,
            sim::BuildingKind::Woodcutter => Trade::Woodcutter,
            sim::BuildingKind::Forester => Trade::Forester,
            sim::BuildingKind::Hunter => Trade::Hunter,
            sim::BuildingKind::Fisher => Trade::Fisher,
            sim::BuildingKind::Quarry => Trade::Quarry,
            _ => Trade::Carrier,
        }
    }

    /// The trade associated with a field-work `pose`.
    pub fn of_pose(pose: Pose) -> Trade {
        match pose {
            Pose::Chop => Trade::Woodcutter,
            Pose::Pick => Trade::Quarry,
            Pose::Dig => Trade::Forester,
            Pose::Fish => Trade::Fisher,
            Pose::Reap | Pose::Sow => Trade::Farm,
            Pose::Shoot => Trade::Hunter,
        }
    }
}

/// Geometry silhouette for `figure()`: each trade has distinct headgear and over-garments, and
/// carriers also have a bare-headed variant so a road of porters is not a row of clones.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Outfit {
    CarrierCap,
    CarrierBare,
    Farm,
    Woodcutter,
    Forester,
    Hunter,
    Fisher,
    Quarry,
}

impl Outfit {
    fn of_trade(trade: Trade) -> Outfit {
        match trade {
            Trade::Carrier => Outfit::CarrierCap,
            Trade::Farm => Outfit::Farm,
            Trade::Woodcutter => Outfit::Woodcutter,
            Trade::Forester => Outfit::Forester,
            Trade::Hunter => Outfit::Hunter,
            Trade::Fisher => Outfit::Fisher,
            Trade::Quarry => Outfit::Quarry,
        }
    }
}

/// Per-settler palette variation applied when shading a ray-marched texel grid (zero extra
/// ray-marching cost).
#[derive(Clone, Copy)]
struct Palette {
    skin: [u8; 3],
    hair: [u8; 3],
    accent: [u8; 3],
    moustache: bool,
}

fn palette_for(trade: Trade, variant: usize) -> Palette {
    let v = variant % VARIANTS;
    let skin = [LMat::Skin.rgb(), [218, 146, 94], [252, 194, 148]][v];
    let hair = [LMat::Hair.rgb(), [58, 38, 28], [194, 146, 66]][v];
    let accent = match trade {
        Trade::Carrier => [LMat::Red.rgb(), LMat::Red.rgb(), [214, 152, 48]][v],
        Trade::Farm => [LMat::Red.rgb(), LMat::Water.rgb(), [74, 128, 62]][v],
        Trade::Woodcutter => [[186, 58, 46], [156, 86, 44], [74, 96, 116]][v],
        Trade::Forester => [[58, 120, 64], [74, 134, 58], [46, 98, 66]][v],
        Trade::Hunter => [[98, 86, 52], [76, 88, 56], [116, 80, 48]][v],
        Trade::Fisher => [[56, 108, 132], [204, 160, 56], [68, 92, 116]][v],
        Trade::Quarry => [LMat::Red.rgb(), [214, 152, 48], LMat::Water.rgb()][v],
    };
    let moustache = v == 1 || (trade == Trade::Woodcutter && v == 0);
    Palette {
        skin,
        hair,
        accent,
        moustache,
    }
}

/// Wares are drawn larger than true to scale: carriers bear loads nearly as wide as themselves.
const WARE_ENLARGE: f32 = 2.0;

/// One model rendered: the figure, the texels of its tinted material on their own, and where the
/// centre of its footprint lands (whole texels, so the figure sits on the pixel grid).
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    pub tint: Option<Vec<u8>>,
    pub anchor: (f32, f32),
}

/// The colour of a vox material in the live models' palette (`live3d::Mat`).
fn base(mat: Mat) -> [u8; 3] {
    use LMat as L;
    let m = match mat {
        Mat::Skin => L::Skin,
        Mat::Hair => L::Hair,
        Mat::Trousers => L::Breeches,
        Mat::Boots => L::DarkWood,
        Mat::Shirt => return [214, 214, 214],
        Mat::Plank | Mat::Lacquer => L::Plank,
        Mat::Beam => L::Oak,
        Mat::Bark => L::Bark,
        Mat::LogEnd => L::Endgrain,
        Mat::Stone | Mat::Rock => L::Rock,
        Mat::Plaster | Mat::Paper => L::Bone,
        Mat::Thatch | Mat::Grain => L::Hay,
        Mat::Banner => L::Red,
        Mat::Iron => L::Steel,
        Mat::Dark => L::Void,
        Mat::Gold => L::Gold,
        Mat::Dirt => L::Soil,
        Mat::Water => L::Water,
        Mat::Ore => L::Ore,
        Mat::Pig => L::Pig,
        Mat::Copper => L::Copper,
        Mat::Canvas => L::Sack,
        Mat::Coat => L::Deer,
        Mat::Hide => L::Donkey,
    };
    m.rgb()
}

/// A fixed shade (`tone`) of a material, as a factor on its colour: the shade's brightness
/// against the material's usual one, so a deer's pale belly stays paler than its back.
fn tone_factor(mat: Mat, tone: Option<u8>) -> f32 {
    let Some(t) = tone else { return 1.0 };
    let n = mat.ramp().len();
    let lum = |c: [f32; 3]| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
    let usual = lum(look::ramp_at(mat, (n - 1) as f32 * 0.6));
    (lum(look::ramp_at(mat, t as f32)) / usual.max(1.0)).clamp(0.55, 1.35)
}

/// Thin things (tool hafts and heads, a bow and its string, a fishing line) keep a texel when
/// fewer rays hit them, so they stay a line one texel wide instead of breaking up.
fn thin(mat: Mat) -> bool {
    matches!(
        mat,
        Mat::Beam | Mat::Iron | Mat::Plaster | Mat::Bark | Mat::Grain | Mat::Dark
    )
}

fn quant6(v: f32) -> u8 {
    ((v.clamp(0.0, 255.0) as u32 >> 2) << 2) as u8
}

/// Neutral albedo colour for 3D walk meshes (which apply their own GPU lighting), preserving
/// the original `0.84` mid-band multiplier.
pub(crate) fn walk_albedo(paint: Paint) -> [u8; 3] {
    let (mat, tone) = paint;
    let k = 0.84 * tone_factor(mat, tone);
    base(mat).map(|v| quant6(v as f32 * k))
}

/// The colour of `paint` in light band `band`, hue-shifted warmer in the light and cooler and more
/// saturated in the shade, rounded to the 6-bit steps of the period's display palettes.
#[cfg(test)]
pub(crate) fn shade(paint: Paint, band: usize) -> [u8; 3] {
    shade_with(paint, band, None)
}

fn shade_with(paint: Paint, band: usize, palette: Option<Palette>) -> [u8; 3] {
    let (mat, tone) = paint;
    let (_, k_band, shift, sat, mix) = BANDS[band.min(BANDS.len() - 1)];
    // The sleeve marker is only for the seam. Keep the same neutral shirt mask.
    let k = if paint == (Mat::Shirt, Some(SLEEVE)) {
        k_band
    } else {
        k_band * tone_factor(mat, tone)
    };
    let c = match (mat, palette) {
        (Mat::Skin, Some(p)) => p.skin,
        (Mat::Hair, Some(p)) => p.hair,
        (Mat::Banner, Some(p)) => p.accent,
        _ => base(mat),
    };
    let rf = [c[0] as f32, c[1] as f32, c[2] as f32];
    let lum = 0.299 * rf[0] + 0.587 * rf[1] + 0.114 * rf[2];
    [0, 1, 2].map(|i| {
        let s = lum + (rf[i] - lum) * sat;
        let mut v = s * k * shift[i];
        // Neutral `Mat::Shirt` is tinted multiplicatively at draw time, so skip additive tint mixes on it.
        if mat != Mat::Shirt {
            if mix < 0.0 {
                let m = -mix;
                v = v * (1.0 - m) + COOL_SHADOW[i] * m;
            } else if mix > 0.0 {
                v = v * (1.0 - mix) + WARM_SUN[i] * mix;
            }
        }
        quant6(v)
    })
}

/// One-texel warm rim highlight for sun-facing top edges (upper-left `SUN`), guaranteed at least
/// as bright in every channel as both `replaced` (the band shade it replaces) and the sunlit
/// highlight band.
fn rim_shade(paint: Paint, replaced: [u8; 3], palette: Option<Palette>) -> [u8; 3] {
    let hi = shade_with(paint, BANDS.len() - 1, palette);
    if paint.0 == Mat::Shirt {
        // Keep the neutral shirt layer tintable while lifting the sunlit rim edge warmly.
        return [
            quant6((hi[0] as f32 * 1.12).min(252.0))
                .max(hi[0])
                .max(replaced[0]),
            quant6((hi[1] as f32 * 1.10).min(248.0))
                .max(hi[1])
                .max(replaced[1]),
            quant6((hi[2] as f32 * 1.03).min(232.0))
                .max(hi[2])
                .max(replaced[2]),
        ];
    }
    [0, 1, 2].map(|i| {
        quant6(hi[i] as f32 * 0.76 + RIM_SUN[i] * 0.24)
            .max(hi[i])
            .max(replaced[i])
    })
}

/// Dark shade of a garment's own hue-shifted shadow for internal part-overlap seams.
fn inner_line_shade(paint: Paint, palette: Option<Palette>) -> [u8; 3] {
    shade_with(paint, 0, palette).map(|v| quant6(v as f32 * EDGE_DARK))
}

/// Softened warm brown outline used where the outer silhouette meets `Mat::Skin`, so the
/// silhouette encloses the face without competing with or swallowing the far eye.
fn skin_ink(palette: Option<Palette>) -> [u8; 3] {
    let s = palette.map_or_else(|| base(Mat::Skin), |p| p.skin);
    [
        quant6(s[0] as f32 * 0.38),
        quant6(s[1] as f32 * 0.33),
        quant6(s[2] as f32 * 0.30),
    ]
}

fn band_of(light: f32) -> usize {
    BANDS
        .iter()
        .position(|&(top, ..)| light < top)
        .unwrap_or(BANDS.len() - 1)
}

/// Ray-marched texel grid ready to be shaded into one or more palette variants.
struct TexelGrid {
    width: usize,
    height: usize,
    anchor: (f32, f32),
    hh: f32,
    texels: Vec<Option<Texel>>,
    head_part: Option<usize>,
}

struct Texel {
    paint: Paint,
    light: f32,
    depth: f32,
    part: usize,
    /// Direct sun for the rim pass. Skin has no rim and skips the shadow ray.
    sunlit: bool,
}

/// Multiple body palette variants sharing one neutral-grey shirt tint layer.
struct PersonImages {
    width: usize,
    height: usize,
    anchor: (f32, f32),
    bodies: [Vec<u8>; VARIANTS],
    shirt: Vec<u8>,
}

/// Ray-marches `sc` (modelled at `scale`) into a [`TexelGrid`], using a conservative AABB slab
/// early-out so empty rays skip marching.
fn ray_march(sc: &Scene, scale: f32) -> TexelGrid {
    march_view::<false>(sc, scale)
}

// Keep the footprint centre, vertical scale and face grid fixed. The walk sees only a
// quarter as much of the tops (8° instead of 29.5°). Only the offline atlas uses this view.
fn march_view<const WALK: bool>(sc: &Scene, scale: f32) -> TexelGrid {
    let f = Field::for_sprites(sc);
    let a = A * DENSITY / PX_PER_WORLD / scale;
    let hh = MODEL_H * DENSITY / PX_PER_WORLD / scale;
    let size = [sc.w as f32, sc.d as f32, sc.h as f32];
    let rise = a * if WALK { 0.125 } else { 0.5 };
    let k = hh / (2.0 * rise);
    let dl = (2.0 * k * k + 1.0).sqrt();
    let dn = [-k / dl, -k / dl, -1.0 / dl];
    let sun = {
        let l = (SUN[0] * SUN[0] + SUN[1] * SUN[1] + SUN[2] * SUN[2]).sqrt();
        SUN.map(|v| v / l)
    };
    // Conservative AABB of all positive primitives in `sc`, padded by 0.25 units so empty rays
    // reject immediately and alpha silhouettes match unclipped marching.
    let (mut bmin, mut bmax) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for q in &sc.prims {
        if q.mat.is_some() {
            let (lo, hi) = q.sdf.aabb();
            for i in 0..3 {
                bmin[i] = bmin[i].min(lo[i] - 0.25);
                bmax[i] = bmax[i].max(hi[i] + 0.25);
            }
        }
    }
    let has_bounds = bmin[0].is_finite();
    let ray_box = |o: V3, d: V3| -> Option<(f32, f32)> {
        if !has_bounds {
            return None;
        }
        let (mut tmin, mut tmax) = (0.0f32, f32::INFINITY);
        for i in 0..3 {
            if d[i].abs() < 1e-8 {
                if o[i] < bmin[i] || o[i] > bmax[i] {
                    return None;
                }
            } else {
                let inv = 1.0 / d[i];
                let mut t0 = (bmin[i] - o[i]) * inv;
                let mut t1 = (bmax[i] - o[i]) * inv;
                if t0 > t1 {
                    std::mem::swap(&mut t0, &mut t1);
                }
                tmin = tmin.max(t0);
                tmax = tmax.min(t1);
                if tmin > tmax {
                    return None;
                }
            }
        }
        Some((tmin, tmax))
    };
    // Image space: the footprint's centre lands on a texel corner.
    let project = |p: V3| {
        (
            (p[0] - p[1]) * a + size[1] * a,
            (p[0] + p[1]) * rise - p[2] * hh + size[2] * hh,
        )
    };
    let centre = project([size[0] / 2.0, size[1] / 2.0, 0.0]);
    let shift = (centre.0.fract(), centre.1.fract());
    let width = ((size[0] + size[1]) * a + 2.0 * MARGIN).ceil() as usize + 1;
    let height = ((size[0] + size[1]) * rise + size[2] * hh + 2.0 * MARGIN).ceil() as usize + 1;
    let anchor = (
        (centre.0 - shift.0 + MARGIN).round(),
        (centre.1 - shift.1 + MARGIN).round(),
    );
    // The ray through image point (sx, sy), from the top of the box.
    let origin = |sx: f32, sy: f32| {
        let (x, y) = (
            sx - MARGIN + shift.0 - size[1] * a,
            sy - MARGIN + shift.1 - size[2] * hh,
        );
        let sum = (y + size[2] * hh) / rise;
        let diff = x / a;
        [(sum + diff) / 2.0, (sum - diff) / 2.0, size[2]]
    };
    let at = |o: V3, d: V3, t: f32| [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
    let march = |o: V3, d: V3| -> Option<f32> {
        let (t0, t1) = ray_box(o, d)?;
        let mut t = t0;
        for _ in 0..300 {
            if t > t1 {
                return None;
            }
            let p = at(o, d, t);
            if p[2] < -0.01
                || (0..3)
                    .any(|i| (p[i] < -1.0 && d[i] <= 0.0) || (p[i] > size[i] + 1.0 && d[i] >= 0.0))
            {
                return None;
            }
            let s = f.dist(p);
            if s < 0.004 {
                return Some(t);
            }
            t += (s * 0.9).max(0.004);
        }
        None
    };

    let mut texels: Vec<Option<Texel>> = Vec::with_capacity(width * height);
    // Reuse the two small ray buffers across the whole pose.
    let mut hits = Vec::with_capacity(SS * SS);
    let mut groups: Vec<(Paint, usize, f32)> = Vec::with_capacity(SS * SS);
    for py in 0..height {
        for px in 0..width {
            hits.clear();
            groups.clear();
            for j in 0..SS {
                for i in 0..SS {
                    let o = origin(
                        px as f32 + (i as f32 + 0.5) / SS as f32,
                        py as f32 + (j as f32 + 0.5) / SS as f32,
                    );
                    let Some(t) = march(o, dn) else { continue };
                    let p = at(o, dn, t);
                    let n = f.normal(p);
                    let Some(paint) = [0.02, 0.15, 0.4]
                        .iter()
                        .find_map(|&e| f.mat_at(at(p, n, -e)))
                    else {
                        continue;
                    };
                    let lifted = at(p, n, 0.03);
                    let facing_sun = n[0] * sun[0] + n[1] * sun[1] + n[2] * sun[2] > 0.0;
                    // Skin takes neither cast shadow nor rim light, so skip
                    // its shadow ray. The face pass shades beneath the brim.
                    let direct_sun =
                        paint.0 != Mat::Skin && facing_sun && march(lifted, sun).is_none();
                    let lit = if paint.0 == Mat::Skin || direct_sun {
                        1.0
                    } else {
                        0.75
                    };
                    let inside = at(p, n, -0.05);
                    // Near horizontal, depth measured down from the box lid loses the
                    // separation between overlapping limbs. Measure along the view instead.
                    let depth = if WALK {
                        p[0] * dn[0] + p[1] * dn[1] + p[2] * dn[2]
                    } else {
                        t / dl
                    };
                    hits.push((
                        paint,
                        look::face_light(n) * lit,
                        depth / scale,
                        inside,
                        direct_sun,
                    ));
                }
            }
            // The nearest material that [`FRONT_RAYS`] rays hit (a thin one fewer), else the one
            // most rays hit.
            for h in &hits {
                match groups.iter_mut().find(|g| g.0 == h.0) {
                    Some(g) => {
                        g.1 += 1;
                        g.2 = g.2.min(h.2);
                    }
                    None => groups.push((h.0, 1, h.2)),
                }
            }
            groups.sort_by(|x, y| x.2.total_cmp(&y.2));
            let best = groups
                .iter()
                .find(|g| g.1 >= FRONT_RAYS || (thin(g.0.0) && g.1 >= 3))
                .or_else(|| {
                    groups
                        .iter()
                        .max_by(|x, y| x.1.cmp(&y.1).then(y.2.total_cmp(&x.2)))
                })
                .copied();
            let texel = best.and_then(|(paint, count, depth)| {
                (hits.len() >= SS * SS * 7 / 16 || (thin(paint.0) && count >= 3)).then(|| {
                    let matching = hits.iter().filter(|o| o.0 == paint);
                    let light = matching.clone().map(|o| o.1).sum::<f32>() / count as f32;
                    let sunlit = matching.clone().filter(|o| o.4).count() * 2 >= count;
                    // Only the nearest winning ray needs the part lookup.
                    // The last solid covering its inner sample owns the texel.
                    let part = matching
                        .min_by(|x, y| x.2.total_cmp(&y.2))
                        .and_then(|hit| {
                            sc.prims
                                .iter()
                                .rposition(|q| q.mat.is_some() && q.sdf.d(hit.3) <= 0.0)
                        })
                        .unwrap_or(usize::MAX);
                    Texel {
                        paint,
                        light,
                        depth,
                        part,
                        sunlit,
                    }
                })
            });
            texels.push(texel);
        }
    }
    let head_part = sc.prims.iter().position(|q| {
        q.mat == Some(Mat::Skin)
            && matches!(q.sdf, vox::shape::Sdf::Ellipsoid { r, .. } if r[0] > 0.8)
    });
    TexelGrid {
        width,
        height,
        anchor,
        hh,
        texels,
        head_part,
    }
}

/// Shades a [`TexelGrid`] into RGBA (plus optional `tint` layer) with an optional 2D face pass and
/// per-settler [`Palette`].
fn shade_grid(
    grid: &TexelGrid,
    tint: Option<Mat>,
    face: Option<u32>,
    palette: Option<Palette>,
) -> Image {
    let (width, height, anchor, hh) = (grid.width, grid.height, grid.anchor, grid.hh);
    let get = |x: i32, y: i32| -> Option<&Texel> {
        if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
            return None;
        }
        grid.texels[y as usize * width + x as usize].as_ref()
    };
    let mut rgba = vec![0u8; width * height * 4];
    let mut tinted = tint.map(|_| vec![0u8; width * height * 4]);
    let n4 = [(-1, 0), (1, 0), (0, -1), (0, 1)];
    let soft_skin_outline = skin_ink(palette);
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            let i = (y as usize * width + x as usize) * 4;
            match get(x, y) {
                Some(t) => {
                    // Next to a nearer part, or well behind anything: an inner line in a dark
                    // shade of the garment itself (arm over torso, leg past leg, cap over hair).
                    let behind = n4.iter().any(|&(dx, dy)| {
                        get(x + dx, y + dy).is_some_and(|o| {
                            // (Headgear/hair over the face is left out: the 2D face pass paints brow contrast.)
                            let face = t.paint.0 == Mat::Skin
                                && matches!(
                                    o.paint.0,
                                    Mat::Hair | Mat::Banner | Mat::Grain | Mat::Coat | Mat::Bark
                                );
                            o.depth + STEP < t.depth
                                || (o.part != t.part && o.depth + EDGE_STEP < t.depth && !face)
                                || (t.paint == (Mat::Shirt, None)
                                    && o.paint == (Mat::Shirt, Some(SLEEVE)))
                        })
                    });
                    // One-texel rim light on sun-facing top edges (`SUN` is upper-left), requiring
                    // actual direct-sun contribution so shaded edges never get a false highlight.
                    let top_edge = get(x, y - 1).is_none()
                        && (get(x - 1, y).is_none() || get(x - 1, y - 1).is_none())
                        && t.light >= 0.74;
                    let left_sun_edge =
                        get(x - 1, y).is_none() && get(x - 1, y - 1).is_none() && t.light >= 0.86;
                    let rim = !behind
                        && t.sunlit
                        && t.paint.0 != Mat::Skin
                        && (top_edge || left_sun_edge);
                    let c = if behind {
                        inner_line_shade(t.paint, palette)
                    } else {
                        let base_c = shade_with(t.paint, band_of(t.light), palette);
                        if rim {
                            rim_shade(t.paint, base_c, palette)
                        } else {
                            base_c
                        }
                    };
                    rgba[i..i + 3].copy_from_slice(&c);
                    rgba[i + 3] = 255;
                    if let (Some(layer), true) = (&mut tinted, Some(t.paint.0) == tint) {
                        layer[i..i + 3].copy_from_slice(&c);
                        layer[i + 3] = 255;
                    }
                }
                None if n4.iter().any(|&(dx, dy)| get(x + dx, y + dy).is_some()) => {
                    // Keep `INK` for the outer silhouette, softened to a warm brown where it meets
                    // only skin so it never competes with the far eye.
                    let only_skin = n4.iter().all(|&(dx, dy)| {
                        get(x + dx, y + dy).is_none_or(|o| o.paint.0 == Mat::Skin)
                    });
                    let outline = if only_skin { soft_skin_outline } else { INK };
                    rgba[i..i + 3].copy_from_slice(&outline);
                    rgba[i + 3] = 255;
                }
                None => {}
            }
        }
    }
    if let Some(facing) = face
        && let Some(head_part) = grid.head_part
    {
        let hx = anchor.0 as i32;
        let hy = (anchor.1 - HEAD_Z * hh).round() as i32;
        let is_head_skin = |x: i32, y: i32| {
            get(x, y).is_some_and(|t| t.paint.0 == Mat::Skin && t.part == head_part)
        };
        let is_skin_interior = |x: i32, y: i32| {
            is_head_skin(x, y) && n4.iter().all(|&(dx, dy)| get(x + dx, y + dy).is_some())
        };
        let mut put = |x: i32, y: i32, c: [u8; 3]| {
            if x >= 0 && y >= 0 && x < width as i32 && y < height as i32 {
                let i = (y as usize * width + x as usize) * 4;
                rgba[i..i + 3].copy_from_slice(&c);
            }
        };
        let brow_c = shade_with((Mat::Skin, None), 0, palette);
        let cheek_shade = shade_with((Mat::Skin, None), 1, palette);
        let skin_mid = shade_with((Mat::Skin, None), MID_BAND, palette);
        let hair_mid = shade_with((Mat::Hair, None), MID_BAND, palette);
        let hair_shade = shade_with((Mat::Hair, None), 0, palette);
        let moustache = palette.is_some_and(|p| p.moustache);
        // Keep the upper edge warm and lighter than the hair beneath it.
        let moustache_top = [0, 1, 2].map(|i| cheek_shade[i].saturating_sub([48, 36, 28][i]));
        match facing {
            0 | 1 => {
                // Front three-quarter views: facing 0 looks right (+dx from hx), facing 1 mirrors left (-dx from hx - 1).
                let fx = |dx: i32| if facing == 0 { hx + dx } else { hx - 1 - dx };
                let eye_y = hy;
                // Soft cast shadow on head skin directly under any hat brim, hood, or hairline.
                for y in (eye_y - 5)..=(eye_y - 1) {
                    for dx in -5..=5 {
                        let x = fx(dx);
                        if is_head_skin(x, y)
                            && get(x, y - 1).is_some_and(|o| {
                                matches!(
                                    o.paint.0,
                                    Mat::Banner
                                        | Mat::Hair
                                        | Mat::Grain
                                        | Mat::Coat
                                        | Mat::Bark
                                        | Mat::Beam
                                )
                            })
                        {
                            put(x, y, cheek_shade);
                        }
                    }
                }
                // Brow row directly above the eyes: darker over each eye, softer shadow across the bridge.
                for dx in -1..=4 {
                    let x = fx(dx);
                    if is_head_skin(x, eye_y - 1) {
                        let c = if dx == 0 || dx == 3 {
                            brow_c
                        } else {
                            cheek_shade
                        };
                        put(x, eye_y - 1, c);
                    }
                }
                // Keep the eye sockets and cheek on one warm plane. The
                // sun band here would cut a yellow stripe through the face.
                // Taper the lower cheek into the collar, leaving a row of
                // unbroken skin under both eyes, even above a moustache.
                for dy in 0..=5 {
                    for dx in -4..=5 {
                        let x = fx(dx);
                        if !is_head_skin(x, eye_y + dy) {
                            continue;
                        }
                        let tone = match (dy, dx) {
                            // Keep the original moustache and its two brown tones.
                            (2, -1) | (3, -1 | 0 | 3) if moustache => hair_shade,
                            (2, 0..=3) if moustache => moustache_top,
                            (3, 1..=2) if moustache => hair_mid,
                            (3, -1..=2) => skin_mid,
                            (3.., _) | (2, 4..) | (_, 5) => cheek_shade,
                            _ => skin_mid,
                        };
                        put(x, eye_y + dy, tone);
                    }
                }
                // Two eyes: 1 texel wide × 2 tall, placed inside the skin silhouette with a 2-texel skin bridge.
                for &edx in &[0, 3] {
                    let x = fx(edx);
                    for dy in 0..=1 {
                        if is_skin_interior(x, eye_y + dy) {
                            put(x, eye_y + dy, INK);
                        }
                    }
                }
            }
            2 | 3 => {
                // Rear three-quarter views: facing 2 looks upper-left (cheek on left), facing 3 mirrors right.
                let fx = |dx: i32| if facing == 2 { hx - 1 - dx } else { hx + dx };
                // Soft temple/brow shade at the top of the visible cheek crescent and warm lower cheek.
                for dx in 3..=6 {
                    let x = fx(dx);
                    if is_head_skin(x, hy - 2) {
                        put(x, hy - 2, brow_c);
                    }
                    if is_head_skin(x, hy - 1) {
                        put(x, hy - 1, cheek_shade);
                    }
                    if is_head_skin(x, hy + 2) {
                        put(x, hy + 2, cheek_shade);
                    }
                }
                // Crisp hairline/nape contrast where back hair meets skin.
                for y in (hy - 2)..=(hy + 4) {
                    for x in (hx - 6)..=(hx + 6) {
                        if is_head_skin(x, y)
                            && get(x, y - 1).is_some_and(|o| o.paint.0 == Mat::Hair)
                        {
                            put(x, y, brow_c);
                        }
                        if get(x, y).is_some_and(|t| t.paint.0 == Mat::Hair)
                            && get(x, y + 1).is_some_and(|o| o.paint.0 == Mat::Skin)
                        {
                            put(x, y, hair_shade);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Image {
        width,
        height,
        rgba,
        tint: tinted,
        anchor,
    }
}

/// Renders `sc` (modelled at `scale` units per unit of the normal grid),
/// with the texels of `tint` also on their own layer.
pub fn render(sc: &Scene, scale: f32, tint: Option<Mat>) -> Image {
    let grid = ray_march(sc, scale);
    shade_grid(&grid, tint, None, None)
}

/// Renders one settler variant facing quarter-turn `facing` (`0..4`).
fn render_person_variant(sc: &Scene, facing: u32, trade: Trade, variant: usize) -> Image {
    let grid = ray_march(sc, FOLK);
    shade_grid(
        &grid,
        Some(Mat::Shirt),
        Some(facing % 4),
        Some(palette_for(trade, variant)),
    )
}

/// Ray-marches `sc` once and shades all [`VARIANTS`] palette variants sharing one shirt layer.
fn render_person_variants(sc: &Scene, facing: u32, trade: Trade) -> PersonImages {
    shade_person(&ray_march(sc, FOLK), facing, trade)
}

fn shade_person(grid: &TexelGrid, facing: u32, trade: Trade) -> PersonImages {
    let f = Some(facing % 4);
    let im0 = shade_grid(grid, Some(Mat::Shirt), f, Some(palette_for(trade, 0)));
    let im1 = shade_grid(grid, None, f, Some(palette_for(trade, 1)));
    let im2 = shade_grid(grid, None, f, Some(palette_for(trade, 2)));
    PersonImages {
        width: im0.width,
        height: im0.height,
        anchor: im0.anchor,
        bodies: [im0.rgba, im1.rgba, im2.rgba],
        shirt: im0.tint.expect("baked with its shirt"),
    }
}

/// Three body appearance variants sharing one neutral shirt layer.
struct PersonSprite {
    bodies: [Sprite; VARIANTS],
    shirt: Sprite,
}

impl PersonSprite {
    fn from_images(im: &PersonImages) -> Self {
        let mk = |rgba: &[u8]| Sprite::pixel(im.width, im.height, rgba, im.anchor, DENSITY);
        Self {
            bodies: [mk(&im.bodies[0]), mk(&im.bodies[1]), mk(&im.bodies[2])],
            shirt: mk(&im.shirt),
        }
    }

    fn get(&self, id: u32) -> (&Sprite, &Sprite) {
        (&self.bodies[id as usize % VARIANTS], &self.shirt)
    }
}

/// Walking and standing carrier figures (capped, 3 appearance variants) and their shirt layers,
/// by [`person_slot`].
pub struct Settlers {
    walkers: Vec<PersonSprite>,
    counters: Vec<PersonSprite>,
}

impl Settlers {
    pub fn bake() -> Self {
        let mut jobs = person_jobs();
        let split = jobs.len();
        for f in 0..FACINGS as u32 {
            for reach in [-1., 0., 1.] {
                jobs.push(Box::new(move || {
                    let mut scene = Scene::new(4, 4, 9);
                    figure(
                        &mut scene,
                        0.,
                        [[3.3, 1.0, 4.0 + reach], [3.1, 2.96, 3.9 - reach * 0.5]],
                        0.,
                        None,
                        Outfit::CarrierBare,
                    );
                    render_person_variants(&scene.turned(f), f, Trade::Carrier)
                }));
            }
        }
        let mut walkers: Vec<_> = crate::figures::parallel(jobs)
            .iter()
            .map(PersonSprite::from_images)
            .collect();
        let counters = walkers.split_off(split);
        Self { walkers, counters }
    }

    /// Indoors, the hands move across a counter and the feet stay planted.
    pub fn counter(&self, id: u32, dir: Vec2, motion: f32) -> (&Sprite, &Sprite) {
        self.counters[3 * facing(dir) + (motion.clamp(-1., 1.).round() + 1.) as usize].get(id)
    }

    /// A figure heading along `dir` (screen space), walking at walk phase `phase` or standing;
    /// `carrying` holds a load on its head. `id` selects one of [`VARIANTS`] appearance variants.
    pub fn person(
        &self,
        id: u32,
        dir: Vec2,
        moving: bool,
        phase: f32,
        carrying: bool,
    ) -> (&Sprite, &Sprite) {
        self.walkers[person_slot(carrying, facing(dir), person_frame(moving, phase))].get(id)
    }
}

/// The pixel sprites baked in the background after the walking and standing carriers.
pub struct PixelFolk {
    walking: Vec<Uploaded>,
    /// `[pose][facing][frame]`: at work (wearing the pose's trade outfit), 3 variants each.
    workers: Vec<Vec<Vec<PersonSprite>>>,
    /// `[stag][facing][frame]`: hinds and stags, walking, then grazing.
    deer: Vec<Vec<Vec<Sprite>>>,
    /// `[facing][frame]`: the carriers' pack donkeys.
    donkey: Vec<Vec<Sprite>>,
    /// `[donkey * 2 + young][facing][frame]`: pigs and donkeys in their pens.
    herd: Vec<Vec<Vec<Sprite>>>,
    /// The wares, by [`WARES`] index.
    wares: Vec<Sprite>,
}

/// Height of the cap under a load, in model units.
const CAP_TOP: f32 = 7.85;

/// Eye line in model units, shared by every pose and both projections.
const HEAD_Z: f32 = 6.12;

/// The folk are modelled at 1:1 (`FOLK = 1.0`), so a walking figure stands about 36 texels tall
/// (36 screen pixels at zoom 2.8 at 1× display scale, matching building door height).
const FOLK: f32 = 1.0;

/// The body of a pixel settler, standing on the middle of a 4 × 4 footprint (moved by `off`
/// along x and y) facing +x, its hands at `hands` (right, left; as `models::worker` places
/// them), its feet `stride` apart along x (the left one forward), the `lifted` foot (0 right, 1
/// left) off the ground, dressed in `outfit`.
fn figure(
    s: &mut Scene,
    off: f32,
    hands: [V3; 2],
    stride: f32,
    lifted: Option<usize>,
    outfit: Outfit,
) {
    let o = |p: V3| [p[0] + off, p[1] + off, p[2]];
    let lerp = |a: V3, b: V3, k: f32| {
        [
            a[0] + (b[0] - a[0]) * k,
            a[1] + (b[1] - a[1]) * k,
            a[2] + (b[2] - a[2]) * k,
        ]
    };
    // Legs and boots.
    for (k, (y, st)) in [(1.40, -stride), (2.60, stride)].into_iter().enumerate() {
        let up = if lifted == Some(k) { 0.7 } else { 0.0 };
        let foot = [2.0 + st + up * 0.3, y, 0.5 + up];
        s.rod(Mat::Trousers, o([2.0, y, 2.4]), o(foot), 0.43);
        s.ellipsoid(
            Mat::Boots,
            o([foot[0] + 0.29, y, foot[2] - 0.11]),
            [0.69, 0.47, 0.44],
        );
    }
    // Base tunic: skirt hem below the belt, torso, pale linen collar, leather belt + gold buckle.
    s.rounded(
        Mat::Shirt,
        o([1.10, 1.06, 1.72]),
        o([2.90, 2.94, 2.45]),
        0.20,
    );
    s.rounded(
        Mat::Shirt,
        o([1.16, 1.12, 2.33]),
        o([2.84, 2.88, 4.92]),
        0.42,
    );
    s.ellipsoid(Mat::Plaster, o([2.12, 2.0, 4.80]), [0.93, 1.06, 0.25]);
    // Over-garments layered on top of the tunic.
    match outfit {
        Outfit::CarrierCap | Outfit::CarrierBare => {
            // Bring the strap clear of the tunic on both sides. The pouch
            // hangs behind the swinging hand, with a flap and brass stud.
            for x in [2.87, 1.13] {
                s.rod(Mat::Plank, o([x, 1.27, 4.58]), o([x, 2.84, 2.79]), 0.15)
                    .tone(3);
            }
            s.rounded(
                Mat::Beam,
                o([1.27, 2.77, 1.79]),
                o([2.39, 3.54, 2.82]),
                0.21,
            );
            s.rounded(
                Mat::Plank,
                o([1.24, 2.75, 2.38]),
                o([2.40, 3.60, 2.89]),
                0.16,
            );
            s.ellipsoid(Mat::Gold, o([1.77, 3.59, 2.32]), [0.18, 0.12, 0.18]);
        }
        Outfit::Farm => {
            // Dark open vest over the shirt, leaving the front shirt & pale collar visible.
            s.rounded(
                Mat::Bark,
                o([1.02, 1.02, 2.75]),
                o([2.15, 2.98, 4.86]),
                0.24,
            );
            for y0 in [1.02, 2.35] {
                s.rounded(
                    Mat::Bark,
                    o([1.95, y0, 2.75]),
                    o([2.96, y0 + 0.63, 4.82]),
                    0.18,
                );
            }
        }
        Outfit::Woodcutter => {
            // Sleeveless leather jerkin with broad shoulder pads.
            s.rounded(
                Mat::Beam,
                o([1.04, 1.00, 2.65]),
                o([2.96, 3.00, 4.90]),
                0.28,
            );
            for y in [0.92, 3.08] {
                s.ellipsoid(Mat::Bark, o([2.0, y, 4.72]), [0.80, 0.46, 0.36]);
            }
        }
        Outfit::Forester => {
            // Short draped woodland cloak flaring behind the shoulders + gold throat clasp.
            s.ellipsoid(Mat::Banner, o([1.78, 2.0, 4.58]), [1.28, 1.74, 0.55]);
            s.rounded(
                Mat::Banner,
                o([0.52, 0.82, 2.48]),
                o([1.80, 3.18, 4.78]),
                0.42,
            );
            s.ellipsoid(Mat::Gold, o([3.06, 2.0, 4.45]), [0.25, 0.32, 0.24]);
        }
        Outfit::Hunter => {
            // Back quiver with pale arrow fletching angled outward behind the left shoulder
            // (inside the 4×4 scene box) so it projects ~2 texels laterally past the hood in
            // facing 0 while remaining visible against the background in facing 1.
            s.rod(
                Mat::Bark,
                o([0.92, 1.35, 3.10]),
                o([0.55, 2.70, 5.80]),
                0.42,
            );
            s.rod(
                Mat::Plaster,
                o([0.55, 2.70, 5.80]),
                o([0.33, 3.30, 7.36]),
                0.27,
            );
            s.rod(
                Mat::Bark,
                o([2.90, 1.15, 4.78]),
                o([2.90, 2.85, 2.65]),
                0.20,
            );
        }
        Outfit::Fisher => {
            // Pale canvas bib-and-waist apron hanging over the breeches.
            s.rounded(
                Mat::Canvas,
                o([2.44, 1.24, 2.75]),
                o([3.04, 2.76, 4.46]),
                0.16,
            );
            s.rounded(
                Mat::Canvas,
                o([2.24, 1.04, 1.26]),
                o([3.06, 2.96, 2.66]),
                0.18,
            );
        }
        Outfit::Quarry => {
            // Heavy tan leather workman's apron over chest and upper legs.
            s.rounded(
                Mat::Plank,
                o([2.42, 1.20, 2.75]),
                o([3.04, 2.80, 4.50]),
                0.16,
            );
            s.rounded(
                Mat::Plank,
                o([2.20, 1.02, 1.28]),
                o([3.08, 2.98, 2.66]),
                0.18,
            );
        }
    }
    // Leather belt + brass buckle (drawn cleanly at the waist over tunic/jerkin/apron).
    s.rounded(
        Mat::Boots,
        o([1.08, 1.04, 2.36]),
        o([2.99, 2.96, 2.66]),
        0.16,
    )
    .tone(1);
    let buckle_x = 2.94;
    s.rounded(
        Mat::Gold,
        o([buckle_x, 1.74, 2.25]),
        o([buckle_x + 0.20, 2.26, 2.72]),
        0.08,
    );
    // Arms: rolled sleeves showing bare forearms on Farm/Woodcutter/Quarry, cuffed sleeves on the rest.
    let rolled = matches!(outfit, Outfit::Farm | Outfit::Woodcutter | Outfit::Quarry);
    for (side, hand) in [(-1., hands[0]), (1., hands[1])] {
        let shoulder = [2.0, 2.0 + side * 1.09, 4.62];
        // The elbow bends out from the torso. A high grip on an axe
        // reaches in front of the cheek, a load rests beside the temple.
        let elbow = if hand[2] > 5.8 && hand[0] > 3.0 {
            [3.24, 2.0 + side * 1.18, 5.28]
        } else if hand[2] > 6.8 {
            [2.64, 2.0 + side * 1.55, 5.58]
        } else {
            let mid = lerp(shoulder, hand, 0.5);
            [mid[0] - 0.10, 2.0 + side * 1.26, mid[2] - 0.22]
        };
        s.rod(Mat::Shirt, o(shoulder), o(elbow), 0.53).tone(SLEEVE);
        let cuff = lerp(elbow, hand, if rolled { 0.16 } else { 0.46 });
        if rolled {
            s.rod(Mat::Skin, o(elbow), o(hand), 0.35);
        } else {
            s.rod(Mat::Shirt, o(elbow), o(cuff), 0.44).tone(SLEEVE);
        }
        s.ellipsoid(Mat::Plaster, o(cuff), [0.50, 0.48, 0.44]);
        s.ellipsoid(Mat::Skin, o(hand), [0.44, 0.42, 0.49]);
    }
    // Keep the eye line and top of the head fixed. Extend the lower
    // face one texel into the collar so the jaw can round into a chin.
    s.ellipsoid(Mat::Skin, o([2.16, 2.0, HEAD_Z - 0.15]), [1.20, 1.30, 1.47]);
    s.ellipsoid(Mat::Hair, o([1.68, 2.0, 6.25]), [1.15, 1.31, 1.19]);
    // Per-outfit headgear (crowns sit near CAP_TOP so carried wares align, brims stay above brow/eyes).
    match outfit {
        Outfit::CarrierCap => {
            // A tapered felt crown, leather band and a thin projecting brim.
            // One brass pin on the satchel side keeps the turn legible.
            const BRIM: f32 = 7.06;
            const CROWN: f32 = CAP_TOP + 0.15;
            s.frustum(
                Mat::Banner,
                (1.81 + off, 2.0 + off),
                BRIM,
                CROWN,
                1.20,
                0.85,
            );
            s.ellipsoid(Mat::Beam, o([1.81, 2.0, BRIM + 0.25]), [1.30, 1.31, 0.22]);
            s.ellipsoid(Mat::Gold, o([2.12, 3.22, BRIM + 0.25]), [0.20, 0.15, 0.18]);
            s.ellipsoid(Mat::Banner, o([1.93, 2.0, BRIM]), [1.60, 1.51, 0.14]);
        }
        Outfit::CarrierBare => {
            // Bare-headed tousled hair: fuller crown and top tuft, leaving brow & eyes clear.
            s.ellipsoid(Mat::Hair, o([1.75, 2.0, 7.10]), [1.21, 1.34, 0.64]);
            s.ellipsoid(Mat::Hair, o([2.18, 1.82, 7.51]), [0.86, 0.95, 0.37]);
            s.ellipsoid(Mat::Hair, o([2.71, 2.33, 7.37]), [0.56, 0.55, 0.32]);
        }
        Outfit::Farm => {
            // Wide-brimmed golden straw hat with a coloured hatband, sitting high enough to clear the brow.
            s.ellipsoid(Mat::Grain, o([1.88, 2.0, 7.48]), [1.86, 1.92, 0.20]);
            s.ellipsoid(Mat::Banner, o([1.90, 2.0, 7.72]), [1.35, 1.36, 0.24]);
            s.ellipsoid(Mat::Grain, o([1.90, 2.0, 7.99]), [1.13, 1.14, 0.34]);
        }
        Outfit::Woodcutter => {
            // Tall domed knit cap with thick folded fur cuff, top bobble, and full sculpted beard.
            s.ellipsoid(Mat::Coat, o([1.95, 2.0, 7.22]), [1.54, 1.56, 0.34]);
            s.ellipsoid(Mat::Banner, o([1.90, 2.0, 7.68]), [1.18, 1.20, 0.58]);
            s.ellipsoid(Mat::Coat, o([1.84, 2.0, 8.26]), [0.42, 0.42, 0.34]);
            s.ellipsoid(Mat::Hair, o([2.76, 2.0, 4.86]), [0.85, 1.01, 0.67]);
        }
        Outfit::Forester => {
            // Swept-back pointed woodland cap with a pale feather plume.
            s.ellipsoid(Mat::Banner, o([1.95, 2.0, 7.30]), [1.34, 1.36, 0.48]);
            s.rod(
                Mat::Banner,
                o([1.75, 2.0, 7.45]),
                o([0.55, 2.0, 7.88]),
                0.44,
            );
            s.rod(
                Mat::Plaster,
                o([1.45, 2.55, 7.55]),
                o([0.85, 2.85, 8.40]),
                0.16,
            );
        }
        Outfit::Hunter => {
            // Deep pointed ranger hood enclosing the back/sides and trailing behind.
            s.ellipsoid(Mat::Banner, o([1.44, 2.0, 6.36]), [1.34, 1.62, 1.42]);
            s.ellipsoid(Mat::Banner, o([1.88, 2.0, 7.36]), [1.36, 1.40, 0.54]);
            s.rod(
                Mat::Banner,
                o([1.35, 2.0, 7.20]),
                o([0.48, 2.0, 6.32]),
                0.48,
            );
        }
        Outfit::Fisher => {
            // Broad oilskin sou'wester hat with swept-down rear rain flap.
            s.ellipsoid(Mat::Banner, o([1.92, 2.0, 7.53]), [1.28, 1.32, 0.49]);
            s.ellipsoid(Mat::Banner, o([2.44, 2.0, 7.36]), [1.22, 1.61, 0.22]);
            s.ellipsoid(Mat::Banner, o([1.22, 2.0, 6.56]), [1.12, 1.50, 1.06]);
        }
        Outfit::Quarry => {
            // Tied forehead bandana with bare hair crown and fluttering back tails visible from every side.
            s.ellipsoid(Mat::Hair, o([1.86, 2.0, 7.36]), [1.14, 1.24, 0.46]);
            s.ellipsoid(Mat::Banner, o([1.92, 2.0, 7.17]), [1.42, 1.52, 0.27]);
            s.rod(
                Mat::Banner,
                o([0.75, 2.0, 7.12]),
                o([0.16, 1.22, 6.38]),
                0.24,
            );
            s.rod(
                Mat::Banner,
                o([0.75, 2.0, 7.12]),
                o([0.16, 2.78, 6.65]),
                0.24,
            );
        }
    }
}

/// A walking settler facing +x in walk frame `frame` (0..4): feet planted wide apart in frames
/// 0 and 2, one foot lifted passing the other in 1 and 3, the arms swinging against the legs;
/// or standing ([`STAND`]), feet together on the ground. `carrying`: the right hand up steadying
/// the load on the cap instead.
#[cfg(test)]
fn walker(frame: usize, carrying: bool) -> Scene {
    walker_outfit(frame, carrying, Outfit::CarrierCap)
}

fn walker_outfit(frame: usize, carrying: bool, outfit: Outfit) -> Scene {
    let mut s = Scene::new(4, 4, 9);
    // Frame 0 has the left foot forward, frame 2 the right: from 0 to 2 the right foot swings
    // forward past the planted left, lifted in frame 1, and from 2 back to 0 the left, in 3.
    let (stride, lifted) = if frame == STAND {
        (0.0, None)
    } else {
        (
            [1.0, 0.0, -1.0, 0.0][frame % 4],
            [None, Some(0), None, Some(1)][frame % 4],
        )
    };
    let swing = |y: f32, k: f32| [2.08 + k * 0.96, y, 2.88 + k.abs() * 0.30];
    let right = if carrying {
        [2.51, 0.46, 6.96]
    } else {
        swing(0.8, stride)
    };
    figure(
        &mut s,
        0.0,
        [right, swing(3.20, -stride)],
        stride,
        lifted,
        outfit,
    );
    s
}

/// A settler at work, holding the tools for this pose and wearing its trade's outfit.
fn worker(pose: Pose, frame: usize) -> Scene {
    let (mut scene, hands, stride) = models::worker(pose, frame);
    figure(
        &mut scene,
        models::WORKER_OFFSET,
        hands,
        stride,
        None,
        Outfit::of_trade(Trade::of_pose(pose)),
    );
    scene
}

/// A roe deer facing +x in walk frame `frame` (0..4), or grazing ([`GRAZE`]), as
/// drawn to read at a few texels from any side: a big head with long ears, a pale rump patch,
/// thick legs and, when grazing, the head turned out to one side, so
/// a deer seen from behind still shows it. `facing` (the quarter turn it will be drawn at)
/// picks the side the camera sees ([`towards_camera`]).
pub(crate) fn deer(frame: usize, stag: bool, facing: u32) -> Scene {
    deer_with_head(frame, stag, 1.5 * towards_camera(facing))
}

/// The deer for the first-person walk, seen from every side: grazing, its head goes straight
/// down in front instead of turning towards one camera.
pub(crate) fn deer_all_round(frame: usize, stag: bool) -> Scene {
    deer_with_head(frame, stag, 0.0)
}

/// A deer whose grazing head is turned `aside` along its y: a sprite turns it out from behind
/// the rump towards the camera.
fn deer_with_head(frame: usize, stag: bool, aside: f32) -> Scene {
    let mut s = Scene::new(8, 8, 10);
    let graze = frame == GRAZE;
    let st = if graze {
        0.0
    } else {
        [1.0, 0.0, -1.0, 0.0][frame % 4] * 0.9
    };
    let y = 4.0;
    for (hx, ly, swing) in [
        (2.5, 3.45, st),
        (2.5, 4.55, -st),
        (5.5, 3.45, -st),
        (5.5, 4.55, st),
    ] {
        let foot = [hx + swing, ly, 0.35];
        s.rod(Mat::Coat, [hx, ly, 3.6], foot, 0.38);
        s.ellipsoid(Mat::Dark, [foot[0] + 0.1, ly, 0.3], [0.4, 0.34, 0.32])
            .tone(0);
    }
    s.ellipsoid(Mat::Coat, [4.0, y, 4.1], [2.45, 1.05, 1.05]);
    s.ellipsoid(Mat::Coat, [3.9, y, 3.6], [2.0, 0.9, 0.6])
        .tone(3);
    s.ellipsoid(Mat::Plaster, [1.65, y, 4.35], [0.55, 0.85, 0.85])
        .tone(2);
    let head = if graze {
        [6.9, y + aside, 1.6]
    } else {
        [6.6, y, 7.0]
    };
    s.rod(
        Mat::Coat,
        [5.6, y, 4.6],
        [head[0] - 0.3, head[1], head[2] - 0.1],
        0.55,
    );
    s.ellipsoid(Mat::Coat, head, [0.95, 0.6, 0.62]);
    s.ellipsoid(
        Mat::Dark,
        [head[0] + 0.85, head[1], head[2] - 0.15],
        [0.26, 0.28, 0.26],
    )
    .tone(0);
    for side in [-1.0, 1.0] {
        let ear = [head[0] - 0.45, head[1] + side * 0.6, head[2] + 0.7];
        s.ellipsoid(Mat::Coat, ear, [0.24, 0.24, 0.55]).tone(1);
        if stag {
            let base = [head[0] - 0.1, head[1] + side * 0.25, head[2] + 0.5];
            let tip = [base[0] - 0.45, base[1] + side * 0.4, base[2] + 1.8];
            s.rod(Mat::Bark, base, tip, 0.17).tone(1);
            s.rod(
                Mat::Bark,
                [base[0] - 0.15, base[1] + side * 0.12, base[2] + 0.8],
                [base[0] + 0.45, base[1] + side * 0.2, base[2] + 1.4],
                0.15,
            )
            .tone(1);
        }
    }
    s
}

/// Which way along its own y (+1 or -1) a model facing +x turns towards the camera once it is
/// turned `facing` quarters. The camera looks down from +x +y, and a quarter turn takes +x to
/// +y and +y to -x: unturned, +y faces the camera; turned once, -y does (it lands on +x); and
/// so on round.
fn towards_camera(facing: u32) -> f32 {
    if matches!(facing % 4, 0 | 3) {
        1.0
    } else {
        -1.0
    }
}

enum Baked {
    Single(Image),
    Person(PersonImages),
}

/// GPU-uploaded equivalent of [`Baked`], uploaded incrementally in [`PixelBake::advance`] so the
/// final frame never stalls uploading hundreds of textures at once.
enum Uploaded {
    Sprite(Sprite),
    Pair((Sprite, Sprite)),
    Person(Box<PersonSprite>),
}

impl Uploaded {
    fn from_baked(baked: Baked) -> Self {
        match baked {
            Baked::Single(im) => match im.tint {
                Some(_) => Uploaded::Pair(person_sprites(&im)),
                None => Uploaded::Sprite(sprite(&im)),
            },
            Baked::Person(im) => Uploaded::Person(Box::new(PersonSprite::from_images(&im))),
        }
    }
}

type PersonJob = Box<dyn FnOnce() -> PersonImages + Send>;
type Job = Box<dyn FnOnce() -> Baked + Send>;

/// The walking and standing carrier poses (capped, 3 variants each), by [`person_slot`].
fn person_jobs() -> Vec<PersonJob> {
    (0..2 * FACINGS * PERSON_FRAMES)
        .map(|slot| {
            let (carrying, f, i) = (
                slot >= FACINGS * PERSON_FRAMES,
                (slot / PERSON_FRAMES % FACINGS) as u32,
                slot % PERSON_FRAMES,
            );
            Box::new(move || {
                render_person_variants(
                    &walker_outfit(i, carrying, Outfit::CarrierCap).turned(f),
                    f,
                    Trade::Carrier,
                )
            }) as PersonJob
        })
        .collect()
}

const OUTFIT_SLOTS: usize = 2 * FACINGS * PERSON_FRAMES;

/// The first block in jobs() is the bare carrier, then one per worker trade.
/// Wait for a whole outfit so turning or picking up a load never changes clothes.
fn outfit_range(trade: Trade, id: u32) -> Option<std::ops::Range<usize>> {
    let block = match trade {
        Trade::Carrier if id as usize % VARIANTS == 1 => 0,
        Trade::Carrier => return None,
        _ => 1 + Trade::WORKER_TRADES.iter().position(|&t| t == trade)?,
    };
    Some(block * OUTFIT_SLOTS..(block + 1) * OUTFIT_SLOTS)
}

/// The first 40 columns hold walkers. The 12 wider columns beside them
/// accommodate long tools. Both use the map's texel size, the 8° camera
/// and three palette rows plus a shared shirt mask per outfit or action.
pub const WALK_ATLAS: &[u8] = include_bytes!("../../../assets/walk-settlers.png");
pub const CELL_HEIGHT: usize = 48;
const WALK_WIDTH: usize = 32;
const WORK_WIDTH: usize = 48;
const WORK_LEFT: usize = OUTFIT_SLOTS * WALK_WIDTH;

#[derive(Clone, Copy, Debug)]
pub struct WalkCells {
    pub left: usize,
    pub width: usize,
    pub anchor: (usize, usize),
    pub body: usize,
    pub shirt: usize,
}

impl WalkCells {
    fn walker(outfit: usize, slot: usize, id: u32) -> Self {
        let row = outfit * (VARIANTS + 1);
        Self {
            left: slot * WALK_WIDTH,
            width: WALK_WIDTH,
            anchor: (16, 38),
            body: row + id as usize % VARIANTS,
            shirt: row + VARIANTS,
        }
    }

    fn worker(pose: usize, slot: usize, id: u32) -> Self {
        let row = pose * (VARIANTS + 1);
        Self {
            left: WORK_LEFT + slot * WORK_WIDTH,
            width: WORK_WIDTH,
            anchor: (24, 42),
            body: row + id as usize % VARIANTS,
            shirt: row + VARIANTS,
        }
    }
}

pub fn walk_cells(
    trade: Trade,
    id: u32,
    dir: Vec2,
    moving: bool,
    phase: f32,
    carrying: bool,
) -> WalkCells {
    // Put the capped carrier first, then use exactly the map's outfit order.
    let outfit = outfit_range(trade, id).map_or(0, |r| 1 + r.start / OUTFIT_SLOTS);
    let col = person_slot(carrying, facing(dir), person_frame(moving, phase));
    WalkCells::walker(outfit, col, id)
}

fn pose_index(pose: Pose) -> usize {
    Pose::ALL
        .iter()
        .position(|&q| q == pose)
        .expect("every pose is in Pose::ALL")
}

pub fn work_cells(pose: Pose, id: u32, dir: Vec2, frame: usize) -> WalkCells {
    WalkCells::worker(
        pose_index(pose),
        facing(dir) * POSE_FRAMES + frame % POSE_FRAMES,
        id,
    )
}

pub struct Walkers<'a>(&'a [Uploaded]);

impl<'a> Walkers<'a> {
    pub fn person(
        self,
        trade: Trade,
        id: u32,
        dir: Vec2,
        moving: bool,
        phase: f32,
        carrying: bool,
    ) -> Option<(&'a Sprite, &'a Sprite)> {
        let outfit = self.0.get(outfit_range(trade, id)?)?;
        let slot = person_slot(carrying, facing(dir), person_frame(moving, phase));
        match &outfit[slot] {
            Uploaded::Pair((body, shirt)) => Some((body, shirt)),
            Uploaded::Person(p) => Some(p.get(id)),
            Uploaded::Sprite(_) => unreachable!("walker without a shirt"),
        }
    }
}

/// The remaining poses, trade outfits, animals and wares, in the order [`PixelFolk::from_uploaded`]
/// takes them.
fn jobs() -> Vec<Job> {
    let mut jobs: Vec<Job> = Vec::new();
    // Bare-headed carrier variant (`id % VARIANTS == 1`).
    for slot in 0..2 * FACINGS * PERSON_FRAMES {
        let (carrying, f, i) = (
            slot >= FACINGS * PERSON_FRAMES,
            (slot / PERSON_FRAMES % FACINGS) as u32,
            slot % PERSON_FRAMES,
        );
        jobs.push(Box::new(move || {
            Baked::Single(render_person_variant(
                &walker_outfit(i, carrying, Outfit::CarrierBare).turned(f),
                f,
                Trade::Carrier,
                1,
            ))
        }));
    }
    // Walking/standing outfits for each non-carrier trade (3 variants each from one ray-march).
    for trade in Trade::WORKER_TRADES {
        let outfit = Outfit::of_trade(trade);
        for slot in 0..2 * FACINGS * PERSON_FRAMES {
            let (carrying, f, i) = (
                slot >= FACINGS * PERSON_FRAMES,
                (slot / PERSON_FRAMES % FACINGS) as u32,
                slot % PERSON_FRAMES,
            );
            jobs.push(Box::new(move || {
                Baked::Person(render_person_variants(
                    &walker_outfit(i, carrying, outfit).turned(f),
                    f,
                    trade,
                ))
            }));
        }
    }
    for pose in Pose::ALL {
        let trade = Trade::of_pose(pose);
        for f in 0..FACINGS as u32 {
            for i in 0..POSE_FRAMES {
                jobs.push(Box::new(move || {
                    Baked::Person(render_person_variants(&worker(pose, i).turned(f), f, trade))
                }));
            }
        }
    }
    for stag in [false, true] {
        for f in 0..FACINGS as u32 {
            for i in 0..=GRAZE {
                jobs.push(Box::new(move || {
                    Baked::Single(render(&deer(i, stag, f).turned(f), 1.0, None))
                }));
            }
        }
    }
    for f in 0..FACINGS as u32 {
        for i in 0..WALK_FRAMES {
            jobs.push(Box::new(move || {
                Baked::Single(render(&nature::pack_donkey(i).turned(f), 1.0, None))
            }));
        }
    }
    for donkey in [false, true] {
        for young in [false, true] {
            for f in 0..FACINGS as u32 {
                for i in 0..WALK_FRAMES {
                    jobs.push(Box::new(move || {
                        let sc = if donkey {
                            nature::donkey(i, young)
                        } else {
                            nature::pig(i, young)
                        };
                        Baked::Single(render(&sc.turned(f), 1.0, None))
                    }));
                }
            }
        }
    }
    for i in 0..WARES.len() {
        jobs.push(Box::new(move || {
            Baked::Single(render(&props::ware(i), WARE_DETAIL / WARE_ENLARGE, None))
        }));
    }
    jobs
}

/// Budgeted ray-march and upload queue shared by [`PixelBake`] and tests.
struct BakeQueue<U> {
    /// Still to ray-march, the next last.
    jobs: Vec<Job>,
    /// Ray-marched images awaiting GPU upload, in FIFO order.
    pending_upload: std::collections::VecDeque<Baked>,
    /// Uploaded items, in original [`jobs`] order.
    uploaded: Vec<U>,
}

impl<U> BakeQueue<U> {
    fn new(mut jobs: Vec<Job>) -> Self {
        jobs.reverse();
        Self {
            jobs,
            pending_upload: std::collections::VecDeque::new(),
            uploaded: Vec::new(),
        }
    }

    /// Advances ray-marching and uploading for up to `budget` seconds (at least one unit of work
    /// per call), or drains everything when `budget` is `None`. Checks the deadline after every
    /// uploaded item so texture/mipmap creation never stalls a frame.
    fn advance(
        &mut self,
        budget: Option<f64>,
        now: impl FnMut() -> f64,
        upload: impl FnMut(Baked) -> U,
    ) -> Option<Vec<U>> {
        let batch = Self::batch_size(budget.is_some());
        self.advance_with_batch(budget, batch, now, upload)
    }

    fn batch_size(interactive: bool) -> usize {
        if cfg!(target_arch = "wasm32") {
            1
        } else {
            let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
            if interactive { cores.min(4) } else { cores }
        }
    }

    fn advance_with_batch(
        &mut self,
        budget: Option<f64>,
        batch: usize,
        mut now: impl FnMut() -> f64,
        mut upload: impl FnMut(Baked) -> U,
    ) -> Option<Vec<U>> {
        let deadline = budget.map(|seconds| now() + seconds);
        let mut did_work = false;
        loop {
            while let Some(item) = self.pending_upload.pop_front() {
                self.uploaded.push(upload(item));
                did_work = true;
                if deadline.is_some_and(|end| now() >= end) {
                    break;
                }
            }
            if self.jobs.is_empty() && self.pending_upload.is_empty() {
                return Some(std::mem::take(&mut self.uploaded));
            }
            if did_work && deadline.is_some_and(|end| now() >= end) {
                return None;
            }
            if !self.jobs.is_empty() {
                let rest = self.jobs.len().saturating_sub(batch.max(1));
                let mut chunk = self.jobs.split_off(rest);
                chunk.reverse();
                self.pending_upload.extend(crate::figures::parallel(chunk));
                did_work = true;
                if deadline.is_some_and(|end| now() >= end) {
                    return None;
                }
            }
        }
    }
}

/// The remaining pixel art renders and uploads a few images a frame to keep the game responsive.
/// Both CPU ray-marching and GPU texture/mipmap creation share the frame `budget`, so finishing
/// never stalls a frame with a bulk upload.
pub struct PixelBake(BakeQueue<Uploaded>);

impl PixelBake {
    pub fn new() -> PixelBake {
        PixelBake(BakeQueue::new(jobs()))
    }

    pub fn walkers(&self) -> Walkers<'_> {
        Walkers(&self.0.uploaded)
    }

    /// Renders and uploads images for about `budget` seconds (at least one ray-march batch or
    /// upload item), or finishes all of them with `None`. Returns the folk once every image is
    /// rendered and uploaded.
    pub fn advance(&mut self, budget: Option<f64>) -> Option<PixelFolk> {
        self.0
            .advance(budget, macroquad::time::get_time, Uploaded::from_baked)
            .map(PixelFolk::from_uploaded)
    }
}

fn sprite(im: &Image) -> Sprite {
    Sprite::pixel(im.width, im.height, &im.rgba, im.anchor, DENSITY)
}

fn person_sprites(im: &Image) -> (Sprite, Sprite) {
    let shirt = im.tint.as_ref().expect("baked with its shirt");
    (
        sprite(im),
        Sprite::pixel(im.width, im.height, shirt, im.anchor, DENSITY),
    )
}

impl PixelFolk {
    /// Assembles the folk from sprites already uploaded incrementally in [`jobs`] order (zero
    /// GPU work on the final frame).
    fn from_uploaded(uploaded: Vec<Uploaded>) -> PixelFolk {
        let mut it = uploaded.into_iter();
        fn take_sprite(it: &mut std::vec::IntoIter<Uploaded>, n: usize) -> Vec<Sprite> {
            it.by_ref()
                .take(n)
                .map(|u| match u {
                    Uploaded::Sprite(s) => s,
                    _ => panic!("expected Sprite"),
                })
                .collect()
        }
        fn take_person(it: &mut std::vec::IntoIter<Uploaded>, n: usize) -> Vec<PersonSprite> {
            it.by_ref()
                .take(n)
                .map(|u| match u {
                    Uploaded::Person(p) => *p,
                    _ => panic!("expected PersonSprite"),
                })
                .collect()
        }
        let walking = it
            .by_ref()
            .take(OUTFIT_SLOTS * (1 + Trade::WORKER_TRADES.len()))
            .collect();
        let workers = Vec::from_fn(Pose::ALL.len(), |_| {
            Vec::from_fn(FACINGS, |_| take_person(&mut it, POSE_FRAMES))
        });
        let mut animal = |frames| Vec::from_fn(FACINGS, |_| take_sprite(&mut it, frames));
        let deer = Vec::from_fn(2, |_| animal(GRAZE + 1));
        let donkey = animal(WALK_FRAMES);
        let herd = Vec::from_fn(4, |_| animal(WALK_FRAMES));
        let wares = take_sprite(&mut it, WARES.len());
        debug_assert!(it.next().is_none(), "every uploaded item was consumed");
        PixelFolk {
            walking,
            workers,
            deer,
            donkey,
            herd,
            wares,
        }
    }

    pub fn walkers(&self) -> Walkers<'_> {
        Walkers(&self.walking)
    }

    /// A worker at work in frame `frame` of `pose`, facing `dir`, for settler `id`.
    pub fn worker(&self, pose: Pose, id: u32, dir: Vec2, frame: usize) -> (&Sprite, &Sprite) {
        self.workers[pose_index(pose)][facing(dir)][frame % POSE_FRAMES].get(id)
    }

    /// A deer heading along `dir`; standing deer may be grazing.
    pub fn deer(&self, dir: Vec2, moving: bool, phase: f32, stag: bool, grazing: bool) -> &Sprite {
        let frame = if !moving && grazing {
            GRAZE
        } else {
            walk_frame(moving, phase)
        };
        &self.deer[stag as usize][facing(dir)][frame]
    }

    /// A pack donkey heading along `dir`.
    pub fn donkey(&self, dir: Vec2, moving: bool, phase: f32) -> &Sprite {
        &self.donkey[facing(dir)][walk_frame(moving, phase)]
    }

    /// A pig or `donkey` in a pen (`young`: a piglet or foal).
    pub fn pen_animal(
        &self,
        donkey: bool,
        young: bool,
        dir: Vec2,
        moving: bool,
        phase: f32,
    ) -> &Sprite {
        &self.herd[donkey as usize * 2 + young as usize][facing(dir)][walk_frame(moving, phase)]
    }

    /// Ware `i` (by [`WARES`] index).
    pub fn ware(&self, i: usize) -> &Sprite {
        &self.wares[i]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk_pose(outfit: usize, slot: usize) -> PersonImages {
        let (trade, clothes) = match outfit {
            0 => (Trade::Carrier, Outfit::CarrierCap),
            1 => (Trade::Carrier, Outfit::CarrierBare),
            i => {
                let trade = Trade::WORKER_TRADES[i - 2];
                (trade, Outfit::of_trade(trade))
            }
        };
        let f = (slot / PERSON_FRAMES % FACINGS) as u32;
        let sc = walker_outfit(slot % PERSON_FRAMES, slot >= OUTFIT_SLOTS / 2, clothes).turned(f);
        eye_level(&sc, f, trade)
    }

    fn work_pose(pose: Pose, slot: usize) -> PersonImages {
        let f = (slot / POSE_FRAMES) as u32;
        let sc = worker(pose, slot % POSE_FRAMES).turned(f);
        eye_level(&sc, f, Trade::of_pose(pose))
    }

    fn eye_level(sc: &Scene, f: u32, trade: Trade) -> PersonImages {
        let mut grid = march_view::<true>(sc, FOLK);
        // From below the sou'wester the top of the forehead catches a bright strip.
        // Keep the skin under the brim in the same shade as the brow.
        if trade == Trade::Fisher && f < 2 {
            let brow = (grid.anchor.1 - HEAD_Z * grid.hh).round() as usize - 1;
            for t in grid.texels[..brow * grid.width].iter_mut().flatten() {
                if Some(t.part) == grid.head_part && t.paint.0 == Mat::Skin {
                    t.light = 0.45;
                }
            }
        }
        shade_person(&grid, f, trade)
    }

    const OUTFITS: usize = 2 + Trade::WORKER_TRADES.len();
    const WIDTH: usize = WORK_LEFT + WORK_WIDTH * FACINGS * POSE_FRAMES;
    const HEIGHT: usize = CELL_HEIGHT * (VARIANTS + 1) * OUTFITS;

    // Trim transparent margins from the larger tool scenes and keep the
    // footprint anchored for the entire swing.
    fn fitted(im: &PersonImages, layer: &[u8], cells: WalkCells) -> Vec<u8> {
        let mut bytes = vec![0; cells.width * CELL_HEIGHT * 4];
        for (i, rgba) in layer.as_chunks::<4>().0.iter().enumerate() {
            if rgba[3] == 0 {
                continue;
            }
            let x = (cells.anchor.0 + i % im.width) as i32 - im.anchor.0 as i32;
            let y = (cells.anchor.1 + i / im.width) as i32 - im.anchor.1 as i32;
            assert!(
                (2..cells.width as i32 - 2).contains(&x)
                    && (2..CELL_HEIGHT as i32 - 2).contains(&y),
                "missing padding at ({x}, {y}) in {cells:?}"
            );
            let dst = (y as usize * cells.width + x as usize) * 4;
            bytes[dst..dst + 4].copy_from_slice(rgba);
        }
        bytes
    }

    // Regenerate the checked-in texture with WALK_ATLAS=/path/to/walk-settlers.png.
    #[test]
    #[ignore]
    fn bake_walk_atlas() {
        let Ok(path) = std::env::var("WALK_ATLAS") else {
            return;
        };
        type CellJob = Box<dyn FnOnce() -> (WalkCells, PersonImages) + Send>;
        let mut jobs: Vec<CellJob> = Vec::new();
        for outfit in 0..OUTFITS {
            for col in 0..OUTFIT_SLOTS {
                jobs.push(Box::new(move || {
                    (WalkCells::walker(outfit, col, 0), walk_pose(outfit, col))
                }));
            }
        }
        for (i, pose) in Pose::ALL.into_iter().enumerate() {
            for col in 0..FACINGS * POSE_FRAMES {
                jobs.push(Box::new(move || {
                    (WalkCells::worker(i, col, 0), work_pose(pose, col))
                }));
            }
        }
        let mut bytes = vec![0; WIDTH * HEIGHT * 4];
        for (cells, im) in crate::figures::parallel(jobs) {
            for (layer, rgba) in im.bodies.iter().chain([&im.shirt]).enumerate() {
                let top = (cells.body + layer) * CELL_HEIGHT;
                for (dy, line) in fitted(&im, rgba, cells)
                    .chunks_exact(cells.width * 4)
                    .enumerate()
                {
                    // export_png flips the rows.
                    let dst = ((HEIGHT - 1 - top - dy) * WIDTH + cells.left) * 4;
                    bytes[dst..dst + line.len()].copy_from_slice(line);
                }
            }
        }
        macroquad::texture::Image {
            bytes,
            width: WIDTH as u16,
            height: HEIGHT as u16,
        }
        .export_png(&path);
    }

    #[test]
    fn walk_atlas_matches_the_outfit_and_phase() {
        let atlas = macroquad::texture::Image::from_file_with_format(WALK_ATLAS, None).unwrap();
        assert_eq!(
            (atlas.width as usize, atlas.height as usize),
            (WIDTH, HEIGHT)
        );
        assert!(atlas.width <= 2048 && atlas.height <= 2048);
        let compare = |cells: WalkCells, id: u32, im: PersonImages| {
            for (row, layer) in [
                (cells.body, &im.bodies[id as usize % VARIANTS]),
                (cells.shirt, &im.shirt),
            ] {
                let expected = fitted(&im, layer, cells);
                for (dy, line) in expected.chunks_exact(cells.width * 4).enumerate() {
                    let start = ((row * CELL_HEIGHT + dy) * WIDTH + cells.left) * 4;
                    assert_eq!(
                        &atlas.bytes[start..start + line.len()],
                        line,
                        "stale walk atlas at {cells:?}, row {row}"
                    );
                }
            }
        };
        let dirs = [
            Vec2::ONE,
            Vec2::new(-1., 1.),
            -Vec2::ONE,
            Vec2::new(1., -1.),
        ];
        for (i, trade) in [Trade::Carrier, Trade::Carrier]
            .into_iter()
            .chain(Trade::WORKER_TRADES)
            .enumerate()
        {
            let id = (i % VARIANTS) as u32;
            let f = i % FACINGS;
            let moving = i % 2 == 0;
            let carrying = i % 3 == 0;
            let cells = walk_cells(trade, id, dirs[f], moving, 0.5, carrying);
            let slot = person_slot(carrying, f, if moving { 2 } else { STAND });
            assert_eq!(cells.left, slot * WALK_WIDTH);
            compare(cells, id, walk_pose(i, slot));
        }
        for (i, pose) in Pose::ALL.into_iter().enumerate() {
            let f = i % FACINGS;
            let frame = i % POSE_FRAMES;
            let cells = work_cells(pose, i as u32, dirs[f], frame);
            compare(cells, i as u32, work_pose(pose, f * POSE_FRAMES + frame));
        }
    }

    // Both projections use the same upper lip colours and leave bare faces alone.
    fn upper_lip(trade: Trade, variant: usize, skin: [u8; 3]) -> [u8; 3] {
        match (trade, variant) {
            (_, 1) => [108, 68, 44],
            (Trade::Woodcutter, 0) => [128, 88, 56],
            _ => skin,
        }
    }

    #[test]
    fn walk_atlas_keeps_blocky_faces_above_the_same_foot_anchor() {
        let atlas = macroquad::texture::Image::from_file_with_format(WALK_ATLAS, None).unwrap();
        assert!(
            atlas
                .bytes
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[3] == 0 || p[3] == 255)
        );
        // Inspect every front-facing frame. A brim, arm or load must not
        // cost an eye or bring the sun-yellow block back between the eyes.
        for (i, trade) in [Trade::Carrier, Trade::Carrier]
            .into_iter()
            .chain(Trade::WORKER_TRADES)
            .enumerate()
        {
            for id in 0..VARIANTS as u32 {
                let pal = palette_for(trade, id as usize);
                let skin = shade_with((Mat::Skin, None), MID_BAND, Some(pal));
                for slot in 0..OUTFIT_SLOTS {
                    let f = slot / PERSON_FRAMES % FACINGS;
                    if f >= 2 {
                        continue;
                    }
                    let cells = WalkCells::walker(i, slot, id);
                    assert_eq!((cells.width, cells.anchor), (32, (16, 38)));
                    let x = cells.left + cells.anchor.0;
                    // The original two-texel eyes sit 22 texels above the foot.
                    let eye_y = cells.body * CELL_HEIGHT + cells.anchor.1 - 22;
                    let pixel = |dx: usize, dy: usize| {
                        let col = if f == 0 { x + dx } else { x - dx - 1 };
                        let start = ((eye_y + dy) * WIDTH + col) * 4;
                        &atlas.bytes[start..start + 3]
                    };
                    for dy in 0..=1 {
                        for (dx, expected) in [INK, skin, skin, INK].into_iter().enumerate() {
                            assert_eq!(pixel(dx, dy), expected, "{cells:?}, x={dx}, y={dy}");
                        }
                    }
                    let cheek = shade_with((Mat::Skin, None), 1, Some(pal));
                    let expected = upper_lip(trade, id as usize, skin);
                    for dx in 0..=3 {
                        assert_eq!(pixel(dx, 2), expected, "{cells:?} uneven under-eye shading");
                    }
                    if trade == Trade::Carrier && id == 1 {
                        let mid = shade_with((Mat::Hair, None), MID_BAND, Some(pal));
                        let dark = shade_with((Mat::Hair, None), 0, Some(pal));
                        for (dx, hair) in [dark, mid, mid, dark].into_iter().enumerate() {
                            assert_eq!(pixel(dx, 3), hair, "{cells:?} moustache");
                        }
                        for dx in 0..=2 {
                            assert_eq!(pixel(dx, 4), cheek, "{cells:?} bare chin");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn straps_and_grips_are_visible_in_both_projections() {
        let views = |sc: &Scene| [ray_march(sc, FOLK), march_view::<true>(sc, FOLK)];
        for f in 0..FACINGS as u32 {
            for grid in views(&walker(STAND, false).turned(f)) {
                let strap = grid
                    .texels
                    .iter()
                    .flatten()
                    .filter(|t| t.paint == (Mat::Plank, Some(3)))
                    .count();
                assert!(strap >= 3, "satchel strap buried in the shirt, facing {f}");
            }
        }
        let check_grip = |sc: Scene| {
            for grid in views(&sc) {
                let raised = |t: &&Texel| {
                    t.paint.0 == Mat::Skin
                        && matches!(sc.prims.get(t.part).map(|p| &p.sdf),
                            Some(Sdf::Ellipsoid { c, r }) if r[0] < 0.5 && c[2] > 5.5)
                };
                let hand = grid.texels.iter().flatten().filter(raised).count();
                assert!(hand >= 2, "raised grip hidden by the head ({hand} texels)");
            }
        };
        check_grip(walker(STAND, true).turned(1));
        for pose in [Pose::Chop, Pose::Pick] {
            for frame in [0, 1] {
                for f in [0, 1] {
                    check_grip(worker(pose, frame).turned(f));
                }
            }
        }
    }

    fn opaque(im: &Image, rgba: &[u8]) -> usize {
        (0..im.width * im.height)
            .filter(|i| rgba[i * 4 + 3] > 0)
            .count()
    }

    #[test]
    fn outfits_unlock_in_order_before_the_rest_of_the_atlas() {
        assert_eq!(outfit_range(Trade::Carrier, 0), None);
        assert_eq!(outfit_range(Trade::Carrier, 1), Some(0..OUTFIT_SLOTS));
        let mut uploaded = vec![(); OUTFIT_SLOTS];
        for trade in Trade::WORKER_TRADES {
            let slots = outfit_range(trade, 0).unwrap();
            assert_eq!(slots.start, uploaded.len());
            uploaded.extend(vec![(); OUTFIT_SLOTS - 1]);
            assert!(uploaded.get(slots.clone()).is_none());
            uploaded.push(());
            assert_eq!(uploaded.get(slots).unwrap().len(), OUTFIT_SLOTS);
        }
        assert!(uploaded.len() < jobs().len());
    }

    #[test]
    fn a_walking_figure_is_small_and_chunky() {
        let im = render_person_variant(&walker(0, false), 0, Trade::Carrier, 0);
        let rows: Vec<usize> = (0..im.height)
            .filter(|y| (0..im.width).any(|x| im.rgba[(y * im.width + x) * 4 + 3] > 0))
            .collect();
        let tall = rows.last().unwrap() - rows.first().unwrap() + 1;
        assert!((32..=38).contains(&tall), "figure {tall} texels tall");
        // Few colours: the period's look, not a painting (6-bit quantized hue-shifted ramps).
        let mut colours: Vec<[u8; 3]> = im
            .rgba
            .chunks(4)
            .filter(|c| c[3] > 0)
            .map(|c| [c[0], c[1], c[2]])
            .collect();
        colours.sort();
        colours.dedup();
        assert!(colours.len() <= 48, "{} colours", colours.len());
        // Every texel is fully on or off: no blended edges.
        assert!(im.rgba.chunks(4).all(|c| c[3] == 0 || c[3] == 255));
        // The shirt comes on its own layer, and it is a good part of the figure.
        let shirt = opaque(&im, im.tint.as_ref().unwrap());
        assert!(
            shirt * 5 > opaque(&im, &im.rgba),
            "shirt {shirt} of {}",
            opaque(&im, &im.rgba)
        );
    }

    #[test]
    fn the_figure_sits_on_whole_texels_and_its_outline_closes() {
        let soft_skin = skin_ink(None);
        for f in 0..4 {
            let im = render(&walker(1, true).turned(f), 1.0, None);
            assert_eq!(im.anchor.0.fract(), 0.0);
            assert_eq!(im.anchor.1.fract(), 0.0);
            // Every texel at the silhouette's edge is ink, or softened skin ink where it borders skin.
            let px = |x: usize, y: usize| &im.rgba[(y * im.width + x) * 4..][..4];
            let mut saw_ink = false;
            let mut saw_soft_skin = false;
            for y in 1..im.height - 1 {
                for x in 1..im.width - 1 {
                    let edge = px(x, y)[3] > 0
                        && [px(x - 1, y), px(x + 1, y), px(x, y - 1), px(x, y + 1)]
                            .iter()
                            .any(|c| c[3] == 0);
                    if edge {
                        let rgb = &px(x, y)[..3];
                        assert!(
                            rgb == INK || rgb == soft_skin,
                            "texel ({x}, {y}) of facing {f} got {rgb:?}"
                        );
                        saw_ink |= rgb == INK;
                        saw_soft_skin |= rgb == soft_skin;
                    }
                }
            }
            assert!(saw_ink, "facing {f} lost outer ink outline");
            assert!(
                saw_soft_skin,
                "facing {f} missing softened outline next to skin"
            );
        }
    }

    /// `PIXEL_SHEET=out.png cargo test -p roadfolk pixel_sheet -- --ignored`: every image on
    /// grass, enlarged (`PIXEL_ZOOM`, 6 by default), with trade shirt tints.
    #[test]
    #[ignore]
    fn pixel_sheet() {
        let Ok(path) = std::env::var("PIXEL_SHEET") else {
            return;
        };
        let zoom: usize = std::env::var("PIXEL_ZOOM")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(6);
        let started = std::time::Instant::now();
        let p_baked: Vec<PersonImages> = crate::figures::parallel(person_jobs());
        let p_ms = started.elapsed();
        let rest_start = std::time::Instant::now();
        let r_baked: Vec<Baked> = crate::figures::parallel(jobs());
        let r_ms = rest_start.elapsed();
        eprintln!(
            "{} person + {} rest = {} ray-marches in {:.2?} (person {:.2?}, rest {:.2?})",
            p_baked.len(),
            r_baked.len(),
            p_baked.len() + r_baked.len(),
            started.elapsed(),
            p_ms,
            r_ms
        );
        let to_im = |p: &PersonImages, v: usize| Image {
            width: p.width,
            height: p.height,
            rgba: p.bodies[v].clone(),
            tint: Some(p.shirt.clone()),
            anchor: p.anchor,
        };
        let trade_shirt = |trade: Trade| -> [u32; 3] {
            match trade {
                Trade::Carrier => [78, 104, 160],
                Trade::Farm => [215, 185, 90],
                Trade::Woodcutter => [190, 60, 50],
                Trade::Forester => [60, 140, 70],
                Trade::Hunter => [110, 90, 50],
                Trade::Fisher => [50, 120, 150],
                Trade::Quarry => [90, 110, 150],
            }
        };
        let mut rows: Vec<(Vec<Image>, [u32; 3])> = Vec::new();
        let row_len = FACINGS * PERSON_FRAMES;
        // Row 0 & 1: Carrier walking/standing and carrying (variant 0, capped).
        rows.push((
            p_baked[0..row_len].iter().map(|p| to_im(p, 0)).collect(),
            trade_shirt(Trade::Carrier),
        ));
        rows.push((
            p_baked[row_len..2 * row_len]
                .iter()
                .map(|p| to_im(p, 0))
                .collect(),
            trade_shirt(Trade::Carrier),
        ));
        // Unpack `r_baked` in `jobs()` order.
        let mut it = r_baked.into_iter();
        fn take_single(it: &mut std::vec::IntoIter<Baked>, n: usize) -> Vec<Image> {
            it.by_ref()
                .take(n)
                .map(|b| match b {
                    Baked::Single(im) => im,
                    Baked::Person(_) => panic!("expected Single"),
                })
                .collect()
        }
        fn take_person(it: &mut std::vec::IntoIter<Baked>, n: usize) -> Vec<PersonImages> {
            it.by_ref()
                .take(n)
                .map(|b| match b {
                    Baked::Person(p) => p,
                    Baked::Single(_) => panic!("expected Person"),
                })
                .collect()
        }
        let bare = take_single(&mut it, 2 * row_len);
        // Row 2: Carrier bare-headed variant (walking/standing).
        rows.push((
            bare.into_iter().take(row_len).collect(),
            trade_shirt(Trade::Carrier),
        ));
        // Rows 3..9: Each non-carrier trade walking/standing (variant 0) in its own shirt colour.
        for trade in Trade::WORKER_TRADES {
            let walked = take_person(&mut it, 2 * row_len);
            rows.push((
                walked
                    .into_iter()
                    .take(row_len)
                    .map(|p| to_im(&p, 0))
                    .collect(),
                trade_shirt(trade),
            ));
        }
        // Rows 9..16: The 7 worker poses in their trade outfits.
        for pose in Pose::ALL {
            let work = take_person(&mut it, FACINGS * POSE_FRAMES);
            rows.push((
                work.into_iter().map(|p| to_im(&p, 0)).collect(),
                trade_shirt(Trade::of_pose(pose)),
            ));
        }
        // Animals & wares.
        for _ in 0..2 {
            rows.push((take_single(&mut it, FACINGS * (GRAZE + 1)), [255, 255, 255]));
        }
        for _ in 0..5 {
            rows.push((take_single(&mut it, FACINGS * WALK_FRAMES), [255, 255, 255]));
        }
        rows.push((take_single(&mut it, WARES.len()), [255, 255, 255]));

        let gap = 2;
        let width = rows
            .iter()
            .map(|(r, _)| r.iter().map(|im| im.width + gap).sum::<usize>())
            .max()
            .unwrap()
            * zoom;
        let height = rows
            .iter()
            .map(|(r, _)| r.iter().map(|im| im.height).max().unwrap() + gap)
            .sum::<usize>()
            * zoom;
        let mut px: Vec<u8> = (0..width * height)
            .flat_map(|_| [104u8, 140, 64, 255])
            .collect();
        let mut y0 = 0;
        for (row, shirt) in &rows {
            let mut x0 = 0;
            for im in row {
                for y in 0..im.height {
                    for x in 0..im.width {
                        let s = (y * im.width + x) * 4;
                        let mut c = [
                            im.rgba[s] as u32,
                            im.rgba[s + 1] as u32,
                            im.rgba[s + 2] as u32,
                        ];
                        if im.rgba[s + 3] == 0 {
                            continue;
                        }
                        if let Some(t) = &im.tint
                            && t[s + 3] > 0
                        {
                            c = [0, 1, 2].map(|i| (t[s + i] as u32 * shirt[i] / 224).min(255));
                        }
                        for dy in 0..zoom {
                            for dx in 0..zoom {
                                let d = (((y0 + y) * zoom + dy) * width + (x0 + x) * zoom + dx) * 4;
                                px[d..d + 3].copy_from_slice(&c.map(|v| v as u8));
                            }
                        }
                    }
                }
                x0 += im.width + gap;
            }
            y0 += row.iter().map(|im| im.height).max().unwrap() + gap;
        }
        let flipped: Vec<u8> = px.chunks(width * 4).rev().flatten().copied().collect();
        macroquad::texture::Image {
            bytes: flipped,
            width: width as u16,
            height: height as u16,
        }
        .export_png(&path);
    }

    /// A carrying figure raises its right hand to the load on its cap, the others keep their
    /// hands low; and [`Settlers::person`]'s slots hold the figure asked for.
    #[test]
    fn carriers_raise_a_hand_to_the_load() {
        let hands = |frame: usize, carrying: bool| -> Vec<f32> {
            walker(frame, carrying)
                .prims
                .iter()
                .filter_map(|p| match (p.mat, &p.sdf) {
                    (Some(Mat::Skin), Sdf::Ellipsoid { c, r }) if r[0] < 0.5 => Some(c[2]),
                    _ => None,
                })
                .collect()
        };
        for i in 0..PERSON_FRAMES {
            assert!(
                hands(i, true)[0] > CAP_TOP - 1.5,
                "frame {i}: the carrying hand is not up at the load"
            );
            assert!(
                hands(i, false).iter().all(|&z| z < 4.5),
                "frame {i}: an empty-handed figure raises a hand"
            );
        }
        let images = crate::figures::parallel(person_jobs());
        let mut differ = 0;
        for carrying in [false, true] {
            for f in 0..FACINGS {
                for i in 0..PERSON_FRAMES {
                    let want = render_person_variant(
                        &walker(i, carrying).turned(f as u32),
                        f as u32,
                        Trade::Carrier,
                        0,
                    );
                    assert!(
                        images[person_slot(carrying, f, i)].bodies[0] == want.rgba,
                        "slot of carrying {carrying}, facing {f}, frame {i} holds another figure"
                    );
                    differ += usize::from(
                        carrying && want.rgba != images[person_slot(false, f, i)].bodies[0],
                    );
                }
            }
        }
        assert!(
            differ > FACINGS,
            "carrying and empty-handed figures look alike"
        );
    }

    /// The lifted foot is the one swinging forward, and a standing figure has both feet down.
    #[test]
    fn the_swinging_foot_is_lifted_and_standing_feet_are_down() {
        // The boots' heights and how far forward they are: right, then left.
        let boots = |frame: usize| -> Vec<(f32, f32)> {
            walker(frame, false)
                .prims
                .iter()
                .filter_map(|p| match (p.mat, &p.sdf) {
                    (Some(Mat::Boots), Sdf::Ellipsoid { c, .. }) => Some((c[0], c[2])),
                    _ => None,
                })
                .collect()
        };
        for (frame, from, to) in [(1, 0, 2), (3, 2, 0)] {
            let (before, after) = (boots(from), boots(to));
            let lifted = boots(frame)
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.1.total_cmp(&b.1.1))
                .unwrap()
                .0;
            assert!(
                after[lifted].0 > before[lifted].0,
                "frame {frame} lifts the foot that is pushing back"
            );
        }
        let stand = boots(STAND);
        assert!(
            (stand[0].1 - stand[1].1).abs() < 1e-6 && (stand[0].0 - stand[1].0).abs() < 1e-6,
            "standing feet {stand:?}"
        );
        assert_eq!(person_frame(false, 0.3), STAND);
    }

    /// A grazing deer turns its head out to the side the camera sees, in every facing.
    #[test]
    fn grazing_deer_turn_their_heads_to_the_camera() {
        for f in 0..4u32 {
            let s = deer(GRAZE, false, f).turned(f);
            // The muzzle is the highest dark blob (the others are hooves).
            let nose = s
                .prims
                .iter()
                .filter_map(|p| match (p.mat, &p.sdf) {
                    (Some(Mat::Dark), Sdf::Ellipsoid { c, .. }) => Some(*c),
                    _ => None,
                })
                .max_by(|a, b| a[2].total_cmp(&b[2]))
                .unwrap();
            // Which way the deer faces once turned, and its side across that.
            let ahead = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][f as usize];
            let (dx, dy) = (nose[0] - 4.0, nose[1] - 4.0);
            let along = dx * ahead.0 + dy * ahead.1;
            let side = (dx - along * ahead.0, dy - along * ahead.1);
            assert!(
                side.0 + side.1 > 1.0,
                "facing {f}: the head turns away from the camera ({side:?})"
            );
        }
    }

    #[test]
    fn front_faces_have_two_separated_eyes_inside_skin_and_brow_contrast() {
        let hh = MODEL_H * DENSITY / PX_PER_WORLD / FOLK;
        let outfits = [
            (Outfit::CarrierCap, Trade::Carrier, 0),
            (Outfit::CarrierBare, Trade::Carrier, 1),
            (Outfit::Farm, Trade::Farm, 0),
            (Outfit::Woodcutter, Trade::Woodcutter, 0),
            (Outfit::Forester, Trade::Forester, 0),
            (Outfit::Hunter, Trade::Hunter, 0),
            (Outfit::Fisher, Trade::Fisher, 0),
            (Outfit::Quarry, Trade::Quarry, 0),
        ];
        for (outfit, trade, variant) in outfits {
            let pal = palette_for(trade, variant);
            let skin_mid = shade_with((Mat::Skin, None), MID_BAND, Some(pal));
            let brow_c = shade_with((Mat::Skin, None), 0, Some(pal));
            for carrying in [false, true] {
                for f in 0..2u32 {
                    let frames: &[usize] = if outfit == Outfit::CarrierCap {
                        &[0, 1, 2, 3, STAND]
                    } else {
                        &[0, STAND]
                    };
                    for &frame in frames {
                        let im = render_person_variant(
                            &walker_outfit(frame, carrying, outfit).turned(f),
                            f,
                            trade,
                            variant,
                        );
                        let px = |x: i32, y: i32| {
                            &im.rgba[(y as usize * im.width + x as usize) * 4..][..4]
                        };
                        let hx = im.anchor.0 as i32;
                        let eye_y = (im.anchor.1 - HEAD_Z * hh).round() as i32;
                        let fx = |dx: i32| if f == 0 { hx + dx } else { hx - 1 - dx };
                        for edx in [0, 3] {
                            let x = fx(edx);
                            for dy in 0..=1 {
                                assert_eq!(
                                    &px(x, eye_y + dy)[..3],
                                    &INK,
                                    "{outfit:?} missing eye at dx={edx} dy={dy} f={f} frame={frame} carrying={carrying}"
                                );
                                // Every eye texel must sit strictly inside the sprite (never touching transparent background).
                                for (nx, ny) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                                    assert_eq!(
                                        px(x + nx, eye_y + dy + ny)[3],
                                        255,
                                        "{outfit:?} eye touches outline at f={f} frame={frame}"
                                    );
                                }
                            }
                            // Brow contrast directly above each eye.
                            assert_eq!(
                                &px(x, eye_y - 1)[..3],
                                &brow_c,
                                "{outfit:?} missing brow contrast at dx={edx} f={f} frame={frame}"
                            );
                        }
                        // No isolated yellow stripe down the nose. Keep both
                        // eye sockets and the far margin the same skin midtone.
                        for dy in [0, 1] {
                            for dx in [1, 2, 4] {
                                assert_eq!(
                                    &px(fx(dx), eye_y + dy)[..3],
                                    &skin_mid,
                                    "{outfit:?} missing skin at dx={dx} f={f} frame={frame}"
                                );
                            }
                        }
                        let cheek = shade_with((Mat::Skin, None), 1, Some(pal));
                        let under_eye = upper_lip(trade, variant, skin_mid);
                        for dx in 0..=3 {
                            assert_eq!(
                                &px(fx(dx), eye_y + 2)[..3],
                                &under_eye,
                                "{outfit:?} uneven under-eye shading at dx={dx} f={f} frame={frame}"
                            );
                        }
                        if outfit == Outfit::CarrierBare {
                            let hair = shade_with((Mat::Hair, None), MID_BAND, Some(pal));
                            let tip = shade_with((Mat::Hair, None), 0, Some(pal));
                            for dx in 0..=2 {
                                assert_eq!(&px(fx(dx), eye_y + 4)[..3], &cheek, "bare chin");
                            }
                            if !carrying {
                                assert_eq!(&px(fx(-1), eye_y + 2)[..3], &tip, "near corner");
                                for (i, c) in [tip, tip, hair, hair, tip].iter().enumerate() {
                                    let x = fx(i as i32 - 1);
                                    assert_eq!(&px(x, eye_y + 3)[..3], c, "moustache bar");
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_trade_has_distinct_silhouette_and_variants_differ() {
        // Every trade's standing alpha mask (silhouette alone) differs from every other trade.
        let masks: Vec<(Trade, Vec<bool>)> = Trade::ALL
            .iter()
            .map(|&t| {
                let im = render_person_variant(
                    &walker_outfit(STAND, false, Outfit::of_trade(t)).turned(0),
                    0,
                    t,
                    0,
                );
                (t, im.rgba.chunks(4).map(|c| c[3] > 0).collect())
            })
            .collect();
        for i in 0..masks.len() {
            for j in (i + 1)..masks.len() {
                let diff = masks[i]
                    .1
                    .iter()
                    .zip(&masks[j].1)
                    .filter(|(a, b)| a != b)
                    .count();
                assert!(
                    diff >= 12,
                    "silhouettes of {:?} and {:?} differ by only {diff} texels",
                    masks[i].0,
                    masks[j].0
                );
            }
        }
        // Within each trade, all three appearance variants produce distinct sprites.
        for &t in &Trade::ALL {
            let imgs = render_person_variants(
                &walker_outfit(STAND, false, Outfit::of_trade(t)).turned(0),
                0,
                t,
            );
            assert_ne!(
                imgs.bodies[0], imgs.bodies[1],
                "{t:?} variants 0 and 1 match"
            );
            assert_ne!(
                imgs.bodies[1], imgs.bodies[2],
                "{t:?} variants 1 and 2 match"
            );
            assert_ne!(
                imgs.bodies[0], imgs.bodies[2],
                "{t:?} variants 0 and 2 match"
            );
        }
    }

    #[test]
    fn worker_face_pass_respects_occluding_hands_and_tools() {
        let hh = MODEL_H * DENSITY / PX_PER_WORLD / FOLK;
        for pose in [Pose::Chop, Pose::Pick] {
            let trade = Trade::of_pose(pose);
            let pal = Some(palette_for(trade, 0));
            for f in 0..2u32 {
                let sc = worker(pose, 1).turned(f);
                let grid = ray_march(&sc, FOLK);
                let with_face = shade_grid(&grid, Some(Mat::Shirt), Some(f), pal);
                let no_face = shade_grid(&grid, Some(Mat::Shirt), None, pal);
                fn px(im: &Image, x: i32, y: i32) -> &[u8] {
                    &im.rgba[(y as usize * im.width + x as usize) * 4..][..4]
                }
                let hx = with_face.anchor.0 as i32;
                let eye_y = (with_face.anchor.1 - HEAD_Z * hh).round() as i32;
                let fx = |dx: i32| if f == 0 { hx + dx } else { hx - 1 - dx };
                // In both front facings the raised hand/haft passes across the forward (far) eye (`dx = 3`),
                // leaving the near eye (`dx = 0`) visible and keeping the occluding hand/tool texels unchanged.
                let vx = fx(0);
                for dy in 0..=1 {
                    assert_eq!(
                        &px(&with_face, vx, eye_y + dy)[..3],
                        &INK,
                        "{pose:?} f={f} missing visible near eye dy={dy}"
                    );
                }
                let ox = fx(3);
                for dy in 0..=1 {
                    let after = &px(&with_face, ox, eye_y + dy)[..3];
                    let before = &px(&no_face, ox, eye_y + dy)[..3];
                    assert_eq!(
                        after, before,
                        "{pose:?} f={f}: face pass overwrote occluding hand/tool at dx=3 dy={dy}"
                    );
                    assert_ne!(
                        after, &INK,
                        "{pose:?} f={f}: expected occluding hand/tool (not INK) at dx=3 dy={dy}"
                    );
                }
            }
        }
        // Every front worker frame shows at least one eye texel and never alters shirt/tool texels.
        for pose in Pose::ALL {
            let trade = Trade::of_pose(pose);
            let pal = Some(palette_for(trade, 0));
            for f in 0..2u32 {
                for frame in 0..POSE_FRAMES {
                    let sc = worker(pose, frame).turned(f);
                    let grid = ray_march(&sc, FOLK);
                    let with_face = shade_grid(&grid, Some(Mat::Shirt), Some(f), pal);
                    let no_face = shade_grid(&grid, Some(Mat::Shirt), None, pal);
                    let hx = with_face.anchor.0 as i32;
                    let eye_y = (with_face.anchor.1 - HEAD_Z * hh).round() as i32;
                    let fx = |dx: i32| if f == 0 { hx + dx } else { hx - 1 - dx };
                    let has_eye = [0, 3].into_iter().any(|edx| {
                        (0..=1).any(|dy| {
                            let i =
                                ((eye_y + dy) as usize * with_face.width + fx(edx) as usize) * 4;
                            with_face.rgba[i..i + 3] == INK && no_face.rgba[i..i + 3] != INK
                        })
                    });
                    assert!(has_eye, "{pose:?} f={f} frame={frame}: no eye painted");
                    assert_eq!(
                        with_face.tint, no_face.tint,
                        "{pose:?} f={f} frame={frame}: shirt layer changed"
                    );
                }
            }
        }
    }

    #[test]
    fn bake_queue_budgets_uploads_across_frames_and_preserves_order() {
        let n = 40usize;
        let jobs: Vec<Job> = (0..n)
            .map(|id| {
                Box::new(move || {
                    Baked::Single(Image {
                        width: id,
                        height: 1,
                        rgba: Vec::new(),
                        tint: None,
                        anchor: (0.0, 0.0),
                    })
                }) as Job
            })
            .collect();
        let mut queue: BakeQueue<usize> = BakeQueue::new(jobs);
        let clock = std::cell::Cell::new(0.0f64);
        let mut per_frame_uploads = Vec::new();
        let result = loop {
            let mut uploaded_this_frame = 0usize;
            let done = queue.advance_with_batch(
                Some(0.012),
                12,
                || clock.get(),
                |b| {
                    // Simulate a 4 ms texture + mipmap upload per item.
                    clock.set(clock.get() + 0.004);
                    uploaded_this_frame += 1;
                    match b {
                        Baked::Single(im) => im.width,
                        Baked::Person(_) => unreachable!(),
                    }
                },
            );
            per_frame_uploads.push(uploaded_this_frame);
            if let Some(items) = done {
                break items;
            }
            // Next frame starts slightly later.
            clock.set(clock.get() + 0.001);
        };
        assert_eq!(
            result,
            (0..n).collect::<Vec<_>>(),
            "uploaded items must preserve job order"
        );
        assert!(
            per_frame_uploads.len() > 5,
            "uploads should span multiple frames, got {per_frame_uploads:?}"
        );
        assert!(
            per_frame_uploads.iter().all(|&u| u <= 4),
            "no single frame should stall uploading a huge batch: {per_frame_uploads:?}"
        );
        // Interactive native batch size is capped at 4 (full parallelism kept for unbudgeted finish_baking).
        assert!(BakeQueue::<usize>::batch_size(true) <= 4);
        assert!(BakeQueue::<usize>::batch_size(false) >= BakeQueue::<usize>::batch_size(true));
        assert!(crate::figures::parallel::<usize>(Vec::new()).is_empty());
    }

    #[test]
    fn hue_shifted_ramps_rim_light_and_soft_skin_outline() {
        // Hue shift: shadow has higher blue/red ratio than midtone; highlight has higher red/blue ratio.
        for mat in [Mat::Banner, Mat::Grain, Mat::Trousers, Mat::Coat] {
            let sh = shade((mat, None), 0);
            let mid = shade((mat, None), MID_BAND);
            let hi = shade((mat, None), BANDS.len() - 1);
            let rim = rim_shade((mat, None), hi, None);
            assert!(
                sh[2] as f32 / sh[0].max(1) as f32 > mid[2] as f32 / mid[0].max(1) as f32,
                "{mat:?} shadow {sh:?} not cooler than mid {mid:?}"
            );
            assert!(
                hi[0] as f32 / hi[2].max(1) as f32 > mid[0] as f32 / mid[2].max(1) as f32,
                "{mat:?} highlight {hi:?} not warmer than mid {mid:?}"
            );
            assert!(
                rim[0] as u32 + rim[1] as u32 + rim[2] as u32
                    > hi[0] as u32 + hi[1] as u32 + hi[2] as u32,
                "{mat:?} rim {rim:?} not brighter than highlight {hi:?}"
            );
        }
        // Rim light must never darken any channel compared to the shade it replaces (both midtone and highlight bands).
        for mat in [
            Mat::Plaster,
            Mat::Canvas,
            Mat::Grain,
            Mat::Shirt,
            Mat::Banner,
            Mat::Gold,
            Mat::Iron,
        ] {
            for tone in [None, Some(0), Some(1), Some(2)] {
                let paint = (mat, tone);
                for band in [MID_BAND, BANDS.len() - 1] {
                    let replaced = shade(paint, band);
                    let rim = rim_shade(paint, replaced, None);
                    for ch in 0..3 {
                        assert!(
                            rim[ch] >= replaced[ch],
                            "{paint:?} band={band} rim {rim:?} darkened channel {ch} vs {replaced:?}"
                        );
                    }
                }
            }
        }
        // Walk animal albedo preserves the original neutral 0.84 multiplier.
        assert_eq!(walk_albedo((Mat::Coat, None)), [144, 84, 44]);
        // Synthetic texel grid: verify upper-left-only rim placement, no rim on shaded (`sunlit: false`)
        // top edges, and mixed-material outline stays `INK` while skin-only outline softens to `skin_ink`.
        let mk = |mat: Mat, light: f32, sunlit: bool| {
            Some(Texel {
                paint: (mat, None),
                light,
                depth: 5.0,
                part: 0,
                sunlit,
            })
        };
        // 6×5 grid:
        //   row 1: Banner at x=2 (sunlit, upper-left), Banner at x=3 (shaded, sunlit=false), Banner at x=4 (sunlit, upper-right)
        //   row 2: Banner at x=2, Skin at x=3, Skin at x=4
        // Outline at (3, 3) borders only Skin (3, 2) -> soft skin_ink.
        // Outline at (2, 3) borders Banner (2, 2) -> INK.
        // Outline at (1, 2) borders Banner (2, 2) -> INK; outline at (5, 2) borders Skin (4, 2) -> soft skin_ink.
        // Corner (2, 0) borders Banner (2, 1) -> INK; corner at (2, 2) has Banner left of Skin (3, 2):
        // also place a mixed neighbor empty texel at (2, 3)? Wait: make (2, 2) empty? Better:
        // put Banner at (2, 1) and Skin at (3, 2) so empty texel (3, 1) has Banner on left AND Skin below -> MUST stay INK!
        let (w, h) = (6usize, 5usize);
        let mut texels: Vec<Option<Texel>> = (0..w * h).map(|_| None).collect();
        let mut set = |x: usize, y: usize, t: Option<Texel>| texels[y * w + x] = t;
        set(1, 1, mk(Mat::Banner, 0.95, true)); // upper-left sunlit -> MUST get rim
        set(2, 1, mk(Mat::Banner, 0.78, false)); // top edge but shadowed -> MUST NOT get rim
        // Put a sunlit midtone Canvas(Some(2)) texel on an upper-left rim at (3, 1) to ensure `shade_grid`
        // passes the actual midtone color (not highlight) to `rim_shade` so blue never drops.
        set(
            3,
            1,
            Some(Texel {
                paint: (Mat::Canvas, Some(2)),
                light: 0.80,
                depth: 5.0,
                part: 0,
                sunlit: true,
            }),
        );
        set(4, 2, mk(Mat::Banner, 0.95, true)); // right side below (3,1) -> x-1,y-1 occupied -> MUST NOT get rim
        set(1, 2, mk(Mat::Banner, 0.80, true)); // left edge below Banner(1,1) -> x-1,y-1 empty, light<0.86 -> no rim
        set(2, 2, mk(Mat::Skin, 0.95, true));
        set(3, 2, mk(Mat::Skin, 0.95, true));
        // Empty (4, 1) has Canvas at (3, 1) on left AND Banner at (4, 2) below -> INK.
        // Put Skin at (2, 3) so empty (1, 3) has Banner above (1, 2) AND Skin on right (2, 3) -> mixed boundary -> MUST be INK!
        set(2, 3, mk(Mat::Skin, 0.95, true));
        let grid = TexelGrid {
            width: w,
            height: h,
            anchor: (3.0, 4.0),
            hh: 3.6,
            texels,
            head_part: None,
        };
        let im = shade_grid(&grid, None, None, None);
        let px = |x: usize, y: usize| &im.rgba[(y * w + x) * 4..][..3];
        // Verify midtone Canvas(Some(2)) rim inside `shade_grid` never lowers its blue channel.
        let sack_mid = shade((Mat::Canvas, Some(2)), MID_BAND);
        assert!(
            px(3, 1)[2] >= sack_mid[2],
            "shade_grid midtone canvas rim {:?} lowered blue vs {sack_mid:?}",
            px(3, 1)
        );
        assert_eq!(
            px(1, 1),
            rim_shade(
                (Mat::Banner, None),
                shade((Mat::Banner, None), BANDS.len() - 1),
                None
            ),
            "upper-left sunlit edge missing rim"
        );
        assert_eq!(
            px(2, 1),
            shade((Mat::Banner, None), band_of(0.78)),
            "shadowed top edge wrongly got rim"
        );
        assert_eq!(
            px(4, 2),
            shade((Mat::Banner, None), BANDS.len() - 1),
            "right edge below another texel wrongly got rim"
        );
        assert_eq!(px(1, 3), INK, "mixed Banner+Skin outline must stay INK");
        assert_eq!(
            px(2, 4),
            skin_ink(None),
            "skin-only outline must soften to skin_ink"
        );
        // Rendered figure includes a sun-facing top rim light on the cap and softened outline next to the far cheek.
        let pal = Some(palette_for(Trade::Carrier, 0));
        let cap_rim = rim_shade(
            (Mat::Banner, None),
            shade_with((Mat::Banner, None), BANDS.len() - 1, pal),
            pal,
        );
        let soft = skin_ink(pal);
        let im = render_person_variant(
            &walker_outfit(STAND, false, Outfit::CarrierCap).turned(0),
            0,
            Trade::Carrier,
            0,
        );
        let has_cap_rim = im.rgba.chunks(4).any(|c| c[3] == 255 && c[..3] == cap_rim);
        let has_soft_outline = im.rgba.chunks(4).any(|c| c[3] == 255 && c[..3] == soft);
        assert!(
            has_cap_rim,
            "expected warm rim light {cap_rim:?} on sunlit cap edge"
        );
        assert!(
            has_soft_outline,
            "expected softened skin outline {soft:?} next to face"
        );
    }

    #[test]
    fn walk_frames_differ() {
        let a = render(&walker(0, false), 1.0, None);
        let b = render(&walker(1, false), 1.0, None);
        assert_ne!(a.rgba, b.rgba);
    }
}
