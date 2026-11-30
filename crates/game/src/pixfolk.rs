//! Pixel folk: the settlers and animals as small pixel sprites in the manner of early-90s
//! isometric settlement games: chunky figures a couple of dozen pixels tall, three flat shades
//! per colour and a dark outline, drawn with hard pixel edges at whole-pixel steps.
//!
//! They are rendered from shape models, but models drawn for this size rather than the modelled
//! styles' scaled down (which averages a settler into a blob): [`figure`] has a head and red
//! cap a third of its height, a short body with a dark belt between the shirt and the breeches,
//! thick limbs that swing clear of the body, big hands and boots, and dots for eyes; workers
//! keep `models::worker`'s tools and grips on that body; deer ([`deer`]) get bigger heads and
//! ears, and turn the head out to the camera's side when grazing. Then, at [`DENSITY`] texels
//! per world pixel:
//! - every texel takes 4 × 4 rays and is one colour, never a blend: the nearest material that
//!   [`FRONT_RAYS`] of them hit (so a hand in front of the body keeps its texels), else the one
//!   most rays hit, or none when less than half hit anything;
//! - the light (the voxel baker's fixed face light, and the model's own shadow) falls into
//!   three [`BANDS`], each a fixed shade of the material's colour from the live models' palette
//!   (`live3d::Mat`), so the folk sit with the buildings;
//! - a texel just behind a nearer part (an arm over the body, a leg past the other, the cap
//!   over the hair) takes a darker inner line, which draws the parts apart;
//! - a one-texel ink outline runs round the silhouette;
//! - the shirt comes again on its own layer in neutral greys, tinted per trade when drawn.
//!
//! `--settlers pixel` (`?settlers=pixel`) turns them on; `P` switches between them and the
//! style's own folk. They render a few images a frame ([`PixelBake`]), the style's own folk
//! standing in until they are done. Sprites from here are [`Sprite::pixel`]s: `Sprite::place`
//! scales them all by the same whole number of device pixels per texel ([`crate::art::pixel_texel`])
//! and snaps them to the pixel grid.

use crate::art::Sprite;
use crate::live3d::Mat as LMat;
use crate::voxart::{facing, walk_frame, FACINGS, PX_PER_WORLD};
use macroquad::prelude::Vec2;
use vox::bake::{A, H};
use vox::models::{self, Pose, POSE_FRAMES};
use vox::nature::{self, GRAZE, WALK_FRAMES};
use vox::props::{self, WARES, WARE_DETAIL};
use vox::shape::{Field, Paint, Scene, Sdf, V3};
use vox::{look, Mat, Theme};

/// Texels per world pixel. At the usual zoom of 2.8 one texel is two screen pixels, and a
/// walking figure stands about 22 texels tall.
pub const DENSITY: f32 = 1.4;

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

/// Where a person's image is among [`PixelFolk::person`]'s (and the order [`jobs`] renders them).
fn person_slot(carrying: bool, facing: usize, frame: usize) -> usize {
    (usize::from(carrying) * FACINGS + facing) * PERSON_FRAMES + frame
}

/// The frame of a person walking at `phase`, or standing.
fn person_frame(moving: bool, phase: f32) -> usize {
    if moving { walk_frame(true, phase) } else { STAND }
}

/// Rays per texel along each axis.
const SS: usize = 4;

/// Clear texels round the image, for the outline.
const MARGIN: f32 = 2.0;

/// Light bands, darkest first: (upper bound of the light, colour factor): three shades a
/// colour. The voxel baker's face light gives tops 1.0, the sunny side 0.84 and the far side
/// 0.68; the model's own shadow takes off a quarter.
const BANDS: [(f32, f32); 3] = [(0.6, 0.64), (0.8, 0.84), (f32::INFINITY, 1.04)];

/// The inner line between a part and a nearer one in front of it (an arm over the body, one
/// leg past the other): the material's shadow shade darkened by this.
const EDGE_DARK: f32 = 0.66;

/// How much nearer (model units, along the view) a different part must be to draw that line.
const EDGE_STEP: f32 = 0.3;

/// Of the 16 rays of a texel, how many the nearest material needs to win it over a majority
/// behind (so a hand or an arm in front of the body keeps its texels).
const FRONT_RAYS: usize = 5;

