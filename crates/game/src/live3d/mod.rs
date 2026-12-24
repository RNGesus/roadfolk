//! Modelled buildings for the illustrated style, built from one shared kit and baked once into
//! ordinary sprites. The rules every model follows are in docs/live3d-style.md.
//!
//! - **One rig:** every model is seen through the same orthographic camera (45° around, 30° up),
//!   at the same scale ([`UNIT`] world pixels per model unit) and lit by the same [`SUN`], sky and
//!   ground bounce. Nothing per building may change these.
//! - **One palette:** surfaces are [`Mat`]erials with fixed colours and grain; a part never picks
//!   its own RGB.
//! - **One kit:** walls, roofs, openings, chimneys and props come from [`kit`], so a barrel or a
//!   roof tile is the same object on every building.
//!
//! Model space: x points to the lower left of the screen, y to the lower right, z up; the
//! building's node is the origin. The faces the player sees are +x (front left) and +y (front
//! right).
use macroquad::prelude::*;
use macroquad::texture::RenderPass;

pub(crate) use shaders::{
    finish, highland_light, leaf_frame, leaf_light, open_sun, paint_noise, ring_light,
};
pub mod animals;
pub mod armory;
pub mod bakery;
pub mod brewery;
pub mod castle;
pub(crate) mod dig;
pub mod donkeys;
pub mod farm;
pub mod fisher;
pub mod forester;
pub mod hunter;
pub mod kit;
pub mod lineup;
pub mod mill;
pub mod mine;
pub mod mint;
pub mod nature;
pub mod pennant;
pub mod pigfarm;
pub mod quarry;
pub mod ruins;
pub mod sawmill;
mod shaders;
pub mod slaughterhouse;
pub mod smelter;
mod stonework;
pub mod storehouse;
pub mod sweep;
pub mod toolmaker;
pub mod well;
pub mod woodcutter;
pub mod works_office;
pub mod yards;

/// World pixels per model unit, shared with the live mill.
pub const UNIT: f32 = 2.45;
/// Texture pixels per world pixel when baking: sharp up to the closest zoom (3.5) on a HiDPI screen
/// once mipmapped.
const BAKE: f32 = 5.0;
/// Rendered at this many times the final size, then averaged down (on top of 4× MSAA).
const SUPERSAMPLE: usize = 2;
/// Towards the camera: 45° around, 30° above the ground.
pub const VIEW: Vec3 = Vec3::new(0.612_372_4, 0.612_372_4, 0.5);
/// Towards the sun: high and from the viewer's left, as in the paintings: both fronts the player
/// sees are lit (the left one more), roofs catch the most light, and self-shadows (eaves,
/// awnings, a shutter's shade) fall short and down.
pub const SUN: Vec3 = Vec3::new(0.50, 0.15, 0.85);

/// Every surface a model can have. Colours and grain are fixed here (the palette is sampled from
/// the illustrated set), so the same material looks the same on every building.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mat {
    /// Terracotta roof tiles.
    Tile,
    /// Ridge and hip caps, a shade darker.
    TileRidge,
    /// Grey-blue slate (smithies, the toolmaker).
    Slate,
    /// Moss-grown tiles (woodcutter, fisher, pig farm, donkey breeder).
    Moss,
    /// Warm cream limestone blocks.
    Limestone,
    /// The back wall of a room visible through a window.
    Interior,
    /// Lime plaster.
    Plaster,
    /// Structural timber: posts, beams, frames, lintels.
    Oak,
    /// Planks: doors, shutters, counters, crates, barrel staves.
    Plank,
    /// Dark weathered wood (shadowed boards, tool handles).
    DarkWood,
    /// Fired clay of the bake oven.
    Clay,
    /// Wrought iron: hoops, hinges, tools.
    Iron,
    /// Bright worked steel: a saw blade, an axe's edge, a tool's head.
    Steel,
    /// Dark earth in a planter or a dug bed.
    Soil,
    /// Red-brown earth freshly cut from below the turf (the digs beside the ruins).
    Subsoil,
    /// A lantern's flame (lit on its own).
    Lamp,
    /// Flour sacks, canvas.
    Sack,
    /// Woven baskets.
    Wicker,
    /// Crust of loaves.
    Bread,
    /// Loaves baking in a glowing oven (lit by the fire, not the sun).
    HotBread,
    /// Glowing embers (lit on its own, ignores the sun).
    Ember,
    /// The red-orange outside of a flame, round its orange body (`Ember`) and its yellow heart
    /// (`Blaze`); lit on its own, iron_smelter.png.
    Flame,
    /// The white-hot yellow heart of a fire (lit on its own).
    Blaze,
    /// A dark opening: window glass, a doorway, an oven's mouth.
    Void,
    /// Log ends and fresh-cut wood.
    Endgrain,
    /// Bark of logs.
    Bark,
    /// Water in a barrel or trough.
    Water,
    /// Leaves of saplings and shrubs.
    Leaf,
    /// Pine needles, darker and bluer than leaves (hunter.png).
    Pine,
    /// Honey-coloured roof tiles (storehouse.png, mint.png).
    Ochre,
    /// Grey-beige field stone of crags and mine hills, cooler than the dressed limestone
    /// (quarry.png, granite_mine.png).
    Rock,
    /// Rock run rust-red with iron (iron_mine.png).
    RustRock,
    /// Dark rock of a coal seam, the coal mine's hill.
    CoalRock,
    /// Coal (coal_mine.png, the smelter's coal shed).
    Coal,
    /// Rust-red iron ore (iron_mine.png).
    Ore,
    /// Gold: nuggets, coins, a sign's medallion (gold_mine.png, mint.png).
    Gold,
    /// Beaten copper: the brewing kettle (brewery.png).
    Copper,
    /// Straw and hay, ripe wheat.
    Hay,
    /// Pink pig hide (pig_farm.png).
    Pig,
    /// A donkey's grey-brown coat and its pale muzzle and belly (donkey_breeder.png).
    Donkey,
    DonkeyPale,
    /// Hams and cuts of meat (slaughterhouse.png).
    Meat,
    /// Antlers, a cured hide, bone (hunter.png).
    Bone,
    /// Fish (fisher.png).
    Fish,
    /// Red dye: a shield's quarters, a pennant (armory.png).
    Red,
    /// Mud of a pig pen.
    Mud,
    /// The owner's blue on banners (the road flags' `FLAG_BLUE`, headquarters.png).
    Banner,
    /// Weathered straw thatch, browner than ripe wheat so a thatched roof stands apart from
    /// the field beside it (the farm).
    Thatch,
    /// Pale, almost white dressed stone of the spired castle (the headquarters), cooler than the
    /// cream limestone.
    Ashlar,
    /// An oak's crown: olive green going yellow where the sun catches it (oak.png).
    Foliage,
    /// The warm orange-brown of the painted trees' trunks (oak.png, pine.png).
    Trunk,
    /// Fresh green blades of young grain (the vector fields' young green).
    Shoot,
    /// Ripe wheat: deep orange-gold ears and straw (wheat.png).
    Wheat,
    /// Weathered grey rock of the stone heaps, cooler and darker than the quarry's crag, so a
    /// heap reads as rock of the land, not as the dressed stone carried on the roads.
    Granite,
    /// Skin of the pixel settlers.
    Skin,
    /// Their brown hair.
    Hair,
    /// Their tan breeches.
    Breeches,
    /// A roe deer's red-brown summer coat, between `Oak` and `Bread` (no painting has a deer).
    Deer,
    /// The ruins' foreign stone (docs/ruins.md): the watchtower's warm brown basalt.
    Basalt,
    /// Packed earth and fine gravel at the foot of the watchtower.
    Gravel,
    /// The stone ring's pale weathered uprights.
    Megalith,
    /// Moss on the upper face of the fallen stone.
    MossyMegalith,
    /// Sun-dried meadow turf and the sandy path through the ring.
    RingMeadow,
    /// The harbour light's warm sandstone pillars.
    Sandstone,
    /// The shrine's warm brown slab and the blocks round it.
    Brownstone,
    /// Yellow lichen on old stone.
    Lichen,
    /// Grey-brown wood long in the water: the harbour light's jetty posts.
    Driftwood,
    /// Old dull copper-red, weathered to the stone's grain: the harbour light's bands and straps.
    OldCopper,
    /// The ruins' one cool accent each, lit on their own (`Grain::Rune`).
    RuneCyan,
    RuneAmber,
    RuneViolet,
    RuneCrimson,
}

