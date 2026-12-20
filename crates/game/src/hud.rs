//! Heads-up display: the top bar, the build palette, the stock panel, the inspector and the help line.

use macroquad::prelude::*;
use sim::{
    BuildState, BuildingKind, Category, Deposit, DigTier, FLAG_CAPACITY, FOOD, GRAIN_RIPE,
    IssueKind, IssueSeverity, Job, MAX_STOCK_TARGET, MINE_RADIUS, NodeId, Object, RegionKind, Size,
    SupplyIssue, TICKS_PER_SECOND, TREE_MATURE, Task, Terrain, Ware, WorkerState,
    metrics::slot_ware_label,
};

use crate::{Action, BOTTOM_BAR, Game, MIN_SCALE, TOP_BAR, Tool, clock, digs, draw_ware};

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

const STOCK_COLUMN: f32 = 344.0;
/// Text sizes in the dig site panel: its title and its other lines.
const SITE_TITLE: f32 = 18.0;
const SITE_TEXT: f32 = 16.0;
const STOCK_ROWS: usize = Ware::COUNT.div_ceil(2);

/// One ware's line in the stock panel: where it starts and its controls.
pub(crate) struct StockRow {
    pub ware: Ware,
    pub pos: Vec2,
    /// The stock target's - and + buttons.
    pub less: Rect,
    pub more: Rect,
    /// The Keep all toggle.
    pub keep: Rect,
}

/// The stock target a click on - (`up` false) or + sets, from `current`: steps of 1, or of 10
/// with Shift (`big`), within 0 and [`MAX_STOCK_TARGET`]. `None` while Keep all is on (`current`
/// above the maximum) or when the target is already at that end.
pub(crate) fn stepped_target(current: u32, up: bool, big: bool) -> Option<u32> {
    if current > MAX_STOCK_TARGET {
        return None;
    }
    let step = if big { 10 } else { 1 };
    let next = if up {
        (current + step).min(MAX_STOCK_TARGET)
    } else {
        current.saturating_sub(step)
    };
    (next != current).then_some(next)
}

/// Laid-out build palette.
pub(crate) struct Palette {
    pub rect: Rect,
    headers: Vec<(f32, Category)>,
    pub(crate) tiles: Vec<(Rect, BuildingKind)>,
    s: f32,
}

struct OfficePanel {
    rect: Rect,
    close: Rect,
    prev: Option<Rect>,
    next: Option<Rect>,
    page: usize,
    pages: usize,
    rows: Vec<(Rect, NodeId, IssueSeverity, String, String)>,
    metrics_line: String,
    bottleneck_line: String,
    disconnected_self: bool,
    total_issues: usize,
    start_idx: usize,
    s: f32,
}

