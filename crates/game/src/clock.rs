//! Frame time for simulation, input and rendering. Native captures start at zero and tick
//! exactly once per frame, even when GPU readback or a slow renderer holds up the loop.
use macroquad::time::{get_frame_time, get_time};

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    static CAPTURE_FRAME: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}

const HZ: f64 = 60.0;

pub fn set_capture_frame(frame: u32) {
    #[cfg(not(target_arch = "wasm32"))]
    CAPTURE_FRAME.set(Some(frame));
    #[cfg(target_arch = "wasm32")]
    let _ = frame;
}

/// The fixed timestamp, if recording. For clocks that otherwise need calendar time (e.g.
/// seeding the New Game dialog), not Macroquad's time since launch.
pub fn capture_time() -> Option<f64> {
    #[cfg(not(target_arch = "wasm32"))]
    return CAPTURE_FRAME.get().map(|frame| f64::from(frame) / HZ);
    #[cfg(target_arch = "wasm32")]
    None
}

pub fn now() -> f64 {
    capture_time().unwrap_or_else(get_time)
}

pub fn dt() -> f32 {
    if capture_time().is_some() {
        (1.0 / HZ) as f32
    } else {
        get_frame_time()
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn capture_time_comes_from_frame_not_elapsed_time() {
        assert_eq!(capture_time(), None);
        set_capture_frame(0);
        assert_eq!(now(), 0.0);
        assert_eq!(dt(), 1.0 / 60.0);
        set_capture_frame(90);
        assert_eq!(now(), 1.5);
        assert_eq!(dt(), 1.0 / 60.0);
    }
}
