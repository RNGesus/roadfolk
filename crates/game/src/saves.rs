//! Save slots and options on top of [`crate::store`].
//!
//! A save file is `RFSAVE1\n`, a few `key=value` lines about the game (name, when it was saved, seed,
//! camera...), a zero byte, then the world as [`sim::World::to_bytes`] writes it. The lines can be
//! read for the slot list without decoding the world.

use sim::World;

use crate::store;

const MAGIC: &[u8] = b"RFSAVE1\n";
/// Manual save slots (the autosave comes on top).
pub const SLOTS: usize = 8;

/// A place a game can be saved in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Auto,
    Manual(usize),
}

impl Slot {
    /// The autosave first, then the manual slots.
    pub fn all() -> impl Iterator<Item = Slot> {
        std::iter::once(Slot::Auto).chain((1..=SLOTS).map(Slot::Manual))
    }

    pub fn key(self) -> String {
        match self {
            Slot::Auto => "autosave.sav".into(),
            Slot::Manual(i) => format!("slot{i}.sav"),
        }
    }

    pub fn label(self) -> String {
        match self {
            Slot::Auto => "Autosave".into(),
            Slot::Manual(i) => format!("Slot {i}"),
        }
    }
}

/// What a save says about itself, shown in the slot lists and used to restore the view.
#[derive(Clone, Debug, PartialEq)]
pub struct Meta {
    pub name: String,
    /// Unix time of saving.
    pub saved: f64,
    pub seed: u64,
    /// The seed as the player typed it (a number or a word), if it was a random map.
    pub seed_text: String,
    /// The map's width and height in nodes (saves from before map sizes were all the default).
    pub size: (u32, u32),
    pub tick: u64,
    pub buildings: usize,
    pub cam: (f32, f32),
    pub zoom: f32,
    pub speed: u32,
}

impl Meta {
    fn to_text(&self) -> String {
        let clean = |s: &str| s.replace(['\n', '\r', '\0'], " ");
        format!(
            "name={}\nsaved={}\nseed={}\nseed_text={}\nsize={}x{}\ntick={}\nbuildings={}\ncam={},{}\nzoom={}\nspeed={}\n",
            clean(&self.name),
            self.saved,
            self.seed,
            clean(&self.seed_text),
            self.size.0,
            self.size.1,
            self.tick,
            self.buildings,
            self.cam.0,
            self.cam.1,
            self.zoom,
            self.speed
        )
    }

    fn parse(text: &str) -> Meta {
        let mut m = Meta {
            name: String::new(),
            saved: 0.0,
            seed: 0,
            seed_text: String::new(),
            size: (World::DEFAULT_MAP_SIZE, World::DEFAULT_MAP_SIZE),
            tick: 0,
            buildings: 0,
            cam: (0.0, 0.0),
            zoom: 1.6,
            speed: 1,
        };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            match k {
                "name" => m.name = v.to_owned(),
                "saved" => m.saved = v.parse().unwrap_or(0.0),
                "seed" => m.seed = v.parse().unwrap_or(0),
                "seed_text" => m.seed_text = v.to_owned(),
                "size" => {
                    if let Some(size) = v
                        .split_once('x')
                        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                    {
                        m.size = size;
                    }
                }
                "tick" => m.tick = v.parse().unwrap_or(0),
                "buildings" => m.buildings = v.parse().unwrap_or(0),
                "cam" => {
                    if let Some((x, y)) = v
                        .split_once(',')
                        .and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)))
                    {
                        m.cam = (x, y);
                    }
                }
                "zoom" => m.zoom = v.parse().unwrap_or(1.6),
                "speed" => m.speed = v.parse().unwrap_or(1),
                _ => {}
            }
        }
        m
    }

    /// The seed as shown to the player.
    pub fn seed_label(&self) -> String {
        if self.seed_text.is_empty() {
            self.seed.to_string()
        } else {
            self.seed_text.clone()
        }
    }
}

pub fn encode(meta: &Meta, world: &World) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(meta.to_text().as_bytes());
    // Buildings are append-only. A cosmetic date per slot keeps the simulation
    // body byte-compatible, including with readers that predate weathering.
    let dates = world
        .buildings
        .iter()
        .map(|b| b.completed_at.to_string())
        .collect::<Vec<_>>()
        .join(",");
    out.extend_from_slice(format!("completed={dates}\n").as_bytes());
    out.push(0);
    out.extend_from_slice(&world.to_bytes());
    out
}

/// Split a save into its description and the world bytes.
fn split(bytes: &[u8]) -> Option<(&str, &[u8])> {
    let rest = bytes.strip_prefix(MAGIC)?;
    let end = rest.iter().position(|&b| b == 0)?;
    let meta = std::str::from_utf8(&rest[..end]).ok()?;
    Some((meta, &rest[end + 1..]))
}

