//! Behavioural measurement over a real run.
//!
//! The evaluator advances a live simulation in fixed samples, folds the event ring
//! after every sample, and samples each inhabitant on the sample grid. Nothing here
//! writes to authoritative state, so the same seed, scenario and sample grid always
//! produce the same report.

use crate::Error;
use crate::anomaly::{self, BehaviourSample, FailureLoopWatch, ReversalWatch};
use crate::scenario::Scenario;
use serde::{Deserialize, Serialize};
use sim_core::{Act, Payload, Sim, VILLAGE};
use std::collections::{BTreeMap, BTreeSet};

mod evaluate;
mod fabric;
mod hunger;
mod render;
mod replay;
mod report;
mod routine;

pub use evaluate::evaluate;
pub use replay::{fingerprint, resume_fingerprint, state_hash};
pub use report::*;

/// What to run and how finely to observe it.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub seed: u64,
    pub people: usize,
    pub minutes: u64,
    /// Sample grid in simulated minutes. One minute is the only grid that reports
    /// exact activity and leg minutes; coarser grids stay cheap for long soak runs.
    pub chunk: u64,
    pub workers: usize,
    pub scenario: Scenario,
    pub stall_minutes: u64,
    pub loop_threshold: usize,
    pub reversal_threshold: u64,
    /// One inhabitant to report in detail, by content ordinal. The aggregate report is
    /// identical with and without it, so inspecting a life cannot change the world.
    pub focus: Option<usize>,
    /// How often to write down what the focused inhabitant was doing, in simulated
    /// minutes. Zero records nothing, which is the default.
    pub watch_minutes: u64,
    /// The limits the hunger report is judged against.
    pub hunger_bounds: HungerBounds,
    /// Walk-minute cut-offs for the near and middle buckets. `None` takes the
    /// thirds of the village's own home-to-counter walk estimates.
    pub walk_cuts: Option<(u64, u64)>,
    /// The limits the per-day fabric and ecology section is judged against.
    pub fabric_bounds: FabricBounds,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            seed: 42,
            people: VILLAGE,
            minutes: 7 * 1440,
            chunk: 15,
            workers: 1,
            scenario: Scenario::Baseline,
            stall_minutes: 360,
            loop_threshold: 4,
            reversal_threshold: 3,
            focus: None,
            watch_minutes: 0,
            hunger_bounds: HungerBounds::default(),
            walk_cuts: None,
            fabric_bounds: FabricBounds::default(),
        }
    }
}

impl Config {
    pub fn new(seed: u64, people: usize, minutes: u64) -> Self {
        Self {
            seed,
            people,
            minutes,
            ..Default::default()
        }
    }
    pub fn scenario(mut self, scenario: Scenario) -> Self {
        self.scenario = scenario;
        self
    }
    /// Rejects configurations the kernel cannot represent.
    pub fn validate(&self) -> Result<(), Error> {
        if self.people < 15 {
            return Err(Error("the fixture needs at least 15 residents".into()));
        }
        if self.minutes == 0 || self.chunk == 0 || self.chunk > self.minutes {
            return Err(Error(
                "the sample grid must be positive and fit the window".into(),
            ));
        }
        if !matches!(self.workers, 1..=64) {
            return Err(Error("worker count must be between 1 and 64".into()));
        }
        if self.loop_threshold == 0 || self.reversal_threshold == 0 {
            return Err(Error("anomaly thresholds must be positive".into()));
        }
        let bounds = &self.hunger_bounds;
        let share = |value: f64| (0. ..=1.).contains(&value);
        if bounds.max_peak_hunger < 0
            || !share(bounds.max_hungry_morning_share)
            || !share(bounds.max_far_hungry_morning_share)
        {
            return Err(Error(
                "hunger bounds need a non-negative peak and shares from 0 to 1".into(),
            ));
        }
        let fabric = &self.fabric_bounds;
        if !share(fabric.max_tie_density)
            || !share(fabric.max_isolated_share)
            || fabric.min_ties_per_resident < 0.
            || fabric.min_population > fabric.max_population
        {
            return Err(Error(
                "fabric bounds need shares from 0 to 1, a non-negative tie floor and an ordered population range".into(),
            ));
        }
        if self.walk_cuts.is_some_and(|(near, middle)| near > middle) {
            return Err(Error(
                "the near walk cut-off must not pass the middle".into(),
            ));
        }
        if self.focus.is_some_and(|i| i >= self.people) {
            return Err(Error(format!(
                "resident {:?} is outside a {} resident fixture",
                self.focus, self.people
            )));
        }
        Ok(())
    }
}

/// Tracks how the closure rumour moves through the village. A belief is the
/// kernel's own: a resident whose belief names themselves as its source read the
/// sign, and any other source names the resident they heard it from.
#[derive(Clone, Debug, Default)]
struct SpreadWatch {
    seen: Vec<bool>,
    machine: Vec<bool>,
    minute: u64,
    peak: u64,
    peak_same_day: u64,
    peak_hearsay: u64,
    first: Option<u64>,
    last: Option<u64>,
    curve: Vec<SpreadPoint>,
}

