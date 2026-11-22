//! Roadfolk POC front-end: draws the `sim` world with macroquad and turns input into sim Commands.
//! All game rules live in the `sim` crate; this file only renders and handles input.

use macroquad::prelude::*;
use sim::{
    scenario, BuildState, Building, BuildingKind, Command, Map, NodeId, Object, Terrain, Ware, WorkerState, World,
    BUILD_TICKS, STEP_TICKS, TICKS_PER_SECOND, TREE_MATURE,
};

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
    Demo,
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

struct Tri {
    v: [NodeId; 3],
    color: Color,
    water: bool,
}

enum Sprite {
    Tree(NodeId, u32),
    Rock(NodeId, u8),
    Flag(u32),
    Building(u32),
    Carrier(u32),
    Worker(u32),
}

struct Game {
    world: World,
    view: View,
    tool: Tool,
    road_start: Option<NodeId>,
    speed: u32,
    paused: bool,
    acc: f64,
    msg: Option<(String, f64)>,
    node_pos: Vec<Vec2>,
    tris: Vec<Tri>,
    hover: Option<NodeId>,
    drag: Option<(Vec2, Vec2, bool)>,
}

fn window_conf() -> Conf {
    Conf {
        window_title: "Roadfolk - road economy POC".to_owned(),
        window_width: 1280,
        window_height: 800,
        sample_count: 4,
        ..Default::default()
    }
}

struct Args {
    seed: u64,
    demo: bool,
    warmup: u64,
    screenshot: Option<String>,
    ui_scale: Option<f32>,
}

fn parse_args() -> Args {
    let mut args = Args { seed: 42, demo: false, warmup: 0, screenshot: None, ui_scale: None };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--seed" => args.seed = it.next().and_then(|v| v.parse().ok()).unwrap_or(42),
            "--demo" => args.demo = true,
            "--warmup" => args.warmup = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--screenshot" => args.screenshot = it.next(),
            "--ui-scale" => args.ui_scale = it.next().and_then(|v| v.parse().ok()),
            _ => eprintln!("unknown argument {a}"),
        }
    }
    args
}

/// Initial display scale: `--ui-scale`, then `ROADFOLK_UI_SCALE`, then the desktop's scale hints.
/// Under XWayland with zero-scaling (e.g. Hyprland) the window gets raw pixels and no DPI info,
/// so fall back to the toolkit scale variables the desktop sets for GTK/Qt apps.
fn detect_scale(cli: Option<f32>) -> f32 {
    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.trim().parse::<f32>().ok());
    let s = cli.or_else(|| env("ROADFOLK_UI_SCALE")).unwrap_or_else(|| {
        if screen_dpi_scale() > 1.0 {
            1.0 // macroquad already works in logical pixels
        } else {
            env("GDK_SCALE").or_else(|| env("QT_SCALE_FACTOR")).unwrap_or(1.0)
        }
    });
    if s.is_finite() && s > 0.0 { s.clamp(MIN_SCALE, MAX_SCALE) } else { 1.0 }
}

#[macroquad::main(window_conf)]
async fn main() {
    let args = parse_args();
    let mut game = Game::new(args.seed, detect_scale(args.ui_scale));
    if args.demo {
        scenario::build_demo_economy(&mut game.world);
    }
    for _ in 0..args.warmup {
        game.world.tick();
    }
    let mut frame = 0;
    loop {
        game.update();
        game.draw();
        frame += 1;
        if let Some(path) = &args.screenshot {
            if frame == 10 {
                get_screen_data().export_png(path);
                break;
            }
        }
        next_frame().await;
    }
}

