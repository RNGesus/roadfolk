//! The menus around the game and the loop that runs them: the start menu (continue, demos, new
//! game, load, options) over a demo economy at work, the game menu (Esc), the demos page, the
//! new-game page with its seed and map preview, the save and load slots, and the options. Also
//! autosaves.

use macroquad::prelude::*;
use sim::{
    World,
    scenario::{self, Scenario},
};

use crate::hud::{
    BUTTON, BUTTON_EDGE, BUTTON_HOVER, BUTTON_ON, DIM, PANEL, TEXT, WARN, draw_text_px, text_width,
};
use crate::preview::Preview;
use crate::saves::{self, AUTOSAVE_CHOICES, Meta, Options, Slot, SlotInfo};
use crate::{Game, Mode, clock, detect_scale, store};

/// How the game starts.
pub enum Start {
    /// The start menu, over a demo economy at work.
    Menu,
    /// Straight into a new game: an empty `seed_text` is the standard map; `demo` builds the
    /// requested scripted demo scenario on it. `size` is the map's side (`World::MAP_SIZES`).
    New {
        seed_text: String,
        demo: Option<Scenario>,
        size: u32,
    },
    /// Straight into the most recent save (the start menu if there is none).
    Continue,
}

/// The seed of the standard map (and of the start menu's background).
const STANDARD_SEED: u64 = 42;
/// Display scales offered in the options (`None` follows the desktop).
const SCALES: [Option<f32>; 7] = [
    None,
    Some(0.75),
    Some(1.0),
    Some(1.25),
    Some(1.5),
    Some(2.0),
    Some(2.5),
];
/// Longest seed and save name, in characters.
const SEED_MAX: usize = 24;
const NAME_MAX: usize = 32;

const TITLE: Color = Color::new(232.0 / 255.0, 196.0 / 255.0, 110.0 / 255.0, 1.0);
const FIELD: Color = Color::new(0.11, 0.09, 0.07, 1.0);
const DISABLED: Color = Color::new(0.17, 0.155, 0.135, 1.0);

/// The game being played (not the start menu's background).
struct Session {
    /// Shown in the slot lists; kept when saving again.
    name: String,
    /// The seed as typed for a random map; empty for the standard map.
    seed_text: String,
    /// Changed only to look at it (`--dig-stage`): never written over the player's saves.
    preview: bool,
}

pub struct App {
    pub game: Game,
    /// The map size the new-game page starts on: the last new game's, else the default.
    pub map_size: u32,
    session: Option<Session>,
    /// The menu page on screen; `None` while playing.
    page: Option<Page>,
    options: Options,
    /// Saves and options are written (off for screenshots).
    saving: bool,
    /// Seconds of unpaused play since the last autosave.
    since_save: f64,
    /// A short note in the corner ("Autosaved") and until when it shows.
    note: Option<(String, f64)>,
    /// Timestamp of the last handled touch start, used to ignore delayed synthesized mouse clicks.
    last_tap: f64,
}

enum Page {
    /// The start menu, or the game menu when a game is on; the latest save for Continue.
    Main(Option<SlotInfo>),
    Demos,
    New(NewGame),
    Load(Slots),
    Save(Slots),
    Options,
}

struct NewGame {
    random: bool,
    seed: Field,
    /// The map's side, one of `World::MAP_SIZES`.
    size: u32,
    /// The map shown and the seed and size it was made from.
    preview: Option<((u64, u32), Preview)>,
    /// When the seed was last copied (the Copy button says so for a moment).
    copied: f64,
}

struct Slots {
    list: Vec<SlotInfo>,
    selected: usize,
    /// The save's name (save page).
    name: Field,
    /// The selected slot's map (or, saving into an empty slot, the game's), for that index.
    preview: Option<(usize, Result<Preview, String>)>,
    /// Delete was clicked once: the next click deletes.
    confirm_delete: bool,
    /// For double clicks: the row and time of the last click.
    last_click: (usize, f64),
    error: Option<String>,
}

/// What a page asks the app to do.
enum Go {
    Stay,
    Page(Box<Page>),
    Resume,
    NewGame(String, u32),
    Demo(Scenario),
    Load(Slot),
    Save(Slot, String),
    Delete(Slot),
    Quit,
}

impl App {
    pub fn new(start: Start, scale: f32, options: Options, saving: bool) -> App {
        if saving {
            // Closing the window autosaves first (see `frame`).
            prevent_quit();
        }
        // The start menu's background: the standard map with the demo economy a couple of minutes in.
        let mut world = World::new(STANDARD_SEED);
        scenario::build_demo_economy(&mut world);
        for _ in 0..2400 {
            world.tick();
        }
        let game = Game::new(world, scale);
        let map_size = World::DEFAULT_MAP_SIZE;
        let mut app = App {
            game,
            map_size,
            session: None,
            page: None,
            options,
            saving,
            since_save: 0.0,
            note: None,
            last_tap: -1.0,
        };
        match start {
            Start::Menu => app.open_main(),
            Start::New {
                seed_text,
                demo,
                size,
            } => app.start_new(seed_text, demo, size),
            Start::Continue => {
                if let Err(e) = saves::latest()
                    .ok_or_else(|| "no saved game yet".to_owned())
                    .and_then(|s| app.load(s.slot))
                {
                    eprintln!("can't continue: {e}");
                    app.open_main();
                }
            }
        }
        app
    }

