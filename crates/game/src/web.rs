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
        match (
            b[i],
            b.get(i + 1).copied().and_then(hex),
            b.get(i + 2).copied().and_then(hex),
        ) {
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
mod landmarks;
#[cfg(any(target_arch = "wasm32", test))]
mod placement;
#[cfg(target_arch = "wasm32")]
pub use browser::agent_enabled;

/// The `?agent` observer, called once per frame after the frame's simulation steps. It publishes a
/// snapshot at most four times a second. Requests from the page (`window.roadfolk.save()` and
/// `fullState()`) only set a bit in `roadfolk.js`; one import call per frame reads and clears them,
/// and they are answered in the same frame, so an export always holds whole ticks. The page's
/// focus (`window.roadfolk.focus()`) only changes what the snapshot lists, never the world.
///
/// The bread-pod planner (`sim::pods::Planner`, the snapshot's `podPlan`) starts on the first
/// frame outside the menu, on a copy of the world as it is then, and again whenever the world's
/// seed changes. It works through [`PLAN_BUDGET`] ticks' worth each frame until it has a plan,
/// then keeps it: building doesn't change it.
///
/// The snapshot's `regions` and `ruins` are built once per world and kept (see `landmarks`).
#[cfg(target_arch = "wasm32")]
pub fn observer() -> impl FnMut(&crate::menu::App) {
    let mut next = 0.0;
    let mut pods: Option<(u64, u64, sim::pods::Planner)> = None;
    let mut marks: Option<landmarks::Landmarks> = None;
    move |app| {
        let now = crate::clock::now();
        let asked = browser::requests();
        let game = &app.game;
        if app.panel().is_none() && pods.as_ref().is_none_or(|p| p.0 != game.world.seed) {
            pods = Some((
                game.world.seed,
                game.world.tick,
                sim::pods::Planner::new(&game.world),
            ));
        }
        if let Some((_, _, planner)) = &mut pods {
            planner.step(PLAN_BUDGET);
        }
        if asked & browser::SAVE != 0 {
            let world = &game.world;
            // Numbers only (see `agent`); the seed as a string, since a u64 doesn't fit a JS number.
            let meta = format!(
                r#"{{"tick":{},"seed":"{}","buildings":{},"roads":{},"flags":{}}}"#,
                world.tick,
                world.seed,
                world.buildings.len(),
                world.roads.len(),
                world.flags.len()
            );
            browser::saved(&meta, &world.to_bytes());
        }
        let full = asked & browser::FULL_STATE != 0;
        if full || now >= next {
            let walk = game.walk.as_ref().map(|w| w.agent_positions(&game.world));
            let focus = browser::focus()
                .and_then(|n| crate::walk::steering::Focus::parse(&game.world.map, &n));
            let plan = pods
                .as_ref()
                .map(|(_, tick, planner)| agent::pod_plan(&game.world, *tick, planner));
            if marks
                .as_ref()
                .is_none_or(|m| m.key != landmarks::Landmarks::key(&game.world))
            {
                marks = Some(landmarks::Landmarks::new(&game.world, &game.regions));
            }
            let snapshot = agent::snapshot(
                app,
                full,
                focus.as_ref(),
                plan.as_deref(),
                marks.as_ref().unwrap(),
            );
            browser::publish(&snapshot, game, walk.as_deref());
            next = now + 0.25;
        }
    }
}

/// Planner work per frame, in simulation ticks (a layout build counts as 1,000): a few
/// milliseconds, so `?agent` pages keep their frame rate while planning.
#[cfg(target_arch = "wasm32")]
const PLAN_BUDGET: u32 = 600;

#[cfg(target_arch = "wasm32")]
mod browser {
    // Imports from the page (`importObject.env` in roadfolk.js).
    #[link(wasm_import_module = "env")]
    unsafe extern "C" {
        /// Length in bytes of the page's URL query (provided by `web/roadfolk.js`).
        fn roadfolk_query_len() -> u32;
        /// Copies the query into the game's memory at `ptr`.
        fn roadfolk_query_copy(ptr: *mut u8);
        /// Length in bytes of new knob text from the page, or -1 when nothing changed.
        fn roadfolk_tune_len() -> i32;
        /// Copies that text into the game's memory at `ptr`.
        fn roadfolk_tune_take(ptr: *mut u8);
        fn roadfolk_agent_enabled() -> u32;
        fn roadfolk_snapshot(
            ptr: *const u8,
            len: usize,
            positions: *const f32,
            cols: u32,
            rows: u32,
            origin_x: f32,
            origin_y: f32,
            scale: f32,
        );
        /// The page's pending requests as [`SAVE`] | [`FULL_STATE`] bits; reading clears them.
        fn roadfolk_agent_requests() -> u32;
        /// Answers a save request: JSON about the world, then its [`sim::World::to_bytes`] bytes.
        fn roadfolk_saved(meta: *const u8, meta_len: usize, data: *const u8, data_len: usize);
        /// Copies the page's focus (`window.roadfolk.focus`) as up to `cap` numbers to `ptr`:
        /// near column and row, then target columns and rows. Returns how many, or -1 for none.
        fn roadfolk_agent_focus(ptr: *mut i32, cap: u32) -> i32;
    }

    /// Most numbers a focus holds: its point and 31 targets.
    const FOCUS_CAP: usize = 64;

    pub fn focus() -> Option<Vec<i32>> {
        let mut buf = vec![0i32; FOCUS_CAP];
        // SAFETY: roadfolk.js writes at most `cap` aligned i32s into the buffer.
        let len =
            usize::try_from(unsafe { roadfolk_agent_focus(buf.as_mut_ptr(), FOCUS_CAP as u32) })
                .ok()?;
        buf.truncate(len.min(FOCUS_CAP));
        Some(buf)
    }

    /// `window.roadfolk.save()` is waiting for the world's bytes.
    pub const SAVE: u32 = 1;
    /// `window.roadfolk.fullState()` is waiting for a snapshot with road geometry.
    pub const FULL_STATE: u32 = 2;

    /// Lets the page check that its glue matches this build (miniquad's plugin convention).
    // SAFETY: This is the sole export using the roadfolk plugin's version symbol.
    #[unsafe(no_mangle)]
    pub extern "C" fn roadfolk_crate_version() -> u32 {
        7
    }

    pub fn requests() -> u32 {
        // SAFETY: plain import, no arguments.
        unsafe { roadfolk_agent_requests() }
    }

    pub fn saved(meta: &str, data: &[u8]) {
        // SAFETY: roadfolk.js copies both ranges synchronously.
        unsafe { roadfolk_saved(meta.as_ptr(), meta.len(), data.as_ptr(), data.len()) }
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
            None => (
                &game.node_pos[..],
                game.view.to_screen(Vec2::ZERO),
                game.view.z(),
            ),
        };
        // SAFETY: roadfolk.js copies both slices synchronously. Vec2 is a repr(C) pair of
        // floats; both views supply one entry per map node.
        assert_eq!(positions.len(), map.len());
        unsafe {
            roadfolk_snapshot(
                snapshot.as_ptr(),
                snapshot.len(),
                positions.as_ptr().cast(),
                map.w,
                map.h,
                origin.x,
                origin.y,
                scale,
            );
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
        assert_eq!(
            query_args("demo&seed=7&zoom=2.8"),
            ["--demo", "--seed", "7", "--zoom", "2.8"]
        );
        assert_eq!(query_args(""), Vec::<String>::new());
        assert_eq!(
            query_args("kinds=Mill%2CWell&x=a+b"),
            ["--kinds", "Mill,Well", "--x", "a b"]
        );
        let (args, errors) = crate::args::Args::parse(query_args("seed=7&map-size=128"));
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(args.map_size, Some(128));
    }
}
