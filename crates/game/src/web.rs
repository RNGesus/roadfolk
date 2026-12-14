//! The command line, natively or in the browser. In the browser build (`wasm32`) the page's URL query
//! stands in for it: `?demo&seed=7&zoom=2.8` reads as `--demo --seed 7 --zoom 2.8`. `web/roadfolk.js` hands the query to the game.

/// The game's arguments, without the program name.
pub fn args() -> Vec<String> {
    #[cfg(target_arch = "wasm32")]
    {
        browser::query().map(|q| query_args(&q)).unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::env::args().skip(1).collect()
    }
}

#[cfg(any(target_arch = "wasm32", test))]
/// A URL query (without the `?`) as arguments: each `key` or `key=value` becomes `--key` [`value`].
pub fn query_args(query: &str) -> Vec<String> {
    let mut args = Vec::new();
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        args.push(format!("--{}", decode(key)));
        if !value.is_empty() {
            args.push(decode(value));
        }
    }
    args
}

#[cfg(any(target_arch = "wasm32", test))]
/// Percent-decoding for query parts (`+` is a space).
fn decode(s: &str) -> String {
    let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (b[i], b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
            (b'+', ..) => out.push(b' '),
            (b'%', Some(hi), Some(lo)) => {
                out.push(hi * 16 + lo);
                i += 2;
            }
            (c, ..) => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// New art knobs from the page, if it has any since the last call (`?tune`; see `crate::tune`).
#[cfg(target_arch = "wasm32")]
pub fn tune_text() -> Option<String> {
    browser::tune_text()
}

#[cfg(target_arch = "wasm32")]
mod agent;
#[cfg(any(target_arch = "wasm32", test))]
mod placement;
#[cfg(target_arch = "wasm32")]
pub use browser::agent_enabled;

#[cfg(target_arch = "wasm32")]
pub fn observer() -> impl FnMut(&crate::menu::App) {
    let mut next = 0.0;
    move |app| {
        let now = crate::clock::now();
        if now >= next {
            let game = &app.game;
            let walk = game.walk.as_ref().map(|w| w.screen_positions(&game.world.map));
            browser::publish(&agent::snapshot(app, walk.as_deref()), game, walk.as_deref());
            next = now + 0.25;
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod browser {
    // Imports from the page (`importObject.env` in roadfolk.js).
    #[link(wasm_import_module = "env")]
    extern "C" {
        /// Length in bytes of the page's URL query (provided by `web/roadfolk.js`).
        fn roadfolk_query_len() -> u32;
        /// Copies the query into the game's memory at `ptr`.
        fn roadfolk_query_copy(ptr: *mut u8);
        /// Length in bytes of new knob text from the page, or -1 when nothing changed.
        fn roadfolk_tune_len() -> i32;
        /// Copies that text into the game's memory at `ptr`.
        fn roadfolk_tune_take(ptr: *mut u8);
        fn roadfolk_agent_enabled() -> u32;
        fn roadfolk_snapshot(ptr: *const u8, len: usize, positions: *const f32, cols: u32, rows: u32,
            origin_x: f32, origin_y: f32, scale: f32);
    }

    /// Lets the page check that its glue matches this build (miniquad's plugin convention).
    #[no_mangle]
    pub extern "C" fn roadfolk_crate_version() -> u32 {
        5
    }

    pub fn agent_enabled() -> bool {
        // SAFETY: plain import, no arguments.
        unsafe { roadfolk_agent_enabled() != 0 }
    }

    pub fn publish(snapshot: &str, game: &crate::Game, walk: Option<&[macroquad::prelude::Vec2]>) {
        use macroquad::prelude::Vec2;
        let map = &game.world.map;
        let (positions, origin, scale) = match walk {
            Some(screen) => (screen, Vec2::ZERO, 1.),
            None => (&game.node_pos[..], game.view.to_screen(Vec2::ZERO), game.view.z()),
        };
        // SAFETY: roadfolk.js copies both slices synchronously. Vec2 is a repr(C) pair of
        // floats; both views supply one entry per map node.
        assert_eq!(positions.len(), map.len());
        unsafe {
            roadfolk_snapshot(snapshot.as_ptr(), snapshot.len(), positions.as_ptr().cast(),
                map.w, map.h, origin.x, origin.y, scale);
        }
    }

    pub fn tune_text() -> Option<String> {
        // SAFETY: plain imports from roadfolk.js; the buffer is exactly the length it reports.
        let len = usize::try_from(unsafe { roadfolk_tune_len() }).ok()?;
        let mut buf = vec![0u8; len];
        unsafe { roadfolk_tune_take(buf.as_mut_ptr()) };
        String::from_utf8(buf).ok()
    }

    pub fn query() -> Option<String> {
        // SAFETY: both are plain imports from roadfolk.js; the buffer is exactly the length it reports.
        let len = unsafe { roadfolk_query_len() } as usize;
        let mut buf = vec![0u8; len];
        if len > 0 {
            unsafe { roadfolk_query_copy(buf.as_mut_ptr()) };
        }
        String::from_utf8(buf).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::query_args;

    #[test]
    fn query_becomes_arguments() {
        assert_eq!(query_args("demo&seed=7&zoom=2.8"), ["--demo", "--seed", "7", "--zoom", "2.8"]);
        assert_eq!(query_args(""), Vec::<String>::new());
        assert_eq!(query_args("kinds=Mill%2CWell&x=a+b"), ["--kinds", "Mill,Well", "--x", "a b"]);
    }
}