impl SpreadWatch {
    fn new(sim: &Sim, residents: usize) -> Self {
        Self {
            seen: vec![false; residents],
            machine: (0..residents)
                .map(|i| sim.state().data.people[i].machine.is_some())
                .collect(),
            ..Default::default()
        }
    }
    fn fold(&mut self, sim: &Sim) {
        let minute = sim.state().clock.now;
        let day = minute / 1440;
        let (mut holders, mut same_day, mut hearsay) = (0u64, 0u64, 0u64);
        for i in 0..self.seen.len() {
            if self.machine[i] {
                continue;
            }
            let Some(belief) = sim.get(i).belief.as_ref() else {
                continue;
            };
            self.seen[i] = true;
            holders += 1;
            if belief.day == day {
                same_day += 1
            }
            if belief.source != i {
                hearsay += 1
            }
        }
        self.peak = self.peak.max(holders);
        self.peak_same_day = self.peak_same_day.max(same_day);
        self.peak_hearsay = self.peak_hearsay.max(hearsay);
        if holders > 0 {
            if self.first.is_none() {
                self.first = Some(minute)
            }
            self.last = Some(minute)
        }
        let fresh = minute / 180 != self.minute / 180;
        self.minute = minute;
        let changed = self
            .curve
            .last()
            .is_none_or(|point| point.holders != holders);
        if (self.curve.is_empty() || (fresh && changed)) && self.curve.len() < 64 {
            self.curve.push(SpreadPoint {
                minute,
                holders,
                same_day,
                hearsay,
            })
        }
    }
    fn finish(&self) -> Spread {
        Spread {
            residents: self.machine.iter().filter(|machine| !**machine).count() as u64,
            ever: self.seen.iter().filter(|seen| **seen).count() as u64,
            peak_holders: self.peak,
            peak_same_day: self.peak_same_day,
            peak_hearsay: self.peak_hearsay,
            first_minute: self.first,
            last_minute: self.last,
            curve: self.curve.clone(),
        }
    }
}

/// How full the kernel's bounded personal memory is.
#[derive(Clone, Debug, Default)]
struct MemoryWatch {
    machine: Vec<bool>,
    residents: u64,
    samples: u64,
    full: u64,
    full_obs: u64,
    memories: u64,
    observations: u64,
    peak_full: u64,
    peak_obs: u64,
}

impl MemoryWatch {
    fn new(sim: &Sim, residents: usize) -> Self {
        Self {
            machine: (0..residents)
                .map(|i| sim.state().data.people[i].machine.is_some())
                .collect(),
            ..Default::default()
        }
    }
    fn fold(&mut self, sim: &Sim) {
        let mut full = 0u64;
        let mut full_obs = 0u64;
        for (i, machine) in self.machine.iter().enumerate() {
            if *machine {
                continue;
            }
            let a = sim.get(i);
            self.memories += a.memories.len() as u64;
            self.observations += a.observations.len() as u64;
            if a.memories.len() >= 32 {
                full += 1
            }
            if a.observations.len() >= 12 {
                full_obs += 1
            }
        }
        let biological = self.machine.iter().filter(|machine| !**machine).count() as u64;
        self.residents = biological;
        self.samples += 1;
        self.full += full;
        self.full_obs += full_obs;
        self.peak_full = self.peak_full.max(full);
        self.peak_obs = self.peak_obs.max(full_obs);
    }
    fn finish(&self) -> Memory {
        let slots = (self.residents * self.samples).max(1);
        Memory {
            residents: self.residents,
            samples: self.samples,
            at_capacity: self.peak_full,
            at_observation_cap: self.peak_obs,
            full_share: self.full as f64 / slots as f64,
            mean_memories: self.memories as f64 / slots as f64,
            mean_observations: self.observations as f64 / slots as f64,
        }
    }
}

/// One inhabitant's own event tally, from the kernel's bounded event ring.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct FocusTally {
    completed: u64,
    failed: u64,
    talks: u64,
    assists: u64,
    travelled: u64,
}

/// Folds the bounded event ring after every sample. The kernel keeps the last 4,096
/// events, so the folder counts any event the ring had to evict mid-sample and reports
/// it instead of quietly presenting a short run.
struct Folder {
    next_event: u64,
    dropped_events: u64,
    failures: BTreeMap<String, u64>,
    social: Social,
    travel: TravelStats,
    anomalies: Anomalies,
    findings: Vec<Finding>,
    truncated: bool,
    loops: Vec<FailureLoopWatch>,
    reversals: Vec<ReversalWatch>,
    partners: Vec<BTreeSet<usize>>,
    focus: Option<usize>,
    tally: FocusTally,
    spread: SpreadWatch,
    memory: MemoryWatch,
    settlement: Vec<String>,
    home: Vec<usize>,
    limit: usize,
}

