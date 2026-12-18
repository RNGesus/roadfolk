//! Static economy data: the wares, the building kinds, and what each building needs and makes.
//!
//! Everything a building does is described by its [`Spec`]; `world.rs` only interprets the table.

use std::ops::{Index, IndexMut};

use crate::map::Deposit;
use crate::world::TICKS_PER_SECOND;

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
pub enum Ware {
    Log,
    Plank,
    Stone,
    Tools,
    Grain,
    Flour,
    Water,
    Bread,
    Fish,
    Meat,
    Pig,
    Beer,
    Coal,
    IronOre,
    Iron,
    Gold,
    Coin,
    Sword,
    Shield,
    Donkey,
}

impl Ware {
    pub const COUNT: usize = 20;
    pub const ALL: [Ware; Ware::COUNT] = [
        Ware::Log,
        Ware::Plank,
        Ware::Stone,
        Ware::Tools,
        Ware::Grain,
        Ware::Flour,
        Ware::Water,
        Ware::Bread,
        Ware::Fish,
        Ware::Meat,
        Ware::Pig,
        Ware::Beer,
        Ware::Coal,
        Ware::IronOre,
        Ware::Iron,
        Ware::Gold,
        Ware::Coin,
        Ware::Sword,
        Ware::Shield,
        Ware::Donkey,
    ];

    /// Building materials are always kept, regardless of player settings.
    pub fn always_kept(self) -> bool {
        matches!(self, Ware::Log | Ware::Plank | Ware::Stone)
    }

    pub fn idx(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Ware::Log => "Logs",
            Ware::Plank => "Planks",
            Ware::Stone => "Stones",
            Ware::Tools => "Tools",
            Ware::Grain => "Grain",
            Ware::Flour => "Flour",
            Ware::Water => "Water",
            Ware::Bread => "Bread",
            Ware::Fish => "Fish",
            Ware::Meat => "Meat",
            Ware::Pig => "Pigs",
            Ware::Beer => "Beer",
            Ware::Coal => "Coal",
            Ware::IronOre => "Iron ore",
            Ware::Iron => "Iron",
            Ware::Gold => "Gold",
            Ware::Coin => "Coins",
            Ware::Sword => "Swords",
            Ware::Shield => "Shields",
            Ware::Donkey => "Donkeys",
        }
    }

    /// One item, lower case ("1 plank", "per loaf of bread" reads as "per bread").
    pub fn unit(self) -> &'static str {
        match self {
            Ware::Log => "log",
            Ware::Plank => "plank",
            Ware::Stone => "stone",
            Ware::Tools => "tool",
            Ware::Grain => "grain",
            Ware::Flour => "flour",
            Ware::Water => "water",
            Ware::Bread => "bread",
            Ware::Fish => "fish",
            Ware::Meat => "meat",
            Ware::Pig => "pig",
            Ware::Beer => "beer",
            Ware::Coal => "coal",
            Ware::IronOre => "iron ore",
            Ware::Iron => "iron",
            Ware::Gold => "gold",
            Ware::Coin => "coin",
            Ware::Sword => "sword",
            Ware::Shield => "shield",
            Ware::Donkey => "donkey",
        }
    }
}

/// What miners eat: any one of these per load of ore.
pub const FOOD: &[Ware] = &[Ware::Fish, Ware::Meat, Ware::Bread];

/// A count per ware.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct Stock(pub [u32; Ware::COUNT]);

impl Stock {
    pub const ZERO: Stock = Stock([0; Ware::COUNT]);

    pub fn of(items: &[(Ware, u32)]) -> Stock {
        let mut s = Stock::ZERO;
        for &(w, n) in items {
            s[w] += n;
        }
        s
    }

    pub fn total(&self) -> u32 {
        self.0.iter().sum()
    }

    /// Wares with a non-zero count, in `Ware::ALL` order.
    pub fn items(&self) -> impl Iterator<Item = (Ware, u32)> + '_ {
        Ware::ALL
            .into_iter()
            .map(|w| (w, self[w]))
            .filter(|&(_, n)| n > 0)
    }

    pub fn add(&mut self, other: &Stock) {
        for (a, b) in self.0.iter_mut().zip(other.0) {
            *a += b;
        }
    }
}