    /// Open a menu page by name (`--menu`): main, demos, new, load, save (during a game) or options.
    pub fn show(&mut self, name: &str) -> Result<(), &'static str> {
        self.page = Some(match name {
            "demos" => Page::Demos,
            "new" => Page::New(NewGame::new(self.map_size)),
            "load" => Page::Load(Slots::new(false)),
            "save" if self.session.is_some() => Page::Save(Slots::new(true)),
            "options" => Page::Options,
            "main" => self.main(),
            "save" => return Err("--menu save requires an active game"),
            _ => return Err("--menu wants one of: main, demos, new, load, save, options"),
        });
        Ok(())
    }

    #[cfg(target_arch = "wasm32")]
    pub fn panel(&self) -> Option<&'static str> {
        Some(match self.page.as_ref()? {
            Page::Main(_) => "main",
            Page::Demos => "demos",
            Page::New(_) => "new",
            Page::Load(_) => "load",
            Page::Save(_) => "save",
            Page::Options => "options",
        })
    }

    /// One frame: update and draw the game and whatever menu is open. False when the game should end.
    pub fn frame(&mut self) -> bool {
        if self.saving && is_quit_requested() {
            self.autosave(false);
            return false;
        }
        let go = match self.page.take() {
            None => {
                self.game.update(Mode::Play);
                self.game.draw(true);
                self.tick_autosave();
                if std::mem::take(&mut self.game.menu_requested) {
                    self.open_main();
                }
                Go::Stay
            }
            Some(mut page) => {
                self.game.update(if self.session.is_some() {
                    Mode::Frozen
                } else {
                    Mode::Attract
                });
                self.game.draw(false);
                let go = self.page_ui(&mut page);
                self.page = Some(page);
                go
            }
        };
        self.draw_note();
        // Typed characters nobody took must not pile up for the next text field.
        while get_char_pressed().is_some() {}
        self.apply(go)
    }

    fn apply(&mut self, go: Go) -> bool {
        match go {
            Go::Stay => {}
            Go::Page(p) => self.page = Some(*p),
            Go::Resume => self.page = None,
            Go::NewGame(seed_text, size) => self.start_new(seed_text, None, size),
            Go::Demo(sc) => {
                // The demos are laid out for and described on the default map.
                self.start_new("7".into(), Some(sc), World::DEFAULT_MAP_SIZE);
                for _ in 0..3000 {
                    self.game.step_sim();
                }
                let hint = if sc == Scenario::Economy {
                    "Demo economy: baseline settlement running — build a Works office (B -> Logistics) or press F to walk."
                        .to_owned()
                } else {
                    format!(
                        "{}: click the Works office to view the settlement issue overview (F to walk).",
                        sc.title()
                    )
                };
                self.game.say(hint);
            }
            Go::Load(slot) => {
                if let Err(e) = self.load(slot) {
                    match &mut self.page {
                        Some(Page::Load(sl)) => sl.error = Some(format!("Can't load: {e}")),
                        _ => self.note = Some((format!("Can't load: {e}"), clock::now() + 6.0)),
                    }
                }
            }
            Go::Save(slot, name) => match self.save(slot, name) {
                Ok(name) => {
                    self.page = None;
                    self.game.say(format!(
                        "Saved \"{name}\" in {}",
                        slot.label().to_lowercase()
                    ));
                }
                Err(e) => {
                    if let Some(Page::Save(sl)) = &mut self.page {
                        sl.error = Some(format!("Can't save: {e}"));
                    }
                }
            },
            Go::Delete(slot) => {
                saves::delete(slot);
                if let Some(Page::Load(sl)) = &mut self.page {
                    sl.list = saves::list();
                    sl.preview = None;
                    sl.confirm_delete = false;
                }
            }
            Go::Quit => {
                self.autosave(false);
                return false;
            }
        }
        true
    }

    // ------------------------------------------------------------ games

    fn open_main(&mut self) {
        self.page = Some(self.main());
    }

    /// The start menu (with the latest save for Continue), or the game menu during a game.
    fn main(&self) -> Page {
        Page::Main(if self.session.is_none() {
            saves::latest()
        } else {
            None
        })
    }

    fn start_new(&mut self, seed_text: String, demo: Option<Scenario>, size: u32) {
        self.autosave(false);
        let seed_text = seed_text.trim().to_owned();
        let seed = if seed_text.is_empty() {
            STANDARD_SEED
        } else {
            saves::seed_from_text(&seed_text)
        };
        let mut world = World::with_size(seed, size);
        if demo.is_none() {
            self.map_size = size;
        }
        if let Some(sc) = demo {
            scenario::build_scenario(&mut world, sc);
        }
        self.game.reset(world);
        let name = match (demo, seed_text.is_empty()) {
            (Some(sc), _) => sc.title().to_owned(),
            (None, true) => "Standard map".to_owned(),
            (None, false) => format!("Seed {seed_text}"),
        };
        self.session = Some(Session {
            name,
            seed_text,
            preview: false,
        });
        self.page = None;
        self.since_save = 0.0;
    }

    fn load(&mut self, slot: Slot) -> Result<(), String> {
        let (meta, world) = saves::load(slot)?;
        // Keep the game being left in the autosave, unless that is the save being loaded.
        if slot != Slot::Auto {
            self.autosave(false);
        }
        self.game.reset(world);
        let g = &mut self.game;
        if meta.cam != (0.0, 0.0) {
            g.view.cam = vec2(meta.cam.0, meta.cam.1);
        }
        g.view.zoom = meta.zoom.clamp(0.5, 3.5);
        g.speed = meta.speed.clamp(1, 16);
        g.say(format!(
            "Loaded \"{}\" ({} played)",
            meta.name,
            saves::game_time(meta.tick)
        ));
        self.session = Some(Session {
            name: meta.name,
            seed_text: meta.seed_text,
            preview: false,
        });
        self.page = None;
        self.since_save = 0.0;
        Ok(())
    }

    /// Keep the game that is on out of every save slot. A game started or loaded after it saves
    /// as usual.
    pub fn preview_only(&mut self) {
        if let Some(s) = &mut self.session {
            s.preview = true;
        }
    }

    /// Save into `slot` under `name` (the game's name if empty); returns the name used.
    fn save(&mut self, slot: Slot, name: String) -> Result<String, String> {
        let session = self.session.as_ref().ok_or("no game to save")?;
        if session.preview {
            return Err("this is an art preview (--dig-stage)".into());
        }
        let name = if name.trim().is_empty() {
            session.name.clone()
        } else {
            name.trim().to_owned()
        };
        saves::save(slot, &self.meta(name.clone()), &self.game.world)?;
        if let Some(s) = &mut self.session {
            s.name = name.clone();
        }
        Ok(name)
    }

    fn meta(&self, name: String) -> Meta {
        let g = &self.game;
        Meta {
            name,
            saved: store::now(),
            seed: g.world.seed,
            seed_text: self
                .session
                .as_ref()
                .map(|s| s.seed_text.clone())
                .unwrap_or_default(),
            size: (g.world.map.w, g.world.map.h),
            tick: g.world.tick,
            buildings: g.world.buildings.len(),
            cam: (g.view.cam.x, g.view.cam.y),
            zoom: g.view.zoom,
            speed: g.speed,
        }
    }

    /// Write the game to the autosave slot (`show`: say so in the corner).
    fn autosave(&mut self, show: bool) {
        self.since_save = 0.0;
        let Some(name) = self
            .session
            .as_ref()
            .filter(|s| self.saving && !s.preview)
            .map(|s| s.name.clone())
        else {
            return;
        };
        match saves::save(Slot::Auto, &self.meta(name), &self.game.world) {
            Ok(()) if show => self.note = Some(("Autosaved".into(), clock::now() + 2.0)),
            Ok(()) => {}
            Err(e) => self.note = Some((format!("Autosave failed: {e}"), clock::now() + 6.0)),
        }
    }

    fn tick_autosave(&mut self) {
        if self.options.autosave == 0 || self.game.paused {
            return;
        }
        self.since_save += f64::from(clock::dt());
        if self.since_save >= self.options.autosave as f64 * 60.0 {
            self.autosave(true);
        }
    }

    fn save_options(&self) {
        if self.saving {
            self.options.save();
        }
    }

    fn draw_note(&self) {
        let Some((text, until)) = &self.note else {
            return;
        };
        if clock::now() > *until {
            return;
        }
        let s = self.game.view.ui;
        let fs = 16.0 * s;
        let w = text_width(text, fs) + 20.0 * s;
        let r = Rect::new(
            screen_width() - w - 8.0 * s,
            crate::TOP_BAR * s + 8.0 * s,
            w,
            28.0 * s,
        );
        draw_rectangle(r.x, r.y, r.w, r.h, PANEL);
        centered(
            text,
            r,
            fs,
            if text.starts_with("Autosave failed") {
                WARN
            } else {
                DIM
            },
        );
    }

    // ------------------------------------------------------------ pages

    fn page_ui(&mut self, page: &mut Page) -> Go {
        let (sw, sh) = (screen_width(), screen_height());
        let shade = if self.session.is_some() { 0.55 } else { 0.25 };
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.02, 0.04, shade));
        let now = clock::now();
        let tap = touches()
            .into_iter()
            .find(|t| t.phase == TouchPhase::Started);
        if tap.is_some() {
            self.last_tap = now;
        }
        let mouse_click = is_mouse_button_pressed(MouseButton::Left) && now - self.last_tap > 0.35;
        let ui = Ui {
            s: self
                .game
                .view
                .scale
                .min(sw / 1000.0)
                .min(sh / 680.0)
                .max(0.45),
            mouse: tap
                .as_ref()
                .map_or_else(|| mouse_position().into(), |t| t.position),
            click: tap.is_some() || mouse_click,
        };
        if is_key_pressed(KeyCode::Escape) {
            return match page {
                Page::Main(_) if self.session.is_some() => Go::Resume,
                Page::Main(_) => Go::Stay,
                _ => Go::Page(Box::new(self.main())),
            };
        }
        match page {
            Page::Main(latest) => self.main_page(&ui, latest.as_ref()),
            Page::Demos => self.demos_page(&ui),
            Page::New(ng) => self.new_page(&ui, ng),
            Page::Load(sl) => self.slots_page(&ui, sl, false),
            Page::Save(sl) => self.slots_page(&ui, sl, true),
            Page::Options => self.options_page(&ui),
        }
    }

    fn main_page(&mut self, ui: &Ui, latest: Option<&SlotInfo>) -> Go {
        let s = ui.s;
        let native = cfg!(not(target_arch = "wasm32"));
        let in_game = self.session.is_some();
        type Item = (&'static str, bool, fn() -> Go);
        let mut items: Vec<Item> = if in_game {
            vec![
                ("Resume", true, || Go::Resume),
                ("Demos", true, || Go::Page(Box::new(Page::Demos))),
                ("Save game", true, || {
                    Go::Page(Box::new(Page::Save(Slots::new(true))))
                }),
                ("Load game", true, || {
                    Go::Page(Box::new(Page::Load(Slots::new(false))))
                }),
                ("New game", true, || Go::Stay),
                ("Options", true, || Go::Page(Box::new(Page::Options))),
            ]
        } else {
            vec![
                ("Continue", latest.is_some(), || Go::Stay),
                ("Demos", true, || Go::Page(Box::new(Page::Demos))),
                ("New game", true, || Go::Stay),
                ("Load game", true, || {
                    Go::Page(Box::new(Page::Load(Slots::new(false))))
                }),
                ("Options", true, || Go::Page(Box::new(Page::Options))),
            ]
        };
        if native {
            items.push(("Quit", true, || Go::Quit));
        }
        let (bw, bh, gap) = (300.0 * s, 44.0 * s, 10.0 * s);
        let w = bw + 60.0 * s;
        let footer = if latest.is_some_and(|l| l.meta.is_some()) {
            44.0 * s
        } else {
            16.0 * s
        };
        let h = 128.0 * s + items.len() as f32 * (bh + gap) + footer;
        let p = panel(w, h);

        let title = "Roadfolk";
        let fs = 58.0 * s;
        draw_text_px(
            title,
            p.x + (p.w - text_width(title, fs)) / 2.0,
            p.y + 70.0 * s,
            fs,
            TITLE,
        );
        let sub = match &self.session {
            Some(sess) => format!(
                "{}  ·  {}",
                sess.name,
                saves::game_time(self.game.world.tick)
            ),
            None => "a road-economy game".to_owned(),
        };
        let sub = fit_text(&sub, p.w - 40.0 * s, 17.0 * s);
        draw_text_px(
            &sub.0,
            p.x + (p.w - text_width(&sub.0, sub.1)) / 2.0,
            p.y + 100.0 * s,
            sub.1,
            DIM,
        );

        let mut go = Go::Stay;
        let mut y = p.y + 128.0 * s;
        for (label, enabled, action) in items {
            let r = Rect::new(p.x + (p.w - bw) / 2.0, y, bw, bh);
            if ui.button(
                r,
                label,
                enabled,
                label == "Resume" || (label == "Continue" && enabled),
            ) {
                go = if label == "Continue" {
                    match latest {
                        Some(info) => Go::Load(info.slot),
                        None => Go::Stay,
                    }
                } else if label == "New game" {
                    Go::Page(Box::new(Page::New(NewGame::new(self.map_size))))
                } else {
                    action()
                };
            }
            y += bh + gap;
        }
        if let Some(meta) = latest.and_then(|l| l.meta.as_ref()) {
            let line = format!(
                "Last saved: {}  ·  {}",
                meta.name,
                saves::ago(meta.saved, store::now())
            );
            let (line, fs) = fit_text(&line, p.w - 40.0 * s, 15.0 * s);
            draw_text_px(
                &line,
                p.x + (p.w - text_width(&line, fs)) / 2.0,
                y + 18.0 * s,
                fs,
                DIM,
            );
        }
        if !in_game
            && is_key_pressed(KeyCode::Enter)
            && let Some(info) = latest
        {
            return Go::Load(info.slot);
        }
        go
    }

    fn demos_page(&mut self, ui: &Ui) -> Go {
        let s = ui.s;
        let demos = [
            (
                Scenario::Bottleneck,
                "Bottleneck junction",
                "Single funnel flag hits 8/8 full & blocks carriers",
            ),
            (
                Scenario::Disconnected,
                "Disconnected site",
                "Starter village + unlinked Bakery (lay 1 road)",
            ),
            (
                Scenario::LongRoad,
                "Long unsplit road",
                "Distant cluster over one 10+ step spine road",
            ),
            (
                Scenario::Shortage,
                "Stock shortage",
                "Connected sites run HQ out of stone (no Quarry)",
            ),
            (
                Scenario::Economy,
                "Balanced economy",
                "Healthy 15-building baseline with split roads",
            ),
        ];
        let bw = (420.0 * s).min(screen_width() - 60.0 * s);
        let bh = 54.0 * s;
        let gap = 10.0 * s;
        let w = bw + 48.0 * s;
        let h = 112.0 * s + demos.len() as f32 * (bh + gap) + 56.0 * s;
        let p = panel(w, h);

        let title = "Transport Demos";
        let fs = 36.0 * s;
        draw_text_px(
            title,
            p.x + (p.w - text_width(title, fs)) / 2.0,
            p.y + 52.0 * s,
            fs,
            TITLE,
        );
        let sub = "Stress demos start on seed 7 (warmed up) with a Works office ready to visit";
        let (sub, sfs) = fit_text(sub, p.w - 32.0 * s, 15.0 * s);
        draw_text_px(
            &sub,
            p.x + (p.w - text_width(&sub, sfs)) / 2.0,
            p.y + 82.0 * s,
            sfs,
            DIM,
        );

        let mut go = Go::Stay;
        let mut y = p.y + 104.0 * s;
        for (sc, label, desc) in demos {
            let r = Rect::new(p.x + (p.w - bw) / 2.0, y, bw, bh);
            let hover = r.contains(ui.mouse);
            draw_rectangle(
                r.x,
                r.y,
                r.w,
                r.h,
                if hover { BUTTON_HOVER } else { BUTTON },
            );
            draw_rectangle_lines(
                r.x,
                r.y,
                r.w,
                r.h,
                s.max(1.0),
                if hover { BUTTON_ON } else { BUTTON_EDGE },
            );
            draw_text_px(label, r.x + 14.0 * s, r.y + 23.0 * s, 19.0 * s, TEXT);
            let (dtext, dfs) = fit_text(desc, r.w - 28.0 * s, 14.0 * s);
            draw_text_px(&dtext, r.x + 14.0 * s, r.y + 44.0 * s, dfs, DIM);
            if hover && ui.click {
                go = Go::Demo(sc);
            }
            y += bh + gap;
        }
        let back = Rect::new(
            p.x + (p.w - 140.0 * s) / 2.0,
            y + 6.0 * s,
            140.0 * s,
            38.0 * s,
        );
        if ui.button(back, "Back", true, false) {
            go = Go::Page(Box::new(self.main()));
        }
        go
    }

    fn new_page(&mut self, ui: &Ui, ng: &mut NewGame) -> Go {
        let s = ui.s;
        let p = panel(
            (980.0 * s).min(screen_width() - 24.0),
            (600.0 * s).min(screen_height() - 24.0),
        );
        let pad = 26.0 * s;
        let (x, lw) = (p.x + pad, 330.0 * s);
        draw_text_px("New game", x, p.y + pad + 26.0 * s, 32.0 * s, TITLE);

        // Standard or random map.
        let mut y = p.y + pad + 50.0 * s;
        let half = (lw - 10.0 * s) / 2.0;
        if ui.button(
            Rect::new(x, y, half, 40.0 * s),
            "Standard map",
            true,
            !ng.random,
        ) {
            ng.random = false;
        }
        if ui.button(
            Rect::new(x + half + 10.0 * s, y, half, 40.0 * s),
            "Random map",
            true,
            ng.random,
        ) {
            ng.random = true;
        }
        y += 64.0 * s;
        let about = if ng.random {
            "A map grown from a seed. Type any number or word, or roll a new one; the same seed always makes the same map, so share it to share the map."
        } else {
            "The usual start (seed 42): the same map every time. Every map has a mountain with coal, iron, gold and granite and a lake within reach of the headquarters."
        };
        for line in wrap(about, lw, 16.0 * s) {
            draw_text_px(&line, x, y, 16.0 * s, DIM);
            y += 21.0 * s;
        }
        y += 14.0 * s;

        // Map size: the same seed makes a different map on each size.
        draw_text_px("Map size", x, y + 4.0 * s, 16.0 * s, TEXT);
        y += 12.0 * s;
        let third = (lw - 20.0 * s) / 3.0;
        for (i, size) in World::MAP_SIZES.into_iter().enumerate() {
            let r = Rect::new(x + i as f32 * (third + 10.0 * s), y, third, 38.0 * s);
            if ui.button(r, &format!("{size} × {size}"), true, ng.size == size) {
                ng.size = size;
            }
        }
        y += 60.0 * s;

        if ng.random {
            // Ctrl+C copies the seed; typing and Ctrl+V edit it.
            let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
            if ctrl && is_key_pressed(KeyCode::C) {
                store::copy_text(ng.seed.text.trim());
                ng.copied = clock::now();
            }
            ng.seed.edit(true);
            draw_text_px("Seed", x, y + 4.0 * s, 16.0 * s, TEXT);
            y += 12.0 * s;
            ng.seed
                .draw(Rect::new(x, y, lw, 42.0 * s), s, "Type a seed");
            y += 52.0 * s;
            if ui.button(Rect::new(x, y, half, 38.0 * s), "New seed", true, false) {
                ng.seed.text = saves::random_seed().to_string();
            }
            let copied = clock::now() - ng.copied < 1.5;
            let has_seed = !ng.seed.text.trim().is_empty();
            if ui.button(
                Rect::new(x + half + 10.0 * s, y, half, 38.0 * s),
                if copied { "Copied" } else { "Copy" },
                has_seed,
                copied,
            ) {
                store::copy_text(ng.seed.text.trim());
                ng.copied = clock::now();
            }
            y += 52.0 * s;
            draw_text_px(
                "Ctrl+V pastes a seed, Ctrl+C copies it",
                x,
                y,
                14.0 * s,
                DIM,
            );
        }

        // The map the seed makes.
        let seed = if !ng.random {
            Some(STANDARD_SEED)
        } else if ng.seed.text.trim().is_empty() {
            None
        } else {
            Some(saves::seed_from_text(&ng.seed.text))
        };
        if let Some(key) = seed
            .map(|sd| (sd, ng.size))
            .filter(|&key| ng.preview.as_ref().is_none_or(|(old, _)| *old != key))
        {
            ng.preview = Some((key, Preview::of(&World::with_size(key.0, key.1))));
        }
        let px = x + lw + pad;
        let area = Rect::new(
            px,
            p.y + pad,
            p.right() - pad - px,
            p.h - 2.0 * pad - 30.0 * s,
        );
        if let Some(((sd, size), preview)) = &ng.preview {
            let fitted = preview.fit(area);
            preview.draw(area, clock::now() as f32);
            let caption = match seed {
                Some(_) if ng.random && ng.seed.text.trim().parse::<u64>().is_ok() => {
                    format!("Seed {sd}  ·  {size} × {size}")
                }
                Some(_) if ng.random => format!(
                    "Seed \"{}\"  (map number {sd})  ·  {size} × {size}",
                    ng.seed.text.trim()
                ),
                Some(_) => format!("Standard map  ·  {size} × {size}"),
                None => "Type a seed to see its map".to_owned(),
            };
            let (caption, fs) = fit_text(&caption, area.w, 16.0 * s);
            draw_text_px(&caption, fitted.x, fitted.bottom() + 22.0 * s, fs, TEXT);
            let (summary, fs) = fit_text(&preview.summary, area.w, 14.0 * s);
            draw_text_px(&summary, fitted.x, fitted.bottom() + 40.0 * s, fs, DIM);
        }

        let by = p.bottom() - pad - 44.0 * s;
        let can_start = seed.is_some();
        let start = ui.button(
            Rect::new(x, by, half, 44.0 * s),
            "Start game",
            can_start,
            can_start,
        );
        if ui.button(
            Rect::new(x + half + 10.0 * s, by, half, 44.0 * s),
            "Back",
            true,
            false,
        ) {
            return Go::Page(Box::new(self.main()));
        }
        if can_start
            && (start || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter))
        {
            return Go::NewGame(
                if ng.random {
                    ng.seed.text.clone()
                } else {
                    String::new()
                },
                ng.size,
            );
        }
        Go::Stay
    }

    fn slots_page(&mut self, ui: &Ui, sl: &mut Slots, saving: bool) -> Go {
        let s = ui.s;
        let p = panel(
            (980.0 * s).min(screen_width() - 24.0),
            (620.0 * s).min(screen_height() - 24.0),
        );
        let pad = 26.0 * s;
        let (x, lw) = (p.x + pad, 420.0 * s);
        draw_text_px(
            if saving { "Save game" } else { "Load game" },
            x,
            p.y + pad + 26.0 * s,
            32.0 * s,
            TITLE,
        );

        // Keyboard: up and down pick a slot.
        let n = sl.list.len();
        let mut picked = None;
        if is_key_pressed(KeyCode::Down) {
            picked = Some((sl.selected + 1).min(n - 1));
        }
        if is_key_pressed(KeyCode::Up) {
            picked = Some(sl.selected.saturating_sub(1));
        }

        // The slot list.
        let top = p.y + pad + 48.0 * s;
        // Room below the list: buttons, the error line and (when saving) the labelled name field.
        let bottom_room = if saving { 186.0 * s } else { 100.0 * s };
        let gap = 6.0 * s;
        let row_h = ((p.bottom() - bottom_room - top) / n as f32 - gap).min(52.0 * s);
        let now = store::now();
        let mut go = Go::Stay;
        for (i, info) in sl.list.iter().enumerate() {
            let r = Rect::new(x, top + i as f32 * (row_h + gap), lw, row_h);
            let hover = r.contains(ui.mouse);
            let bg = if i == sl.selected {
                Color::new(BUTTON_ON.r * 0.6, BUTTON_ON.g * 0.6, BUTTON_ON.b * 0.6, 1.0)
            } else if hover {
                BUTTON_HOVER
            } else {
                BUTTON
            };
            draw_rectangle(r.x, r.y, r.w, r.h, bg);
            draw_rectangle_lines(r.x, r.y, r.w, r.h, s.max(1.0), BUTTON_EDGE);
            let (line1, line2, warn) = match &info.meta {
                None => (info.slot.label(), "Empty".to_owned(), false),
                Some(m) => {
                    let detail = match &info.problem {
                        Some(problem) => problem.clone(),
                        None => format!(
                            "Seed {}  ·  {} × {}  ·  {} played  ·  {} buildings  ·  {}",
                            m.seed_label(),
                            m.size.0,
                            m.size.1,
                            saves::game_time(m.tick),
                            m.buildings,
                            saves::ago(m.saved, now)
                        ),
                    };
                    (
                        format!("{}  ·  {}", info.slot.label(), m.name),
                        detail,
                        info.problem.is_some(),
                    )
                }
            };
            let fs1 = (17.0 * s).min(row_h * 0.38);
            let fs2 = (14.0 * s).min(row_h * 0.3);
            let (line1, fs1) = fit_text(&line1, r.w - 20.0 * s, fs1);
            let (line2, fs2) = fit_text(&line2, r.w - 20.0 * s, fs2);
            draw_text_px(&line1, r.x + 10.0 * s, r.y + row_h * 0.45, fs1, TEXT);
            draw_text_px(
                &line2,
                r.x + 10.0 * s,
                r.y + row_h * 0.82,
                fs2,
                if warn { WARN } else { DIM },
            );
            if hover && ui.click {
                let double = sl.last_click.0 == i && clock::now() - sl.last_click.1 < 0.4;
                sl.last_click = (i, clock::now());
                picked = Some(i);
                if double && !saving && info.loadable() {
                    go = Go::Load(info.slot);
                }
            }
        }
        if let Some(i) = picked.filter(|&i| i != sl.selected) {
            sl.selected = i;
            sl.confirm_delete = false;
            sl.error = None;
            if saving && let Some(m) = &sl.list[i].meta {
                sl.name.text = m.name.clone();
            }
        }
        let info = sl.list[sl.selected].clone();

        // The selected save's map (saving into an empty slot: the game's).
        if sl.preview.as_ref().is_none_or(|(i, _)| *i != sl.selected) {
            let preview = if info.loadable() {
                saves::load(info.slot).map(|(_, w)| Preview::of(&w))
            } else if saving && info.meta.is_none() {
                Ok(Preview::of(&self.game.world))
            } else {
                Err(info.problem.clone().unwrap_or_else(|| "Empty slot".into()))
            };
            sl.preview = Some((sl.selected, preview));
        }
        let px = x + lw + pad;
        let area = Rect::new(
            px,
            p.y + pad + 30.0 * s,
            p.right() - pad - px,
            p.h - 2.0 * pad - 90.0 * s,
        );
        let caption = match (&info.meta, saving) {
            (Some(_), true) => "In this slot now (saving replaces it)",
            (None, true) => "Your game",
            _ => "",
        };
        if !caption.is_empty() {
            draw_text_px(caption, px, p.y + pad + 20.0 * s, 16.0 * s, DIM);
        }
        match &sl.preview {
            Some((_, Ok(preview))) => {
                let fitted = preview.fit(area);
                preview.draw(area, clock::now() as f32);
                let (summary, fs) = fit_text(&preview.summary, area.w, 14.0 * s);
                draw_text_px(&summary, fitted.x, fitted.bottom() + 24.0 * s, fs, DIM);
            }
            Some((_, Err(why))) => centered(why, area, 18.0 * s, DIM),
            None => {}
        }

        // Name, buttons and errors.
        let by = p.bottom() - pad - 44.0 * s;
        let bw = (lw - 20.0 * s) / 3.0;
        if let Some(err) = &sl.error {
            let (err, fs) = fit_text(err, p.w - 2.0 * pad, 15.0 * s);
            draw_text_px(&err, x, by - 12.0 * s, fs, WARN);
        }
        if saving {
            sl.name.edit(false);
            let ny = by - 70.0 * s;
            draw_text_px("Name", x, ny - 6.0 * s, 15.0 * s, DIM);
            sl.name
                .draw(Rect::new(x, ny, lw, 40.0 * s), s, "Name of the save");
            let label = if info.meta.is_some() {
                "Overwrite"
            } else {
                "Save"
            };
            let enter = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter);
            if ui.button(
                Rect::new(x, by, bw * 2.0 + 10.0 * s, 44.0 * s),
                label,
                true,
                true,
            ) || enter
            {
                go = Go::Save(info.slot, sl.name.text.clone());
            }
        } else {
            let enter = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter);
            if ui.button(
                Rect::new(x, by, bw, 44.0 * s),
                "Load",
                info.loadable(),
                info.loadable(),
            ) || (enter && info.loadable())
            {
                go = Go::Load(info.slot);
            }
            let label = if sl.confirm_delete {
                "Really delete?"
            } else {
                "Delete"
            };
            if ui.button(
                Rect::new(x + bw + 10.0 * s, by, bw, 44.0 * s),
                label,
                info.meta.is_some(),
                sl.confirm_delete,
            ) {
                if sl.confirm_delete {
                    go = Go::Delete(info.slot);
                } else {
                    sl.confirm_delete = true;
                }
            }
        }
        if ui.button(
            Rect::new(x + 2.0 * (bw + 10.0 * s), by, bw, 44.0 * s),
            "Back",
            true,
            false,
        ) {
            return Go::Page(Box::new(self.main()));
        }
        go
    }

    fn options_page(&mut self, ui: &Ui) -> Go {
        let s = ui.s;
        let pad = 26.0 * s;
        let w = (560.0 * s).min(screen_width() - 16.0);
        let notes = [format!("Saves are kept in {}.", store::location())];
        let lines: Vec<String> = notes
            .iter()
            .flat_map(|n| wrap(n, w - 2.0 * pad, 14.0 * s))
            .collect();
        let h = pad
            + 66.0 * s
            + 2.0 * 52.0 * s
            + lines.len() as f32 * 19.0 * s
            + 16.0 * s
            + 44.0 * s
            + pad;
        let p = panel(w, h);
        draw_text_px("Options", p.x + pad, p.y + pad + 26.0 * s, 32.0 * s, TITLE);
        let o = self.options;
        let scale_name = |sc: Option<f32>| match sc {
            Some(v) => format!("{:.0}%", v * 100.0),
            None => format!("Auto ({:.0}%)", detect_scale(None, None) * 100.0),
        };
        let rows: [(&str, String); 2] = [
            ("Display scale", scale_name(o.scale)),
            (
                "Autosave",
                if o.autosave == 0 {
                    "Off".into()
                } else {
                    format!("Every {} min", o.autosave)
                },
            ),
        ];
        let mut y = p.y + pad + 60.0 * s;
        let (bw, vw) = (38.0 * s, 200.0 * s);
        let vx = p.right() - pad - 2.0 * bw - vw - 12.0 * s;
        let mut step = None;
        for (i, (label, value)) in rows.iter().enumerate() {
            draw_text_px(label, p.x + pad, y + 26.0 * s, 18.0 * s, TEXT);
            if ui.button(Rect::new(vx, y, bw, 38.0 * s), "<", true, false) {
                step = Some((i, -1));
            }
            centered(
                value,
                Rect::new(vx + bw + 6.0 * s, y, vw, 38.0 * s),
                18.0 * s,
                TEXT,
            );
            if ui.button(
                Rect::new(vx + bw + vw + 12.0 * s, y, bw, 38.0 * s),
                ">",
                true,
                false,
            ) {
                step = Some((i, 1));
            }
            y += 52.0 * s;
        }
        if let Some((row, dir)) = step {
            self.change_option(row, dir);
        }
        y += 6.0 * s;
        for line in &lines {
            draw_text_px(line, p.x + pad, y, 14.0 * s, DIM);
            y += 19.0 * s;
        }
        if ui.button(
            Rect::new(p.x + pad, p.bottom() - pad - 44.0 * s, 160.0 * s, 44.0 * s),
            "Back",
            true,
            false,
        ) {
            return Go::Page(Box::new(self.main()));
        }
        Go::Stay
    }

    /// Step option `row` one choice forward (`dir` 1) or back (-1), apply it and remember it.
    fn change_option(&mut self, row: usize, dir: i32) {
        fn cycle<T: PartialEq + Copy>(all: &[T], now: T, dir: i32) -> T {
            let i = all.iter().position(|&x| x == now).unwrap_or(0) as i32;
            all[(i + dir).rem_euclid(all.len() as i32) as usize]
        }
        let o = &mut self.options;
        match row {
            0 => {
                o.scale = cycle(&SCALES, o.scale, dir);
                self.game.view.scale = o.scale.unwrap_or_else(|| detect_scale(None, None));
            }
            _ => o.autosave = cycle(&AUTOSAVE_CHOICES, o.autosave, dir),
        }
        self.save_options();
    }
}

