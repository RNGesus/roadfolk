//! Building, nature and folk sprites: the illustrations (assets/buildings/sprites/illustrated) and
//! the live models baked over them (see `live3d`).
//!
//! Each illustration is an isometric painting lit from the upper left, like the rest of the scene.
//! It is placed so the centre of its footprint sits on the building's node, scaled to a fixed width
//! in world pixels per size class. They stand in while the live models bake, and the lineup
//! (`--lineup`) shows each model beside its illustration.
//!
//! The mill's illustration is a tower without sails; in menus the game draws turning sails on its
//! hub (see [`Sails`]), using the same geometry as `tools/sprites/sails.py` in the optional offline
//! FLUX tools (see "Offline FLUX tools" in the README). On the map the mill is drawn by `mill3d`.

use crate::live3d::{Emit, Pen, ruins::portal::PortalArt};
use macroquad::miniquad::{FilterMode, MipmapFilterMode, TextureParams};
use macroquad::prelude::*;
use sim::{BuildingKind, Size};

#[derive(Clone)]
pub struct Sprite {
    tex: Texture2D,
    pub(crate) surface: Option<Texture2D>,
    /// Width on screen per unit of zoom (world pixels).
    world_w: f32,
    /// Sail hub as a fraction of the sprite's size, and the sail radius as a fraction of its
    /// height (mills only).
    hub: Option<(Vec2, f32)>,
    /// Ground point that sits on the node, as a fraction of the sprite's size. Without it the
    /// footprint diamond is assumed to fill the sprite's width.
    anchor: Option<Vec2>,
    /// Where the building gives off smoke, steam, sparks, glow or dust while it works, as fractions
    /// of the sprite's size (see `fx`).
    emitters: Vec<(Emit, Vec2)>,
    /// Where the model's ground points (0, 0), (1, 0) and (0, 1) land, as fractions of the
    /// sprite's size: maps the model's ground onto the sprite (modelled buildings only).
    ground_map: Option<[Vec2; 3]>,
    /// Pens the game keeps live animals in, in model coordinates (see `herds`).
    pens: Vec<Pen>,
    /// Pixel art (see `pixfolk`): its texels per world pixel. Placed at a whole number of device
    /// pixels per texel ([`pixel_texel`]), on the pixel grid.
    pixel: Option<f32>,
}

/// Screen pixels per texel for pixel art of `density` texels per world pixel at zoom `z`, on a
/// display of `dpi` device pixels per screen pixel: a whole number of device pixels, the nearest
/// to true scale (zoomed far out, below one, true scale, which mipmaps then smooth). Worked out
/// from the density, never from a texture's size, so every pixel sprite at a zoom gets the same
/// texel.
pub fn pixel_texel(z: f32, density: f32, dpi: f32) -> f32 {
    let device = z / density * dpi;
    if device >= 1.0 {
        device.round() / dpi
    } else {
        device / dpi
    }
}

/// Where pixel art with its node `anchor` texels from its corner goes for `node`, at `texel`
/// screen pixels per texel: its corner on the device pixel grid (`dpi` device pixels per screen
/// pixel), the node as near its place as the grid allows.
fn pixel_corner(node: Vec2, anchor: Vec2, texel: f32, dpi: f32) -> Vec2 {
    ((node - anchor * texel) * dpi).round() / dpi
}

/// A mipmapped texture, so sprites stay smooth when zoomed out instead of shimmering. `crisp`
/// magnifies with hard pixel edges (voxel art) instead of smoothing.
pub fn mip_texture(width: u32, height: u32, rgba: &[u8], crisp: bool) -> Texture2D {
    let ctx = unsafe { get_internal_gl() }.quad_context;
    let id = ctx.new_texture_from_data_and_format(
        rgba,
        TextureParams {
            width,
            height,
            min_filter: FilterMode::Linear,
            mag_filter: if crisp {
                FilterMode::Nearest
            } else {
                FilterMode::Linear
            },
            mipmap_filter: MipmapFilterMode::Linear,
            allocate_mipmaps: true,
            ..Default::default()
        },
    );
    ctx.texture_generate_mipmaps(id);
    Texture2D::from_miniquad_texture(id)
}

/// Where a sprite lands on screen: its top-left corner, size, and the ground line through the
/// footprint centre (everything above it stands up and casts a shadow).
#[derive(Clone, Copy)]
pub struct Placement {
    pub pos: Vec2,
    pub size: Vec2,
    pub ground: f32,
}

impl Sprite {
    fn new(png: &[u8], world_w: f32) -> Sprite {
        let img = Image::from_file_with_format(png, Some(ImageFormat::Png))
            .expect("building sprite is a valid PNG");
        let tex = mip_texture(img.width as u32, img.height as u32, &img.bytes, false);
        Sprite {
            tex,
            surface: None,
            world_w,
            hub: None,
            anchor: None,
            emitters: Vec::new(),
            ground_map: None,
            pens: Vec::new(),
            pixel: None,
        }
    }

    /// A baked model sprite (`rgba` of `width` × `height`, `px_per_world` pixels per world unit),
    /// its ground point at `anchor` pixels.
    pub fn from_rgba(
        width: usize,
        height: usize,
        rgba: &[u8],
        anchor: (f32, f32),
        px_per_world: f32,
    ) -> Sprite {
        Sprite::with_texture(
            mip_texture(width as u32, height as u32, rgba, true),
            anchor,
            px_per_world,
        )
    }

