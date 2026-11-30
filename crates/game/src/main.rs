//! Roadfolk POC front-end: draws the `sim` world with macroquad and turns input into sim Commands.
//! All game rules live in the `sim` crate; this file only renders and handles input.

mod art;
mod fx;
mod gfx;
mod mill3d;
mod herds;
mod hud;
mod live3d;
mod menu;
mod pixfolk;
mod preview;
mod roads;
mod saves;
mod shaders;
mod store;
mod voxart;
mod web;
mod walk;

use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use art::Art;
use gfx::Gfx;
use macroquad::prelude::*;
use vox::models::Pose;
use vox::nature::Decor;
use sim::{
    scenario, BuildState, BuildingKind, Command, Deposit, Job, Map, NodeId, Object, Size, Terrain, Walker,
    Ware, WorkerState, World, GRAIN_RIPE, STEP_TICKS, TICKS_PER_SECOND, TREE_MATURE,
};

const TW: f32 = 32.0; // horizontal node spacing (world px)
const TH: f32 = 20.0; // row spacing (squashed for a 2.5D look)
const HS: f32 = 3.0; // pixels per height unit
const TOP_BAR: f32 = 44.0;
const BOTTOM_BAR: f32 = 30.0;
/// Ground offset of a shadow per screen pixel of height (sun in the north-west, late morning).
const SUN_SHADOW: Vec2 = Vec2::new(0.55, 0.38);
const CARRIER_SHIRT: Color = Color::new(230.0 / 255.0, 200.0 / 255.0, 120.0 / 255.0, 1.0);

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Inspect,
    Flag,
    Road,
    Build(BuildingKind),
}

#[derive(Clone, Copy)]
enum Action {
    Tool(Tool),
    /// Open or close the build palette.
    Palette,
    /// Open or close the stock panel.
    Stock,
    /// Cycle the art styles: painted, voxel, smooth, fine, illustrated.
    ArtStyle,
    /// Cycle the building themes: default, desert, asian.
    Theme,
    /// Switch the settlers and animals between pixel art and the style's own.
    Settlers,
    Demo,
    Walk,
    /// Open the game menu (save, load, options...).
    Menu,
    Pause,
    Slower,
    Faster,
}

const MIN_SCALE: f32 = 0.5;
const MAX_SCALE: f32 = 4.0;

struct View {
    cam: Vec2,
    /// User zoom (mouse wheel), independent of display scaling.
    zoom: f32,
    /// Display scale requested by the user / detected from the desktop (1.0 = 96 dpi).
    scale: f32,
    /// Scale actually used for the HUD this frame: `scale`, shrunk if the top bar would not fit.
    ui: f32,
}

impl View {
    /// Effective world-to-screen factor.
    fn z(&self) -> f32 {
        self.zoom * self.scale
    }
    fn center(&self) -> Vec2 {
        vec2(screen_width() / 2.0, (screen_height() + (TOP_BAR - BOTTOM_BAR) * self.ui) / 2.0)
    }
    fn to_screen(&self, w: Vec2) -> Vec2 {
        (w - self.cam) * self.z() + self.center()
    }
    fn to_world(&self, s: Vec2) -> Vec2 {
        (s - self.center()) / self.z() + self.cam
    }
}

enum Sprite {
    Tree(NodeId, u32),
    Rock(NodeId, u8),
    /// A piece of rubble joining neighbouring stone piles (modelled styles only): where it lies on
    /// screen, its scale, which piece, and whether it is a whole pile (the middle of a triangle of
    /// piles) rather than a bed of rubble.
    Rubble(Vec2, f32, u32, bool),
    Field(NodeId, u32),
    /// Decoration on open land (modelled styles only): where it stands on screen, its scale, what
    /// it is, and which one.
    Decor(Vec2, f32, Decor, u32),
    Animal(u32),
    Flag(u32),
    Building(u32),
    Carrier(u32),
    Worker(u32),
}

struct Game {
    world: World,
    walk: Option<walk::Walk>,
    /// The meshes the last walk left, for a quick way back in.
    walk_scene: Option<walk::Scene>,
    view: View,
    tool: Tool,
    road_start: Option<NodeId>,
    speed: u32,
    paused: bool,
    acc: f64,
    msg: Option<(String, f64)>,
    node_pos: Vec<Vec2>,
    gfx: Gfx,
    art: Art,
    hover: Option<NodeId>,
    drag: Option<(Vec2, Vec2, bool)>,
    palette_open: bool,
    stock_open: bool,
    /// Mill sails, sawmill blades and the smelter's fire per building: (angle, angular speed),
    /// eased so they spin up and coast to a stop.
    sails: Vec<(f32, f32)>,
    /// Smoke, steam, sparks, dust and glow over working buildings.
    fx: fx::Fx,
    /// Pigs and donkeys in their pens.
    herds: herds::Herds,
    /// The player asked for the game menu (Esc with nothing to cancel, or the Menu button).
    menu_requested: bool,
}

/// How [`Game::update`] runs this frame.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// The player's turn: input, simulation, everything.
    Play,
    /// Behind a menu over the player's game: nothing moves.
    Frozen,
    /// Behind the start menu: the economy runs on its own while the camera drifts.
    Attract,
}

fn window_conf(size: (i32, i32)) -> Conf {
    Conf {
        window_title: "Roadfolk - road economy POC".to_owned(),
        window_width: size.0,
        window_height: size.1,
        sample_count: 4,
        // The scene renders into a multisampled target, which the browser only offers on WebGL 2.
        platform: macroquad::miniquad::conf::Platform {
            webgl_version: macroquad::miniquad::conf::WebGLVersion::WebGL2,
            ..Default::default()
        },
        ..Default::default()
    }
}

struct Args {
    /// `--seed`: a number or any word (see [`saves::seed_from_text`]); starts that map directly.
    seed: Option<String>,
    demo: bool,
    /// `--continue`: load the most recent save, skipping the start menu.
    resume: bool,
    /// `--menu PAGE`: open this menu page (main, new, load, save, options), e.g. for screenshots.
    menu: Option<String>,
    walk: bool,
    walk_test: bool,
    /// `--walk-lineup DIR`: each live building as the walk draws it, from four sides, one PNG
    /// per kind (`--kinds` picks some), then exit.
    walk_lineup: Option<String>,
    warmup: u64,
    screenshot: Option<String>,
    /// `--screenshot-frame N`: take the screenshot on frame N (10 by default); later frames
    /// show smoke and other effects that take a few seconds to build up.
    screenshot_frame: u32,
    ui_scale: Option<f32>,
    zoom: Option<f32>,
    palette: bool,
    /// `--lineup`: the live models beside their paintings (see `live3d::lineup`).
    lineup: bool,
    /// `--nature`: the lineup shows the trees, stone heaps and fields instead.
    nature: bool,
    stock: bool,
    /// Run the simulation only, print a report, never open a window.
    headless: bool,
    minutes: u32,
    /// Window size (also the virtual screen size for offscreen screenshots).
    size: (i32, i32),
    max_fps: Option<NonZeroU32>,
    /// Take screenshots in a visible window instead of on a virtual display.
    visible: bool,
    /// Start in this art style (`--art smooth`; illustrated for new preferences; `--voxels` is `--art voxel`).
    art: Option<voxart::Style>,
    /// Draw the settlers and animals as pixel art (`--settlers pixel`; `--settlers style` keeps
    /// the art style's own).
    pixel_settlers: bool,
    /// Write every model of the `--art` style (voxel by default) to a PNG sheet and exit (no window).
    voxel_sheet: Option<String>,
    /// Write sample models in each candidate art style to a PNG and exit (no window).
    style_sheet: Option<String>,
    /// Draw the modelled buildings and trees in this theme (`--theme desert`).
    theme: Option<vox::Theme>,
    /// Write a few buildings in every theme (one theme per row) to a PNG and exit (no window).
    theme_sheet: Option<String>,
    /// The buildings for `--theme-sheet` (`--kinds Mill,Well`); a default few if empty.
    kinds: Vec<BuildingKind>,
    /// Write every building and tree in every theme at in-game size to a PNG and exit.
    game_sheet: Option<String>,
    /// Write the wares, flags, fields, decoration, work poses and mill sails in every theme to a
    /// PNG (and at game size to `<name>-game.png`) and exit.
    props_sheet: Option<String>,
}

fn parse_args() -> Args {
    let mut args = Args {
        seed: None,
        demo: false,
        resume: false,
        menu: None,
        walk: false,
        walk_test: false,
        walk_lineup: None,
        warmup: 0,
        screenshot: None,
        screenshot_frame: 10,
        ui_scale: None,
        zoom: None,
        palette: false,
        lineup: false,
        nature: false,
        stock: false,
        headless: false,
        minutes: 20,
        size: (1280, 800),
        max_fps: None,
        visible: false,
        art: None,
        pixel_settlers: true,
        voxel_sheet: None,
        style_sheet: None,
        theme: None,
        theme_sheet: None,
        kinds: Vec::new(),
        game_sheet: None,
        props_sheet: None,
    };
    let mut it = web::args().into_iter().peekable();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--seed" => args.seed = it.next().filter(|v| !v.trim().is_empty()),
            "--walk" => args.walk = true,
            // Native only, as the lineup it draws is written to files.
            #[cfg(not(target_arch = "wasm32"))]
            "--walk-lineup" => { args.walk_lineup = it.next(); args.walk = true; },
            // A native check: in the browser it would stop the game after ten frames.
            #[cfg(not(target_arch = "wasm32"))]
            "--walk-test" => { args.walk_test = true; args.walk = true; },
            "--demo" => args.demo = true,
            "--continue" => args.resume = true,
            "--menu" => args.menu = it.next(),
            "--warmup" => args.warmup = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--screenshot" => args.screenshot = it.next(),
            "--screenshot-frame" => args.screenshot_frame = it.next().and_then(|v| v.parse().ok()).unwrap_or(10).max(1),
            "--ui-scale" => args.ui_scale = it.next().and_then(|v| v.parse().ok()),
            "--zoom" => args.zoom = it.next().and_then(|v| v.parse().ok()),
            "--palette" => args.palette = true,
            "--lineup" => args.lineup = true,
            "--hq" => match it.next_if(|v| !v.starts_with("--")).as_deref() {
                Some("castle") => live3d::HQ_CASTLE.store(true, std::sync::atomic::Ordering::Relaxed),
                Some("tower") => live3d::HQ_CASTLE.store(false, std::sync::atomic::Ordering::Relaxed),
                _ => eprintln!("--hq wants castle or tower"),
            },
            "--nature" => args.nature = true,
            "--debug-parts" => live3d::DEBUG_PARTS.store(true, std::sync::atomic::Ordering::Relaxed),
            "--stock" => args.stock = true,
            "--headless" => args.headless = true,
            "--minutes" => args.minutes = it.next().and_then(|v| v.parse().ok()).unwrap_or(20),
            "--max-fps" => {
                args.max_fps = it.next().and_then(|v| v.parse().ok());
                if args.max_fps.is_none() {
                    eprintln!("--max-fps wants a positive integer");
                }
            }
            "--size" => {
                let v = it.next().unwrap_or_default();
                match v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))) {
                    Some((w, h)) if w >= 320 && h >= 240 => args.size = (w, h),
                    _ => eprintln!("--size wants WIDTHxHEIGHT, e.g. 1600x1000"),
                }
            }
            "--visible" => args.visible = true,
            "--voxels" => args.art = Some(voxart::Style::Voxel),
            "--art" => {
                let v = it.next().unwrap_or_default();
                args.art = voxart::Style::parse(&v);
                if args.art.is_none() {
                    eprintln!("--art wants one of: painted, voxel, smooth, fine, illustrated");
                }
            }
            // A missing value (`?settlers=&demo`) leaves the next flag alone.
            "--settlers" => match it.next_if(|v| !v.starts_with("--")).unwrap_or_default().as_str() {
                "pixel" => args.pixel_settlers = true,
                "style" => args.pixel_settlers = false,
                v => eprintln!("--settlers wants pixel or style, not {v:?}"),
            },
            "--voxel-sheet" => args.voxel_sheet = it.next(),
            "--style-sheet" => args.style_sheet = it.next(),
            "--theme" => {
                let v = it.next().unwrap_or_default();
                args.theme = vox::Theme::parse(&v);
                if args.theme.is_none() {
                    eprintln!("--theme wants one of: default, desert, asian");
                }
            }
            "--theme-sheet" => args.theme_sheet = it.next(),
            "--game-sheet" => args.game_sheet = it.next(),
            "--props-sheet" => args.props_sheet = it.next(),
            "--kinds" => {
                for name in it.next().unwrap_or_default().split(',') {
                    match BuildingKind::ALL.into_iter().find(|k| format!("{k:?}").eq_ignore_ascii_case(name)) {
                        Some(k) => args.kinds.push(k),
                        None => eprintln!("--kinds: no building kind {name:?}"),
                    }
                }
            }
            _ => eprintln!("unknown argument {a}"),
        }
    }
    if args.walk_test && args.seed.is_none() { args.seed = Some("7".into()); }
    if args.lineup {
        let _ = live3d::ONLY_KINDS.set(args.kinds.clone());
        let _ = live3d::NATURE_LINEUP.set(args.nature);
    }
    args
}