impl Game {
    fn new(seed: u64, scale: f32) -> Game {
        let world = World::new(seed);
        let node_pos: Vec<Vec2> = (0..world.map.len() as NodeId).map(|n| node_world(&world.map, n)).collect();
        let tris = build_terrain(&world.map);
        let hq_node = world.buildings[world.hq as usize].node;
        Game {
            view: View { cam: node_pos[hq_node as usize], zoom: 1.6, scale, ui: scale },
            world,
            tool: Tool::Inspect,
            road_start: None,
            speed: 1,
            paused: false,
            acc: 0.0,
            msg: Some(("Welcome! Place a building (3-6), then connect its flag to your headquarters with a road (2).".into(), get_time() + 8.0)),
            node_pos,
            tris,
            hover: None,
            drag: None,
        }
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

    fn update(&mut self) {
        let dt = get_frame_time() as f64;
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
                self.view.scale = detect_scale(None);
            }
            self.view.scale = self.view.scale.clamp(MIN_SCALE, MAX_SCALE);
            if self.view.scale != old {
                self.say(format!("Display scale {:.0}%  (Ctrl +/- to change, Ctrl 0 to reset)", self.view.scale * 100.0));
            }
        }
        self.view.ui = self.fit_ui_scale(self.view.scale);
        let s = self.view.ui;
        let over_ui = mouse.y < TOP_BAR * s || mouse.y > screen_height() - BOTTOM_BAR * s;

        // Camera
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