/// Laid-out panel of the selected dig site (`Game::site_open`).
pub(crate) struct SitePanel {
    pub rect: Rect,
    close: Rect,
    /// The button that posts the next tier, while it can be posted.
    pub(crate) post: Option<Rect>,
    site: u32,
    lines: Vec<String>,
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
            (
                if self.walk.is_some() {
                    "F Map"
                } else {
                    "F Walk"
                },
                Action::Walk,
            ),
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
        // Only offer digs when a discovered ruin has space for one.
        let dig = digs::site_wanted(&self.world).then_some(BuildingKind::DigSite);
        let lay = |s: f32| {
            let (cols, tw, th, gap, pad, head) =
                (5, 84.0 * s, 82.0 * s, 4.0 * s, 10.0 * s, 24.0 * s);
            let (x0, y0) = (8.0 * s, TOP_BAR * self.view.ui + 8.0 * s);
            let mut y = y0 + pad;
            let (mut headers, mut tiles) = (Vec::new(), Vec::new());
            for cat in Category::ALL {
                headers.push((y, cat));
                y += head;
                let kinds: Vec<_> = BuildingKind::placeable()
                    .chain(dig)
                    .filter(|k| k.spec().category == cat)
                    .collect();
                for (i, &k) in kinds.iter().enumerate() {
                    let (c, r) = ((i % cols) as f32, (i / cols) as f32);
                    tiles.push((
                        Rect::new(x0 + pad + c * (tw + gap), y + r * (th + gap), tw, th),
                        k,
                    ));
                }
                y += kinds.len().div_ceil(cols) as f32 * (th + gap) + 4.0 * s;
            }
            let rect = Rect::new(
                x0,
                y0,
                2.0 * pad + cols as f32 * tw + (cols - 1) as f32 * gap,
                y - y0 + pad - 4.0 * s,
            );
            Palette {
                rect,
                headers,
                tiles,
                s,
            }
        };
        let s = self.view.ui;
        let p = lay(s);
        let room = screen_height() - (TOP_BAR + BOTTOM_BAR) * s - 16.0 * s;
        if p.rect.h > room {
            lay(s * room / p.rect.h)
        } else {
            p
        }
    }

    fn stock_rect(&self) -> Rect {
        let s = self.view.ui;
        let (w, h) = (
            2.0 * STOCK_COLUMN * s,
            (48.0 + STOCK_ROWS as f32 * 24.0) * s,
        );
        Rect::new(screen_width() - w - 8.0 * s, TOP_BAR * s + 8.0 * s, w, h)
    }

    /// Row origins and controls, shared by drawing, input and the browser observer.
    pub(crate) fn stock_rows(&self) -> impl Iterator<Item = StockRow> + use<> {
        let s = self.view.ui;
        let r = self.stock_rect();
        Ware::ALL.into_iter().enumerate().map(move |(i, ware)| {
            let x = r.x + (12.0 + (i / STOCK_ROWS) as f32 * STOCK_COLUMN) * s;
            let y = r.y + (38.0 + (i % STOCK_ROWS) as f32 * 24.0) * s;
            let at = |dx: f32, w: f32| Rect::new(x + dx * s, y, w * s, 20.0 * s);
            StockRow {
                ware,
                pos: vec2(x, y),
                less: at(190.0, 20.0),
                more: at(240.0, 20.0),
                keep: at(270.0, 52.0),
            }
        })
    }

    /// The stock target a click on `ware`'s - or + would set, if that button is live.
    pub(crate) fn stock_step(&self, ware: Ware, up: bool, big: bool) -> Option<u32> {
        (!ware.always_kept())
            .then(|| stepped_target(self.world.stock_target[ware], up, big))
            .flatten()
    }

    fn ensure_office_cache(&self) {
        let tick = self.world.tick;
        let stale = self
            .office_cache
            .borrow()
            .as_ref()
            .is_none_or(|(t, ..)| *t != tick);
        if stale {
            let (sum, issues) = self.metrics.overview(&self.world);
            *self.office_cache.borrow_mut() = Some((tick, sum, issues));
        }
    }

    pub(crate) fn over_office(&self, m: Vec2) -> bool {
        self.office_panel().is_some_and(|p| p.rect.contains(m))
    }

    pub(crate) fn office_pages(&self) -> usize {
        self.office_panel().map_or(1, |p| p.pages)
    }

    fn pin_banner(&self) -> Option<(Rect, Rect, String, f32)> {
        let node = self.pinned_node?;
        let s = self.view.ui;
        let (x, y) = self.world.map.xy(node);
        let label = match self.world.map.object[node as usize] {
            Object::Building(bi) => format!(
                "{} ({x},{y})",
                self.world.buildings[bi as usize].spec().name
            ),
            Object::Flag(fi) => self.flag_label(fi),
            _ => format!("({x},{y})"),
        };
        let raw = if let Some(walk) = &self.walk {
            let (steps, dir) = walk.bearing_to(&self.world.map, node);
            if steps == 0 {
                format!("Pinned: {label} — here")
            } else {
                format!("Pinned: {label} — ~{steps} steps away ({dir})")
            }
        } else {
            format!("Pinned: {label}")
        };
        let fs = 16.0 * s;
        let clear_w = text_width("Clear", fs) + 16.0 * s;
        let max_w = (screen_width() - 20.0 * s).max(clear_w + 48.0 * s);
        let text_max = (max_w - clear_w - 28.0 * s).max(20.0 * s);
        let (text, text_fs) = fit_line(&raw, text_max, fs);
        let w = (text_width(&text, text_fs) + clear_w + 28.0 * s).min(max_w);
        let h = 30.0 * s;
        let rect = Rect::new((screen_width() - w) * 0.5, TOP_BAR * s + 8.0 * s, w, h);
        let clear = Rect::new(
            rect.right() - clear_w - 5.0 * s,
            rect.y + 3.0 * s,
            clear_w,
            h - 6.0 * s,
        );
        Some((rect, clear, text, text_fs))
    }

    fn ruin_name(&self, ruin: NodeId) -> &str {
        self.world
            .ruins
            .at(ruin)
            .map_or("a ruin", |r| r.name.as_str())
    }

    /// The selected dig site's panel: what `describe_building` says about it, and a button to
    /// post the next dig once it can be.
    pub(crate) fn site_panel(&self) -> Option<SitePanel> {
        let site = self.site_open?;
        let b = self.world.buildings.get(site as usize)?;
        let dig = b.dig?;
        let s = self.view.ui;
        let lines: Vec<String> = self
            .describe_building(site as usize)
            .lines()
            .map(str::to_owned)
            .collect();
        let next = (b.is_active() && self.world.can_post_dig(dig.ruin, dig.tier + 1).is_ok())
            .then(|| DigTier::of(dig.tier + 1));
        let close_w = text_width("Close", 15.0 * s) + 24.0 * s;
        let text_w = lines
            .iter()
            .enumerate()
            .map(|(i, l)| match i {
                0 => text_width(l, SITE_TITLE * s) + close_w + 12.0 * s,
                _ => text_width(l, SITE_TEXT * s),
            })
            .fold(0.0, f32::max);
        let label = next.map(|t| format!("Post {}", t.name));
        let post_w = label
            .as_ref()
            .map_or(0.0, |l| text_width(l, 16.0 * s) + 32.0 * s);
        let w = (text_w.max(post_w) + 24.0 * s)
            .max(280.0 * s)
            .min(screen_width() - 16.0 * s);
        let h =
            14.0 * s + lines.len() as f32 * 22.0 * s + if next.is_some() { 40.0 * s } else { 0.0 };
        let rect = Rect::new(screen_width() - w - 8.0 * s, TOP_BAR * s + 8.0 * s, w, h);
        let close = Rect::new(
            rect.right() - close_w - 6.0 * s,
            rect.y + 6.0 * s,
            close_w,
            26.0 * s,
        );
        let post = next.map(|_| {
            Rect::new(
                rect.x + 12.0 * s,
                rect.bottom() - 38.0 * s,
                post_w,
                28.0 * s,
            )
        });
        let lines = lines.into_iter().chain(label).collect();
        Some(SitePanel {
            rect,
            close,
            post,
            site,
            lines,
            s,
        })
    }

    fn office_panel(&self) -> Option<OfficePanel> {
        let bi = self.office_open? as usize;
        let b = self.world.buildings.get(bi)?;
        if b.kind != BuildingKind::WorksOffice || !b.is_active() {
            return None;
        }
        self.ensure_office_cache();
        let cache = self.office_cache.borrow();
        let (_, sum, issues) = cache.as_ref()?;

        let s = self.view.ui;
        let sw = screen_width();
        let sh = screen_height();
        let max_w = (sw - 24.0 * s).max(260.0);
        let w = (640.0 * s).min(max_w);
        let max_h = (sh - (TOP_BAR + BOTTOM_BAR) * s - 28.0 * s).max(200.0);
        let metrics_line = format!(
            "Transit: avg {:.1}s (p95 {:.1}s, {:.1}x)  |  Flag wait: avg {:.1}s (max {:.0}s)  |  Blocked: {:.0}s",
            sum.avg_transit_secs,
            sum.p95_transit_secs,
            sum.avg_delay_ratio,
            sum.avg_flag_dwell_secs,
            sum.max_flag_dwell_secs,
            sum.blocked_carrier_secs,
        );
        let bottleneck_line = format!(
            "In flight: {}  |  Delivered: {}  |  Issues: {} disconnected, {} delayed, {} stock-starved",
            sum.in_flight_goods,
            sum.completed_deliveries,
            sum.disconnected_sites,
            sum.delayed_sites,
            sum.stock_starved_sites,
        );
        let total_issues = issues.len();
        let header_h = 92.0 * s;
        let row_h = 42.0 * s;
        let row_gap = 6.0 * s;
        let footer_h = 34.0 * s;
        let page_size =
            (((max_h - header_h - footer_h) / (row_h + row_gap)).floor() as usize).max(1);
        let pages = total_issues.div_ceil(page_size).max(1);
        let page = self.office_page.min(pages - 1);
        let start_idx = page * page_size;
        let slice = &issues[start_idx..total_issues.min(start_idx + page_size)];
        let shown = slice.len();
        let body_h = if shown == 0 {
            44.0 * s
        } else {
            shown as f32 * (row_h + row_gap)
        };
        let h = (header_h + body_h + footer_h).min(max_h);
        let rect = Rect::new(
            (sw - w) * 0.5,
            TOP_BAR * s + ((sh - (TOP_BAR + BOTTOM_BAR) * s - h) * 0.5).max(8.0 * s),
            w,
            h,
        );
        let close_w = 64.0 * s;
        let close = Rect::new(
            rect.right() - close_w - 10.0 * s,
            rect.y + 8.0 * s,
            close_w,
            26.0 * s,
        );

        let nav_w = 56.0 * s;
        let nav_h = 22.0 * s;
        let nav_y = rect.bottom() - nav_h - 6.0 * s;
        let next =
            (pages > 1).then(|| Rect::new(rect.right() - nav_w - 10.0 * s, nav_y, nav_w, nav_h));
        let prev = (pages > 1)
            .then(|| Rect::new(rect.right() - nav_w * 2.0 - 16.0 * s, nav_y, nav_w, nav_h));

        let mut rows = Vec::with_capacity(shown);
        let mut y = rect.y + header_h;
        for issue in slice {
            let (title, detail) = self.format_office_issue(issue);
            let r = Rect::new(rect.x + 12.0 * s, y, rect.w - 24.0 * s, row_h);
            rows.push((r, issue.target_node, issue.severity, title, detail));
            y += row_h + row_gap;
        }
        Some(OfficePanel {
            rect,
            close,
            prev,
            next,
            page,
            pages,
            rows,
            metrics_line,
            bottleneck_line,
            disconnected_self: !self.world.connected_to_hq(b.flag),
            total_issues,
            start_idx,
            s,
        })
    }

    fn format_office_issue(&self, issue: &sim::SettlementIssue) -> (String, String) {
        let tps = TICKS_PER_SECOND as u64;
        match issue.kind {
            IssueKind::DisconnectedSite { building } => {
                let b = &self.world.buildings[building as usize];
                let (x, y) = self.world.map.xy(b.node);
                (
                    format!("DISCONNECTED  {} ({x},{y})", b.spec().name),
                    "Site flag is not connected to any storehouse — click to pin its flag".into(),
                )
            }
            IssueKind::DelayedDelivery {
                building,
                ware,
                is_food_group,
                here,
                incoming,
                missing,
                flag,
                dwell_ticks,
                flag_full,
                carrier_blocked,
            } => {
                let b = &self.world.buildings[building as usize];
                let (x, y) = self.world.map.xy(b.node);
                let secs = (dwell_ticks / tps).max(1);
                let tag = if carrier_blocked {
                    " (carrier blocked)"
                } else if flag_full {
                    " (full)"
                } else {
                    ""
                };
                let label = if is_food_group && incoming == 0 {
                    slot_ware_label(FOOD, ware)
                } else {
                    ware.name()
                };
                (
                    format!("DELAYED  {} ({x},{y}) — {label}", b.spec().name),
                    format!(
                        "{here} here, {incoming} in, {missing} missing · waiting {secs}s at {}{tag}",
                        self.flag_label(flag)
                    ),
                )
            }
            IssueKind::CongestedFlag {
                flag,
                occupancy,
                oldest_dwell_ticks,
                blocked_carriers,
                state,
            } => {
                let secs = (oldest_dwell_ticks / tps).max(1);
                let blocked = if blocked_carriers > 0 {
                    format!(" · {blocked_carriers} carrier(s) blocked")
                } else {
                    String::new()
                };
                (
                    format!("BOTTLENECK  {}", self.flag_label(flag)),
                    format!(
                        "Goods {occupancy}/{FLAG_CAPACITY} · oldest {secs}s ({}){blocked}",
                        state.label()
                    ),
                )
            }
            IssueKind::StockShortage {
                building,
                ware,
                is_food_group,
                here,
                incoming,
                missing,
                waiting_ticks,
            } => {
                let b = &self.world.buildings[building as usize];
                let (x, y) = self.world.map.xy(b.node);
                let secs = waiting_ticks / tps;
                let label = if is_food_group {
                    slot_ware_label(FOOD, ware)
                } else {
                    ware.name()
                };
                (
                    format!("NO STOCK  {} ({x},{y}) — {label}", b.spec().name),
                    format!(
                        "{here} here, {incoming} in, {missing} missing · none in storehouse (waiting {secs}s)"
                    ),
                )
            }
        }
    }

    fn draw_office(&self, p: &OfficePanel, mouse: Vec2) {
        let s = p.s;
        draw_rectangle(p.rect.x, p.rect.y, p.rect.w, p.rect.h, PANEL);
        draw_rectangle_lines(
            p.rect.x,
            p.rect.y,
            p.rect.w,
            p.rect.h,
            (1.5 * s).max(1.0),
            BUTTON_EDGE,
        );

        let raw_title = if p.disconnected_self {
            "Works office — Overview (office flag unconnected)"
        } else {
            "Works office — Settlement issue overview"
        };
        let title_max = (p.close.x - p.rect.x - 20.0 * s).max(40.0 * s);
        let (title, tfs) = fit_line(raw_title, title_max, 20.0 * s);
        draw_text_px(&title, p.rect.x + 12.0 * s, p.rect.y + 26.0 * s, tfs, TEXT);
        button(
            p.close,
            "Close",
            15.0 * s,
            false,
            p.close.contains(mouse),
            s,
        );

        let line_max = (p.rect.w - 24.0 * s).max(40.0 * s);
        let (mline, mfs) = fit_line(&p.metrics_line, line_max, 14.5 * s);
        let (bline, bfs) = fit_line(&p.bottleneck_line, line_max, 14.5 * s);
        draw_text_px(&mline, p.rect.x + 12.0 * s, p.rect.y + 52.0 * s, mfs, DIM);
        draw_text_px(&bline, p.rect.x + 12.0 * s, p.rect.y + 72.0 * s, bfs, DIM);
        draw_line(
            p.rect.x + 10.0 * s,
            p.rect.y + 82.0 * s,
            p.rect.right() - 10.0 * s,
            p.rect.y + 82.0 * s,
            1.0,
            BUTTON_EDGE,
        );

        if p.rows.is_empty() {
            let (empty, efs) = fit_line(
                "All sites are supplied and roads are flowing cleanly.",
                line_max,
                16.0 * s,
            );
            draw_text_px(&empty, p.rect.x + 14.0 * s, p.rect.y + 114.0 * s, efs, TEXT);
        } else {
            for (r, _, sev, head, detail) in &p.rows {
                let hover = r.contains(mouse);
                let bg = if hover {
                    BUTTON_HOVER
                } else {
                    Color::new(0.14, 0.12, 0.10, 0.92)
                };
                draw_rectangle(r.x, r.y, r.w, r.h, bg);
                draw_rectangle_lines(
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    s.max(1.0),
                    if hover { BUTTON_ON } else { BUTTON_EDGE },
                );
                let col = if *sev == IssueSeverity::High {
                    WARN
                } else {
                    TEXT
                };
                let row_max = (r.w - 20.0 * s).max(40.0 * s);
                let (h_txt, hfs) = fit_line(head, row_max, 15.5 * s);
                let (d_txt, dfs) = fit_line(detail, row_max, 13.5 * s);
                draw_text_px(&h_txt, r.x + 10.0 * s, r.y + 17.0 * s, hfs, col);
                draw_text_px(&d_txt, r.x + 10.0 * s, r.y + 34.0 * s, dfs, DIM);
            }
        }

        let action_hint = if self.walk.is_some() {
            "Click an issue to pin it (Esc closes)"
        } else {
            "Click an issue to pin & jump to it (Esc closes)"
        };
        let raw_foot = if p.pages > 1 {
            format!(
                "{}–{} of {} (page {}/{}) · {action_hint}",
                p.start_idx + 1,
                p.start_idx + p.rows.len(),
                p.total_issues,
                p.page + 1,
                p.pages
            )
        } else {
            action_hint.to_owned()
        };
        let foot_max = p.prev.map_or(line_max, |prev_r| {
            (prev_r.x - p.rect.x - 20.0 * s).max(40.0 * s)
        });
        let (foot, ffs) = fit_line(&raw_foot, foot_max, 13.5 * s);
        draw_text_px(
            &foot,
            p.rect.x + 12.0 * s,
            p.rect.bottom() - 11.0 * s,
            ffs,
            DIM,
        );
        if let Some(r) = p.prev {
            button(
                r,
                "< Prev",
                13.5 * s,
                false,
                p.page > 0 && r.contains(mouse),
                s,
            );
        }
        if let Some(r) = p.next {
            button(
                r,
                "Next >",
                13.5 * s,
                false,
                p.page + 1 < p.pages && r.contains(mouse),
                s,
            );
        }
    }

    /// Is the mouse over the HUD (so map clicks and hover don't go through)?
    pub(crate) fn over_hud(&self, m: Vec2) -> bool {
        let s = self.view.ui;
        m.y < TOP_BAR * s
            || m.y > screen_height() - BOTTOM_BAR * s
            || (self.palette_open && self.palette().rect.contains(m))
            || (self.stock_open && self.stock_rect().contains(m))
            || self.office_panel().is_some_and(|p| p.rect.contains(m))
            || self.site_panel().is_some_and(|p| p.rect.contains(m))
            || self.pin_banner().is_some_and(|(r, ..)| r.contains(m))
    }

    /// The HUD control under the mouse.
    pub(crate) fn hud_hit(&self, m: Vec2) -> Option<Action> {
        if let Some((_, _, a)) = self
            .buttons(self.view.ui)
            .into_iter()
            .find(|(r, _, _)| r.contains(m))
        {
            return Some(a);
        }
        if let Some(p) = self.office_panel() {
            if p.close.contains(m) {
                return Some(Action::CloseOffice);
            }
            if p.prev.is_some_and(|r| r.contains(m)) && p.page > 0 {
                return Some(Action::OfficePrev);
            }
            if p.next.is_some_and(|r| r.contains(m)) && p.page + 1 < p.pages {
                return Some(Action::OfficeNext);
            }
            if let Some((_, node, _, _, _)) = p.rows.into_iter().find(|(r, ..)| r.contains(m)) {
                return Some(Action::PinIssue(node));
            }
            if p.rect.contains(m) {
                return None;
            }
        }
        if let Some(p) = self.site_panel() {
            if p.close.contains(m) {
                return Some(Action::CloseSite);
            }
            if p.post.is_some_and(|r| r.contains(m)) {
                return Some(Action::PostDig(p.site));
            }
            if p.rect.contains(m) {
                return None;
            }
        }
        if let Some((rect, clear, _, _)) = self.pin_banner() {
            if clear.contains(m) {
                return Some(Action::ClearPin);
            }
            if rect.contains(m) {
                return None;
            }
        }
        if self.stock_open && self.stock_rect().contains(m) {
            let row = self.stock_rows().find(|r| {
                !r.ware.always_kept() && [r.less, r.more, r.keep].iter().any(|c| c.contains(m))
            })?;
            return if row.keep.contains(m) {
                Some(Action::KeepAll(row.ware))
            } else {
                let up = row.more.contains(m);
                self.stock_step(row.ware, up, false)
                    .map(|_| Action::StockTarget { ware: row.ware, up })
            };
        }
        if self.palette_open {
            return self
                .palette()
                .tiles
                .into_iter()
                .find(|(r, _)| r.contains(m))
                .map(|(_, k)| Action::Tool(Tool::Build(k)));
        }
        None
    }

    /// Right-hand side of the top bar: key wares in store and the clock, left to right.
    fn status_items(&self) -> Vec<(Option<Ware>, String)> {
        let stored = self.world.stored();
        let mut items: Vec<_> = TOP_WARES
            .iter()
            .map(|&w| (Some(w), format!("{} {}", w.name(), stored[w])))
            .collect();
        let secs = self.world.tick / TICKS_PER_SECOND as u64;
        let speed = if self.paused {
            "paused".to_string()
        } else {
            format!("x{}", self.speed)
        };
        items.push((
            None,
            format!("{:02}:{:02}  {}", secs / 60, secs % 60, speed),
        ));
        items
    }

    /// Width of the top bar's contents at HUD scale `s`.
    fn top_bar_width(&self, s: f32) -> f32 {
        let buttons = self.buttons(s).last().map_or(0.0, |(r, _, _)| r.right());
        let status: f32 = self
            .status_items()
            .iter()
            .map(|(_, t)| text_width(t, 18.0 * s) + 26.0 * s)
            .sum();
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
            let lift = if region.kind == RegionKind::Seat {
                gap + 70. * self.view.z()
            } else {
                gap
            };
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
            draw_text_px(
                &stats,
                sw - stats_w - 10.0 * s,
                baseline - 1.0 * s,
                16.0 * s,
                DIM,
            );
        }

        let palette = self.palette_open.then(|| self.palette());
        if let Some(p) = &palette {
            self.draw_palette(p, mouse);
        }
        if self.stock_open {
            self.draw_stock(mouse);
        }
        if let Some((rect, clear, text, text_fs)) = self.pin_banner() {
            draw_rectangle(rect.x, rect.y, rect.w, rect.h, PANEL);
            draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, s.max(1.0), BUTTON_ON);
            draw_text_px(&text, rect.x + 10.0 * s, rect.y + 20.0 * s, text_fs, WARN);
            button(clear, "Clear", 14.0 * s, false, clear.contains(mouse), s);
        }
        if let Some(p) = self.office_panel() {
            self.draw_office(&p, mouse);
        }
        if let Some(p) = self.site_panel() {
            draw_site(&p, mouse);
        }

        // Inspector
        if self.office_open.is_none()
            && let Some(info) = self.hover.and_then(|h| self.describe(h))
        {
            let left = palette
                .as_ref()
                .map_or(10.0 * s, |p| p.rect.right() + 10.0 * s);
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
            (Tool::Build(BuildingKind::DigSite), _) => format!(
                "Select a found ruin to start a dig (costs {}). Esc to cancel",
                cost_text(BuildingKind::DigSite)
            ),
            (Tool::Build(k), _) => {
                let where_ = match k.size() {
                    Size::Mine if self.walk.is_some() => "on a mountain",
                    Size::Mine => "on a mountain; the dots show what lies underneath",
                    Size::Large | Size::Castle => "where there is room for a large building",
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
            draw_rectangle(
                r.x,
                r.y,
                r.w,
                r.h,
                if on {
                    BUTTON_ON
                } else if hover {
                    BUTTON_HOVER
                } else {
                    BUTTON
                },
            );
            draw_rectangle_lines(r.x, r.y, r.w, r.h, s.max(1.0), BUTTON_EDGE);
            self.art.get(k).draw_icon(
                Rect::new(r.x + 6.0 * s, r.y + 4.0 * s, r.w - 12.0 * s, r.h - 24.0 * s),
                WHITE,
            );
            let name = k.name();
            let mut fs = 14.0 * s;
            while text_width(name, fs) > r.w - 6.0 * s && fs > 8.0 {
                fs -= 1.0;
            }
            draw_text_px(
                name,
                r.x + (r.w - text_width(name, fs)) / 2.0,
                r.bottom() - 6.0 * s,
                fs,
                TEXT,
            );
        }
        if let Some((r, k)) = hovered {
            let lines = kind_info(k);
            let lines: Vec<&str> = lines.iter().map(|l| l.as_str()).collect();
            panel_text(&lines, vec2(p.rect.right() + 8.0 * s, r.y), s, false);
        }
    }

    fn draw_stock(&self, mouse: Vec2) {
        let s = self.view.ui;
        let r = self.stock_rect();
        draw_rectangle(r.x, r.y, r.w, r.h, PANEL);
        let stored = self.world.stored();
        for (i, row) in self.stock_rows().enumerate() {
            let (w, toggle) = (row.ware, row.keep);
            let (x, y) = (row.pos.x, row.pos.y);
            if i % STOCK_ROWS == 0 {
                draw_text_px("In store (made so far)", x, r.y + 24.0 * s, 17.0 * s, DIM);
                let head = "Target";
                let mid = (row.less.x + row.more.right()) / 2.0;
                draw_text_px(
                    head,
                    mid - text_width(head, 16.0 * s) / 2.0,
                    r.y + 24.0 * s,
                    16.0 * s,
                    DIM,
                );
                draw_text_px("Keep all", toggle.x, r.y + 24.0 * s, 16.0 * s, DIM);
            }
            // The target between its - and + buttons; "all" while there is no limit.
            let kept = self.world.keeps_all(w);
            let target = if kept {
                "all".to_string()
            } else {
                self.world.stock_target[w].to_string()
            };
            let mid = (row.less.right() + row.more.x) / 2.0;
            draw_text_px(
                &target,
                mid - text_width(&target, 15.0 * s) / 2.0,
                y + 14.0 * s,
                15.0 * s,
                if kept { DIM } else { TEXT },
            );
            if !w.always_kept() {
                for (b, label, up) in [(row.less, "-", false), (row.more, "+", true)] {
                    if self.stock_step(w, up, false).is_some() {
                        button(b, label, 15.0 * s, false, b.contains(mouse), 0.75 * s);
                    } else {
                        draw_rectangle_lines(b.x, b.y, b.w, b.h, s.max(1.0), BUTTON);
                        draw_text_px(
                            label,
                            b.x + (b.w - text_width(label, 15.0 * s)) / 2.0,
                            y + 14.0 * s,
                            15.0 * s,
                            BUTTON_EDGE,
                        );
                    }
                }
            }
            if w.always_kept() {
                draw_text_px(
                    "On",
                    toggle.center().x - text_width("On", 15.0 * s) / 2.0,
                    y + 14.0 * s,
                    15.0 * s,
                    DIM,
                );
            } else {
                button(
                    toggle,
                    if kept { "On" } else { "Off" },
                    15.0 * s,
                    kept,
                    toggle.contains(mouse),
                    0.75 * s,
                );
            }
            draw_ware(vec2(x + 6.0 * s, y + 9.0 * s), 2.0 * s, w);
            let fs = 16.0 * s;
            let col = if stored[w] > 0 { TEXT } else { DIM };
            draw_text_px(w.name(), x + 20.0 * s, y + 14.0 * s, fs, col);
            let n = stored[w].to_string();
            draw_text_px(
                &n,
                x + 135.0 * s - text_width(&n, fs),
                y + 14.0 * s,
                fs,
                col,
            );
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
            Object::Flag(fid) => Some(self.describe_flag(fid)),
            Object::Tree { age } if age < TREE_MATURE => {
                Some(format!("Young tree ({}% grown)", age * 100 / TREE_MATURE))
            }
            Object::Tree { .. } => Some("Tree".into()),
            Object::Rock { amount } => Some(format!("Rock ({amount} stones left)")),
            Object::Field { age } if age >= GRAIN_RIPE => Some("Grain field, ripe".into()),
            Object::Field { age } => {
                Some(format!("Grain field ({}% grown)", age * 100 / GRAIN_RIPE))
            }
            Object::None => {
                let r = m.resource[i];
                match (m.terrain[i], r.kind) {
                    (Terrain::Mountain, Deposit::None) => {
                        Some("Mountain: nothing left to mine".into())
                    }
                    (Terrain::Mountain, d) => Some(format!(
                        "Mountain: {} ({} loads)",
                        deposit_name(d),
                        r.amount
                    )),
                    (Terrain::Water, Deposit::Fish) => Some(format!("Water: fish ({})", r.amount)),
                    _ => None,
                }
            }
        }
    }

    fn flag_label(&self, flag: u32) -> String {
        let f = &self.world.flags[flag as usize];
        let (x, y) = self.world.map.xy(f.node);
        if let Some(bi) = f.building {
            let b = &self.world.buildings[bi as usize];
            let name = b.dig.map_or(b.spec().name, |d| self.ruin_name(d.ruin));
            format!("{name} flag ({x},{y})")
        } else {
            let region = self.regions.get(self.regions.at(f.node));
            format!("{} flag ({x},{y})", region.name)
        }
    }

    fn describe_flag(&self, fid: u32) -> String {
        let wd = &self.world;
        let f = &wd.flags[fid as usize];
        let snap = self.metrics.flag_snapshot(wd, fid);
        let tps = TICKS_PER_SECOND as f32;
        let title = match f.building.and_then(|id| wd.buildings[id as usize].dig) {
            Some(dig) => format!("{} delivery flag", self.ruin_name(dig.ruin)),
            None => "Flag".into(),
        };
        let mut s = format!(
            "{title}\nGoods waiting: {}/{}{}\nRoads: {}",
            snap.occupancy,
            FLAG_CAPACITY,
            if snap.occupancy >= FLAG_CAPACITY {
                " (full)"
            } else {
                ""
            },
            f.roads.len()
        );
        if snap.oldest_dwell_ticks > 0 {
            let secs = snap.oldest_dwell_ticks as f32 / tps;
            s += &format!(
                "\nOldest waiting: {:.0}s ({})",
                secs.ceil(),
                snap.state.label()
            );
        }
        if snap.blocked_carriers > 0 {
            let plural = if snap.blocked_carriers == 1 { "" } else { "s" };
            s += &format!(
                "\nDelayed: {} carrier{plural} waiting to unload",
                snap.blocked_carriers
            );
        }
        if snap.avg_dwell_ticks > 0.0 {
            s += &format!(
                "\nAvg wait: {:.1}s (peak {:.0}s)",
                snap.avg_dwell_ticks / tps,
                snap.max_dwell_ticks as f32 / tps
            );
        }
        s
    }

    fn describe_building(&self, bi: usize) -> String {
        let wd = &self.world;
        let b = &wd.buildings[bi];
        let spec = b.spec();
        let diags = self.metrics.diagnose_building(wd, bi);
        let mut s = spec.name.to_string();
        if let Some(dig) = b.dig {
            s = format!("Dig site at {}", self.ruin_name(dig.ruin));
            s += &format!(
                "\nDig {} of {}: {}",
                dig.tier,
                DigTier::ALL.len(),
                DigTier::of(dig.tier).name
            );
        }
        match b.state {
            BuildState::Construction {
                delivered,
                progress,
            } => {
                let done = progress * 100 / b.build_ticks();
                s += &if b.dig.is_some() {
                    format!("\nDug {done}%")
                } else {
                    format!("\nUnder construction {done}%")
                };
                let disconnected = diags
                    .iter()
                    .any(|d| matches!(d.issue, SupplyIssue::RouteDisconnected));
                for (w, need) in b.cost().items() {
                    if delivered[w] >= need {
                        s += &format!("\n{}: {}/{} (ready)", w.name(), delivered[w], need);
                        continue;
                    }
                    if let Some(d) = diags.iter().find(|d| d.ware == w) {
                        s += &format!(
                            "\n{}: {} here, {} incoming, {} missing",
                            w.name(),
                            d.here,
                            d.incoming,
                            d.missing
                        );
                        if !disconnected {
                            s += "\n";
                            s += &self.format_supply_issue(d.issue, None);
                        }
                    } else {
                        s += &format!("\n{} {}/{}", w.name(), delivered[w], need);
                    }
                }
                if disconnected {
                    s += "\nNot connected to a storehouse!";
                }
            }
            BuildState::Active if b.kind == BuildingKind::DigSite => {
                if let Some(dig) = b.dig {
                    s += "\nFinished";
                    s += &match self.world.can_post_dig(dig.ruin, dig.tier + 1) {
                        _ if dig.tier as usize == DigTier::ALL.len() => {
                            "\nAll three digs are done".into()
                        }
                        Ok(()) => {
                            let next = DigTier::of(dig.tier + 1);
                            format!("\nNext: {} ({})", next.name, bill_text(&next.cost()))
                        }
                        Err(reason) => format!("\n{reason}"),
                    };
                }
                if !wd.connected_to_hq(b.flag) {
                    s += "\nNot connected to a storehouse!";
                }
            }
            BuildState::Active if b.kind == BuildingKind::WorksOffice => {
                self.ensure_office_cache();
                let cache = self.office_cache.borrow();
                let (_, sum, issues) = cache.as_ref().unwrap();
                let total = issues.len();
                s += &format!(
                    "\nOpen — click to view issue overview\nIssues: {total} ({} disconnected, {} delayed, {} no stock)\nTransit avg {:.1}s · Flag wait max {:.0}s",
                    sum.disconnected_sites,
                    sum.delayed_sites,
                    sum.stock_starved_sites,
                    sum.avg_transit_secs,
                    sum.max_flag_dwell_secs,
                );
                if !wd.connected_to_hq(b.flag) {
                    s += "\nNot connected to a storehouse!";
                }
            }
            BuildState::Active if b.kind.is_warehouse() => {
                s += &format!("\nStores {} wares — click to view stock", b.stock.total());
                let items: Vec<String> = b
                    .stock
                    .items()
                    .map(|(w, n)| format!("{} {n}", w.name()))
                    .collect();
                for chunk in items.chunks(4) {
                    s += &format!("\n{}", chunk.join(", "));
                }
            }
            BuildState::Active => {
                for slot in b.kind.inputs() {
                    let have: u32 = slot.wares.iter().map(|&w| b.stock[w]).sum();
                    let coming: u32 = slot.wares.iter().map(|&w| b.incoming[w]).sum();
                    let name = if slot.wares == FOOD {
                        "Food".to_string()
                    } else {
                        names(slot.wares, " / ")
                    };
                    s += &format!("\n{name} {have}/{}", slot.cap);
                    if coming > 0 {
                        s += &format!(" (+{coming} on the way)");
                    }
                }
                if let Job::Mine { deposit, .. } = spec.job {
                    s += &format!(
                        "\n{} left within {MINE_RADIUS}: {}",
                        deposit_name(deposit),
                        wd.deposit_left(b.node, deposit)
                    );
                }
                s += "\n";
                s += &self.activity(bi);
                let disconnected = diags
                    .iter()
                    .any(|d| matches!(d.issue, SupplyIssue::RouteDisconnected));
                if disconnected {
                    s += "\nNot connected to a storehouse!";
                } else {
                    for d in &diags {
                        if d.ware == Ware::Tools && d.issue == SupplyIssue::StockUnavailable {
                            s += "\nNo tool in any storehouse";
                        } else if matches!(
                            d.issue,
                            SupplyIssue::StockUnavailable | SupplyIssue::DelayedOnRoad { .. }
                        ) {
                            s += "\n";
                            s += &self.format_supply_issue(d.issue, Some(d.label()));
                        }
                    }
                }
                if !b.output.is_empty() {
                    s += &format!("\nFinished goods waiting: {}", b.output.len());
                }
            }
        }
        s
    }

    fn format_supply_issue(&self, issue: SupplyIssue, ware_prefix: Option<&str>) -> String {
        let tps = TICKS_PER_SECOND as u64;
        match issue {
            SupplyIssue::RouteDisconnected => "Not connected to a storehouse!".into(),
            SupplyIssue::StockUnavailable => match ware_prefix {
                Some(name) => format!("None in storehouse stock ({name})"),
                None => "None in storehouse stock".into(),
            },
            SupplyIssue::DelayedOnRoad {
                flag,
                dwell_ticks,
                flag_full,
                carrier_blocked,
            } => {
                let secs = (dwell_ticks / tps).max(1);
                let tag = if carrier_blocked {
                    " (carrier blocked)"
                } else if flag_full {
                    " (full)"
                } else {
                    ""
                };
                match ware_prefix {
                    Some(name) => format!(
                        "Delayed: {name} waiting {secs}s at {}{tag}",
                        self.flag_label(flag)
                    ),
                    None => format!("Delayed: waiting {secs}s at {}{tag}", self.flag_label(flag)),
                }
            }
            SupplyIssue::OnTheRoad { eta_ticks, .. } => {
                if eta_ticks > 0 {
                    format!("On the road (~{}s away)", (eta_ticks / tps).max(1))
                } else {
                    "On the road".into()
                }
            }
            SupplyIssue::WorkerOnTheRoad { eta_ticks } => {
                format!("Worker on the road (~{}s away)", (eta_ticks / tps).max(1))
            }
        }
    }

    /// What the building's worker is doing right now.
    fn activity(&self, bi: usize) -> String {
        let wd = &self.world;
        let b = &wd.buildings[bi];
        if !b.staffed {
            return match wd.recruit_for(bi as u32) {
                Some(r) => format!(
                    "Worker on the road (~{}s away)",
                    (r.walker.ticks_left() / TICKS_PER_SECOND).max(1)
                ),
                None => "Waiting for a worker".into(),
            };
        }
        let paused = wd.saturated(b.kind);
        match b.spec().job {
            Job::Warehouse | Job::Dig => String::new(),
            Job::WorksOffice => "Tracking settlement supply issues".into(),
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
                        .map(|slot| {
                            if slot.wares == FOOD {
                                "food"
                            } else {
                                slot.wares[0].name()
                            }
                        })
                        .collect();
                    format!("Waiting for {}", missing.join(" and ").to_lowercase())
                } else {
                    "Waiting to send goods out".into()
                }
            }
            Job::Field { task, .. } => {
                let Some(w) = b.worker else {
                    return String::new();
                };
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
        Size::Large | Size::Castle => "large",
        Size::Mine => "mine",
    };
    let mut out = vec![
        format!("{} ({size})", spec.name),
        format!("Build: {}", cost_text(k)),
    ];
    // What one cycle makes: "bread", "sword or shield", "sapling".
    let per = match k.outputs() {
        [] if k == BuildingKind::Forester => "sapling".to_owned(),
        [] => String::new(),
        outs => outs
            .iter()
            .map(|w| w.unit())
            .collect::<Vec<_>>()
            .join(" or "),
    };
    let inputs: Vec<String> = k
        .inputs()
        .iter()
        .map(|slot| {
            if slot.wares == FOOD {
                "1 food (fish, meat or bread)".to_owned()
            } else {
                format!(
                    "1 {}",
                    slot.wares
                        .iter()
                        .map(|w| w.unit())
                        .collect::<Vec<_>>()
                        .join(" or ")
                )
            }
        })
        .collect();
    if !k.outputs().is_empty() {
        out.push(format!(
            "Makes {}",
            names(k.outputs(), " and ").to_lowercase()
        ));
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
            Task::Farm => {
                format!("Sows and reaps fields within {radius} steps; 5+ free spots keep it busy")
            }
        }),
        Job::Mine { deposit, .. } => out.push(format!(
            "Digs {} within {MINE_RADIUS} steps",
            deposit_name(deposit).to_lowercase()
        )),
        Job::Warehouse if k == BuildingKind::Storehouse => {
            out.push("Stores wares closer to where they are needed".into())
        }
        Job::WorksOffice => {
            out.push("Visit to view settlement supply issues and road bottlenecks".into())
        }
        Job::Dig => {
            out.push("Connect the ruin's flag by road to supply all three digs.".into());
            out.push(format!(
                "Digs the {} first; click it for the next dig",
                DigTier::of(1).name.to_lowercase()
            ));
        }
        _ => {}
    }
    if k == BuildingKind::DonkeyBreeder {
        out.push("Donkeys help carriers on busy roads".into());
    }
    if spec.tool {
        out.push("The worker brings a tool from a storehouse".into());
    }
    out
}

