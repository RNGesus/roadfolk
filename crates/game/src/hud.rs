//! Heads-up display: the top bar, the build palette, the stock panel, the inspector and the help line.

use macroquad::prelude::*;
use sim::{
    BuildState, BuildingKind, Category, Deposit, Job, NodeId, Object, RegionKind, Size, Task, Terrain, Ware, WorkerState,
    FLAG_CAPACITY, FOOD, GRAIN_RIPE, MINE_RADIUS, TICKS_PER_SECOND, TREE_MATURE,
};

use crate::{clock, draw_ware, Action, Game, Tool, BOTTOM_BAR, MIN_SCALE, TOP_BAR};

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
}

pub(crate) const PANEL: Color = Color::new(0.08, 0.07, 0.06, 0.88);
pub(crate) const TEXT: Color = rgb(240, 230, 210);
pub(crate) const DIM: Color = rgb(180, 170, 150);
pub(crate) const WARN: Color = rgb(250, 180, 110);
pub(crate) const BUTTON: Color = rgb(60, 54, 46);
pub(crate) const BUTTON_HOVER: Color = rgb(90, 80, 65);
pub(crate) const BUTTON_ON: Color = rgb(180, 140, 60);
pub(crate) const BUTTON_EDGE: Color = rgb(120, 105, 80);

/// Wares shown in the top bar; the stock panel (I) lists all of them.
const TOP_WARES: [Ware; 3] = [Ware::Plank, Ware::Stone, Ware::Tools];

/// Laid-out build palette.
pub(crate) struct Palette {
    pub rect: Rect,
    headers: Vec<(f32, Category)>,
    pub(crate) tiles: Vec<(Rect, BuildingKind)>,
    s: f32,
}

impl Game {
    // ------------------------------------------------------------- layout

    fn buttons(&self, s: f32) -> Vec<(Rect, &'static str, Action)> {
        let items = [
            ("Menu", Action::Menu),
            ("1 Flag", Action::Tool(Tool::Flag)),
            ("2 Road", Action::Tool(Tool::Road)),
            ("B Build", Action::Palette),
            ("I Stock", Action::Stock),
            (if self.walk.is_some() { "F Map" } else { "F Walk" }, Action::Walk),
            ("R Regions", Action::Regions),
            ("Demo economy", Action::Demo),
            ("-", Action::Slower),
            ("Pause", Action::Pause),
            ("+", Action::Faster),
        ];
        let mut x = 8.0 * s;
        let mut out = Vec::new();
        for (label, a) in items {
            if matches!(a, Action::Regions) && self.walk.is_some() {
                continue;
            }
            if matches!(a, Action::Tool(Tool::Flag) | Action::Walk | Action::Demo) {
                x += 12.0 * s;
            }
            let w = (text_width(label, 18.0 * s) + 18.0 * s).max(28.0 * s);
            out.push((Rect::new(x, 8.0 * s, w, 28.0 * s), label, a));
            x += w + 5.0 * s;
        }
        out
    }

    pub(crate) fn palette(&self) -> Palette {
        let lay = |s: f32| {
            let (cols, tw, th, gap, pad, head) = (5, 84.0 * s, 82.0 * s, 4.0 * s, 10.0 * s, 24.0 * s);
            let (x0, y0) = (8.0 * s, TOP_BAR * self.view.ui + 8.0 * s);
            let mut y = y0 + pad;
            let (mut headers, mut tiles) = (Vec::new(), Vec::new());
            for cat in Category::ALL {
                headers.push((y, cat));
                y += head;
                let kinds: Vec<_> = BuildingKind::placeable().filter(|k| k.spec().category == cat).collect();
                for (i, &k) in kinds.iter().enumerate() {
                    let (c, r) = ((i % cols) as f32, (i / cols) as f32);
                    tiles.push((Rect::new(x0 + pad + c * (tw + gap), y + r * (th + gap), tw, th), k));
                }
                y += kinds.len().div_ceil(cols) as f32 * (th + gap) + 4.0 * s;
            }
            let rect = Rect::new(x0, y0, 2.0 * pad + cols as f32 * tw + (cols - 1) as f32 * gap, y - y0 + pad - 4.0 * s);
            Palette { rect, headers, tiles, s }
        };
        let s = self.view.ui;
        let p = lay(s);
        let room = screen_height() - (TOP_BAR + BOTTOM_BAR) * s - 16.0 * s;
        if p.rect.h > room { lay(s * room / p.rect.h) } else { p }
    }

