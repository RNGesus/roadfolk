//! `--walk-lineup DIR [--kinds …]`: each live building as the walk draws it, from four sides,
//! one PNG per kind. The map shows only the front two walls; walking round a building shows
//! the rest, so this is where its back and sides are checked.
use super::scene::Scene;
use crate::Game;
use macroquad::prelude::*;
use sim::BuildingKind;

/// Where the four views look from, round the model (model space: +x is the front-left wall
/// on the map, +y the front-right), and what to call them.
const VIEWS: [(f32, &str); 4] = [
    (45., "front, as the map sees it"),
    (135., "right side (+y) and back"),
    (225., "back"),
    (315., "left side (+x) and rear"),
];

pub fn lineup(game: &Game, kinds: &[BuildingKind], dir: &str) {
    let kinds = if kinds.is_empty() { &BuildingKind::ALL[..] } else { kinds };
    let mut scene = Scene::new(&game.world, &game.regions);
    // Preserve the reference montage lighting. Macroquad restored the last queued draw's
    // uniforms on camera switches, so the mill's sails left contact darkening off for later
    // portraits. Keep that legacy look here without carrying the uniform into the live walk.
    let mut aloft = false;
    for &kind in kinds {
        clear_background(Color::from_rgba(204, 219, 212, 255));
        let (w, h) = (screen_width() * 0.5, screen_height() * 0.5);
        for (i, (azimuth, label)) in VIEWS.into_iter().enumerate() {
            let (col, row) = (i % 2, i / 2);
            // GL viewports count rows from the bottom.
            let viewport = ((col as f32 * w) as i32, ((1 - row) as f32 * h) as i32, w as i32, h as i32);
            scene.portrait(kind, azimuth.to_radians(), viewport, aloft);
            aloft |= kind == BuildingKind::Mill;
            set_default_camera();
            draw_text(label, col as f32 * w + 12., row as f32 * h + 26., 24., BLACK);
        }
        set_default_camera();
        draw_line(w, 0., w, screen_height(), 2., WHITE);
        draw_line(0., h, screen_width(), h, 2., WHITE);
        draw_text(format!("{kind:?}"), 12., screen_height() - 14., 30., BLACK);
        let path = format!("{dir}/{}.png", format!("{kind:?}").to_lowercase());
        get_screen_data().export_png(&path);
        println!("{path}");
    }
}

/// `--walk-lineup DIR --nature`: the trees and stone heaps as the walk draws them, from the
/// walker's eye and from above as the map sees them, into `DIR/nature.png`, and the fields and
/// a road flag with the sun behind the eye and in front of it, into `DIR/fields.png`.
pub fn nature_lineup(game: &Game, dir: &str) {
    let mut scene = Scene::new(&game.world, &game.regions);
    // An oak and a pine close up, full size (before any text is drawn).
    clear_background(Color::from_rgba(204, 219, 212, 255));
    scene.grove(super::scene::Grove::Close, (0, 0, screen_width() as i32, screen_height() as i32));
    set_default_camera();
    capture_grove(&format!("{dir}/trees.png"));
    clear_background(Color::from_rgba(204, 219, 212, 255));
    let (w, h) = (screen_width() * 0.5, screen_height() * 0.5);
    let views = [
        (super::scene::Grove::Eye, "from the eye"),
        (super::scene::Grove::Map, "from above, as the map"),
        (super::scene::Grove::Trees, "trees, close"),
        (super::scene::Grove::Stones, "stones, close"),
    ];
    for (i, (view, label)) in views.into_iter().enumerate() {
        let (col, row) = (i % 2, i / 2);
        let viewport = ((col as f32 * w) as i32, ((1 - row) as f32 * h) as i32, w as i32, h as i32);
        scene.grove(view, viewport);
        set_default_camera();
        draw_text(label, col as f32 * w + 12., row as f32 * h + 26., 24., BLACK);
    }
    set_default_camera();
    draw_line(w, 0., w, screen_height(), 2., WHITE);
    draw_line(0., h, screen_width(), h, 2., WHITE);
    capture_grove(&format!("{dir}/nature.png"));
    // The fields and a road flag with the sun behind the eye and shining through them.
    clear_background(Color::from_rgba(204, 219, 212, 255));
    let views = [
        (super::scene::Grove::Fields { against: false, close: false }, "fields, sun behind"),
        (super::scene::Grove::Fields { against: true, close: false }, "fields, against the sun"),
        (super::scene::Grove::Fields { against: false, close: true }, "close, sun behind"),
        (super::scene::Grove::Fields { against: true, close: true }, "close, against the sun"),
    ];
    for (i, (view, label)) in views.into_iter().enumerate() {
        let (col, row) = (i % 2, i / 2);
        let viewport = ((col as f32 * w) as i32, ((1 - row) as f32 * h) as i32, w as i32, h as i32);
        scene.grove(view, viewport);
        set_default_camera();
        draw_text(label, col as f32 * w + 12., row as f32 * h + 26., 24., BLACK);
    }
    set_default_camera();
    draw_line(w, 0., w, screen_height(), 2., WHITE);
    draw_line(0., h, screen_width(), h, 2., WHITE);
    capture_grove(&format!("{dir}/fields.png"));
}

fn capture_grove(path: &str) {
    get_screen_data().export_png(path);
    // Macroquad's readback binds the screen copy directly. Reset miniquad's cached texture
    // bindings before the next panel, or untextured models can pick up the screen copy's tint.
    unsafe { get_internal_gl() }.quad_context.commit_frame();
    println!("{path}");
}