/// Production time relative to a sawmill plank, rounded to a coarse step (0.5x, 1x, 1.5x, 2x, 3x...).
fn time_factor(k: BuildingKind) -> Option<String> {
    const STEPS: [f32; 10] = [0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0];
    let base = BuildingKind::Sawmill.cycle_ticks()? as f32;
    let r = k.cycle_ticks()? as f32 / base;
    let step = STEPS
        .iter()
        .copied()
        .min_by(|a, b| (a / r).ln().abs().total_cmp(&(b / r).ln().abs()))?;
    Some(format!("{step}x"))
}

fn cost_text(k: BuildingKind) -> String {
    bill_text(&digs::build_cost(k))
}

fn bill_text(bill: &sim::Stock) -> String {
    let parts: Vec<String> = bill
        .items()
        .map(|(w, n)| format!("{n} {}", w.name().to_lowercase()))
        .collect();
    if parts.is_empty() {
        "nothing".into()
    } else {
        parts.join(", ")
    }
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
    draw_text_px(
        label,
        r.x + (r.w - text_width(label, fs)) / 2.0,
        r.y + 19.0 * s,
        fs,
        TEXT,
    );
}

fn draw_site(p: &SitePanel, mouse: Vec2) {
    let s = p.s;
    let r = p.rect;
    draw_rectangle(r.x, r.y, r.w, r.h, PANEL);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, (1.5 * s).max(1.0), BUTTON_EDGE);
    button(
        p.close,
        "Close",
        15.0 * s,
        false,
        p.close.contains(mouse),
        s,
    );
    // The last line is the post button's label, when there is one.
    let text = if p.post.is_some() {
        &p.lines[..p.lines.len() - 1]
    } else {
        &p.lines[..]
    };
    for (i, l) in text.iter().enumerate() {
        let col = if i == 0 {
            TEXT
        } else if l.starts_with("Not connected")
            || l.starts_with("Find more")
            || l.starts_with("None in")
        {
            WARN
        } else {
            DIM
        };
        let fs = if i == 0 {
            SITE_TITLE * s
        } else {
            SITE_TEXT * s
        };
        draw_text_px(
            l,
            r.x + 12.0 * s,
            r.y + 25.0 * s + i as f32 * 22.0 * s,
            fs,
            col,
        );
    }
    if let (Some(b), Some(label)) = (p.post, p.lines.last()) {
        button(b, label, 16.0 * s, false, b.contains(mouse), s);
    }
}

