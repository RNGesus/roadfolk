# miniquad 0.4.11, patched for Roadfolk

Used through `[patch.crates-io]` in the workspace `Cargo.toml`. Identical to the crates.io release
except `src/native/linux_wayland.rs`, so a window opens on a headless `weston` (no seat), which
off-screen screenshots use to draw on the GPU (see `rerun_on_gpu` in `crates/game/src/main.rs`):

- skips `init_data_device` and `init_pointer_context` when the compositor offers no seat;
- waits for the globals with `wl_display_roundtrip` instead of two dispatches.

To see the change: `diff -r ~/.cargo/registry/src/*/miniquad-0.4.11 vendor/miniquad`.