    fn with_texture(tex: Texture2D, anchor: (f32, f32), px_per_world: f32) -> Sprite {
        let (w, h) = (tex.width(), tex.height());
        Sprite {
            tex,
            surface: None,
            world_w: w / px_per_world,
            hub: None,
            anchor: Some(vec2(anchor.0 / w, anchor.1 / h)),
            emitters: Vec::new(),
            ground_map: None,
            pens: Vec::new(),
            pixel: None,
        }
    }

    /// Pixel art (`rgba` of `width` × `height`, `texels_per_world` texels per world pixel), its
    /// node at `anchor` texels: magnified with hard edges, and [`Sprite::place`] keeps every
    /// texel a whole number of screen pixels on the pixel grid.
    pub fn pixel(
        width: usize,
        height: usize,
        rgba: &[u8],
        anchor: (f32, f32),
        texels_per_world: f32,
    ) -> Sprite {
        Sprite {
            pixel: Some(texels_per_world),
            ..Sprite::from_rgba(width, height, rgba, anchor, texels_per_world)
        }
    }

    /// A model baked by `live3d` (`rgba` of `width` × `height`, `px_per_world` pixels per world
    /// pixel), its node at `anchor` pixels. Smoothly filtered, unlike voxel bakes.
    pub fn from_baked(
        width: usize,
        height: usize,
        rgba: &[u8],
        anchor: (f32, f32),
        px_per_world: f32,
    ) -> Sprite {
        Sprite::with_texture(
            mip_texture(width as u32, height as u32, rgba, false),
            anchor,
            px_per_world,
        )
    }

    /// The sprite with emitters at these pixel positions (`px` of a `size` image).
    pub fn with_emitters(
        mut self,
        size: (f32, f32),
        px: impl IntoIterator<Item = (Emit, (f32, f32))>,
    ) -> Sprite {
        self.emitters = px
            .into_iter()
            .map(|(k, (x, y))| (k, vec2(x / size.0, y / size.1)))
            .collect();
        self
    }

    /// The sprite with its model's ground mapped (where ground points (0, 0), (1, 0) and (0, 1)
    /// land in pixels of a `size` image) and its pens.
    pub fn with_ground(mut self, size: (f32, f32), px: [(f32, f32); 3], pens: Vec<Pen>) -> Sprite {
        self.ground_map = Some(px.map(|(x, y)| vec2(x / size.0, y / size.1)));
        self.pens = pens;
        self
    }

    pub fn pens(&self) -> &[Pen] {
        &self.pens
    }

    /// Model ground point `p` (x, y) as an offset from the building's node in world pixels, and
    /// the world offsets one unit along x and along y.
    fn ground_axes(&self) -> Option<(Vec2, Vec2, Vec2)> {
        let [o, x, y] = self.ground_map?;
        let at = self.place(Vec2::ZERO, 1.0);
        let w = |f: Vec2| at.pos + f * at.size;
        Some((w(o), w(x) - w(o), w(y) - w(o)))
    }

    /// Model ground point `p` (x, y) as an offset from the building's node, in world pixels.
    pub fn ground_point(&self, p: Vec2) -> Option<Vec2> {
        let (o, ex, ey) = self.ground_axes()?;
        Some(o + ex * p.x + ey * p.y)
    }

    /// The model ground point at offset `w` (world pixels) from the building's node.
    pub fn ground_coords(&self, w: Vec2) -> Option<Vec2> {
        let (o, ex, ey) = self.ground_axes()?;
        let m = Mat2::from_cols(ex, ey);
        (m.determinant().abs() > 1e-6).then(|| m.inverse() * (w - o))
    }