/// `--headless`: no window, no GPU. Builds the demo economy (there is no player to build anything)
/// and prints what it makes per in-game minute.
fn run_headless(args: &Args) {
    let seed = saves::seed_from_text(args.seed.as_deref().unwrap_or("42"));
    let mut world = World::new(seed);
    let built = scenario::build_demo_economy(&mut world);
    println!("seed {seed}: demo economy with {} buildings, {} roads", built.len(), world.roads.len());
    if let Err(e) = sim::report::run(&mut world, args.minutes, &mut std::io::stdout().lock()) {
        eprintln!("{e}");
    }
}

/// Screenshots render on a virtual X display (Xvfb) so no window appears and nothing grabs the
/// mouse. Re-runs this binary under `xvfb-run`; returns its exit code, or `None` when we already
/// are the inner run or Xvfb is not installed (then the screenshot uses a normal window).
fn rerun_offscreen(size: (i32, i32)) -> Option<i32> {
    const INNER: &str = "ROADFOLK_OFFSCREEN";
    if std::env::var_os(INNER).is_some() {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let status = std::process::Command::new("xvfb-run")
        .arg("-a")
        .arg("-s")
        .arg(format!("-screen 0 {}x{}x24", size.0, size.1))
        .arg(exe)
        .args(std::env::args_os().skip(1))
        .env(INNER, "1")
        .env_remove("WAYLAND_DISPLAY")
        .status();
    match status {
        Ok(s) => Some(s.code().unwrap_or(1)),
        Err(e) => {
            let hint = if e.kind() == std::io::ErrorKind::NotFound {
                "xvfb-run not found (Arch: pacman -S xorg-server-xvfb)".to_owned()
            } else {
                format!("xvfb-run failed: {e}")
            };
            eprintln!("{hint}; taking the screenshot in a visible window");
            None
        }
    }
}

fn main() {
    let args = parse_args();
    if args.headless {
        run_headless(&args);
        return;
    }
    if let Some(path) = &args.voxel_sheet {
        voxart::write_sheet(path, args.art.unwrap_or(voxart::Style::Voxel), args.theme.unwrap_or_default());
        return;
    }
    if let Some(path) = &args.theme_sheet {
        voxart::write_theme_sheet(path, args.art.unwrap_or(voxart::Style::Smooth), &args.kinds);
        return;
    }
    if let Some(path) = &args.game_sheet {
        voxart::write_game_sheet(path, args.art.unwrap_or(voxart::Style::Smooth));
        return;
    }
    if let Some(path) = &args.props_sheet {
        voxart::write_props_sheet(path, args.art.unwrap_or(voxart::Style::Smooth));
        return;
    }
    if let Some(path) = &args.style_sheet {
        voxart::write_style_sheet(path);
        return;
    }
    if (args.screenshot.is_some() || args.walk_test || args.walk_lineup.is_some()) && !args.visible {
        if let Some(code) = rerun_offscreen(args.size) {
            std::process::exit(code);
        }
    }
    macroquad::Window::from_config(window_conf(args.size), play(args));
}

/// Initial display scale: `--ui-scale`, then `ROADFOLK_UI_SCALE`, then the scale chosen in the
/// options (`saved`), then the desktop's scale hints.
/// Under XWayland with zero-scaling (e.g. Hyprland) the window gets raw pixels and no DPI info,
/// so fall back to the toolkit scale variables the desktop sets for GTK/Qt apps.
fn detect_scale(cli: Option<f32>, saved: Option<f32>) -> f32 {
    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.trim().parse::<f32>().ok());
    let s = cli.or_else(|| env("ROADFOLK_UI_SCALE")).or(saved).unwrap_or_else(|| {
        if screen_dpi_scale() > 1.0 {
            1.0 // macroquad already works in logical pixels
        } else {
            env("GDK_SCALE").or_else(|| env("QT_SCALE_FACTOR")).unwrap_or(1.0)
        }
    });
    if s.is_finite() && s > 0.0 { s.clamp(MIN_SCALE, MAX_SCALE) } else { 1.0 }
}

async fn play(args: Args) {
    // Screenshots are reproducible: they ignore the player's options and never save.
    let screenshot = args.screenshot.is_some() || args.walk_test || args.walk_lineup.is_some();
    let options = if screenshot { saves::Options::default() } else { saves::Options::load() };
    let start = if args.resume {
        menu::Start::Continue
    } else if args.walk || args.demo || args.seed.is_some() || (screenshot && args.menu.is_none()) || args.warmup > 0 {
        menu::Start::New { seed_text: args.seed.clone().unwrap_or_default(), demo: args.demo }
    } else {
        menu::Start::Menu
    };
    let scale = detect_scale(args.ui_scale, options.scale);
    let mut app = menu::App::new(start, scale, options, !screenshot);
    let game = &mut app.game;
    if let Some(z) = args.zoom {
        game.view.zoom = z.clamp(0.5, 3.5);
    }
    for _ in 0..args.warmup {
        game.world.tick();
    }
    game.art.set_theme(args.theme.unwrap_or(options.theme));
    game.art.set_style(args.art.unwrap_or(options.art));
    // The lineups show no settlers: don't spend their first seconds drawing them.
    game.art.set_pixel_folk(args.pixel_settlers && !args.lineup);
    if args.walk { game.run(Action::Walk); }
    // The nature lineup bakes a few models a frame, as the game does, so the page answers while
    // it fills in.
    if screenshot || (args.lineup && !args.nature) {
        game.art.finish_baking();
    }
    app.sync_style();
    if let Some(page) = &args.menu {
        app.show(page);
    }
    let game = &mut app.game;
    game.palette_open = args.palette;
    game.stock_open = args.stock;
    if args.walk_test { game.paused = true; }
    // Native only: the browser paces frames itself, and `Instant` panics on the web.
    let frame_budget = args.max_fps.filter(|_| !cfg!(target_arch = "wasm32")).map(|fps| Duration::from_secs_f64(1.0 / f64::from(fps.get())));
    let mut frame = 0;
    let mut lineup_scroll = 0.0;
    loop {
        let frame_start = frame_budget.map(|_| Instant::now());
        if args.lineup {
            if is_quit_requested() {
                break;
            }
            if args.nature {
                app.game.art.prepare_frame(args.zoom.unwrap_or(2.0));
                set_default_camera();
                live3d::lineup::draw_nature(&app.game.art, args.zoom.unwrap_or(2.0), &mut lineup_scroll);
            } else {
                live3d::lineup::draw(&app.game.art, args.zoom.unwrap_or(2.0), &args.kinds, &mut lineup_scroll);
            }
        } else if !app.frame() {
            break;
        }
        frame += 1;
        if args.walk_test && frame == 3 { walk::smoke(&mut app.game, args.screenshot.as_deref()); }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(dir) = args.walk_lineup.as_deref().filter(|_| frame == 3) {
            walk::lineup(&app.game, &args.kinds, dir);
            break;
        }
        if args.walk_test && frame == 10 && args.screenshot.is_none() { break; }
        if let Some(path) = &args.screenshot {
            if frame == args.screenshot_frame {
                get_screen_data().export_png(path);
                break;
            }
        }
        if let Some((budget, start)) = frame_budget.zip(frame_start) {
            std::thread::sleep(budget.saturating_sub(start.elapsed()));
        }
        next_frame().await;
    }
}

impl Game {
    fn new(world: World, scale: f32) -> Game {
        let gfx = Gfx::new(&world.map, TW);
        let mut game = Game {
            view: View { cam: Vec2::ZERO, zoom: 1.6, scale, ui: scale },
            world,
            walk: None,
            walk_scene: None,
            tool: Tool::Inspect,
            road_start: None,
            speed: 1,
            paused: false,
            acc: 0.0,
            msg: None,
            node_pos: Vec::new(),
            gfx,
            art: Art::load(),
            hover: None,
            drag: None,
            palette_open: false,
            stock_open: false,
            sails: Vec::new(),
            fx: fx::Fx::default(),
            herds: herds::Herds::default(),
            menu_requested: false,
        };
        game.fresh_start();
        game
    }

    /// Play `world` from now on (a new or loaded game): fresh tools, panels and camera; the art,
    /// the display scale and the terrain shaders stay.
    fn reset(&mut self, world: World) {
        self.world = world;
        self.gfx.set_map(&self.world.map, TW);
        self.fresh_start();
    }

    fn fresh_start(&mut self) {
        let map = &self.world.map;
        self.node_pos = (0..map.len() as NodeId).map(|n| node_world(map, n)).collect();
        self.walk = None;
        self.view.cam = self.hq_pos();
        self.view.zoom = 1.6;
        self.tool = Tool::Inspect;
        self.road_start = None;
        self.speed = 1;
        self.paused = false;
        self.acc = 0.0;
        self.msg = Some((
            "Welcome! Open the build menu (B), place a building, then connect its flag to your headquarters with a road (2)."
                .into(),
            get_time() + 8.0,
        ));
        self.hover = None;
        self.drag = None;
        self.palette_open = false;
        self.stock_open = false;
        self.sails.clear();
        self.fx.clear();
        self.herds.clear();
        self.menu_requested = false;
    }

    /// Where the headquarters stands, in world pixels.
    fn hq_pos(&self) -> Vec2 {
        self.node_pos[self.world.buildings[self.world.hq as usize].node as usize]
    }

    fn say(&mut self, text: impl Into<String>) {
        self.msg = Some((text.into(), get_time() + 4.0));
    }

    fn sp(&self, n: NodeId) -> Vec2 {
        self.view.to_screen(self.node_pos[n as usize])
    }

    fn alpha(&self) -> f32 {
        (self.acc * TICKS_PER_SECOND as f64).clamp(0.0, 1.0) as f32
    }

    fn walker_pos(&self, w: &sim::Walker) -> Vec2 {
        let a = self.node_pos[w.pos as usize];
        let p = match w.next {
            Some(b) => a.lerp(self.node_pos[b as usize], ((w.step as f32 + self.alpha()) / STEP_TICKS as f32).min(1.0)),
            None => a,
        };
        self.view.to_screen(p)
    }

    // ------------------------------------------------------------------ input

    fn update(&mut self, mode: Mode) {
        let dt = get_frame_time() as f64;
        if mode == Mode::Play {
            self.input(dt);
        } else {
            self.view.ui = self.fit_ui_scale(self.view.scale);
            self.hover = None;
            self.drag = None;
        }
        if mode == Mode::Attract {
            // A slow drift around the headquarters, like a visitor looking around.
            let t = get_time() as f32;
            self.view.cam = self.hq_pos() + vec2((t * 0.045).sin() * 260.0, (t * 0.031).sin() * 110.0 - 30.0);
            self.view.zoom = 1.45;
        }
        if mode == Mode::Frozen {
            if self.walk.is_some() { return; }
            let view = &self.view;
            self.gfx.update(&self.node_pos, |p| view.to_screen(p));
            return;
        }

        // Fixed-timestep simulation
        if !self.paused {
            let step = 1.0 / TICKS_PER_SECOND as f64;
            self.acc += dt.min(0.25) * self.speed as f64;
            let mut budget = 200;
            while self.acc >= step && budget > 0 {
                self.world.tick();
                self.acc -= step;
                budget -= 1;
            }
            if budget == 0 {
                self.acc = 0.0;
            }
        }

        // Mill sails spin up while the miller works and coast to a stop when idle. So does the
        // sawmill's blade, in real time: at x16 its few frames would strobe.
        let real_dt = if self.paused { 0.0 } else { get_frame_time().min(0.1) };
        let dt = if self.paused { 0.0 } else { dt as f32 * self.speed as f32 };
        self.sails.resize(self.world.buildings.len(), (0.9, 0.0));
        for (b, (angle, speed)) in self.world.buildings.iter().zip(&mut self.sails) {
            let (full, dt, ease) = match b.kind {
                BuildingKind::Mill => (-1.4, dt, 0.8), // Clockwise as seen from the sail side.
                BuildingKind::Sawmill => (3.6, real_dt, 1.2),
                // The smelter's fire flickers through its poses, about seven a second.
                BuildingKind::IronSmelter => (1.8, real_dt, 4.0),
                // The mint's press strikes through its poses, a stroke about every 1.3 s.
                BuildingKind::Mint => (0.75, real_dt, 3.0),
                _ => continue,
            };
            // The furnace is never let go out; the rest turn only while they work.
            let target = if b.work_timer > 0 || b.kind == BuildingKind::IronSmelter { full } else { 0.0 };
            *speed += (target - *speed) * (dt * ease).min(1.0);
            *angle += *speed * dt;
        }

        let world = &self.world;
        // Pigs and donkeys follow breeding: a pair, the young one, the grown ones waiting.
        let (art, node_pos) = (&self.art, &self.node_pos);
        self.herds.update(world.buildings.len(), real_dt, |b| {
            let bl = &world.buildings[b];
            let donkey = match bl.kind {
                BuildingKind::PigFarm => false,
                BuildingKind::DonkeyBreeder => true,
                _ => return None,
            };
            // Only styles whose buildings have pens keep animals (not the paintings).
            if !matches!(bl.state, BuildState::Active) {
                return None;
            }
            let (pens,flag) = if self.walk.is_some() {
                walk::herd_ground(donkey)
            } else {
                let sprite = art.get(bl.kind);
                if sprite.pens().is_empty() { return None; }
                let offset = node_pos[world.flags[bl.flag as usize].node as usize] - node_pos[bl.node as usize];
                (sprite.pens(), sprite.ground_coords(offset)?)
            };
            let progress = (bl.work_timer > 0).then(|| match bl.spec().job {
                Job::Produce { ticks, .. } => 1.0 - bl.work_timer as f32 / ticks.max(1) as f32,
                _ => 0.5,
            });
            Some(herds::Source { donkey, pens, flag, staffed: bl.staffed, progress, waiting: bl.output.len() })
        });

        // Smoke, sparks and the rest follow work like the sails, in real time (x16 would turn
        // smoke into a jet), standing still while paused. First person draws the live models, so
        // their emitters (where they are is the walk's business; only the kinds and order matter).
        let emitters: Vec<Vec<(vox::shape::Emit, Vec2)>> = match &mut self.walk {
            Some(walk) => self.world.buildings.iter().map(|b| walk.emitters(b.kind).iter().map(|&(k, _)| (k, Vec2::ZERO)).collect()).collect(),
            None => self.world.buildings.iter().map(|b| self.art.get(b.kind).emitters().collect()).collect(),
        };
        let world = &self.world;
        self.fx.update(world.buildings.len(), real_dt, |b| {
            let bl = &world.buildings[b];
            if !matches!(bl.state, BuildState::Active) || emitters[b].is_empty() {
                return None;
            }
            // The headquarters' hearth is always lit; trades smoke while they work.
            let target = if bl.kind == BuildingKind::Headquarters || bl.work_timer > 0 { 1.0 } else { 0.0 };
            Some(fx::Source { target, emitters: &emitters[b] })
        });
        if self.walk.is_some() { return; }

        let view = &self.view;
        self.gfx.update(&self.node_pos, |p| view.to_screen(p));
    }