pub fn decode(bytes: &[u8]) -> Result<(Meta, World), String> {
    let (meta, world) = split(bytes).ok_or("not a Roadfolk save")?;
    let mut world = World::from_bytes(world).map_err(|e| e.to_string())?;
    if let Some(dates) = meta
        .lines()
        .find_map(|line| line.strip_prefix("completed="))
    {
        for (b, date) in world.buildings.iter_mut().zip(dates.split(',')) {
            if let Some(t) = date.parse::<u64>().ok().filter(|&t| t <= world.tick) {
                b.completed_at = t;
            }
        }
    }
    Ok((Meta::parse(meta), world))
}

/// A slot as the menus list it.
#[derive(Clone, Debug)]
pub struct SlotInfo {
    pub slot: Slot,
    /// `None` for an empty slot.
    pub meta: Option<Meta>,
    /// Why the save can't be loaded (another version, damaged), if it can't.
    pub problem: Option<String>,
}

impl SlotInfo {
    pub fn loadable(&self) -> bool {
        self.meta.is_some() && self.problem.is_none()
    }
}

pub fn list() -> Vec<SlotInfo> {
    Slot::all().map(info).collect()
}

pub fn info(slot: Slot) -> SlotInfo {
    let Some(bytes) = store::read(&slot.key()) else {
        return SlotInfo {
            slot,
            meta: None,
            problem: None,
        };
    };
    match split(&bytes) {
        None => SlotInfo {
            slot,
            meta: Some(Meta::parse("name=(unreadable)")),
            problem: Some("not a Roadfolk save".into()),
        },
        Some((meta, world)) => {
            let problem = match World::format_of(world) {
                Some(sim::save::FORMAT) => None,
                Some(v) => Some(sim::save::LoadError::Version(v).to_string()),
                None => Some("the save is damaged".into()),
            };
            SlotInfo {
                slot,
                meta: Some(Meta::parse(meta)),
                problem,
            }
        }
    }
}

/// The most recently saved game that can be loaded (for Continue).
pub fn latest() -> Option<SlotInfo> {
    list()
        .into_iter()
        .filter(SlotInfo::loadable)
        .max_by(|a, b| {
            a.meta
                .as_ref()
                .map(|m| m.saved)
                .unwrap_or(0.0)
                .total_cmp(&b.meta.as_ref().map(|m| m.saved).unwrap_or(0.0))
        })
}

pub fn save(slot: Slot, meta: &Meta, world: &World) -> Result<(), String> {
    store::write(&slot.key(), &encode(meta, world))
}

pub fn load(slot: Slot) -> Result<(Meta, World), String> {
    let bytes = store::read(&slot.key()).ok_or("the slot is empty")?;
    decode(&bytes)
}

pub fn delete(slot: Slot) {
    store::remove(&slot.key());
}

// ---------------------------------------------------------------- options

/// Player preferences, kept between runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    /// Display scale; `None` follows the desktop.
    pub scale: Option<f32>,
    /// Minutes of play between autosaves; 0 turns autosaving off.
    pub autosave: u32,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            scale: None,
            autosave: 2,
        }
    }
}

const OPTIONS_KEY: &str = "options.txt";
/// The choices offered for autosaving, in minutes (0 = off).
pub const AUTOSAVE_CHOICES: [u32; 5] = [0, 1, 2, 5, 10];

impl Options {
    pub fn load() -> Options {
        store::read(OPTIONS_KEY)
            .and_then(|b| String::from_utf8(b).ok())
            .map(|t| Options::parse(&t))
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Err(e) = store::write(OPTIONS_KEY, self.text().as_bytes()) {
            eprintln!("options not saved: {e}");
        }
    }

    fn parse(text: &str) -> Options {
        let mut o = Options::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            match k.trim() {
                "scale" => {
                    o.scale = v
                        .trim()
                        .parse()
                        .ok()
                        .filter(|s: &f32| s.is_finite() && *s > 0.0)
                }
                "autosave" => o.autosave = v.trim().parse().unwrap_or(o.autosave),
                _ => {} // Ignore unknown keys, including legacy art and theme preferences.
            }
        }
        o
    }

    fn text(&self) -> String {
        let scale = self.scale.map_or("auto".to_owned(), |s| s.to_string());
        format!("scale={scale}\nautosave={}\n", self.autosave)
    }
}

// ------------------------------------------------------------------ seeds