    /// The emitters as offsets from the building's node, in world pixels.
    pub fn emitters(&self) -> impl Iterator<Item = (Emit, Vec2)> + '_ {
        let at = self.place(Vec2::ZERO, 1.0);
        self.emitters
            .iter()
            .map(move |&(k, f)| (k, at.pos + f * at.size))
    }

    /// Upright, camera-facing sprite in model space. The depth-tested walk material
    /// discards transparent texels so the outline leaves the scenery visible.
    pub fn billboard(&self, at: Vec3, right: Vec3, scale: f32, tint: Color) {
        let width = self.world_w * scale;
        let height = width * self.tex.height() / self.tex.width();
        let anchor = self.anchor.unwrap_or(vec2(0.5, 0.94));
        let top_left = at - right * width * anchor.x + Vec3::Z * height * anchor.y;
        draw_affine_parallelogram(
            top_left,
            -Vec3::Z * height,
            right * width,
            Some(&self.tex),
            tint,
        );
    }

    /// The whole sprite fitted into `r` (keeping its aspect ratio, bottom-aligned), for menus.
    pub fn draw_icon(&self, r: Rect, tint: Color) {
        // A mill's sails reach well past its tower: leave room for them.
        // (They rise ~17% above the tower and reach ~36% of its width left of it.)
        let (room, shift) = if self.hub.is_some() {
            (0.85, 0.18)
        } else {
            (1.0, 0.0)
        };
        let k = (r.w / self.tex.width()).min(r.h / self.tex.height()) * room;
        let size = vec2(self.tex.width(), self.tex.height()) * k;
        let pos = vec2(
            r.x + (r.w - size.x) / 2.0 + shift * size.x,
            r.y + r.h - size.y,
        );
        let params = DrawTextureParams {
            dest_size: Some(size),
            ..Default::default()
        };
        draw_texture_ex(&self.tex, pos.x, pos.y, tint, params);
        if let Some(sails) = self.sails(
            Placement {
                pos,
                size,
                ground: r.y + r.h,
            },
            0.5,
        ) {
            sails.draw();
        }
    }

    /// `node` is the building's node on screen, `z` the world-to-screen factor.
    pub fn place(&self, node: Vec2, z: f32) -> Placement {
        if let Some(density) = self.pixel {
            return self.place_pixel(node, z, density);
        }
        let size = vec2(
            self.world_w * z,
            self.world_w * z * self.tex.height() / self.tex.width(),
        );
        if let Some(a) = self.anchor {
            return Placement {
                pos: node - a * size,
                size,
                ground: node.y,
            };
        }
        // An isometric footprint as wide as the sprite is a diamond half as high; its centre is a
        // quarter of the width above the sprite's bottom corner.
        let ground = node.y + 2.0 * z;
        let bottom = ground + size.x * 0.25;
        Placement {
            pos: vec2(node.x - size.x / 2.0, bottom - size.y),
            size,
            ground,
        }
    }

    /// [`Sprite::place`] for pixel art of `density` texels per world pixel: each texel drawn
    /// as a whole number of device pixels ([`pixel_texel`]) and the sprite's corner on a device
    /// pixel, so the pixels stay crisp and even.
    ///
    /// In the browser the canvas is sized in CSS pixels (the game leaves miniquad's `high_dpi`
    /// off, so `screen_dpi_scale` is 1 there) and the browser stretches it to the display. On a
    /// display of a whole device-pixel ratio (1, 2) texels stay even; on a fractional one (1.25,
    /// 1.5) the browser's stretch makes some texels a device pixel wider than others.
    fn place_pixel(&self, node: Vec2, z: f32, density: f32) -> Placement {
        let dpi = screen_dpi_scale();
        let texel = pixel_texel(z, density, dpi);
        let texels = vec2(self.tex.width(), self.tex.height());
        let a = self.anchor.unwrap_or(vec2(0.5, 1.0)) * texels;
        Placement {
            pos: pixel_corner(node, a, texel, dpi),
            size: texels * texel,
            ground: node.y,
        }
    }

    pub fn draw(&self, at: Placement, tint: Color) {
        let params = DrawTextureParams {
            dest_size: Some(at.size),
            ..Default::default()
        };
        draw_texture_ex(&self.tex, at.pos.x, at.pos.y, tint, params);
    }

    /// Only the lowest `frac` of the sprite (a building rising out of its construction site).
    pub fn draw_rising(&self, at: Placement, frac: f32) {
        let f = frac.clamp(0.0, 1.0);
        let (tw, th) = (self.tex.width(), self.tex.height());
        let params = DrawTextureParams {
            dest_size: Some(vec2(at.size.x, at.size.y * f)),
            source: Some(Rect::new(0.0, th * (1.0 - f), tw, th * f)),
            ..Default::default()
        };
        draw_texture_ex(
            &self.tex,
            at.pos.x,
            at.pos.y + at.size.y * (1.0 - f),
            WHITE,
            params,
        );
    }

    /// Shadow silhouette for the shadow layer: the part above the ground line is sheared away from the
    /// sun in proportion to its height, the part in front of it stays put.
    pub fn draw_shadow(&self, at: Placement, frac: f32, offset: Vec2) {
        let f = frac.clamp(0.0, 1.0);
        let (x0, x1) = (at.pos.x, at.pos.x + at.size.x);
        let bottom = at.pos.y + at.size.y;
        let top = bottom - at.size.y * f;
        // The ground may lie below the sprite (a load on a head): then all of it is lifted.
        let ground = at.ground.max(top);
        // Where the lift stops growing: the ground, or the sprite's bottom if that is higher.
        let foot = ground.min(bottom);
        let v = |y: f32| (y - at.pos.y) / at.size.y;
        let lift = |y: f32| offset * (ground - y).max(0.0);
        let vert = |x: f32, y: f32, u: f32| {
            let p = vec2(x, y) + lift(y);
            Vertex::new(p.x, p.y, 0.0, u, v(y), WHITE)
        };
        let mesh = Mesh {
            vertices: vec![
                vert(x0, top, 0.0),
                vert(x1, top, 1.0),
                vert(x0, foot, 0.0),
                vert(x1, foot, 1.0),
                vert(x0, bottom, 0.0),
                vert(x1, bottom, 1.0),
            ],
            indices: vec![0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4],
            texture: Some(self.tex.clone()),
        };
        draw_mesh(&mesh);
    }
}

// ------------------------------------------------------------------ mill sails

const CANVAS: Color = Color::new(236.0 / 255.0, 224.0 / 255.0, 196.0 / 255.0, 0.93);
const WOOD: Color = Color::new(122.0 / 255.0, 84.0 / 255.0, 52.0 / 255.0, 1.0);
const OUTLINE: Color = Color::new(46.0 / 255.0, 32.0 / 255.0, 22.0 / 255.0, 1.0);

/// Four sails turning in a vertical plane that faces the lower left. `angle` in radians.
pub struct Sails {
    hub: Vec2,
    radius: f32,
    angle: f32,
}