    /// Camera, keys and mouse.
    fn input(&mut self, dt: f64) {
        let mouse: Vec2 = mouse_position().into();

        // Display scale: Ctrl +/- /0, HUD shrunk to fit narrow windows.
        let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
        if ctrl {
            let old = self.view.scale;
            if is_key_pressed(KeyCode::Equal) || is_key_pressed(KeyCode::KpAdd) {
                self.view.scale = ((old * 4.0).round() + 1.0) / 4.0;
            }
            if is_key_pressed(KeyCode::Minus) || is_key_pressed(KeyCode::KpSubtract) {
                self.view.scale = ((old * 4.0).round() - 1.0) / 4.0;
            }
            if is_key_pressed(KeyCode::Key0) || is_key_pressed(KeyCode::Kp0) {
                self.view.scale = detect_scale(None, None);
            }
            self.view.scale = self.view.scale.clamp(MIN_SCALE, MAX_SCALE);
            if self.view.scale != old {
                self.say(format!("Display scale {:.0}%  (Ctrl +/- to change, Ctrl 0 to reset)", self.view.scale * 100.0));
            }
        }
        self.view.ui = self.fit_ui_scale(self.view.scale);
        let s = self.view.ui;
        let over_ui = self.over_hud(mouse);

        // Camera
        if let Some(walk) = &mut self.walk {
            if walk.input(&self.world, mouse, dt as f32, over_ui) {
                self.cancel();
            }
        } else {
            let pan = 650.0 * dt as f32 / self.view.zoom;
            if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) {
                self.view.cam.x -= pan;
            }
            if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) {
                self.view.cam.x += pan;
            }
            if is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) {
                self.view.cam.y -= pan;
            }
            if is_key_down(KeyCode::S) || is_key_down(KeyCode::Down) {
                self.view.cam.y += pan;
            }
            let (_, wheel) = mouse_wheel();
            if wheel != 0.0 && !over_ui {
                let before = self.view.to_world(mouse);
                let f = if wheel > 0.0 { 1.15 } else { 1.0 / 1.15 };
                self.view.zoom = (self.view.zoom * f).clamp(0.5, 3.5);
                self.view.cam += before - self.view.to_world(mouse);
            }
            if is_mouse_button_pressed(MouseButton::Right) {
                self.drag = Some((mouse, self.view.cam, false));
            }
            if let Some((m0, c0, moved)) = &mut self.drag {
                if mouse.distance(*m0) > 5.0 * s {
                    *moved = true;
                }
                if *moved {
                    self.view.cam = *c0 - (mouse - *m0) / self.view.z();
                }
            }
            if is_mouse_button_released(MouseButton::Right) {
                if let Some((_, _, false)) = self.drag {
                    self.cancel();
                }
                self.drag = None;
            }
        }

        // Keys
        let keys = [
            (KeyCode::Key1, Action::Tool(Tool::Flag)),
            (KeyCode::Key2, Action::Tool(Tool::Road)),
            (KeyCode::B, Action::Palette),
            (KeyCode::F, Action::Walk),
            (KeyCode::I, Action::Stock),
            (KeyCode::V, Action::ArtStyle),
            (KeyCode::T, Action::Theme),
            (KeyCode::P, Action::Settlers),
        ];
        for (k, a) in keys {
            if self.walk.is_some() && matches!(a, Action::ArtStyle | Action::Theme | Action::Settlers) { continue; }
            if is_key_pressed(k) {
                self.run(a);
            }
        }
        if is_key_pressed(KeyCode::Escape) {
            if self.palette_open {
                self.palette_open = false;
            } else if self.road_start.is_some() || self.tool != Tool::Inspect {
                self.cancel();
            } else {
                self.run(Action::Menu);
            }
        }
        if is_key_pressed(KeyCode::Space) {
            self.run(Action::Pause);
        }
        if !ctrl && (is_key_pressed(KeyCode::Equal) || is_key_pressed(KeyCode::KpAdd)) {
            self.run(Action::Faster);
        }
        if !ctrl && (is_key_pressed(KeyCode::Minus) || is_key_pressed(KeyCode::KpSubtract)) {
            self.run(Action::Slower);
        }

        // Mouse
        self.hover = self.hover_at(mouse);
        if is_mouse_button_pressed(MouseButton::Left) { self.left_click(mouse); }
    }

    fn hover_at(&self, mouse: Vec2) -> Option<NodeId> {
        if self.over_hud(mouse) {
            None
        } else if let Some(walk) = &self.walk {
            walk.pick(&self.world, mouse)
        } else {
            self.pick(mouse)
        }
    }

    fn left_click(&mut self, mouse: Vec2) {
        if let Some(a) = self.hud_hit(mouse) {
            self.run(a);
        } else if !self.over_hud(mouse) {
            if let Some(n) = self.hover {
                self.click(n);
            }
        }
    }

    fn run(&mut self, a: Action) {
        match a {
            Action::Tool(t) => {
                self.tool = t;
                self.road_start = None;
                self.palette_open = false;
            }
            Action::Palette => self.palette_open = !self.palette_open,
            Action::Stock => self.stock_open = !self.stock_open,
            Action::ArtStyle => {
                let style = self.art.style().next();
                self.art.set_style(style);
                self.say(format!("{} art (V for the next style)", style.name()));
            }
            Action::Theme => {
                let theme = self.art.theme().next();
                self.art.set_theme(theme);
                let note = if self.art.modelled() { "" } else { "; this art set has only the default theme, V for a modelled style" };
                self.say(format!("{} buildings (T for the next theme{note})", theme.name()));
            }
            Action::Settlers => {
                let on = !self.art.pixel_folk_on();
                self.art.set_pixel_folk(on);
                let ready = if on && self.art.pixel_folk().is_none() { ", drawing them" } else { "" };
                self.say(format!("{} settlers (P to switch{ready})", if on { "pixel" } else { "the art style's" }));
            }
            Action::Walk => {
                self.drag = None;
                self.hover = None;
                // Particles hold offsets from emitters that each view places differently.
                self.fx.clear();
                if let Some(walk) = self.walk.take() {
                    self.view.cam = self.node_pos[walk.node(&self.world.map) as usize];
                    self.walk_scene = Some(walk.leave());
                } else {
                    self.art.prepare_walk_folk();
                    let scene = self.walk_scene.take();
                    self.walk = Some(walk::Walk::enter(self, scene));
                }
                self.msg = None;
            }
            Action::Demo => {
                let built = scenario::build_demo_economy(&mut self.world);
                self.say(format!("Demo: placed and connected {} buildings. Watch the carriers work!", built.len()));
            }
            Action::Menu => self.menu_requested = true,
            Action::Pause => self.paused = !self.paused,
            Action::Faster => self.speed = (self.speed * 2).min(16),
            Action::Slower => self.speed = (self.speed / 2).max(1),
        }
    }

    fn cancel(&mut self) {
        if self.road_start.is_some() {
            self.road_start = None;
        } else {
            self.tool = Tool::Inspect;
        }
    }

    fn pick(&self, mouse: Vec2) -> Option<NodeId> {
        let w = self.view.to_world(mouse);
        let (n, d) = self
            .node_pos
            .iter()
            .enumerate()
            .map(|(i, p)| (i as NodeId, p.distance_squared(w)))
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        (d < TW * TW).then_some(n)
    }

    fn click(&mut self, n: NodeId) {
        match self.tool {
            Tool::Inspect => {}
            Tool::Flag => {
                if let Err(e) = self.world.apply(Command::PlaceFlag(n)) {
                    self.say(e);
                }
            }
            Tool::Road => match self.road_start {
                None => {
                    if self.world.flag_at(n).is_some() {
                        self.road_start = Some(n);
                    } else {
                        self.say("Roads start at a flag - click one.");
                    }
                }
                Some(s) if s == n => self.road_start = None,
                Some(s) => {
                    let existing = self.world.flag_at(n).is_some();
                    match self.world.apply(Command::BuildRoad { from: s, to: n }) {
                        // Ended on an existing flag: done. Ended on a new flag: keep drawing from there.
                        Ok(()) => self.road_start = if existing { None } else { Some(n) },
                        Err(e) => self.say(e),
                    }
                }
            },
            Tool::Build(kind) if self.walk.as_ref().is_some_and(|w| !w.build_clear_here(&self.world, kind, n)) => {
                self.say("Step clear of the building footprint first.");
            }
            Tool::Build(kind) => match self.world.apply(Command::PlaceBuilding(kind, n)) {
                Ok(()) => {
                    let b = self.world.buildings.last().unwrap();
                    if !self.world.connected_to_hq(b.flag) {
                        self.tool = Tool::Road;
                        self.road_start = Some(self.world.flags[b.flag as usize].node);
                        self.say("Now draw a road from the new flag to your network.");
                    }
                }
                Err(e) => self.say(e),
            },
        }
    }

    // -------------------------------------------------------------- rendering

    /// Draw the world, and the HUD with it when `hud` (not behind a menu).
    fn draw(&mut self, hud: bool) {
        if let Some(mut walk) = self.walk.take() {
            walk.draw(self);
            self.walk = Some(walk);
            if hud { self.draw_ui(); }
            return;
        }
        let z = self.view.z();
        let ds = self.view.scale;
        let t = get_time() as f32;
        let (sw, sh) = (screen_width(), screen_height());
        let on_screen = |p: Vec2, m: f32| p.x > -m && p.x < sw + m && p.y > -m && p.y < sh + m;
        let map = &self.world.map;

        self.art.prepare_frame(z);
        self.gfx.begin_scene();
        self.gfx.draw_terrain(t, z, self.art.illustrated().is_some());

        // Placement hints (and, for mines and fishers, what lies underneath)
        match self.tool {
            Tool::Build(kind) => {
                let wanted = match kind.spec().job {
                    Job::Mine { deposit, .. } => Some(deposit),
                    Job::Field { task: sim::Task::Fish, .. } => Some(Deposit::Fish),
                    _ => None,
                };
                for n in 0..map.len() as NodeId {
                    let p = self.sp(n);
                    if !on_screen(p, 10.0 * z) {
                        continue;
                    }
                    let r = map.resource[n as usize];
                    if wanted.is_some() && r.kind != Deposit::None && map.object[n as usize] == Object::None {
                        let a = if Some(r.kind) == wanted { 0.95 } else { 0.35 };
                        let c = deposit_color(r.kind);
                        draw_circle(p.x, p.y, (1.0 + r.amount as f32 * 0.22) * z, Color::new(c.r, c.g, c.b, a));
                    }
                    if self.world.can_place(kind, n) {
                        draw_size_icon(p, z, kind.size(), Color::new(1.0, 1.0, 1.0, 0.65));
                    }
                }
            }
            Tool::Flag => {
                for n in 0..map.len() as NodeId {
                    let p = self.sp(n);
                    if on_screen(p, 10.0 * z) && self.world.can_place_flag(n) {
                        draw_circle(p.x, p.y, 2.2 * z, Color::new(1.0, 0.9, 0.3, 0.7));
                    }
                }
            }
            _ => {}
        }

        // Yards of modelled buildings: flat on the ground, under roads and shadows.
        for b in &self.world.buildings {
            let p = self.sp(b.node);
            if on_screen(p, 60.0 * z) {
                self.art.draw_yard(b.kind, p, z);
            }
        }
        // The soil of modelled grain fields, likewise.
        if self.art.modelled() || self.art.illustrated().is_some() {
            for n in 0..map.len() as NodeId {
                if let Object::Field { age } = map.object[n as usize] {
                    if !on_screen(self.sp(n), 30.0 * z) {
                        continue;
                    }
                    if let Some((soil, at)) = self.illustrated_soil(n, age, z) {
                        soil.draw(at, WHITE);
                    } else if self.art.modelled() {
                        let ((_, soil), at) = self.vox_field(n, age, z);
                        soil.draw(at, WHITE);
                    }
                }
            }
        }

        // Roads of packed earth (see `roads`): footpaths from the buildings first, so the roads
        // run over their ends; busy roads (with a donkey) gravelled.
        let mut strips = Vec::new();
        for b in &self.world.buildings {
            let (a, f) = (b.node, self.world.flags[b.flag as usize].node);
            let pts = [self.sp(a), self.sp(f)];
            if on_screen(pts[0], 60.0 * z) || on_screen(pts[1], 60.0 * z) {
                strips.push(self.art.footpath(b.kind, pts[0], pts[1], z, a.wrapping_mul(7919) ^ f));
            }
        }
        for r in &self.world.roads {
            let pts: Vec<Vec2> = r.path.iter().map(|&n| self.sp(n)).collect();
            if !pts.iter().any(|&p| on_screen(p, 60.0 * z)) {
                continue;
            }
            let kind = if r.donkey.is_some() { roads::Kind::Busy } else { roads::Kind::Road };
            let (a, b) = (r.path[0], *r.path.last().unwrap());
            strips.push(roads::Strip::new(&pts, z, kind, a.wrapping_mul(7919) ^ b.wrapping_mul(31)));
        }
        let flag_spots: Vec<Vec2> = self.world.flags.iter().map(|f| self.sp(f.node)).filter(|&p| on_screen(p, 20.0 * z)).collect();
        roads::draw(&strips, &flag_spots, z, self.art.theme());

        // Road preview
        if let (Tool::Road, Some(start), Some(h)) = (self.tool, self.road_start, self.hover) {
            let mut pts = vec![self.sp(start)];
            match self.world.find_road_path(start, h) {
                Some(path) => {
                    pts.extend(path.iter().map(|&n| self.sp(n)));
                    draw_polyline(&pts, 3.0 * z, Color::new(1.0, 1.0, 0.6, 0.85));
                }
                None => {
                    pts.push(self.sp(h));
                    draw_polyline(&pts, 2.0 * z, Color::new(1.0, 0.3, 0.3, 0.7));
                }
            }
        }

        // Sprites sorted by depth
        let mut sprites: Vec<(f32, Sprite)> = Vec::new();
        for n in 0..map.len() as NodeId {
            let p = self.sp(n);
            // A building's sprite reaches far above its node (the spired castle's top is about
            // 80 world pixels up), so keep it while its node is that far below the screen.
            let tall = matches!(map.object[n as usize], Object::Building(_)) && on_screen(p - vec2(0.0, 60.0 * z), 70.0 * z);
            if !on_screen(p, 50.0 * z) && !tall {
                continue;
            }
            match map.object[n as usize] {
                Object::Tree { age } => sprites.push((p.y, Sprite::Tree(n, age))),
                Object::Rock { amount } => sprites.push((p.y, Sprite::Rock(n, amount))),
                Object::Field { age } => sprites.push((p.y - 0.1, Sprite::Field(n, age))),
                Object::Flag(f) => sprites.push((p.y + 0.1, Sprite::Flag(f))),
                // Large buildings cover several nodes; draw them once, at their own node.
                Object::Building(b) if self.world.buildings[b as usize].node == n => {
                    sprites.push((p.y, Sprite::Building(b)))
                }
                Object::Building(_) => {}
                Object::None => {
                    if let (true, Some((at, scale, kind, seed))) = (self.art.modelled(), self.decor_at(n, z)) {
                        sprites.push((at.y, Sprite::Decor(at, scale, kind, seed)));
                    }
                }
            }
        }
        for (i, c) in self.world.carriers.iter().enumerate() {
            let p = self.walker_pos(&c.walker);
            if on_screen(p, 20.0 * z) {
                sprites.push((p.y + 0.2, Sprite::Carrier(i as u32)));
            }
        }
        for (&id, a) in &self.world.animals {
            let p = self.walker_pos(&a.walker);
            if on_screen(p, 20.0 * z) {
                sprites.push((p.y + 0.15, Sprite::Animal(id)));
            }
        }
        for (i, w) in self.world.workers.iter().enumerate() {
            if w.state != WorkerState::Inside {
                // Modelled workers at work stand beside their spot.
                let posed = self.art.models().is_some() || self.art.pixel_folk().is_some();
                let stand = posed.then(|| self.work_pose(i as u32, z)).flatten().map(|(_, at, _)| at);
                let p = stand.unwrap_or_else(|| self.walker_pos(&w.walker));
                if on_screen(p, 20.0 * z) {
                    sprites.push((p.y + 0.2, Sprite::Worker(i as u32)));
                }
            }
        }
        if self.art.modelled() {
            self.push_rubble(&mut sprites, z, &on_screen);
        }
        sprites.sort_by(|a, b| a.0.total_cmp(&b.0));

        // Soft shadows: silhouettes into their own layer, so overlapping shadows merge.
        self.gfx.begin_shadows();
        for (_, s) in &sprites {
            self.draw_shadow(s, z, t);
        }
        self.gfx.end_shadows();

        for (_, s) in &sprites {
            if let Some((sprite, at)) = self.illustrated_nature(s, z) {
                sprite.draw(at, WHITE);
                continue;
            }
            if self.draw_pixel_folk(s, z, t, false) {
                continue;
            }
            match *s {
                Sprite::Tree(n, age) if self.art.modelled() => {
                    let (sprite, at) = self.vox_tree(n, age, z);
                    sprite.draw(at, WHITE);
                }
                Sprite::Tree(n, age) => draw_tree(self.sp(n), z, age, n, self.is_pine(n), t),
                Sprite::Rock(..) | Sprite::Animal(_) | Sprite::Rubble(..) if self.art.modelled() => {
                    let (sprite, at) = self.vox_nature(s, z, t).expect("stones and deer are modelled");
                    sprite.draw(at, WHITE);
                }
                Sprite::Carrier(i) if self.art.modelled() && self.world.carriers[i as usize].donkey => {
                    let (sprite, at) = self.vox_nature(s, z, t).expect("donkeys are modelled");
                    sprite.draw(at, WHITE);
                    let c = &self.world.carriers[i as usize];
                    if let Some(ware) = c.carrying.map(|g| self.world.goods[&g].ware) {
                        let load = vox::nature::DONKEY_LOAD_Z * vox::bake::H / voxart::PX_PER_WORLD + 2.5;
                        self.draw_ware(vec2(at.pos.x + at.size.x / 2.0, at.ground - load * z), z, ware);
                    }
                }
                Sprite::Rock(n, amount) => draw_rock(self.sp(n), z, amount),
                Sprite::Rubble(..) => {}
                Sprite::Field(n, age) if self.art.modelled() => {
                    let ((plants, _), at) = self.vox_field(n, age, z);
                    plants.draw(at, WHITE);
                }
                Sprite::Field(n, age) => draw_field(self.sp(n), z, age, n, t),
                Sprite::Decor(..) => {
                    if let Some((sprite, at)) = self.vox_decor(s) {
                        sprite.draw(at, WHITE);
                    }
                }
                Sprite::Animal(id) => {
                    let a = &self.world.animals[&id];
                    draw_deer(self.walker_pos(&a.walker), z, self.facing(&a.walker, id), a.walker.is_moving(), id, t);
                }
                Sprite::Flag(f) => self.draw_flag(f, z),
                Sprite::Building(b) => self.draw_building(b as usize, z),
                Sprite::Carrier(i) => {
                    let c = &self.world.carriers[i as usize];
                    let ware = c.carrying.map(|g| self.world.goods[&g].ware);
                    let p = self.walker_pos(&c.walker);
                    if c.donkey {
                        draw_donkey(p, z, self.facing(&c.walker, i), ware, c.walker.is_moving(), t);
                    } else if let Some(art) = self.art.illustrated() {
                        self.draw_illustrated_person(art, &c.walker, i, None, ware, z);
                    } else if self.art.modelled() {
                        self.draw_vox_person(&c.walker, i, CARRIER_SHIRT, ware, z);
                    } else {
                        draw_person(p, z, CARRIER_SHIRT, ware, c.walker.is_moving(), false, t);
                    }
                }
                Sprite::Worker(i) if self.art.modelled() => {
                    let w = &self.world.workers[i as usize];
                    match self.vox_worker(i, z, t) {
                        Some(((body, cloth), at)) => {
                            body.draw(at, WHITE);
                            cloth.draw(at, shirt_tint(worker_shirt(w.kind)));
                        }
                        None => self.draw_vox_person(&w.walker, i + 10_000, worker_shirt(w.kind), w.carrying, z),
                    }
                }
                Sprite::Worker(i) => {
                    let w = &self.world.workers[i as usize];
                    let working = w.state == WorkerState::Working;
                    if let Some(art) = self.art.illustrated() {
                        self.draw_illustrated_person(art, &w.walker, i + 10_000, Some(worker_shirt(w.kind)), w.carrying, z);
                        if working {
                            let p = self.walker_pos(&w.walker);
                            let hand = p + vec2(self.facing(&w.walker, i) * 2.0, -7.0) * z;
                            let swing = (t * 8.0).sin();
                            draw_line(hand.x, hand.y, hand.x + self.facing(&w.walker, i) * 5.0 * z, hand.y - swing * 4.0 * z, z, BROWN);
                        }
                    } else {
                        draw_person(self.walker_pos(&w.walker), z, worker_shirt(w.kind), w.carrying, w.walker.is_moving(), working, t);
                    }
                }
            }
        }

        // Where the chosen building would go
        if let (Tool::Build(kind), Some(h)) = (self.tool, self.hover) {
            if self.world.can_place(kind, h) {
                let sprite = self.art.get(kind);
                let at = sprite.place(self.sp(h), z);
                sprite.draw(at, Color::new(1.0, 1.0, 1.0, 0.6));
            }
        }

        self.gfx.finish();
        if !hud {
            return;
        }

        // Markers sit on top of the graded image, like the HUD.
        if let Some(h) = self.hover {
            let p = self.sp(h);
            draw_circle_lines(p.x, p.y, 5.0 * z, 1.5 * ds, Color::new(1.0, 1.0, 1.0, 0.8));
        }
        if let Some(s) = self.road_start {
            let p = self.sp(s);
            draw_circle_lines(p.x, p.y, 7.0 * z, 2.0 * ds, Color::new(1.0, 1.0, 0.4, 0.9));
        }

        self.draw_ui();
    }

    fn is_pine(&self, n: NodeId) -> bool {
        self.world.map.terrain[n as usize] == Terrain::Mountain || hash01(n.wrapping_mul(7) + 3) < 0.3
    }

    /// Silhouette of a sprite's shadow, cast away from the sun onto the ground.
    fn draw_shadow(&self, s: &Sprite, z: f32, t: f32) {
        let up = |p: Vec2, h: f32| p + SUN_SHADOW * h;
        // Live nature casts its shadow as the paintings do, from its silhouette, so a tree's
        // shadow stays the size of the painted one's.
        if let Some((sprite, at)) = self.illustrated_nature(s, z) {
            sprite.draw_shadow(at, 1.0);
            return;
        }
        if self.draw_pixel_folk(s, z, t, true) {
            return;
        }
        match *s {
            Sprite::Tree(n, age) if self.art.modelled() => {
                let (sprite, at) = self.vox_tree(n, age, z);
                sprite.draw_shadow(at, 1.0);
            }
            Sprite::Rock(..) | Sprite::Animal(_) | Sprite::Carrier(_) | Sprite::Rubble(..) if self.vox_nature(s, z, t).is_some() => {
                let (sprite, at) = self.vox_nature(s, z, t).expect("just checked");
                sprite.draw_shadow(at, 1.0);
            }
            Sprite::Carrier(i) if self.art.modelled() && !self.world.carriers[i as usize].donkey => {
                let ((body, _), at) = self.vox_person(&self.world.carriers[i as usize].walker, i, z);
                body.draw_shadow(at, 1.0);
            }
            Sprite::Worker(i) if self.art.modelled() => {
                let ((body, _), at) = match self.vox_worker(i, z, t) {
                    Some(pose) => pose,
                    None => self.vox_person(&self.world.workers[i as usize].walker, i + 10_000, z),
                };
                body.draw_shadow(at, 1.0);
            }
            Sprite::Field(n, age) if self.art.modelled() => {
                let ((plants, _), at) = self.vox_field(n, age, z);
                plants.draw_shadow(at, 1.0);
            }
            Sprite::Decor(..) => {
                if let Some((sprite, at)) = self.vox_decor(s) {
                    sprite.draw_shadow(at, 1.0);
                }
            }
            Sprite::Flag(f) if self.art.modelled() => {
                let ((flag, _), at) = self.vox_flag(f, z, t);
                flag.draw_shadow(at, 1.0);
            }
            Sprite::Tree(n, age) => {
                let p = self.sp(n);
                let s = tree_scale(z, age, n);
                thick_line(p, up(p, 8.0 * s), 2.2 * s);
                if self.is_pine(n) {
                    for k in 0..7 {
                        let f = k as f32 / 6.0;
                        let c = up(p, (4.0 + 19.0 * f) * s);
                        draw_circle(c.x, c.y, (6.5 * (1.0 - f) + 0.8) * s, WHITE);
                    }
                } else {
                    let c = up(p, 12.0 * s) + vec2(tree_sway(n, t) * s * 0.6, 0.0);
                    draw_ellipse(c.x, c.y, 8.5 * s, 6.0 * s, 35.0, WHITE);
                }
            }
            Sprite::Rubble(..) => {}
            Sprite::Rock(n, amount) => {
                let p = self.sp(n);
                let s = rock_scale(z, amount);
                let c = up(p, 4.0 * s);
                draw_ellipse(c.x, c.y - 1.5 * s, 9.5 * s, 5.0 * s, 35.0, WHITE);
            }
            Sprite::Flag(f) => {
                let p = self.sp(self.world.flags[f as usize].node);
                thick_line(p, up(p, 15.0 * z), 1.5 * z);
                draw_triangle(up(p, 15.0 * z), up(p, 9.0 * z), up(p, 12.5 * z) + vec2(8.0 * z, 0.0), WHITE);
            }
            Sprite::Building(b) => {
                let bl = &self.world.buildings[b as usize];
                if let Some((mill, angle)) = self.live_mill(b as usize) {
                    mill.shadow(self.sp(bl.node), z, angle);
                    return;
                }
                if let Some(live) = self.art.live(bl.kind).filter(|_| bl.is_active()) {
                    live.shadow(self.sp(bl.node), z);
                    self.draw_herd(b as usize, z, true);
                    return;
                }
                let sprite = self.art.get(bl.kind);
                let at = sprite.place(self.sp(bl.node), z);
                let frac = bl.build_fraction();
                match self.art.stage(bl.kind, frac).filter(|_| matches!(bl.state, BuildState::Construction { .. })) {
                    Some(stage) => stage.draw_shadow(at, 1.0),
                    None => sprite.draw_shadow(at, frac),
                }
                if let Some(sails) = self.sails_of(b as usize, at) {
                    sails.draw_shadow(at.ground);
                }
                if let Some((sails, at)) = self.vox_sails(b as usize, z) {
                    sails.draw_shadow(at, 1.0);
                }
                self.draw_herd(b as usize, z, true);
            }
            Sprite::Field(n, age) => {
                let p = self.sp(n);
                let h = field_height(age) * z;
                let c = up(p, h * 0.6);
                draw_ellipse(c.x, c.y, 10.0 * z, 4.5 * z, 0.0, WHITE);
            }
            Sprite::Animal(id) => {
                let a = &self.world.animals[&id];
                let p = self.walker_pos(&a.walker);
                let c = up(p, 6.0 * z);
                draw_ellipse(c.x, c.y, 5.5 * z, 2.5 * z, 20.0, WHITE);
                thick_line(p, up(p, 11.0 * z), 1.6 * z);
            }
            Sprite::Carrier(i) if self.world.carriers[i as usize].donkey => {
                let c = &self.world.carriers[i as usize];
                let p = self.walker_pos(&c.walker);
                let body = up(p, 6.0 * z);
                draw_ellipse(body.x, body.y, 6.0 * z, 2.8 * z, 20.0, WHITE);
                thick_line(p, up(p, 12.0 * z), 2.0 * z);
            }
            Sprite::Carrier(_) | Sprite::Worker(_) => {
                let (walker, carrying) = match *s {
                    Sprite::Carrier(i) => {
                        let c = &self.world.carriers[i as usize];
                        (&c.walker, c.carrying.is_some())
                    }
                    Sprite::Worker(i) => {
                        let w = &self.world.workers[i as usize];
                        (&w.walker, w.carrying.is_some())
                    }
                    _ => unreachable!(),
                };
                let p = self.walker_pos(walker);
                thick_line(p, up(p, 10.0 * z), 3.6 * z);
                let head = up(p, 12.0 * z);
                draw_circle(head.x, head.y, 2.2 * z, WHITE);
                if carrying {
                    let c = up(p, 16.0 * z);
                    draw_rectangle(c.x - 2.5 * z, c.y - 2.5 * z, 5.0 * z, 5.0 * z, WHITE);
                }
            }
        }
    }

    fn draw_flag(&self, f: u32, z: f32) {
        let flag = &self.world.flags[f as usize];
        let p = self.sp(flag.node);
        const SLOTS: [(f32, f32); 8] =
            [(-6.0, 1.0), (6.0, 1.0), (-4.0, 5.0), (4.0, 5.0), (-9.0, -3.0), (9.0, -3.0), (0.0, 7.0), (0.0, -4.0)];
        // The wares waiting behind the pole, the flag, then those in front of it.
        let wares = |behind: bool| {
            for (i, gid) in flag.goods.iter().enumerate() {
                let (dx, dy) = SLOTS[i % SLOTS.len()];
                if (dy < 0.0) == behind {
                    self.draw_ware(vec2(p.x + dx * z, p.y + dy * z), z, self.world.goods[gid].ware);
                }
            }
        };
        wares(true);
        if self.art.modelled() {
            let ((pole, cloth), at) = self.vox_flag(f, z, get_time() as f32);
            pole.draw(at, WHITE);
            cloth.draw(at, shirt_tint(FLAG_BLUE));
            wares(false);
            return;
        }
        draw_line(p.x, p.y, p.x, p.y - 15.0 * z, 1.5 * z, Color::from_rgba(60, 45, 30, 255));
        let wave = (get_time() as f32 * 4.0 + f as f32).sin() * 1.2 * z;
        let (a, b, c) = (vec2(p.x, p.y - 15.0 * z), vec2(p.x, p.y - 9.0 * z), vec2(p.x + 8.0 * z, p.y - 12.5 * z + wave));
        draw_triangle(a, b, c, FLAG_BLUE);
        // Lit upper half of the cloth
        draw_triangle(a, (a + b) * 0.5, c, Color::from_rgba(70, 125, 230, 255));
        wares(false);
    }

    /// A modelled flag waving at time `t`: the flag and its cloth, and where they go.
    fn vox_flag(&self, f: u32, z: f32, t: f32) -> (&(art::Sprite, art::Sprite), art::Placement) {
        let pair = self.art.models().expect("a modelled style").flag(t, f);
        (pair, pair.0.place(self.sp(self.world.flags[f as usize].node), z))
    }

    /// A modelled grain field of `age`: the plants and the soil, and where they go.
    fn vox_field(&self, n: NodeId, age: u32, z: f32) -> (&(art::Sprite, art::Sprite), art::Placement) {
        let pair = self.art.models().expect("a modelled style").field(age as f32 / GRAIN_RIPE as f32);
        (pair, pair.0.place(self.sp(n), z))
    }

    /// The baked sails of a modelled mill, turned to its angle, and where they go (over the mill).
    fn vox_sails(&self, b: usize, z: f32) -> Option<(&art::Sprite, art::Placement)> {
        let bl = &self.world.buildings[b];
        if bl.kind != BuildingKind::Mill || !matches!(bl.state, BuildState::Active) {
            return None;
        }
        let sails = self.art.models()?.sails(self.sails.get(b).map_or(0.9, |s| s.0));
        Some((sails, sails.place(self.sp(bl.node), z)))
    }

    /// The decoration for an open node, if it gets any: where it stands, its scale, what it is and
    /// which one. Reeds by the water, bushes and flowers here and there on grass, outcrops on the
    /// mountains; never on roads or next to buildings and flags. Only looks, nothing in the game
    /// knows about it (a tree planted or a field sown there replaces it).
    fn decor_at(&self, n: NodeId, z: f32) -> Option<(Vec2, f32, Decor, u32)> {
        let map = &self.world.map;
        let i = n as usize;
        if map.object[i] != Object::None || map.road[i].is_some() {
            return None;
        }
        if map.neighbors(n).any(|nb| matches!(map.object[nb as usize], Object::Building(_) | Object::Flag(_))) {
            return None;
        }
        let h = |k: u32| hash01(n.wrapping_mul(0x2C1B_3C6D).wrapping_add(k * 0x9E37));
        let p = self.sp(n);
        let mut at = p + vec2((h(4) - 0.5) * 10.0, (h(5) - 0.5) * 5.0) * z;
        let kind = match map.terrain[i] {
            Terrain::Grass => {
                let water = map.neighbors(n).find(|&nb| map.terrain[nb as usize] == Terrain::Water);
                match water {
                    Some(w) if h(1) < 0.55 => {
                        // In the shallows, between the node and the water.
                        at = p.lerp(self.sp(w), 0.3 + 0.15 * h(4));
                        Decor::Reeds
                    }
                    _ if h(2) < 0.09 => Decor::Bush,
                    _ if h(2) < 0.16 => Decor::Flowers,
                    _ => return None,
                }
            }
            Terrain::Mountain if h(3) < 0.35 => Decor::Outcrop,
            _ => return None,
        };
        Some((at, z * (0.8 + 0.4 * h(6)), kind, (h(7) * 1024.0) as u32))
    }

    /// The sprite of a piece of decoration, and where it goes.
    fn vox_decor(&self, s: &Sprite) -> Option<(&art::Sprite, art::Placement)> {
        let Sprite::Decor(at, scale, kind, seed) = *s else { return None };
        let sprite = self.art.models()?.decor(kind, seed);
        Some((sprite, sprite.place(at, scale)))
    }

    /// What a worker at work does, for the modelled styles: the pose, where they stand (screen
    /// space) and which way they face. They stand beside the tree, stone, field or animal they work
    /// on, facing it, and fishers at the water's edge; `None` unless at work.
    fn work_pose(&self, i: u32, z: f32) -> Option<(Pose, Vec2, Vec2)> {
        let w = &self.world.workers[i as usize];
        if w.state != WorkerState::Working {
            return None;
        }
        let target = w.target?;
        let Job::Field { task, .. } = w.kind.spec().job else { return None };
        let map = &self.world.map;
        let tp = self.sp(target);
        // Left or right of the spot, facing it.
        let side = if hash01(i.wrapping_mul(31).wrapping_add(target)) < 0.5 { -1.0 } else { 1.0 };
        let beside = |p: Vec2, d: f32| (p + vec2(side * d, 1.5) * z, vec2(-side, 0.0));
        let ((at, dir), pose) = match task {
            sim::Task::CutTree => (beside(tp, 7.0), Pose::Chop),
            sim::Task::Quarry => (beside(tp, 9.0), Pose::Pick),
            sim::Task::PlantTree => (beside(tp, 5.0), Pose::Dig),
            sim::Task::Farm => match map.object[target as usize] {
                Object::Field { age } if age >= GRAIN_RIPE => (beside(tp, 8.0), Pose::Reap),
                _ => (beside(tp, 4.0), Pose::Sow),
            },
            sim::Task::Fish => {
                let water = map
                    .neighbors(target)
                    .find(|&nb| map.resource[nb as usize].kind == Deposit::Fish)
                    .or_else(|| map.neighbors(target).find(|&nb| map.terrain[nb as usize] == Terrain::Water))?;
                let wp = self.sp(water);
                ((tp.lerp(wp, 0.3), wp - tp), Pose::Fish)
            }
            sim::Task::Hunt => {
                let prey = w.prey.and_then(|id| self.world.animals.get(&id)).map_or(tp, |a| self.walker_pos(&a.walker));
                (beside(prey, 14.0), Pose::Shoot)
            }
        };
        Some((pose, at, dir))
    }

    /// The modelled figure of a worker at work (see [`Game::work_pose`]), in step with time `t`, and
    /// where it goes.
    fn vox_worker(&self, i: u32, z: f32, t: f32) -> Option<(&(art::Sprite, art::Sprite), art::Placement)> {
        let (pose, at, dir) = self.work_pose(i, z)?;
        let pair = self.art.models()?.worker(pose, dir, self.work_frame(pose, i, t));
        Some((pair, pair.0.place(at, z)))
    }

    /// The frame of `pose` worker `i` shows at time `t`.
    fn work_frame(&self, pose: Pose, i: u32, t: f32) -> usize {
        // Frames in order, at four a second: a long wind-up and a quick blow for tools, a slow
        // bob for the rod, the bow drawn and loosed.
        let seq: &[usize] = match pose {
            Pose::Chop | Pose::Pick | Pose::Dig => &[0, 0, 1, 2, 2, 1],
            Pose::Fish => &[0, 0, 1, 1, 0, 2],
            Pose::Reap => &[0, 1, 2, 2, 1, 0],
            Pose::Sow => &[0, 1, 2, 2],
            Pose::Shoot => &[0, 1, 1, 1, 2, 2],
        };
        let k = (t * 4.0 + hash01(i + 77) * 6.0) as usize;
        seq[k % seq.len()]
    }

    /// A ware lying at `p` (its middle) or carried there, `z` as for [`draw_ware`]: modelled in the
    /// modelled styles.
    fn draw_ware(&self, p: Vec2, z: f32, w: Ware) {
        match self.art.models() {
            Some(m) => {
                let sprite = m.ware(ware_index(w));
                sprite.draw(sprite.place(p + vec2(0.0, 1.5 * z), z), WHITE);
            }
            None => draw_ware(p, z, w),
        }
    }

    /// A ware in the HUD, `z` as for [`draw_ware`]: the modelled one baked large in the modelled
    /// styles.
    pub fn draw_ware_icon(&self, p: Vec2, z: f32, w: Ware) {
        match self.art.models() {
            Some(m) => m.ware_icon(ware_index(w)).draw_icon(Rect::new(p.x - 3.4 * z, p.y - 3.4 * z, 6.8 * z, 6.8 * z), WHITE),
            None => draw_ware(p, z, w),
        }
    }

    /// The animals in building `b`'s pens, or their `shadow`s.
    fn draw_herd(&self, b: usize, z: f32, shadow: bool) {
        let bl = &self.world.buildings[b];
        let sprite = self.art.get(bl.kind);
        let node = self.sp(bl.node);
        for v in self.herds.views(b) {
            let (Some(at), Some(ahead)) = (sprite.ground_point(v.pos), sprite.ground_point(v.pos + v.heading)) else { continue };
            let Some(s) = self.art.pen_animal(v.donkey, v.young, ahead - at, v.moving, v.phase) else { continue };
            let place = s.place(node + at * z, z);
            if shadow {
                s.draw_shadow(place, 1.0);
            } else {
                s.draw(place, WHITE);
            }
        }
    }

    /// Turning sails for a mill, placed on its sprite.
    fn sails_of(&self, b: usize, at: art::Placement) -> Option<art::Sails> {
        let bl = &self.world.buildings[b];
        if !bl.is_active() {
            return None;
        }
        let angle = self.sails.get(b).map_or(0.9, |s| s.0);
        self.art.get(bl.kind).sails(at, angle)
    }

    fn live_mill(&self, b: usize) -> Option<(&mill3d::Mill, f32)> {
        let bl = &self.world.buildings[b];
        if !bl.is_active() {
            return None;
        }
        Some((self.art.mill(bl.kind)?, self.sails.get(b).map_or(0.9, |s| s.0)))
    }

    fn draw_building(&self, b: usize, z: f32) {
        let bl = &self.world.buildings[b];
        if let Some((mill, angle)) = self.live_mill(b) {
            mill.draw(self.sp(bl.node), z, angle);
            return;
        }
        let sprite = self.art.get(bl.kind);
        let at = sprite.place(self.sp(bl.node), z);
        match bl.state {
            BuildState::Active => {
                // A modelled sawmill is drawn whole with its blade turned to its angle.
                let angle = self.sails.get(b).map_or(0.0, |s| s.0);
                // So is a live model with a turning part.
                match (self.art.models().filter(|_| bl.kind == BuildingKind::Sawmill), self.art.live(bl.kind)) {
                    (Some(m), _) => m.saw(angle).draw(at, WHITE),
                    (None, Some(live)) => live.frame(angle).draw(at, WHITE),
                    (None, None) => sprite.draw(at, WHITE),
                }
                if let Some(sails) = self.sails_of(b, at) {
                    sails.draw();
                }
                if let Some((sails, at)) = self.vox_sails(b, z) {
                    sails.draw(at, WHITE);
                }
                self.draw_herd(b, z, false);
                let emitters: Vec<_> = sprite.emitters().collect();
                self.fx.draw(b, self.sp(bl.node), z, &emitters);
            }
            BuildState::Construction { delivered, .. } => {
                // A faint ghost of the finished building, the work done so far (the modelled stage
                // with its scaffolding, or the painted sprite rising out of the ground), and the
                // material checklist beside the site.
                sprite.draw(at, Color::new(1.0, 1.0, 1.0, 0.16));
                match self.art.stage(bl.kind, bl.build_fraction()) {
                    Some(stage) => stage.draw(at, WHITE),
                    None => sprite.draw_rising(at, bl.build_fraction()),
                }
                draw_checklist(vec2(at.pos.x + at.size.x * 0.85, at.ground), z, bl.kind, &delivered, &|q, w| self.draw_ware(q, z, w));
            }
        }
    }

    /// A modelled tree, grown to its age.
    fn vox_tree(&self, n: NodeId, age: u32, z: f32) -> (&art::Sprite, art::Placement) {
        let sprite = self.art.models().expect("a modelled style").tree(n, self.is_pine(n));
        (sprite, sprite.place(self.sp(n), tree_scale(z, age, n)))
    }

    /// Rubble between neighbouring stone piles, so a cluster of stone nodes reads as one outcrop:
    /// two beds of rubble along each edge joining two piles and a pile in the middle of each
    /// triangle of three, smaller where the piles have been quarried down. Each piece sits at its own place on
    /// screen (following slopes) and is sorted by depth like any sprite. Only nodes on screen
    /// start an edge, so pieces at the very border may pop in a little late.
    fn push_rubble(&self, sprites: &mut Vec<(f32, Sprite)>, z: f32, on_screen: &dyn Fn(Vec2, f32) -> bool) {
        let map = &self.world.map;
        let stones = |n: Option<NodeId>| match n.map(|n| map.object[n as usize]) {
            Some(Object::Rock { amount }) => Some(amount),
            _ => None,
        };
        let scale = |amount: u8| z * (0.6 + 0.06 * amount.min(8) as f32);
        for n in 0..map.len() as NodeId {
            let Some(a) = stones(Some(n)) else { continue };
            let p = self.sp(n);
            if !on_screen(p, 60.0 * z) {
                continue;
            }
            let [e, se, sw] = [sim::E, sim::SE, sim::SW].map(|d| map.neighbor(n, d));
            for (k, nb) in [e, se, sw].into_iter().enumerate() {
                let Some(b) = stones(nb) else { continue };
                let q = self.sp(nb.expect("has stones"));
                let side = (q - p).perp().normalize_or_zero();
                for (i, t) in [0.36, 0.64].into_iter().enumerate() {
                    let seed = n.wrapping_mul(97) + (k * 7 + i) as u32;
                    let off = (hash01(seed) - 0.5) * 4.0 * z;
                    let at = p.lerp(q, t + (hash01(seed + 3) - 0.5) * 0.06) + side * off;
                    sprites.push((at.y, Sprite::Rubble(at, scale(a.min(b)), seed, false)));
                }
            }
            // The middles of the triangles below n: (n, E, SE) and (n, SE, SW).
            for (k, (u, v)) in [(e, se), (se, sw)].into_iter().enumerate() {
                if let (Some(b), Some(c)) = (stones(u), stones(v)) {
                    let at = (p + self.sp(u.expect("has stones")) + self.sp(v.expect("has stones"))) / 3.0;
                    let seed = n.wrapping_mul(131) + k as u32;
                    sprites.push((at.y, Sprite::Rubble(at, scale(a.min(b).min(c)), seed, true)));
                }
            }
        }
    }

    /// Where a walker heads (screen space) and how far through its stride pair it is (0..1).
    fn walk_pose(&self, w: &Walker, id: u32) -> (Vec2, f32) {
        let dir = match w.next {
            Some(n) => self.node_pos[n as usize] - self.node_pos[w.pos as usize],
            None => vec2(self.facing(w, id), 0.0),
        };
        let phase = voxart::walk_phase(w.path.len(), (w.step as f32 + self.alpha()) / STEP_TICKS as f32);
        (dir, phase)
    }

    /// The modelled figure for a walker: facing where it goes, in step with its stride.
    fn vox_person(&self, w: &Walker, id: u32, z: f32) -> (&(art::Sprite, art::Sprite), art::Placement) {
        let (dir, phase) = self.walk_pose(w, id);
        let pair = self.art.models().expect("a modelled style").person(dir, w.is_moving(), phase);
        (pair, pair.0.place(self.walker_pos(w), z))
    }

    fn draw_illustrated_person(&self, art: &art::IllustratedArt, walker: &Walker, id: u32, shirt: Option<Color>, ware: Option<Ware>, z: f32) {
        let (dir, phase) = self.walk_pose(walker, id);
        let frame = if walker.is_moving() { 1 + usize::from(phase >= 0.5) } else { 0 };
        let body = &art.carrier[frame];
        let p = self.walker_pos(walker);
        let at = body.place(p, z);
        let left = dir.x < 0.0;
        body.draw_facing(at, left, WHITE);
        if let Some(color) = shirt {
            art.cloth[frame].draw_facing(at, left, shirt_tint(color));
        }
        if let Some(load) = ware {
            self.draw_ware(p + vec2(if left { 3.0 } else { -3.0 }, -10.0) * z, z, load);
        }
    }

    /// A tree, stone heap or grain field in the illustrated style: its sprite and where it goes,
    /// the live model's once that is baked. Until then the painting stands in, or for a field that isn't ripe, nothing (it is drawn
    /// by `draw_field`).
    fn illustrated_nature(&self, object: &Sprite, z: f32) -> Option<(&art::Sprite, art::Placement)> {
        use live3d::nature;
        let art = self.art.illustrated()?;
        let pick = |n: NodeId| (n.wrapping_mul(2654435761) >> 7) as usize;
        let (live, painting, node, scale) = match *object {
            Sprite::Tree(n, age) => {
                let pine = self.is_pine(n);
                let growth = age.min(TREE_MATURE) as f32 / TREE_MATURE as f32;
                // Grows as the painting does; a young model is drawn as tall as its grown tree.
                let model = nature::tree_model(pine, pick(n), growth, |i| art.nature(i).map(|b| b.top));
                let live = model.and_then(|(i, _)| art.nature(i));
                let scale = tree_scale(z, age, n) * model.map_or(1.0, |(_, k)| k);
                (live, Some(if pine { &art.pine } else { &art.oak }), n, scale)
            }
            Sprite::Rock(n, amount) => {
                // Heaps are cut down as they are quarried, so they keep their scale.
                let live = art.nature(nature::stones(pick(n) >> 3, nature::stone_size(amount)));
                let scale = if live.is_some() { z } else { rock_scale(z, amount) };
                (live, Some(&art.stones), n, scale)
            }
            Sprite::Field(n, age) => {
                let live = art.nature(nature::field(nature::field_stage(age as f32 / GRAIN_RIPE as f32)));
                (live, (age >= GRAIN_RIPE).then_some(&art.wheat), n, z)
            }
            _ => return None,
        };
        let p = self.sp(node);
        match (live, painting) {
            (Some(baked), _) => Some((&baked.sprite, baked.sprite.place(p, scale))),
            (None, Some(sprite)) => Some((sprite, sprite.place(p, scale))),
            (None, None) => None,
        }
    }

    /// The baked soil under a live grain field of `age` in the illustrated style, and where it
    /// goes (flat on the ground, drawn with the yards under roads).
    fn illustrated_soil(&self, n: NodeId, age: u32, z: f32) -> Option<(&art::Sprite, art::Placement)> {
        use live3d::nature;
        let art = self.art.illustrated()?;
        art.nature(nature::field(nature::field_stage(age as f32 / GRAIN_RIPE as f32)))?;
        let soil = &art.nature(nature::SOIL)?.sprite;
        Some((soil, soil.place(self.sp(n), z)))
    }

    /// Draws a carrier, pack donkey, worker or deer as pixel art (or its `shadow`), when the pixel
    /// folk are on; returns whether it did.
    fn draw_pixel_folk(&self, s: &Sprite, z: f32, t: f32, shadow: bool) -> bool {
        let Some(px) = self.art.pixel_folk() else { return false };
        let draw = |sprite: &art::Sprite, at: art::Placement, tint: Color| {
            if shadow {
                sprite.draw_shadow(at, 1.0);
            } else {
                sprite.draw(at, tint);
            }
        };
        // A ware `top` world pixels above `p`, on a head or a donkey's back: lifted by the zoom
        // the folk are really drawn at, and its shadow cast from `p`'s ground.
        let load = |w: Ware, p: Vec2, top: f32| {
            let load = px.ware(ware_index(w));
            let mut at = load.place(p - vec2(0.0, top) * pixfolk::zoom(z), z);
            at.ground = p.y;
            draw(load, at, WHITE);
        };
        // A figure, its shirt tinted, and a ware on its head.
        let figure = |(body, cloth): &(art::Sprite, art::Sprite), p: Vec2, shirt: Color, ware: Option<Ware>| {
            draw(body, body.place(p, z), WHITE);
            if !shadow {
                cloth.draw(cloth.place(p, z), shirt_tint(shirt));
            }
            if let Some(w) = ware {
                load(w, p, pixfolk::HEAD_TOP);
            }
        };
        match *s {
            Sprite::Carrier(i) => {
                let c = &self.world.carriers[i as usize];
                let (dir, phase) = self.walk_pose(&c.walker, i);
                let p = self.walker_pos(&c.walker);
                let ware = c.carrying.map(|g| self.world.goods[&g].ware);
                if c.donkey {
                    let d = px.donkey(dir, c.walker.is_moving(), phase);
                    draw(d, d.place(p, z), WHITE);
                    if let Some(w) = ware {
                        load(w, p, pixfolk::LOAD_TOP);
                    }
                } else {
                    figure(px.person(dir, c.walker.is_moving(), phase, ware.is_some()), p, pixfolk::CARRIER_SHIRT, ware);
                }
            }
            Sprite::Worker(i) => {
                let w = &self.world.workers[i as usize];
                match self.work_pose(i, z) {
                    Some((pose, at, dir)) => figure(px.worker(pose, dir, self.work_frame(pose, i, t)), at, worker_shirt(w.kind), None),
                    None => {
                        let (dir, phase) = self.walk_pose(&w.walker, i + 10_000);
                        let p = self.walker_pos(&w.walker);
                        figure(px.person(dir, w.walker.is_moving(), phase, w.carrying.is_some()), p, worker_shirt(w.kind), w.carrying);
                    }
                }
            }
            Sprite::Animal(id) => {
                let a = &self.world.animals[&id];
                let (dir, phase) = self.walk_pose(&a.walker, id);
                let grazing = (t * 0.5 + id as f32 * 1.7).sin() > 0.3;
                let d = px.deer(dir, a.walker.is_moving(), phase, id.is_multiple_of(3), grazing);
                draw(d, d.place(self.walker_pos(&a.walker), z), WHITE);
            }
            _ => return false,
        }
        true
    }

    /// The modelled sprite of a stone pile, a deer or a pack donkey, and where it goes; `None` in
    /// the painted style and for anything else.
    fn vox_nature(&self, s: &Sprite, z: f32, t: f32) -> Option<(&art::Sprite, art::Placement)> {
        let models = self.art.models()?;
        let (sprite, at) = match *s {
            Sprite::Rock(n, amount) => (models.stones(n, amount), self.sp(n)),
            Sprite::Rubble(p, scale, seed, pile) => {
                let sprite = if pile { models.stones(seed, 5) } else { models.rubble(seed) };
                return Some((sprite, sprite.place(p, scale)));
            }
            Sprite::Animal(id) => {
                let a = &self.world.animals[&id];
                let (dir, phase) = self.walk_pose(&a.walker, id);
                // Every third deer is a stag; standing deer graze now and then.
                let grazing = (t * 0.5 + id as f32 * 1.7).sin() > 0.3;
                (models.deer(dir, a.walker.is_moving(), phase, id.is_multiple_of(3), grazing), self.walker_pos(&a.walker))
            }
            Sprite::Carrier(i) if self.world.carriers[i as usize].donkey => {
                let c = &self.world.carriers[i as usize];
                let (dir, phase) = self.walk_pose(&c.walker, i);
                (models.donkey(dir, c.walker.is_moving(), phase), self.walker_pos(&c.walker))
            }
            _ => return None,
        };
        Some((sprite, sprite.place(at, z)))
    }

    fn draw_vox_person(&self, w: &Walker, id: u32, shirt: Color, carrying: Option<Ware>, z: f32) {
        let ((body, cloth), at) = self.vox_person(w, id, z);
        body.draw(at, WHITE);
        cloth.draw(at, shirt_tint(shirt));
        if let Some(ware) = carrying {
            self.draw_ware(vec2(at.pos.x + at.size.x / 2.0, at.ground - 17.5 * z), z, ware);
        }
    }

    /// +1 facing right, -1 facing left; standing walkers keep a fixed per-id direction.
    fn facing(&self, w: &Walker, id: u32) -> f32 {
        let dx = w.next.map_or(0.0, |n| self.node_pos[n as usize].x - self.node_pos[w.pos as usize].x);
        if dx > 0.1 {
            1.0
        } else if dx < -0.1 || (dx.abs() <= 0.1 && hash01(id + 5) < 0.5) {
            -1.0
        } else {
            1.0
        }
    }
}