/// Grain kinds the shader knows (the fourth component of the vertex normal).
#[derive(Clone, Copy)]
enum Grain {
    Plain = 0,
    Wood = 1,
    Stone = 2,
    Tile = 3,
    Plaster = 4,
    Cloth = 5,
    Glow = 6,
    Rings = 7,
    /// Polished metal: a sharp sun highlight (gold, copper).
    Metal = 8,
    /// A ruin's glowing seam or crystal: emissive, unlit, and kept through the walk's haze.
    /// Past the walk's ink (11), which only its hulls carry.
    Rune = 12,
    /// Weathered basalt on the highland watchtower. Its broken edges catch the light.
    Basalt = 13,
    /// A chipped basalt face carries the distance to its edge in uv.x.
    ChippedBasalt = 14,
    Gravel = 15,
    /// Basalt on the inside of a mineral channel, shaded by its walls.
    VeinBank = 16,
    GrassBlade = 17,
    Megalith = 18,
    RingMeadow = 19,
    MossyMegalith = 20,
    /// Broad cleavage planes on the watchtower and the worn edge of a freshly broken one.
    HewnBasalt = 21,
    HewnBasaltRim = 22,
    /// The leathery yellow-green leaves at the watchtower's foot.
    MatteLeaf = 23,
    Interior = 24,
    /// Dug earth: spade-cut terraces and grit.
    Loam = 25,
}

impl Mat {
    pub fn rgb(self) -> [u8; 3] {
        use Mat::*;
        match self {
            Tile => [198, 102, 52],
            TileRidge => [186, 88, 42],
            Slate => [84, 92, 110],
            Moss => [132, 152, 50],
            Limestone => [232, 194, 150],
            Plaster => [250, 216, 172],
            Oak => [148, 88, 42],
            Plank => [192, 122, 60],
            DarkWood => [82, 50, 30],
            Clay => [238, 196, 146],
            Iron => [64, 62, 66],
            Steel => [178, 182, 190],
            Soil => [96, 64, 42],
            Subsoil => [118, 70, 47],
            Lamp => [255, 208, 120],
            Sack => [222, 186, 134],
            Wicker => [204, 146, 64],
            Bread => [186, 124, 74],
            Ember => [255, 150, 40],
            Flame => [224, 78, 22],
            Blaze => [255, 212, 64],
            HotBread => [212, 118, 48],
            Void => [40, 26, 20],
            Interior => [108, 61, 33],
            Endgrain => [226, 170, 104],
            Bark => [110, 68, 38],
            Water => [64, 118, 140],
            Leaf => [150, 192, 58],
            Pine => [62, 124, 72],
            Ochre => [226, 168, 58],
            Rock => [180, 172, 158],
            RustRock => [178, 128, 104],
            CoalRock => [88, 84, 86],
            Coal => [52, 50, 56],
            Ore => [184, 98, 64],
            Gold => [250, 196, 52],
            Copper => [214, 120, 58],
            Hay => [234, 196, 92],
            Pig => [240, 168, 156],
            Donkey => [146, 126, 112],
            DonkeyPale => [218, 206, 190],
            Meat => [184, 70, 58],
            Bone => [238, 222, 192],
            Fish => [156, 172, 184],
            Red => [196, 54, 44],
            Mud => [122, 86, 58],
            Banner => [44, 92, 196],
            Thatch => [186, 140, 76],
            Ashlar => [226, 220, 206],
            Foliage => [150, 176, 46],
            Trunk => [188, 110, 50],
            Shoot => [118, 184, 68],
            Wheat => [244, 160, 24],
            Granite => [134, 138, 140],
            Skin => [250, 174, 112],
            Hair => [106, 60, 32],
            Breeches => [168, 120, 80],
            Deer => [176, 104, 56],
            Basalt => [122, 103, 89],
            Gravel => [158, 124, 92],
            Megalith | MossyMegalith => [178, 154, 127],
            RingMeadow => [156, 153, 71],
            Sandstone => [214, 182, 148],
            Brownstone => [156, 125, 94],
            Lichen => [214, 192, 70],
            Driftwood => [168, 136, 104],
            OldCopper => [150, 86, 62],
            RuneCyan => [92, 238, 226],
            RuneAmber => [200, 84, 30],
            RuneViolet => [128, 100, 255],
            RuneCrimson => [150, 26, 38],
        }
    }

    fn grain(self) -> Grain {
        use Mat::*;
        match self {
            Tile | TileRidge | Slate | Moss | Ochre => Grain::Tile,
            Limestone | Ashlar | Clay | Soil | Rock | RustRock | CoalRock | Coal | Ore | Mud
            | Granite | Sandstone | OldCopper => Grain::Stone,
            Megalith => Grain::Megalith,
            MossyMegalith => Grain::MossyMegalith,
            RingMeadow => Grain::RingMeadow,
            Basalt => Grain::HewnBasalt,
            Brownstone => Grain::Basalt,
            Gravel => Grain::Gravel,
            Subsoil => Grain::Loam,
            // Flat marks on the stone: no grain, and so no ink of their own round them.
            Lichen => Grain::Plain,
            RuneCyan | RuneAmber | RuneViolet | RuneCrimson => Grain::Rune,
            Plaster => Grain::Plaster,
            Interior => Grain::Interior,
            Oak | Trunk | Plank | DarkWood | Bark | Wicker | Thatch | Driftwood => Grain::Wood,
            Sack | Hay | Red | Banner => Grain::Cloth,
            Ember | Flame | Blaze | HotBread | Lamp => Grain::Glow,
            Endgrain => Grain::Rings,
            Gold | Copper => Grain::Metal,
            Iron | Steel | Bread | Void | Water | Leaf | Foliage | Shoot | Wheat | Pine | Pig
            | Donkey | DonkeyPale | Meat | Bone | Fish | Skin | Hair | Breeches | Deer => {
                Grain::Plain
            }
        }
    }
}

/// First vertex of each quad along a strip of round stone, in winding order. The walk blends its
/// light along the strip, and from the last quad to the first only where it is closed.
#[derive(Clone)]
pub(crate) struct LightCourse {
    pub closed: bool,
    pub faces: Vec<usize>,
}

/// Geometry in model space with its material per vertex. Pure data, so models can be checked in
/// tests without a GPU.
#[derive(Default)]
pub struct Geo {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub(crate) light_courses: Vec<LightCourse>,
    /// First joint vertex and the two face corners lighting that joint and bevel.
    pub(crate) light_bevels: Vec<(usize, [usize; 2])>,
    /// First vertex of each flat quad that shares its light with those beside it in its plane,
    /// and of each squared block, whose bevels take the light of its faces.
    pub(crate) light_faces: Vec<usize>,
    pub(crate) light_blocks: Vec<usize>,
    /// The part the next faces belong to. Ink lines are drawn where parts meet (a stone and the
    /// next, a tile and the row below), never across one part; stored in the vertex alpha.
    part: u32,
    /// While above zero, [`Geo::next_part`] keeps the current part (see [`Geo::one_part`]).
    hold: u32,
    /// The openings left in walls and the wall dressing laid round them, so a test can check
    /// that no stone, quoin or beam reaches into a door, window or furnace mouth.
    pub walls: Vec<WallMark>,
    /// One place for a resident, even if the room has several windows.
    pub station: Option<kit::Station>,
    /// Nesting depth inside [`Geo::roof_top`]; vertices added while > 0 are roof-top ornaments
    /// (cupolas, banner poles, chimneys, finials) exempt from the roof height cap.
    #[cfg(test)]
    roof_top_depth: u32,
    /// Highest z of the building's main mass (walls and roof, excluding [`Geo::roof_top`]).
    #[cfg(test)]
    roof_max_z: f32,
}

