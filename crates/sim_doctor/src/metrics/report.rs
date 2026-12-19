//! Serializable diagnostic records. Preserve field names for saved comparisons.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct KernelCost {
    pub advance_ms: u64,
    pub resident_minutes: u64,
    pub actions_per_1k_resident_minutes: f64,
    pub evaluate_us_per_decision: f64,
    pub commit_us_per_decision: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SettlementNeeds {
    pub settlement: String,
    pub residents: usize,
    pub peak_hunger: i32,
    pub mean_hunger: f64,
    pub peak_fatigue: i32,
    pub peak_strain: i32,
    pub peak_cold: i32,
    pub hunger_minutes: u64,
    pub unmet_meals: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TravelStats {
    pub legs: u64,
    pub granularity_minutes: u64,
    pub minutes_min: u64,
    pub minutes_mean: f64,
    pub minutes_max: u64,
    pub longest_leg: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Social {
    pub talk: u64,
    pub assist: u64,
    pub declined: u64,
    pub interrupted: u64,
    pub trust_changes: u64,
    pub reports: u64,
    pub reroutes: u64,
}

/// Shape of a settlement's day, sampled one hour at a time. Minutes are summed
/// across every resident, so a share is the minutes divided by the samples.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RoutineHour {
    pub settlement: String,
    pub hour: u32,
    pub samples: u64,
    pub asleep: u64,
    pub working: u64,
    pub travelling: u64,
    pub at_home: u64,
    pub at_work: u64,
}

/// How far the closure rumour had spread at one point in the window. `holders`
/// counts residents that currently carry a belief, `same_day` the ones whose
/// belief is dated today, and `hearsay` the ones that heard it from somebody else.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpreadPoint {
    pub minute: u64,
    pub holders: u64,
    pub same_day: u64,
    pub hearsay: u64,
}

/// The spread of the closure rumour across the window. `curve` is sampled at most
/// once every three simulated hours, so a long run cannot grow the report without
/// bound.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Spread {
    pub residents: u64,
    pub ever: u64,
    pub peak_holders: u64,
    pub peak_same_day: u64,
    pub peak_hearsay: u64,
    pub first_minute: Option<u64>,
    pub last_minute: Option<u64>,
    pub curve: Vec<SpreadPoint>,
}

/// The shape of the bond network at the end of the window. Bond counts are
/// directed. Mutual bonds count distinct pairs with positive trust in both
/// directions. Mean strength uses the positive part of directed trust.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SocialGraph {
    pub bonds: u64,
    pub mutual_bonds: u64,
    pub mean_strength: f64,
    pub strongest: i32,
    pub bondless: u64,
    pub mean_partners: f64,
    #[serde(default)]
    pub outstanding_favors: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Anomalies {
    pub stall_episodes: u64,
    pub failure_loops: u64,
    pub reversals: u64,
    pub starved_residents: u64,
    pub isolated_residents: u64,
}

/// One diagnostic finding. Resident indexes are content ordinals, so a finding can be
/// read back against the fixture without exporting personal content.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Finding {
    pub kind: String,
    pub resident: Option<usize>,
    pub settlement: Option<String>,
    pub minute: u64,
    pub detail: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Checks {
    pub replay_identical: bool,
    pub worker_identical: bool,
    pub resume_identical: bool,
}

/// Everything one measured run says about how the world behaved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub scenario: String,
    pub scenario_summary: String,
    pub seed: u64,
    pub people: usize,
    pub minutes: u64,
    pub settlements: usize,
    pub sample_minutes: u64,
    pub state_hash: String,
    pub kernel: KernelCost,
    pub completions: u64,
    pub decisions: u64,
    pub crossings: u64,
    pub failures: BTreeMap<String, u64>,
    pub activity_minutes: BTreeMap<String, u64>,
    pub activity_share: BTreeMap<String, f64>,
    pub routine: Vec<RoutineHour>,
    pub needs: Vec<SettlementNeeds>,
    pub travel: TravelStats,
    pub social: Social,
    pub bonds: SocialGraph,
    pub spread: Spread,
    pub memory: Memory,
    pub shapes: Vec<ResidentRoutine>,
    pub variety: Variety,
    pub anomalies: Anomalies,
    pub dropped_events: u64,
    pub findings: Vec<Finding>,
    pub findings_truncated: bool,
    pub focus: Option<ResidentFocus>,
    pub checks: Checks,
    /// Structural invariants the world broke during the window (`Sim::audit`),
    /// at most 64. Empty in a sound world.
    #[serde(default)]
    pub invariants: Vec<sim_core::Violation>,
    /// Per-resident hunger, morning episodes by home-to-counter distance, and the
    /// bounds a long run is judged against. Absent in reports from older builds.
    #[serde(default)]
    pub hunger: HungerReport,
    /// Per-day tie counts, tie strength, isolated residents and wildlife head
    /// counts, with runaway and collapsed values flagged. Absent in older reports.
    #[serde(default)]
    pub fabric: FabricReport,
}