/// Keep a label near its on-screen anchor without covering another label or panel.
fn place_region_label(
    anchor: Vec2,
    size: Vec2,
    area: Rect,
    lift: f32,
    gap: f32,
    occupied: &[Rect],
) -> Option<Rect> {
    if !area.contains(anchor) || size.x > area.w {
        return None;
    }
    let x = (anchor.x - size.x * 0.5).clamp(area.x, area.right() - size.x);
    [anchor.y - lift - size.y, anchor.y + gap]
        .into_iter()
        .map(|y| Rect::new(x, y, size.x, size.y))
        .find(|r| {
            r.y >= area.y && r.bottom() <= area.bottom() && !occupied.iter().any(|o| o.overlaps(r))
        })
}

/// A panel of text lines, anchored at its bottom-left (`from_bottom`) or top-left corner.
fn panel_text(lines: &[&str], at: Vec2, s: f32, from_bottom: bool) {
    let fs = 17.0 * s;
    let lh = 20.0 * s;
    let w = lines.iter().map(|l| text_width(l, fs)).fold(0.0, f32::max) + 20.0 * s;
    let h = lines.len() as f32 * lh + 12.0 * s;
    let y = if from_bottom {
        at.y - h
    } else {
        at.y.min(screen_height() - BOTTOM_BAR * s - h - 8.0 * s)
    };
    draw_rectangle(at.x, y, w, h, PANEL);
    for (i, l) in lines.iter().enumerate() {
        let warn = l.starts_with("Not connected")
            || l.starts_with("Nothing left")
            || l.starts_with("Waiting for a worker")
            || l.starts_with("None in storehouse")
            || l.starts_with("Delayed:")
            || l.contains("(stalled)");
        draw_text_px(
            l,
            at.x + 10.0 * s,
            y + 22.0 * s + i as f32 * lh,
            fs,
            if warn { WARN } else { TEXT },
        );
    }
}

