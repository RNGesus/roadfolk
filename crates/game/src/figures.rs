//! What the baked figures (`pixfolk`) share with the game and the walk: the pixel scale, the
//! four facings, the walk cycle, and running bake jobs on every core.

use macroquad::prelude::*;
use vox::nature::WALK_FRAMES;

/// Baked pixels per world pixel (at one voxel per model unit). One voxel step is 4 px across, so a
/// 16-voxel footprint (small building) is about 46 world px wide, like the painted sprites.
pub const PX_PER_WORLD: f32 = 2.75;

/// Facings of a person, by the quarter turn of the model: lower right, lower left, upper left, upper right.
pub const FACINGS: usize = 4;

/// Facing index of a walker heading along `dir` (screen space): lower right (+x), lower left (+y),
/// upper left (-x), upper right (-y), as [`FACINGS`].
pub(crate) fn facing(dir: Vec2) -> usize {
    match (dir.x >= 0.0, dir.y < -0.05) {
        (true, false) => 0,
        (false, false) => 1,
        (false, true) => 2,
        (true, true) => 3,
    }
}

/// The walk phase (0..1 per stride pair: two steps between nodes) of a walker `progress` (0..1)
/// of the way through a step with `left` steps of its path to go after it. The steps left
/// count down by one a step, so the feet alternate on every step, whichever way the road runs
/// (node ids don't: a step can change one by an even number).
pub(crate) fn walk_phase(left: usize, progress: f32) -> f32 {
    ((left % 2) as f32 + progress) / 2.0
}

/// The walk frame at `phase` (0..1 per stride pair); standing still uses the passing pose.
pub(crate) fn walk_frame(moving: bool, phase: f32) -> usize {
    if moving {
        (phase.rem_euclid(1.0) * WALK_FRAMES as f32) as usize % WALK_FRAMES
    } else {
        1
    }
}

/// Runs the jobs one after another, results in order (the browser build has no threads).
#[cfg(target_arch = "wasm32")]
pub(crate) fn parallel<T: Send>(jobs: Vec<Box<dyn FnOnce() -> T + Send + '_>>) -> Vec<T> {
    jobs.into_iter().map(|job| job()).collect()
}

/// Runs the jobs on up to `jobs.len()` cores, results in order.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn parallel<T: Send>(jobs: Vec<Box<dyn FnOnce() -> T + Send + '_>>) -> Vec<T> {
    if jobs.is_empty() {
        return Vec::new();
    }
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(jobs.len());
    let queue = std::sync::Mutex::new(jobs.into_iter().enumerate().collect::<Vec<_>>());
    let done = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let Some((i, job)) = queue.lock().unwrap().pop() else {
                        break;
                    };
                    let r = job();
                    done.lock().unwrap().push((i, r));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, r)| r).collect()
}