/// The limits the social fabric and the island's wildlife are judged against. They
/// are the doctor's yardstick, not kernel rules.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FabricBounds {
    /// Fewer directed ties per biological resident than this is a collapsed fabric.
    pub min_ties_per_resident: f64,
    /// A share of all possible directed pairs above this is a runaway fabric.
    pub max_tie_density: f64,
    /// A larger share of residents with no tie at all is flagged.
    pub max_isolated_share: f64,
    /// A species below this head count has collapsed (the kernel floors it at 10).
    pub min_population: u32,
    /// A species above this has run away (the kernel caps it at 1250).
    pub max_population: u32,
}

impl Default for FabricBounds {
    fn default() -> Self {
        Self {
            min_ties_per_resident: 0.5,
            max_tie_density: 0.9,
            max_isolated_share: 0.25,
            min_population: 20,
            max_population: 1250,
        }
    }
}

/// One day's reading of the fabric and the wildlife, taken at the end of the day.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FabricDay {
    /// One-based day of the window.
    pub day: u64,
    pub minute: u64,
    /// Directed bonds with positive trust between biological residents.
    pub ties: u64,
    /// Ties by trust: weak (1 to 13), steady (14 to 26) and strong (27 to 40).
    pub strength: [u64; 3],
    pub mean_strength: f64,
    /// Biological residents with no tie to or from anybody.
    pub isolated: u64,
    /// Head counts by `sim_core::ecology::SPECIES`.
    pub wildlife: [u32; 4],
    pub flags: Vec<String>,
}

/// Every day's reading and whether any value broke a bound.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FabricReport {
    pub residents: u64,
    pub days: Vec<FabricDay>,
    pub flagged_days: u64,
    pub bounds: FabricBounds,
    pub pass: bool,
}

/// The limits a long run's hunger is judged against. They are the doctor's own
/// yardstick, not kernel rules: a run that breaks one is reported, never altered.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HungerBounds {
    /// The highest hunger any biological resident may reach in a sample.
    pub max_peak_hunger: i32,
    /// The largest share of all mornings in which a resident went hungry before
    /// their first meal.
    pub max_hungry_morning_share: f64,
    /// The same share, for residents whose home is in the far bucket.
    pub max_far_hungry_morning_share: f64,
}

impl Default for HungerBounds {
    fn default() -> Self {
        Self {
            max_peak_hunger: 900,
            max_hungry_morning_share: 0.10,
            max_far_hungry_morning_share: 0.15,
        }
    }
}

/// One resident's hunger over the window, by content ordinal. `counter_minutes` is
/// the kernel's own walk estimate from home to the nearest serving counter, taken
/// once before the first advance; `None` means the kernel finds no route, and such a
/// home is counted as far.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ResidentHunger {
    pub resident: usize,
    pub settlement: String,
    pub home_room: usize,
    pub counter_room: Option<usize>,
    pub counter_minutes: Option<u64>,
    /// `near`, `middle` or `far`.
    pub bucket: String,
    pub peak_hunger: i32,
    pub samples: u64,
    /// Samples in which hunger was above the kernel's hunger threshold.
    pub hungry_samples: u64,
    /// Wakings from sleep in the window.
    pub mornings: u64,
    /// Mornings in which hunger passed the threshold between waking and the first
    /// meal, or before the window ended with no meal yet.
    pub hungry_mornings: u64,
    /// Sampled minutes spent above the threshold in those mornings.
    pub morning_hunger_minutes: u64,
    pub peak_morning_hunger: i32,
}