/// The outline, `live3d::Mat::Void`'s warm near-black.
const INK: [u8; 3] = [40, 26, 20];

/// How much nearer (model units, along the view) a neighbour must be to drop a texel a band.
const STEP: f32 = 0.9;

/// Towards the sun, as the voxel baker's: upper left on screen.
const SUN: V3 = [-0.6, 0.2, 0.78];

/// Where a carried ware sits above the ground, in world pixels: on the walker's cap, which
/// reaches [`CAP_TOP`] units.
pub const HEAD_TOP: f32 = (CAP_TOP - 0.3) / FOLK * H / PX_PER_WORLD;

/// The top of a pack donkey's pack frame, in world pixels.
pub const LOAD_TOP: f32 = nature::DONKEY_LOAD_Z * H / PX_PER_WORLD - 0.4;

/// The carriers' shirt: the blue of the painted carriers (carrier_idle.png), so they stand out
/// from the roads (the modelled styles' cream shirt reads as road dust at this size).
pub const CARRIER_SHIRT: macroquad::prelude::Color = macroquad::prelude::Color::new(78.0 / 255.0, 104.0 / 255.0, 160.0 / 255.0, 1.0);

/// How much larger than true to scale wares are drawn (as in the modelled styles).
/// Larger than there: the period's carriers bear loads nearly as wide as themselves.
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
pub(crate) fn shade(paint: Paint, band: usize) -> [u8; 3] {
    let (mat, tone) = paint;
    let k = BANDS[band].1 * tone_factor(mat, tone);
    let tint = match band {
        0 => [0.94, 0.96, 1.08],
        2 => [1.03, 1.01, 0.95],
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
                    // (Faces take no shadow: under a cap it would brown them over.)
                    let lit = if paint.0 == Mat::Skin || (facing_sun && march(lifted, sun).is_none()) { 1.0 } else { 0.75 };
                    // The part: the last shape covering the point just inside the surface.
                    let inside = at(p, n, -0.05);
                    let part = sc.prims.iter().rposition(|q| q.mat.is_some() && q.sdf.d(inside) <= 0.0).unwrap_or(usize::MAX);
                    hits.push((paint, look::face_light(n) * lit, t / dl / scale, part));
                }
            }
            // The nearest material that [`FRONT_RAYS`] rays hit (a thin one fewer), else the one
            // most rays hit.
            let mut groups: Vec<(Paint, usize, f32)> = Vec::new();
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
                .find(|g| g.1 >= FRONT_RAYS || (thin(g.0 .0) && g.1 >= 3))
                .or_else(|| groups.iter().max_by(|x, y| x.1.cmp(&y.1).then(y.2.total_cmp(&x.2))))
                .copied();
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
                    // Next to a nearer part, or well behind anything: an inner line in the
                    // material's darkest shade, which draws the parts apart (an arm over the
                    // body, one leg past the other, the cap over the hair).
                    let behind = n4.iter().any(|&(dx, dy)| {
                        get(x + dx, y + dy).is_some_and(|o| {
                            // (Hair or a cap over the face is left out: it reads as a brow band.)
                            let face = t.paint.0 == Mat::Skin && matches!(o.paint.0, Mat::Hair | Mat::Banner);
                            o.depth + STEP < t.depth || (o.part != t.part && o.depth + EDGE_STEP < t.depth && !face)
                        })
                    });
                    let c = if behind { shade(t.paint, 0).map(|v| ((v as f32 * EDGE_DARK) as u32 >> 2 << 2) as u8) } else { shade(t.paint, band_of(t.light)) };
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
    /// By [`person_slot`]: a walking or standing figure, and its shirt alone (drawn tinted on top).
    person: Vec<(Sprite, Sprite)>,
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

/// The top of the folk's caps, in model units.
const CAP_TOP: f32 = 7.85;

/// The folk are modelled this much larger than they are drawn, so a walking figure stands
/// about 23 texels tall (46 screen pixels at zoom 2.8, as the painted carriers).
const FOLK: f32 = 1.12;

