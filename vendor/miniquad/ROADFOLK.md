# miniquad 0.4.11, patched for Roadfolk

Used through `[patch.crates-io]` in the workspace `Cargo.toml`. Identical to the crates.io release
except `src/native/linux_wayland.rs` (and two warning fixes, below), so a window opens on a
headless `weston` (no seat), which off-screen screenshots use to draw on the GPU (see
`rerun_on_gpu` in `crates/game/src/main.rs`):

- skips `init_data_device` and `init_pointer_context` when the compositor offers no seat;
- waits for the globals with `wl_display_roundtrip` instead of two dispatches.

Two upstream warnings are fixed too, since a path dependency's warnings show in our clippy runs
(crates.io ones are silenced): `set_or_replace_display` in `src/lib.rs` is built for Android only,
its one caller, and `src/native/linux_x11/clipboard.rs` reads `MESSAGE` through `addr_of!`
instead of a shared reference to the `static mut`.

To see the change: `diff -r ~/.cargo/registry/src/*/miniquad-0.4.11 vendor/miniquad`.