// ------------------------------------------------------------------ terrain

fn node_world(map: &Map, n: NodeId) -> Vec2 {
    let (x, y) = map.xy(n);
    vec2(
        x as f32 * TW + if y % 2 == 1 { TW * 0.5 } else { 0.0 },
        y as f32 * TH - map.height[n as usize] as f32 * HS,
    )
}

// ------------------------------------------------------------------ sprites

fn draw_polyline(pts: &[Vec2], width: f32, c: Color) {
    for w in pts.windows(2) {
        draw_line(w[0].x, w[0].y, w[1].x, w[1].y, width, c);
    }
    for p in pts {
        draw_circle(p.x, p.y, width / 2.0, c);
    }
}

fn tree_scale(z: f32, age: u32, n: NodeId) -> f32 {
    let g = 0.3 + 0.7 * (age.min(TREE_MATURE) as f32 / TREE_MATURE as f32);
    z * g * (0.85 + 0.3 * hash01(n))
}

/// Gentle sideways sway of a tree crown, in units of the tree's scale.
fn tree_sway(n: NodeId, t: f32) -> f32 {
    let phase = hash01(n + 11) * std::f32::consts::TAU;
    (t * 1.3 + phase).sin() * 0.45 + (t * 2.9 + phase * 1.7).sin() * 0.15
}