/// Morning hunger for every home in one distance bucket.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MorningBucket {
    pub bucket: String,
    pub residents: u64,
    /// The shortest and longest walk estimate in the bucket. A home without a
    /// route has no estimate and does not move these.
    pub minutes_min: Option<u64>,
    pub minutes_max: Option<u64>,
    pub mornings: u64,
    pub hungry_mornings: u64,
    pub morning_hunger_minutes: u64,
    pub hungry_share: f64,
    pub peak_hunger: i32,
}

/// One bound and whether the run kept it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BoundCheck {
    pub name: String,
    pub limit: f64,
    pub value: f64,
    pub pass: bool,
}

/// Year-scale hunger: per-resident peaks, hungry samples and morning episodes,
/// the three distance buckets, and pass or fail against `bounds`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HungerReport {
    /// The kernel's hunger threshold: a sample counts as hungry above it.
    pub threshold: i32,
    /// Homes at or under `near_max_minutes` are near, at or under
    /// `middle_max_minutes` middle, and the rest far.
    pub near_max_minutes: u64,
    pub middle_max_minutes: u64,
    pub residents: Vec<ResidentHunger>,
    /// Always `near`, `middle` and `far`, in that order.
    pub buckets: Vec<MorningBucket>,
    pub peak_hunger: i32,
    pub hungry_samples: u64,
    pub mornings: u64,
    pub hungry_mornings: u64,
    pub hungry_morning_share: f64,
    pub bounds: HungerBounds,
    pub checks: Vec<BoundCheck>,
    pub pass: bool,
}

/// One metric two runs disagree about.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MetricChange {
    pub metric: String,
    pub before: f64,
    pub after: f64,
}

impl MetricChange {
    pub fn delta(&self) -> f64 {
        self.after - self.before
    }

    /// The move relative to the earlier run. A metric that starts at zero has no
    /// meaningful relative move, so a value that appears from nothing reads as
    /// infinite rather than as a lucky small percentage.
    pub fn relative(&self) -> f64 {
        if self.before == 0. {
            f64::INFINITY
        } else {
            self.delta() / self.before.abs()
        }
    }
}

/// One kind of finding, owned by one inhabitant, counted in both runs. Findings are
/// counted per resident on purpose: the total count is the same when a stall moves
/// from one inhabitant to another, so only the per-resident view shows the move.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindingChange {
    pub kind: String,
    pub resident: Option<usize>,
    pub before: u64,
    pub after: u64,
    /// What the kernel was doing at the time, from whichever run reports the finding.
    pub detail: String,
}

impl FindingChange {
    pub fn delta(&self) -> i64 {
        self.after as i64 - self.before as i64
    }

    /// True when the finding is only in the later run.
    pub fn is_new(&self) -> bool {
        self.before == 0
    }

    /// True when the finding is only in the earlier run, so the change removed it.
    pub fn is_gone(&self) -> bool {
        self.after == 0
    }
}

/// Where two runs of the same focused inhabitant diverged. The metric diff says the
/// village changed; this says where one particular life changed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LifeChange {
    pub resident: usize,
    /// Sampled minutes the two timelines share.
    pub compared: u64,
    /// How many of those minutes record a different activity.
    pub differing: u64,
    /// The first sampled minute at which the two lives were doing different things,
    /// or `None` when every shared minute agrees.
    pub divergence: Option<u64>,
    pub day_before: String,
    pub day_after: String,
    pub entropy_before: f64,
    pub entropy_after: f64,
    /// How this inhabitant's activity budget moved, largest move first.
    pub moves: Vec<MetricChange>,
}

impl LifeChange {
    /// True when the two runs left this inhabitant's recorded life untouched.
    pub fn is_identical(&self) -> bool {
        self.differing == 0
            && self.day_before == self.day_after
            && self.entropy_before == self.entropy_after
            && self.moves.is_empty()
    }
}

