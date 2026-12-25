//! Roadfolk POC front-end: draws the `sim` world with macroquad and turns input into sim Commands.
//! All game rules live in the `sim` crate; this file only renders and handles input.

mod args;
mod art;
mod clock;
mod digs;
mod figures;
mod fx;
mod gfx;
mod herds;
mod hud;
mod live3d;
mod menu;
mod mesh_buffer;
mod mill3d;
mod pixfolk;
mod preview;
mod roads;
mod saves;
mod shaders;
mod store;
mod sunlight;
mod tune;
mod walk;
mod web;

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use args::{Args, LookAt};
use art::Art;
use gfx::Gfx;
use macroquad::prelude::*;
use sim::{
    BuildState, BuildingKind, Command, Deposit, GRAIN_RIPE, Job, Map, NodeId, Object, Regions,
    RuinKind, STEP_TICKS, Size, TICKS_PER_SECOND, TREE_MATURE, Terrain, TransportMetrics, Walker,
    Ware, WorkerState, World, scenario,
};
use vox::models::Pose;

const TW: f32 = 32.0; // horizontal node spacing (world px)
const TH: f32 = 20.0; // row spacing (squashed for a 2.5D look)
const HS: f32 = 3.0; // pixels per height unit
const TOP_BAR: f32 = 44.0;
const BOTTOM_BAR: f32 = 30.0;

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
    KeepAll(Ware),
    /// Lower or raise a ware's stock target (by 10 with Shift held).
    StockTarget {
        ware: Ware,
        up: bool,
    },
    Demo,
    Walk,
    /// Toggle names on the overhead map.
    Regions,
    /// Open the game menu (save, load, options...).
    Menu,
    Pause,
    Slower,
    Faster,
    /// Close the Works Office issue overview panel.
    CloseOffice,
    /// Page through overflow issues in the Works Office panel.
    OfficePrev,
    OfficeNext,
    /// Pin (and pan to, in overhead view) a problem site or bottleneck flag from the Works office.
    PinIssue(NodeId),
    /// Close the dig site panel.
    CloseSite,
    /// Post the next dig at a dig site (a building id).
    PostDig(u32),
    /// Clear the active pinned target.
    ClearPin,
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
        vec2(
            screen_width() / 2.0,
            (screen_height() + (TOP_BAR - BOTTOM_BAR) * self.ui) / 2.0,
        )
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
    Field(NodeId, u32),
    Animal(u32),
    Flag(u32),
    Building(u32),
    Carrier(u32),
    Worker(u32),
    /// A worker walking in to a finished building, by index in `world.recruits`.
    Recruit(u32),
    /// A landmark ruin, by its index in `world.ruins`.
    Ruin(u32),
    Portal(Vec2, live3d::ruins::portal::PortalArt),
}

struct Game {
    world: World,
    metrics: TransportMetrics,
    regions: Regions,
    show_regions: bool,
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
    roads: roads::Layer,
    sprites: Vec<(f32, Sprite)>,
    art: Art,
    hover: Option<NodeId>,
    drag: Option<(Vec2, Vec2, bool)>,
    palette_open: bool,
    stock_open: bool,
    /// Active Works office currently being visited (opens the settlement issue overview panel).
    office_open: Option<u32>,
    /// The dig site whose panel is open (a building id).
    site_open: Option<u32>,
    /// Current page index in the Works Office issue list.
    office_page: usize,
    /// Tick-cached `(tick, summary, issues)` so `over_hud`/`hud_hit`/`draw_ui` don't recompute
    /// Dijkstras or sort sample buffers multiple times per frame.
    office_cache:
        std::cell::RefCell<Option<(u64, sim::TransportSummary, Vec<sim::SettlementIssue>)>>,
    /// Site or bottleneck flag pinned from the Works office.
    pinned_node: Option<NodeId>,
    /// Timestamp of the last handled touch start, used to ignore delayed synthesized mouse clicks.
    last_tap: f64,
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
        // GLES can't read pixels back from a multisampled window (the GPU off-screen run's
        // screenshots); the scene has its own multisampled target either way.
        sample_count: if std::env::var_os(GPU_OFFSCREEN).is_some() {
            1
        } else {
            4
        },
        // The scene renders into a multisampled target, which the browser only offers on WebGL 2.
        platform: macroquad::miniquad::conf::Platform {
            webgl_version: macroquad::miniquad::conf::WebGLVersion::WebGL2,
            // GLES copies the window into a screenshot's RGBA texture only if it has alpha too.
            framebuffer_alpha: std::env::var_os(GPU_OFFSCREEN).is_some(),
            // The off-screen re-run on a GPU (see `rerun_offscreen`) draws through a headless
            // Wayland compositor; everything else keeps to X11.
            linux_backend: if std::env::var_os(GPU_OFFSCREEN).is_some() {
                macroquad::miniquad::conf::LinuxBackend::WaylandOnly
            } else {
                macroquad::miniquad::conf::LinuxBackend::X11Only
            },
            ..Default::default()
        },
        ..Default::default()
    }
}

/// `--headless`: no window, no GPU. Builds the demo economy (there is no player to build anything)
/// and prints what it makes per in-game minute.
fn run_headless(args: &Args) {
    let seed = saves::seed_from_text(args.seed.as_deref().unwrap_or("42"));
    let sc = args.demo.unwrap_or(scenario::Scenario::Economy);
    let mut world = World::with_size(seed, args.map_size.unwrap_or(World::DEFAULT_MAP_SIZE));
    let built = scenario::build_scenario(&mut world, sc);
    println!(
        "seed {seed}: {} with {} buildings, {} roads",
        sc.title(),
        built.len(),
        world.roads.len()
    );
    if let Err(e) = sim::report::run(&mut world, args.minutes, &mut std::io::stdout().lock()) {
        eprintln!("{e}");
    }
}

/// Writes what's on screen to the PNG `path`, opaque: the GPU off-screen run's window has an
/// alpha channel (see `window_conf`), which blending leaves below 1 under the HUD and sky.
pub fn save_screen(path: &str) {
    let mut image = get_screen_data();
    for alpha in image.bytes.iter_mut().skip(3).step_by(4) {
        *alpha = 255;
    }
    image.export_png(path);
}

/// Set for the off-screen re-run that draws through a headless Wayland compositor on the GPU.
const GPU_OFFSCREEN: &str = "ROADFOLK_GPU_OFFSCREEN";
/// Set for any off-screen re-run, so it doesn't re-run again.
const INNER: &str = "ROADFOLK_OFFSCREEN";