fn rock_scale(z: f32, amount: u8) -> f32 {
    z * (0.55 + amount as f32 * 0.08)
}

fn draw_tree(p: Vec2, z: f32, age: u32, n: NodeId, pine: bool, t: f32) {
    let s = tree_scale(z, age, n);
    let sway = tree_sway(n, t) * s;
    let hue = hash01(n + 7) * 0.12;
    let trunk = Color::from_rgba(95, 62, 35, 255);
    if pine {
        draw_line(p.x, p.y, p.x, p.y - 6.0 * s, 2.0 * s, trunk);
        let dark = Color::new(0.07 + hue * 0.4, 0.25 + hue, 0.18, 1.0);
        let lit = Color::new(0.15 + hue * 0.4, 0.38 + hue, 0.24, 1.0);
        for i in 0..3 {
            let f = i as f32;
            let base = p.y - 4.0 * s - f * 5.0 * s;
            let half = (7.5 - f * 1.8) * s;
            let sx = sway * (0.2 + f * 0.25);
            let apex = vec2(p.x + sx * 1.6, base - 9.0 * s);
            draw_triangle(vec2(p.x - half + sx, base), vec2(p.x + half + sx, base), apex, dark);
            draw_triangle(vec2(p.x - half + sx, base), vec2(p.x + sx, base + 0.5 * s), apex, lit);
        }
    } else {
        draw_line(p.x, p.y, p.x + sway * 0.3, p.y - 8.0 * s, 2.2 * s, trunk);
        let c = vec2(p.x + sway, p.y - 12.0 * s);
        draw_circle(c.x + 1.0 * s, c.y + 1.3 * s, 7.0 * s, Color::new(0.07 + hue, 0.24 + hue, 0.09, 1.0));
        draw_circle(c.x, c.y, 6.5 * s, Color::new(0.14 + hue, 0.40 + hue, 0.15, 1.0));
        draw_circle(c.x - 2.2 * s, c.y - 2.2 * s, 4.2 * s, Color::new(0.24 + hue, 0.53 + hue, 0.21, 1.0));
        draw_circle(c.x - 3.2 * s, c.y - 3.5 * s, 1.8 * s, Color::new(0.38 + hue, 0.66 + hue, 0.30, 1.0));
    }
}