impl Sails {
    /// Plane coordinates (a across, b up, in units of the radius) to screen.
    fn pt(&self, a: f32, b: f32) -> Vec2 {
        self.hub + vec2(a * 0.707, a * 0.354 - b * 0.866) * self.radius
    }

    /// Per blade: the wooden stock and the canvas lattice, as quads.
    fn blades(&self) -> impl Iterator<Item = ([Vec2; 4], [Vec2; 4], f32, f32)> + '_ {
        (0..4).map(move |i| {
            let th = self.angle + i as f32 * std::f32::consts::FRAC_PI_2;
            let (s, c) = th.sin_cos();
            // r along the blade, t across it (on the trailing side).
            let p = |r: f32, t: f32| self.pt(r * c - t * s, r * s + t * c);
            let w = 0.035;
            let (r0, width) = (0.22, 0.24);
            let stock = [p(0.0, -w), p(1.0, -w), p(1.0, w), p(0.0, w)];
            let canvas = [p(r0, w), p(1.0, w), p(1.0, width), p(r0, width)];
            (stock, canvas, th, w)
        })
    }

    pub fn draw(&self) {
        let lw = (self.radius * 0.025).max(1.0);
        let quad = |q: &[Vec2; 4], c: Color| {
            draw_triangle(q[0], q[1], q[2], c);
            draw_triangle(q[0], q[2], q[3], c);
        };
        let outline = |q: &[Vec2; 4]| {
            for k in 0..4 {
                let (a, b) = (q[k], q[(k + 1) % 4]);
                draw_line(a.x, a.y, b.x, b.y, lw, OUTLINE);
            }
        };
        for (_, canvas, th, w) in self.blades() {
            quad(&canvas, CANVAS);
            // Lattice bars across and along the canvas.
            let (s, c) = th.sin_cos();
            let p = |r: f32, t: f32| self.pt(r * c - t * s, r * s + t * c);
            for j in 0..=6 {
                let r = 0.22 + 0.78 * j as f32 / 6.0;
                let (a, b) = (p(r, w), p(r, 0.24));
                draw_line(a.x, a.y, b.x, b.y, lw * 0.8, WOOD);
            }
            for t in [0.08, 0.16] {
                let (a, b) = (p(0.22, t), p(1.0, t));
                draw_line(a.x, a.y, b.x, b.y, lw * 0.8, WOOD);
            }
            outline(&canvas);
        }
        for (stock, ..) in self.blades() {
            quad(&stock, WOOD);
            outline(&stock);
        }
        let hub: Vec<Vec2> = (0..16)
            .map(|k| {
                let a = k as f32 / 16.0 * std::f32::consts::TAU;
                self.pt(a.cos() * 0.08, a.sin() * 0.08)
            })
            .collect();
        for k in 0..16 {
            draw_triangle(self.hub, hub[k], hub[(k + 1) % 16], WOOD);
        }
        for k in 0..16 {
            let (a, b) = (hub[k], hub[(k + 1) % 16]);
            draw_line(a.x, a.y, b.x, b.y, lw, OUTLINE);
        }
    }
}

impl Sprite {
    /// Sails for a mill sprite placed at `at`, turned to `angle`.
    pub fn sails(&self, at: Placement, angle: f32) -> Option<Sails> {
        let (hub, radius) = self.hub?;
        Some(Sails {
            hub: at.pos + hub * at.size,
            radius: at.size.y * radius,
            angle,
        })
    }
}

/// The game's one art style: buildings, trees, stones and fields modelled with `live3d` and
/// baked a few a frame, each standing in for its illustration (assets/buildings/sprites/
/// illustrated) as it is done. Settlers and animals use pixel art (see `pixfolk`).
pub struct Art {
    illustrated: IllustratedArt,
    pub settlers: crate::pixfolk::Settlers,
    wares: std::cell::OnceCell<[crate::pixfolk::wares::WareArt; sim::Ware::COUNT]>,
    pub vapour: Texture2D,
    pixel_folk: Option<crate::pixfolk::PixelFolk>,
    pixel_bake: Option<crate::pixfolk::PixelBake>,
}

/// Footprint widths in world pixels (node spacing is 32).
pub(crate) fn world_width(size: Size) -> f32 {
    match size {
        Size::Small => 46.0,
        Size::Medium => 54.0,
        Size::Large => 76.0,
        Size::Castle => 76.0 * crate::live3d::HQ_SCALE,
        Size::Mine => 56.0,
    }
}

pub struct IllustratedArt {
    pub mill: crate::mill3d::Mill,
    // Preserve the model-space locations even when the map bake queue is dropped.
    walk_emitters: Vec<(BuildingKind, Vec<(Emit, Vec3)>)>,
    /// Buildings modelled with the shared `live3d` kit, baked once; they replace the painting.
    live: Vec<(BuildingKind, crate::live3d::Baked)>,
    /// The pigs and donkeys of the live pens, as `live3d::animals::models` orders them.
    herd: Vec<crate::live3d::Baked>,
    /// Trees, stone heaps and grain fields, as `live3d::nature::models` orders them; each stands
    /// in for its painting (or the drawn young field) once baked.
    nature: Vec<crate::live3d::Baked>,
    /// The landmark ruins the map has asked for (see [`Art::want_ruins`]), by kind and variant,
    /// each filling in as its stone and pieces bake.
    ruins: Vec<(RuinKey, RuinArt)>,
    portals: [Option<crate::live3d::Baked>; 3],
    portal_paintings: [Sprite; 3],
    /// Whether the map's art bakes at all (not for a walk-only test).
    map_baking: bool,
    /// The models still to bake (see [`IllustratedArt::advance`]): baking all of them takes a
    /// while without a fast GPU, so they bake a few a frame and each replaces its painting
    /// (or fills its pen) as it is done.
    pending: Option<Pending>,
    buildings: Vec<(BuildingKind, Sprite)>,
    pub oak: Sprite,
    pub pine: Sprite,
    pub stones: Sprite,
    pub wheat: Sprite,
}