    fn stock_rect(&self) -> Rect {
        let s = self.view.ui;
        let (w, h) = (2.0 * 200.0 * s + 30.0 * s, 44.0 * s + Ware::COUNT.div_ceil(2) as f32 * 22.0 * s);
        Rect::new(screen_width() - w - 8.0 * s, TOP_BAR * s + 8.0 * s, w, h)
    }

    /// Is the mouse over the HUD (so map clicks and hover don't go through)?
    pub(crate) fn over_hud(&self, m: Vec2) -> bool {
        let s = self.view.ui;
        m.y < TOP_BAR * s
            || m.y > screen_height() - BOTTOM_BAR * s
            || (self.palette_open && self.palette().rect.contains(m))
            || (self.stock_open && self.stock_rect().contains(m))
    }

    /// The HUD control under the mouse.
    pub(crate) fn hud_hit(&self, m: Vec2) -> Option<Action> {
        if let Some((_, _, a)) = self.buttons(self.view.ui).into_iter().find(|(r, _, _)| r.contains(m)) {
            return Some(a);
        }
        if self.palette_open {
            return self.palette().tiles.into_iter().find(|(r, _)| r.contains(m)).map(|(_, k)| Action::Tool(Tool::Build(k)));
        }
        None
    }

    /// Right-hand side of the top bar: key wares in store and the clock, left to right.
    fn status_items(&self) -> Vec<(Option<Ware>, String)> {
        let stored = self.world.stored();
        let mut items: Vec<_> = TOP_WARES.iter().map(|&w| (Some(w), format!("{} {}", w.name(), stored[w]))).collect();
        let secs = self.world.tick / TICKS_PER_SECOND as u64;
        let speed = if self.paused { "paused".to_string() } else { format!("x{}", self.speed) };
        items.push((None, format!("{:02}:{:02}  {}", secs / 60, secs % 60, speed)));
        items
    }

    /// Width of the top bar's contents at HUD scale `s`.
    fn top_bar_width(&self, s: f32) -> f32 {
        let buttons = self.buttons(s).last().map_or(0.0, |(r, _, _)| r.right());
        let status: f32 = self.status_items().iter().map(|(_, t)| text_width(t, 18.0 * s) + 26.0 * s).sum();
        buttons + status + 24.0 * s
    }

    /// The requested scale, reduced so the top bar still fits the window (never above what was
    /// requested, and never below half size).
    pub(crate) fn fit_ui_scale(&self, requested: f32) -> f32 {
        let fit = screen_width() / self.top_bar_width(1.0);
        requested.min(fit).max(MIN_SCALE)
    }

    // ------------------------------------------------------------- drawing

    pub(crate) fn draw_region_labels(&self) {
        let s = self.view.ui;
        let inset = 8. * s;
        let area = Rect::new(
            inset,
            TOP_BAR * s + inset,
            screen_width() - 2. * inset,
            screen_height() - (TOP_BAR + BOTTOM_BAR) * s - 2. * inset,
        );
        let size = 22. * s;
        let mut occupied = Vec::with_capacity(self.regions.all().len() + 2);
        if self.palette_open {
            occupied.push(self.palette().rect);
        }
        if self.stock_open {
            occupied.push(self.stock_rect());
        }
        let gap = 7. * s;
        for region in self.regions.all() {
            let anchor = self.sp(region.anchor);
            // Leave room for the tall headquarters sprite above its ground anchor.
            let lift = if region.kind == RegionKind::Seat { gap + 70. * self.view.z() } else { gap };
            let label = vec2(text_width(&region.name, size) + 18. * s, 26. * s);
            if let Some(r) = place_region_label(anchor, label, area, lift, gap, &occupied) {
                draw_rectangle(r.x, r.y, r.w, r.h, PANEL);
                draw_rectangle(r.x, r.bottom() - s, r.w, s, BUTTON_EDGE);
                draw_text_px(&region.name, r.x + 9. * s, r.y + 18. * s, size, TEXT);
                occupied.push(r);
            }
        }
    }