fn draw_rock(p: Vec2, z: f32, amount: u8) {
    let s = rock_scale(z, amount);
    draw_circle(p.x - 3.0 * s, p.y - 3.0 * s, 5.0 * s, Color::from_rgba(104, 102, 108, 255));
    draw_circle(p.x + 3.0 * s, p.y - 4.0 * s, 6.0 * s, Color::from_rgba(134, 132, 138, 255));
    draw_circle(p.x + 1.5 * s, p.y - 6.5 * s, 2.5 * s, Color::from_rgba(182, 180, 186, 255));
    draw_circle(p.x - 4.0 * s, p.y - 4.5 * s, 1.6 * s, Color::from_rgba(150, 148, 154, 255));
}

fn draw_person(p: Vec2, z: f32, shirt: Color, carrying: Option<Ware>, moving: bool, working: bool, t: f32) {
    let bob = if moving { (t * 14.0).sin().abs() * 1.2 * z } else { 0.0 };
    let legs = Color::from_rgba(60, 50, 45, 255);
    draw_line(p.x - 1.0 * z, p.y, p.x - 1.0 * z, p.y - 4.0 * z - bob, 1.2 * z, legs);
    draw_line(p.x + 1.0 * z, p.y, p.x + 1.0 * z, p.y - 4.0 * z - bob, 1.2 * z, legs);
    draw_rectangle(p.x - 2.3 * z, p.y - 9.5 * z - bob, 4.6 * z, 5.8 * z, shirt);
    draw_rectangle(p.x + 0.6 * z, p.y - 9.5 * z - bob, 1.7 * z, 5.8 * z, shade(shirt, 0.78));
    draw_circle(p.x, p.y - 11.5 * z - bob, 2.2 * z, Color::from_rgba(240, 200, 165, 255));
    draw_circle(p.x - 0.4 * z, p.y - 12.6 * z - bob, 1.6 * z, Color::from_rgba(110, 75, 45, 255));
    if working {
        let a = (t * 10.0).sin() * 1.1 - 0.6;
        let hand = vec2(p.x + 2.0 * z, p.y - 8.0 * z);
        draw_line(hand.x, hand.y, hand.x + a.cos() * 7.0 * z, hand.y - a.sin() * 7.0 * z, 1.2 * z, Color::from_rgba(70, 60, 55, 255));
    }
    if let Some(w) = carrying {
        draw_ware(vec2(p.x, p.y - 16.0 * z - bob), z, w);
    }
}