macro_rules! illustrated_png {
    ($file:literal) => {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/buildings/sprites/illustrated/",
            $file,
            ".png"
        ))
    };
}

/// The live models of the illustrated style not baked yet, in the order they bake, and the rig
/// that bakes them. Its targets are fitted to each group in turn (see [`Group`]): reading back
/// building-sized targets for every tree and animal pose would be slow.
struct Pending {
    baker: crate::live3d::Baker,
    /// The image size that fits each group's largest model.
    rooms: [(usize, usize); 4],
    /// Popped from the back: the buildings (HQ first in play), then nature, then the
    /// animals (their pens appear only with their buildings' models).
    todo: Vec<(Group, crate::live3d::Model)>,
    /// The model baking now, a step a frame or more (see [`crate::live3d::Baker::step`]).
    job: Option<(Group, crate::live3d::BakeJob)>,
}

/// What a live model is baked for.
#[derive(Clone, Copy, PartialEq)]
enum Group {
    Building(BuildingKind),
    Nature,
    Animal,
    /// A ruin's stone (`None`) or one of its floating pieces.
    Ruin(RuinKey, Option<usize>),
    Portal(PortalArt),
}

/// Which map art a ruin needs: its kind, its variant (accent), and how far it is turned from
/// the others of its kind, in sixteenths of a turn (the harbour light faces its water).
pub type RuinKey = (sim::RuinKind, u8, i8);

impl Group {
    fn room(self) -> usize {
        match self {
            Group::Building(_) | Group::Portal(_) => 0,
            Group::Nature => 1,
            Group::Animal => 2,
            Group::Ruin(..) => 3,
        }
    }
}

/// A landmark ruin baked for the map: its stone and floating pieces once baked, and what the
/// map draws round them (see `main::draw_landmark`).
pub struct RuinArt {
    pub body: Option<crate::live3d::Baked>,
    pub pieces: Vec<Option<crate::live3d::Baked>>,
    pub effects: crate::live3d::ruins::MapEffects,
}

impl IllustratedArt {
    /// Bakes the next live models for about `budget` seconds, a step at a time (at least one
    /// step), or all of them with `None`.
    fn advance(&mut self, budget: Option<f64>) {
        let Some(pending) = &mut self.pending else {
            return;
        };
        // This is a work budget, not animation time. Captures pass None.
        let deadline = budget.map(|seconds| get_time() + seconds);
        loop {
            if pending.job.is_none() {
                let Some((group, model)) = pending.todo.pop() else {
                    break;
                };
                pending.baker.resize(pending.rooms[group.room()]);
                pending.job = Some((group, pending.baker.start(model)));
            }
            let (group, job) = pending.job.as_mut().expect("a job was just started");
            if let Some(baked) = pending.baker.step(job) {
                match *group {
                    Group::Building(kind) => self.live.push((kind, baked)),
                    Group::Portal(kind) => self.portals[kind as usize] = Some(baked),
                    Group::Nature => self.nature.push(baked),
                    Group::Animal => self.herd.push(baked),
                    Group::Ruin(key, piece) => {
                        if let Some((_, art)) = self.ruins.iter_mut().find(|(k, _)| *k == key) {
                            match piece {
                                None => art.body = Some(baked),
                                Some(i) => art.pieces[i] = Some(baked),
                            }
                        }
                    }
                }
                pending.job = None;
            }
            if deadline.is_some_and(|end| get_time() >= end) {
                break;
            }
        }
        if pending.todo.is_empty() && pending.job.is_none() {
            self.pending = None;
        }
    }

    /// Live nature model `i` (by `live3d::nature` index), once it is baked.
    pub fn nature(&self, i: usize) -> Option<&crate::live3d::Baked> {
        self.nature.get(i)
    }

    /// A pig or `donkey` in a live pen (`young`: a piglet or foal), heading `dir` on screen.
    pub fn pen_animal(
        &self,
        donkey: bool,
        young: bool,
        dir: Vec2,
        moving: bool,
        phase: f32,
    ) -> Option<&Sprite> {
        let i = (donkey as usize * 2 + young as usize) * 4 + crate::figures::facing(dir);
        let baked = self.herd.get(i)?;
        let frame = crate::figures::walk_frame(moving, phase);
        Some(crate::live3d::animals::pose_of(frame).map_or(&baked.sprite, |p| baked.pose(p)))
    }

