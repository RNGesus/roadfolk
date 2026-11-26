//! Pixel folk: the settlers and animals as small pixel sprites in the manner of early-90s
//! isometric settlement games: chunky figures a couple of dozen pixels tall, a few flat shades
//! per colour and a dark outline, drawn with hard pixel edges at whole-pixel steps.
//!
//! They are not drawn by hand. The `vox` shape models the modelled styles already use (the
//! walking figure, its seven work poses, roe deer, pack donkeys, pigs and donkeys and their
//! young, and the wares) are rendered again here, at [`DENSITY`] texels per world pixel:
//! - every texel takes 4 × 4 rays and keeps the material most of them hit (or none, when less
//!   than half do), so a texel is one colour, never a blend;
//! - the light (the voxel baker's fixed face light, and the model's own shadow) falls into
//!   [`BANDS`] hard bands, each a fixed shade of the material's colour from the live models'
//!   palette (`live3d::Mat`), so the folk sit with the buildings;
//! - a texel just behind a nearer part (an arm over the body, a leg in front of the other) drops
//!   a band, which draws the limbs apart;
//! - a one-texel ink outline runs round the silhouette;
//! - the shirt comes again on its own layer in neutral greys, tinted per trade when drawn.
//!
//! `--settlers pixel` (`?settlers=pixel`) turns them on; `P` switches between them and the
//! style's own folk. Sprites from here are [`Sprite::pixel`]s: `Sprite::place` scales them by a
//! whole number of screen pixels per texel and snaps them to the pixel grid.

use crate::art::Sprite;
use crate::live3d::Mat as LMat;
use crate::voxart::{facing, walk_frame, FACINGS, PX_PER_WORLD};
use macroquad::prelude::Vec2;
use vox::bake::{A, H};
use vox::models::{self, Pose, POSE_FRAMES};
use vox::nature::{self, GRAZE, WALK_FRAMES};
use vox::props::{self, WARES, WARE_DETAIL};
use vox::shape::{Field, Paint, Prim, Scene, Sdf, V3};
use vox::{look, Mat, Theme};

/// Texels per world pixel. At the usual zoom of 2.8 one texel is two screen pixels, and a
/// walking figure stands about 22 texels tall.
pub const DENSITY: f32 = 1.4;

/// Rays per texel along each axis.
const SS: usize = 4;

/// Clear texels round the image, for the outline.
const MARGIN: f32 = 2.0;

/// Light bands, darkest first: (upper bound of the light, colour factor). The voxel baker's
/// face light gives tops 1.0, the sunny side 0.84 and the far side 0.68; the model's own shadow
/// takes off a quarter.
const BANDS: [(f32, f32); 4] = [(0.5, 0.5), (0.72, 0.7), (0.9, 0.9), (f32::INFINITY, 1.08)];

/// The outline, `live3d::Mat::Void`'s warm near-black.
const INK: [u8; 3] = [40, 26, 20];

/// How much nearer (model units, along the view) a neighbour must be to drop a texel a band.
const STEP: f32 = 0.9;

/// Towards the sun, as the voxel baker's: upper left on screen.
const SUN: V3 = [-0.6, 0.2, 0.78];

/// Where a carried ware sits above the ground, in world pixels: on the walker's hair, which
/// reaches about 7.9 units with its larger head.
pub const HEAD_TOP: f32 = 7.7 * H / PX_PER_WORLD;

/// The top of a pack donkey's pack frame, in world pixels.
pub const LOAD_TOP: f32 = nature::DONKEY_LOAD_Z * H / PX_PER_WORLD - 0.4;

/// The carriers' shirt: the blue of the painted carriers (carrier_idle.png), so they stand out
/// from the roads (the modelled styles' cream shirt reads as road dust at this size).
pub const CARRIER_SHIRT: macroquad::prelude::Color = macroquad::prelude::Color::new(78.0 / 255.0, 104.0 / 255.0, 160.0 / 255.0, 1.0);

