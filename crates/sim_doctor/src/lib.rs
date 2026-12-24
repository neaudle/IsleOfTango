//! Behavioural evaluation and causal diagnostics for the simulation kernel.
//!
//! The crate is a read-only consumer of the public kernel API. It runs a scenario the
//! same way an observer would, measures what the inhabitants actually did, and turns
//! the kernel's own events and needs into findings an operator can act on. Nothing
//! here writes to authoritative state, so measuring a world never changes it.
//!
//! Measurement is sampled on a fixed grid and every anomaly detector is a pure
//! function of kernel data, so a seed, a scenario and a sample grid always reproduce
//! the same report.

pub mod anomaly;
pub mod compare;
pub mod metrics;
pub mod scenario;

pub use anomaly::{
    BehaviourSample, FailureLoopWatch, ReversalWatch, expected_acts, isolated, stalled, starved,
};
pub use metrics::{
    Anomalies, BeliefFocus, Checks, Config, Explanation, Finding, FindingChange, KernelCost,
    LifeChange, Memory, MetricChange, Moment, Report, ResidentFocus, ResidentRoutine, RoutineHour,
    SettlementNeeds, Social, SocialGraph, Spread, SpreadPoint, TravelStats, Variety, evaluate,
    fingerprint, resume_fingerprint, state_hash,
};
pub use metrics::{
    BoundCheck, FabricBounds, FabricDay, FabricReport, HungerBounds, HungerReport, MorningBucket,
    ResidentHunger,
};
pub use scenario::Scenario;

use std::fmt::{self, Display, Formatter};

/// A harness problem: a bad configuration, unreadable content, or a rejected restore.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(pub String);

impl Display for Error {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<String> for Error {
    fn from(text: String) -> Self {
        Self(text)
    }
}

impl From<&str> for Error {
    fn from(text: &str) -> Self {
        Self(text.into())
    }
}

pub type Result<T> = std::result::Result<T, Error>;