    fn load(hq_size: Size) -> Self {
        let lineup = crate::live3d::NATURE_LINEUP.get().copied();
        let buildings = BuildingKind::ALL
            .into_iter()
            .map(|kind| {
                let width = match kind {
                    BuildingKind::Headquarters => world_width(hq_size),
                    BuildingKind::Mill => 42.0,
                    BuildingKind::Well => 30.0,
                    _ => world_width(kind.size()),
                };
                // Keep the original painting in the comparison lineup. While the
                // map bakes, show a small render of the same castle about to replace it.
                let png = if kind == BuildingKind::Headquarters && lineup != Some(false) {
                    illustrated_png!("castle")
                } else {
                    building_png(kind)
                };
                let mut s = Sprite::new(png, width);
                if kind == BuildingKind::Mill {
                    s.hub = Some((vec2(0.13, 0.44), 0.54));
                }
                (kind, s)
            })
            .collect();
        let only = crate::live3d::ONLY_KINDS.get().filter(|k| !k.is_empty());
        // The buildings lineup bakes no nature and the nature lineup only nature; a filtered
        // lineup shows the pen animals only with the pig farm or donkey breeder.
        let (buildings_baked, nature) = (lineup != Some(true), lineup != Some(false));
        let herds = buildings_baked
            && only.is_none_or(|o| {
                o.iter()
                    .any(|k| matches!(k, BuildingKind::PigFarm | BuildingKind::DonkeyBreeder))
            });
        let models = crate::live3d::models(hq_size);
        let walk_emitters = models
            .iter()
            .filter(|(_, m)| !m.emitters.is_empty())
            .map(|(k, m)| (*k, m.emitters.clone()))
            .collect();
        let mut todo: Vec<_> = models
            .into_iter()
            .filter(|(k, _)| buildings_baked && only.is_none_or(|o| o.contains(k)))
            .map(|(k, m)| (Group::Building(k), m))
            .chain(
                crate::live3d::nature::models()
                    .into_iter()
                    .filter(|_| nature)
                    .map(|m| (Group::Nature, m)),
            )
            .chain(
                crate::live3d::animals::models()
                    .into_iter()
                    .filter(|_| herds)
                    .map(|m| (Group::Animal, m)),
            )
            .collect();
        // The player's initial view opens at HQ. Bake it first there, while
        // keeping the established model order on the comparison sheets.
        if lineup.is_none() {
            if let Some(hq) = todo
                .iter()
                .position(|(group, _)| *group == Group::Building(BuildingKind::Headquarters))
            {
                todo[..=hq].rotate_right(1);
            }
            // A loaded game may already have the gateway beside headquarters.
            for kind in [PortalArt::Dormant, PortalArt::Oval, PortalArt::Arch] {
                todo.insert(
                    1.min(todo.len()),
                    (
                        Group::Portal(kind),
                        crate::live3d::ruins::portal::for_map(kind),
                    ),
                );
            }
        }
        let room = |g: usize| {
            crate::live3d::Baker::room(todo.iter().filter(|(k, _)| k.room() == g).map(|(_, m)| m))
        };
        let rooms = [room(0), room(1), room(2), (1, 1)];
        let pending = Pending {
            baker: crate::live3d::Baker::new(
                todo.iter().filter(|(k, _)| k.room() == 0).map(|(_, m)| m),
            ),
            rooms,
            todo: todo.into_iter().rev().collect(),
            job: None,
        };
        Self {
            buildings,
            walk_emitters,
            live: Vec::new(),
            herd: Vec::new(),
            nature: Vec::new(),
            ruins: Vec::new(),
            portals: [None, None, None],
            portal_paintings: [
                Sprite::new(illustrated_png!("portal"), 43.),
                Sprite::new(illustrated_png!("dormant"), 17.),
                Sprite::new(illustrated_png!("oval"), 17.),
            ],
            map_baking: true,
            pending: Some(pending),
            mill: crate::mill3d::Mill::new(),
            oak: Sprite::new(illustrated_png!("oak"), 25.0),
            pine: Sprite::new(illustrated_png!("pine"), 20.0),
            stones: Sprite::new(illustrated_png!("stones"), 21.0),
            wheat: Sprite::new(illustrated_png!("wheat"), 23.0),
        }
    }
}

fn building_png(kind: BuildingKind) -> &'static [u8] {
    use BuildingKind::*;
    macro_rules! sprite {
        ($file:literal) => {
            illustrated_png!($file)
        };
    }
    match kind {
        Headquarters => sprite!("headquarters"),
        Storehouse => sprite!("storehouse"),
        Woodcutter => sprite!("woodcutter"),
        Forester => sprite!("forester"),
        Quarry => sprite!("quarry"),
        Sawmill => sprite!("sawmill"),
        Fisher => sprite!("fisher"),
        Hunter => sprite!("hunter"),
        Well => sprite!("well"),
        Farm => sprite!("farm"),
        Mill => sprite!("mill"),
        Bakery => sprite!("bakery"),
        PigFarm => sprite!("pig_farm"),
        Slaughterhouse => sprite!("slaughterhouse"),
        Brewery => sprite!("brewery"),
        DonkeyBreeder => sprite!("donkey_breeder"),
        CoalMine => sprite!("coal_mine"),
        IronMine => sprite!("iron_mine"),
        GoldMine => sprite!("gold_mine"),
        GraniteMine => sprite!("granite_mine"),
        IronSmelter => sprite!("iron_smelter"),
        Toolmaker => sprite!("metalworks"),
        Armory => sprite!("armory"),
        Mint => sprite!("mint"),
        WorksOffice => sprite!("storehouse"),
        // A stand-in until the dig stages are modelled (#17 step 3).
        DigSite => sprite!("well"),
    }
}