/// How much larger than true to scale wares are drawn (as in the modelled styles).
const WARE_ENLARGE: f32 = 1.35;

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
        Mat::Boots | Mat::Shingle => L::DarkWood,
        Mat::Shirt | Mat::Dye => return [214, 214, 214],
        Mat::Plank | Mat::Lacquer => L::Plank,
        Mat::Beam | Mat::PalmWood | Mat::Bamboo => L::Oak,
        Mat::Bark => L::Bark,
        Mat::LogEnd => L::Endgrain,
        Mat::Stone | Mat::Rock | Mat::Slate | Mat::DarkTile => L::Rock,
        Mat::Sandstone | Mat::Sandrock | Mat::Adobe | Mat::Sand => L::Limestone,
        Mat::Plaster | Mat::Paper => L::Bone,
        Mat::Thatch | Mat::Grain => L::Hay,
        Mat::Tile => L::Tile,
        Mat::Leaves | Mat::Palm => L::Leaf,
        Mat::Pine => L::Pine,
        Mat::Maple | Mat::Banner => L::Red,
        Mat::Iron => L::Steel,
        Mat::Dark => L::Void,
        Mat::Gold => L::Gold,
        Mat::Dirt | Mat::Yard => L::Soil,
        Mat::Water | Mat::Glaze => L::Water,
        Mat::Ore => L::Ore,
        Mat::Pig => L::Pig,
        Mat::Fire => L::Ember,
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
    matches!(mat, Mat::Beam | Mat::Iron | Mat::Plaster | Mat::Bark | Mat::Grain | Mat::Dark)
}

/// The colour of `paint` in light band `band`, with a little warmth in the light and coolness in
/// the shade, rounded to the 6-bit steps of the period's display palettes.
fn shade(paint: Paint, band: usize) -> [u8; 3] {
    let (mat, tone) = paint;
    let k = BANDS[band].1 * tone_factor(mat, tone);
    let tint = match band {
        0 => [0.94, 0.96, 1.08],
        1 => [0.97, 0.98, 1.03],
        3 => [1.03, 1.01, 0.95],
        _ => [1.0, 1.0, 1.0],
    };
    let c = base(mat);
    [0, 1, 2].map(|i| (((c[i] as f32 * k * tint[i]).clamp(0.0, 255.0) as u32 >> 2) << 2) as u8)
}

fn band_of(light: f32) -> usize {
    BANDS.iter().position(|&(top, _)| light < top).unwrap_or(BANDS.len() - 1)
}

