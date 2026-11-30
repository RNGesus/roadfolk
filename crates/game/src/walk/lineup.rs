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
    let mut scene = Scene::new(&game.world.map);
    std::fs::create_dir_all(dir).expect("lineup directory");
    for &kind in kinds {
        clear_background(Color::from_rgba(204, 219, 212, 255));
        let (w, h) = (screen_width() * 0.5, screen_height() * 0.5);
        for (i, (azimuth, label)) in VIEWS.into_iter().enumerate() {
            let (col, row) = (i % 2, i / 2);
            // GL viewports count rows from the bottom.
            let viewport = ((col as f32 * w) as i32, ((1 - row) as f32 * h) as i32, w as i32, h as i32);
            scene.portrait(kind, azimuth.to_radians(), viewport);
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