impl Art {
    /// Loads the illustrations and pixel settlers and queues the remaining art to bake (see
    /// [`Art::prepare_frame`]). Set `live3d::ONLY_KINDS` and `NATURE_LINEUP` before.
    pub fn load(hq_size: Size) -> Art {
        Art {
            illustrated: IllustratedArt::load(hq_size),
            settlers: crate::pixfolk::Settlers::bake(),
            wares: std::cell::OnceCell::new(),
            vapour: crate::live3d::ruins::vapour_texture(),
            pixel_folk: None,
            pixel_bake: Some(crate::pixfolk::PixelBake::new()),
        }
    }

    /// Switching between an old save and a new settlement changes the HQ bake.
    pub fn reload_buildings(&mut self, hq_size: Size) {
        self.illustrated = IllustratedArt::load(hq_size);
    }

    /// The lineups need walking/standing settlers for scale, but not the rest of the pixel bake.
    pub fn skip_folk_baking(&mut self) {
        self.pixel_bake = None;
    }

    /// No map sprites are needed for a walk-only test; the palette can use the paintings.
    pub fn skip_map_baking(&mut self) {
        self.illustrated.pending = None;
        self.illustrated.map_baking = false;
    }

    /// Before the first frame of a screenshot-free portal test, keep the three
    /// real portal sprites but don't queue buildings, nature or map ruins.
    pub fn bake_only_portals(&mut self) {
        self.illustrated.map_baking = false;
        if let Some(pending) = &mut self.illustrated.pending {
            pending
                .todo
                .retain(|(group, _)| matches!(group, Group::Portal(_)));
        }
    }

    pub fn portal_sprite(&self, kind: PortalArt) -> &Sprite {
        self.portal(kind)
            .map_or(&self.illustrated.portal_paintings[kind as usize], |art| {
                &art.sprite
            })
    }

    pub fn portal(&self, kind: PortalArt) -> Option<&crate::live3d::Baked> {
        self.illustrated.portals[kind as usize].as_ref()
    }

    /// Which map art `ruin` on `map` needs.
    pub fn ruin_key(map: &sim::Map, ruin: &sim::Ruin) -> RuinKey {
        let turn = crate::walk::map_turn(map, ruin) / std::f32::consts::TAU * 16.0;
        (ruin.kind, ruin.variant, turn.round().rem_euclid(16.0) as i8)
    }

    /// Queues the map art of every ruin on `world` not asked for yet (each kind in each accent
    /// and facing it has there), to bake right after the buildings.
    pub fn want_ruins(&mut self, world: &sim::World) {
        let art = &mut self.illustrated;
        if !art.map_baking || crate::live3d::NATURE_LINEUP.get().is_some() {
            return;
        }
        for r in world.ruins.all() {
            let key = Art::ruin_key(&world.map, r);
            if art.ruins.iter().any(|(k, _)| *k == key) {
                continue;
            }
            let turn = key.2 as f32 / 16.0 * std::f32::consts::TAU;
            let (body, pieces, effects) = crate::live3d::ruins::for_map(r.kind, r.variant, turn);
            art.ruins.push((
                key,
                RuinArt {
                    body: None,
                    pieces: pieces.iter().map(|_| None).collect(),
                    effects,
                },
            ));
            let jobs: Vec<(Group, crate::live3d::Model)> =
                std::iter::once((Group::Ruin(key, None), body))
                    .chain(
                        pieces
                            .into_iter()
                            .enumerate()
                            .map(|(i, m)| (Group::Ruin(key, Some(i)), m)),
                    )
                    .collect();
            let room = crate::live3d::Baker::room(jobs.iter().map(|(_, m)| m));
            let pending = art.pending.get_or_insert_with(|| Pending {
                baker: crate::live3d::Baker::new(jobs.iter().map(|(_, m)| m)),
                rooms: [(1, 1); 4],
                todo: Vec::new(),
                job: None,
            });
            pending.rooms[3] = (
                pending.rooms[3].0.max(room.0),
                pending.rooms[3].1.max(room.1),
            );
            // Popped from the back: after the buildings still waiting, before the rest.
            let at = pending
                .todo
                .iter()
                .position(|(g, _)| matches!(g, Group::Building(_)))
                .unwrap_or(pending.todo.len());
            for job in jobs {
                pending.todo.insert(at, job);
            }
        }
    }

