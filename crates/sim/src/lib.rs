//! Simulation core: no rendering, no engine, no wall-clock time.
//! Everything advances in fixed ticks and is fully deterministic for a given seed + command list.

pub mod economy;
pub mod map;
pub mod metrics;
pub mod pods;
pub mod regions;
pub mod report;
pub mod rng;
pub mod ruins;
pub mod save;
pub mod scenario;
pub mod world;

pub use economy::*;
pub use map::*;
pub use metrics::{
    FlagSnapshot, FlowState, IssueKind, IssueSeverity, SettlementIssue, SupplyIssue, TransportMetrics,
    TransportSummary, WareSupplyDiagnosis,
};
pub use regions::{Region, RegionId, RegionKind, Regions};
pub use ruins::{Ruin, RuinKind, Ruins};
pub use world::*;