    pub(crate) fn draw_ui(&self) {
        let (sw, sh) = (screen_width(), screen_height());
        let s = self.view.ui;
        let (top, bottom) = (TOP_BAR * s, BOTTOM_BAR * s);
        draw_rectangle(0.0, 0.0, sw, top, PANEL);
        draw_rectangle(0.0, sh - bottom, sw, bottom, PANEL);

        let mouse: Vec2 = mouse_position().into();
        let fs = 18.0 * s;
        for (r, label, a) in self.buttons(s) {
            let active = match a {
                Action::Tool(t) => t == self.tool,
                Action::Palette => self.palette_open || matches!(self.tool, Tool::Build(_)),
                Action::Stock => self.stock_open,
                Action::Regions => self.show_regions,
                Action::Pause => self.paused,
                _ => false,
            };
            button(r, label, fs, active, r.contains(mouse), s);
        }

        // Stock and clock (right side)
        let mut x = sw - 10.0 * s;
        for (i, (ware, label)) in self.status_items().iter().enumerate().rev() {
            x -= text_width(label, fs);
            draw_text_px(label, x, 27.0 * s, fs, TEXT);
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
        let line = match &self.msg {
            Some((m, until)) if clock::now() < *until => m.clone(),
            _ => self.help(),
        };
        let baseline = sh - bottom + 21.0 * s;
        draw_text_px(&line, 10.0 * s, baseline, fs, TEXT);
        let wd = &self.world;
        let donkeys = wd.carriers.iter().filter(|c| c.donkey).count();
        let stats = format!(
            "carriers {}  donkeys {}  goods on the road {}  game {}",
            wd.carriers.len() - donkeys,
            donkeys,
            wd.goods.len(),
            wd.animals.len()
        );
        let stats_w = text_width(&stats, 16.0 * s);
        if text_width(&line, fs) + stats_w + 40.0 * s < sw {
            draw_text_px(&stats, sw - stats_w - 10.0 * s, baseline - 1.0 * s, 16.0 * s, DIM);
        }

        let palette = self.palette_open.then(|| self.palette());
        if let Some(p) = &palette {
            self.draw_palette(p, mouse);
        }
        if self.stock_open {
            self.draw_stock();
        }

        // Inspector
        if let Some(info) = self.hover.and_then(|h| self.describe(h)) {
            let left = palette.as_ref().map_or(10.0 * s, |p| p.rect.right() + 10.0 * s);
            let lines: Vec<&str> = info.lines().collect();
            panel_text(&lines, vec2(left, sh - bottom - 10.0 * s), s, true);
        }
    }

    fn help(&self) -> String {
        match (self.tool, self.road_start) {
            (Tool::Inspect, _) if self.walk.is_some() => "WASD walk | Shift run | Right-drag or arrows to look | B build | 1 flag | 2 road | F map".into(),
            (Tool::Inspect, _) => {
                "1 flag, 2 road, B build, I stock, R regions | WASD / right-drag scroll | wheel zoom | Space pause | +/- speed | Esc menu".into()
            }
            (Tool::Flag, _) => "Click to place a flag. Flags on roads split them and add a carrier. Esc/right-click: cancel".into(),
            (Tool::Road, None) => "Click a flag to start a road".into(),
            (Tool::Road, Some(_)) => {
                "Click a flag (connects) or free spot (new flag, keep drawing). Esc/right-click: stop".into()
            }
            (Tool::Build(k), _) => {
                let where_ = match k.size() {
                    Size::Mine if self.walk.is_some() => "on a mountain",
                    Size::Mine => "on a mountain; the dots show what lies underneath",
                    Size::Large => "where there is room for a large building",
                    Size::Medium => "where there is room for a medium building",
                    Size::Small => "on a free spot",
                };
                format!("Place a {} {} (costs {}). Esc: cancel, B: pick another", k.name(), where_, cost_text(k))
            }
        }
    }

    fn draw_palette(&self, p: &Palette, mouse: Vec2) {
        let s = p.s;
        draw_rectangle(p.rect.x, p.rect.y, p.rect.w, p.rect.h, PANEL);
        for &(y, cat) in &p.headers {
            draw_text_px(cat.name(), p.rect.x + 10.0 * s, y + 16.0 * s, 17.0 * s, DIM);
        }
        let mut hovered = None;
        for &(r, k) in &p.tiles {
            let on = self.tool == Tool::Build(k);
            let hover = r.contains(mouse);
            if hover {
                hovered = Some((r, k));
            }
            draw_rectangle(r.x, r.y, r.w, r.h, if on { BUTTON_ON } else if hover { BUTTON_HOVER } else { BUTTON });
            draw_rectangle_lines(r.x, r.y, r.w, r.h, s.max(1.0), BUTTON_EDGE);
            self.art.get(k).draw_icon(Rect::new(r.x + 6.0 * s, r.y + 4.0 * s, r.w - 12.0 * s, r.h - 24.0 * s), WHITE);
            let name = k.name();
            let mut fs = 14.0 * s;
            while text_width(name, fs) > r.w - 6.0 * s && fs > 8.0 {
                fs -= 1.0;
            }
            draw_text_px(name, r.x + (r.w - text_width(name, fs)) / 2.0, r.bottom() - 6.0 * s, fs, TEXT);
        }
        if let Some((r, k)) = hovered {
            let lines = kind_info(k);
            let lines: Vec<&str> = lines.iter().map(|l| l.as_str()).collect();
            panel_text(&lines, vec2(p.rect.right() + 8.0 * s, r.y), s, false);
        }
    }

    fn draw_stock(&self) {
        let s = self.view.ui;
        let r = self.stock_rect();
        draw_rectangle(r.x, r.y, r.w, r.h, PANEL);
        draw_text_px("In store (made so far)", r.x + 12.0 * s, r.y + 24.0 * s, 17.0 * s, DIM);
        let stored = self.world.stored();
        let rows = Ware::COUNT.div_ceil(2);
        for (i, w) in Ware::ALL.into_iter().enumerate() {
            let (c, row) = ((i / rows) as f32, (i % rows) as f32);
            let x = r.x + 12.0 * s + c * 205.0 * s;
            let y = r.y + 44.0 * s + row * 22.0 * s;
            draw_ware(vec2(x + 6.0 * s, y + 9.0 * s), 2.0 * s, w);
            let fs = 16.0 * s;
            let col = if stored[w] > 0 { TEXT } else { DIM };
            draw_text_px(w.name(), x + 20.0 * s, y + 14.0 * s, fs, col);
            let n = stored[w].to_string();
            draw_text_px(&n, x + 135.0 * s - text_width(&n, fs), y + 14.0 * s, fs, col);
            let made = format!("({})", self.world.produced[w]);
            draw_text_px(&made, x + 142.0 * s, y + 14.0 * s, 14.0 * s, DIM);
        }
    }

    // ------------------------------------------------------------- inspector

    fn describe(&self, n: NodeId) -> Option<String> {
        let wd = &self.world;
        let m = &wd.map;
        let i = n as usize;
        match m.object[i] {
            Object::Building(b) => Some(self.describe_building(b as usize)),
            Object::Flag(f) => {
                let f = &wd.flags[f as usize];
                Some(format!("Flag\nGoods waiting: {}/{}\nRoads: {}", f.goods.len(), FLAG_CAPACITY, f.roads.len()))
            }
            Object::Tree { age } if age < TREE_MATURE => Some(format!("Young tree ({}% grown)", age * 100 / TREE_MATURE)),
            Object::Tree { .. } => Some("Tree".into()),
            Object::Rock { amount } => Some(format!("Rock ({amount} stones left)")),
            Object::Field { age } if age >= GRAIN_RIPE => Some("Grain field, ripe".into()),
            Object::Field { age } => Some(format!("Grain field ({}% grown)", age * 100 / GRAIN_RIPE)),
            Object::None => {
                let r = m.resource[i];
                match (m.terrain[i], r.kind) {
                    (Terrain::Mountain, Deposit::None) => Some("Mountain: nothing left to mine".into()),
                    (Terrain::Mountain, d) => Some(format!("Mountain: {} ({} loads)", deposit_name(d), r.amount)),
                    (Terrain::Water, Deposit::Fish) => Some(format!("Water: fish ({})", r.amount)),
                    _ => None,
                }
            }
        }
    }

    fn describe_building(&self, bi: usize) -> String {
        let wd = &self.world;
        let b = &wd.buildings[bi];
        let spec = b.spec();
        let mut s = spec.name.to_string();
        match b.state {
            BuildState::Construction { delivered, progress } => {
                s += &format!("\nUnder construction {}%", progress * 100 / b.kind.build_ticks());
                for (w, need) in b.kind.cost().items() {
                    s += &format!("\n{} {}/{}", w.name(), delivered[w], need);
                }
                if !wd.connected_to_hq(b.flag) {
                    s += "\nNot connected to a road!";
                }
            }
            BuildState::Active if b.kind.is_warehouse() => {
                s += &format!("\nStores {} wares", b.stock.total());
                let items: Vec<String> = b.stock.items().map(|(w, n)| format!("{} {n}", w.name())).collect();
                for chunk in items.chunks(4) {
                    s += &format!("\n{}", chunk.join(", "));
                }
            }
            BuildState::Active => {
                for slot in b.kind.inputs() {
                    let have: u32 = slot.wares.iter().map(|&w| b.stock[w]).sum();
                    let coming: u32 = slot.wares.iter().map(|&w| b.incoming[w]).sum();
                    let name = if slot.wares == FOOD { "Food".to_string() } else { names(slot.wares, " / ") };
                    s += &format!("\n{name} {have}/{}", slot.cap);
                    if coming > 0 {
                        s += &format!(" (+{coming} on the way)");
                    }
                }
                if let Job::Mine { deposit, .. } = spec.job {
                    s += &format!("\n{} left within {MINE_RADIUS}: {}", deposit_name(deposit), wd.deposit_left(b.node, deposit));
                }
                s += "\n";
                s += &self.activity(bi);
                if !b.output.is_empty() {
                    s += &format!("\nFinished goods waiting: {}", b.output.len());
                }
            }
        }
        s
    }

    /// What the building's worker is doing right now.
    fn activity(&self, bi: usize) -> String {
        let wd = &self.world;
        let b = &wd.buildings[bi];
        if !b.staffed {
            return "Waiting for a worker with tools".into();
        }
        let paused = wd.saturated(b.kind);
        match b.spec().job {
            Job::Warehouse => String::new(),
            Job::Produce { .. } | Job::Mine { .. } => {
                if b.work_timer > 0 {
                    "Working...".into()
                } else if b.exhausted {
                    "Nothing left to dig here!".into()
                } else if paused {
                    "Paused: enough in store".into()
                } else if !b.inputs_ready() {
                    let missing: Vec<&str> = b
                        .kind
                        .inputs()
                        .iter()
                        .filter(|slot| slot.wares.iter().all(|&w| b.stock[w] == 0))
                        .map(|slot| if slot.wares == FOOD { "food" } else { slot.wares[0].name() })
                        .collect();
                    format!("Waiting for {}", missing.join(" and ").to_lowercase())
                } else {
                    "Waiting to send goods out".into()
                }
            }
            Job::Field { task, .. } => {
                let Some(w) = b.worker else { return String::new() };
                match wd.workers[w as usize].state {
                    WorkerState::Inside if paused => "Paused: enough in store".into(),
                    WorkerState::Inside => "Resting".into(),
                    WorkerState::GoingOut => "Heading out".into(),
                    WorkerState::Returning => "Coming home".into(),
                    WorkerState::Working => match task {
                        Task::CutTree => "Felling a tree",
                        Task::PlantTree => "Planting a sapling",
                        Task::Quarry => "Cutting stone",
                        Task::Fish => "Fishing",
                        Task::Hunt => "Hunting",
                        Task::Farm => "Working the fields",
                    }
                    .into(),
                }
            }
        }
    }
}

/// Build palette tooltip: size, cost, inputs, outputs and what the worker does.
fn kind_info(k: BuildingKind) -> Vec<String> {
    let spec = k.spec();
    let size = match spec.size {
        Size::Small => "small",
        Size::Medium => "medium",
        Size::Large => "large",
        Size::Mine => "mine",
    };
    let mut out = vec![format!("{} ({size})", spec.name), format!("Build: {}", cost_text(k))];
    // What one cycle makes: "bread", "sword or shield", "sapling".
    let per = match k.outputs() {
        [] if k == BuildingKind::Forester => "sapling".to_owned(),
        [] => String::new(),
        outs => outs.iter().map(|w| w.unit()).collect::<Vec<_>>().join(" or "),
    };
    let inputs: Vec<String> = k
        .inputs()
        .iter()
        .map(|slot| {
            if slot.wares == FOOD {
                "1 food (fish, meat or bread)".to_owned()
            } else {
                format!("1 {}", slot.wares.iter().map(|w| w.unit()).collect::<Vec<_>>().join(" or "))
            }
        })
        .collect();
    if !k.outputs().is_empty() {
        out.push(format!("Makes {}", names(k.outputs(), " and ").to_lowercase()));
    }
    if !inputs.is_empty() {
        out.push(format!("Uses {} per {per}", inputs.join(" + ")));
    }
    if let Some(f) = time_factor(k) {
        out.push(format!("Time per {per}: {f}  (sawmill plank = 1x)"));
    }
    match spec.job {
        Job::Field { task, radius, .. } => out.push(match task {
            Task::CutTree => format!("Fells grown trees within {radius} steps"),
            Task::PlantTree => format!("Plants saplings within {radius} steps"),
            Task::Quarry => format!("Cuts stone from rocks within {radius} steps"),
            Task::Fish => format!("Fishes from shores within {radius} steps"),
            Task::Hunt => format!("Hunts game within {radius} steps"),
            Task::Farm => format!("Sows and reaps fields within {radius} steps; 5+ free spots keep it busy"),
        }),
        Job::Mine { deposit, .. } => {
            out.push(format!("Digs {} within {MINE_RADIUS} steps", deposit_name(deposit).to_lowercase()))
        }
        Job::Warehouse if k == BuildingKind::Storehouse => out.push("Stores wares closer to where they are needed".into()),
        _ => {}
    }
    if k == BuildingKind::DonkeyBreeder {
        out.push("Donkeys help carriers on busy roads".into());
    }
    if spec.tool {
        out.push("The worker needs a tool".into());
    }
    out
}

/// Production time relative to a sawmill plank, rounded to a coarse step (0.5x, 1x, 1.5x, 2x, 3x...).
fn time_factor(k: BuildingKind) -> Option<String> {
    const STEPS: [f32; 10] = [0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0];
    let base = BuildingKind::Sawmill.cycle_ticks()? as f32;
    let r = k.cycle_ticks()? as f32 / base;
    let step = STEPS.iter().copied().min_by(|a, b| (a / r).ln().abs().total_cmp(&(b / r).ln().abs()))?;
    Some(format!("{step}x"))
}

fn cost_text(k: BuildingKind) -> String {
    let parts: Vec<String> = k.cost().items().map(|(w, n)| format!("{n} {}", w.name().to_lowercase())).collect();
    if parts.is_empty() { "nothing".into() } else { parts.join(", ") }
}

fn names(wares: &[Ware], sep: &str) -> String {
    wares.iter().map(|w| w.name()).collect::<Vec<_>>().join(sep)
}

fn deposit_name(d: Deposit) -> &'static str {
    match d {
        Deposit::None => "Nothing",
        Deposit::Fish => "Fish",
        Deposit::Coal => "Coal",
        Deposit::Iron => "Iron ore",
        Deposit::Gold => "Gold",
        Deposit::Granite => "Granite",
    }
}