/// A rectangle on a wall's face (`o`, `u` as in [`kit::Frame`]): an opening, or a piece of the
/// wall's dressing (`what` names it).
/// Only the tests read it back.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct WallMark {
    pub o: Vec3,
    pub u: Vec3,
    pub us: (f32, f32),
    pub zs: (f32, f32),
    pub hole: bool,
    pub what: &'static str,
}

/// The only kinds to bake (`--lineup --kinds ...`), so a close look at one model doesn't wait for
/// all of them. Empty or unset: every model.
pub static ONLY_KINDS: std::sync::OnceLock<Vec<sim::BuildingKind>> = std::sync::OnceLock::new();

/// Set in a lineup: `true` for the nature lineup (`--lineup --nature`), which bakes only the
/// trees, stone heaps and fields, `false` for the buildings lineup, which bakes no nature. Unset
/// in the game: everything bakes.
pub static NATURE_LINEUP: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// Bake every part in its own flat colour instead of lit materials (`--debug-parts`,
/// `?lineup&debug-parts`): pieces poking into openings, slivers and overlaps stand out.
pub static DEBUG_PARTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl Geo {
    /// Starts a new part (every kit primitive starts one), unless inside [`Geo::one_part`].
    pub fn next_part(&mut self) {
        if self.hold == 0 {
            self.part += 1;
        }
    }

    /// Builds everything `f` adds as one part: no ink lines between its pieces (a plaster wall
    /// split round its openings, the steps of a gable triangle).
    /// Logs a rectangle on wall `f` (see [`Geo::walls`]).
    pub fn mark(
        &mut self,
        f: &kit::Frame,
        us: (f32, f32),
        zs: (f32, f32),
        hole: bool,
        what: &'static str,
    ) {
        self.walls.push(WallMark {
            o: f.o,
            u: f.u,
            us,
            zs,
            hole,
            what,
        });
    }

    pub fn one_part(&mut self, f: impl FnOnce(&mut Geo)) {
        self.next_part();
        self.hold += 1;
        f(self);
        self.hold -= 1;
    }

    /// Marks everything `f` adds as a roof-top feature (cupola, banner pole, chimney, finial).
    /// Zero runtime cost; under `#[cfg(test)]`, these vertices are excluded from the roof height
    /// limit and checked only against the looser total-height ceiling.
    pub fn roof_top<R>(&mut self, f: impl FnOnce(&mut Geo) -> R) -> R {
        #[cfg(test)]
        {
            self.roof_top_depth += 1;
            let out = f(self);
            self.roof_top_depth -= 1;
            out
        }
        #[cfg(not(test))]
        {
            f(self)
        }
    }

    /// Everything `f` adds, drawn `scale` as big round `pivot`. Parts of a fixed size come out
    /// smaller, so `f` lays more of them over a plan enlarged to make up for it.
    pub fn finer<R>(&mut self, pivot: Vec3, scale: f32, f: impl FnOnce(&mut Geo) -> R) -> R {
        let first = self.vertices.len();
        #[cfg(test)]
        let roof = std::mem::replace(&mut self.roof_max_z, f32::MIN);
        let out = f(self);
        for v in &mut self.vertices[first..] {
            v.position = pivot + (v.position - pivot) * scale;
        }
        #[cfg(test)]
        {
            self.roof_max_z = roof.max(pivot.z + (self.roof_max_z - pivot.z) * scale);
        }
        out
    }

    /// A flat polygon (3 or 4 corners, counter-clockwise seen from outside) with a given normal.
    /// `uv` are grain coordinates in model units (wood grain runs along u).
    pub fn face(&mut self, mat: Mat, shade: f32, n: Vec3, points: &[Vec3], uv: &[Vec2]) {
        let normals = vec![n; points.len()];
        self.smooth(mat, shade, &normals, points, uv);
    }

    /// A polygon with a normal per corner (curved surfaces: barrels, the oven dome).
    pub fn smooth(&mut self, mat: Mat, shade: f32, normals: &[Vec3], points: &[Vec3], uv: &[Vec2]) {
        let [r, g, b] = mat
            .rgb()
            .map(|c| (c as f32 * shade).clamp(0.0, 255.0) as u8);
        let base = self.vertices.len() as u32;
        for ((p, t), n) in points.iter().zip(uv).zip(normals) {
            #[cfg(test)]
            if self.roof_top_depth == 0 {
                self.roof_max_z = self.roof_max_z.max(p.z);
            }
            self.vertices.push(Vertex {
                position: *p,
                uv: *t,
                color: [r, g, b, (self.part % 255 + 1) as u8],
                normal: n.normalize_or_zero().extend(mat.grain() as u8 as f32),
            });
        }
        for k in 1..points.len() as u32 - 1 {
            self.indices.extend([base, base + k, base + k + 1]);
        }
    }

    /// Lowest and highest corner of everything so far.
    #[cfg(test)]
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.vertices.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(lo, hi), v| (lo.min(v.position), hi.max(v.position)),
        )
    }

    /// Highest z reached by the building's main mass (walls and roof, excluding [`Geo::roof_top`]).
    #[cfg(test)]
    pub fn roof_max_z(&self) -> f32 {
        self.roof_max_z
    }

    /// Split into meshes that fit one macroquad draw call (by default at most 10 000 vertices
    /// and 5 000 indices; larger meshes are silently clamped).
    pub(super) fn meshes(&self) -> Vec<Mesh> {
        const MAX_VERTICES: usize = 9_990;
        const MAX_INDICES: usize = 4_998;
        let mut out = Vec::new();
        let mut map = std::collections::HashMap::new();
        let mut mesh = Mesh {
            vertices: Vec::new(),
            indices: Vec::new(),
            texture: None,
        };
        for tri in self.indices.chunks(3) {
            if mesh.vertices.len() + 3 > MAX_VERTICES || mesh.indices.len() + 3 > MAX_INDICES {
                out.push(std::mem::replace(
                    &mut mesh,
                    Mesh {
                        vertices: Vec::new(),
                        indices: Vec::new(),
                        texture: None,
                    },
                ));
                map.clear();
            }
            for &i in tri {
                let k = *map.entry(i).or_insert_with(|| {
                    mesh.vertices.push(self.vertices[i as usize]);
                    mesh.vertices.len() as u16 - 1
                });
                mesh.indices.push(k);
            }
        }
        out.push(mesh);
        out
    }
}

/// Every building drawn from a live model, in the order they were made.
pub fn models(hq_size: sim::Size) -> Vec<(sim::BuildingKind, Model)> {
    use sim::BuildingKind::*;
    [
        Bakery,
        Forester,
        Woodcutter,
        Sawmill,
        Toolmaker,
        Storehouse,
        Quarry,
        Fisher,
        Hunter,
        Well,
        Farm,
        PigFarm,
        Slaughterhouse,
        Brewery,
        DonkeyBreeder,
        CoalMine,
        IronMine,
        GoldMine,
        GraniteMine,
        IronSmelter,
        Armory,
        Mint,
        Headquarters,
        WorksOffice,
        DigSite,
    ]
    .into_iter()
    .filter_map(|k| model(k, hq_size).map(|m| (k, m)))
    .collect()
}

/// The mill is drawn live in both views and skips the map bake (and `foot_greenery`). Each baked
/// model except the mines and digs comes with grass tucked round its foot ([`kit::foot_greenery`]).
pub fn model(kind: sim::BuildingKind, hq_size: sim::Size) -> Option<Model> {
    let mut m = bare_model(kind, hq_size)?;
    let seed = 0x6EA5 ^ (kind as u64).wrapping_mul(0x9E37);
    let size = if kind == sim::BuildingKind::Headquarters {
        hq_size
    } else {
        kind.size()
    };
    let half = footprint_half(size);
    if size == sim::Size::Castle {
        enlarge_hq(&mut m);
    }
    // No grass on bare mountain rock. A dig plants its own, clear of the freshly cut earth.
    if kind.size() == sim::Size::Mine || kind == sim::BuildingKind::DigSite {
        return Some(m);
    }
    let scale = if size == sim::Size::Castle {
        HQ_SCALE
    } else {
        1.0
    };
    let spots = kit::foot_greenery(&m.geo, seed, half, scale);
    for g in std::iter::once(&mut m.geo).chain(m.poses.iter_mut()) {
        kit::plant_greenery(g, &spots, seed, half);
    }
    Some(m)
}