impl NewGame {
    fn new(size: u32) -> NewGame {
        NewGame {
            random: true,
            seed: Field::new(saves::random_seed().to_string(), SEED_MAX),
            size,
            preview: None,
            copied: -10.0,
        }
    }
}

impl Slots {
    fn new(saving: bool) -> Slots {
        let list: Vec<SlotInfo> = saves::list()
            .into_iter()
            .filter(|i| !saving || i.slot != Slot::Auto)
            .collect();
        // Loading: start on the newest save. Saving: on the first empty slot, else the oldest.
        let age = |i: &SlotInfo| i.meta.as_ref().map(|m| m.saved);
        let selected = if saving {
            list.iter()
                .position(|i| i.meta.is_none())
                .unwrap_or_else(|| {
                    (0..list.len())
                        .min_by(|&a, &b| {
                            age(&list[a])
                                .unwrap_or(0.0)
                                .total_cmp(&age(&list[b]).unwrap_or(0.0))
                        })
                        .unwrap_or(0)
                })
        } else {
            (0..list.len())
                .filter(|&i| list[i].loadable())
                .max_by(|&a, &b| {
                    age(&list[a])
                        .unwrap_or(0.0)
                        .total_cmp(&age(&list[b]).unwrap_or(0.0))
                })
                .unwrap_or(0)
        };
        let name = list[selected]
            .meta
            .as_ref()
            .map(|m| m.name.clone())
            .unwrap_or_default();
        Slots {
            list,
            selected,
            name: Field::new(name, NAME_MAX),
            preview: None,
            confirm_delete: false,
            last_click: (usize::MAX, 0.0),
            error: None,
        }
    }
}

