//! `--lineup` (`?lineup` in the browser): every live model beside the painting it stands in
//! for, at one zoom, each with a carrier for scale and its footprint drawn on the ground. The
//! review sheet for docs/live3d-style.md: a new model is checked here against its painting and
//! against the models already made. `--kinds sawmill,forester` shows only those.
//! A model with a turning part turns here as it does at work. `--nature` (`?lineup&nature`)
//! shows the trees, stone heaps and grain fields instead (see [`draw_nature`]). Either sheet
//! scrolls with the mouse wheel, the arrow keys, W/S or Page Up/Down when it is taller than
//! the window.
use crate::{art::Art, clock, pixfolk::CARRIER_SHIRT, shirt_tint};
use macroquad::prelude::*;

/// Show stored supplies and the raised bucket in both inspection lineups.
pub(crate) fn display_phase(kind: sim::BuildingKind, angle: f32) -> f32 {
    match kind {
        sim::BuildingKind::Bakery => super::bakery::phase(4),
        sim::BuildingKind::Well => super::well::phase(0),
        sim::BuildingKind::DigSite => crate::digs::pose_phase(3, 3),
        _ => angle,
    }
}

/// Draws the sheet scrolled down by `scroll` pixels, after taking this frame's scrolling input
/// and keeping `scroll` within the sheet.
pub fn draw(art: &Art, zoom: f32, only: &[sim::BuildingKind], scroll: &mut f32) {
    clear_background(Color::from_rgba(112, 136, 64, 255));
    if only == [sim::BuildingKind::DigSite] {
        return dig_poses(art, zoom);
    }
    scrolled(scroll, |shown| sheet(art, zoom, only, shown));
}

/// Takes this frame's scrolling input into `scroll`, draws the sheet with `sheet` (given how far
/// down it is scrolled, returning where it ends on screen) and keeps `scroll` within it.
fn scrolled(scroll: &mut f32, sheet: impl FnOnce(f32) -> f32) {
    let page = screen_height() * 0.8;
    let step = clock::dt() * 900.0;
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
    let height = sheet(shown) + shown;
    *scroll = scroll.clamp(0.0, (height - screen_height()).max(0.0));
}

/// Draws the sheet scrolled down by `scroll` pixels and returns where it ends on screen.
fn sheet(art: &Art, zoom: f32, only: &[sim::BuildingKind], scroll: f32) -> f32 {
    let kinds: Vec<_> = art
        .live_kinds()
        .into_iter()
        .filter(|k| only.is_empty() || only.contains(k))
        .collect();
    let angle = clock::now() as f32 * 3.6;
    // Rows as tall as the biggest building, wrapped to fit the window.
    let big = kinds
        .iter()
        .map(|k| super::footprint_half(k.size()) * super::UNIT * zoom)
        .fold(0.0, f32::max);
    let left = big * 2.0 + 40.0;
    let mut node = vec2(left, big * 3.0 + 20.0 - scroll);
    for kind in kinds {
        let half = super::footprint_half(kind.size()) * super::UNIT * zoom;
        if node.x > left && node.x + half * 6.0 > screen_width() {
            node = vec2(left, node.y + big * 4.6);
        }
        for (label, sprite) in [
            ("painted", Some(art.painting(kind))),
            (
                "live",
                art.live(kind).map(|b| b.frame(display_phase(kind, angle))),
            ),
        ] {
            let Some(sprite) = sprite else { continue };
            // The footprint diamond, as the game lays it out.
            let d = [
                vec2(-half * 1.414, 0.0),
                vec2(0.0, half * 0.707),
                vec2(half * 1.414, 0.0),
                vec2(0.0, -half * 0.707),
            ];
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
                let along = if pen.hi[0] - pen.lo[0] > pen.hi[1] - pen.lo[1] {
                    Vec2::X
                } else {
                    Vec2::Y
                };
                let across = vec2(along.y, along.x);
                let width = (pen.hi[0] - pen.lo[0]).min(pen.hi[1] - pen.lo[1]);
                for (k, young) in [(-1.0, true), (1.0, false)] {
                    let p = c + across * k * width * 0.22 + along * k * 0.8;
                    let heading = if (i + (k > 0.0) as usize).is_multiple_of(2) {
                        along
                    } else {
                        -along
                    };
                    let (Some(g), Some(ahead)) =
                        (sprite.ground_point(p), sprite.ground_point(p + heading))
                    else {
                        continue;
                    };
                    if let Some(s) = art.pen_animal(donkey, young, ahead - g, i == 0, angle / 4.0) {
                        s.draw(s.place(node + g * zoom, zoom), WHITE);
                    }
                }
            }
            draw_carrier(art, node + vec2(half * 1.414 + 8.0 * zoom, 0.0), zoom);
            draw_text(
                format!("{kind:?} {label}"),
                node.x - 60.0,
                node.y + half + 24.0,
                22.0,
                WHITE,
            );
            node.x += half * 3.6;
        }
        node.x += half * 0.6;
    }
    node.y + big * 1.2 + 40.0
}