fn bare_model(kind: sim::BuildingKind, hq_size: sim::Size) -> Option<Model> {
    use sim::BuildingKind::*;
    Some(match kind {
        Bakery => bakery::model(),
        Forester => forester::model(),
        Woodcutter => woodcutter::model(),
        Sawmill => sawmill::model(),
        Toolmaker => toolmaker::model(),
        Storehouse => storehouse::model(),
        Quarry => quarry::model(),
        Fisher => fisher::model(),
        Hunter => hunter::model(),
        Well => well::model(),
        Farm => farm::model(),
        PigFarm => pigfarm::model(),
        Slaughterhouse => slaughterhouse::model(),
        Brewery => brewery::model(),
        DonkeyBreeder => donkeys::model(),
        CoalMine => mine::model(mine::Deposit::Coal),
        IronMine => mine::model(mine::Deposit::Iron),
        GoldMine => mine::model(mine::Deposit::Gold),
        GraniteMine => mine::model(mine::Deposit::Granite),
        IronSmelter => smelter::model(),
        Armory => armory::model(),
        Mint => mint::model(),
        Headquarters => castle::model(hq_size == sim::Size::Castle),
        WorksOffice => works_office::model(),
        DigSite => dig::model(),
        Mill => return None,
    })
}

/// A fenced pen the game keeps animals in (a pig farm's pigs, a breeder's donkeys), in scene
/// coordinates. Not baked: the game draws the animals walking about.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pen {
    /// The open ground inside the fence (x, y).
    pub lo: [f32; 2],
    pub hi: [f32; 2],
    /// A gap in the fence where animals leave for the flag, if they leave from this pen.
    pub gate: Option<[f32; 2]>,
}

/// What a building gives off while it works. Not baked: the game draws these over the sprite.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Emit {
    /// Grey wood smoke rising from a chimney or flue.
    Smoke,
    /// Thick dark smoke (a furnace).
    Soot,
    /// White steam that thins out quickly (a brewing kettle).
    Steam,
    /// Short-lived bright sparks thrown up and falling (a forge, a grindstone, a furnace top).
    Sparks,
    /// A flickering glow over a fire.
    Glow,
    /// Pale dust or chips puffing low (a saw).
    Dust,
}

/// A building model: its geometry, where it gives off smoke or glow while it works, and the
/// part that turns while it works (the sawmill's blade), if any.
#[derive(Default)]
pub struct Model {
    pub geo: Geo,
    pub emitters: Vec<(Emit, Vec3)>,
    pub spin: Option<Spin>,
    /// A warm lamp inside the building (position, strength about 1): it lights the faces turned
    /// towards it, without shadows, so keep it inside walls (a lantern in an open bay).
    pub lamp: Option<(Vec3, f32)>,
    /// Pens the game's live animals walk in (see `herds`), in model units on the ground: the
    /// bake hands them to the sprite with the ground map that places them.
    pub pens: Vec<Pen>,
    /// Other poses of the whole model (an animal's walk), baked as frames with the shadow and
    /// occlusion of `geo` (see [`Baked::pose`]).
    pub poses: Vec<Geo>,
    /// Made of parts a pixel or two thin (blades and stalks of grain): inked lightly, so the
    /// contour and the lines between parts don't swallow their colour.
    pub fine: bool,
    /// The game draws its shadow from the sprite's silhouette, as it does a painting's (trees,
    /// stones and fields), so the bake makes no ground shadow.
    pub silhouette_shadow: bool,
}

/// Vertices of a model that turn about `axis` through `centre` while the building works. The
/// part looks the same again after `cycle` radians (one tooth of a saw blade), so the bake
/// renders [`SPIN_FRAMES`] frames across one cycle and the game picks one by angle.
pub struct Spin {
    pub vertices: std::ops::Range<usize>,
    pub centre: Vec3,
    pub axis: Vec3,
    pub cycle: f32,
}

/// Frames baked across one [`Spin::cycle`].
pub const SPIN_FRAMES: usize = 4;

impl Geo {
    /// A copy with the vertices in `spin` turned by `angle` radians (right-handed about its axis).
    pub(crate) fn turned(&self, spin: &Spin, angle: f32) -> Geo {
        let q = Quat::from_axis_angle(spin.axis.normalize(), angle);
        let mut vertices = self.vertices.clone();
        for v in &mut vertices[spin.vertices.clone()] {
            v.position = spin.centre + q * (v.position - spin.centre);
            let n = q * v.normal.truncate();
            v.normal = n.extend(v.normal.w);
        }
        Geo {
            vertices,
            indices: self.indices.clone(),
            light_courses: self.light_courses.clone(),
            light_bevels: self.light_bevels.clone(),
            light_faces: self.light_faces.clone(),
            light_blocks: self.light_blocks.clone(),
            part: self.part,
            hold: 0,
            walls: self.walls.clone(),
            station: self.station,
            #[cfg(test)]
            roof_top_depth: 0,
            #[cfg(test)]
            roof_max_z: self.roof_max_z,
        }
    }
}

pub const HQ_SCALE: f32 = 1.8;

/// The castle is static apart from chimney smoke. Scale it before
/// planting the grass so its blades keep the same size as elsewhere.
fn enlarge_hq(model: &mut Model) {
    for v in &mut model.geo.vertices {
        v.position *= HQ_SCALE;
    }
    if let Some(station) = &mut model.geo.station {
        // The station anchors the feet. Move the eyes with the window while
        // keeping the resident's height and outward direction unchanged.
        let eyes = Vec3::Z * crate::walk::EYE;
        station.at = (station.at + eyes) * HQ_SCALE - eyes;
    }
    for wall in &mut model.geo.walls {
        wall.o *= HQ_SCALE;
        wall.us = (wall.us.0 * HQ_SCALE, wall.us.1 * HQ_SCALE);
        wall.zs = (wall.zs.0 * HQ_SCALE, wall.zs.1 * HQ_SCALE);
    }
    for (_, at) in &mut model.emitters {
        *at *= HQ_SCALE;
    }
    #[cfg(test)]
    {
        model.geo.roof_max_z *= HQ_SCALE;
    }
}

/// Half the side of a building's square footprint in model units: the diamond on screen is as
/// wide as the painted sprites of that size (`art::world_width`).
pub fn footprint_half(size: sim::Size) -> f32 {
    crate::art::world_width(size) / UNIT / (2.0 * std::f32::consts::SQRT_2)
}

/// A baked model: the sprite the game draws, its frames while working (if part of it turns),
/// and its ground shadow (a white mask and where it lies, in world pixels from the node; none
/// for a model with [`Model::silhouette_shadow`]).
pub struct Baked {
    pub sprite: crate::art::Sprite,
    /// How far the model's top stands above its node on screen (see [`top`]).
    pub top: f32,
    frames: Vec<crate::art::Sprite>,
    cycle: f32,
    shadow: Option<crate::sunlight::Shade>,
}

impl Baked {
    /// The sprite with its turning part at `angle` (the plain sprite if nothing turns).
    pub fn frame(&self, angle: f32) -> &crate::art::Sprite {
        if self.frames.is_empty() {
            return &self.sprite;
        }
        let n = self.frames.len();
        let f = (angle.rem_euclid(self.cycle) / self.cycle * n as f32) as usize;
        &self.frames[f.min(n - 1)]
    }

    /// Pose `i` of a model baked with [`Model::poses`] (the plain sprite if it has none).
    pub fn pose(&self, i: usize) -> &crate::art::Sprite {
        self.frames.get(i).unwrap_or(&self.sprite)
    }

    pub fn shadow(&self, node: Vec2, zoom: f32, material: &Material) {
        if let Some(shade) = &self.shadow {
            shade.map(node, zoom, material);
        }
    }
}