// ------------------------------------------------------------ widgets

/// Layout scale and this frame's mouse.
struct Ui {
    s: f32,
    mouse: Vec2,
    click: bool,
}

impl Ui {
    /// A button; true when clicked. `on` marks the main choice (or the selected toggle).
    fn button(&self, r: Rect, label: &str, enabled: bool, on: bool) -> bool {
        let hover = enabled && r.contains(self.mouse);
        let bg = match (enabled, on, hover) {
            (false, ..) => DISABLED,
            (true, true, true) => {
                Color::new(BUTTON_ON.r * 1.1, BUTTON_ON.g * 1.1, BUTTON_ON.b * 1.1, 1.0)
            }
            (true, true, false) => BUTTON_ON,
            (true, false, true) => BUTTON_HOVER,
            (true, false, false) => BUTTON,
        };
        draw_rectangle(r.x, r.y, r.w, r.h, bg);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, self.s.max(1.0), BUTTON_EDGE);
        let (label, fs) = fit_text(label, r.w - 12.0 * self.s, (19.0 * self.s).min(r.h * 0.5));
        centered(&label, r, fs, if enabled { TEXT } else { DIM });
        hover && self.click
    }
}

/// A one-line text field that always has the keyboard while its page is open.
struct Field {
    text: String,
    max: usize,
    /// When Backspace went down, for key repeat.
    held: Option<f64>,
}