    /// The map art of `ruin` on `map`, if asked for (see [`Art::want_ruins`]).
    pub fn ruin(&self, map: &sim::Map, ruin: &sim::Ruin) -> Option<&RuinArt> {
        let key = Art::ruin_key(map, ruin);
        self.illustrated
            .ruins
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, a)| a)
    }

    /// Renders pixel folk for about `budget` seconds (or all of them with `None`).
    fn advance_pixel_folk(&mut self, budget: Option<f64>) {
        if let Some(bake) = &mut self.pixel_bake
            && let Some(folk) = bake.advance(budget)
        {
            self.pixel_folk = Some(folk);
            self.pixel_bake = None;
        }
    }

    /// Both cameras share the same small set of loads from the first frame.
    pub fn ware(&self, w: sim::Ware) -> &crate::pixfolk::wares::WareArt {
        &self.wares.get_or_init(crate::pixfolk::wares::WareArt::load)[crate::ware_index(w)]
    }

    /// Work poses and pixel animals, once their sprites are rendered.
    pub fn pixel_folk(&self) -> Option<&crate::pixfolk::PixelFolk> {
        self.pixel_folk.as_ref()
    }

    /// A walking or standing settler of `trade` with appearance variant from `id`, falling back to
    /// the startup carrier sprites until this outfit is ready.
    pub fn settler(
        &self,
        trade: crate::pixfolk::Trade,
        id: u32,
        dir: Vec2,
        moving: bool,
        phase: f32,
        carrying: bool,
    ) -> (&Sprite, &Sprite) {
        self.pixel_folk
            .as_ref()
            .map(|px| px.walkers())
            .or_else(|| self.pixel_bake.as_ref().map(|bake| bake.walkers()))
            .and_then(|walkers| walkers.person(trade, id, dir, moving, phase, carrying))
            .unwrap_or_else(|| self.settlers.person(id, dir, moving, phase, carrying))
    }

    /// Smoke can keep running off screen without constructing walk meshes.
    pub fn walk_emitters(&self, kind: BuildingKind) -> &[(Emit, Vec3)] {
        self.illustrated
            .walk_emitters
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or(&[], |(_, e)| e)
    }

    pub fn illustrated(&self) -> &IllustratedArt {
        &self.illustrated
    }

    pub fn prepare_frame(&mut self, zoom: f32) {
        self.advance_pixel_folk(Some(0.012));
        self.illustrated.mill.prepare(zoom);
        // A little each frame, so the game runs on while the live models bake.
        self.illustrated.advance(Some(0.03));
    }

    /// Bakes every live model still waiting, and the pixel folk if they are rendering (for
    /// screenshots and the lineup, which want them all at once).
    pub fn finish_baking(&mut self) {
        self.advance_pixel_folk(None);
        self.illustrated.advance(None);
    }

    pub fn mill(&self, kind: BuildingKind) -> Option<&crate::mill3d::Mill> {
        (kind == BuildingKind::Mill).then_some(&self.illustrated.mill)
    }

    pub fn draw_yard(&self, kind: BuildingKind, p: Vec2, z: f32) {
        if let Some(mill) = self.mill(kind) {
            mill.yard(p, z);
        }
    }

    /// The sprite of a building of `kind`: its live model once baked, its illustration until then.
    pub fn get(&self, kind: BuildingKind) -> &Sprite {
        match self.live(kind) {
            Some(live) => &live.sprite,
            None => self.painting(kind),
        }
    }

    /// A pig or `donkey` for a pen (`young`: a piglet or foal) heading `dir` on screen: pixel
    /// art, or the live model until that is rendered.
    pub fn pen_animal(
        &self,
        donkey: bool,
        young: bool,
        dir: Vec2,
        moving: bool,
        phase: f32,
    ) -> Option<&Sprite> {
        match self.pixel_folk() {
            Some(px) => Some(px.pen_animal(donkey, young, dir, moving, phase)),
            None => self
                .illustrated
                .pen_animal(donkey, young, dir, moving, phase),
        }
    }

    /// The kinds drawn from `live3d` models so far.
    pub fn live_kinds(&self) -> Vec<BuildingKind> {
        self.illustrated.live.iter().map(|(k, _)| *k).collect()
    }

    /// The illustration of `kind`, even where a live model replaces it.
    pub fn painting(&self, kind: BuildingKind) -> &Sprite {
        &self
            .illustrated
            .buildings
            .iter()
            .find(|(k, _)| *k == kind)
            .expect("every kind has an illustration")
            .1
    }

    /// The `live3d` model of `kind`, once it is baked.
    pub fn live(&self, kind: BuildingKind) -> Option<&crate::live3d::Baked> {
        self.illustrated
            .live
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, b)| b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pixel art takes a whole number of device pixels per texel at any zoom and display scale
    /// (true scale below one), the nearest to the zoom, and its corner sits on the device grid
    /// with the node within half a device pixel of where it belongs.
    #[test]
    fn pixel_art_keeps_whole_texels_on_the_grid() {
        let density = crate::pixfolk::DENSITY;
        for dpi in [1.0f32, 2.0, 3.0] {
            for step in 20..=350 {
                let z = step as f32 / 100.0;
                let texel = pixel_texel(z, density, dpi);
                let device = texel * dpi;
                let exact = z / density * dpi;
                if exact >= 1.0 {
                    assert!(
                        (device - device.round()).abs() < 1e-4,
                        "zoom {z} at {dpi}x: {device} device pixels a texel"
                    );
                    assert!(
                        (device - exact).abs() <= 0.5 + 1e-4,
                        "zoom {z} at {dpi}x: {device} for {exact}"
                    );
                } else {
                    assert!((device - exact).abs() < 1e-5);
                }
                for (node, anchor) in [
                    (vec2(100.37, 52.81), vec2(10.0, 22.0)),
                    (vec2(-7.5, 3.25), vec2(5.0, 9.0)),
                ] {
                    let corner = pixel_corner(node, anchor, texel, dpi);
                    assert!(
                        ((corner * dpi) - (corner * dpi).round())
                            .abs()
                            .max_element()
                            < 1e-3,
                        "corner {corner} off the grid"
                    );
                    assert!(
                        (corner + anchor * texel - node).abs().max_element() <= 0.5 / dpi + 1e-3
                    );
                }
            }
        }
        // The review's case: at 1.5 device pixels a texel, it rounds to 2 for every sprite,
        // whatever its texture's width (the old rule worked back from the width and split them).
        assert_eq!(pixel_texel(1.5 * density, density, 1.0), 2.0);
    }
}