/// Screenshots render off screen so no window appears and nothing grabs the mouse. Re-runs this
/// binary on a GPU through a headless Wayland compositor (`weston`) where there is one, else on a
/// virtual X display (`xvfb-run`, software GL); returns its exit code, or `None` when we already
/// are the inner run or neither is installed (then the screenshot uses a normal window).
/// `ROADFOLK_NO_GPU=1` skips the GPU.
fn rerun_offscreen(size: (i32, i32)) -> Option<i32> {
    if std::env::var_os(INNER).is_some() {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    #[cfg(target_os = "linux")]
    if std::env::var_os("ROADFOLK_NO_GPU").is_none()
        && let Some(code) = rerun_on_gpu(&exe, size)
    {
        return Some(code);
    }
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

/// Create output directories before opening a window or baking the art.
#[cfg(not(target_arch = "wasm32"))]
fn prepare_output_dirs(args: &Args) -> Result<(), String> {
    use std::{fs, path::Path};

    let create = |flag: &str, dir: &Path| {
        fs::create_dir_all(dir)
            .map_err(|e| format!("{flag}: cannot create directory {}: {e}", dir.display()))
    };
    if let Some(path) = args.screenshot.as_deref().map(Path::new) {
        if path.file_name().is_none() || path.is_dir() {
            return Err(format!(
                "--screenshot: expected a file path, got {}",
                path.display()
            ));
        }
        if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
            create("--screenshot", dir)?;
        }
    }
    if let Some(dir) = &args.walk_lineup {
        create("--walk-lineup", Path::new(dir))?;
    }
    Ok(())
}

fn main() {
    let (args, errors) = Args::parse(web::args());
    args::report_errors(&errors);
    if args.help {
        #[cfg(not(target_arch = "wasm32"))]
        {
            println!("{}", args::HELP);
            return;
        }
        #[cfg(target_arch = "wasm32")]
        macroquad::logging::info!("{}", args::HELP);
    }
    if args.headless {
        run_headless(&args);
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Err(e) = prepare_output_dirs(&args) {
        eprintln!("{e}");
        std::process::exit(1);
    }
    if (args.screenshot.is_some() || args.walk_test || args.walk_lineup.is_some())
        && !args.visible
        && let Some(code) = rerun_offscreen(args.size)
    {
        std::process::exit(code);
    }
    live3d::DEBUG_PARTS.store(args.debug_parts, Ordering::Relaxed);
    if args.lineup {
        let _ = live3d::ONLY_KINDS.set(args.kinds.clone());
        let _ = live3d::NATURE_LINEUP.set(args.nature);
    }
    macroquad::Window::from_config(window_conf(args.size), play(args));
}

/// Re-runs this binary inside a headless `weston` drawing with GL on the first GPU render node,
/// returning its exit code, or `None` when there is no render node or weston won't start.
#[cfg(target_os = "linux")]
fn rerun_on_gpu(exe: &std::path::Path, size: (i32, i32)) -> Option<i32> {
    use std::os::unix::fs::DirBuilderExt;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let gpu = std::fs::read_dir("/dev/dri")
        .ok()?
        .flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with("renderD"));
    if !gpu {
        return None;
    }
    // Weston's socket path must stay under 108 bytes, so the runtime directory is short.
    let dir = std::path::PathBuf::from(format!("/tmp/roadfolk-wl-{}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&dir).ok()?;
    let log = std::fs::File::create(dir.join("weston.log")).ok();
    let weston = Command::new("weston")
        .args([
            "--backend=headless",
            "--renderer=gl",
            "--socket=wl",
            "--idle-time=0",
        ])
        .arg(format!("--width={}", size.0))
        .arg(format!("--height={}", size.1))
        .env("XDG_RUNTIME_DIR", &dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log.map_or(Stdio::null(), Stdio::from))
        .spawn();
    let code = weston.ok().and_then(|mut weston| {
        let start = Instant::now();
        let ready = loop {
            if dir.join("wl").exists() {
                break true;
            }
            if start.elapsed() > Duration::from_secs(5)
                || weston.try_wait().ok().flatten().is_some()
            {
                break false;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let code = ready
            .then(|| {
                Command::new(exe)
                    .args(std::env::args_os().skip(1))
                    .env(INNER, "1")
                    .env(GPU_OFFSCREEN, "1")
                    .env("XDG_RUNTIME_DIR", &dir)
                    .env("WAYLAND_DISPLAY", "wl")
                    .env_remove("DISPLAY")
                    .status()
                    .ok()
            })
            .flatten()
            .map(|s| s.code().unwrap_or(1));
        let _ = weston.kill();
        let _ = weston.wait();
        code
    });
    let _ = std::fs::remove_dir_all(&dir);
    code
}

/// Initial display scale: `--ui-scale`, then `ROADFOLK_UI_SCALE`, then the scale chosen in the
/// options (`saved`), then the desktop's scale hints.
/// Under XWayland with zero-scaling (e.g. Hyprland) the window gets raw pixels and no DPI info,
/// so fall back to the toolkit scale variables the desktop sets for GTK/Qt apps.
fn detect_scale(cli: Option<f32>, saved: Option<f32>) -> f32 {
    let env = |k: &str| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
    };
    let s = cli
        .or_else(|| env("ROADFOLK_UI_SCALE"))
        .or(saved)
        .unwrap_or_else(|| {
            if screen_dpi_scale() > 1.0 {
                1.0 // macroquad already works in logical pixels
            } else {
                env("GDK_SCALE")
                    .or_else(|| env("QT_SCALE_FACTOR"))
                    .unwrap_or(1.0)
            }
        });
    if s.is_finite() && s > 0.0 {
        s.clamp(MIN_SCALE, MAX_SCALE)
    } else {
        1.0
    }
}

async fn play(args: Args) {
    if let Some(path) = &args.tune {
        tune::watch(path);
    }
    // Screenshots are reproducible: they ignore the player's options and never save.
    let screenshot = args.screenshot.is_some() || args.walk_test || args.walk_lineup.is_some();
    if screenshot {
        clock::set_capture_frame(0);
    }
    let options = if screenshot {
        saves::Options::default()
    } else {
        saves::Options::load()
    };
    let start = if args.resume {
        menu::Start::Continue
    } else if args.walk
        || args.demo.is_some()
        || args.seed.is_some()
        || (args.map_size.is_some() && args.menu.is_none())
        || (screenshot && args.menu.is_none())
        || args.warmup > 0
    {
        let size = args.map_size.unwrap_or(World::DEFAULT_MAP_SIZE);
        menu::Start::New {
            seed_text: args.seed.clone().unwrap_or_default(),
            demo: args.demo,
            size,
        }
    } else {
        menu::Start::Menu
    };
    let scale = detect_scale(args.ui_scale, options.scale);
    let mut app = menu::App::new(start, scale, options, !screenshot);
    if let Some(size) = args.map_size {
        // `--menu new --map-size 96` opens the new-game page on that size.
        app.map_size = size;
    }
    if args.dig_stage.is_some() {
        app.preview_only();
    }
    let game = &mut app.game;
    if let Some(z) = args.zoom {
        game.view.zoom = z.clamp(0.5, 3.5);
    }
    for _ in 0..args.warmup {
        game.step_sim();
    }
    if let Some((tier, stage)) = args.dig_stage {
        digs::show_stage(&mut game.world, tier, stage);
    }
    // Walk portraits render their own meshes. Building residents wear their trade outfits.
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(dir) = &args.walk_lineup {
        if args.ruins {
            walk::ruin_lineup(game, &args.ruin_names, dir);
        } else if args.nature {
            walk::nature_lineup(game, dir);
        } else if let Some(count) = args.turntable.filter(|_| args.animals) {
            walk::animal_turntables(game, dir, count, args.sculpts);
        } else {
            game.art.skip_map_baking();
            // Counter residents are ready at startup. Only field trades need the
            // background outfit bake. An empty filter includes every trade.
            if !args.kinds.is_empty()
                && args
                    .kinds
                    .iter()
                    .all(|&kind| pixfolk::Trade::of(kind) == pixfolk::Trade::Carrier)
            {
                game.art.skip_folk_baking();
            }
            game.art.finish_baking();
            walk::lineup(game, &args.kinds, dir, args.turntable);
        }
        return;
    }
    let fast_test = args.walk_test && args.screenshot.is_none();
    if args.lineup || fast_test {
        game.art.skip_folk_baking();
    }
    if fast_test && args.portal_test {
        game.art.bake_only_portals();
    } else if args.walk_test && (fast_test || !args.dig_test) {
        // Dig captures need the map landmark to show where the delivery road ends.
        game.art.skip_map_baking();
    }
    if let Some(spec) = &args.look_at {
        match look_target(&game.world.map, spec) {
            Some(n) => game.view.cam = game.node_pos[n as usize],
            None => args::report_errors(&[match spec {
                LookAt::Forest => "--look-at: no woods with stones found".into(),
                LookAt::Node(x, y) => format!(
                    "--look-at: {x},{y} is outside the {}x{} map",
                    game.world.map.w, game.world.map.h
                ),
            }]),
        }
    }
    if args.walk {
        game.run(Action::Walk);
    }
    if let (Some((deg, steps)), Some(walk)) = (args.circle, game.walk.as_mut())
        && !walk.circle(&game.world, deg.to_radians(), steps)
    {
        args::report_errors(&[
            "--circle: no room to stand there (off the map or in water); try fewer steps".into(),
        ]);
    }
    if let (Some(deg), Some(walk)) = (args.look_up, game.walk.as_mut()) {
        walk.look_up(deg.to_radians());
    }
    // Captures cannot depend on how much work fits in a wall-clock bake budget. The
    // interactive nature lineup still fills in a few models at a time.
    if screenshot || (args.lineup && !args.nature) {
        if !args.lineup {
            game.art.want_ruins(&game.world);
        }
        game.art.finish_baking();
    }
    if let Some(page) = &args.menu
        && let Err(e) = app.show(page)
    {
        args::report_errors(&[e.into()]);
    }
    let game = &mut app.game;
    game.palette_open = args.palette;
    game.stock_open = args.stock;
    #[cfg(target_arch = "wasm32")]
    if web::agent_enabled() {
        return frames(app, args, screenshot, web::observer()).await;
    }
    frames(app, args, screenshot, |_| {}).await;
}

// Specialize the ordinary loop with a no-op: no clock checks or JS calls for steering by default.
async fn frames(
    mut app: menu::App,
    args: Args,
    screenshot: bool,
    mut observe: impl FnMut(&menu::App),
) {
    const WALK_TEST_FRAME: u32 = 3;
    let mut screenshot_frame = args.screenshot_frame;
    if args.walk_test {
        app.game.paused = true;
        prevent_quit();
        // Capture the settlement after the scenario has run and a new frame has drawn it.
        screenshot_frame = screenshot_frame.max(WALK_TEST_FRAME + 1);
    }
    // Native only: the browser paces frames itself, and `Instant` panics on the web.
    let frame_budget = args
        .max_fps
        .filter(|_| !cfg!(target_arch = "wasm32"))
        .map(|fps| Duration::from_secs_f64(1.0 / f64::from(fps.get())));
    let mut frame = 0;
    let mut lineup_scroll = 0.0;
    loop {
        if screenshot {
            clock::set_capture_frame(frame);
        }
        let frame_start = frame_budget.map(|_| Instant::now());
        tune::poll();
        if (args.lineup || args.walk_test) && is_quit_requested() {
            break;
        }
        if args.lineup {
            if args.nature {
                app.game.art.prepare_frame(args.zoom.unwrap_or(2.0));
                set_default_camera();
                live3d::lineup::draw_nature(
                    &app.game.art,
                    args.zoom.unwrap_or(2.0),
                    &mut lineup_scroll,
                );
            } else {
                live3d::lineup::draw(
                    &app.game.art,
                    args.zoom.unwrap_or(2.0),
                    &args.kinds,
                    &mut lineup_scroll,
                );
            }
        } else if !app.frame() {
            break;
        }
        observe(&app);
        frame += 1;
        if args.walk_test && frame == WALK_TEST_FRAME {
            if args.dig_test {
                walk::dig_smoke(&mut app.game, args.screenshot.as_deref(), args.portal_test);
            } else {
                walk::smoke(&mut app.game, args.screenshot.as_deref());
            }
            if args.screenshot.is_none() {
                return;
            }
        }
        if let Some(path) = &args.screenshot
            && frame == screenshot_frame
        {
            save_screen(path);
            return;
        }
        if let Some((budget, start)) = frame_budget.zip(frame_start) {
            std::thread::sleep(budget.saturating_sub(start.elapsed()));
        }
        next_frame().await;
    }
    if args.walk_test {
        eprintln!("walk-test ended before the run completed");
        std::process::exit(1);
    }
}

impl Game {
    fn new(world: World, scale: f32) -> Game {
        let hq_size = world.hq_size();
        let gfx = Gfx::new(&world.map, TW);
        let metrics = TransportMetrics::new(&world);
        let mut game = Game {
            view: View {
                cam: Vec2::ZERO,
                zoom: 1.6,
                scale,
                ui: scale,
            },
            regions: world.regions(),
            show_regions: false,
            world,
            metrics,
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
            roads: roads::Layer::default(),
            sprites: Vec::new(),
            art: Art::load(hq_size),
            hover: None,
            drag: None,
            palette_open: false,
            stock_open: false,
            office_open: None,
            site_open: None,
            office_page: 0,
            office_cache: std::cell::RefCell::new(None),
            pinned_node: None,
            last_tap: -1.0,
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
        self.walk_scene = self.walk_scene.take().filter(|scene| scene.fits(&world));
        self.regions = world.regions();
        self.metrics = TransportMetrics::new(&world);
        if self.world.hq_size() != world.hq_size() {
            self.art.reload_buildings(world.hq_size());
        }
        self.world = world;
        self.gfx.set_map(&self.world.map, TW);
        self.fresh_start();
    }

    /// In the walk, find the ruin the walker sees (`Walk::sighted_ruin`) and say so. Overhead
    /// play finds nothing.
    pub(crate) fn discover_ruins(&mut self) {
        let Some(walk) = &mut self.walk else { return };
        if let Some(ruin) = walk.sighted_ruin(&self.world)
            && self.world.apply(Command::DiscoverRuin(ruin)).is_ok()
        {
            walk.show_found(ruin);
        }
    }

    pub(crate) fn step_sim(&mut self) {
        self.world.tick();
        self.metrics.observe(&self.world);
    }

    fn fresh_start(&mut self) {
        let map = &self.world.map;
        self.node_pos = (0..map.len() as NodeId)
            .map(|n| node_world(map, n))
            .collect();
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
            clock::now() + 8.0,
        ));
        self.hover = None;
        self.drag = None;
        self.palette_open = false;
        self.stock_open = false;
        self.office_open = None;
        self.site_open = None;
        self.office_page = 0;
        self.office_cache.borrow_mut().take();
        self.pinned_node = None;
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
        self.msg = Some((text.into(), clock::now() + 4.0));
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
            Some(b) => a.lerp(
                self.node_pos[b as usize],
                ((w.step as f32 + self.alpha()) / STEP_TICKS as f32).min(1.0),
            ),
            None => a,
        };
        self.view.to_screen(p)
    }

    // ------------------------------------------------------------------ input

    fn update(&mut self, mode: Mode) {
        let frame_dt = clock::dt();
        let dt = f64::from(frame_dt);
        if mode == Mode::Play {
            self.input(dt);
            self.discover_ruins();
        } else {
            self.view.ui = self.fit_ui_scale(self.view.scale);
            self.hover = None;
            self.drag = None;
        }
        if mode == Mode::Attract {
            // A slow drift around the headquarters, like a visitor looking around.
            let t = clock::now() as f32;
            self.view.cam =
                self.hq_pos() + vec2((t * 0.045).sin() * 260.0, (t * 0.031).sin() * 110.0 - 30.0);
            self.view.zoom = 1.45;
        }
        if mode == Mode::Frozen {
            return;
        }

        // Fixed-timestep simulation
        if !self.paused {
            let step = 1.0 / TICKS_PER_SECOND as f64;
            self.acc += dt.min(0.25) * self.speed as f64;
            let mut budget = 200;
            while self.acc >= step && budget > 0 {
                self.step_sim();
                self.acc -= step;
                budget -= 1;
            }
            if budget == 0 {
                self.acc = 0.0;
            }
        }

        // Mill sails spin up while the miller works and coast to a stop when idle. So does the
        // sawmill's blade, in real time: at x16 its few frames would strobe.
        let real_dt = if self.paused { 0.0 } else { frame_dt.min(0.1) };
        let dt = if self.paused {
            0.0
        } else {
            dt as f32 * self.speed as f32
        };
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
            let target = if b.work_timer > 0 || b.kind == BuildingKind::IronSmelter {
                full
            } else {
                0.0
            };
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
            // Only active buildings have herds. On the map the pens arrive with the live model.
            if !matches!(bl.state, BuildState::Active) {
                return None;
            }
            let (pens, flag) = if self.walk.is_some() {
                walk::herd_ground(donkey)
            } else {
                let sprite = art.get(bl.kind);
                if sprite.pens().is_empty() {
                    return None;
                }
                let offset = node_pos[world.flags[bl.flag as usize].node as usize]
                    - node_pos[bl.node as usize];
                (sprite.pens(), sprite.ground_coords(offset)?)
            };
            let progress = (bl.work_timer > 0).then(|| match bl.spec().job {
                Job::Produce { ticks, .. } => 1.0 - bl.work_timer as f32 / ticks.max(1) as f32,
                _ => 0.5,
            });
            Some(herds::Source {
                donkey,
                pens,
                flag,
                staffed: bl.staffed,
                progress,
                waiting: bl.output.len(),
            })
        });

        // Smoke, sparks and the rest follow work like the sails, in real time (x16 would turn
        // smoke into a jet), standing still while paused. First person draws the live models, so
        // their emitters (where they are is the walk's business; only the kinds and order matter).
        let world = &self.world;
        let walk = self.walk.is_some();
        self.fx
            .update(world.buildings.len(), real_dt, |b, emitters| {
                let bl = &world.buildings[b];
                if !matches!(bl.state, BuildState::Active) {
                    return None;
                }
                if walk {
                    emitters.extend(
                        art.walk_emitters(bl.kind)
                            .iter()
                            .map(|&(k, _)| (k, Vec2::ZERO)),
                    );
                } else {
                    emitters.extend(art.get(bl.kind).emitters());
                }
                if emitters.is_empty() {
                    return None;
                }
                // The headquarters' hearth is always lit; trades smoke while they work.
                let target = if bl.kind == BuildingKind::Headquarters || bl.work_timer > 0 {
                    1.0
                } else {
                    0.0
                };
                Some(target)
            });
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
                self.say(format!(
                    "Display scale {:.0}%  (Ctrl +/- to change, Ctrl 0 to reset)",
                    self.view.scale * 100.0
                ));
            }
        }
        self.view.ui = self.fit_ui_scale(self.view.scale);
        let s = self.view.ui;
        if self.portal_input(mouse) {
            return;
        }
        let over_ui = self.over_hud(mouse);

        // Mouse wheel scrolls Works Office issue pages when hovering over the open panel.
        let (_, wheel) = mouse_wheel();
        if wheel != 0.0 && self.over_office(mouse) {
            if wheel < 0.0 {
                self.run(Action::OfficeNext);
            } else {
                self.run(Action::OfficePrev);
            }
        }

        // Camera
        if let Some(walk) = &mut self.walk {
            if walk.input(&self.world, &self.regions, mouse, dt as f32, over_ui) {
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
            (KeyCode::R, Action::Regions),
        ];
        for (k, a) in keys {
            if is_key_pressed(k) {
                self.run(a);
            }
        }
        if is_key_pressed(KeyCode::Escape) {
            if self.office_open.is_some() {
                self.office_open = None;
            } else if self.site_open.is_some() {
                self.site_open = None;
            } else if self.palette_open {
                self.palette_open = false;
            } else if self.road_start.is_some() || self.tool != Tool::Inspect {
                self.cancel();
            } else if self.pinned_node.is_some() {
                self.pinned_node = None;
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

        // Mouse (and single-finger tap on touch screens, debounced against synthesized mouse clicks)
        let now = clock::now();
        if let Some(t) = touches()
            .into_iter()
            .find(|t| t.phase == TouchPhase::Started)
        {
            self.last_tap = now;
            self.hover = self.hover_at(t.position);
            self.left_click(t.position);
        } else if is_mouse_button_pressed(MouseButton::Left) && now - self.last_tap > 0.35 {
            self.hover = self.hover_at(mouse);
            self.left_click(mouse);
        } else {
            self.hover = self.hover_at(mouse);
        }
    }

    fn hover_at(&self, mouse: Vec2) -> Option<NodeId> {
        if self.over_hud(mouse) {
            return None;
        }
        let n = if let Some(walk) = &self.walk {
            walk.pick(&self.world, mouse)?
        } else {
            self.pick(mouse)?
        };
        // A flag in the shrine yard stays selectable, including as a road endpoint.
        if self.world.flag_at(n).is_none()
            && let Some(r) = self.world.ruins.at(n)
        {
            match self.tool {
                Tool::Build(BuildingKind::DigSite) => {
                    return self.world.dig_spot(r.node).or(Some(n));
                }
                Tool::Inspect => {
                    if let Some(id) = self.world.dig_site(r.node) {
                        return Some(self.world.buildings[id as usize].node);
                    }
                }
                _ => {}
            }
        }
        Some(n)
    }

    fn left_click(&mut self, mouse: Vec2) {
        if let Some(a) = self.hud_hit(mouse) {
            self.run(a);
        } else if !self.over_hud(mouse)
            && let Some(n) = self.hover
        {
            self.click(n);
        }
    }

    fn run(&mut self, a: Action) {
        match a {
            Action::Tool(t) => {
                self.tool = t;
                self.road_start = None;
                self.palette_open = false;
                self.office_open = None;
                self.site_open = None;
            }
            Action::Palette => {
                self.palette_open.toggle();
                if self.palette_open {
                    self.office_open = None;
                }
            }
            Action::Stock => {
                self.stock_open.toggle();
                if self.stock_open {
                    self.office_open = None;
                    self.site_open = None;
                }
            }
            Action::KeepAll(ware) => {
                let on = !self.world.keeps_all(ware);
                if let Err(reason) = self.world.apply(Command::KeepAll { ware, on }) {
                    self.say(reason);
                }
            }
            Action::StockTarget { ware, up } => {
                let big = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
                if let Some(target) = self.stock_step(ware, up, big)
                    && let Err(reason) = self.world.apply(Command::SetStockTarget { ware, target })
                {
                    self.say(reason);
                }
            }
            Action::Regions => {
                if self.walk.is_none() {
                    self.show_regions.toggle();
                }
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
                    let scene = self.walk_scene.take();
                    self.walk = Some(walk::Walk::enter(self, scene));
                }
                self.msg = None;
            }
            Action::Demo => {
                let built = scenario::build_demo_economy(&mut self.world);
                self.say(format!(
                    "Demo: placed and connected {} buildings. Watch the carriers work!",
                    built.len()
                ));
            }
            Action::Menu => self.menu_requested = true,
            Action::Pause => self.paused = !self.paused,
            Action::Faster => self.speed = (self.speed * 2).min(16),
            Action::Slower => self.speed = (self.speed / 2).max(1),
            Action::CloseOffice => self.office_open = None,
            Action::CloseSite => self.site_open = None,
            Action::PostDig(site) => match self.world.apply(Command::PostDig { site }) {
                Ok(()) => {
                    self.office_cache.borrow_mut().take();
                }
                Err(e) => self.say(e),
            },
            Action::OfficePrev => {
                self.office_page = hud::step_office_page(self.office_page, self.office_pages(), -1);
            }
            Action::OfficeNext => {
                self.office_page = hud::step_office_page(self.office_page, self.office_pages(), 1);
            }
            Action::PinIssue(node) => {
                self.pinned_node = Some(node);
                self.office_open = None;
                let (x, y) = self.world.map.xy(node);
                if self.walk.is_none() {
                    self.view.cam = self.node_pos[node as usize];
                    self.say(format!("Pinned ({x},{y}) — centered on the map."));
                } else {
                    self.say(format!(
                        "Pinned ({x},{y}) — follow the bearing banner above."
                    ));
                }
            }
            Action::ClearPin => self.pinned_node = None,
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
            Tool::Inspect => {
                if let Object::Building(bi) = self.world.map.object[n as usize] {
                    let b = &self.world.buildings[bi as usize];
                    if b.kind.is_warehouse() && b.is_active() {
                        self.palette_open = false;
                        self.office_open = None;
                        self.site_open = None;
                        self.stock_open = true;
                    } else if b.dig.is_some() {
                        self.palette_open = false;
                        self.stock_open = false;
                        self.office_open = None;
                        self.site_open = Some(bi);
                    } else if b.kind == BuildingKind::WorksOffice {
                        if b.is_active() {
                            self.palette_open = false;
                            self.stock_open = false;
                            self.site_open = None;
                            self.office_open = Some(bi);
                            self.office_page = 0;
                        } else {
                            self.say("Works office is still under construction.");
                        }
                    }
                }
            }
            Tool::Flag => match self.world.apply(Command::PlaceFlag(n)) {
                Ok(()) => {
                    self.office_cache.borrow_mut().take();
                }
                Err(e) => self.say(e),
            },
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
                        Ok(()) => {
                            self.office_cache.borrow_mut().take();
                            self.road_start = if existing { None } else { Some(n) };
                        }
                        Err(e) => self.say(e),
                    }
                }
            },
            Tool::Build(kind)
                if self
                    .walk
                    .as_ref()
                    .is_some_and(|w| !w.build_clear_here(&self.world, kind, n)) =>
            {
                self.say("Step clear of the building footprint first.");
            }
            Tool::Build(kind) => match self.world.apply(Command::PlaceBuilding(kind, n)) {
                Ok(()) => {
                    self.office_cache.borrow_mut().take();
                    let b = self.world.buildings.last().unwrap();
                    if !self.world.connected_to_hq(b.flag) {
                        self.tool = Tool::Road;
                        self.road_start = Some(self.world.flags[b.flag as usize].node);
                        self.say(if kind == BuildingKind::DigSite {
                            "Connect the ruin's flag to your road network to supply the dig."
                        } else {
                            "Now draw a road from the new flag to your network."
                        });
                    } else if kind == BuildingKind::DigSite {
                        self.tool = Tool::Inspect;
                        self.site_open = Some(self.world.buildings.len() as u32 - 1);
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
            if hud {
                walk.draw_region_notice(&self.world, &self.regions, self.view.ui);
            }
            self.walk = Some(walk);
            if hud {
                self.draw_ui();
                self.draw_travel();
            }
            return;
        }
        let z = self.view.z();
        let ds = self.view.scale;
        let t = clock::now() as f32;
        let (sw, sh) = (screen_width(), screen_height());
        let on_screen = |p: Vec2, m: f32| p.x > -m && p.x < sw + m && p.y > -m && p.y < sh + m;
        let map = &self.world.map;

        self.gfx.update(&self.node_pos, &self.view);
        let projection = &self.gfx.projection;
        self.art.want_ruins(&self.world);
        self.art.prepare_frame(z);
        self.gfx.begin_scene();
        let light = sunlight::Light::at(self.world.tick);
        self.gfx.draw_terrain(t, z, light);

        // Placement hints (and, for mines and fishers, what lies underneath)
        match self.tool {
            Tool::Build(kind) => {
                let wanted = match kind.spec().job {
                    Job::Mine { deposit, .. } => Some(deposit),
                    Job::Field {
                        task: sim::Task::Fish,
                        ..
                    } => Some(Deposit::Fish),
                    _ => None,
                };
                for &n in &projection.visible {
                    let p = projection.screen[n as usize];
                    if !on_screen(p, 10.0 * z) {
                        continue;
                    }
                    let r = map.resource[n as usize];
                    if wanted.is_some()
                        && r.kind != Deposit::None
                        && map.object[n as usize] == Object::None
                    {
                        let a = if Some(r.kind) == wanted { 0.95 } else { 0.35 };
                        let c = deposit_color(r.kind);
                        draw_circle(
                            p.x,
                            p.y,
                            (1.0 + r.amount as f32 * 0.22) * z,
                            Color::new(c.r, c.g, c.b, a),
                        );
                    }
                    if self.world.can_place(kind, n) {
                        draw_size_icon(p, z, kind.size(), Color::new(1.0, 1.0, 1.0, 0.65));
                    }
                }
            }
            Tool::Flag => {
                for &n in &projection.visible {
                    let p = projection.screen[n as usize];
                    if on_screen(p, 10.0 * z) && self.world.can_place_flag(n) {
                        draw_circle(p.x, p.y, 2.2 * z, Color::new(1.0, 0.9, 0.3, 0.7));
                    }
                }
            }
            _ => {}
        }

        // The mill's yard: flat on the ground, under roads and shadows.
        for b in &self.world.buildings {
            let p = self.sp(b.node);
            if on_screen(p, 60.0 * z) {
                self.art.draw_yard(b.kind, p, z);
            }
        }
        // The soil of grain fields, likewise.
        for &n in &projection.visible {
            if let Object::Field { age } = map.object[n as usize] {
                if !on_screen(projection.screen[n as usize], 30.0 * z) {
                    continue;
                }
                if let Some((soil, at)) = self.illustrated_soil(n, age, z) {
                    soil.draw(at, WHITE);
                }
            }
        }

        // Roads of packed earth, including the footpaths from buildings to flags.
        self.roads
            .prepare(&self.world, &projection.screen, z, on_screen);
        self.roads.draw(z);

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
        let mut sprites = std::mem::take(&mut self.sprites);
        sprites.clear();
        for &n in &projection.visible {
            let p = projection.screen[n as usize];
            // Keep the castle's spires visible when its base is below the screen.
            let tall = matches!(map.object[n as usize], Object::Building(_))
                && on_screen(p - vec2(0.0, 80.0 * z), 90.0 * z);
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
                Object::None => {}
            }
        }
        for (i, r) in self.world.ruins.all().iter().enumerate() {
            let p = self.sp(r.node);
            if on_screen(p - vec2(0.0, 50.0 * z), 120.0 * z) {
                sprites.push((p.y, Sprite::Ruin(i as u32)));
            }
        }
        for (gate, kind) in walk::portals::markers(&self.world) {
            let p = gate.screen(self);
            if on_screen(p, 50. * z) {
                // A ruin bakes its entire apron into one sprite. Draw its inlay
                // on top of that stone even on the far half of the apron.
                let depth = match gate.portal {
                    sim::Portal::Ruin(node) => p.y.max(self.sp(node).y),
                    sim::Portal::Headquarters(_) => p.y,
                };
                sprites.push((depth, Sprite::Portal(p, kind)));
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
                // Pixel workers at work stand beside their spot.
                let posed = self.art.pixel_folk().is_some();
                let stand = posed
                    .then(|| self.work_pose(i as u32, z))
                    .flatten()
                    .map(|(_, at, _)| at);
                let p = stand.unwrap_or_else(|| self.walker_pos(&w.walker));
                if on_screen(p, 20.0 * z) {
                    sprites.push((p.y + 0.2, Sprite::Worker(i as u32)));
                }
            }
        }
        for (i, r) in self.world.recruits.iter().enumerate() {
            let p = self.walker_pos(&r.walker);
            if on_screen(p, 20.0 * z) {
                sprites.push((p.y + 0.2, Sprite::Recruit(i as u32)));
            }
        }
        sprites.sort_by(|a, b| a.0.total_cmp(&b.0));

        // Soft shadows: silhouettes into their own layer, so overlapping shadows merge.
        self.gfx.begin_shadows(light);
        for (_, s) in &sprites {
            self.draw_shadow(s, z, t, light.shadow());
        }
        self.gfx.end_shadows(light);

        for (_, s) in &sprites {
            if let Some((sprite, at)) = self.illustrated_nature(s, z) {
                sprite.draw(at, WHITE);
                continue;
            }
            if self.draw_pixel_folk(s, z, t, None) {
                continue;
            }
            // Young fields and animals still have stand-ins while their sprites bake.
            match *s {
                // Trees and rocks are drawn by `illustrated_nature`, workers by `draw_pixel_folk`.
                Sprite::Tree(..) | Sprite::Rock(..) | Sprite::Worker(_) | Sprite::Recruit(_) => {}
                Sprite::Field(n, age) => draw_field(self.sp(n), z, age, n, t),
                Sprite::Animal(id) => {
                    let a = &self.world.animals[&id];
                    draw_deer(
                        self.walker_pos(&a.walker),
                        z,
                        self.facing(&a.walker, id),
                        a.walker.is_moving(),
                        id,
                        t,
                    );
                }
                Sprite::Flag(f) => self.draw_flag(f, z),
                Sprite::Portal(p, kind) => {
                    let sprite = self.art.portal_sprite(kind);
                    sprite.draw(sprite.place(p, z), WHITE);
                }
                Sprite::Ruin(i) => {
                    let r = &self.world.ruins.all()[i as usize];
                    match self.art.ruin(&self.world.map, r) {
                        Some(art) if art.body.is_some() => {
                            draw_landmark(art, &self.art.vapour, self.sp(r.node), z, t)
                        }
                        _ => draw_ruin(r.kind, self.sp(r.node), z, t),
                    }
                }
                Sprite::Building(b) => self.draw_building(b as usize, z),
                // Only pack donkeys reach this arm; human carriers always use pixel sprites.
                Sprite::Carrier(i) => {
                    let c = &self.world.carriers[i as usize];
                    let ware = c.carrying.map(|g| self.world.goods[&g].ware);
                    draw_donkey(
                        self.walker_pos(&c.walker),
                        z,
                        self.facing(&c.walker, i),
                        ware,
                        c.walker.is_moving(),
                        t,
                    );
                }
            }
        }

        self.sprites = sprites;

        // Where the chosen building would go
        if let (Tool::Build(kind), Some(h)) = (self.tool, self.hover)
            && self.world.can_place(kind, h)
        {
            // A dig starts with its pegs and string.
            let sprite = match self.art.live(kind) {
                Some(live) if kind == BuildingKind::DigSite => live.pose(0),
                _ => self.art.get(kind),
            };
            let at = sprite.place(self.sp(h), z);
            sprite.draw(at, Color::new(1.0, 1.0, 1.0, 0.6));
        }

        self.gfx.finish(light);
        if !hud {
            return;
        }

        // Labels and markers sit on top of the graded image, like the HUD.
        if self.show_regions {
            self.draw_region_labels();
        }
        if let Some(h) = self.hover {
            let p = self.sp(h);
            draw_circle_lines(p.x, p.y, 5.0 * z, 1.5 * ds, Color::new(1.0, 1.0, 1.0, 0.8));
        }
        let preview = match (self.tool, self.hover) {
            (Tool::Build(k @ BuildingKind::DigSite), Some(n)) => self.world.building_gate(k, n),
            _ => None,
        };
        if let Some(s) = self.road_start.or(preview) {
            let p = self.sp(s);
            draw_circle_lines(p.x, p.y, 7.0 * z, 2.0 * ds, Color::new(1.0, 1.0, 0.4, 0.9));
        }
        if let Some(pin) = self.pinned_node {
            let p = self.sp(pin);
            let pulse = 1.0 + 0.25 * (clock::now() as f32 * 4.5).sin();
            draw_circle_lines(
                p.x,
                p.y,
                9.5 * z * pulse,
                2.4 * ds,
                Color::new(1.0, 0.72, 0.22, 0.95),
            );
            draw_circle_lines(
                p.x,
                p.y,
                15.0 * z * pulse,
                1.4 * ds,
                Color::new(1.0, 0.72, 0.22, 0.55),
            );
        }

        self.draw_ui();
    }

    fn is_pine(&self, n: NodeId) -> bool {
        self.world.map.terrain[n as usize] == Terrain::Mountain
            || hash01(n.wrapping_mul(7) + 3) < 0.3
    }

    /// Silhouette of a sprite's shadow, cast away from the sun onto the ground.
    fn draw_shadow(&self, s: &Sprite, z: f32, t: f32, offset: Vec2) {
        let up = |p: Vec2, h: f32| p + offset * h;
        // Live nature casts its shadow as the paintings do, from its silhouette, so a tree's
        // shadow stays the size of the painted one's.
        if let Some((sprite, at)) = self.illustrated_nature(s, z) {
            sprite.draw_shadow(at, 1.0, offset);
            return;
        }
        if self.draw_pixel_folk(s, z, t, Some(offset)) {
            return;
        }
        match *s {
            // Cast by `illustrated_nature`, live or painted.
            Sprite::Tree(..) | Sprite::Rock(..) => {}
            Sprite::Flag(f) => {
                let flag = &self.world.flags[f as usize];
                let p = self.sp(flag.node);
                thick_line(p, up(p, 15.0 * z), 1.5 * z);
                draw_triangle(
                    up(p, 15.0 * z),
                    up(p, 9.0 * z),
                    up(p, 12.5 * z) + vec2(8.0 * z, 0.0),
                    WHITE,
                );
                for (i, q) in flag_ware_slots(flag.goods.len(), p, z, None) {
                    self.draw_ground_ware_shadow(
                        q,
                        z,
                        self.world.goods[&flag.goods[i]].ware,
                        offset,
                    );
                }
            }
            Sprite::Building(b) => {
                let bl = &self.world.buildings[b as usize];
                if let Some((mill, angle)) = self.live_mill(b as usize) {
                    mill.shadow(self.sp(bl.node), z, angle, offset);
                    return;
                }
                let dig = bl.kind == BuildingKind::DigSite;
                let live = self.art.live(bl.kind);
                if let Some(live) = live.filter(|_| dig || bl.is_active()) {
                    live.shadow(self.sp(bl.node), z, &self.gfx.cast);
                    if bl.is_active() {
                        self.draw_herd(b as usize, z, Some(offset));
                        return;
                    }
                }
                let sprite = self.art.get(bl.kind);
                let at = sprite.place(self.sp(bl.node), z);
                if !dig || live.is_none() {
                    sprite.draw_shadow(at, bl.build_fraction(), offset);
                }
                self.draw_herd(b as usize, z, Some(offset));
                if let BuildState::Construction { delivered, .. } = &bl.state {
                    // One shadow per pile, under its lowest unit.
                    for s in checklist_slots(
                        checklist_at(bl.kind, self.sp(bl.node), &at, z),
                        z,
                        &bl.cost(),
                        delivered,
                    ) {
                        if s.present && s.level == 0 {
                            self.draw_ground_ware_shadow(s.at, z, s.ware, offset);
                        }
                    }
                }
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
            // Only pack donkeys need a stand-in shadow.
            Sprite::Carrier(i) => {
                let c = &self.world.carriers[i as usize];
                let p = self.walker_pos(&c.walker);
                let body = up(p, 6.0 * z);
                draw_ellipse(body.x, body.y, 6.0 * z, 2.8 * z, 20.0, WHITE);
                thick_line(p, up(p, 12.0 * z), 2.0 * z);
            }
            Sprite::Worker(_) | Sprite::Recruit(_) => {}
            Sprite::Portal(p, kind) => {
                if let Some(portal) = self.art.portal(kind) {
                    portal.shadow(p, z, &self.gfx.cast);
                }
            }
            Sprite::Ruin(i) => {
                let r = &self.world.ruins.all()[i as usize];
                let p = self.sp(r.node);
                if let Some(body) = self
                    .art
                    .ruin(&self.world.map, r)
                    .and_then(|a| a.body.as_ref())
                {
                    body.shadow(p, z, &self.gfx.cast);
                    return;
                }
                let (w, h) = match r.kind {
                    RuinKind::StoneRing => (54.0, 12.0),
                    RuinKind::Watchtower => (16.0, 60.0),
                    RuinKind::HarbourLight => (18.0, 50.0),
                    RuinKind::Shrine => (16.0, 40.0),
                };
                let c = up(p, h * 0.35 * z);
                draw_ellipse(c.x, c.y, w * z, w * 0.42 * z, 0.0, WHITE);
            }
        }
    }

    /// A ware lying on the ground at `p`.
    fn draw_ground_ware(&self, p: Vec2, z: f32, w: Ware) {
        let sprite = &self.art.ware(w).sprite;
        sprite.draw(sprite.place(p, z), WHITE);
    }

    fn draw_ground_ware_shadow(&self, p: Vec2, z: f32, w: Ware, offset: Vec2) {
        let sprite = &self.art.ware(w).sprite;
        sprite.draw_shadow(sprite.place(p, z), 1.0, offset);
    }

    fn draw_flag(&self, f: u32, z: f32) {
        let flag = &self.world.flags[f as usize];
        let p = self.sp(flag.node);
        // The wares waiting behind the pole, the flag, then those in front of it, back to front.
        let wares = |behind: bool| {
            for (i, q) in flag_ware_slots(flag.goods.len(), p, z, Some(behind)) {
                self.draw_ground_ware(q, z, self.world.goods[&flag.goods[i]].ware);
            }
        };
        wares(true);
        live3d::pennant::map(p, z, f as f32);
        wares(false);
    }

    /// What a worker at work does, for the pixel folk: the pose, where they stand (screen
    /// space) and which way they face. They stand beside the tree, stone, field or animal they work
    /// on, facing it, and fishers at the water's edge; `None` unless at work.
    fn work_pose(&self, i: u32, z: f32) -> Option<(Pose, Vec2, Vec2)> {
        let w = &self.world.workers[i as usize];
        if w.state != WorkerState::Working {
            return None;
        }
        let target = w.target?;
        let Job::Field { task, .. } = w.kind.spec().job else {
            return None;
        };
        let map = &self.world.map;
        let tp = self.sp(target);
        // Left or right of the spot, facing it.
        let side = if hash01(i.wrapping_mul(31).wrapping_add(target)) < 0.5 {
            -1.0
        } else {
            1.0
        };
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
                    .or_else(|| {
                        map.neighbors(target)
                            .find(|&nb| map.terrain[nb as usize] == Terrain::Water)
                    })?;
                let wp = self.sp(water);
                ((tp.lerp(wp, 0.3), wp - tp), Pose::Fish)
            }
            sim::Task::Hunt => {
                let prey = w
                    .prey
                    .and_then(|id| self.world.animals.get(&id))
                    .map_or(tp, |a| self.walker_pos(&a.walker));
                (beside(prey, 14.0), Pose::Shoot)
            }
        };
        Some((pose, at, dir))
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

    /// The animals in building `b`'s pens, or their `shadow`s.
    fn draw_herd(&self, b: usize, z: f32, shadow: Option<Vec2>) {
        let bl = &self.world.buildings[b];
        let sprite = self.art.get(bl.kind);
        let node = self.sp(bl.node);
        for v in self.herds.views(b) {
            let (Some(at), Some(ahead)) = (
                sprite.ground_point(v.pos),
                sprite.ground_point(v.pos + v.heading),
            ) else {
                continue;
            };
            let Some(s) = self
                .art
                .pen_animal(v.donkey, v.young, ahead - at, v.moving, v.phase)
            else {
                continue;
            };
            let place = s.place(node + at * z, z);
            if let Some(offset) = shadow {
                s.draw_shadow(place, 1.0, offset);
            } else {
                s.draw(place, WHITE);
            }
        }
    }

    /// One visual state for both cameras. The well follows the actual batch
    /// timer, and only delivered flour occupies a slot on the bakery rack.
    fn building_phase(&self, index: usize) -> f32 {
        let b = &self.world.buildings[index];
        match b.kind {
            BuildingKind::Well => live3d::well::phase(b.work_timer),
            BuildingKind::Bakery => live3d::bakery::phase(b.stock[Ware::Flour]),
            BuildingKind::DigSite => digs::phase(b),
            _ => self.sails.get(index).map_or(0., |s| s.0),
        }
    }

    fn live_mill(&self, b: usize) -> Option<(&mill3d::Mill, f32)> {
        let bl = &self.world.buildings[b];
        if !bl.is_active() {
            return None;
        }
        Some((
            self.art.mill(bl.kind)?,
            self.sails.get(b).map_or(0.9, |s| s.0),
        ))
    }

    fn draw_building(&self, b: usize, z: f32) {
        let bl = &self.world.buildings[b];
        if let Some((mill, angle)) = self.live_mill(b) {
            mill.draw(
                self.sp(bl.node),
                z,
                angle,
                sunlight::Light::at(self.world.tick),
                sunlight::condition(&self.world, bl),
            );
            return;
        }
        let sprite = self.art.get(bl.kind);
        let at = sprite.place(self.sp(bl.node), z);
        // A dig is never half built: each stage of the work has a pose of its own.
        let whole = bl.is_active() || bl.kind == BuildingKind::DigSite;
        if whole {
            match self.art.live(bl.kind) {
                Some(live) => self.gfx.building(
                    live.frame(self.building_phase(b)),
                    at,
                    sunlight::condition(&self.world, bl),
                ),
                None => sprite.draw(at, WHITE),
            }
        }
        match bl.state {
            BuildState::Active => {
                self.draw_herd(b, z, None);
                self.fx
                    .draw(b, self.sp(bl.node), z, sprite.emitters(), &self.art.vapour);
            }
            BuildState::Construction { delivered, .. } => {
                // A faint ghost of the finished building, the work done so far (the building
                // rising out of the ground), and the material checklist beside the site.
                if !whole {
                    sprite.draw(at, Color::new(1.0, 1.0, 1.0, 0.16));
                    sprite.draw_rising(at, bl.build_fraction());
                }
                draw_checklist(
                    checklist_at(bl.kind, self.sp(bl.node), &at, z),
                    z,
                    &bl.cost(),
                    &delivered,
                    &|q, w| self.draw_ground_ware(q, z, w),
                );
            }
        }
    }

    /// Where a walker heads (screen space) and how far through its stride pair it is (0..1).
    fn walk_pose(&self, w: &Walker, id: u32) -> (Vec2, f32) {
        let dir = match w.next {
            Some(n) => self.node_pos[n as usize] - self.node_pos[w.pos as usize],
            None => vec2(self.facing(w, id), 0.0),
        };
        let phase = figures::walk_phase(
            w.path.len(),
            (w.step as f32 + self.alpha()) / STEP_TICKS as f32,
        );
        (dir, phase)
    }

    /// A tree, stone heap or grain field: its sprite and where it goes, the live model's once that
    /// is baked. Until then the painting stands in, or for a field that isn't ripe, nothing (it is
    /// drawn by `draw_field`).
    fn illustrated_nature(
        &self,
        object: &Sprite,
        z: f32,
    ) -> Option<(&art::Sprite, art::Placement)> {
        use live3d::nature;
        let art = self.art.illustrated();
        let pick = |n: NodeId| (n.wrapping_mul(2654435761) >> 7) as usize;
        let (live, painting, node, scale) = match *object {
            Sprite::Tree(n, age) => {
                let pine = self.is_pine(n);
                let growth = age.min(TREE_MATURE) as f32 / TREE_MATURE as f32;
                // Grows as the painting does; a young model is drawn as tall as its grown tree.
                let model =
                    nature::tree_model(pine, pick(n), growth, |i| art.nature(i).map(|b| b.top));
                let live = model.and_then(|(i, _)| art.nature(i));
                let scale = tree_scale(z, age, n) * model.map_or(1.0, |(_, k)| k);
                (
                    live,
                    Some(if pine { &art.pine } else { &art.oak }),
                    n,
                    scale,
                )
            }
            Sprite::Rock(n, amount) => {
                // Heaps are cut down as they are quarried, so they keep their scale.
                let live = art.nature(nature::stones(pick(n) >> 3, nature::stone_size(amount)));
                let scale = if live.is_some() {
                    z
                } else {
                    rock_scale(z, amount)
                };
                (live, Some(&art.stones), n, scale)
            }
            Sprite::Field(n, age) => {
                let live = art.nature(nature::field(nature::field_stage(
                    age as f32 / GRAIN_RIPE as f32,
                )));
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

    /// The baked soil under a live grain field of `age`, and where it goes (flat on the ground,
    /// drawn with the mill's yard under roads).
    fn illustrated_soil(
        &self,
        n: NodeId,
        age: u32,
        z: f32,
    ) -> Option<(&art::Sprite, art::Placement)> {
        use live3d::nature;
        let art = self.art.illustrated();
        art.nature(nature::field(nature::field_stage(
            age as f32 / GRAIN_RIPE as f32,
        )))?;
        let soil = &art.nature(nature::SOIL)?.sprite;
        Some((soil, soil.place(self.sp(n), z)))
    }

    /// Draws a settler or, once baked, a pack donkey or deer as pixel art (or its `shadow`).
    /// Returns whether it drew the figure.
    fn draw_pixel_folk(&self, s: &Sprite, z: f32, t: f32, shadow: Option<Vec2>) -> bool {
        let folk = self.art.pixel_folk();
        let draw = |sprite: &art::Sprite, at: art::Placement, tint: Color| {
            if let Some(offset) = shadow {
                sprite.draw_shadow(at, 1.0, offset);
            } else {
                sprite.draw(at, tint);
            }
        };
        // A ware `top` world pixels above `p`, on a head or a donkey's back: lifted by the zoom
        // the folk are really drawn at, and its shadow cast from `p`'s ground.
        let load = |w: Ware, p: Vec2, top: f32| {
            let anchor = p - vec2(0.0, top) * pixfolk::zoom(z);
            let load = &self.art.ware(w).sprite;
            let mut at = load.place(anchor, z);
            at.ground = p.y;
            draw(load, at, WHITE);
        };
        // A figure, its shirt tinted, and a ware on its head.
        let figure = |(body, cloth): (&art::Sprite, &art::Sprite),
                      p: Vec2,
                      shirt: Color,
                      ware: Option<(Ware, pixfolk::Trade)>| {
            draw(body, body.place(p, z), WHITE);
            if shadow.is_none() {
                cloth.draw(cloth.place(p, z), shirt_tint(shirt));
            }
            if let Some((w, trade)) = ware {
                load(w, p, pixfolk::head_top(trade));
            }
        };
        match *s {
            Sprite::Carrier(i) => {
                let c = &self.world.carriers[i as usize];
                let (dir, phase) = self.walk_pose(&c.walker, i);
                let p = self.walker_pos(&c.walker);
                let ware = c.carrying.map(|g| self.world.goods[&g].ware);
                if c.donkey {
                    let Some(px) = folk else { return false };
                    let d = px.donkey(dir, c.walker.is_moving(), phase);
                    draw(d, d.place(p, z), WHITE);
                    if let Some(w) = ware {
                        load(w, p, pixfolk::LOAD_TOP);
                    }
                } else {
                    figure(
                        self.art.settler(
                            pixfolk::Trade::Carrier,
                            i,
                            dir,
                            c.walker.is_moving(),
                            phase,
                            ware.is_some(),
                        ),
                        p,
                        pixfolk::CARRIER_SHIRT,
                        ware.map(|w| (w, pixfolk::Trade::Carrier)),
                    );
                }
            }
            Sprite::Worker(i) => {
                let w = &self.world.workers[i as usize];
                match folk.and_then(|px| self.work_pose(i, z).map(|pose| (px, pose))) {
                    Some((px, (pose, at, dir))) => figure(
                        px.worker(pose, i, dir, self.work_frame(pose, i, t)),
                        at,
                        worker_shirt(w.kind),
                        None,
                    ),
                    None => {
                        let (dir, phase) = self.walk_pose(&w.walker, i + 10_000);
                        let p = self.walker_pos(&w.walker);
                        let trade = pixfolk::Trade::of(w.kind);
                        figure(
                            self.art.settler(
                                trade,
                                i,
                                dir,
                                w.walker.is_moving(),
                                phase,
                                w.carrying.is_some(),
                            ),
                            p,
                            worker_shirt(w.kind),
                            w.carrying.map(|c| (c, trade)),
                        );
                    }
                }
            }
            // A worker walking in, with the trade's tool on their head if it needs one.
            Sprite::Recruit(i) => {
                let r = &self.world.recruits[i as usize];
                let kind = self.world.buildings[r.building as usize].kind;
                let id = 20_000 + r.building;
                let (dir, phase) = self.walk_pose(&r.walker, id);
                let p = self.walker_pos(&r.walker);
                let trade = pixfolk::Trade::of(kind);
                let tool = kind.spec().tool.then_some((Ware::Tools, trade));
                figure(
                    self.art
                        .settler(trade, id, dir, r.walker.is_moving(), phase, tool.is_some()),
                    p,
                    worker_shirt(kind),
                    tool,
                );
            }
            Sprite::Animal(id) => {
                let Some(px) = folk else { return false };
                let a = &self.world.animals[&id];
                let (dir, phase) = self.walk_pose(&a.walker, id);
                let grazing = (t * 0.5 + id as f32 * 1.7).sin() > 0.3;
                let d = px.deer(
                    dir,
                    a.walker.is_moving(),
                    phase,
                    id.is_multiple_of(3),
                    grazing,
                );
                draw(d, d.place(self.walker_pos(&a.walker), z), WHITE);
            }
            _ => return false,
        }
        true
    }

    /// +1 facing right, -1 facing left; standing walkers keep a fixed per-id direction.
    fn facing(&self, w: &Walker, id: u32) -> f32 {
        let dx = w.next.map_or(0.0, |n| {
            self.node_pos[n as usize].x - self.node_pos[w.pos as usize].x
        });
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
    for [a, b] in pts.array_windows() {
        draw_line(a.x, a.y, b.x, b.y, width, c);
    }
    for p in pts {
        draw_circle(p.x, p.y, width / 2.0, c);
    }
}

/// Where `--look-at` points the map: a node `X,Y`, or `forest`, the open node with the most
/// trees and stone heaps round it (at least one heap).
fn look_target(map: &Map, spec: &LookAt) -> Option<NodeId> {
    if let LookAt::Node(x, y) = *spec {
        return (x < map.w && y < map.h).then(|| map.node(x, y));
    }
    let (w, h) = (map.w as i32, map.h as i32);
    let score = |n: NodeId| {
        let (x, y) = map.xy(n);
        let (mut trees, mut rocks) = (0, 0);
        for dy in -4..=4i32 {
            for dx in -4..=4i32 {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if (0..w).contains(&nx) && (0..h).contains(&ny) {
                    match map.object[map.node(nx as u32, ny as u32) as usize] {
                        Object::Tree { .. } => trees += 1,
                        Object::Rock { .. } => rocks += 1,
                        _ => {}
                    }
                }
            }
        }
        (rocks > 0).then_some(trees + 3 * rocks.min(3))
    };
    (0..map.len() as NodeId)
        .filter(|&n| map.object[n as usize] == Object::None)
        .filter_map(|n| score(n).map(|s| (n, s)))
        .max_by_key(|&(_, s)| s)
        .map(|(n, _)| n)
}

fn tree_scale(z: f32, age: u32, n: NodeId) -> f32 {
    let g = 0.3 + 0.7 * (age.min(TREE_MATURE) as f32 / TREE_MATURE as f32);
    z * g * (0.85 + 0.3 * hash01(n))
}

fn rock_scale(z: f32, amount: u8) -> f32 {
    z * (0.55 + amount as f32 * 0.08)
}

/// Places round a flag pole where waiting wares lie, in world pixels.
const FLAG_SLOTS: [(f32, f32); 8] = [
    (-6.0, 1.0),
    (6.0, 1.0),
    (-4.0, 5.0),
    (4.0, 5.0),
    (-9.0, -3.0),
    (9.0, -3.0),
    (0.0, 7.0),
    (0.0, -4.0),
];

/// Positions of `count` wares waiting at a flag on `p`, sorted back-to-front. `behind`: `Some(true)`
/// for wares behind the pole, `Some(false)` for those in front, `None` for all.
fn flag_ware_slots(
    count: usize,
    p: Vec2,
    z: f32,
    behind: Option<bool>,
) -> impl Iterator<Item = (usize, Vec2)> {
    // Visit the five rows by depth. Within each one keep goods in their original
    // order, including any that wrap round the eight slots.
    [-4., -3., 1., 5., 7.]
        .into_iter()
        .filter(move |&dy| behind.is_none_or(|b| (dy < 0.) == b))
        .flat_map(move |row| {
            (0..count).filter_map(move |i| {
                let (dx, dy) = FLAG_SLOTS[i % FLAG_SLOTS.len()];
                (dy == row).then(|| (i, p + vec2(dx, dy) * z))
            })
        })
}

/// Bills up to this many units lie loose, one slot per unit; bigger ones (a deep dig's) are piled.
const LOOSE_BILL: u32 = 8;
/// The most units of one ware in one pile of a big bill.
const PILE_UNITS: u32 = 4;

/// One pile of a construction site's bill: `units` of `ware`, `have` of them already on site.
/// Piles lie in two rows (`row` 0 or 1), `col` counting along the site.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BillPile {
    pub col: u32,
    pub row: u32,
    pub ware: Ware,
    pub units: u32,
    pub have: u32,
}

/// A construction site's bill (`cost`) laid out beside it, the same on the map and on foot. A small
/// bill keeps one slot per unit. A big one goes into piles of up to [`PILE_UNITS`] per ware, filled
/// in order, so every pile but a ware's last is a full one and a pile's height shows what has come.
pub(crate) fn bill_piles(cost: &sim::Stock, delivered: &sim::Stock) -> Vec<BillPile> {
    let total: u32 = Ware::ALL.iter().map(|&w| cost[w]).sum();
    let cap = if total <= LOOSE_BILL { 1 } else { PILE_UNITS };
    let mut piles = Vec::new();
    for ware in Ware::ALL {
        let (mut left, mut have) = (cost[ware], delivered[ware].min(cost[ware]));
        while left > 0 {
            let units = left.min(cap);
            let i = piles.len() as u32;
            piles.push(BillPile {
                col: i / 2,
                row: i % 2,
                ware,
                units,
                have: have.min(units),
            });
            left -= units;
            have -= have.min(units);
        }
    }
    piles
}

/// One unit of a construction site's map checklist.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ChecklistSlot {
    /// Where the unit sits on screen: its pile's foot, raised by the units below it.
    at: Vec2,
    ware: Ware,
    /// How many units lie below it in its pile.
    level: u32,
    present: bool,
}

/// Height of one unit in a map checklist pile, per unit of zoom.
const CHECKLIST_LAYER: f32 = 2.5;

/// Where the checklist of a `kind` drawn `at` starts. A dig fills its tile to the corner, so its
/// piles stand clear of that, level with the fence.
fn checklist_at(kind: BuildingKind, node: Vec2, at: &art::Placement, z: f32) -> Vec2 {
    let foot = vec2(at.pos.x + at.size.x * 0.85, at.ground);
    if kind != BuildingKind::DigSite {
        return foot;
    }
    let corner = live3d::footprint_half(kind.size()) * std::f32::consts::SQRT_2 * live3d::UNIT;
    node + vec2(corner + 4.0, -2.0) * z
}

/// Units of a construction site's material checklist (its bill, `cost`) beside `at`, in draw
/// order: back row before front row, each pile from the ground up.
fn checklist_slots(
    at: Vec2,
    z: f32,
    cost: &sim::Stock,
    delivered: &sim::Stock,
) -> Vec<ChecklistSlot> {
    let piles = bill_piles(cost, delivered);
    // Piled, the back row stands back by a pile's height, so the front piles don't hide it.
    let tallest = piles.iter().map(|p| p.units).max().unwrap_or(1);
    let row_step = 6.0 + (tallest - 1) as f32 * CHECKLIST_LAYER;
    let mut slots = Vec::new();
    for p in piles {
        let foot = vec2(
            at.x + p.col as f32 * 6.0 * z,
            at.y - p.row as f32 * row_step * z,
        );
        for level in 0..p.units {
            let at = foot - vec2(0.0, level as f32 * CHECKLIST_LAYER * z);
            slots.push(ChecklistSlot {
                at,
                ware: p.ware,
                level,
                present: level < p.have,
            });
        }
    }
    let foot = |s: &ChecklistSlot| s.at.y + s.level as f32 * CHECKLIST_LAYER * z;
    slots.sort_by(|a, b| foot(a).total_cmp(&foot(b)).then(a.level.cmp(&b.level)));
    slots
}

/// Material checklist next to a construction site: delivered wares, empty slots for the missing
/// ones. In a pile, the missing units are a column of thin boxes above the ones that have come.
fn draw_checklist(
    at: Vec2,
    z: f32,
    cost: &sim::Stock,
    delivered: &sim::Stock,
    ware_at: &dyn Fn(Vec2, Ware),
) {
    let line = Color::new(1.0, 1.0, 1.0, 0.5);
    for s in checklist_slots(at, z, cost, delivered) {
        if s.present {
            ware_at(s.at, s.ware);
        } else {
            // A full box on the ground, a thin one for each layer above it.
            let h = if s.level == 0 { 5.0 } else { CHECKLIST_LAYER } * z;
            draw_rectangle_lines(
                s.at.x - 2.5 * z,
                s.at.y - 2.5 * z,
                5.0 * z,
                h,
                0.6 * z,
                line,
            );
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
    Ware::ALL
        .iter()
        .position(|&x| x == w)
        .expect("every ware is in Ware::ALL")
}

fn worker_shirt(kind: BuildingKind) -> Color {
    match kind {
        BuildingKind::Bakery => Color::from_rgba(232, 210, 158, 255),
        BuildingKind::Sawmill => Color::from_rgba(191, 95, 43, 255),
        BuildingKind::Toolmaker => Color::from_rgba(91, 150, 155, 255),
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
        Size::Large | Size::Castle => 1.35,
        Size::Mine => 1.0,
    };
    let z = z * k;
    if size == Size::Mine {
        // Crossed pick and shovel
        draw_line(p.x - 3.5 * z, p.y, p.x + 3.0 * z, p.y - 7.0 * z, 1.1 * z, c);
        draw_line(p.x + 3.5 * z, p.y, p.x - 3.0 * z, p.y - 7.0 * z, 1.1 * z, c);
        draw_triangle(
            vec2(p.x - 5.0 * z, p.y - 5.0 * z),
            vec2(p.x - 1.0 * z, p.y - 8.0 * z),
            vec2(p.x - 2.0 * z, p.y - 6.0 * z),
            c,
        );
        return;
    }
    draw_rectangle(p.x - 3.0 * z, p.y - 4.0 * z, 6.0 * z, 4.0 * z, c);
    draw_triangle(
        vec2(p.x - 4.0 * z, p.y - 4.0 * z),
        vec2(p.x + 4.0 * z, p.y - 4.0 * z),
        vec2(p.x, p.y - 8.0 * z),
        c,
    );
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

/// A field stand-in while the model bakes, if the ripe-grain painting doesn't fit its age.
fn draw_field(p: Vec2, z: f32, age: u32, n: NodeId, t: f32) {
    let soil = Color::from_rgba(122, 92, 58, 255);
    let (hw, hh) = (11.0 * z, 5.5 * z);
    draw_triangle(
        vec2(p.x - hw, p.y),
        vec2(p.x, p.y - hh),
        vec2(p.x + hw, p.y),
        soil,
    );
    draw_triangle(
        vec2(p.x - hw, p.y),
        vec2(p.x, p.y + hh),
        vec2(p.x + hw, p.y),
        shade(soil, 0.9),
    );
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

/// Startup stand-in for a roe deer before the pixel atlas is ready.
fn draw_deer(p: Vec2, z: f32, dir: f32, moving: bool, id: u32, t: f32) {
    let coat = Color::from_rgba(150, 98, 58, 255);
    let dark = Color::from_rgba(96, 62, 38, 255);
    let belly = Color::from_rgba(214, 186, 150, 255);
    let gait = if moving {
        (t * 12.0 + id as f32).sin() * 1.4 * z
    } else {
        0.0
    };
    let graze = !moving && (t * 0.5 + id as f32 * 1.7).sin() > 0.3;
    let x = |dx: f32| p.x + dx * dir * z;
    let body_y = p.y - 6.0 * z;
    for (lx, swing) in [(-3.2, gait), (-2.0, -gait), (2.6, -gait), (3.6, gait)] {
        draw_line(
            x(lx),
            body_y + 1.0 * z,
            x(lx) + swing * dir,
            p.y,
            0.9 * z,
            dark,
        );
    }
    draw_ellipse(x(0.0), body_y, 5.0 * z, 2.4 * z, 0.0, coat);
    draw_ellipse(x(0.0), body_y + 1.0 * z, 3.8 * z, 1.0 * z, 0.0, belly);
    draw_circle(x(-4.6), body_y - 0.8 * z, 1.0 * z, belly); // white rump
    let neck = vec2(x(3.8), body_y - 0.8 * z);
    let head = if graze {
        vec2(x(6.0), p.y - 1.6 * z)
    } else {
        vec2(x(5.4), body_y - 5.2 * z)
    };
    draw_line(neck.x, neck.y, head.x, head.y, 1.8 * z, coat);
    draw_ellipse(head.x + 0.8 * dir * z, head.y, 1.7 * z, 1.1 * z, 0.0, coat);
    draw_circle(head.x - 0.6 * dir * z, head.y - 1.3 * z, 0.6 * z, dark); // ear
    if id.is_multiple_of(3) {
        // Antlers
        let a = vec2(head.x - 0.2 * dir * z, head.y - 1.2 * z);
        draw_line(a.x, a.y, a.x - 0.6 * dir * z, a.y - 3.0 * z, 0.5 * z, dark);
        draw_line(
            a.x - 0.4 * dir * z,
            a.y - 1.8 * z,
            a.x + 0.8 * dir * z,
            a.y - 2.8 * z,
            0.5 * z,
            dark,
        );
    }
}

/// A landmark ruin on the map from its baked models (`live3d::ruins::for_map`): the stone, then
/// for each floating piece the haze behind it and the piece bobbing, then the glow and the wisp
/// in its accent. The shrine masks the curl behind the tip of its arch.
fn draw_landmark(art: &art::RuinArt, vapour: &Texture2D, p: Vec2, z: f32, t: f32) {
    use live3d::ruins::MistSource;
    use std::f32::consts::{FRAC_1_SQRT_2, TAU};
    let Some(body) = &art.body else { return };
    let fx = &art.effects;
    let k = live3d::UNIT * z;
    // A model point on screen, as the bake's view sees it.
    let screen = |q: Vec3| {
        p + vec2(
            (q.y - q.x) * FRAC_1_SQRT_2,
            (q.x + q.y) * 0.5 * FRAC_1_SQRT_2 - q.z * 0.866,
        ) * k
    };
    let rgba = |c: Vec3, a: f32| Color::new(c.x, c.y, c.z, a);
    body.sprite.draw(body.sprite.place(p, z), WHITE);
    let soft_dot = |c: Vec2, r: f32, color: Color| {
        let params = DrawTextureParams {
            dest_size: Some(Vec2::splat(2.0 * r)),
            ..Default::default()
        };
        draw_texture_ex(vapour, c.x - r, c.y - r, color, params);
    };
    // Put the harbour glow behind the crystal so its facets remain visible.
    // The other halos light the surface of their stone from in front.
    let lift = |i: usize| {
        let (_, (height, period), phase) = fx.pieces[i];
        -height * (TAU * (t / period + phase)).sin() * 0.866 * k
    };
    let crystal = fx
        .mist
        .iter()
        .find(|m| m.source == MistSource::Crystal)
        .and_then(|m| m.follow);
    let (behind, front) = fx
        .halos
        .split_at(if crystal.is_some() { fx.halos.len() } else { 0 });
    for h in behind {
        let (strength, r) = h.tuned();
        let pulse = 0.78 + 0.22 * (t * 0.8).sin();
        soft_dot(
            screen(h.at) + Vec2::Y * crystal.map_or(0.0, lift),
            r * k,
            rgba(fx.accent, (pulse * strength).min(1.0)),
        );
    }
    for (i, piece) in art.pieces.iter().enumerate() {
        let Some(piece) = piece else { continue };
        let at = piece.sprite.place(p + Vec2::Y * lift(i), z);
        piece.sprite.draw(at, WHITE);
    }
    for (i, h) in front.iter().enumerate() {
        let a = 0.78 + 0.22 * (t * 0.8 + i as f32 * 1.7).sin();
        let c = screen(h.at);
        let (strength, r) = h.tuned();
        for (size, alpha, white) in [(1.0, 0.14, 0.0), (0.82, 0.26, 0.0), (0.65, 0.45, 0.05)] {
            let col = fx.accent.lerp(Vec3::ONE, white);
            draw_circle(
                c.x,
                c.y,
                r * size * (0.94 + 0.06 * a) * k,
                rgba(col, (alpha * a * strength).min(0.9)),
            );
        }
    }
    for mist in &fx.mist {
        // Project the walk's vapour onto the map and lift it with its source.
        let lift = mist.follow.map_or(0.0, lift);
        for puff in mist.puffs(t, 2, fx.accent) {
            let c = screen(puff.at) + vec2(puff.across * k, lift);
            let r = puff.r * k;
            let above = ((puff.at.z - mist.at.z) / mist.shell.z).clamp(0.0, 1.0);
            let (r, opacity) = match mist.source {
                MistSource::Capstone => {
                    // Spread the sparse wrap over the baked stone. Recover opacity
                    // above the crown so both curls stand out against grass and trees.
                    (r * (1.16 - 0.22 * above), 0.65 + 2.9 * above)
                }
                MistSource::Rim => {
                    // The curl crosses the dark opening and then the grass behind it.
                    (
                        r * 1.12,
                        (1.0 + 1.65 * above) * mist.arch_visibility(puff.at),
                    )
                }
                MistSource::Crystal => (r * 1.1, 0.9 + 1.35 * above),
            };
            let color = Color {
                a: (puff.color.a * opacity).min(1.0),
                ..puff.color
            };
            soft_dot(c, r, color);
        }
    }
}

/// A stand-in for a landmark ruin on the overhead map while its models bake: its shape in a
/// few flat strokes, its floating piece bobbing, its accent glowing.
fn draw_ruin(kind: RuinKind, p: Vec2, z: f32, t: f32) {
    let ink = Color::from_rgba(52, 30, 20, 255);
    let quad = |a: Vec2, b: Vec2, c: Vec2, d: Vec2, fill: Color| {
        draw_triangle(a, b, c, fill);
        draw_triangle(a, c, d, fill);
        for (u, v) in [(a, b), (b, c), (c, d), (d, a)] {
            draw_line(u.x, u.y, v.x, v.y, 1.0 * z, ink);
        }
    };
    // A tapering block from `foot` up `h`, `w0` wide at its foot and `w1` at its top.
    let block = |foot: Vec2, w0: f32, w1: f32, h: f32, fill: Color| {
        let top = foot - vec2(0.0, h * z);
        quad(
            foot - vec2(w0 * 0.5 * z, 0.0),
            foot + vec2(w0 * 0.5 * z, 0.0),
            top + vec2(w1 * 0.5 * z, 0.0),
            top - vec2(w1 * 0.5 * z, 0.0),
            fill,
        );
    };
    let glow = |c: Vec2, r: f32, rgb: (u8, u8, u8)| {
        for (k, a) in [(1.0, 0.18), (0.6, 0.3), (0.3, 0.8)] {
            draw_circle(
                c.x,
                c.y,
                r * k * z,
                Color::from_rgba(rgb.0, rgb.1, rgb.2, (a * 255.0) as u8),
            );
        }
    };
    let bob = |period: f32| (t / period * std::f32::consts::TAU).sin() * 1.2 * z;
    match kind {
        RuinKind::Watchtower => {
            let stone = Color::from_rgba(150, 128, 112, 255);
            block(p + vec2(0.0, 2.0 * z), 22.0, 19.0, 26.0, stone);
            block(
                p - vec2(0.0, 24.0 * z),
                19.0,
                20.0,
                30.0,
                Color::from_rgba(160, 138, 120, 255),
            );
            draw_line(
                p.x,
                p.y - 20.0 * z,
                p.x,
                p.y - 48.0 * z,
                1.6 * z,
                Color::from_rgba(92, 238, 226, 255),
            );
            draw_rectangle(p.x - 8.0 * z, p.y - 47.0 * z, 5.0 * z, 2.0 * z, ink);
            draw_rectangle(p.x + 3.0 * z, p.y - 47.0 * z, 5.0 * z, 2.0 * z, ink);
            let slab = p - vec2(-3.0 * z, 64.0 * z) + vec2(0.0, bob(7.0));
            quad(
                slab + vec2(-9.0, -2.0) * z,
                slab + vec2(8.0, -4.0) * z,
                slab + vec2(9.0, 1.0) * z,
                slab + vec2(-7.0, 3.0) * z,
                stone,
            );
        }
        RuinKind::HarbourLight => {
            let stone = Color::from_rgba(214, 184, 148, 255);
            for side in [-1.0, 1.0] {
                block(p + vec2(side * 6.0 * z, 2.0 * z), 11.0, 7.0, 30.0, stone);
                draw_rectangle(
                    p.x + side * 6.0 * z - 3.6 * z,
                    p.y - 26.0 * z,
                    7.2 * z,
                    2.5 * z,
                    Color::from_rgba(200, 104, 60, 255),
                );
            }
            let c = p - vec2(0.0, 42.0 * z);
            draw_poly_lines(c.x, c.y, 16, 11.0 * z, 0.0, 6.0 * z, stone);
            glow(c + vec2(0.0, bob(4.6)), 7.0, (255, 150, 60));
        }
        RuinKind::Shrine => {
            let stone = Color::from_rgba(138, 122, 110, 255);
            let (l, r) = (p + vec2(-9.0, 0.0) * z, p + vec2(9.0, 0.0) * z);
            draw_triangle(
                l - vec2(0.0, 16.0 * z),
                r - vec2(0.0, 16.0 * z),
                p - vec2(0.0, 40.0 * z),
                stone,
            );
            quad(
                l,
                r,
                r - vec2(0.0, 16.0 * z),
                l - vec2(0.0, 16.0 * z),
                stone,
            );
            draw_triangle(
                p + vec2(-2.0, -18.0) * z,
                p + vec2(2.0, -18.0) * z,
                p + vec2(0.0, -32.0) * z,
                Color::from_rgba(204, 219, 212, 255),
            );
            draw_circle_lines(p.x, p.y - 9.0 * z, 6.0 * z, 1.0 * z, ink);
            glow(
                p - vec2(0.0, 18.0 * z) + vec2(0.0, -bob(6.0).abs()),
                4.0,
                (184, 120, 255),
            );
            for (dx, dy) in [(-11.0, -6.0), (-10.0, -14.0), (11.0, -4.0)] {
                draw_circle(
                    p.x + dx * z,
                    p.y + dy * z,
                    3.0 * z,
                    Color::from_rgba(170, 180, 60, 255),
                );
            }
        }
        RuinKind::StoneRing => {
            let stone = Color::from_rgba(176, 160, 138, 255);
            // The back stones first, so the front ones stand over them.
            let mut spots: Vec<Vec2> = (0..7)
                .map(|i| {
                    let a = (i as f32 / 7.0 + 0.04) * std::f32::consts::TAU;
                    p + vec2(a.cos() * 40.0, a.sin() * 22.0) * z
                })
                .collect();
            spots.sort_by(|a, b| a.y.total_cmp(&b.y));
            for (i, &s) in spots.iter().enumerate() {
                block(s, 9.0, 7.0, 18.0 + (i % 3) as f32 * 3.0, stone);
            }
            for (k, dx) in [-16.0f32, 18.0].into_iter().enumerate() {
                let c = p + vec2(dx, -54.0) * z + vec2(0.0, bob(8.0 + k as f32 * 1.7));
                draw_ellipse(
                    c.x,
                    c.y + 2.0 * z,
                    14.0 * z,
                    5.0 * z,
                    0.0,
                    Color::from_rgba(232, 58, 70, 50),
                );
                quad(
                    c + vec2(-11.0, -3.0) * z,
                    c + vec2(11.0, -4.0) * z,
                    c + vec2(12.0, 2.0) * z,
                    c + vec2(-10.0, 3.0) * z,
                    stone,
                );
            }
        }
    }
}

/// Startup stand-in for a pack donkey before the pixel atlas is ready.
fn draw_donkey(p: Vec2, z: f32, dir: f32, carrying: Option<Ware>, moving: bool, t: f32) {
    let coat = Color::from_rgba(132, 124, 118, 255);
    let dark = Color::from_rgba(70, 64, 60, 255);
    let muzzle = Color::from_rgba(214, 206, 196, 255);
    let gait = if moving {
        (t * 12.0).sin() * 1.3 * z
    } else {
        0.0
    };
    let bob = if moving {
        (t * 24.0).sin().abs() * 0.6 * z
    } else {
        0.0
    };
    let x = |dx: f32| p.x + dx * dir * z;
    let body_y = p.y - 6.0 * z - bob;
    for (lx, swing) in [(-3.4, gait), (-2.2, -gait), (2.4, -gait), (3.4, gait)] {
        draw_line(
            x(lx),
            body_y + 1.0 * z,
            x(lx) + swing * dir,
            p.y,
            1.1 * z,
            dark,
        );
    }
    draw_ellipse(x(0.0), body_y, 5.2 * z, 2.7 * z, 0.0, coat);
    draw_line(
        x(-5.0),
        body_y - 0.5 * z,
        x(-6.0),
        body_y + 2.5 * z,
        0.7 * z,
        dark,
    ); // tail
    let head = vec2(x(5.8), body_y - 3.6 * z);
    draw_line(x(3.6), body_y - 0.8 * z, head.x, head.y, 2.2 * z, coat);
    draw_ellipse(
        head.x + 0.8 * dir * z,
        head.y + 0.3 * z,
        2.0 * z,
        1.3 * z,
        0.0,
        coat,
    );
    draw_circle(head.x + 2.2 * dir * z, head.y + 0.6 * z, 0.9 * z, muzzle);
    for k in [0.0, 0.9] {
        let e = vec2(head.x - (0.6 + k) * dir * z, head.y - 1.0 * z);
        draw_line(e.x, e.y, e.x - 0.8 * dir * z, e.y - 3.2 * z, 0.8 * z, coat);
    }
    // Pack saddle
    draw_rectangle(
        x(-1.8).min(x(1.8)),
        body_y - 3.0 * z,
        3.6 * z,
        1.4 * z,
        Color::from_rgba(120, 50, 40, 255),
    );
    if let Some(w) = carrying {
        draw_ware(vec2(x(0.0), body_y - 5.2 * z), z, w);
    }
}

/// A ware as a little icon, `z` = 1 for a 5 px wide one.
pub(crate) fn draw_ware(p: Vec2, z: f32, w: Ware) {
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
        draw_line(
            p.x - 1.0 * z,
            p.y - 2.3 * z,
            p.x + 1.0 * z,
            p.y - 2.3 * z,
            0.7 * z,
            ink,
        );
    };
    match w {
        Ware::Log => {
            draw_rectangle(
                p.x - 3.0 * z,
                p.y - 1.6 * z,
                6.0 * z,
                3.2 * z,
                rgb(130, 80, 40),
            );
            draw_rectangle_lines(p.x - 3.0 * z, p.y - 1.6 * z, 6.0 * z, 3.2 * z, 0.7 * z, ink);
            draw_circle(p.x + 3.0 * z, p.y, 1.6 * z, rgb(210, 170, 110));
        }
        Ware::Plank => {
            sq(rgb(232, 196, 120));
            draw_line(
                p.x - 2.5 * z,
                p.y,
                p.x + 2.5 * z,
                p.y,
                0.5 * z,
                rgb(170, 130, 70),
            );
        }
        Ware::Stone => blob(rgb(165, 165, 172), 2.7, 2.2),
        Ware::Tools => {
            sq(rgb(96, 104, 116));
            draw_line(
                p.x,
                p.y + 2.0 * z,
                p.x,
                p.y - 1.5 * z,
                0.9 * z,
                rgb(200, 160, 100),
            );
            draw_line(
                p.x - 1.8 * z,
                p.y - 1.6 * z,
                p.x + 1.8 * z,
                p.y - 1.6 * z,
                1.3 * z,
                rgb(200, 205, 215),
            );
        }
        Ware::Grain => sack(rgb(222, 188, 92)),
        Ware::Flour => sack(rgb(244, 240, 228)),
        Ware::Water => {
            draw_rectangle(
                p.x - 2.2 * z,
                p.y - 2.2 * z,
                4.4 * z,
                4.6 * z,
                rgb(120, 84, 52),
            );
            draw_rectangle(
                p.x - 1.6 * z,
                p.y - 2.2 * z,
                3.2 * z,
                1.4 * z,
                rgb(90, 160, 220),
            );
            draw_rectangle_lines(p.x - 2.2 * z, p.y - 2.2 * z, 4.4 * z, 4.6 * z, 0.7 * z, ink);
        }
        Ware::Bread => blob(rgb(196, 130, 64), 2.9, 1.9),
        Ware::Fish => {
            blob(rgb(140, 170, 190), 2.4, 1.3);
            draw_triangle(
                vec2(p.x + 2.0 * z, p.y),
                vec2(p.x + 3.6 * z, p.y - 1.4 * z),
                vec2(p.x + 3.6 * z, p.y + 1.4 * z),
                rgb(110, 140, 160),
            );
        }
        Ware::Meat => {
            blob(rgb(190, 70, 64), 2.6, 2.0);
            draw_line(
                p.x + 1.5 * z,
                p.y - 1.0 * z,
                p.x + 3.2 * z,
                p.y - 2.4 * z,
                0.9 * z,
                rgb(240, 232, 220),
            );
        }
        Ware::Pig => {
            blob(rgb(238, 170, 170), 3.0, 2.2);
            draw_circle(p.x + 2.8 * z, p.y - 0.2 * z, 0.9 * z, rgb(220, 140, 145));
        }
        Ware::Beer => {
            sq(rgb(170, 110, 50));
            for dy in [-1.2, 1.2] {
                draw_line(
                    p.x - 2.5 * z,
                    p.y + dy * z,
                    p.x + 2.5 * z,
                    p.y + dy * z,
                    0.6 * z,
                    ink,
                );
            }
        }
        Ware::Coal => lumps(rgb(40, 40, 44)),
        Ware::IronOre => lumps(rgb(170, 90, 60)),
        Ware::Iron => {
            let c = rgb(150, 156, 166);
            draw_triangle(
                vec2(p.x - 3.0 * z, p.y + 1.5 * z),
                vec2(p.x + 3.0 * z, p.y + 1.5 * z),
                vec2(p.x + 2.0 * z, p.y - 1.5 * z),
                c,
            );
            draw_triangle(
                vec2(p.x - 3.0 * z, p.y + 1.5 * z),
                vec2(p.x + 2.0 * z, p.y - 1.5 * z),
                vec2(p.x - 2.0 * z, p.y - 1.5 * z),
                c,
            );
            draw_rectangle_lines(p.x - 3.0 * z, p.y - 1.5 * z, 6.0 * z, 3.0 * z, 0.6 * z, ink);
        }
        Ware::Gold => lumps(rgb(240, 200, 60)),
        Ware::Coin => {
            blob(rgb(245, 205, 70), 2.5, 2.5);
            draw_circle(p.x, p.y, 1.2 * z, rgb(220, 175, 40));
        }
        Ware::Sword => {
            draw_line(
                p.x - 2.5 * z,
                p.y + 2.5 * z,
                p.x + 2.8 * z,
                p.y - 2.8 * z,
                1.1 * z,
                rgb(210, 214, 222),
            );
            draw_line(
                p.x - 2.4 * z,
                p.y + 0.4 * z,
                p.x - 0.4 * z,
                p.y + 2.4 * z,
                0.9 * z,
                rgb(150, 110, 60),
            );
        }
        Ware::Shield => {
            blob(rgb(170, 50, 45), 2.4, 2.8);
            draw_line(
                p.x,
                p.y - 2.6 * z,
                p.x,
                p.y + 2.6 * z,
                0.7 * z,
                rgb(230, 200, 90),
            );
        }
        Ware::Donkey => {
            blob(rgb(132, 124, 118), 2.6, 2.0);
            draw_line(
                p.x + 1.6 * z,
                p.y - 1.4 * z,
                p.x + 2.4 * z,
                p.y - 3.4 * z,
                0.8 * z,
                rgb(132, 124, 118),
            );
        }
    }
}

fn shade(c: Color, k: f32) -> Color {
    Color::new(
        (c.r * k).min(1.0),
        (c.g * k).min(1.0),
        (c.b * k).min(1.0),
        c.a,
    )
}

fn hash01(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B1);
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EB_CA77);
    x ^= x >> 13;
    (x & 0xFFFF) as f32 / 65535.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_ware_slots_sort_back_to_front_and_split_by_pole() {
        let p = vec2(100.0, 200.0);
        let z = 2.5;
        for count in 0..=2 * sim::FLAG_CAPACITY {
            let mut expected: Vec<_> = FLAG_SLOTS
                .iter()
                .cycle()
                .take(count)
                .enumerate()
                .map(|(i, &(x, y))| (i, vec2(p.x + x * z, p.y + y * z)))
                .collect();
            expected.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
            let (behind, front) = expected.split_at(expected.partition_point(|(_, q)| q.y < p.y));
            for (split, slots) in [
                (None, &expected[..]),
                (Some(true), behind),
                (Some(false), front),
            ] {
                assert!(
                    flag_ware_slots(count, p, z, split).eq(slots.iter().copied()),
                    "expected {slots:?} at {count} wares, behind={split:?}"
                );
            }
        }
    }

    #[test]
    fn checklist_slots_draw_back_row_before_front_row() {
        let mut delivered = sim::Stock::default();
        delivered[Ware::Plank] = 1;
        let slots = checklist_slots(
            vec2(50.0, 80.0),
            2.0,
            &BuildingKind::Bakery.cost(),
            &delivered,
        );
        let total: u32 = Ware::ALL
            .iter()
            .map(|&w| BuildingKind::Bakery.cost()[w])
            .sum();
        assert_eq!(slots.len(), total as usize);
        // A small bill lies loose: one slot per unit, nothing piled.
        assert!(slots.iter().all(|s| s.level == 0));
        assert!(
            slots.windows(2).all(|w| w[0].at.y <= w[1].at.y),
            "back row must precede front row"
        );
        assert_eq!(
            slots
                .iter()
                .filter(|s| s.ware == Ware::Plank && s.present)
                .count(),
            1
        );
        assert_eq!(
            slots
                .iter()
                .filter(|s| s.ware != Ware::Plank && s.present)
                .count(),
            0
        );
    }

    #[test]
    fn a_deep_dig_bill_goes_into_few_piles_that_add_up() {
        let cost = sim::DigTier::of(3).cost();
        let total: u32 = Ware::ALL.iter().map(|&w| cost[w]).sum();
        assert_eq!(total, 26);
        let mut delivered = sim::Stock::default();
        delivered[Ware::Plank] = 5;
        delivered[Ware::Iron] = 4;
        delivered[Ware::Coin] = 9; // more than the bill: shows no more than the bill
        let piles = bill_piles(&cost, &delivered);
        assert_eq!(
            piles.len(),
            7,
            "8 planks, 8 stone, 4 iron, 4 bread, 2 coins: 2 + 2 + 1 + 1 + 1 piles"
        );
        assert!(
            piles
                .iter()
                .all(|p| p.col < 4 && p.row < 2 && p.units <= PILE_UNITS && p.have <= p.units)
        );
        for ware in Ware::ALL {
            let of = || piles.iter().filter(move |p| p.ware == ware);
            assert_eq!(
                of().map(|p| p.units).sum::<u32>(),
                cost[ware],
                "{ware:?} units"
            );
            assert_eq!(
                of().map(|p| p.have).sum::<u32>(),
                delivered[ware].min(cost[ware]),
                "{ware:?} delivered"
            );
        }
        // Piles fill in order: the first plank pile is full, the second holds the fifth plank.
        let planks: Vec<_> = piles
            .iter()
            .filter(|p| p.ware == Ware::Plank)
            .map(|p| p.have)
            .collect();
        assert_eq!(planks, [4, 1]);
        // The map draws each unit once, delivered or missing, back row first, piles bottom up.
        let slots = checklist_slots(vec2(50.0, 80.0), 2.0, &cost, &delivered);
        assert_eq!(slots.len(), 26);
        assert_eq!(slots.iter().filter(|s| s.present).count(), 5 + 4 + 2);
        let foot = |s: &ChecklistSlot| s.at.y + s.level as f32 * CHECKLIST_LAYER * 2.0;
        assert!(
            slots.windows(2).all(|w| foot(&w[0]) <= foot(&w[1])),
            "back row must precede front row"
        );
        // Each pile's delivered units are its lowest.
        for p in &piles {
            let at = vec2(
                50.0 + p.col as f32 * 12.0,
                80.0 - p.row as f32 * (6.0 + 3.0 * CHECKLIST_LAYER) * 2.0,
            );
            let mine: Vec<_> = slots
                .iter()
                .filter(|s| s.at.x == at.x && foot(s) == at.y)
                .collect();
            assert_eq!(mine.len() as u32, p.units);
            assert!(
                mine.iter()
                    .all(|s| s.ware == p.ware && s.present == (s.level < p.have))
            );
        }
    }

    #[test]
    fn bills_up_to_the_loose_limit_stay_one_slot_per_unit() {
        for kind in BuildingKind::ALL {
            let cost = kind.cost();
            assert!(
                bill_piles(&cost, &sim::Stock::default())
                    .iter()
                    .all(|p| p.units == 1),
                "{kind:?}"
            );
        }
        let tier1 = sim::DigTier::of(1).cost();
        assert!(
            bill_piles(&tier1, &sim::Stock::default())
                .iter()
                .all(|p| p.units == 1)
        );
        let tier2 = sim::DigTier::of(2).cost();
        assert!(bill_piles(&tier2, &sim::Stock::default()).len() <= 8);
    }
}
