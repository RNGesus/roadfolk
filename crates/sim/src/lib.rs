//! Simulation core: no rendering, no engine, no wall-clock time.
//! Everything advances in fixed ticks and is fully deterministic for a given seed + command list.

pub mod map;
pub mod rng;
pub mod scenario;
pub mod world;

pub use map::*;
pub use world::*;
