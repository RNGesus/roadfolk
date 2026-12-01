//! Simulation core: no rendering, no engine, no wall-clock time.
//! Everything advances in fixed ticks and is fully deterministic for a given seed + command list.

pub mod economy;
pub mod map;
pub mod regions;
pub mod report;
pub mod rng;
pub mod save;
pub mod scenario;
pub mod world;

pub use economy::*;
pub use map::*;
pub use regions::{Region, RegionId, RegionKind, Regions};
pub use world::*;
