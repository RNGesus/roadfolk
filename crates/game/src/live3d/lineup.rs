//! `--lineup` (`?lineup` in the browser): every live model beside the painting it stands in
//! for, at one zoom, each with a carrier for scale and its footprint drawn on the ground. The
//! review sheet for docs/live3d-style.md: a new model is checked here against its painting and
//! against the models already made. `--kinds sawmill,forester` shows only those.
//! A model with a turning part turns here as it does at work. The sheet scrolls with the
//! mouse wheel, the arrow keys, W/S or Page Up/Down when it is taller than the window.
use crate::art::Art;
use macroquad::prelude::*;

/// Draws the sheet scrolled down by `scroll` pixels, after taking this frame's scrolling input
/// and keeping `scroll` within the sheet.
pub fn draw(art: &Art, zoom: f32, only: &[sim::BuildingKind], scroll: &mut f32) {
    clear_background(Color::from_rgba(112, 136, 64, 255));
    let page = screen_height() * 0.8;
    let step = get_frame_time() * 900.0;
    // One notch scrolls the same however the platform scales wheel deltas (f32::signum is 1
    // for 0, so test first).
    let wheel = mouse_wheel().1;
    if wheel != 0.0 {
        *scroll -= wheel.signum() * 80.0;
    }
    if is_key_down(KeyCode::Down) || is_key_down(KeyCode::S) {
        *scroll += step;
    }
    if is_key_down(KeyCode::Up) || is_key_down(KeyCode::W) {
        *scroll -= step;
    }
    if is_key_pressed(KeyCode::PageDown) || is_key_pressed(KeyCode::Space) {
        *scroll += page;
    }
    if is_key_pressed(KeyCode::PageUp) {
        *scroll -= page;
    }
    let shown = scroll.max(0.0);
    let height = sheet(art, zoom, only, shown) + shown;
    *scroll = scroll.clamp(0.0, (height - screen_height()).max(0.0));
}

/// Draws the sheet scrolled down by `scroll` pixels and returns where it ends on screen.
fn sheet(art: &Art, zoom: f32, only: &[sim::BuildingKind], scroll: f32) -> f32 {
    let Some(ill) = art.illustrated() else {
        draw_text("--lineup needs --art illustrated", 20.0, 40.0, 28.0, WHITE);
        return 0.0;
    };
    let kinds: Vec<_> = art.live_kinds().into_iter().filter(|k| only.is_empty() || only.contains(k)).collect();
    let angle = get_time() as f32 * 3.6;
    // Rows as tall as the biggest building, wrapped to fit the window.
    let big = kinds.iter().map(|k| super::footprint_half(k.size()) * super::UNIT * zoom).fold(0.0, f32::max);
    let left = big * 2.0 + 40.0;
    let mut node = vec2(left, big * 3.0 + 20.0 - scroll);
    for kind in kinds {
        let half = super::footprint_half(kind.size()) * super::UNIT * zoom;
        if node.x > left && node.x + half * 6.0 > screen_width() {
            node = vec2(left, node.y + big * 4.6);
        }
        for (label, sprite) in [("painted", art.painting(kind)), ("live", art.live(kind).map(|b| b.frame(angle)))] {
            let Some(sprite) = sprite else { continue };
            // The footprint diamond, as the game lays it out.
            let d = [vec2(-half * 1.414, 0.0), vec2(0.0, half * 0.707), vec2(half * 1.414, 0.0), vec2(0.0, -half * 0.707)];
            for i in 0..4 {
                let (a, b) = (node + d[i], node + d[(i + 1) % 4]);
                draw_line(a.x, a.y, b.x, b.y, 1.5, Color::from_rgba(70, 90, 40, 255));
            }
            let at = sprite.place(node, zoom);
            sprite.draw(at, WHITE);
            // Animals in the pens: a grown one and a young one in each, walking on the spot.
            let donkey = kind == sim::BuildingKind::DonkeyBreeder;
            for (i, pen) in sprite.pens().iter().enumerate() {
                let c = vec2(pen.lo[0] + pen.hi[0], pen.lo[1] + pen.hi[1]) * 0.5;
                let along = if pen.hi[0] - pen.lo[0] > pen.hi[1] - pen.lo[1] { Vec2::X } else { Vec2::Y };
                let across = vec2(along.y, along.x);
                let width = (pen.hi[0] - pen.lo[0]).min(pen.hi[1] - pen.lo[1]);
                for (k, young) in [(-1.0, true), (1.0, false)] {
                    let p = c + across * k * width * 0.22 + along * k * 0.8;
                    let heading = if (i + (k > 0.0) as usize) % 2 == 0 { along } else { -along };
                    let (Some(g), Some(ahead)) = (sprite.ground_point(p), sprite.ground_point(p + heading)) else { continue };
                    if let Some(s) = art.pen_animal(donkey, young, ahead - g, i == 0, angle / 4.0) {
                        s.draw(s.place(node + g * zoom, zoom), WHITE);
                    }
                }
            }
            let c = &ill.carrier[0];
            let p = node + vec2(half * 1.414 + 8.0 * zoom, 0.0);
            c.draw(c.place(p, zoom), WHITE);
            draw_text(&format!("{kind:?} {label}"), node.x - 60.0, node.y + half + 24.0, 22.0, WHITE);
            node.x += half * 3.6;
        }
        node.x += half * 0.6;
    }
    node.y + big * 1.2 + 40.0
}
