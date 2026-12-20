# miniquad 0.4.11, patched for Roadfolk

Used through `[patch.crates-io]` in the workspace `Cargo.toml`. Off-screen screenshots use
headless Weston to draw on the GPU (see `rerun_on_gpu` in `crates/game/src/main.rs`).
Roadfolk patches `src/native/linux_wayland.rs` and `src/native/egl.rs` for this path.

- Skip `init_data_device` and `init_pointer_context` when the compositor offers no seat.
- Wait for the globals with `wl_display_roundtrip` instead of two dispatches.
- On a compositor without a seat, prefer the first matching 24-bit depth configuration.
  Keep the 16-bit minimum in `eglChooseConfig`. If no 24-bit match is available, take
  the first matching 16-bit configuration, then the first driver result as before.
  Other EGL callers keep their original 16-bit preference.

To check the result, inspect `EGL_DEPTH_SIZE` on the selected `config` in
`create_egl_context_with_depth` using `eglGetConfigAttrib`. The requested minimum alone
doesn't tell you what depth buffer was selected. Compare the lower walls, parapets and
window trim from a fixed street camera.

```sh
cargo run --release --locked -p roadfolk -- --demo --seed 7 --warmup 9600 --walk \
    --look-at 32,32 --circle 20,3.8 --look-up 12 --size 1600x1000 --screenshot target/wall.png
```

The [matched crops](../../docs/concepts/capture-depth/wall.png) show the same game at
16 and 24 bits on an AMD Radeon. Both configurations had RGBA8 colour and two samples.
The first three rows use the castle camera above with `--circle 6,5.75 --look-up 7`,
`--circle -29,4.6 --look-up 6` and the command as written. The last uses
`--look-at 33,33 --circle 0,1.35 --look-up -6`.

Two upstream warnings are fixed too, since a path dependency's warnings show in our clippy runs
(crates.io ones are silenced): `set_or_replace_display` in `src/lib.rs` is built for Android only,
its one caller, and `src/native/linux_x11/clipboard.rs` reads `MESSAGE` through `addr_of!`
instead of a shared reference to the `static mut`.

To see the change: `diff -r ~/.cargo/registry/src/*/miniquad-0.4.11 vendor/miniquad`.