/// The body of a pixel settler, standing on the middle of a 4 × 4 footprint (moved by `off`
/// along x and y) facing +x, its hands at `hands` (right, left; as `models::worker` places
/// them) and its feet `stride` apart along x (the left one forward), the `lifted` foot (0
/// right, 1 left) off the ground.
///
/// Drawn for a couple of dozen texels, not scaled down: a head and cap a third of the height,
/// a short body with a dark belt between shirt and breeches, thick limbs that swing well clear
/// of the body, big hands and boots, a red cap with a peak, and dots for eyes.
fn figure(s: &mut Scene, off: f32, hands: [V3; 2], stride: f32, lifted: Option<usize>) {
    let o = |p: V3| [p[0] + off, p[1] + off, p[2]];
    for (k, (y, st)) in [(1.3, -stride), (2.7, stride)].into_iter().enumerate() {
        let up = if lifted == Some(k) { 0.7 } else { 0.0 };
        let foot = [2.0 + st + up * 0.3, y, 0.5 + up];
        s.rod(Mat::Trousers, o([2.0, y, 2.4]), o(foot), 0.5);
        s.ellipsoid(Mat::Boots, o([foot[0] + 0.25, y, foot[2] - 0.12]), [0.72, 0.5, 0.42]);
    }
    s.rounded(Mat::Shirt, o([1.15, 1.1, 2.3]), o([2.85, 2.9, 4.95]), 0.45);
    s.rounded(Mat::Boots, o([1.1, 1.05, 2.2]), o([2.9, 2.95, 2.7]), 0.2).tone(1);
    for (y, hand) in [(0.85, hands[0]), (3.15, hands[1])] {
        s.rod(Mat::Shirt, o([2.0, y, 4.5]), o(hand), 0.46);
        s.ellipsoid(Mat::Skin, o(hand), [0.48, 0.48, 0.48]);
    }
    s.ellipsoid(Mat::Skin, o([2.1, 2.0, 6.1]), [1.3, 1.25, 1.3]);
    s.ellipsoid(Mat::Hair, o([1.7, 2.0, 6.35]), [1.2, 1.3, 1.15]);
    s.ellipsoid(Mat::Banner, o([1.95, 2.0, CAP_TOP - 0.6]), [1.32, 1.32, 0.62]);
    s.ellipsoid(Mat::Banner, o([3.05, 2.0, 7.1]), [0.55, 0.8, 0.16]);
    for side in [-1.0, 1.0] {
        s.ellipsoid(Mat::Dark, o([3.3, 2.0 + side * 0.5, 6.05]), [0.23, 0.17, 0.25]).tone(0);
    }
}

/// A walking settler facing +x in walk frame `frame` (0..4): feet planted wide apart in frames
/// 0 and 2, one foot lifted passing the other in 1 and 3, the arms swinging against the legs;
/// or standing ([`STAND`]), feet together on the ground. `carrying`: the right hand up steadying
/// the load on the cap instead.
fn walker(frame: usize, carrying: bool) -> Scene {
    let mut s = Scene::new(4, 4, 9, 0);
    // Frame 0 has the left foot forward, frame 2 the right: from 0 to 2 the right foot swings
    // forward past the planted left, lifted in frame 1, and from 2 back to 0 the left, in 3.
    let (stride, lifted) = if frame == STAND { (0.0, None) } else { ([1.0, 0.0, -1.0, 0.0][frame % 4], [None, Some(0), None, Some(1)][frame % 4]) };
    let swing = |y: f32, k: f32| [2.0 + k * 1.3, y, 3.1];
    let right = if carrying { [2.25, 0.55, 7.0] } else { swing(0.75, stride) };
    figure(&mut s, 0.0, [right, swing(3.25, -stride)], stride, lifted);
    s
}

/// A settler at work, as `models::worker` (its tool, where it holds it and how it stands) with
/// the [`figure`] in place of the modelled styles' body.
fn worker(pose: Pose, frame: usize) -> Scene {
    /// Where `models::worker` puts the person's footprint in its own.
    const OFF: f32 = 3.0;
    let mut s = models::worker(pose, frame);
    let mut hands = Vec::new();
    let mut boot = None;
    for p in &s.prims {
        match (p.mat, &p.sdf) {
            (Some(Mat::Skin), Sdf::Ellipsoid { c, r }) if r[0] < 0.5 => hands.push([c[0] - OFF, c[1] - OFF, c[2]]),
            (Some(Mat::Boots), Sdf::Ellipsoid { c, .. }) if boot.is_none() => boot = Some(c[0] - OFF),
            _ => {}
        }
    }
    // The first boot is the right one, `stride` behind: at 2.2 - 0.75 stride.
    let stride = boot.map_or(0.0, |x| (2.2 - x) / 0.75);
    s.prims.retain(|p| !matches!(p.mat, Some(Mat::Trousers | Mat::Boots | Mat::Shirt | Mat::Skin | Mat::Hair)));
    figure(&mut s, OFF, [hands[0], hands[1]], stride, None);
    s
}