/// Renders `sc` (modelled `scale` units to one unit of the normal grid, as `shape::render_at`),
/// with the texels of `tint` also on their own layer.
pub fn render(sc: &Scene, scale: f32, tint: Option<Mat>) -> Image {
    let f = Field::new(sc);
    let a = A * DENSITY / PX_PER_WORLD / scale;
    let hh = H * DENSITY / PX_PER_WORLD / scale;
    let size = [sc.w as f32, sc.d as f32, sc.h as f32];
    let k = hh / a;
    let dl = (2.0 * k * k + 1.0).sqrt();
    let dn = [-k / dl, -k / dl, -1.0 / dl];
    let sun = {
        let l = (SUN[0] * SUN[0] + SUN[1] * SUN[1] + SUN[2] * SUN[2]).sqrt();
        SUN.map(|v| v / l)
    };
    // Image space: the footprint's centre lands on a texel corner.
    let project = |p: V3| ((p[0] - p[1]) * a + size[1] * a, (p[0] + p[1]) * a / 2.0 - p[2] * hh + size[2] * hh);
    let centre = project([size[0] / 2.0, size[1] / 2.0, 0.0]);
    let shift = (centre.0.fract(), centre.1.fract());
    let width = ((size[0] + size[1]) * a + 2.0 * MARGIN).ceil() as usize + 1;
    let height = ((size[0] + size[1]) * a / 2.0 + size[2] * hh + 2.0 * MARGIN).ceil() as usize + 1;
    let anchor = ((centre.0 - shift.0 + MARGIN).round(), (centre.1 - shift.1 + MARGIN).round());
    // The ray through image point (sx, sy), from the top of the box.
    let origin = |sx: f32, sy: f32| {
        let (x, y) = (sx - MARGIN + shift.0 - size[1] * a, sy - MARGIN + shift.1 - size[2] * hh);
        let sum = 2.0 * (y + size[2] * hh) / a;
        let diff = x / a;
        [(sum + diff) / 2.0, (sum - diff) / 2.0, size[2]]
    };
    let at = |o: V3, d: V3, t: f32| [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
    let march = |o: V3, d: V3| -> Option<f32> {
        let mut t = 0.0;
        for _ in 0..300 {
            let p = at(o, d, t);
            if p[2] < -0.01 || (0..3).any(|i| (p[i] < -1.0 && d[i] <= 0.0) || (p[i] > size[i] + 1.0 && d[i] >= 0.0)) {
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

    struct Texel {
        paint: Paint,
        light: f32,
        depth: f32,
        part: usize,
    }
    let mut texels: Vec<Option<Texel>> = Vec::with_capacity(width * height);
    for py in 0..height {
        for px in 0..width {
            let mut hits: Vec<(Paint, f32, f32, usize)> = Vec::new();
            for j in 0..SS {
                for i in 0..SS {
                    let o = origin(px as f32 + (i as f32 + 0.5) / SS as f32, py as f32 + (j as f32 + 0.5) / SS as f32);
                    let Some(t) = march(o, dn) else { continue };
                    let p = at(o, dn, t);
                    let n = f.normal(p);
                    let Some(paint) = [0.02, 0.15, 0.4].iter().find_map(|&e| f.mat_at(at(p, n, -e))) else { continue };
                    let lifted = at(p, n, 0.03);
                    let facing_sun = n[0] * sun[0] + n[1] * sun[1] + n[2] * sun[2] > 0.0;
                    let lit = if facing_sun && march(lifted, sun).is_none() { 1.0 } else { 0.75 };
                    // The part: the last shape covering the point just inside the surface.
                    let inside = at(p, n, -0.05);
                    let part = sc.prims.iter().rposition(|q| q.mat.is_some() && q.sdf.d(inside) <= 0.0).unwrap_or(usize::MAX);
                    hits.push((paint, look::face_light(n) * lit, t / dl / scale, part));
                }
            }
            // The material most rays hit, the nearest on a tie.
            let best = hits
                .iter()
                .map(|h| {
                    let same: Vec<_> = hits.iter().filter(|o| o.0 == h.0).collect();
                    (h.0, same.len(), same.iter().map(|o| o.2).fold(f32::INFINITY, f32::min))
                })
                .max_by(|x, y| x.1.cmp(&y.1).then(y.2.total_cmp(&x.2)));
            let texel = best.and_then(|(paint, count, depth)| {
                (hits.len() >= SS * SS * 7 / 16 || (thin(paint.0) && count >= 3)).then(|| {
                    let ls: Vec<f32> = hits.iter().filter(|o| o.0 == paint).map(|o| o.1).collect();
                    let part = hits.iter().filter(|o| o.0 == paint).min_by(|x, y| x.2.total_cmp(&y.2)).map_or(usize::MAX, |o| o.3);
                    Texel { paint, light: ls.iter().sum::<f32>() / ls.len() as f32, depth, part }
                })
            });
            texels.push(texel);
        }
    }

    let get = |x: i32, y: i32| -> Option<&Texel> {
        if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
            return None;
        }
        texels[y as usize * width + x as usize].as_ref()
    };
    let mut rgba = vec![0u8; width * height * 4];
    let mut tinted = tint.map(|_| vec![0u8; width * height * 4]);
    let n4 = [(-1, 0), (1, 0), (0, -1), (0, 1)];
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            let i = (y as usize * width + x as usize) * 4;
            match get(x, y) {
                Some(t) => {
                    let mut band = band_of(t.light);
                    // Behind another, nearer part (above or to either side: the near part hangs
                    // over it on screen), or well behind anything: a band darker, which draws
                    // the edge between them (an arm over the body, one leg past the other).
                    let behind = [(-1, 0), (1, 0), (0, -1)].iter().any(|&(dx, dy)| {
                        // (Hair over the face is left out: it would read as a dark brow band.)
                        let face = t.paint.0 == Mat::Skin;
                        get(x + dx, y + dy).is_some_and(|o| o.depth + STEP < t.depth || (o.part != t.part && o.depth + 0.1 < t.depth && !face))
                    });
                    if behind {
                        band = band.saturating_sub(1);
                    }
                    let c = shade(t.paint, band);
                    rgba[i..i + 3].copy_from_slice(&c);
                    rgba[i + 3] = 255;
                    if let (Some(layer), true) = (&mut tinted, Some(t.paint.0) == tint) {
                        layer[i..i + 3].copy_from_slice(&c);
                        layer[i + 3] = 255;
                    }
                }
                None if n4.iter().any(|&(dx, dy)| get(x + dx, y + dy).is_some()) => {
                    rgba[i..i + 3].copy_from_slice(&INK);
                    rgba[i + 3] = 255;
                }
                None => {}
            }
        }
    }
    Image { width, height, rgba, tint: tinted, anchor }
}

/// Everything the pixel folk are drawn with, rendered once.
pub struct PixelFolk {
    /// `[facing][frame]`: a walking figure, and its shirt alone (drawn tinted on top).
    person: Vec<Vec<(Sprite, Sprite)>>,
    /// `[pose][facing][frame]`: at work, and the shirt.
    workers: Vec<Vec<Vec<(Sprite, Sprite)>>>,
    /// `[stag][facing][frame]`: hinds and stags, walking, then grazing.
    deer: Vec<Vec<Vec<Sprite>>>,
    /// `[facing][frame]`: the carriers' pack donkeys.
    donkey: Vec<Vec<Sprite>>,
    /// `[donkey * 2 + young][facing][frame]`: pigs and donkeys in their pens.
    herd: Vec<Vec<Vec<Sprite>>>,
    /// The wares as carried, by [`WARES`] index.
    wares: Vec<Sprite>,
}

/// How much larger the folk's heads are than the modelled styles' (the period's figures are
/// mostly head, so a face and the trade's shirt read at a few texels).
const HEAD: f32 = 1.3;

/// The figure with its head (and hair) [`HEAD`] times larger about the neck, which the scene
/// leaves room for.
fn chibi(mut sc: Scene) -> Scene {
    let neck = sc.prims.iter().find_map(|p| match (p.mat, &p.sdf) {
        (Some(Mat::Skin), Sdf::Ellipsoid { c, r }) if r[0] > 0.6 => Some([c[0], c[1], c[2] - r[2]]),
        _ => None,
    });
    let Some(neck) = neck else { return sc };
    let mut eyes = Vec::new();
    for p in &mut sc.prims {
        if let (Some(Mat::Skin | Mat::Hair), Sdf::Ellipsoid { c, r }) = (p.mat, &mut p.sdf) {
            if r[0] > 0.6 {
                *c = [0, 1, 2].map(|i| neck[i] + (c[i] - neck[i]) * HEAD);
                *r = r.map(|v| v * HEAD);
                if p.mat == Some(Mat::Skin) {
                    // Two dark eyes on the face, which looks along +x.
                    for side in [-1.0, 1.0] {
                        eyes.push([c[0] + r[0] * 0.78, c[1] + side * r[1] * 0.42, c[2] + r[2] * 0.12]);
                    }
                }
            }
        }
    }
    for e in eyes {
        sc.prims.push(Prim { sdf: Sdf::Ellipsoid { c: e, r: [0.24, 0.17, 0.24] }, mat: Some(Mat::Dark), tone: Some(0) });
    }
    sc
}

/// A walking figure facing +x in walk frame `frame` (0..4): `models::person` with a longer
/// stride and a wider arm swing, which the few texels of a walk cycle need to show.
fn walker(frame: usize) -> Scene {
    let mut s = Scene::new(4, 4, 9, 0);
    let stride = [1.0, 0.0, -1.0, 0.0][frame % 4];
    for (y, off) in [(1.55, stride), (2.45, -stride)] {
        let foot = [2.0 + off * 1.0, y, 0.45];
        s.rod(Mat::Trousers, [2.0, y, 2.3], foot, 0.42);
        s.ellipsoid(Mat::Boots, [foot[0] + 0.2, y, 0.3], [0.62, 0.44, 0.34]);
    }
    s.rounded(Mat::Shirt, [1.15, 1.2, 2.1], [2.85, 2.8, 5.0], 0.4);
    for (y, swing) in [(0.85, -stride), (3.15, stride)] {
        let hand = [2.0 + swing * 1.0, y, 2.8];
        s.rod(Mat::Shirt, [2.0, y, 4.5], hand, 0.36);
        s.ellipsoid(Mat::Skin, [hand[0], y, hand[2] - 0.2], [0.32, 0.32, 0.32]);
    }
    s.ellipsoid(Mat::Skin, [2.05, 2.0, 6.0], [0.95, 0.92, 1.05]);
    s.ellipsoid(Mat::Hair, [1.8, 2.0, 6.45], [0.98, 0.98, 0.82]);
    chibi(s)
}

/// What to render, in the order [`PixelFolk::load`] takes the images.
fn jobs() -> Vec<Box<dyn FnOnce() -> Image + Send>> {
    let mut jobs: Vec<Box<dyn FnOnce() -> Image + Send>> = Vec::new();
    for f in 0..FACINGS as u32 {
        for i in 0..WALK_FRAMES {
            jobs.push(Box::new(move || render(&walker(i).turned(f), 1.0, Some(Mat::Shirt))));
        }
    }
    for pose in Pose::ALL {
        for f in 0..FACINGS as u32 {
            for i in 0..POSE_FRAMES {
                jobs.push(Box::new(move || render(&chibi(models::worker(pose, i)).turned(f), 1.0, Some(Mat::Shirt))));
            }
        }
    }
    for stag in [false, true] {
        for f in 0..FACINGS as u32 {
            for i in 0..=GRAZE {
                jobs.push(Box::new(move || render(&nature::deer(i, stag).turned(f), 1.0, None)));
            }
        }
    }
    for f in 0..FACINGS as u32 {
        for i in 0..WALK_FRAMES {
            jobs.push(Box::new(move || render(&nature::pack_donkey(i).turned(f), 1.0, None)));
        }
    }
    for donkey in [false, true] {
        for young in [false, true] {
            for f in 0..FACINGS as u32 {
                for i in 0..WALK_FRAMES {
                    jobs.push(Box::new(move || {
                        let sc = if donkey { nature::donkey(i, young) } else { nature::pig(i, young) };
                        render(&sc.turned(f), 1.0, None)
                    }));
                }
            }
        }
    }
    for i in 0..WARES.len() {
        jobs.push(Box::new(move || render(&props::ware(Theme::Default, i), WARE_DETAIL / WARE_ENLARGE, None)));
    }
    jobs
}

impl PixelFolk {
    pub fn load() -> PixelFolk {
        let images = crate::voxart::parallel(jobs());
        let mut it = images.iter();
        let sprite = |im: &Image| Sprite::pixel(im.width, im.height, &im.rgba, im.anchor, DENSITY);
        let pair = |im: &Image| (sprite(im), Sprite::pixel(im.width, im.height, im.tint.as_ref().expect("baked with its shirt"), im.anchor, DENSITY));
        let mut take = |n: usize| it.by_ref().take(n).collect::<Vec<_>>();
        let person = (0..FACINGS).map(|_| take(WALK_FRAMES).into_iter().map(pair).collect()).collect();
        let workers = Pose::ALL.iter().map(|_| (0..FACINGS).map(|_| take(POSE_FRAMES).into_iter().map(pair).collect()).collect()).collect();
        let deer = (0..2).map(|_| (0..FACINGS).map(|_| take(GRAZE + 1).into_iter().map(sprite).collect()).collect()).collect();
        let donkey = (0..FACINGS).map(|_| take(WALK_FRAMES).into_iter().map(sprite).collect()).collect();
        let herd = (0..4).map(|_| (0..FACINGS).map(|_| take(WALK_FRAMES).into_iter().map(sprite).collect()).collect()).collect();
        let wares = take(WARES.len()).into_iter().map(sprite).collect();
        PixelFolk { person, workers, deer, donkey, herd, wares }
    }

    /// A walking figure heading along `dir` (screen space), at walk phase `phase`.
    pub fn person(&self, dir: Vec2, moving: bool, phase: f32) -> &(Sprite, Sprite) {
        &self.person[facing(dir)][walk_frame(moving, phase)]
    }

    /// A worker at work in frame `frame` of `pose`, facing `dir`.
    pub fn worker(&self, pose: Pose, dir: Vec2, frame: usize) -> &(Sprite, Sprite) {
        let p = Pose::ALL.iter().position(|&q| q == pose).expect("every pose is in Pose::ALL");
        &self.workers[p][facing(dir)][frame % POSE_FRAMES]
    }

    /// A deer heading along `dir`; standing deer may be grazing.
    pub fn deer(&self, dir: Vec2, moving: bool, phase: f32, stag: bool, grazing: bool) -> &Sprite {
        let frame = if !moving && grazing { GRAZE } else { walk_frame(moving, phase) };
        &self.deer[stag as usize][facing(dir)][frame]
    }

    /// A pack donkey heading along `dir`.
    pub fn donkey(&self, dir: Vec2, moving: bool, phase: f32) -> &Sprite {
        &self.donkey[facing(dir)][walk_frame(moving, phase)]
    }

    /// A pig or `donkey` in a pen (`young`: a piglet or foal).
    pub fn pen_animal(&self, donkey: bool, young: bool, dir: Vec2, moving: bool, phase: f32) -> &Sprite {
        &self.herd[donkey as usize * 2 + young as usize][facing(dir)][walk_frame(moving, phase)]
    }

    /// Ware `i` (by [`WARES`] index) as carried.
    pub fn ware(&self, i: usize) -> &Sprite {
        &self.wares[i]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opaque(im: &Image, rgba: &[u8]) -> usize {
        (0..im.width * im.height).filter(|i| rgba[i * 4 + 3] > 0).count()
    }

    #[test]
    fn a_walking_figure_is_small_and_chunky() {
        let im = render(&walker(0), 1.0, Some(Mat::Shirt));
        let rows: Vec<usize> = (0..im.height).filter(|y| (0..im.width).any(|x| im.rgba[(y * im.width + x) * 4 + 3] > 0)).collect();
        let tall = rows.last().unwrap() - rows.first().unwrap() + 1;
        assert!((18..=28).contains(&tall), "figure {tall} texels tall");
        // Few colours: the period's look, not a painting.
        let mut colours: Vec<[u8; 3]> = im.rgba.chunks(4).filter(|c| c[3] > 0).map(|c| [c[0], c[1], c[2]]).collect();
        colours.sort();
        colours.dedup();
        assert!(colours.len() <= 24, "{} colours", colours.len());
        // Every texel is fully on or off: no blended edges.
        assert!(im.rgba.chunks(4).all(|c| c[3] == 0 || c[3] == 255));
        // The shirt comes on its own layer, and it is a good part of the figure.
        let shirt = opaque(&im, im.tint.as_ref().unwrap());
        assert!(shirt * 5 > opaque(&im, &im.rgba), "shirt {shirt} of {}", opaque(&im, &im.rgba));
    }

    #[test]
    fn the_figure_sits_on_whole_texels_and_its_outline_closes() {
        for f in 0..4 {
            let im = render(&walker(1).turned(f), 1.0, None);
            assert_eq!(im.anchor.0.fract(), 0.0);
            assert_eq!(im.anchor.1.fract(), 0.0);
            // Every texel at the silhouette's edge is ink.
            let px = |x: usize, y: usize| &im.rgba[(y * im.width + x) * 4..][..4];
            for y in 1..im.height - 1 {
                for x in 1..im.width - 1 {
                    let edge = px(x, y)[3] > 0 && [px(x - 1, y), px(x + 1, y), px(x, y - 1), px(x, y + 1)].iter().any(|c| c[3] == 0);
                    if edge {
                        assert_eq!(&px(x, y)[..3], &INK, "texel ({x}, {y}) of facing {f}");
                    }
                }
            }
        }
    }

    /// `PIXEL_SHEET=out.png cargo test -p roadfolk pixel_sheet -- --ignored`: every image on
    /// grass, enlarged (`PIXEL_ZOOM`, 6 by default), shirts tinted as the woodcutter's.
    #[test]
    #[ignore]
    fn pixel_sheet() {
        let Ok(path) = std::env::var("PIXEL_SHEET") else { return };
        let zoom: usize = std::env::var("PIXEL_ZOOM").ok().and_then(|v| v.parse().ok()).unwrap_or(6);
        let started = std::time::Instant::now();
        let images: Vec<Image> = crate::voxart::parallel(jobs());
        eprintln!("{} images in {:.2?}", images.len(), started.elapsed());
        let rows: Vec<usize> = std::iter::once(FACINGS * WALK_FRAMES)
            .chain(Pose::ALL.iter().map(|_| FACINGS * POSE_FRAMES))
            .chain([FACINGS * (GRAZE + 1); 2])
            .chain([FACINGS * WALK_FRAMES; 5])
            .chain([WARES.len()])
            .collect();
        let mut it = images.iter();
        let rows: Vec<Vec<&Image>> = rows.iter().map(|&n| it.by_ref().take(n).collect()).collect();
        let gap = 2;
        let width = rows.iter().map(|r| r.iter().map(|im| im.width + gap).sum::<usize>()).max().unwrap() * zoom;
        let height = rows.iter().map(|r| r.iter().map(|im| im.height).max().unwrap() + gap).sum::<usize>() * zoom;
        let mut px: Vec<u8> = (0..width * height).flat_map(|_| [104u8, 140, 64, 255]).collect();
        let shirt = [190u32, 60, 50];
        let mut y0 = 0;
        for row in &rows {
            let mut x0 = 0;
            for im in row {
                for y in 0..im.height {
                    for x in 0..im.width {
                        let s = (y * im.width + x) * 4;
                        let mut c = [im.rgba[s] as u32, im.rgba[s + 1] as u32, im.rgba[s + 2] as u32];
                        if im.rgba[s + 3] == 0 {
                            continue;
                        }
                        if let Some(t) = &im.tint {
                            if t[s + 3] > 0 {
                                c = [0, 1, 2].map(|i| (t[s + i] as u32 * shirt[i] / 224).min(255));
                            }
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
        macroquad::texture::Image { bytes: flipped, width: width as u16, height: height as u16 }.export_png(&path);
    }

    #[test]
    fn walk_frames_differ() {
        let a = render(&walker(0), 1.0, None);
        let b = render(&walker(2), 1.0, None);
        assert_ne!(a.rgba, b.rgba);
    }
}