/// Every pose of the dig site: a row per tier, a column per stage.
fn dig_poses(art: &Art, zoom: f32) {
    let Some(dig) = art.live(sim::BuildingKind::DigSite) else {
        return;
    };
    let w = screen_width() / crate::digs::STAGES as f32;
    let h = screen_height() / sim::DigTier::ALL.len() as f32;
    for row in 0..sim::DigTier::ALL.len() {
        for (stage, name) in ["Posted", "Shoring", "Find", "Signed"]
            .into_iter()
            .enumerate()
        {
            let (x, y) = (w * (stage as f32 + 0.5), h * row as f32);
            let frame = dig.frame(crate::digs::pose_phase(row as u8 + 1, stage));
            frame.draw(frame.place(vec2(x, y + h * 0.66), zoom), WHITE);
            let text = format!("{}   {name}", row + 1);
            let left = x - measure_text(&text, None, 21, 1.).width * 0.5;
            draw_text(&text, left, y + 20., 21., WHITE);
        }
    }
}

fn draw_carrier(art: &Art, p: Vec2, zoom: f32) {
    let (body, cloth) = art.settlers.person(0, Vec2::X, false, 0.0, false);
    body.draw(body.place(p, zoom), WHITE);
    cloth.draw(cloth.place(p, zoom), shirt_tint(CARRIER_SHIRT));
}

/// Trees, stone heaps and grain fields beside their paintings, at the sizes the game draws them:
/// grown trees and the young ones as they turn into grown ones, full heaps and the smaller ones
/// left as they are quarried, and every stage of a field on its soil.
pub fn draw_nature(art: &Art, zoom: f32, scroll: &mut f32) {
    clear_background(Color::from_rgba(112, 136, 64, 255));
    scrolled(scroll, |shown| nature_sheet(art, zoom, shown));
}

/// Draws the nature sheet scrolled down by `scroll` pixels and returns where it ends on screen.
fn nature_sheet(art: &Art, zoom: f32, scroll: f32) -> f32 {
    use super::nature::{self, FIELD_STAGES, OAKS, PINES, STONE_SHAPES, STONE_SIZES};
    let ill = art.illustrated();
    let live = |i: usize| ill.nature(i).map(|b| &b.sprite);
    let step = 30.0 * zoom;
    let mut node = vec2(step, 34.0 * zoom - scroll);
    let put = |node: &mut Vec2,
               label: &str,
               sprite: Option<&crate::art::Sprite>,
               scale: f32,
               soil: Option<&crate::art::Sprite>| {
        if node.x + step > screen_width() {
            *node = vec2(step, node.y + 44.0 * zoom);
        }
        if let Some(s) = soil {
            s.draw(s.place(*node, zoom), WHITE);
        }
        if let Some(s) = sprite {
            s.draw(s.place(*node, scale), WHITE);
        }
        draw_circle(node.x, node.y, 1.5, Color::from_rgba(255, 240, 120, 255));
        draw_text(label, node.x - 26.0, node.y + 12.0 * zoom, 18.0, WHITE);
        node.x += step;
    };
    draw_carrier(art, node, zoom);
    node.x += step * 0.6;
    put(&mut node, "oak painted", Some(&ill.oak), zoom, None);
    for v in 0..OAKS {
        put(
            &mut node,
            &format!("oak {v}"),
            live(nature::tree(false, v, false)),
            zoom,
            None,
        );
    }
    put(
        &mut node,
        "young oak",
        live(nature::tree(false, 0, true)),
        zoom,
        None,
    );
    put(&mut node, "pine painted", Some(&ill.pine), zoom, None);
    for v in 0..PINES {
        put(
            &mut node,
            &format!("pine {v}"),
            live(nature::tree(true, v, false)),
            zoom,
            None,
        );
    }
    put(
        &mut node,
        "young pine",
        live(nature::tree(true, 0, true)),
        zoom,
        None,
    );
    node = vec2(step, node.y + 44.0 * zoom);
    // A carrier by the heaps too, to judge them against a settler's height.
    draw_carrier(art, node, zoom);
    node.x += step * 0.6;
    put(
        &mut node,
        "stones painted",
        Some(&ill.stones),
        zoom * 1.19,
        None,
    );
    for shape in 0..STONE_SHAPES {
        for size in (0..STONE_SIZES).rev() {
            put(
                &mut node,
                &format!("heap {shape}/{size}"),
                live(nature::stones(shape, size)),
                zoom,
                None,
            );
        }
    }
    node = vec2(step, node.y + 30.0 * zoom);
    put(&mut node, "wheat painted", Some(&ill.wheat), zoom, None);
    for stage in 0..FIELD_STAGES {
        put(
            &mut node,
            &format!("field {stage}"),
            live(nature::field(stage)),
            zoom,
            live(nature::SOIL),
        );
    }
    node.y + 20.0 * zoom
}
