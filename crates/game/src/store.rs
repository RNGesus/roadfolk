//! What the game keeps between runs, and the few other things that differ between the native and
//! the browser build: files in a data directory natively, `localStorage` in the browser (through
//! `web/roadfolk.js`); the clipboard; the wall clock.
//!
//! Natively the directory is `ROADFOLK_SAVE_DIR` if set, else the platform's data directory:
//! `$XDG_DATA_HOME/roadfolk` (`~/.local/share/roadfolk`) on Linux, `~/Library/Application
//! Support/Roadfolk` on macOS, `%APPDATA%\Roadfolk` on Windows.

/// Seconds since the Unix epoch.
pub fn now() -> f64 {
    macroquad::miniquad::date::now()
}

/// The stored bytes under `key` (a file name such as `slot1.sav`), if any.
pub fn read(key: &str) -> Option<Vec<u8>> {
    imp::read(key)
}

pub fn write(key: &str, data: &[u8]) -> Result<(), String> {
    imp::write(key, data)
}

pub fn remove(key: &str) {
    imp::remove(key)
}

/// Where saves go, for messages ("Saved to ...").
pub fn location() -> String {
    imp::location()
}

/// Put text on the system clipboard (natively right away; in the browser when the page allows it).
pub fn copy_text(text: &str) {
    macroquad::miniquad::window::clipboard_set(text);
    #[cfg(target_arch = "wasm32")]
    imp::copy_text(text);
}

/// Text pasted this frame, if any. Natively that is the clipboard when Ctrl+V (or Shift+Insert) is
/// pressed; in the browser the page's paste event delivers it (it arrives after the key press).
pub fn pasted() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        imp::pasted()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use macroquad::prelude::*;
        let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        if (ctrl && is_key_pressed(KeyCode::V)) || (shift && is_key_pressed(KeyCode::Insert)) {
            macroquad::miniquad::window::clipboard_get()
        } else {
            None
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use std::path::PathBuf;

    fn dir() -> PathBuf {
        let env = |k: &str| {
            std::env::var_os(k)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        if let Some(d) = env("ROADFOLK_SAVE_DIR") {
            return d;
        }
        let base = if cfg!(windows) {
            env("APPDATA").map(|d| d.join("Roadfolk"))
        } else if cfg!(target_os = "macos") {
            env("HOME").map(|h| h.join("Library/Application Support/Roadfolk"))
        } else {
            env("XDG_DATA_HOME")
                .or_else(|| env("HOME").map(|h| h.join(".local/share")))
                .map(|d| d.join("roadfolk"))
        };
        base.unwrap_or_else(|| PathBuf::from("roadfolk-data"))
    }

    pub fn read(key: &str) -> Option<Vec<u8>> {
        std::fs::read(dir().join(key)).ok()
    }

    pub fn write(key: &str, data: &[u8]) -> Result<(), String> {
        let dir = dir();
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("can't create {}: {e}", dir.display()))?;
        // Write next to the old file and swap, so a crash never leaves half a save.
        let path = dir.join(key);
        let tmp = dir.join(format!("{key}.tmp"));
        std::fs::write(&tmp, data).map_err(|e| format!("can't write {}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("can't write {}: {e}", path.display()))
    }

    pub fn remove(key: &str) {
        let _ = std::fs::remove_file(dir().join(key));
    }

    pub fn location() -> String {
        dir().display().to_string()
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    // Imports from the page (`importObject.env` in roadfolk.js).
    #[link(wasm_import_module = "env")]
    unsafe extern "C" {
        /// Looks `key` up in localStorage; returns its length in bytes, or -1 if missing.
        fn roadfolk_store_read(key: *const u8, key_len: u32) -> i32;
        /// Copies the value found by the last `roadfolk_store_read` to `ptr`.
        fn roadfolk_store_take(ptr: *mut u8);
        /// Returns 1 if stored, 0 if the browser refused (full, or storage disabled).
        fn roadfolk_store_write(
            key: *const u8,
            key_len: u32,
            data: *const u8,
            data_len: u32,
        ) -> u32;
        fn roadfolk_store_remove(key: *const u8, key_len: u32);
        fn roadfolk_copy_text(text: *const u8, len: u32);
        /// Length of the oldest paste not yet taken, 0 if none.
        fn roadfolk_paste_len() -> u32;
        fn roadfolk_paste_take(ptr: *mut u8);
    }

    pub fn read(key: &str) -> Option<Vec<u8>> {
        // SAFETY: plain imports from roadfolk.js; the buffer is exactly the length it reported.
        let len = unsafe { roadfolk_store_read(key.as_ptr(), key.len() as u32) };
        if len < 0 {
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        unsafe { roadfolk_store_take(buf.as_mut_ptr()) };
        Some(buf)
    }

    pub fn write(key: &str, data: &[u8]) -> Result<(), String> {
        // SAFETY: plain imports from roadfolk.js reading the given ranges.
        match unsafe {
            roadfolk_store_write(
                key.as_ptr(),
                key.len() as u32,
                data.as_ptr(),
                data.len() as u32,
            )
        } {
            1 => Ok(()),
            _ => Err("the browser refused to store it (storage full or disabled)".into()),
        }
    }

    pub fn remove(key: &str) {
        // SAFETY: plain import from roadfolk.js reading the given range.
        unsafe { roadfolk_store_remove(key.as_ptr(), key.len() as u32) }
    }

    pub fn location() -> String {
        "this browser's storage".into()
    }

    pub fn copy_text(text: &str) {
        // SAFETY: plain import from roadfolk.js reading the given range.
        unsafe { roadfolk_copy_text(text.as_ptr(), text.len() as u32) }
    }

    pub fn pasted() -> Option<String> {
        // SAFETY: plain imports from roadfolk.js; the buffer is exactly the length it reported.
        let len = unsafe { roadfolk_paste_len() } as usize;
        if len == 0 {
            return None;
        }
        let mut buf = vec![0u8; len];
        unsafe { roadfolk_paste_take(buf.as_mut_ptr()) };
        String::from_utf8(buf).ok()
    }
}