/// A roe deer facing +x in walk frame `frame` (0..4), or grazing ([`GRAZE`]), as
/// `nature::deer` but drawn to read at a few texels from any side: a bigger head with long ears,
/// a larger pale rump patch, thicker legs, and when grazing the head turned out to one side, so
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
    let mut s = Scene::new(8, 8, 10, 0);
    let graze = frame == GRAZE;
    let st = if graze { 0.0 } else { [1.0, 0.0, -1.0, 0.0][frame % 4] * 0.9 };
    let y = 4.0;
    for (hx, ly, swing) in [(2.5, 3.45, st), (2.5, 4.55, -st), (5.5, 3.45, -st), (5.5, 4.55, st)] {
        let foot = [hx + swing, ly, 0.35];
        s.rod(Mat::Coat, [hx, ly, 3.6], foot, 0.38);
        s.ellipsoid(Mat::Dark, [foot[0] + 0.1, ly, 0.3], [0.4, 0.34, 0.32]).tone(0);
    }
    s.ellipsoid(Mat::Coat, [4.0, y, 4.1], [2.45, 1.05, 1.05]);
    s.ellipsoid(Mat::Coat, [3.9, y, 3.6], [2.0, 0.9, 0.6]).tone(3);
    s.ellipsoid(Mat::Plaster, [1.65, y, 4.35], [0.55, 0.85, 0.85]).tone(2);
    let head = if graze { [6.9, y + aside, 1.6] } else { [6.6, y, 7.0] };
    s.rod(Mat::Coat, [5.6, y, 4.6], [head[0] - 0.3, head[1], head[2] - 0.1], 0.55);
    s.ellipsoid(Mat::Coat, head, [0.95, 0.6, 0.62]);
    s.ellipsoid(Mat::Dark, [head[0] + 0.85, head[1], head[2] - 0.15], [0.26, 0.28, 0.26]).tone(0);
    for side in [-1.0, 1.0] {
        let ear = [head[0] - 0.45, head[1] + side * 0.6, head[2] + 0.7];
        s.ellipsoid(Mat::Coat, ear, [0.24, 0.24, 0.55]).tone(1);
        if stag {
            let base = [head[0] - 0.1, head[1] + side * 0.25, head[2] + 0.5];
            let tip = [base[0] - 0.45, base[1] + side * 0.4, base[2] + 1.8];
            s.rod(Mat::Bark, base, tip, 0.17).tone(1);
            s.rod(Mat::Bark, [base[0] - 0.15, base[1] + side * 0.12, base[2] + 0.8], [base[0] + 0.45, base[1] + side * 0.2, base[2] + 1.4], 0.15).tone(1);
        }
    }
    s
}

/// Which way along its own y (+1 or -1) a model facing +x turns towards the camera once it is
/// turned `facing` quarters. The camera looks down from +x +y, and a quarter turn takes +x to
/// +y and +y to -x: unturned, +y faces the camera; turned once, -y does (it lands on +x); and
/// so on round.
fn towards_camera(facing: u32) -> f32 {
    if matches!(facing % 4, 0 | 3) { 1.0 } else { -1.0 }
}

type Job = Box<dyn FnOnce() -> Image + Send>;