impl Index<Ware> for Stock {
    type Output = u32;
    fn index(&self, w: Ware) -> &u32 {
        &self.0[w.idx()]
    }
}

impl IndexMut<Ware> for Stock {
    fn index_mut(&mut self, w: Ware) -> &mut u32 {
        &mut self.0[w.idx()]
    }
}

/// Footprint class. Small and medium buildings take one node, large ones also the nodes to their
/// west, east, north-west and north-east; mines go on mountains.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Size {
    Small,
    Medium,
    Large,
    /// Headquarters occupies the central node and all six neighbours.
    Castle,
    Mine,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Category {
    Storage,
    Materials,
    Food,
    Mining,
    Metal,
}

impl Category {
    pub const ALL: [Category; 5] = [
        Category::Materials,
        Category::Food,
        Category::Mining,
        Category::Metal,
        Category::Storage,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Category::Storage => "Logistics",
            Category::Materials => "Wood & stone",
            Category::Food => "Food",
            Category::Mining => "Mines",
            Category::Metal => "Metal",
        }
    }
}

/// What a field worker does at the spot they walk to.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Task {
    CutTree,
    PlantTree,
    Quarry,
    Fish,
    Hunt,
    /// Harvest ripe grain, or sow a new field if none is ripe.
    Farm,
}

/// One input slot: any of `wares`, up to `cap` of them in stock together.
#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub wares: &'static [Ware],
    pub cap: u32,
}

const fn input(wares: &'static [Ware], cap: u32) -> Input {
    Input { wares, cap }
}

#[derive(Clone, Copy, Debug)]
pub enum Job {
    /// Stores wares and hands them out (headquarters, storehouse).
    Warehouse,
    /// District logistics office: no production; visiting it opens the settlement issue overview.
    WorksOffice,
    /// The worker walks out within `radius` nodes, spends `work` ticks at the spot, rests `rest` ticks.
    Field {
        task: Task,
        radius: u32,
        work: u32,
        rest: u32,
    },
    /// One of every input slot becomes the next of `outputs` (cycling) after `ticks`.
    Produce {
        inputs: &'static [Input],
        outputs: &'static [Ware],
        ticks: u32,
    },
    /// Digs `deposit` within `MINE_RADIUS` of the mine; every load eats one `FOOD`.
    Mine {
        deposit: Deposit,
        output: Ware,
        ticks: u32,
    },
    /// A dig site at a ruin: all its work is construction, one tier at a time (see [`DigTier`]).
    /// Nothing happens while it stands finished.
    Dig,
}

/// How far around a mine its miners dig.
pub const MINE_RADIUS: u32 = 2;

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub name: &'static str,
    pub size: Size,
    pub category: Category,
    pub planks: u32,
    pub stones: u32,
    pub job: Job,
    /// The worker needs a set of tools before starting.
    pub tool: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum BuildingKind {
    Headquarters,
    Storehouse,
    Woodcutter,
    Forester,
    Quarry,
    Sawmill,
    Fisher,
    Hunter,
    Well,
    Farm,
    Mill,
    Bakery,
    PigFarm,
    Slaughterhouse,
    Brewery,
    DonkeyBreeder,
    CoalMine,
    IronMine,
    GoldMine,
    GraniteMine,
    IronSmelter,
    Toolmaker,
    Armory,
    Mint,
    WorksOffice,
    /// Staked beside a found ruin through the dig rules, never from the build menu.
    DigSite,
}

impl BuildingKind {
    /// Saves store kinds by position: only append (see `enum_tables_only_grow_at_the_end`).
    pub const ALL: [BuildingKind; 26] = [
        BuildingKind::Headquarters,
        BuildingKind::Storehouse,
        BuildingKind::Woodcutter,
        BuildingKind::Forester,
        BuildingKind::Quarry,
        BuildingKind::Sawmill,
        BuildingKind::Fisher,
        BuildingKind::Hunter,
        BuildingKind::Well,
        BuildingKind::Farm,
        BuildingKind::Mill,
        BuildingKind::Bakery,
        BuildingKind::PigFarm,
        BuildingKind::Slaughterhouse,
        BuildingKind::Brewery,
        BuildingKind::DonkeyBreeder,
        BuildingKind::CoalMine,
        BuildingKind::IronMine,
        BuildingKind::GoldMine,
        BuildingKind::GraniteMine,
        BuildingKind::IronSmelter,
        BuildingKind::Toolmaker,
        BuildingKind::Armory,
        BuildingKind::Mint,
        BuildingKind::WorksOffice,
        BuildingKind::DigSite,
    ];