/// How far the top of `geo` stands above its node on screen, in world pixels at zoom 1: how
/// tall the model is drawn, without the margin round its sprite.
pub fn top(geo: &Geo) -> f32 {
    let view = Mat4::look_at_rh(VIEW.normalize() * 100.0, Vec3::ZERO, Vec3::Z);
    let node = view.transform_point3(Vec3::ZERO).y;
    geo.vertices
        .iter()
        .map(|v| view.transform_point3(v.position).y - node)
        .fold(0.0, f32::max)
        * UNIT
}

/// The model flattened onto the ground along the sun offset, at `node` and `zoom`.
pub(super) fn shadow_matrix(node: Vec2, zoom: f32, offset: Vec2) -> Mat4 {
    use std::f32::consts::FRAC_1_SQRT_2;

    let k = UNIT * zoom;
    let x = vec2(-1.0, 0.5) * FRAC_1_SQRT_2 * k;
    let y = vec2(1.0, 0.5) * FRAC_1_SQRT_2 * k;
    let h = offset * (0.866_025_4 * k);
    Mat4::from_cols(
        x.extend(0.0).extend(0.0),
        y.extend(0.0).extend(0.0),
        h.extend(0.0).extend(0.0),
        node.extend(0.0).extend(1.0),
    )
}

struct View {
    matrix: Mat4,
    pass: RenderPass,
    depth: bool,
    viewport: Option<(i32, i32, i32, i32)>,
}

impl Camera for View {
    fn matrix(&self) -> Mat4 {
        self.matrix
    }
    fn depth_enabled(&self) -> bool {
        self.depth
    }
    fn render_pass(&self) -> Option<RenderPass> {
        Some(self.pass.clone())
    }
    fn viewport(&self) -> Option<(i32, i32, i32, i32)> {
        self.viewport
    }
}

/// An orthographic view along `towards` (pointing from the model to the eye) that fits `geo`,
/// with `margin` units around it. Returns the matrix and the view's width, height and depth in
/// units.
fn fit(geo: &Geo, towards: Vec3, margin: f32) -> (Mat4, Vec3) {
    let up = if towards.z.abs() > 0.99 {
        Vec3::Y
    } else {
        Vec3::Z
    };
    let view = Mat4::look_at_rh(towards.normalize() * 100.0, Vec3::ZERO, up);
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for v in &geo.vertices {
        let p = view.transform_point3(v.position);
        lo = lo.min(p);
        hi = hi.max(p);
    }
    lo -= Vec3::splat(margin);
    hi += Vec3::splat(margin);
    let proj = Mat4::orthographic_rh_gl(lo.x, hi.x, lo.y, hi.y, -hi.z, -lo.z);
    (proj * view, hi - lo)
}

/// Sky directions for ambient occlusion: a spiral over the upper hemisphere, denser towards the
/// horizon less (cosine weighted), so open roofs come out light and the foot of a wall, the
/// gaps between tiles and the underside of an eave dark.
const AO_DIRS: usize = 24;
const AO_COLS: usize = 6;
const AO_TILE: usize = 640;

/// The sky directions the bake's occlusion looks along (the walk traces the same ones).
pub(crate) fn sky_directions() -> Vec<Vec3> {
    let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    (0..AO_DIRS)
        .map(|i| {
            // Cosine-weighted: z = sqrt(1 - t), so more samples near the zenith.
            let t = (i as f32 + 0.5) / AO_DIRS as f32;
            let z = (1.0 - t * 0.97).sqrt();
            let r = (1.0 - z * z).sqrt();
            let a = i as f32 * golden;
            vec3(r * a.cos(), r * a.sin(), z)
        })
        .collect()
}

/// A render target the bake can draw into with depth testing. Always multisampled: in WebGL a
/// single-sampled target with a depth attachment stays empty (nothing, not even a clear, reaches
/// it), while multisampled ones use renderbuffers and work. Resolving averages neighbouring
/// samples, which is harmless here: the depth codes are linear in their bytes, and an averaged
/// part id at an edge only marks the edge.
fn target(w: usize, h: usize) -> RenderTarget {
    let rt = render_target_ex(
        w as u32,
        h as u32,
        RenderTargetParams {
            depth: true,
            sample_count: 4,
        },
    );
    rt.texture.set_filter(FilterMode::Nearest);
    rt
}

/// Draws `meshes` with `material` through `matrix` into the bottom-left `size` pixels of `rt`,
/// after clearing it to `clear`.
fn render(
    rt: &RenderTarget,
    size: (usize, usize),
    matrix: Mat4,
    clear: Color,
    material: &Material,
    meshes: &[Mesh],
) {
    let viewport = Some((0, 0, size.0 as i32, size.1 as i32));
    set_camera(&View {
        matrix,
        pass: rt.render_pass.clone(),
        depth: true,
        viewport,
    });
    clear_background(clear);
    gl_use_material(material);
    for mesh in meshes {
        draw_mesh(mesh);
    }
    gl_use_default_material();
}

/// The bottom-left `w` × `h` pixels of `rt` (rows bottom-up), once everything queued is drawn.
fn read(rt: &RenderTarget, w: usize, h: usize) -> Vec<u8> {
    unsafe { get_internal_gl().flush() };
    let all = rt.texture.get_texture_data();
    let stride = all.width as usize * 4;
    (0..h)
        .flat_map(|y| &all.bytes[y * stride..y * stride + w * 4])
        .copied()
        .collect()
}

/// Depth along `views[range]` into `atlas`, one [`AO_TILE`] square each, [`AO_COLS`] wide
/// (depth packed into red and green), clearing the atlas first when the range starts at 0. Each
/// view renders into `scratch` and is copied across.
fn depth_atlas(
    atlas: &RenderTarget,
    scratch: &RenderTarget,
    meshes: &[Mesh],
    views: &[Mat4],
    range: std::ops::Range<usize>,
    depth: &Material,
) {
    let (w, h) = (atlas.texture.width(), atlas.texture.height());
    let flat = Mat4::orthographic_rh_gl(0.0, w, 0.0, h, -1.0, 1.0);
    let onto_atlas = || {
        set_camera(&View {
            matrix: flat,
            pass: atlas.render_pass.clone(),
            depth: false,
            viewport: None,
        })
    };
    onto_atlas();
    if range.start == 0 {
        clear_background(WHITE);
    }
    let tile = AO_TILE as f32;
    for i in range {
        render(scratch, (AO_TILE, AO_TILE), views[i], WHITE, depth, meshes);
        onto_atlas();
        let (x, y) = ((i % AO_COLS) as f32 * tile, (i / AO_COLS) as f32 * tile);
        draw_texture_ex(
            &scratch.texture,
            x,
            y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(tile, tile)),
                ..Default::default()
            },
        );
    }
    // Draw the last copy before the scratch tile is used again.
    onto_atlas();
}

/// The size of the final image of a model seen through a view of `extent` units.
fn image_size(extent: Vec3) -> (usize, usize) {
    let px = UNIT * BAKE;
    (
        (extent.x * px).ceil() as usize,
        (extent.y * px).ceil() as usize,
    )
}

/// The shared bake rig: targets and shaders made once, so baking many models holds no more GPU
/// memory than baking the largest. Its bakes render every model as a sprite whose anchor is the
/// node. Must run with a GL context (inside the game loop or before the first frame). Keep one while baking a few models a frame (see
/// `art::IllustratedArt::advance`).
pub struct Baker {
    depth: Material,
    parts: Material,
    lit: Material,
    shadow_rt: RenderTarget,
    ao_rt: RenderTarget,
    scratch: RenderTarget,
    sky: Vec<Vec3>,
    /// One pair of pose targets big enough for every model it was made for; each renders into
    /// its corner.
    rt: RenderTarget,
    parts_rt: RenderTarget,
    room: (usize, usize),
}

const SHADOW_SIZE: usize = 1536;