/// What to render, in the order [`PixelFolk::from_images`] takes the images.
fn jobs() -> Vec<Job> {
    let mut jobs: Vec<Job> = Vec::new();
    // People by [`person_slot`].
    for slot in 0..2 * FACINGS * PERSON_FRAMES {
        let (carrying, f, i) = (slot >= FACINGS * PERSON_FRAMES, (slot / PERSON_FRAMES % FACINGS) as u32, slot % PERSON_FRAMES);
        jobs.push(Box::new(move || render(&walker(i, carrying).turned(f), FOLK, Some(Mat::Shirt))));
    }
    for pose in Pose::ALL {
        for f in 0..FACINGS as u32 {
            for i in 0..POSE_FRAMES {
                jobs.push(Box::new(move || render(&worker(pose, i).turned(f), FOLK, Some(Mat::Shirt))));
            }
        }
    }
    for stag in [false, true] {
        for f in 0..FACINGS as u32 {
            for i in 0..=GRAZE {
                jobs.push(Box::new(move || render(&deer(i, stag, f).turned(f), 1.0, None)));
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

/// The pixel folk while they render: a few images a frame, so turning them on doesn't stop the
/// game for the seconds the whole set takes (in the browser, on one thread).
pub struct PixelBake {
    /// Still to render, the next last.
    jobs: Vec<Job>,
    images: Vec<Image>,
}

impl PixelBake {
    pub fn new() -> PixelBake {
        let mut jobs = jobs();
        jobs.reverse();
        PixelBake { jobs, images: Vec::new() }
    }

    /// Renders images for about `budget` seconds (at least one batch: one image on the web, one
    /// per core natively), or all of them with `None`. Returns the folk once every image is done.
    pub fn advance(&mut self, budget: Option<f64>) -> Option<PixelFolk> {
        let start = macroquad::time::get_time();
        let batch = if cfg!(target_arch = "wasm32") { 1 } else { std::thread::available_parallelism().map_or(4, |n| n.get()) };
        while !self.jobs.is_empty() {
            let rest = self.jobs.len().saturating_sub(batch);
            let mut chunk = self.jobs.split_off(rest);
            chunk.reverse();
            self.images.extend(crate::voxart::parallel(chunk));
            if budget.is_some_and(|b| macroquad::time::get_time() - start >= b) {
                break;
            }
        }
        self.jobs.is_empty().then(|| PixelFolk::from_images(std::mem::take(&mut self.images)))
    }
}

impl PixelFolk {
    /// The folk from every image of [`jobs`], in its order.
    fn from_images(images: Vec<Image>) -> PixelFolk {
        let mut it = images.iter();
        let sprite = |im: &Image| Sprite::pixel(im.width, im.height, &im.rgba, im.anchor, DENSITY);
        let pair = |im: &Image| (sprite(im), Sprite::pixel(im.width, im.height, im.tint.as_ref().expect("baked with its shirt"), im.anchor, DENSITY));
        let mut take = |n: usize| it.by_ref().take(n).collect::<Vec<_>>();
        let person = take(2 * FACINGS * PERSON_FRAMES).into_iter().map(pair).collect();
        let workers = Pose::ALL.iter().map(|_| (0..FACINGS).map(|_| take(POSE_FRAMES).into_iter().map(pair).collect()).collect()).collect();
        let deer = (0..2).map(|_| (0..FACINGS).map(|_| take(GRAZE + 1).into_iter().map(sprite).collect()).collect()).collect();
        let donkey = (0..FACINGS).map(|_| take(WALK_FRAMES).into_iter().map(sprite).collect()).collect();
        let herd = (0..4).map(|_| (0..FACINGS).map(|_| take(WALK_FRAMES).into_iter().map(sprite).collect()).collect()).collect();
        let wares = take(WARES.len()).into_iter().map(sprite).collect();
        PixelFolk { person, workers, deer, donkey, herd, wares }
    }

    /// A figure heading along `dir` (screen space), walking at walk phase `phase` or standing;
    /// `carrying` holds a load on its head.
    pub fn person(&self, dir: Vec2, moving: bool, phase: f32, carrying: bool) -> &(Sprite, Sprite) {
        &self.person[person_slot(carrying, facing(dir), person_frame(moving, phase))]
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
        let im = render(&walker(0, false), FOLK, Some(Mat::Shirt));
        let rows: Vec<usize> = (0..im.height).filter(|y| (0..im.width).any(|x| im.rgba[(y * im.width + x) * 4 + 3] > 0)).collect();
        let tall = rows.last().unwrap() - rows.first().unwrap() + 1;
        assert!((21..=25).contains(&tall), "figure {tall} texels tall");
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
            let im = render(&walker(1, true).turned(f), 1.0, None);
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
        let rows: Vec<usize> = [FACINGS * PERSON_FRAMES; 2].into_iter()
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
        let shirt = [78u32, 104, 160];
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

    /// A carrying figure raises its right hand to the load on its cap, the others keep their
    /// hands low; and [`PixelFolk::person`]'s slots hold the figure asked for.
    #[test]
    fn carriers_raise_a_hand_to_the_load() {
        let hands = |frame: usize, carrying: bool| -> Vec<f32> {
            walker(frame, carrying).prims.iter().filter_map(|p| match (p.mat, &p.sdf) {
                (Some(Mat::Skin), Sdf::Ellipsoid { c, r }) if r[0] < 0.5 => Some(c[2]),
                _ => None,
            }).collect()
        };
        for i in 0..PERSON_FRAMES {
            assert!(hands(i, true)[0] > CAP_TOP - 1.5, "frame {i}: the carrying hand is not up at the load");
            assert!(hands(i, false).iter().all(|&z| z < 4.5), "frame {i}: an empty-handed figure raises a hand");
        }
        let images = crate::voxart::parallel(jobs().into_iter().take(2 * FACINGS * PERSON_FRAMES).collect());
        let mut differ = 0;
        for carrying in [false, true] {
            for f in 0..FACINGS {
                for i in 0..PERSON_FRAMES {
                    let want = render(&walker(i, carrying).turned(f as u32), FOLK, Some(Mat::Shirt));
                    assert!(images[person_slot(carrying, f, i)].rgba == want.rgba, "slot of carrying {carrying}, facing {f}, frame {i} holds another figure");
                    differ += usize::from(carrying && want.rgba != images[person_slot(false, f, i)].rgba);
                }
            }
        }
        assert!(differ > FACINGS, "carrying and empty-handed figures look alike");
    }

    /// The lifted foot is the one swinging forward, and a standing figure has both feet down.
    #[test]
    fn the_swinging_foot_is_lifted_and_standing_feet_are_down() {
        // The boots' heights and how far forward they are: right, then left.
        let boots = |frame: usize| -> Vec<(f32, f32)> {
            walker(frame, false).prims.iter().filter_map(|p| match (p.mat, &p.sdf) {
                (Some(Mat::Boots), Sdf::Ellipsoid { c, .. }) => Some((c[0], c[2])),
                _ => None,
            }).collect()
        };
        for (frame, from, to) in [(1, 0, 2), (3, 2, 0)] {
            let (before, after) = (boots(from), boots(to));
            let lifted = boots(frame).iter().enumerate().max_by(|a, b| a.1 .1.total_cmp(&b.1 .1)).unwrap().0;
            assert!(after[lifted].0 > before[lifted].0, "frame {frame} lifts the foot that is pushing back");
        }
        let stand = boots(STAND);
        assert!((stand[0].1 - stand[1].1).abs() < 1e-6 && (stand[0].0 - stand[1].0).abs() < 1e-6, "standing feet {stand:?}");
        assert_eq!(person_frame(false, 0.3), STAND);
    }

    /// A grazing deer turns its head out to the side the camera sees, in every facing.
    #[test]
    fn grazing_deer_turn_their_heads_to_the_camera() {
        for f in 0..4u32 {
            let s = deer(GRAZE, false, f).turned(f);
            // The muzzle is the highest dark blob (the others are hooves).
            let nose = s.prims.iter().filter_map(|p| match (p.mat, &p.sdf) {
                (Some(Mat::Dark), Sdf::Ellipsoid { c, .. }) => Some(*c),
                _ => None,
            }).max_by(|a, b| a[2].total_cmp(&b[2])).unwrap();
            // Which way the deer faces once turned, and its side across that.
            let ahead = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][f as usize];
            let (dx, dy) = (nose[0] - 4.0, nose[1] - 4.0);
            let along = dx * ahead.0 + dy * ahead.1;
            let side = (dx - along * ahead.0, dy - along * ahead.1);
            assert!(side.0 + side.1 > 1.0, "facing {f}: the head turns away from the camera ({side:?})");
        }
    }

    #[test]
    fn walk_frames_differ() {
        let a = render(&walker(0, false), 1.0, None);
        let b = render(&walker(1, false), 1.0, None);
        assert_ne!(a.rgba, b.rgba);
    }
}