/// Material checklist next to a construction site: delivered wares, empty slots for the missing ones.
fn draw_checklist(at: Vec2, z: f32, kind: BuildingKind, delivered: &sim::Stock, ware_at: &dyn Fn(Vec2, Ware)) {
    let cost = kind.cost();
    let mut i = 0;
    for ware in Ware::ALL {
        for k in 0..cost[ware] {
            let q = vec2(at.x + (i / 2) as f32 * 6.0 * z, at.y - (i % 2) as f32 * 6.0 * z);
            if k < delivered[ware] {
                ware_at(q, ware);
            } else {
                draw_rectangle_lines(q.x - 2.5 * z, q.y - 2.5 * z, 5.0 * z, 5.0 * z, 0.6 * z, Color::new(1.0, 1.0, 1.0, 0.5));
            }
            i += 1;
        }
    }
}

/// The tint for cloth baked from light greys (shirts, flags), so it ends up near `c`.
fn shirt_tint(c: Color) -> Color {
    let lift = |c: f32| (c / 0.88).min(1.0);
    Color::new(lift(c.r), lift(c.g), lift(c.b), 1.0)
}

/// The flags' cloth (one player, one colour).
const FLAG_BLUE: Color = Color::new(40.0 / 255.0, 90.0 / 255.0, 200.0 / 255.0, 1.0);

/// Index of `w` in [`Ware::ALL`] (and in `vox::props::WARES`).
fn ware_index(w: Ware) -> usize {
    Ware::ALL.iter().position(|&x| x == w).expect("every ware is in Ware::ALL")
}

fn worker_shirt(kind: BuildingKind) -> Color {
    match kind {
        BuildingKind::Woodcutter => Color::from_rgba(190, 60, 50, 255),
        BuildingKind::Forester => Color::from_rgba(60, 140, 70, 255),
        BuildingKind::Fisher => Color::from_rgba(50, 120, 150, 255),
        BuildingKind::Hunter => Color::from_rgba(110, 90, 50, 255),
        BuildingKind::Farm => Color::from_rgba(215, 185, 90, 255),
        _ => Color::from_rgba(90, 110, 150, 255),
    }
}

fn thick_line(a: Vec2, b: Vec2, w: f32) {
    draw_line(a.x, a.y, b.x, b.y, w, WHITE);
    draw_circle(b.x, b.y, w / 2.0, WHITE);
}

/// Valid-spot marker for the build tool, sized like the building class.
fn draw_size_icon(p: Vec2, z: f32, size: Size, c: Color) {
    let k = match size {
        Size::Small => 0.8,
        Size::Medium => 1.05,
        Size::Large => 1.35,
        Size::Mine => 1.0,
    };
    let z = z * k;
    if size == Size::Mine {
        // Crossed pick and shovel
        draw_line(p.x - 3.5 * z, p.y, p.x + 3.0 * z, p.y - 7.0 * z, 1.1 * z, c);
        draw_line(p.x + 3.5 * z, p.y, p.x - 3.0 * z, p.y - 7.0 * z, 1.1 * z, c);
        draw_triangle(vec2(p.x - 5.0 * z, p.y - 5.0 * z), vec2(p.x - 1.0 * z, p.y - 8.0 * z), vec2(p.x - 2.0 * z, p.y - 6.0 * z), c);
        return;
    }
    draw_rectangle(p.x - 3.0 * z, p.y - 4.0 * z, 6.0 * z, 4.0 * z, c);
    draw_triangle(vec2(p.x - 4.0 * z, p.y - 4.0 * z), vec2(p.x + 4.0 * z, p.y - 4.0 * z), vec2(p.x, p.y - 8.0 * z), c);
    if size == Size::Large {
        draw_rectangle(p.x + 3.5 * z, p.y - 3.0 * z, 3.0 * z, 3.0 * z, c);
    }
}

fn deposit_color(d: Deposit) -> Color {
    match d {
        Deposit::Coal => Color::from_rgba(30, 30, 34, 255),
        Deposit::Iron => Color::from_rgba(190, 95, 60, 255),
        Deposit::Gold => Color::from_rgba(250, 205, 60, 255),
        Deposit::Granite => Color::from_rgba(225, 225, 230, 255),
        Deposit::Fish => Color::from_rgba(200, 235, 255, 255),
        Deposit::None => BLANK,
    }
}