pub(crate) fn button(r: Rect, label: &str, fs: f32, active: bool, hover: bool, s: f32) {
    let bg = if active {
        BUTTON_ON
    } else if hover {
        BUTTON_HOVER
    } else {
        BUTTON
    };
    draw_rectangle(r.x, r.y, r.w, r.h, bg);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, s.max(1.0), BUTTON_EDGE);
    draw_text_px(label, r.x + (r.w - text_width(label, fs)) / 2.0, r.y + 19.0 * s, fs, TEXT);
}

/// Keep a label near its on-screen anchor without covering another label or panel.
fn place_region_label(anchor: Vec2, size: Vec2, area: Rect, lift: f32, gap: f32, occupied: &[Rect]) -> Option<Rect> {
    if !area.contains(anchor) || size.x > area.w {
        return None;
    }
    let x = (anchor.x - size.x * 0.5).clamp(area.x, area.right() - size.x);
    [anchor.y - lift - size.y, anchor.y + gap]
        .into_iter()
        .map(|y| Rect::new(x, y, size.x, size.y))
        .find(|r| r.y >= area.y && r.bottom() <= area.bottom() && !occupied.iter().any(|o| o.overlaps(r)))
}

/// A panel of text lines, anchored at its bottom-left (`from_bottom`) or top-left corner.
fn panel_text(lines: &[&str], at: Vec2, s: f32, from_bottom: bool) {
    let fs = 17.0 * s;
    let lh = 20.0 * s;
    let w = lines.iter().map(|l| text_width(l, fs)).fold(0.0, f32::max) + 20.0 * s;
    let h = lines.len() as f32 * lh + 12.0 * s;
    let y = if from_bottom { at.y - h } else { at.y.min(screen_height() - BOTTOM_BAR * s - h - 8.0 * s) };
    draw_rectangle(at.x, y, w, h, PANEL);
    for (i, l) in lines.iter().enumerate() {
        let warn = l.starts_with("Not connected") || l.starts_with("Nothing left") || l.starts_with("Waiting for a worker");
        draw_text_px(l, at.x + 10.0 * s, y + 22.0 * s + i as f32 * lh, fs, if warn { WARN } else { TEXT });
    }
}