impl Baker {
    /// A rig whose pose targets fit the largest of `models`.
    pub fn new<'a>(models: impl IntoIterator<Item = &'a Model>) -> Self {
        let pipeline = PipelineParams {
            depth_test: Comparison::LessOrEqual,
            depth_write: true,
            ..Default::default()
        };
        let shader = |vertex, fragment, uniforms, textures| {
            let params = MaterialParams {
                pipeline_params: pipeline,
                uniforms,
                textures,
            };
            load_material(ShaderSource::Glsl { vertex, fragment }, params).expect("live3d shader")
        };
        let depth = shader(
            shaders::DEPTH_VERTEX,
            shaders::DEPTH_FRAGMENT,
            vec![],
            vec![],
        );
        let parts = shader(
            shaders::PARTS_VERTEX,
            shaders::PARTS_FRAGMENT,
            vec![],
            vec![],
        );
        let lit = shader(
            shaders::LIT_VERTEX,
            shaders::LIT_FRAGMENT,
            vec![
                UniformDesc::new("Sun", UniformType::Float3),
                UniformDesc::new("SunMatrix", UniformType::Mat4),
                UniformDesc::new("ShadowTexel", UniformType::Float1),
                UniformDesc::new("AoColumns", UniformType::Float4).array(AO_DIRS * 4),
                UniformDesc::new("AoDir", UniformType::Float3).array(AO_DIRS),
                UniformDesc::new("AoGrid", UniformType::Float2),
                UniformDesc::new("Lamp", UniformType::Float4),
                UniformDesc::new("DebugParts", UniformType::Float1),
            ],
            vec!["ShadowMap".to_string(), "AoMap".to_string()],
        );
        let shadow_rt = target(SHADOW_SIZE, SHADOW_SIZE);
        let ao_rows = AO_DIRS.div_ceil(AO_COLS);
        let ao_rt = render_target_ex(
            (AO_COLS * AO_TILE) as u32,
            (ao_rows * AO_TILE) as u32,
            RenderTargetParams {
                depth: false,
                sample_count: 1,
            },
        );
        ao_rt.texture.set_filter(FilterMode::Nearest);
        let scratch = target(AO_TILE, AO_TILE);
        let sky = sky_directions();
        lit.set_uniform("Sun", SUN.normalize());
        lit.set_uniform("ShadowTexel", 1.0 / SHADOW_SIZE as f32);
        lit.set_uniform_array("AoDir", &sky);
        lit.set_uniform("AoGrid", vec2(AO_COLS as f32, ao_rows as f32));
        lit.set_texture("ShadowMap", shadow_rt.texture.clone());
        lit.set_texture("AoMap", ao_rt.texture.clone());
        lit.set_uniform(
            "DebugParts",
            if DEBUG_PARTS.load(std::sync::atomic::Ordering::Relaxed) {
                1.0f32
            } else {
                0.0
            },
        );

        let room = Baker::room(models);
        let rt = target(room.0 * SUPERSAMPLE, room.1 * SUPERSAMPLE);
        let parts_rt = target(room.0 * SUPERSAMPLE, room.1 * SUPERSAMPLE);
        Baker {
            depth,
            parts,
            lit,
            shadow_rt,
            ao_rt,
            scratch,
            sky,
            rt,
            parts_rt,
            room,
        }
    }

    /// The image size (before supersampling) that fits the largest of `models`.
    pub fn room<'a>(models: impl IntoIterator<Item = &'a Model>) -> (usize, usize) {
        models
            .into_iter()
            .map(|m| image_size(fit(&m.geo, VIEW, 1.5).1))
            .fold((1, 1), |(a, b), (w, h)| (a.max(w), b.max(h)))
    }

    /// Fits the pose targets to `room` (from [`Baker::room`]), keeping the rest of the rig: one
    /// rig can bake the big buildings and then the small trees and animals, which would be slow
    /// to read back from building-sized targets.
    pub fn resize(&mut self, room: (usize, usize)) {
        if room != self.room {
            self.rt = target(room.0 * SUPERSAMPLE, room.1 * SUPERSAMPLE);
            self.parts_rt = target(room.0 * SUPERSAMPLE, room.1 * SUPERSAMPLE);
            self.room = room;
        }
    }

    /// Starts baking `model`, which must be one of those the rig was made for (or no larger),
    /// a step at a time (see [`Baker::step`]). The rig holds one model's
    /// shadow and occlusion maps, so finish a job before starting the next.
    pub fn start(&self, model: Model) -> BakeJob {
        let (matrix, extent) = fit(&model.geo, VIEW, 1.5);
        let (w, h) = image_size(extent);
        assert!(
            w <= self.room.0 && h <= self.room.1,
            "a model larger than its bake rig was made for"
        );
        let meshes = model.geo.meshes();
        BakeJob {
            model,
            meshes,
            matrix,
            extent,
            ao_views: Vec::new(),
            step: 0,
            sprite: None,
            frames: Vec::new(),
        }
    }

    /// Does the next step of `job`, short enough to share a frame with the game: the depth
    /// from the sun, a few of the sky directions, one pose, or the ground shadow. Returns the
    /// baked model after the last.
    pub fn step(&self, job: &mut BakeJob) -> Option<Baked> {
        const AO_STEP: usize = 3;
        let ao_steps = AO_DIRS.div_ceil(AO_STEP);
        let poses = match &job.model.spin {
            Some(_) => SPIN_FRAMES,
            None => job.model.poses.len(),
        };
        let s = job.step;
        job.step += 1;
        if s == 0 {
            // Depth seen from the sun, and the views from every sky direction (for occlusion).
            let (sun_matrix, _) = fit(&job.model.geo, SUN, 1.0);
            push_camera_state();
            render(
                &self.shadow_rt,
                (SHADOW_SIZE, SHADOW_SIZE),
                sun_matrix,
                WHITE,
                &self.depth,
                &job.meshes,
            );
            pop_camera_state();
            job.ao_views = self
                .sky
                .iter()
                .map(|&d| fit(&job.model.geo, d, 1.0).0)
                .collect();
            self.lit.set_uniform("SunMatrix", sun_matrix);
            // As columns: on the web miniquad uploads only the first matrix of a mat4 array.
            let columns: Vec<Vec4> = job
                .ao_views
                .iter()
                .flat_map(|m| [m.x_axis, m.y_axis, m.z_axis, m.w_axis])
                .collect();
            self.lit.set_uniform_array("AoColumns", &columns);
            self.lit.set_uniform(
                "Lamp",
                job.model.lamp.map_or(Vec4::ZERO, |(p, k)| p.extend(k)),
            );
        } else if s <= ao_steps {
            let from = (s - 1) * AO_STEP;
            push_camera_state();
            depth_atlas(
                &self.ao_rt,
                &self.scratch,
                &job.meshes,
                &job.ao_views,
                from..(from + AO_STEP).min(AO_DIRS),
                &self.depth,
            );
            pop_camera_state();
        } else if s == ao_steps + 1 {
            job.sprite = Some(self.shoot(job, &job.meshes));
        } else if s <= ao_steps + 1 + poses {
            // A turning part keeps the shadow and occlusion of the first pose (a spinning blade
            // hardly changes either).
            let f = s - ao_steps - 2;
            let meshes = match &job.model.spin {
                Some(spin) => job
                    .model
                    .geo
                    .turned(spin, spin.cycle * f as f32 / SPIN_FRAMES as f32)
                    .meshes(),
                None => job.model.poses[f].meshes(),
            };
            let frame = self.shoot(job, &meshes);
            job.frames.push(frame);
        } else {
            let shadow =
                (!job.model.silhouette_shadow).then(|| crate::sunlight::Shade::new(&job.model.geo));
            let cycle = job.model.spin.as_ref().map_or(1.0, |spin| spin.cycle);
            let sprite = job
                .sprite
                .take()
                .expect("the plain pose is baked before the shadow");
            let top = top(&job.model.geo);
            return Some(Baked {
                sprite,
                top,
                frames: std::mem::take(&mut job.frames),
                cycle,
                shadow,
            });
        }
        None
    }

    /// One pose of `job`'s model: lit by sun and sky in the shared view, then which part every
    /// pixel shows, and how deep, for the ink lines.
    fn shoot(&self, job: &BakeJob, meshes: &[Mesh]) -> crate::art::Sprite {
        let (rt, parts_rt) = (&self.rt, &self.parts_rt);
        let (matrix, extent, model) = (job.matrix, job.extent, &job.model);
        // Where the node and the emitters land, in pixels of the final image.
        let (w, h) = image_size(extent);
        let (sw, sh) = (w * SUPERSAMPLE, h * SUPERSAMPLE);
        let pixel = |p: Vec3| {
            let q = matrix.project_point3(p);
            ((q.x + 1.0) * 0.5 * w as f32, (1.0 - q.y) * 0.5 * h as f32)
        };
        let anchor = pixel(Vec3::ZERO);
        let emitters: Vec<_> = model.emitters.iter().map(|&(k, p)| (k, pixel(p))).collect();
        push_camera_state();
        render(rt, (sw, sh), matrix, BLANK, &self.lit, meshes);
        render(parts_rt, (sw, sh), matrix, BLANK, &self.parts, meshes);
        pop_camera_state();
        let mut image = read(rt, sw, sh);
        let ink_strength = if model.fine { 0.45 } else { 1.0 };
        let ids = read(parts_rt, sw, sh);
        ink(&mut image, &ids, sw, sh, extent.z, ink_strength);
        let mut rgba = downsample(&image, sw, sh, SUPERSAMPLE);
        sharpen(&mut rgba, w, h, 0.45);
        // Leaf cubes keep only a faint contour: the painted crowns are edged by their own dark
        // greens, not by a line.
        let leafy = leaf_mask(&ids, sw, sh, SUPERSAMPLE);
        outline(&mut rgba, w, h, if model.fine { 0.3 } else { 0.7 }, &leafy);
        let size = (w as f32, h as f32);
        // The ground in `herds` units, and the pens in them, for the animals that walk there.
        let u = animals::HERD_UNIT;
        let ground = [pixel(Vec3::ZERO), pixel(Vec3::X * u), pixel(Vec3::Y * u)];
        let pens = model.pens.iter().map(|p| Pen {
            lo: p.lo.map(|c| c / u),
            hi: p.hi.map(|c| c / u),
            gate: p.gate.map(|g| g.map(|c| c / u)),
        });
        let mut sprite = crate::art::Sprite::from_baked(w, h, &rgba, anchor, BAKE)
            .with_emitters(size, emitters)
            .with_ground(size, ground, pens.collect());
        if !model.silhouette_shadow {
            // Recover only opaque material samples from the parts pass. Keep
            // the colour sprite unchanged for menus, placement and lineups.
            let mut surface = vec![0u8; w * h * 4];
            for (i, dst) in surface.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let x = i % w * SUPERSAMPLE;
                let y = sh - 1 - i / w * SUPERSAMPLE;
                let code = ids[(y * sw + x) * 4 + 3];
                if let Some(value) = code.checked_sub(200) {
                    let grain = value / 5;
                    dst[0] = (value % 5) * 63;
                    dst[1] = match grain {
                        2 | 3 => 255,
                        1 | 4 => 110,
                        _ => 0,
                    };
                    dst[2] = if grain == 9 { 255 } else { 0 };
                    dst[3] = if grain == 6 { 0 } else { 255 };
                }
            }
            sprite.surface = Some(crate::art::mip_texture(w as u32, h as u32, &surface, false));
        }
        sprite
    }
}