/// Stalk height of a grain field (world px).
fn field_height(age: u32) -> f32 {
    1.5 + 5.0 * (age.min(GRAIN_RIPE) as f32 / GRAIN_RIPE as f32)
}

/// A small patch of ploughed soil with grain rows, green when young and golden when ripe.
fn draw_field(p: Vec2, z: f32, age: u32, n: NodeId, t: f32) {
    let soil = Color::from_rgba(122, 92, 58, 255);
    let (hw, hh) = (11.0 * z, 5.5 * z);
    draw_triangle(vec2(p.x - hw, p.y), vec2(p.x, p.y - hh), vec2(p.x + hw, p.y), soil);
    draw_triangle(vec2(p.x - hw, p.y), vec2(p.x, p.y + hh), vec2(p.x + hw, p.y), shade(soil, 0.9));
    let f = age.min(GRAIN_RIPE) as f32 / GRAIN_RIPE as f32;
    let young = vec3(0.42, 0.66, 0.28);
    let ripe = vec3(0.88, 0.72, 0.30);
    let c = young.lerp(ripe, f * f);
    let stalk = Color::new(c.x, c.y, c.z, 1.0);
    let head = shade(stalk, 1.12);
    let h = field_height(age) * z;
    // Rows running along the diamond, back to front.
    for row in -2..=2 {
        let ry = row as f32 * 2.0 * z;
        let half = hw * (1.0 - (ry.abs() / hh).min(1.0)) * 0.85;
        let mut x = -half;
        let mut k = 0;
        while x <= half {
            let jitter = (hash01(n * 31 + (row + 3) as u32 * 7 + k) - 0.5) * 1.2 * z;
            let sway = (t * 1.8 + x * 0.2 + row as f32).sin() * 0.6 * z * f;
            let base = vec2(p.x + x + jitter, p.y + ry);
            let top = vec2(base.x + sway, base.y - h);
            draw_line(base.x, base.y, top.x, top.y, 0.7 * z, stalk);
            if f > 0.5 {
                draw_circle(top.x, top.y, 0.8 * z, head);
            }
            x += 2.2 * z;
            k += 1;
        }
    }
}

/// A roe deer; `dir` is +1 facing right, -1 facing left.
fn draw_deer(p: Vec2, z: f32, dir: f32, moving: bool, id: u32, t: f32) {
    let coat = Color::from_rgba(150, 98, 58, 255);
    let dark = Color::from_rgba(96, 62, 38, 255);
    let belly = Color::from_rgba(214, 186, 150, 255);
    let gait = if moving { (t * 12.0 + id as f32).sin() * 1.4 * z } else { 0.0 };
    let graze = !moving && (t * 0.5 + id as f32 * 1.7).sin() > 0.3;
    let x = |dx: f32| p.x + dx * dir * z;
    let body_y = p.y - 6.0 * z;
    for (lx, swing) in [(-3.2, gait), (-2.0, -gait), (2.6, -gait), (3.6, gait)] {
        draw_line(x(lx), body_y + 1.0 * z, x(lx) + swing * dir, p.y, 0.9 * z, dark);
    }
    draw_ellipse(x(0.0), body_y, 5.0 * z, 2.4 * z, 0.0, coat);
    draw_ellipse(x(0.0), body_y + 1.0 * z, 3.8 * z, 1.0 * z, 0.0, belly);
    draw_circle(x(-4.6), body_y - 0.8 * z, 1.0 * z, belly); // white rump
    let neck = vec2(x(3.8), body_y - 0.8 * z);
    let head = if graze { vec2(x(6.0), p.y - 1.6 * z) } else { vec2(x(5.4), body_y - 5.2 * z) };
    draw_line(neck.x, neck.y, head.x, head.y, 1.8 * z, coat);
    draw_ellipse(head.x + 0.8 * dir * z, head.y, 1.7 * z, 1.1 * z, 0.0, coat);
    draw_circle(head.x - 0.6 * dir * z, head.y - 1.3 * z, 0.6 * z, dark); // ear
    if id.is_multiple_of(3) {
        // Antlers
        let a = vec2(head.x - 0.2 * dir * z, head.y - 1.2 * z);
        draw_line(a.x, a.y, a.x - 0.6 * dir * z, a.y - 3.0 * z, 0.5 * z, dark);
        draw_line(a.x - 0.4 * dir * z, a.y - 1.8 * z, a.x + 0.8 * dir * z, a.y - 2.8 * z, 0.5 * z, dark);
    }
}

/// A pack donkey with its load on its back.
fn draw_donkey(p: Vec2, z: f32, dir: f32, carrying: Option<Ware>, moving: bool, t: f32) {
    let coat = Color::from_rgba(132, 124, 118, 255);
    let dark = Color::from_rgba(70, 64, 60, 255);
    let muzzle = Color::from_rgba(214, 206, 196, 255);
    let gait = if moving { (t * 12.0).sin() * 1.3 * z } else { 0.0 };
    let bob = if moving { (t * 24.0).sin().abs() * 0.6 * z } else { 0.0 };
    let x = |dx: f32| p.x + dx * dir * z;
    let body_y = p.y - 6.0 * z - bob;
    for (lx, swing) in [(-3.4, gait), (-2.2, -gait), (2.4, -gait), (3.4, gait)] {
        draw_line(x(lx), body_y + 1.0 * z, x(lx) + swing * dir, p.y, 1.1 * z, dark);
    }
    draw_ellipse(x(0.0), body_y, 5.2 * z, 2.7 * z, 0.0, coat);
    draw_line(x(-5.0), body_y - 0.5 * z, x(-6.0), body_y + 2.5 * z, 0.7 * z, dark); // tail
    let head = vec2(x(5.8), body_y - 3.6 * z);
    draw_line(x(3.6), body_y - 0.8 * z, head.x, head.y, 2.2 * z, coat);
    draw_ellipse(head.x + 0.8 * dir * z, head.y + 0.3 * z, 2.0 * z, 1.3 * z, 0.0, coat);
    draw_circle(head.x + 2.2 * dir * z, head.y + 0.6 * z, 0.9 * z, muzzle);
    for k in [0.0, 0.9] {
        let e = vec2(head.x - (0.6 + k) * dir * z, head.y - 1.0 * z);
        draw_line(e.x, e.y, e.x - 0.8 * dir * z, e.y - 3.2 * z, 0.8 * z, coat);
    }
    // Pack saddle
    draw_rectangle(x(-1.8).min(x(1.8)), body_y - 3.0 * z, 3.6 * z, 1.4 * z, Color::from_rgba(120, 50, 40, 255));
    if let Some(w) = carrying {
        draw_ware(vec2(x(0.0), body_y - 5.2 * z), z, w);
    }
}

/// A ware as a little icon, `z` = 1 for a 5 px wide one.
fn draw_ware(p: Vec2, z: f32, w: Ware) {
    let rgb = |r, g, b| Color::from_rgba(r, g, b, 255);
    let ink = rgb(40, 30, 25);
    let sq = |c: Color| {
        draw_rectangle(p.x - 2.5 * z, p.y - 2.5 * z, 5.0 * z, 5.0 * z, c);
        draw_rectangle_lines(p.x - 2.5 * z, p.y - 2.5 * z, 5.0 * z, 5.0 * z, 0.8 * z, ink);
    };
    let blob = |c: Color, rx: f32, ry: f32| {
        draw_ellipse(p.x, p.y, rx * z + 0.4 * z, ry * z + 0.4 * z, 0.0, ink);
        draw_ellipse(p.x, p.y, rx * z, ry * z, 0.0, c);
    };
    let lumps = |c: Color| {
        for (dx, dy, r) in [(-1.2, 0.8, 1.6), (1.3, 0.9, 1.5), (0.0, -0.9, 1.7)] {
            draw_circle(p.x + dx * z, p.y + dy * z, (r + 0.4) * z, ink);
            draw_circle(p.x + dx * z, p.y + dy * z, r * z, c);
        }
    };
    let sack = |c: Color| {
        blob(c, 2.4, 2.6);
        draw_line(p.x - 1.0 * z, p.y - 2.3 * z, p.x + 1.0 * z, p.y - 2.3 * z, 0.7 * z, ink);
    };
    match w {
        Ware::Log => {
            draw_rectangle(p.x - 3.0 * z, p.y - 1.6 * z, 6.0 * z, 3.2 * z, rgb(130, 80, 40));
            draw_rectangle_lines(p.x - 3.0 * z, p.y - 1.6 * z, 6.0 * z, 3.2 * z, 0.7 * z, ink);
            draw_circle(p.x + 3.0 * z, p.y, 1.6 * z, rgb(210, 170, 110));
        }
        Ware::Plank => {
            sq(rgb(232, 196, 120));
            draw_line(p.x - 2.5 * z, p.y, p.x + 2.5 * z, p.y, 0.5 * z, rgb(170, 130, 70));
        }
        Ware::Stone => blob(rgb(165, 165, 172), 2.7, 2.2),
        Ware::Tools => {
            sq(rgb(96, 104, 116));
            draw_line(p.x, p.y + 2.0 * z, p.x, p.y - 1.5 * z, 0.9 * z, rgb(200, 160, 100));
            draw_line(p.x - 1.8 * z, p.y - 1.6 * z, p.x + 1.8 * z, p.y - 1.6 * z, 1.3 * z, rgb(200, 205, 215));
        }
        Ware::Grain => sack(rgb(222, 188, 92)),
        Ware::Flour => sack(rgb(244, 240, 228)),
        Ware::Water => {
            draw_rectangle(p.x - 2.2 * z, p.y - 2.2 * z, 4.4 * z, 4.6 * z, rgb(120, 84, 52));
            draw_rectangle(p.x - 1.6 * z, p.y - 2.2 * z, 3.2 * z, 1.4 * z, rgb(90, 160, 220));
            draw_rectangle_lines(p.x - 2.2 * z, p.y - 2.2 * z, 4.4 * z, 4.6 * z, 0.7 * z, ink);
        }
        Ware::Bread => blob(rgb(196, 130, 64), 2.9, 1.9),
        Ware::Fish => {
            blob(rgb(140, 170, 190), 2.4, 1.3);
            draw_triangle(vec2(p.x + 2.0 * z, p.y), vec2(p.x + 3.6 * z, p.y - 1.4 * z), vec2(p.x + 3.6 * z, p.y + 1.4 * z), rgb(110, 140, 160));
        }
        Ware::Meat => {
            blob(rgb(190, 70, 64), 2.6, 2.0);
            draw_line(p.x + 1.5 * z, p.y - 1.0 * z, p.x + 3.2 * z, p.y - 2.4 * z, 0.9 * z, rgb(240, 232, 220));
        }
        Ware::Pig => {
            blob(rgb(238, 170, 170), 3.0, 2.2);
            draw_circle(p.x + 2.8 * z, p.y - 0.2 * z, 0.9 * z, rgb(220, 140, 145));
        }
        Ware::Beer => {
            sq(rgb(170, 110, 50));
            for dy in [-1.2, 1.2] {
                draw_line(p.x - 2.5 * z, p.y + dy * z, p.x + 2.5 * z, p.y + dy * z, 0.6 * z, ink);
            }
        }
        Ware::Coal => lumps(rgb(40, 40, 44)),
        Ware::IronOre => lumps(rgb(170, 90, 60)),
        Ware::Iron => {
            let c = rgb(150, 156, 166);
            draw_triangle(vec2(p.x - 3.0 * z, p.y + 1.5 * z), vec2(p.x + 3.0 * z, p.y + 1.5 * z), vec2(p.x + 2.0 * z, p.y - 1.5 * z), c);
            draw_triangle(vec2(p.x - 3.0 * z, p.y + 1.5 * z), vec2(p.x + 2.0 * z, p.y - 1.5 * z), vec2(p.x - 2.0 * z, p.y - 1.5 * z), c);
            draw_rectangle_lines(p.x - 3.0 * z, p.y - 1.5 * z, 6.0 * z, 3.0 * z, 0.6 * z, ink);
        }
        Ware::Gold => lumps(rgb(240, 200, 60)),
        Ware::Coin => {
            blob(rgb(245, 205, 70), 2.5, 2.5);
            draw_circle(p.x, p.y, 1.2 * z, rgb(220, 175, 40));
        }
        Ware::Sword => {
            draw_line(p.x - 2.5 * z, p.y + 2.5 * z, p.x + 2.8 * z, p.y - 2.8 * z, 1.1 * z, rgb(210, 214, 222));
            draw_line(p.x - 2.4 * z, p.y + 0.4 * z, p.x - 0.4 * z, p.y + 2.4 * z, 0.9 * z, rgb(150, 110, 60));
        }
        Ware::Shield => {
            blob(rgb(170, 50, 45), 2.4, 2.8);
            draw_line(p.x, p.y - 2.6 * z, p.x, p.y + 2.6 * z, 0.7 * z, rgb(230, 200, 90));
        }
        Ware::Donkey => {
            blob(rgb(132, 124, 118), 2.6, 2.0);
            draw_line(p.x + 1.6 * z, p.y - 1.4 * z, p.x + 2.4 * z, p.y - 3.4 * z, 0.8 * z, rgb(132, 124, 118));
        }
    }
}

fn shade(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

fn hash01(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B1);
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EB_CA77);
    x ^= x >> 13;
    (x & 0xFFFF) as f32 / 65535.0
}