/// The map seed for what the player typed: a number is used as it is, anything else is hashed
/// (case and surrounding spaces don't matter), so words work as seeds too.
pub fn seed_from_text(text: &str) -> u64 {
    let t = text.trim();
    if let Ok(n) = t.parse::<u64>() {
        return n;
    }
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in t.to_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// A fresh random seed (nine digits: easy to read out, type and share).
pub fn random_seed() -> u64 {
    // SplitMix64 over the clock: fresh in play, repeatable for captured menus.
    let time = crate::clock::capture_time().unwrap_or_else(store::now);
    let mut z = time.to_bits() ^ (time * 1e6) as u64;
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    100_000_000 + z % 900_000_000
}

/// "5 min ago", "yesterday"... (the browser build has no time zone to print a date in).
pub fn ago(saved: f64, now: f64) -> String {
    let s = (now - saved).max(0.0);
    let (m, h, d) = (s / 60.0, s / 3600.0, s / 86400.0);
    match () {
        _ if s < 60.0 => "just now".into(),
        _ if m < 60.0 => format!("{} min ago", m as u32),
        _ if h < 24.0 => format!("{} h ago", h as u32),
        _ if d < 2.0 => "yesterday".into(),
        _ => format!("{} days ago", d as u32),
    }
}

/// In-game time as `h:mm:ss` or `mm:ss`.
pub fn game_time(tick: u64) -> String {
    let secs = tick / sim::TICKS_PER_SECOND as u64;
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_reads_back() {
        let mut world = World::with_size(5, 96);
        sim::scenario::build_demo_economy(&mut world);
        for _ in 0..500 {
            world.tick();
        }
        let meta = Meta {
            name: "My\ntown".into(),
            saved: 1_700_000_000.5,
            seed: 5,
            seed_text: "five".into(),
            size: (96, 96),
            tick: world.tick,
            buildings: world.buildings.len(),
            cam: (12.5, -3.0),
            zoom: 2.0,
            speed: 4,
        };
        let (back, loaded) = decode(&encode(&meta, &world)).unwrap();
        assert_eq!(
            back,
            Meta {
                name: "My town".into(),
                ..meta
            }
        );
        assert_eq!(loaded.checksum(), world.checksum());
        assert_eq!((loaded.map.w, loaded.map.h), (96, 96));
        // Saves from before map sizes say nothing about it: they are all on the default map.
        assert_eq!(Meta::parse("name=Old town\nseed=5\n").size, (64, 64));
        assert!(decode(b"RFSAVE1\nname=x").is_err());
        assert!(decode(b"something else").is_err());
    }

    #[test]
    fn visual_dates_round_trip_without_changing_the_simulation_save() {
        let mut world = World::new(7);
        sim::scenario::build_demo_economy(&mut world);
        for _ in 0..4000 {
            world.tick();
        }
        assert!(
            world
                .buildings
                .iter()
                .any(|b| b.is_active() && b.completed_at > 0 && b.completed_at < world.tick)
        );
        let dates = |w: &World| {
            w.buildings
                .iter()
                .map(|b| b.completed_at)
                .collect::<Vec<_>>()
        };
        let bytes = encode(&Meta::parse(""), &world);
        assert_eq!(split(&bytes).unwrap().1, world.to_bytes());
        assert_eq!(dates(&decode(&bytes).unwrap().1), dates(&world));

        let mut legacy = MAGIC.to_vec();
        legacy.extend(b"name=Old town\n\0");
        legacy.extend(world.to_bytes());
        let loaded = decode(&legacy).unwrap().1;
        assert_eq!(loaded.checksum(), world.checksum());
        assert!(
            loaded
                .buildings
                .iter()
                .filter(|b| b.is_active())
                .all(|b| b.completed_at == world.tick)
        );
    }

    #[test]
    fn options_read_back() {
        let o = Options {
            scale: Some(1.25),
            autosave: 5,
        };
        assert_eq!(Options::parse(&o.text()), o);
        // Options saved when there were art styles and themes still read.
        assert_eq!(
            Options::parse("art=fine\ntheme=asian\nscale=1.25\nautosave=5\n"),
            o
        );
        assert_eq!(Options::parse("scale=auto\nnonsense"), Options::default());
    }

    #[test]
    fn seeds_from_numbers_and_words() {
        assert_eq!(seed_from_text(" 42 "), 42);
        assert_eq!(seed_from_text("Meadow"), seed_from_text("meadow "));
        assert_ne!(seed_from_text("meadow"), seed_from_text("meadows"));
    }

    #[test]
    fn times_read_well() {
        assert_eq!(game_time(20 * 75), "01:15");
        assert_eq!(game_time(20 * 3725), "1:02:05");
        assert_eq!(ago(1000.0, 1030.0), "just now");
        assert_eq!(ago(0.0, 3.5 * 3600.0), "3 h ago");
    }
}