/// A model part-way through its bake (see [`Baker::start`]).
pub struct BakeJob {
    model: Model,
    meshes: Vec<Mesh>,
    matrix: Mat4,
    extent: Vec3,
    ao_views: Vec<Mat4>,
    step: usize,
    sprite: Option<crate::art::Sprite>,
    frames: Vec<crate::art::Sprite>,
}

/// The warm dark brown of the paintings' line work.
const INK: [f32; 3] = [52.0, 30.0, 20.0];

/// Draws ink lines into the (bottom-up, supersampled) render where one part meets another, from
/// the part ids and depths of `ids` (`depth_range` units deep): a firm line on the far side of
/// an edge where a part stands in front of another (the eave over the wall, a barrel against
/// it), and a light one where parts touch (stone against stone, tile against tile).
/// `strength` scales every line (1 for buildings).
fn ink(image: &mut [u8], ids: &[u8], w: usize, h: usize, depth_range: f32, strength: f32) {
    let at = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        (
            ids[i],
            (ids[i + 1] as f32 + ids[i + 2] as f32 / 255.0) / 255.0 * depth_range,
            ids[i + 3],
        )
    };
    // Gaps under this many units count as touching.
    const TOUCH: f32 = 0.35;
    let mut weight = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let (id, d, a) = at(x, y);
            // Nothing there, or a leaf cube (the painted crowns have no ink between their cubes).
            if a == 0 || a < 200 {
                continue;
            }
            let mut k: f32 = 0.0;
            for dy in -2i32..=2 {
                for dx in -2i32..=2 {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 || (dx == 0 && dy == 0)
                    {
                        continue;
                    }
                    let (nid, nd, na) = at(nx as usize, ny as usize);
                    if na == 0 || nid == id {
                        continue;
                    }
                    let near = dx.abs().max(dy.abs()) == 1;
                    if nd < d - TOUCH {
                        // A part in front of this one: the line runs on this, the far, side.
                        k = k.max(if near { 0.78 } else { 0.5 });
                    } else if near && (d - nd).abs() <= TOUCH {
                        k = k.max(0.42);
                    }
                }
            }
            weight[y * w + x] = k;
        }
    }
    for (i, &k) in weight.iter().enumerate() {
        if k == 0.0 {
            continue;
        }
        let k = k * strength;
        let p = i * 4;
        let a = image[p + 3] as f32 / 255.0;
        for c in 0..3 {
            image[p + c] = (image[p + c] as f32 * (1.0 - k) + INK[c] * a * k) as u8;
        }
    }
}

/// Averages `k`×`k` blocks of a bottom-up, premultiplied render into a top-down image with straight
/// alpha (the target was cleared to transparent black, so edges come out premultiplied).
fn downsample(src: &[u8], sw: usize, sh: usize, k: usize) -> Vec<u8> {
    let (w, h) = (sw / k, sh / k);
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0u32; 4];
            for dy in 0..k {
                for dx in 0..k {
                    // Flip: row 0 of the read-back is the bottom of the image.
                    let sy = sh - 1 - (y * k + dy);
                    let i = (sy * sw + x * k + dx) * 4;
                    for c in 0..4 {
                        acc[c] += src[i + c] as u32;
                    }
                }
            }
            let n = (k * k) as u32;
            let a = acc[3] / n;
            let o = (y * w + x) * 4;
            for c in 0..3 {
                out[o + c] = if a == 0 {
                    0
                } else {
                    (acc[c] * 255 / acc[3].max(1)).min(255) as u8
                };
            }
            out[o + 3] = a as u8;
        }
    }
    out
}

/// An unsharp mask over the opaque pixels, so the averaged-down render keeps crisp painted edges.
fn sharpen(rgba: &mut [u8], w: usize, h: usize, amount: f32) {
    let src = rgba.to_vec();
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            let i = (y * w + x) * 4;
            if src[i + 3] < 250 {
                continue;
            }
            for c in 0..3 {
                let mut sum = 0.0;
                let mut n = 0.0;
                for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let j = (((y as i32 + dy) as usize) * w + (x as i32 + dx) as usize) * 4;
                    if src[j + 3] >= 250 {
                        sum += src[j + c] as f32;
                        n += 1.0;
                    }
                }
                if n == 0.0 {
                    continue;
                }
                let v = src[i + c] as f32;
                rgba[i + c] = (v + amount * (v - sum / n)).clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// Which pixels of the final (top-down) image show a leaf cube, from the part ids of the
/// (bottom-up, supersampled `k` times) render: leaves are marked with a half alpha.
fn leaf_mask(ids: &[u8], sw: usize, sh: usize, k: usize) -> Vec<bool> {
    let (w, h) = (sw / k, sh / k);
    let mut out = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            out[y * w + x] = (0..k * k).any(|j| {
                let sy = sh - 1 - (y * k + j / k);
                let a = ids[(sy * sw + x * k + j % k) * 4 + 3];
                a > 0 && a < 200
            });
        }
    }
    out
}