    /// Everything the player can build from the build menu (all but the headquarters and dig
    /// sites, which are staked at ruins).
    pub fn placeable() -> impl Iterator<Item = BuildingKind> {
        BuildingKind::ALL
            .into_iter()
            .filter(|&k| !matches!(k, BuildingKind::Headquarters | BuildingKind::DigSite))
    }

    pub fn spec(self) -> &'static Spec {
        use BuildingKind::*;
        use Category::*;
        use Size::*;
        use Ware::*;
        const fn s(
            name: &'static str,
            size: Size,
            category: Category,
            planks: u32,
            stones: u32,
            job: Job,
            tool: bool,
        ) -> Spec {
            Spec {
                name,
                size,
                category,
                planks,
                stones,
                job,
                tool,
            }
        }
        const fn field(task: Task, radius: u32, work: u32, rest: u32) -> Job {
            Job::Field {
                task,
                radius,
                work,
                rest,
            }
        }
        const fn produce(inputs: &'static [Input], outputs: &'static [Ware], ticks: u32) -> Job {
            Job::Produce {
                inputs,
                outputs,
                ticks,
            }
        }
        const fn mine(deposit: Deposit, output: Ware, ticks: u32) -> Job {
            Job::Mine {
                deposit,
                output,
                ticks,
            }
        }
        const HQ: Spec = s("Headquarters", Castle, Storage, 0, 0, Job::Warehouse, false);
        const STOREHOUSE: Spec = s("Storehouse", Medium, Storage, 3, 3, Job::Warehouse, false);
        const WORKS_OFFICE: Spec = s(
            "Works office",
            Small,
            Storage,
            2,
            1,
            Job::WorksOffice,
            false,
        );
        // The materials of the first tier; a site's real bill is `Building::cost`.
        const DIG_SITE: Spec = s("Dig site", Small, Storage, 4, 2, Job::Dig, false);
        const WOODCUTTER: Spec = s(
            "Woodcutter",
            Small,
            Materials,
            2,
            0,
            field(Task::CutTree, 7, 50, 30),
            true,
        );
        const FORESTER: Spec = s(
            "Forester",
            Small,
            Materials,
            2,
            0,
            field(Task::PlantTree, 5, 40, 50),
            true,
        );
        const QUARRY: Spec = s(
            "Quarry",
            Small,
            Materials,
            2,
            0,
            field(Task::Quarry, 7, 70, 30),
            true,
        );
        const SAWMILL: Spec = s(
            "Sawmill",
            Medium,
            Materials,
            2,
            2,
            produce(&[input(&[Log], 4)], &[Plank], 80),
            true,
        );
        const FISHER: Spec = s(
            "Fisher",
            Small,
            Food,
            2,
            0,
            field(Task::Fish, 7, 90, 40),
            true,
        );
        const HUNTER: Spec = s(
            "Hunter",
            Small,
            Food,
            2,
            0,
            field(Task::Hunt, 10, 40, 60),
            true,
        );
        const WELL: Spec = s("Well", Small, Food, 2, 0, produce(&[], &[Water], 70), false);
        const FARM: Spec = s(
            "Farm",
            Large,
            Food,
            3,
            3,
            field(Task::Farm, 4, 60, 40),
            true,
        );
        const MILL: Spec = s(
            "Mill",
            Medium,
            Food,
            2,
            2,
            produce(&[input(&[Grain], 4)], &[Flour], 90),
            false,
        );
        const BAKERY: Spec = s(
            "Bakery",
            Medium,
            Food,
            2,
            2,
            produce(&[input(&[Flour], 4), input(&[Water], 4)], &[Bread], 100),
            true,
        );
        const PIG_FARM: Spec = s(
            "Pig farm",
            Medium,
            Food,
            3,
            2,
            produce(&[input(&[Grain], 4), input(&[Water], 4)], &[Pig], 200),
            false,
        );
        const SLAUGHTERHOUSE: Spec = s(
            "Slaughterhouse",
            Medium,
            Food,
            2,
            2,
            produce(&[input(&[Pig], 4)], &[Meat], 80),
            true,
        );
        const BREWERY: Spec = s(
            "Brewery",
            Medium,
            Food,
            2,
            2,
            produce(&[input(&[Grain], 4), input(&[Water], 4)], &[Beer], 100),
            false,
        );
        const DONKEY_BREEDER: Spec = s(
            "Donkey breeder",
            Medium,
            Storage,
            3,
            2,
            produce(&[input(&[Grain], 4), input(&[Water], 4)], &[Donkey], 300),
            false,
        );
        const COAL_MINE: Spec = s(
            "Coal mine",
            Mine,
            Mining,
            4,
            0,
            mine(Deposit::Coal, Coal, 120),
            true,
        );
        const IRON_MINE: Spec = s(
            "Iron mine",
            Mine,
            Mining,
            4,
            0,
            mine(Deposit::Iron, IronOre, 120),
            true,
        );
        const GOLD_MINE: Spec = s(
            "Gold mine",
            Mine,
            Mining,
            4,
            0,
            mine(Deposit::Gold, Gold, 140),
            true,
        );
        const GRANITE_MINE: Spec = s(
            "Granite mine",
            Mine,
            Mining,
            4,
            0,
            mine(Deposit::Granite, Stone, 100),
            true,
        );
        const IRON_SMELTER: Spec = s(
            "Iron smelter",
            Medium,
            Metal,
            2,
            2,
            produce(&[input(&[IronOre], 4), input(&[Coal], 4)], &[Iron], 120),
            true,
        );
        // The toolmaker brings their own hammer, or a lost tool supply could never be rebuilt.
        const TOOLMAKER: Spec = s(
            "Toolmaker",
            Medium,
            Metal,
            2,
            2,
            produce(&[input(&[Iron], 4), input(&[Plank], 4)], &[Tools], 140),
            false,
        );
        const ARMORY: Spec = s(
            "Armory",
            Medium,
            Metal,
            2,
            2,
            produce(
                &[input(&[Iron], 4), input(&[Coal], 4)],
                &[Sword, Shield],
                140,
            ),
            true,
        );
        const MINT: Spec = s(
            "Mint",
            Medium,
            Metal,
            2,
            2,
            produce(&[input(&[Gold], 4), input(&[Coal], 4)], &[Coin], 140),
            true,
        );
        match self {
            Headquarters => &HQ,
            Storehouse => &STOREHOUSE,
            Woodcutter => &WOODCUTTER,
            Forester => &FORESTER,
            Quarry => &QUARRY,
            Sawmill => &SAWMILL,
            Fisher => &FISHER,
            Hunter => &HUNTER,
            Well => &WELL,
            Farm => &FARM,
            Mill => &MILL,
            Bakery => &BAKERY,
            PigFarm => &PIG_FARM,
            Slaughterhouse => &SLAUGHTERHOUSE,
            Brewery => &BREWERY,
            DonkeyBreeder => &DONKEY_BREEDER,
            CoalMine => &COAL_MINE,
            IronMine => &IRON_MINE,
            GoldMine => &GOLD_MINE,
            GraniteMine => &GRANITE_MINE,
            IronSmelter => &IRON_SMELTER,
            Toolmaker => &TOOLMAKER,
            Armory => &ARMORY,
            Mint => &MINT,
            WorksOffice => &WORKS_OFFICE,
            DigSite => &DIG_SITE,
        }
    }

    pub fn name(self) -> &'static str {
        self.spec().name
    }

    pub fn size(self) -> Size {
        self.spec().size
    }

    pub fn cost(self) -> Stock {
        let s = self.spec();
        Stock::of(&[(Ware::Plank, s.planks), (Ware::Stone, s.stones)])
    }

    pub fn is_warehouse(self) -> bool {
        matches!(self.spec().job, Job::Warehouse)
    }

    /// A finished building of this kind waits for its worker to walk in from a warehouse (#39).
    /// Storehouses, the Works Office and dig sites are staffed the moment they are finished.
    pub fn worker_walks_in(self) -> bool {
        !matches!(
            self.spec().job,
            Job::Warehouse | Job::WorksOffice | Job::Dig
        )
    }

    /// Input slots: what the building asks carriers for while it runs.
    pub fn inputs(self) -> &'static [Input] {
        const MINE_FOOD: &[Input] = &[input(FOOD, 2)];
        match self.spec().job {
            Job::Produce { inputs, .. } => inputs,
            Job::Mine { .. } => MINE_FOOD,
            _ => &[],
        }
    }

    /// What comes out (for the build menu and the inspector).
    pub fn outputs(self) -> &'static [Ware] {
        const LOG: &[Ware] = &[Ware::Log];
        const STONE: &[Ware] = &[Ware::Stone];
        const FISH: &[Ware] = &[Ware::Fish];
        const MEAT: &[Ware] = &[Ware::Meat];
        const GRAIN: &[Ware] = &[Ware::Grain];
        const COAL: &[Ware] = &[Ware::Coal];
        const IRON_ORE: &[Ware] = &[Ware::IronOre];
        const GOLD: &[Ware] = &[Ware::Gold];
        match self.spec().job {
            Job::Warehouse | Job::WorksOffice | Job::Dig => &[],
            Job::Produce { outputs, .. } => outputs,
            Job::Field { task, .. } => match task {
                Task::CutTree => LOG,
                Task::PlantTree => &[],
                Task::Quarry => STONE,
                Task::Fish => FISH,
                Task::Hunt => MEAT,
                Task::Farm => GRAIN,
            },
            Job::Mine { output, .. } => match output {
                Ware::Coal => COAL,
                Ware::IronOre => IRON_ORE,
                Ware::Gold => GOLD,
                _ => STONE,
            },
        }
    }

    /// Typical ticks per ware made (per sapling planted for the forester), counting the field
    /// worker's walk out and back and their rest; `None` for warehouses. Ignores waiting for inputs
    /// and, for farms, the grain ripening (enough fields hide it).
    pub fn cycle_ticks(self) -> Option<u32> {
        match self.spec().job {
            Job::Warehouse | Job::WorksOffice | Job::Dig => None,
            Job::Produce { ticks, .. } | Job::Mine { ticks, .. } => Some(ticks),
            Job::Field {
                task,
                radius,
                work,
                rest,
            } => {
                // Targets lie about two thirds of the radius away on average; fields are spread
                // over the whole radius, and each grain takes two trips (sow, then harvest).
                let steps = if task == Task::Farm {
                    radius
                } else {
                    (2 * radius).div_ceil(3)
                };
                let trip = 2 * steps * crate::world::STEP_TICKS + work + rest;
                Some(if task == Task::Farm { 2 * trip } else { trip })
            }
        }
    }

    /// Ticks of building work once all materials are on site.
    pub fn build_ticks(self) -> u32 {
        match self.size() {
            Size::Small => 120,
            Size::Medium => 180,
            Size::Large | Size::Castle => 260,
            Size::Mine => 160,
        }
    }
}

