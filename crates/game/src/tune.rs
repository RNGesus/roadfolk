//! Live knobs for the art: the numbers in `assets/tune.txt`, which the game can re-read while it
//! runs, so an effect is tuned by eye instead of by rebuilding (see `docs/art-review.md`).
//!
//! - The file is built in, so every build starts from the committed values.
//! - `--tune [FILE]` re-reads FILE (default `assets/tune.txt`) whenever it changes.
//! - In the browser, `?tune` makes `web/roadfolk.js` poll the dev server's `tune.txt` and hand
//!   each change to the game. The `/tune.html` page of `tools/web-dev.py` edits it with sliders.
//!
//! A line is `key = value`, anything after `#` a comment (the sliders read `# min..max` there).

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

/// The committed knobs.
pub const BUILT_IN: &str = include_str!("../../../assets/tune.txt");

fn table() -> &'static RwLock<HashMap<String, f32>> {
    static TABLE: OnceLock<RwLock<HashMap<String, f32>>> = OnceLock::new();
    TABLE.get_or_init(|| RwLock::new(parse(BUILT_IN).into_iter().collect()))
}

/// The `key = value` pairs of a knob file. Lines that aren't one are skipped.
pub fn parse(text: &str) -> Vec<(String, f32)> {
    text.lines()
        .filter_map(|line| {
            let line = line.split('#').next()?;
            let (key, value) = line.split_once('=')?;
            let value = value.trim().parse::<f32>().ok().filter(|v| v.is_finite())?;
            Some((key.trim().to_owned(), value))
        })
        .collect()
}

/// The knob `key`. A key missing from the file is a bug: it panics in debug builds and tests,
/// and reads 0 in release.
pub fn get(key: &str) -> f32 {
    let value = table().read().ok().and_then(|t| t.get(key).copied());
    if value.is_none() && (cfg!(test) || cfg!(debug_assertions)) {
        panic!("no knob {key:?} in assets/tune.txt");
    }
    value.unwrap_or(0.0)
}

/// Takes the knobs of `text` over the current ones (keys it lacks keep their value).
pub fn load(text: &str) {
    if let Ok(mut t) = table().write() {
        t.extend(parse(text));
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod source {
    use std::{path::PathBuf, sync::Mutex, time::SystemTime};

    /// The file `--tune` watches, and when it last changed.
    pub static WATCHED: Mutex<Option<(PathBuf, Option<SystemTime>)>> = Mutex::new(None);
}

/// Watches `path` for changes (`--tune`), loading it now. Natively only; in the browser the page
/// polls the server.
pub fn watch(path: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Ok(mut w) = source::WATCHED.lock() {
            *w = Some((path.into(), None));
        }
        poll();
    }
    #[cfg(target_arch = "wasm32")]
    let _ = path;
}

/// Loads the knobs again if their file changed since the last look. Call once a frame.
pub fn poll() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let Ok(mut w) = source::WATCHED.lock() else {
            return;
        };
        let Some((path, seen)) = w.as_mut() else {
            return;
        };
        let modified = std::fs::metadata(&*path).and_then(|m| m.modified()).ok();
        if modified.is_some() && modified != *seen {
            *seen = modified;
            match std::fs::read_to_string(&*path) {
                Ok(text) => load(&text),
                Err(e) => eprintln!("--tune: cannot read {}: {e}", path.display()),
            }
        }
    }
    #[cfg(target_arch = "wasm32")]
    if let Some(text) = crate::web::tune_text() {
        load(&text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_values_and_skips_comments() {
        let knobs = parse(
            "# a comment\nring.alpha = 0.25   # 0..1  opacity\n\nbad line\nring.rise=28\nnan = NaN\n",
        );
        assert_eq!(
            knobs,
            [
                ("ring.alpha".to_owned(), 0.25),
                ("ring.rise".to_owned(), 28.0)
            ]
        );
    }

    #[test]
    fn the_built_in_file_has_a_range_for_every_knob() {
        for line in BUILT_IN
            .lines()
            .filter(|l| l.contains('=') && !l.trim_start().starts_with('#') && !l.starts_with('@'))
        {
            let (knob, note) = line
                .split_once('#')
                .unwrap_or_else(|| panic!("no `# min..max` on {line:?}"));
            let (min, max) = note
                .split_whitespace()
                .next()
                .and_then(|r| r.split_once(".."))
                .unwrap_or_else(|| panic!("no `min..max` on {line:?}"));
            let (min, max): (f32, f32) = (min.parse().unwrap(), max.parse().unwrap());
            let value: f32 = knob.split_once('=').unwrap().1.trim().parse().unwrap();
            assert!(
                min < max && (min..=max).contains(&value),
                "{line:?} out of its range"
            );
        }
    }
}