/// Everything the harness knows about one inhabitant. The report only carries this
/// for the resident named by `Config::focus`, because per-resident detail is the part
/// of a report that identifies somebody.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ResidentFocus {
    pub resident: usize,
    pub settlement: String,
    pub is_icon: bool,
    pub home_room: usize,
    pub work_room: usize,
    pub activity_minutes: BTreeMap<String, u64>,
    pub day: String,
    pub entropy: f64,
    pub peak_hunger: i32,
    pub mean_hunger: f64,
    pub peak_fatigue: i32,
    pub peak_strain: i32,
    pub peak_cold: i32,
    pub hunger_minutes: u64,
    pub unmet_meals: u64,
    pub bonds: usize,
    pub mutual_bonds: usize,
    pub strongest_trust: i32,
    pub partners: usize,
    pub memories: usize,
    pub observations: usize,
    /// The trades the resident works at and the pastime they came for, with
    /// the hours of practice and the belief behind each one.
    pub craft: String,
    pub belief: Option<BeliefFocus>,
    #[serde(default)]
    pub explanation: Explanation,
    #[serde(default)]
    pub timeline: Vec<Moment>,
    #[serde(default)]
    pub watch_minutes: u64,
    pub ended_doing: String,
    pub ended_in: usize,
    pub completed: u64,
    pub failed: u64,
    pub talks: u64,
    pub assists: u64,
    pub travelled: u64,
    pub findings: Vec<Finding>,
}

/// What one inhabitant currently believes about the closure, with the age of that
/// belief in minutes. The kernel never clears a belief, so age is how an observer tells
/// a belief that is still live from one that is only carried.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BeliefFocus {
    pub district: usize,
    pub closed: bool,
    pub heard_from: usize,
    pub by_hearsay: bool,
    pub confidence: i32,
    pub age_minutes: u64,
}

/// The kernel's own explanation of one inhabitant's current action, verbatim from the
/// utility trace, plus the event the kernel says caused it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Explanation {
    pub began: u64,
    pub ends: u64,
    pub doing: String,
    pub bound_for: usize,
    pub with: Option<usize>,
    pub scores: String,
    pub cause: u64,
    pub cause_event: Option<String>,
}

/// One entry in one inhabitant's recorded afternoon: what they were doing, where, and
/// how they were feeling.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Moment {
    pub minute: u64,
    pub doing: String,
    pub room: usize,
    pub bound_for: usize,
    pub hunger: i32,
    pub fatigue: i32,
    pub mood: i32,
    pub emotion: i32,
}

/// How full the kernel's bounded personal memory is. The kernel keeps 32 memories
/// and 12 observations per resident and drops the oldest, so a resident pinned at
/// the cap is quietly losing the events that came before.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    pub residents: u64,
    pub samples: u64,
    pub at_capacity: u64,
    pub at_observation_cap: u64,
    pub full_share: f64,
    pub mean_memories: f64,
    pub mean_observations: f64,
}

/// One resident's daily shape. `day` marks the hours in which one activity owns
/// most of that resident's minutes, and `entropy` is how evenly their window is
/// spread over activities: 0 is a single activity, 1 is a perfectly even window.
/// `busiest` names the activity that owns the most of the window.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ResidentRoutine {
    pub resident: usize,
    pub settlement: String,
    pub day: String,
    pub entropy: f64,
    pub busiest: String,
    pub busiest_share: f64,
}

/// How varied the village's routines are and how widely conversation is spread. A
/// mean hides a village where half the inhabitants are isolated, so the tails are
/// measured as well: the flattest and the busiest inhabitant, and how many inhabitants
/// have almost nobody to talk to.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Variety {
    pub residents: u64,
    /// Mean and median activity entropy. Zero is a single activity, one is a window
    /// spread evenly over activities.
    pub entropy_mean: f64,
    pub entropy_median: f64,
    pub entropy_min: f64,
    pub entropy_max: f64,
    /// Inhabitants whose whole window is one activity.
    pub one_activity: u64,
    pub activities_mean: f64,
    pub activities_min: u64,
    pub activities_max: u64,
    /// Distinct conversation partners per biological inhabitant.
    pub contacts_mean: f64,
    pub contacts_median: f64,
    pub contacts_min: u64,
    pub contacts_max: u64,
    /// Inhabitants with one conversation partner or none.
    pub quiet: u64,
}