impl Field {
    fn new(text: String, max: usize) -> Field {
        Field {
            text,
            max,
            held: None,
        }
    }

    fn push(&mut self, c: char) {
        if !c.is_control() && self.text.chars().count() < self.max {
            self.text.push(c);
        }
    }

    /// Typing, pasting, Backspace (held repeats; with Ctrl it clears). `seed`: no spaces at the ends.
    fn edit(&mut self, seed: bool) {
        while let Some(c) = get_char_pressed() {
            if !(seed && c == ' ' && self.text.is_empty()) {
                self.push(c);
            }
        }
        if let Some(text) = store::pasted() {
            let text = if seed { text.trim().to_owned() } else { text };
            text.chars().for_each(|c| self.push(c));
        }
        let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
        let now = clock::now();
        if is_key_pressed(KeyCode::Backspace) {
            self.held = Some(now);
            if ctrl {
                self.text.clear();
            } else {
                self.text.pop();
            }
        } else if is_key_down(KeyCode::Backspace) {
            if self.held.is_some_and(|t| now - t > 0.45) {
                self.text.pop();
                self.held = Some(now - 0.41);
            }
        } else {
            self.held = None;
        }
    }

    fn draw(&self, r: Rect, s: f32, placeholder: &str) {
        draw_rectangle(r.x, r.y, r.w, r.h, FIELD);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, (1.5 * s).max(1.0), BUTTON_ON);
        let fs = (20.0 * s).min(r.h * 0.55);
        let base = r.y + r.h * 0.5 + fs * 0.33;
        if self.text.is_empty() {
            draw_text_px(placeholder, r.x + 10.0 * s, base, fs, DIM);
        }
        draw_text_px(&self.text, r.x + 10.0 * s, base, fs, TEXT);
        if (clock::now() * 2.0) as i64 % 2 == 0 {
            let cx = r.x + 10.0 * s + text_width(&self.text, fs) + 2.0 * s;
            draw_line(
                cx,
                r.y + r.h * 0.22,
                cx,
                r.bottom() - r.h * 0.22,
                (1.5 * s).max(1.0),
                TEXT,
            );
        }
    }
}