/// Shrink font slightly (down to 75%) and ellipsize so a HUD line never overflows `max_w`.
fn fit_line(text: &str, max_w: f32, fs: f32) -> (String, f32) {
    if text_width(text, fs) <= max_w {
        return (text.to_owned(), fs);
    }
    let min_fs = (fs * 0.78).max(10.0);
    let mut size = fs;
    while size > min_fs {
        size = (size - 1.0).max(min_fs);
        if text_width(text, size) <= max_w {
            return (text.to_owned(), size);
        }
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let mut s: String = chars.iter().collect();
        s.push_str("...");
        if text_width(&s, min_fs) <= max_w {
            return (s, min_fs);
        }
    }
    ("...".into(), min_fs)
}

/// Text is rasterised at an integer pixel size; keep measuring and drawing consistent.
pub(crate) fn text_width(t: &str, size: f32) -> f32 {
    measure_text(t, None, size.round().max(1.0) as u16, 1.0).width
}

pub(crate) fn step_office_page(current: usize, pages: usize, delta: isize) -> usize {
    let max_page = pages.saturating_sub(1);
    let clamped = current.min(max_page);
    if delta < 0 {
        clamped.saturating_sub(delta.unsigned_abs())
    } else {
        clamped.saturating_add(delta as usize).min(max_page)
    }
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
        assert_eq!(
            place_region_label(at, size, area, 7., 7., &[above]),
            Some(below)
        );
        assert_eq!(
            place_region_label(at, size, area, 7., 7., &[above, below]),
            None
        );

        let near_top = vec2(25., 45.);
        assert_eq!(
            place_region_label(near_top, size, area, 7., 7., &[]),
            Some(Rect::new(10., 52., 30., 20.))
        );
        assert_eq!(
            place_region_label(vec2(-1., 72.), size, area, 7., 7., &[]),
            None
        );
    }

    #[test]
    fn every_producer_shows_a_time() {
        for k in BuildingKind::placeable() {
            let info = kind_info(k);
            println!("{}\n", info.join("\n  "));
            if k != BuildingKind::Storehouse && k != BuildingKind::WorksOffice {
                assert!(
                    info.iter().any(|l| l.starts_with("Time per ")),
                    "{}",
                    k.name()
                );
            }
        }
    }

    #[test]
    fn step_office_page_clamps_before_and_after_navigation() {
        // Overscrolling past the last page stays on the last page so one Prev steps back.
        let p = step_office_page(2, 3, 1);
        assert_eq!(p, 2);
        assert_eq!(step_office_page(p, 3, -1), 1);

        // When resolved issues shrink the page count, Prev steps back from the new last page.
        assert_eq!(step_office_page(4, 2, -1), 0);
        assert_eq!(step_office_page(4, 2, 1), 1);

        // Single-page and zero-page bounds never underflow or exceed page 0.
        assert_eq!(step_office_page(0, 1, -1), 0);
        assert_eq!(step_office_page(0, 1, 1), 0);
        assert_eq!(step_office_page(3, 1, -1), 0);
        assert_eq!(step_office_page(3, 0, 1), 0);
    }

    #[test]
    fn stock_target_steps_stay_within_bounds() {
        assert_eq!(stepped_target(16, true, false), Some(17));
        assert_eq!(stepped_target(16, false, false), Some(15));
        assert_eq!(stepped_target(16, true, true), Some(26));
        assert_eq!(stepped_target(5, false, true), Some(0), "Shift stops at 0");
        assert_eq!(
            stepped_target(95, true, true),
            Some(MAX_STOCK_TARGET),
            "and at the maximum"
        );
        assert_eq!(stepped_target(0, false, false), None);
        assert_eq!(stepped_target(MAX_STOCK_TARGET, true, true), None);
        assert_eq!(
            stepped_target(u32::MAX, false, false),
            None,
            "no steps while Keep all is on"
        );
    }
}