/// One of the three digs at a ruin's site, dug in order (#17). Tier `t` can be posted once `t`
/// ruins are found and tier `t - 1` is finished at the same ruin.
#[derive(Clone, Copy, Debug)]
pub struct DigTier {
    pub name: &'static str,
    pub bill: &'static [(Ware, u32)],
    /// Ticks of work once the whole bill is on site.
    pub ticks: u32,
}

impl DigTier {
    pub const ALL: [DigTier; 3] = [
        DigTier {
            name: "Shallow cut",
            bill: &[(Ware::Plank, 4), (Ware::Stone, 2), (Ware::Bread, 1)],
            ticks: 30 * TICKS_PER_SECOND,
        },
        DigTier {
            name: "Buried gallery",
            bill: &[
                (Ware::Plank, 6),
                (Ware::Stone, 4),
                (Ware::Tools, 2),
                (Ware::Bread, 2),
            ],
            ticks: 60 * TICKS_PER_SECOND,
        },
        DigTier {
            name: "Deep vault",
            bill: &[
                (Ware::Plank, 8),
                (Ware::Stone, 8),
                (Ware::Iron, 4),
                (Ware::Bread, 4),
                (Ware::Coin, 2),
            ],
            ticks: 90 * TICKS_PER_SECOND,
        },
    ];

    /// Tier `t`, counted from 1.
    pub fn of(t: u8) -> &'static DigTier {
        &Self::ALL[t as usize - 1]
    }

    pub fn cost(&self) -> Stock {
        Stock::of(self.bill)
    }
}