/// A centred panel of `w` × `h` (never larger than the screen).
fn panel(w: f32, h: f32) -> Rect {
    let (w, h) = (w.min(screen_width() - 16.0), h.min(screen_height() - 16.0));
    let r = Rect::new(
        ((screen_width() - w) / 2.0).round(),
        ((screen_height() - h) / 2.0).round(),
        w,
        h,
    );
    draw_rectangle(
        r.x,
        r.y,
        r.w,
        r.h,
        Color::new(PANEL.r, PANEL.g, PANEL.b, 0.94),
    );
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5, BUTTON_EDGE);
    r
}

/// Text centred in `r`.
fn centered(text: &str, r: Rect, fs: f32, c: Color) {
    let dims = measure_text(text, None, fs.round().max(1.0) as u16, 1.0);
    draw_text_px(
        text,
        r.x + (r.w - dims.width) / 2.0,
        r.y + (r.h - dims.height) / 2.0 + dims.offset_y,
        fs,
        c,
    );
}

/// `text` at size `fs`, made smaller (down to 70%) and then shortened with "…" until it fits `w`.
fn fit_text(text: &str, w: f32, fs: f32) -> (String, f32) {
    let mut size = fs;
    while text_width(text, size) > w && size > fs * 0.7 {
        size -= 1.0;
    }
    if text_width(text, size) <= w {
        return (text.to_owned(), size);
    }
    let mut cut: String = text.to_owned();
    while !cut.is_empty() && text_width(&format!("{cut}…"), size) > w {
        cut.pop();
    }
    (format!("{}…", cut.trim_end()), size)
}

/// Greedy word wrap to width `w` at size `fs`. A word too long for a line on its own (a file path)
/// is broken after a `/` or `\` where possible, else anywhere.
fn wrap(text: &str, w: f32, fs: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let next = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if text_width(&next, fs) <= w {
            line = next;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        let mut rest = word;
        while text_width(rest, fs) > w {
            let chars: Vec<(usize, char)> = rest.char_indices().collect();
            let fits = chars
                .iter()
                .take_while(|&&(i, c)| text_width(&rest[..i + c.len_utf8()], fs) <= w)
                .count()
                .max(1);
            let cut = chars[..fits]
                .iter()
                .rposition(|&(_, c)| c == '/' || c == '\\')
                .filter(|&k| k > 0)
                .map_or(fits, |k| k + 1);
            let at = chars.get(cut).map_or(rest.len(), |&(i, _)| i);
            lines.push(rest[..at].to_owned());
            rest = &rest[at..];
        }
        line = rest.to_owned();
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}