/// Darkens the outermost pixel ring of the silhouette into a warm brown contour, like the ink
/// line round the painted buildings, `k` (0..1) of the way to the ink (a third of that on the
/// pixels `leafy` marks).
fn outline(rgba: &mut [u8], w: usize, h: usize, k: f32, leafy: &[bool]) {
    let alpha = |x: isize, y: isize| -> u8 {
        if x < 0 || y < 0 || x >= w as isize || y >= h as isize {
            0
        } else {
            rgba[(y as usize * w + x as usize) * 4 + 3]
        }
    };
    let mut edge = Vec::new();
    for y in 0..h as isize {
        for x in 0..w as isize {
            if alpha(x, y) < 40 {
                continue;
            }
            let open = [(-1, 0), (1, 0), (0, -1), (0, 1)]
                .iter()
                .filter(|(dx, dy)| alpha(x + dx, y + dy) < 110)
                .count();
            if open > 0 {
                edge.push((y as usize * w + x as usize) * 4);
            }
        }
    }
    for i in edge {
        let k = if leafy[i / 4] { k * 0.3 } else { k };
        for c in 0..3 {
            rgba[i + c] = (rgba[i + c] as f32 * (1.0 - k) + INK[c] * k) as u8;
        }
    }
}

/// A small deterministic random source, so models come out the same on every machine.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    /// Uniform in 0..1.
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    /// Uniform in lo..hi.
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every building model, including the mill drawn live on the map.
    fn all_models() -> Vec<(sim::BuildingKind, Model)> {
        let mut all = models(sim::Size::Castle);
        // The shared mill skips the map sprite bake.
        all.push((sim::BuildingKind::Mill, mill::model()));
        all
    }

    #[test]
    fn enlarged_hq_moves_the_resident_with_the_window() {
        let before = castle::model(true).geo.station.expect("castle window");
        let castle = model(sim::BuildingKind::Headquarters, sim::Size::Castle).unwrap();
        let after = castle.geo.station.expect("enlarged castle window");
        let eyes = Vec3::Z * crate::walk::EYE;
        assert!((after.at + eyes).abs_diff_eq((before.at + eyes) * HQ_SCALE, 1e-5));
        assert_eq!(after.outward, before.outward);
    }

    #[test]
    fn castle_fits_the_smaller_headquarters_site_in_old_saves() {
        let saved = include_bytes!("../../../sim/tests/fixtures/walk-in-072a6c2.rfworld");
        let world = sim::World::from_bytes(saved).unwrap();
        assert_eq!(world.hq_size(), sim::Size::Large);
        let hq = sim::BuildingKind::Headquarters;
        let old = model(hq, world.hq_size()).unwrap();
        let new = model(hq, hq.size()).unwrap();
        let half = footprint_half(sim::Size::Large);
        let (lo, hi) = old.geo.bounds();
        assert!(lo.abs().max(hi).truncate().max_element() < half + 0.9);
        assert!(hi.z < half * 3.2);
        assert!((new.geo.bounds().1.z - hi.z * HQ_SCALE).abs() < 0.01);
    }

    /// The size rules every live model keeps (docs/live3d-style.md, "Footprint and height").
    #[test]
    fn every_model_keeps_to_its_footprint() {
        let mut faults = Vec::new();
        for (kind, m) in all_models() {
            let half = footprint_half(kind.size());
            if m.geo.vertices.is_empty() {
                faults.push(format!("{kind:?} is empty"));
                continue;
            }
            let (lo, hi) = m.geo.bounds();
            if lo.z <= -0.05 {
                faults.push(format!("{kind:?} reaches below ground: {lo}"));
            }
            // The roof height limit applies to the building's main mass (walls and roof); roof-top
            // features wrapped in `Geo::roof_top` (cupolas, banner poles, chimneys, finials) are
            // checked only against the looser visual ceiling so they don't clip a baked sprite.
            // The headquarters may tower over the settlement; the mill's sails clear nearby roofs.
            let roof_cap = match kind {
                sim::BuildingKind::Headquarters => 3.2,
                sim::BuildingKind::Mill => 3.7,
                _ => 2.1,
            };
            let roof_z = m.geo.roof_max_z();
            if roof_z >= half * roof_cap {
                faults.push(format!(
                    "{kind:?} roof is too tall: {roof_z} > {}",
                    half * roof_cap
                ));
            }
            let total_cap = match kind {
                sim::BuildingKind::Mill => 3.7,
                _ => 3.2,
            };
            if hi.z >= half * total_cap {
                faults.push(format!(
                    "{kind:?} is too tall overall: {} > {}",
                    hi.z,
                    half * total_cap
                ));
            }
            // Walls, props and everything people walk round stay on the footprint; only eaves
            // and gables may reach a little past it. Reports the worst vertex of each model.
            let worst = m.geo.vertices.iter().map(|v| v.position).max_by(|a, b| {
                let over =
                    |p: Vec3| p.x.abs().max(p.y.abs()) - if p.z < kit::DOOR_H { 0.3 } else { 0.9 };
                over(*a).total_cmp(&over(*b))
            });
            if let Some(p) = worst {
                let reach = if p.z < kit::DOOR_H { 0.3 } else { 0.9 };
                if p.x.abs() >= half + reach || p.y.abs() >= half + reach {
                    faults.push(format!("{kind:?}: {p} is off its footprint (±{half})"));
                }
            }
            // The fronts face the viewer: something must stand near the front corner.
            if hi.x <= half * 0.5 || hi.y <= half * 0.5 {
                faults.push(format!("{kind:?} leaves its front empty: {hi}"));
            }
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    #[test]
    fn nothing_of_a_wall_reaches_into_its_openings() {
        let mut bad = Vec::new();
        for (kind, m) in all_models() {
            let marks = &m.geo.walls;
            for h in marks.iter().filter(|w| w.hole) {
                for d in marks.iter().filter(|w| !w.hole) {
                    let same_wall = d.o.distance(h.o) < 0.01 && d.u.dot(h.u) > 0.999;
                    let e = 0.03;
                    let into = d.us.0 < h.us.1 - e
                        && d.us.1 > h.us.0 + e
                        && d.zs.0 < h.zs.1 - e
                        && d.zs.1 > h.zs.0 + e;
                    if same_wall && into {
                        bad.push(format!(
                            "{kind:?}: {} {:?}x{:?} into the opening {:?}x{:?}",
                            d.what, d.us, d.zs, h.us, h.zs
                        ));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// Grown animals in the live pens walk to and fro, not stand at their spawn: each pen,
    /// in `herds` units as the bake hands it over, is longer than the animal with room to walk.
    #[test]
    fn grown_animals_have_room_to_walk_in_every_live_pen() {
        let u = animals::HERD_UNIT;
        for (kind, m) in all_models() {
            let donkey = kind == sim::BuildingKind::DonkeyBreeder;
            for (i, p) in m.pens.iter().enumerate() {
                let pen = Pen {
                    lo: p.lo.map(|c| c / u),
                    hi: p.hi.map(|c| c / u),
                    gate: None,
                };
                let room = crate::herds::walk_room(&pen, donkey);
                assert!(
                    room >= 1.0,
                    "{kind:?} pen {i}: a grown animal can walk only {room} herd units"
                );
            }
        }
    }

    #[test]
    fn every_vertex_is_finite() {
        let all = all_models()
            .into_iter()
            .map(|(k, m)| (format!("{k:?}"), m))
            .chain(
                animals::models()
                    .into_iter()
                    .enumerate()
                    .map(|(i, m)| (format!("animal {i}"), m)),
            );
        for (name, m) in all {
            for (pose, g) in std::iter::once(&m.geo).chain(&m.poses).enumerate() {
                let bad = g
                    .vertices
                    .iter()
                    .filter(|v| !v.position.is_finite() || !v.normal.is_finite())
                    .count();
                assert_eq!(
                    bad, 0,
                    "{name} (pose {pose}) has {bad} vertices that are not finite"
                );
            }
        }
    }

    #[test]
    fn emitters_sit_on_the_model() {
        for (kind, m) in all_models() {
            let (lo, hi) = m.geo.bounds();
            for (e, p) in &m.emitters {
                assert!(
                    p.cmpge(lo - 0.6).all() && p.cmple(hi + 0.6).all(),
                    "{kind:?}: {e:?} at {p} is off the model"
                );
            }
        }
    }
}