        // Keys
        let keys = [
            (KeyCode::Key1, Tool::Flag),
            (KeyCode::Key2, Tool::Road),
            (KeyCode::Key3, Tool::Build(BuildingKind::Woodcutter)),
            (KeyCode::Key4, Tool::Build(BuildingKind::Forester)),
            (KeyCode::Key5, Tool::Build(BuildingKind::Quarry)),
            (KeyCode::Key6, Tool::Build(BuildingKind::Sawmill)),
        ];
        for (k, t) in keys {
            if is_key_pressed(k) {
                self.run(Action::Tool(t));
            }
        }
        if is_key_pressed(KeyCode::Escape) {
            self.cancel();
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
        self.hover = if over_ui { None } else { self.pick(mouse) };
        if is_mouse_button_pressed(MouseButton::Left) {
            if over_ui {
                if let Some(a) = buttons(s).into_iter().find(|(r, _, _)| r.contains(mouse)).map(|(_, _, a)| a) {
                    self.run(a);
                }
            } else if let Some(n) = self.hover {
                self.click(n);
            }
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
    }

    fn run(&mut self, a: Action) {
        match a {
            Action::Tool(t) => {
                self.tool = t;
                self.road_start = None;
            }
            Action::Demo => {
                let built = scenario::build_demo_economy(&mut self.world);
                self.say(format!("Demo: placed and connected {} buildings. Watch the carriers work!", built.len()));
            }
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

    fn draw(&self) {
        clear_background(Color::from_rgba(18, 38, 66, 255));
        let z = self.view.z();
        let ds = self.view.scale;
        let t = get_time() as f32;
        let (sw, sh) = (screen_width(), screen_height());
        let on_screen = |p: Vec2, m: f32| p.x > -m && p.x < sw + m && p.y > -m && p.y < sh + m;
        let map = &self.world.map;

        // Terrain
        for tri in &self.tris {
            let a = self.sp(tri.v[0]);
            if !on_screen(a, 60.0 * z) {
                continue;
            }
            let (b, c) = (self.sp(tri.v[1]), self.sp(tri.v[2]));
            let mut col = tri.color;
            if tri.water {
                let (x, y) = map.xy(tri.v[0]);
                col = shade(col, 1.0 + 0.06 * (t * 1.4 + x as f32 * 0.6 + y as f32 * 0.35).sin());
            }
            draw_triangle(a, b, c, col);
        }

        // Placement hints
        match self.tool {
            Tool::Build(_) | Tool::Flag => {
                for n in 0..map.len() as NodeId {
                    let p = self.sp(n);
                    if !on_screen(p, 10.0 * z) {
                        continue;
                    }
                    if let Tool::Build(_) = self.tool {
                        if self.world.can_place_building(n) {
                            draw_house_icon(p, z, Color::new(1.0, 1.0, 1.0, 0.55));
                        }
                    } else if self.world.can_place_flag(n) {
                        draw_circle(p.x, p.y, 2.2 * z, Color::new(1.0, 0.9, 0.3, 0.6));
                    }
                }
            }
            _ => {}
        }

        // Roads
        let road_edge = Color::from_rgba(92, 70, 44, 255);
        let road_fill = Color::from_rgba(196, 168, 118, 255);
        for road in &self.world.roads {
            let pts: Vec<Vec2> = road.path.iter().map(|&n| self.sp(n)).collect();
            draw_polyline(&pts, 6.0 * z, road_edge);
            draw_polyline(&pts, 3.5 * z, road_fill);
        }
        for b in &self.world.buildings {
            let pts = [self.sp(b.node), self.sp(self.world.flags[b.flag as usize].node)];
            draw_polyline(&pts, 5.0 * z, road_edge);
            draw_polyline(&pts, 2.5 * z, road_fill);
        }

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
            if !on_screen(p, 50.0 * z) {
                continue;
            }
            match map.object[n as usize] {
                Object::Tree { age } => sprites.push((p.y, Sprite::Tree(n, age))),
                Object::Rock { amount } => sprites.push((p.y, Sprite::Rock(n, amount))),
                Object::Flag(f) => sprites.push((p.y + 0.1, Sprite::Flag(f))),
                Object::Building(b) => sprites.push((p.y, Sprite::Building(b))),
                Object::None => {}
            }
        }
        for (i, c) in self.world.carriers.iter().enumerate() {
            let p = self.walker_pos(&c.walker);
            if on_screen(p, 20.0 * z) {
                sprites.push((p.y + 0.2, Sprite::Carrier(i as u32)));
            }
        }
        for (i, w) in self.world.workers.iter().enumerate() {
            if w.state != WorkerState::Inside {
                let p = self.walker_pos(&w.walker);
                if on_screen(p, 20.0 * z) {
                    sprites.push((p.y + 0.2, Sprite::Worker(i as u32)));
                }
            }
        }
        sprites.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, s) in &sprites {
            match *s {
                Sprite::Tree(n, age) => draw_tree(self.sp(n), z, age, n),
                Sprite::Rock(n, amount) => draw_rock(self.sp(n), z, amount),
                Sprite::Flag(f) => self.draw_flag(f, z),
                Sprite::Building(b) => self.draw_building(&self.world.buildings[b as usize], z, t),
                Sprite::Carrier(i) => {
                    let c = &self.world.carriers[i as usize];
                    let ware = c.carrying.map(|g| self.world.goods[&g].ware);
                    draw_person(self.walker_pos(&c.walker), z, Color::from_rgba(230, 200, 120, 255), ware, c.walker.is_moving(), false, t);
                }
                Sprite::Worker(i) => {
                    let w = &self.world.workers[i as usize];
                    let shirt = match w.kind {
                        BuildingKind::Woodcutter => Color::from_rgba(190, 60, 50, 255),
                        BuildingKind::Forester => Color::from_rgba(60, 140, 70, 255),
                        _ => Color::from_rgba(90, 110, 150, 255),
                    };
                    let working = w.state == WorkerState::Working;
                    draw_person(self.walker_pos(&w.walker), z, shirt, w.carrying, w.walker.is_moving(), working, t);
                }
            }
        }

        // Hover marker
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

    fn draw_flag(&self, f: u32, z: f32) {
        let flag = &self.world.flags[f as usize];
        let p = self.sp(flag.node);
        const SLOTS: [(f32, f32); 8] =
            [(-6.0, 1.0), (6.0, 1.0), (-4.0, 5.0), (4.0, 5.0), (-9.0, -3.0), (9.0, -3.0), (0.0, 7.0), (0.0, -4.0)];
        for (i, gid) in flag.goods.iter().enumerate() {
            let (dx, dy) = SLOTS[i % SLOTS.len()];
            draw_ware(vec2(p.x + dx * z, p.y + dy * z), z, self.world.goods[gid].ware);
        }
        draw_line(p.x, p.y, p.x, p.y - 15.0 * z, 1.5 * z, Color::from_rgba(60, 45, 30, 255));
        let wave = (get_time() as f32 * 4.0 + f as f32).sin() * 1.2 * z;
        draw_triangle(
            vec2(p.x, p.y - 15.0 * z),
            vec2(p.x, p.y - 9.0 * z),
            vec2(p.x + 8.0 * z, p.y - 12.5 * z + wave),
            Color::from_rgba(40, 90, 200, 255),
        );
    }

    fn draw_building(&self, b: &Building, z: f32, t: f32) {
        let p = self.sp(b.node);
        let big = b.kind == BuildingKind::Headquarters;
        let (w, h, roof) = if big { (34.0 * z, 20.0 * z, 15.0 * z) } else { (22.0 * z, 13.0 * z, 10.0 * z) };
        let x = p.x - w / 2.0;
        let base = p.y + 2.0 * z;
        let wall = Color::from_rgba(226, 210, 180, 255);
        let outline = Color::from_rgba(60, 45, 35, 255);
        draw_ellipse(p.x + 3.0 * z, base, w * 0.62, 4.5 * z, 0.0, Color::new(0.0, 0.0, 0.0, 0.25));
        match b.state {
            BuildState::Active => {
                draw_rectangle(x, base - h, w, h, wall);
                draw_rectangle_lines(x, base - h, w, h, 1.2 * z, outline);
                let rc = roof_color(b.kind);
                draw_triangle(vec2(x - 3.0 * z, base - h), vec2(x + w + 3.0 * z, base - h), vec2(p.x, base - h - roof), rc);
                draw_triangle_lines(vec2(x - 3.0 * z, base - h), vec2(x + w + 3.0 * z, base - h), vec2(p.x, base - h - roof), 1.0 * z, outline);
                draw_rectangle(p.x - 2.5 * z, base - 7.0 * z, 5.0 * z, 7.0 * z, Color::from_rgba(80, 55, 35, 255));
                let label = &b.kind.name()[..1];
                let fs = (if big { 13.0 } else { 10.0 }) * z;
                draw_text(label, x + 2.0 * z, base - h + fs * 0.8, fs, outline);
                if b.kind == BuildingKind::Sawmill && b.work_timer > 0 {
                    for i in 0..3 {
                        let k = ((t * 0.8 + i as f32 / 3.0) % 1.0) * 14.0 * z;
                        draw_circle(x + w * 0.8 + k * 0.4, base - h - roof * 0.5 - k, (2.0 + k * 0.2 / z) * z, Color::new(0.85, 0.85, 0.85, 0.6 - k / (30.0 * z)));
                    }
                }
                if big {
                    draw_line(p.x, base - h - roof, p.x, base - h - roof - 12.0 * z, 1.5 * z, outline);
                    draw_rectangle(p.x, base - h - roof - 12.0 * z, 9.0 * z, 5.0 * z, Color::from_rgba(40, 90, 200, 255));
                }
            }
            BuildState::Construction { delivered, progress } => {
                let frac = progress as f32 / BUILD_TICKS as f32;
                draw_rectangle(x, base - 3.0 * z, w, 3.0 * z, Color::from_rgba(150, 140, 130, 255));
                let wall_h = (h - 3.0 * z) * frac;
                draw_rectangle(x, base - 3.0 * z - wall_h, w, wall_h, wall);
                let pole = Color::from_rgba(120, 80, 45, 255);
                for px in [x, x + w] {
                    draw_line(px, base, px, base - h - 4.0 * z, 1.5 * z, pole);
                }
                draw_line(x, base - h * 0.55, x + w, base - h * 0.55, 1.2 * z, pole);
                draw_line(x, base - h - 2.0 * z, x + w, base - h - 2.0 * z, 1.2 * z, pole);
                // Material checklist next to the site
                let cost = b.kind.cost();
                let mut i = 0;
                for ware in Ware::ALL {
                    for k in 0..cost[ware.idx()] {
                        let q = vec2(x + w + 5.0 * z + (i / 2) as f32 * 6.0 * z, base - 3.0 * z - (i % 2) as f32 * 6.0 * z);
                        if k < delivered[ware.idx()] {
                            draw_ware(q, z, ware);
                        } else {
                            draw_rectangle_lines(q.x - 2.5 * z, q.y - 2.5 * z, 5.0 * z, 5.0 * z, 0.6 * z, Color::new(1.0, 1.0, 1.0, 0.5));
                        }
                        i += 1;
                    }
                }
            }
        }
    }

    /// Right-hand side of the top bar: ware stock and clock, left to right.
    fn status_items(&self) -> Vec<(Option<Ware>, String)> {
        let hq = &self.world.buildings[self.world.hq as usize];
        let mut items: Vec<_> = Ware::ALL.iter().map(|w| (Some(*w), format!("{} {}", w.name(), hq.stock[w.idx()]))).collect();
        let secs = self.world.tick / TICKS_PER_SECOND as u64;
        let speed = if self.paused { "paused".to_string() } else { format!("x{}", self.speed) };
        items.push((None, format!("{:02}:{:02}  {}", secs / 60, secs % 60, speed)));
        items
    }

    /// Width of the top bar's contents at HUD scale `s`.
    fn top_bar_width(&self, s: f32) -> f32 {
        let buttons = buttons(s).last().map_or(0.0, |(r, _, _)| r.right());
        let status: f32 = self.status_items().iter().map(|(_, t)| text_width(t, 18.0 * s) + 26.0 * s).sum();
        buttons + status + 24.0 * s
    }

    /// The requested scale, reduced so the top bar still fits the window (but never below 1x
    /// just for fitting, nor above what was requested).
    fn fit_ui_scale(&self, requested: f32) -> f32 {
        let fit = screen_width() / self.top_bar_width(1.0);
        requested.min(fit.max(1.0))
    }

    fn draw_ui(&self) {
        let (sw, sh) = (screen_width(), screen_height());
        let s = self.view.ui;
        let (top, bottom) = (TOP_BAR * s, BOTTOM_BAR * s);
        let panel = Color::new(0.08, 0.07, 0.06, 0.88);
        let text = Color::from_rgba(240, 230, 210, 255);
        let dim = Color::from_rgba(180, 170, 150, 255);
        draw_rectangle(0.0, 0.0, sw, top, panel);
        draw_rectangle(0.0, sh - bottom, sw, bottom, panel);

        let mouse: Vec2 = mouse_position().into();
        let fs = 18.0 * s;
        for (r, label, a) in buttons(s) {
            let active = match a {
                Action::Tool(t) => t == self.tool,
                Action::Pause => self.paused,
                _ => false,
            };
            let bg = if active {
                Color::from_rgba(180, 140, 60, 255)
            } else if r.contains(mouse) {
                Color::from_rgba(90, 80, 65, 255)
            } else {
                Color::from_rgba(60, 54, 46, 255)
            };
            draw_rectangle(r.x, r.y, r.w, r.h, bg);
            draw_rectangle_lines(r.x, r.y, r.w, r.h, s.max(1.0), Color::from_rgba(120, 105, 80, 255));
            draw_text_px(&label, r.x + (r.w - text_width(&label, fs)) / 2.0, r.y + 19.0 * s, fs, text);
        }

        // Stock and clock (right side)
        let mut x = sw - 10.0 * s;
        for (i, (ware, label)) in self.status_items().iter().enumerate().rev() {
            x -= text_width(label, fs);
            draw_text_px(label, x, 27.0 * s, fs, text);
            match ware {
                Some(w) => {
                    draw_ware(vec2(x - 9.0 * s, 22.0 * s), 2.0 * s, *w);
                    x -= 26.0 * s;
                }
                None if i > 0 => x -= 18.0 * s,
                None => {}
            }
        }

        // Bottom: help or message, stats on the right if there is room
        let help = match (self.tool, self.road_start) {
            (Tool::Inspect, _) => "Hover to inspect | 1-6 tools | WASD / right-drag scroll | wheel zoom | Space pause | +/- speed | Ctrl +/- UI size".to_string(),
            (Tool::Flag, _) => "Click to place a flag. Flags on roads split them and add a carrier. Esc/right-click: cancel".to_string(),
            (Tool::Road, None) => "Click a flag to start a road".to_string(),
            (Tool::Road, Some(_)) => "Click a flag (connects) or free spot (new flag, keep drawing). Esc/right-click: stop".to_string(),
            (Tool::Build(k), _) => {
                let c = k.cost();
                format!("Place a {} (costs {} planks, {} stones). White houses mark valid spots.", k.name(), c[1], c[2])
            }
        };
        let line = match &self.msg {
            Some((m, until)) if get_time() < *until => m.clone(),
            _ => help,
        };
        let baseline = sh - bottom + 21.0 * s;
        draw_text_px(&line, 10.0 * s, baseline, fs, text);
        let stats = format!(
            "carriers {}  goods {}  made: {} logs, {} planks, {} stones",
            self.world.carriers.len(),
            self.world.goods.len(),
            self.world.produced[0],
            self.world.produced[1],
            self.world.produced[2]
        );
        let stats_w = text_width(&stats, 16.0 * s);
        if text_width(&line, fs) + stats_w + 40.0 * s < sw {
            draw_text_px(&stats, sw - stats_w - 10.0 * s, baseline - 1.0 * s, 16.0 * s, dim);
        }

        // Inspector
        if let Some(info) = self.hover.and_then(|h| self.describe(h)) {
            let fs = 17.0 * s;
            let lh = 20.0 * s;
            let lines: Vec<&str> = info.lines().collect();
            let w = lines.iter().map(|l| text_width(l, fs)).fold(0.0, f32::max) + 20.0 * s;
            let h = lines.len() as f32 * lh + 12.0 * s;
            let (x, y) = (10.0 * s, sh - bottom - h - 10.0 * s);
            draw_rectangle(x, y, w, h, panel);
            for (i, l) in lines.iter().enumerate() {
                draw_text_px(l, x + 10.0 * s, y + 22.0 * s + i as f32 * lh, fs, text);
            }
        }
    }

    fn describe(&self, n: NodeId) -> Option<String> {
        let wd = &self.world;
        match wd.map.object[n as usize] {
            Object::Building(b) => {
                let b = &wd.buildings[b as usize];
                let mut s = b.kind.name().to_string();
                match b.state {
                    BuildState::Construction { delivered, progress } => {
                        let c = b.kind.cost();
                        s += &format!(
                            "\nUnder construction {}%\nPlanks {}/{}  Stones {}/{}",
                            progress * 100 / BUILD_TICKS,
                            delivered[1],
                            c[1],
                            delivered[2],
                            c[2]
                        );
                        if !wd.connected_to_hq(b.flag) {
                            s += "\nNot connected to a road!";
                        }
                    }
                    BuildState::Active if b.kind == BuildingKind::Headquarters => {
                        s += &format!("\nStorage: {} logs, {} planks, {} stones", b.stock[0], b.stock[1], b.stock[2]);
                    }
                    BuildState::Active => {
                        if b.kind == BuildingKind::Sawmill {
                            s += &format!("\nLogs waiting {} (+{} on the way)", b.stock[0], b.incoming[0]);
                            s += if b.work_timer > 0 { "\nSawing..." } else { "\nIdle" };
                        }
                        if let Some(w) = b.worker {
                            let w = &wd.workers[w as usize];
                            s += &format!("\nWorker: {:?}", w.state);
                        }
                        s += &format!("\nFinished goods waiting: {}", b.output.len());
                    }
                }
                Some(s)
            }
            Object::Flag(f) => {
                let f = &wd.flags[f as usize];
                Some(format!("Flag\nGoods waiting: {}/{}\nRoads: {}", f.goods.len(), sim::FLAG_CAPACITY, f.roads.len()))
            }
            Object::Tree { age } if age < TREE_MATURE => Some(format!("Young tree ({}% grown)", age * 100 / TREE_MATURE)),
            Object::Tree { .. } => Some("Tree".into()),
            Object::Rock { amount } => Some(format!("Rock ({amount} stones left)")),
            Object::None => None,
        }
    }
}

fn buttons(s: f32) -> Vec<(Rect, String, Action)> {
    let items = [
        ("1 Flag", Action::Tool(Tool::Flag)),
        ("2 Road", Action::Tool(Tool::Road)),
        ("3 Woodcutter", Action::Tool(Tool::Build(BuildingKind::Woodcutter))),
        ("4 Forester", Action::Tool(Tool::Build(BuildingKind::Forester))),
        ("5 Quarry", Action::Tool(Tool::Build(BuildingKind::Quarry))),
        ("6 Sawmill", Action::Tool(Tool::Build(BuildingKind::Sawmill))),
        ("Demo economy", Action::Demo),
        ("-", Action::Slower),
        ("Pause", Action::Pause),
        ("+", Action::Faster),
    ];
    let mut x = 8.0 * s;
    let mut out = Vec::new();
    for (i, (label, a)) in items.into_iter().enumerate() {
        if i == 6 || i == 7 {
            x += 12.0 * s;
        }
        let w = (text_width(label, 18.0 * s) + 18.0 * s).max(28.0 * s);
        out.push((Rect::new(x, 8.0 * s, w, 28.0 * s), label.to_string(), a));
        x += w + 5.0 * s;
    }
    out
}

/// Text is rasterised at an integer pixel size; keep measuring and drawing consistent.
fn text_width(t: &str, size: f32) -> f32 {
    measure_text(t, None, size.round().max(1.0) as u16, 1.0).width
}

fn draw_text_px(t: &str, x: f32, y: f32, size: f32, c: Color) {
    draw_text(t, x.round(), y.round(), size.round().max(1.0), c);
}

// ------------------------------------------------------------------ terrain

fn node_world(map: &Map, n: NodeId) -> Vec2 {
    let (x, y) = map.xy(n);
    vec2(
        x as f32 * TW + if y % 2 == 1 { TW * 0.5 } else { 0.0 },
        y as f32 * TH - map.height[n as usize] as f32 * HS,
    )
}

fn build_terrain(map: &Map) -> Vec<Tri> {
    let mut tris = Vec::new();
    for y in 0..map.h - 1 {
        for x in 0..map.w - 1 {
            let a = map.node(x, y);
            let b = map.node(x + 1, y);
            let c = map.node(x, y + 1);
            let d = map.node(x + 1, y + 1);
            let pair = if y % 2 == 0 { [[a, b, c], [b, d, c]] } else { [[a, d, c], [a, b, d]] };
            for v in pair {
                tris.push(make_tri(map, v));
            }
        }
    }
    tris
}

fn make_tri(map: &Map, v: [NodeId; 3]) -> Tri {
    let ter = v.map(|n| map.terrain[n as usize]);
    let water = ter.iter().filter(|&&t| t == Terrain::Water).count();
    let mountain = ter.iter().filter(|&&t| t == Terrain::Mountain).count();
    let avg_h = v.iter().map(|&n| map.height[n as usize]).sum::<i32>() as f32 / 3.0;
    let base = if water == 3 {
        Color::from_rgba(40, 92, 150, 255)
    } else if water > 0 {
        Color::from_rgba(196, 182, 128, 255)
    } else if mountain >= 2 && avg_h > 19.0 {
        Color::from_rgba(235, 235, 240, 255)
    } else if mountain >= 2 {
        Color::from_rgba(132, 118, 104, 255)
    } else {
        Color::from_rgba(86, 148, 62, 255)
    };
    // Lambert shading from a light in the north-west.
    let p = v.map(|n| {
        let (x, y) = map.xy(n);
        vec3(x as f32 * TW + if y % 2 == 1 { TW * 0.5 } else { 0.0 }, y as f32 * TW * 0.866, map.height[n as usize] as f32 * 7.0)
    });
    let mut normal = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
    if normal.z < 0.0 {
        normal = -normal;
    }
    let light = vec3(-1.0, -1.0, 1.4).normalize();
    let k = if water == 3 { 0.95 } else { 0.5 + 0.6 * normal.dot(light).max(0.0) };
    let jitter = 0.95 + 0.1 * hash01(v[0] * 3 + v[1]);
    Tri { v, color: shade(base, k * jitter), water: water == 3 }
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

fn draw_tree(p: Vec2, z: f32, age: u32, n: NodeId) {
    let g = 0.3 + 0.7 * (age.min(TREE_MATURE) as f32 / TREE_MATURE as f32);
    let s = z * g * (0.85 + 0.3 * hash01(n));
    draw_ellipse(p.x + 2.0 * s, p.y, 6.0 * s, 2.5 * s, 0.0, Color::new(0.0, 0.0, 0.0, 0.25));
    draw_line(p.x, p.y, p.x, p.y - 8.0 * s, 2.2 * s, Color::from_rgba(95, 62, 35, 255));
    let hue = hash01(n + 7) * 0.12;
    draw_circle(p.x, p.y - 12.0 * s, 7.0 * s, Color::new(0.12 + hue, 0.36 + hue, 0.14, 1.0));
    draw_circle(p.x - 2.0 * s, p.y - 14.0 * s, 4.5 * s, Color::new(0.22 + hue, 0.5 + hue, 0.2, 1.0));
}

fn draw_rock(p: Vec2, z: f32, amount: u8) {
    let s = z * (0.55 + amount as f32 * 0.08);
    draw_ellipse(p.x + 2.0 * s, p.y + 1.0 * s, 8.0 * s, 3.0 * s, 0.0, Color::new(0.0, 0.0, 0.0, 0.25));
    draw_circle(p.x - 3.0 * s, p.y - 3.0 * s, 5.0 * s, Color::from_rgba(110, 108, 112, 255));
    draw_circle(p.x + 3.0 * s, p.y - 4.0 * s, 6.0 * s, Color::from_rgba(140, 138, 142, 255));
    draw_circle(p.x + 1.5 * s, p.y - 6.5 * s, 2.5 * s, Color::from_rgba(185, 183, 188, 255));
}

fn draw_person(p: Vec2, z: f32, shirt: Color, carrying: Option<Ware>, moving: bool, working: bool, t: f32) {
    let bob = if moving { (t * 14.0).sin().abs() * 1.2 * z } else { 0.0 };
    draw_ellipse(p.x, p.y, 3.5 * z, 1.4 * z, 0.0, Color::new(0.0, 0.0, 0.0, 0.3));
    let legs = Color::from_rgba(60, 50, 45, 255);
    draw_line(p.x - 1.0 * z, p.y, p.x - 1.0 * z, p.y - 4.0 * z - bob, 1.2 * z, legs);
    draw_line(p.x + 1.0 * z, p.y, p.x + 1.0 * z, p.y - 4.0 * z - bob, 1.2 * z, legs);
    draw_rectangle(p.x - 2.3 * z, p.y - 9.5 * z - bob, 4.6 * z, 5.8 * z, shirt);
    draw_circle(p.x, p.y - 11.5 * z - bob, 2.2 * z, Color::from_rgba(240, 200, 165, 255));
    if working {
        let a = (t * 10.0).sin() * 1.1 - 0.6;
        let hand = vec2(p.x + 2.0 * z, p.y - 8.0 * z);
        draw_line(hand.x, hand.y, hand.x + a.cos() * 7.0 * z, hand.y - a.sin() * 7.0 * z, 1.2 * z, Color::from_rgba(70, 60, 55, 255));
    }
    if let Some(w) = carrying {
        draw_ware(vec2(p.x, p.y - 16.0 * z - bob), z, w);
    }
}

fn draw_ware(p: Vec2, z: f32, w: Ware) {
    let c = match w {
        Ware::Log => Color::from_rgba(130, 80, 40, 255),
        Ware::Plank => Color::from_rgba(232, 196, 120, 255),
        Ware::Stone => Color::from_rgba(165, 165, 172, 255),
    };
    draw_rectangle(p.x - 2.5 * z, p.y - 2.5 * z, 5.0 * z, 5.0 * z, c);
    draw_rectangle_lines(p.x - 2.5 * z, p.y - 2.5 * z, 5.0 * z, 5.0 * z, 0.8 * z, Color::from_rgba(40, 30, 25, 255));
}

fn draw_house_icon(p: Vec2, z: f32, c: Color) {
    draw_rectangle(p.x - 3.0 * z, p.y - 4.0 * z, 6.0 * z, 4.0 * z, c);
    draw_triangle(vec2(p.x - 4.0 * z, p.y - 4.0 * z), vec2(p.x + 4.0 * z, p.y - 4.0 * z), vec2(p.x, p.y - 8.0 * z), c);
}

fn roof_color(k: BuildingKind) -> Color {
    match k {
        BuildingKind::Headquarters => Color::from_rgba(170, 50, 45, 255),
        BuildingKind::Woodcutter => Color::from_rgba(140, 85, 45, 255),
        BuildingKind::Forester => Color::from_rgba(60, 120, 60, 255),
        BuildingKind::Quarry => Color::from_rgba(120, 125, 140, 255),
        BuildingKind::Sawmill => Color::from_rgba(200, 130, 50, 255),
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