impl Folder {
    fn new(
        sim: &Sim,
        settlement: &[String],
        home: &[usize],
        residents: usize,
        limit: usize,
        focus: Option<usize>,
    ) -> Self {
        Self {
            next_event: sim.state().stats.events + 1,
            dropped_events: 0,
            failures: BTreeMap::new(),
            social: Social::default(),
            travel: TravelStats::default(),
            anomalies: Anomalies::default(),
            findings: vec![],
            truncated: false,
            loops: vec![FailureLoopWatch::default(); residents],
            reversals: vec![ReversalWatch::default(); residents],
            partners: vec![BTreeSet::new(); residents],
            focus,
            tally: FocusTally::default(),
            spread: SpreadWatch::new(sim, residents),
            memory: MemoryWatch::new(sim, residents),
            settlement: settlement.to_vec(),
            home: home.to_vec(),
            limit,
        }
    }
    fn fold(&mut self, sim: &Sim, cfg: &Config) {
        let total = sim.state().stats.events;
        self.spread.fold(sim);
        self.memory.fold(sim);
        let next = self.next_event;
        if let Some(first) = sim.state().events.front().map(|e| e.id)
            && first > next
        {
            self.dropped_events += first - next
        }
        for event in sim.state().events.iter().filter(|e| e.id >= next) {
            let i = event.actor;
            // Tourists are appended after the resident roster. Their events
            // still advance the cursor but do not enter resident diagnostics.
            let residents = self.home.len();
            if i >= residents {
                continue;
            }
            let focused = self.focus == Some(i);
            if event.kind == "failed" {
                if focused {
                    self.tally.failed += 1
                }
                *self.failures.entry(event.detail.clone()).or_default() += 1;
                if self.loops[i].failed(cfg.loop_threshold) {
                    self.anomalies.failure_loops += 1;
                    self.note(
                        "failure loop",
                        i,
                        event.time,
                        format!(
                            "{} consecutive failures, the last one: {}",
                            cfg.loop_threshold, event.detail
                        ),
                    );
                }
                continue;
            }
            let Payload::Activity { act, .. } = event.payload else {
                // Housework done together is contact, as an accepted favor is.
                if let Payload::Chore {
                    with: Some(peer), ..
                } = event.payload
                    && peer < residents
                {
                    self.partners[i].insert(peer);
                    self.partners[peer].insert(i);
                }
                match event.kind.as_str() {
                    "accepted" => {
                        self.social.interrupted += 1;
                        if let Some(peer) = event.peer.filter(|&peer| peer < residents) {
                            self.partners[i].insert(peer);
                            self.partners[peer].insert(i);
                        }
                    }
                    "declined" => self.social.declined += 1,
                    "share" => self.social.reports += 1,
                    _ => {}
                }
                continue;
            };
            self.loops[i].completed();
            if focused {
                self.tally.completed += 1;
                match act {
                    Act::Talk => self.tally.talks += 1,
                    Act::Assist => self.tally.assists += 1,
                    Act::Travel => self.tally.travelled += 1,
                    _ => {}
                }
            }
            if self.reversals[i].completed(act, event.room, cfg.reversal_threshold) {
                self.anomalies.reversals += 1;
                self.note(
                    "oscillating",
                    i,
                    event.time,
                    format!(
                        "reversed between the same two plans {} times",
                        cfg.reversal_threshold
                    ),
                );
            }
            match act {
                Act::Talk => self.social.talk += 1,
                Act::Assist => self.social.assist += 1,
                Act::Travel => self.travel.legs += 1,
                _ => {}
            }
        }
        self.next_event = total + 1;
    }
    fn note(&mut self, kind: &str, resident: usize, minute: u64, detail: String) {
        if self.findings.len() >= self.limit {
            self.truncated = true;
            return;
        }
        self.findings.push(Finding {
            kind: kind.into(),
            resident: Some(resident),
            settlement: Some(self.settlement[self.home[resident]].clone()),
            minute,
            detail,
        });
    }
}

impl Folder {
    fn check_activities(&mut self, i: usize, minutes: u64, done: &BTreeMap<Act, u64>) {
        let missing = anomaly::starved(false, done);
        if !missing.is_empty() {
            self.anomalies.starved_residents += 1;
            self.note(
                "starved activity",
                i,
                minutes,
                format!(
                    "never attempted {} in the window",
                    missing
                        .iter()
                        .map(|act| format!("{act:?}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            );
        }
        let sociable = done.get(&Act::Talk).copied().unwrap_or_default()
            + done.get(&Act::Assist).copied().unwrap_or_default();
        if anomaly::isolated(false, sociable) {
            self.anomalies.isolated_residents += 1;
            self.note(
                "isolated",
                i,
                minutes,
                "completed no conversation in the window".into(),
            );
        }
    }
}