/// Text is rasterised at an integer pixel size; keep measuring and drawing consistent.
pub(crate) fn text_width(t: &str, size: f32) -> f32 {
    measure_text(t, None, size.round().max(1.0) as u16, 1.0).width
}

pub(crate) fn draw_text_px(t: &str, x: f32, y: f32, size: f32, c: Color) {
    draw_text(t, x.round(), y.round(), size.round().max(1.0), c);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_label_stays_near_its_anchor_without_clipping_or_overlap() {
        let area = Rect::new(0., 40., 100., 80.);
        let size = vec2(30., 20.);
        let at = vec2(98., 72.);
        let above = Rect::new(70., 45., 30., 20.);
        let below = Rect::new(70., 79., 30., 20.);
        assert_eq!(place_region_label(at, size, area, 7., 7., &[]), Some(above));
        assert_eq!(place_region_label(at, size, area, 7., 7., &[above]), Some(below));
        assert_eq!(place_region_label(at, size, area, 7., 7., &[above, below]), None);

        let near_top = vec2(25., 45.);
        assert_eq!(place_region_label(near_top, size, area, 7., 7., &[]), Some(Rect::new(10., 52., 30., 20.)));
        assert_eq!(place_region_label(vec2(-1., 72.), size, area, 7., 7., &[]), None);
    }

    #[test]
    fn every_producer_shows_a_time() {
        for k in BuildingKind::placeable() {
            let info = kind_info(k);
            println!("{}\n", info.join("\n  "));
            if k != BuildingKind::Storehouse {
                assert!(info.iter().any(|l| l.starts_with("Time per ")), "{}", k.name());
            }
        }
    }
}
