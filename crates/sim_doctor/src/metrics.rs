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
use std::time::Instant;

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
        if self.focus.is_some_and(|i| i >= self.people) {
            return Err(Error(format!(
                "resident {:?} is outside a {} resident fixture",
                self.focus, self.people
            )));
        }
        Ok(())
    }
}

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
}

/// Runs one scenario and measures it. The kernel's own invariant checks run during
/// the window, so a broken world fails the harness loudly rather than quietly.
pub fn evaluate(cfg: &Config) -> Result<Report, Error> {
    cfg.validate()?;
    let mut sim = cfg.scenario.build(cfg.seed, cfg.people)?;
    let residents = sim.s.data.people.len();
    let settlement: Vec<String> = sim
        .s
        .data
        .settlements
        .iter()
        .map(|t| t.name.clone())
        .collect();
    let home: Vec<usize> = (0..residents)
        .map(|i| sim.s.data.district(sim.s.data.people[i].home))
        .collect();
    let machine: Vec<bool> = (0..residents)
        .map(|i| sim.s.data.people[i].machine.is_some())
        .collect();
    let address: Vec<(usize, usize)> = (0..residents)
        .map(|i| {
            let p = &sim.s.data.people[i];
            (p.home, p.job)
        })
        .collect();
    let start_counts: Vec<BTreeMap<Act, u64>> =
        (0..residents).map(|i| sim.get(i).counts.clone()).collect();
    let start_hungry: Vec<u64> = (0..residents).map(|i| sim.get(i).hungry).collect();

    let mut minutes = vec![BTreeMap::<Act, u64>::new(); residents];
    let mut hours = vec![[[0u32; 24]; ACTS.len()]; residents];
    let mut focus = FocusNeeds::default();
    let mut timeline: Vec<Moment> = vec![];
    // A long window sampled every minute would flood the report, so the recorded
    // interval widens until the timeline fits, and the report names the interval used.
    let step = if cfg.watch_minutes == 0 {
        0
    } else {
        cfg.watch_minutes
            .max(cfg.minutes.div_ceil(512))
            .div_ceil(cfg.chunk)
            .saturating_mul(cfg.chunk)
    };
    let mut last = vec![None::<BehaviourSample>; residents];
    let mut streak = vec![0u64; residents];
    let mut walking = vec![None::<u64>; residents];
    let mut legs: Vec<u64> = vec![];
    let mut longest = 0u64;
    let mut longest_by = usize::MAX;
    let mut needs = vec![SettlementNeeds::default(); settlement.len()];
    let mut routine = vec![vec![RoutineHour::default(); 24]; settlement.len()];
    let mut hunger_total = vec![0u64; settlement.len()];
    let mut hunger_samples = vec![0u64; settlement.len()];
    let limit = 40;
    let mut folder = Folder::new(&sim, &settlement, &home, residents, limit, cfg.focus);
    sim.parallel = cfg.workers > 1;
    let clock = Instant::now();

    let mut at = 0;
    while at < cfg.minutes {
        let end = (at + cfg.chunk).min(cfg.minutes);
        let dt = end - at;
        for i in 0..residents {
            let a = sim.get(i);
            let now = BehaviourSample {
                act: a.act,
                room: a.room,
                target: a.target,
            };
            *minutes[i].entry(now.act).or_default() += dt;
            if last[i] == Some(now) {
                streak[i] += dt
            } else {
                streak[i] = 0
            }
            last[i] = Some(now);
            if anomaly::stalled(now, streak[i], cfg.stall_minutes) {
                let held = streak[i];
                streak[i] = 0;
                folder.anomalies.stall_episodes += 1;
                folder.note(
                    "stalled",
                    i,
                    at,
                    format!("{:?} in room {} for {} minutes", now.act, now.room, held),
                );
            }
            if now.act == Act::Travel {
                if walking[i].is_none() {
                    walking[i] = Some(at)
                }
            } else if let Some(began) = walking[i].take() {
                let leg = at - began;
                legs.push(leg);
                if leg > longest {
                    longest = leg;
                    longest_by = i
                }
            }
            if !machine[i] {
                let town = home[i];
                let need = &mut needs[town];
                need.peak_hunger = need.peak_hunger.max(a.hunger);
                need.peak_fatigue = need.peak_fatigue.max(a.fatigue);
                need.peak_strain = need.peak_strain.max(a.strain);
                need.peak_cold = need.peak_cold.max(a.cold);
                if a.hunger > 430 {
                    need.hunger_minutes += dt
                }
                hunger_total[town] += a.hunger as u64;
                hunger_samples[town] += 1;
            }
            if cfg.focus == Some(i) {
                focus.peak_hunger = focus.peak_hunger.max(a.hunger);
                focus.peak_fatigue = focus.peak_fatigue.max(a.fatigue);
                focus.peak_strain = focus.peak_strain.max(a.strain);
                focus.peak_cold = focus.peak_cold.max(a.cold);
                if a.hunger > 430 {
                    focus.hunger_minutes += dt
                }
                focus.hunger_total += a.hunger as u64;
                focus.samples += 1;
                if step > 0 && at.is_multiple_of(step) {
                    timeline.push(Moment {
                        minute: at,
                        doing: format!("{:?}", now.act),
                        room: now.room,
                        bound_for: now.target,
                        hunger: a.hunger,
                        fatigue: a.fatigue,
                        mood: a.mood,
                        emotion: a.emotion,
                    });
                }
            }
            let (home_room, job_room) = address[i];
            let hour = (at / 60 % 24) as usize;
            hours[i][slot(now.act)][hour] += dt.min(u32::MAX as u64) as u32;
            let slot = &mut routine[home[i]][hour];
            slot.samples += dt;
            match now.act {
                Act::Sleep => slot.asleep += dt,
                Act::Work => slot.working += dt,
                Act::Travel => slot.travelling += dt,
                _ => {}
            }
            if now.room == home_room {
                slot.at_home += dt
            }
            if now.room == job_room {
                slot.at_work += dt
            }
        }
        sim.advance(end);
        folder.fold(&sim, cfg);
        if end.is_multiple_of(720) {
            sim.check()
        }
        at = end;
    }
    sim.check();
    let advance_ms = clock.elapsed().as_millis() as u64;
    let stats = sim.s.stats.clone();

    let mut attempts = vec![];
    // A resident needs a full weekly cycle before a missing activity means
    // something, so a short inspection window cannot fabricate findings.
    let full_week = cfg.minutes >= 2 * 1440;
    for (i, began) in start_counts.iter().enumerate() {
        let mut done = BTreeMap::new();
        for (act, count) in sim.get(i).counts.iter() {
            done.insert(*act, count - began.get(act).copied().unwrap_or_default());
        }
        attempts.push(done);
    }
    for i in 0..residents {
        if machine[i] {
            continue;
        }
        needs[home[i]].residents += 1;
        needs[home[i]].unmet_meals += sim.get(i).hungry - start_hungry[i];
        if !full_week {
            continue;
        }
        let missing = anomaly::starved(false, &attempts[i]);
        if !missing.is_empty() {
            folder.anomalies.starved_residents += 1;
            folder.note(
                "starved activity",
                i,
                cfg.minutes,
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
        let sociable = attempts[i].get(&Act::Talk).copied().unwrap_or_default()
            + attempts[i].get(&Act::Assist).copied().unwrap_or_default();
        if anomaly::isolated(false, sociable) {
            folder.anomalies.isolated_residents += 1;
            folder.note(
                "isolated",
                i,
                cfg.minutes,
                "completed no conversation in the window".into(),
            );
        }
    }
    for (town, need) in needs.iter_mut().enumerate() {
        need.settlement = settlement[town].clone();
        need.mean_hunger = if hunger_samples[town] == 0 {
            0.
        } else {
            hunger_total[town] as f64 / hunger_samples[town] as f64
        };
    }
    let mut shapes: Vec<ResidentRoutine> = vec![];
    for i in 0..residents {
        if machine[i] {
            continue;
        }
        let (day, entropy, busiest, busiest_share) = profile(&hours[i]);
        shapes.push(ResidentRoutine {
            resident: i,
            settlement: settlement[home[i]].clone(),
            day,
            entropy,
            busiest,
            busiest_share,
        });
    }
    shapes.sort_by(|a, b| {
        a.entropy
            .total_cmp(&b.entropy)
            .then(a.resident.cmp(&b.resident))
    });
    let routine_shapes = shapes;
    let mut activity_counts: Vec<u64> = vec![];
    let mut contact_counts: Vec<u64> = vec![];
    for i in 0..residents {
        if machine[i] {
            continue;
        }
        activity_counts.push(minutes[i].len() as u64);
        contact_counts.push(folder.partners[i].len() as u64);
    }
    let variety = variety(&routine_shapes, &activity_counts, &contact_counts);
    let shapes = if routine_shapes.len() > 3 {
        routine_shapes[..3].to_vec()
    } else {
        routine_shapes
    };
    let mut routine = routine
        .into_iter()
        .enumerate()
        .flat_map(|(town, hours)| {
            let name = settlement[town].clone();
            hours.into_iter().map(move |mut slot| {
                slot.settlement = name.clone();
                slot
            })
        })
        .collect::<Vec<_>>();
    for (index, slot) in routine.iter_mut().enumerate() {
        slot.hour = (index % 24) as u32;
    }
    let mut bonds = SocialGraph {
        strongest: i32::MIN,
        ..Default::default()
    };
    let mut focused_mutual = 0;
    let mut strength = 0i64;
    let mut partners = 0u64;
    for i in 0..residents {
        let a = sim.get(i);
        bonds.bonds += a.bonds.len() as u64;
        for (j, bond) in a.bonds.iter() {
            bonds.outstanding_favors += u64::from(bond.owed > 0);
            strength += bond.trust.max(0) as i64;
            bonds.strongest = bonds.strongest.max(bond.trust);
            if i < *j && bond.trust > 0 && sim.get(*j).bonds.get(&i).is_some_and(|b| b.trust > 0) {
                bonds.mutual_bonds += 1;
                if cfg.focus == Some(i) || cfg.focus == Some(*j) {
                    focused_mutual += 1;
                }
            }
        }
        if a.bonds.is_empty() {
            bonds.bondless += 1
        }
        if !machine[i] {
            partners += folder.partners[i].len() as u64
        }
    }
    let biological = needs.iter().map(|need| need.residents).sum::<usize>();
    bonds.mean_strength = strength as f64 / bonds.bonds.max(1) as f64;
    bonds.mean_partners = partners as f64 / biological.max(1) as f64;
    if bonds.bonds == 0 {
        bonds.strongest = 0
    }
    let mut activity_minutes = BTreeMap::new();
    let mut activity_share = BTreeMap::new();
    let mut spent = 0;
    for record in minutes.iter() {
        for (act, spent_minutes) in record.iter() {
            spent += spent_minutes;
            *activity_minutes.entry(format!("{act:?}")).or_default() += spent_minutes;
        }
    }
    for (act, minutes) in activity_minutes.iter() {
        activity_share.insert(act.clone(), *minutes as f64 / spent.max(1) as f64);
    }
    legs.sort_unstable();
    folder.travel.granularity_minutes = cfg.chunk;
    folder.travel.minutes_min = *legs.first().unwrap_or(&0);
    folder.travel.minutes_max = *legs.last().unwrap_or(&0);
    folder.travel.minutes_mean = if legs.is_empty() {
        0.
    } else {
        legs.iter().sum::<u64>() as f64 / legs.len() as f64
    };
    if longest > 0 {
        folder.travel.longest_leg =
            Some(format!("resident {longest_by} travelled {longest} minutes"));
    }
    let resident_minutes = residents as u64 * cfg.minutes;
    let decisions = stats.decisions.max(1) as f64;
    let kernel = KernelCost {
        advance_ms,
        resident_minutes,
        actions_per_1k_resident_minutes: stats.completed as f64 * 1000. / resident_minutes as f64,
        evaluate_us_per_decision: sim.eval_ns as f64 / decisions / 1000.,
        commit_us_per_decision: sim.commit_ns as f64 / decisions / 1000.,
    };
    folder.social.trust_changes = stats.changes;
    folder.social.reroutes = stats.reroutes;
    folder.findings.sort();
    let state_hash = state_hash(&sim)?;
    let single = fingerprint(cfg, 1)?;
    let checks = Checks {
        replay_identical: single == state_hash,
        worker_identical: fingerprint(cfg, 4)? == single,
        resume_identical: resume_fingerprint(cfg)? == state_hash,
    };
    let focus = cfg.focus.map(|i| {
        let a = sim.get(i);
        let (day, entropy, _, _) = profile(&hours[i]);
        let (home_room, job_room) = address[i];
        ResidentFocus {
            resident: i,
            settlement: settlement[home[i]].clone(),
            is_icon: machine[i],
            home_room,
            work_room: job_room,
            activity_minutes: minutes[i]
                .iter()
                .map(|(act, held)| (format!("{act:?}"), *held))
                .collect(),
            day,
            entropy,
            peak_hunger: focus.peak_hunger,
            mean_hunger: focus.mean_hunger(),
            peak_fatigue: focus.peak_fatigue,
            peak_strain: focus.peak_strain,
            peak_cold: focus.peak_cold,
            hunger_minutes: focus.hunger_minutes,
            unmet_meals: a.hungry - start_hungry[i],
            bonds: a.bonds.len(),
            mutual_bonds: focused_mutual,
            strongest_trust: a.bonds.values().map(|bond| bond.trust).max().unwrap_or(0),
            partners: folder.partners[i].len(),
            memories: a.memories.len(),
            observations: a.observations.len(),
            belief: a.belief.as_ref().map(|b| BeliefFocus {
                district: b.district,
                closed: b.closed,
                heard_from: b.source,
                by_hearsay: b.source != i,
                confidence: b.confidence,
                age_minutes: sim.s.clock.now.saturating_sub(b.time),
            }),
            ended_doing: format!("{:?}", a.act),
            ended_in: a.room,
            explanation: Explanation {
                began: a.start,
                ends: a.end,
                doing: format!("{:?}", a.act),
                bound_for: a.target,
                with: a.partner,
                scores: a.scores.clone(),
                cause: a.cause,
                cause_event: sim.s.events.iter().find(|e| e.id == a.cause).map(|e| {
                    format!(
                        "{} by {} at minute {}: {}",
                        e.kind, e.actor, e.time, e.detail
                    )
                }),
            },
            timeline,
            watch_minutes: step,
            completed: folder.tally.completed,
            failed: folder.tally.failed,
            talks: folder.tally.talks,
            assists: folder.tally.assists,
            travelled: folder.tally.travelled,
            findings: folder
                .findings
                .iter()
                .filter(|finding| finding.resident == Some(i))
                .cloned()
                .collect(),
        }
    });
    Ok(Report {
        scenario: cfg.scenario.name().into(),
        scenario_summary: cfg.scenario.summary().into(),
        seed: cfg.seed,
        people: residents,
        minutes: cfg.minutes,
        settlements: settlement.len(),
        sample_minutes: cfg.chunk,
        state_hash,
        kernel,
        completions: stats.completed,
        decisions: stats.decisions,
        crossings: stats.crossings,
        activity_minutes,
        activity_share,
        routine,
        needs,
        travel: folder.travel,
        social: folder.social,
        bonds,
        spread: folder.spread.finish(),
        memory: folder.memory.finish(),
        shapes,
        variety,
        anomalies: folder.anomalies,
        failures: folder.failures,
        dropped_events: folder.dropped_events,
        findings: folder.findings,
        findings_truncated: folder.truncated,
        focus,
        checks,
    })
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
                .map(|i| sim.s.data.people[i].machine.is_some())
                .collect(),
            ..Default::default()
        }
    }
    fn fold(&mut self, sim: &Sim) {
        let minute = sim.s.clock.now;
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

/// Every activity the kernel can put an inhabitant in, in one fixed order so the
/// per-resident hour clock has a stable index.
const ACTS: [Act; 11] = [
    Act::Service,
    Act::Wake,
    Act::Travel,
    Act::Sleep,
    Act::Eat,
    Act::Work,
    Act::Rest,
    Act::Personal,
    Act::Talk,
    Act::Assist,
    Act::Wait,
];

fn slot(act: Act) -> usize {
    ACTS.iter().position(|candidate| *candidate == act).unwrap()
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

/// The need history of the one focused inhabitant. The report carries no per-resident
/// needs for anybody else, because a report that names a life should be a deliberate
/// act.
#[derive(Clone, Debug, Default)]
struct FocusNeeds {
    peak_hunger: i32,
    peak_fatigue: i32,
    peak_strain: i32,
    peak_cold: i32,
    hunger_minutes: u64,
    hunger_total: u64,
    samples: u64,
}

impl FocusNeeds {
    fn mean_hunger(&self) -> f64 {
        if self.samples == 0 {
            0.
        } else {
            self.hunger_total as f64 / self.samples as f64
        }
    }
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
                .map(|i| sim.s.data.people[i].machine.is_some())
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
            next_event: sim.s.stats.events + 1,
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
        let total = sim.s.stats.events;
        self.spread.fold(sim);
        self.memory.fold(sim);
        let next = self.next_event;
        if let Some(first) = sim.s.events.front().map(|e| e.id)
            && first > next
        {
            self.dropped_events += first - next
        }
        for event in sim.s.events.iter().filter(|e| e.id >= next) {
            let i = event.actor;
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
            let Payload::Activity { act, .. } = event.payload.clone() else {
                match event.kind.as_str() {
                    "accepted" => {
                        self.social.interrupted += 1;
                        if let Some(peer) = event.peer {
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

/// A content-free hash of the whole simulation state, so a run can be compared
/// without saving a snapshot. Equal hashes mean identical serialised state.
pub fn state_hash(sim: &Sim) -> Result<String, Error> {
    let (state, agents) = sim.snapshot();
    let text = serde_json::to_string(&(state, agents)).map_err(|e| Error(e.to_string()))?;
    Ok(format!("{:016x}", fnv1a(text.as_bytes())))
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Runs a scenario without observing it, for determinism comparisons.
pub fn fingerprint(cfg: &Config, workers: usize) -> Result<String, Error> {
    let mut cfg = cfg.clone();
    cfg.workers = workers;
    let mut sim = cfg.scenario.build(cfg.seed, cfg.people)?;
    sim.parallel = workers > 1;
    let mut at = 0;
    while at < cfg.minutes {
        let end = (at + cfg.chunk).min(cfg.minutes);
        sim.advance(end);
        at = end;
    }
    state_hash(&sim)
}

/// Runs a scenario in two halves, saving and restoring at the split, and hashes the
/// result. A save/restore defect changes this hash.
pub fn resume_fingerprint(cfg: &Config) -> Result<String, Error> {
    let cfg = cfg.clone();
    let mut sim = cfg.scenario.build(cfg.seed, cfg.people)?;
    sim.parallel = cfg.workers > 1;
    let split = cfg.minutes / 2 / cfg.chunk * cfg.chunk;
    let mut at = 0;
    while at < split {
        let end = (at + cfg.chunk).min(split);
        sim.advance(end);
        at = end;
    }
    let text = serde_json::to_string(&sim.snapshot()).map_err(|e| Error(e.to_string()))?;
    let (state, agents) = serde_json::from_str::<(sim_core::State, Vec<sim_core::Agent>)>(&text)
        .map_err(|e| Error(e.to_string()))?;
    let mut sim = Sim::restore(state, agents).map_err(Error)?;
    while at < cfg.minutes {
        let end = (at + cfg.chunk).min(cfg.minutes);
        sim.advance(end);
        at = end;
    }
    state_hash(&sim)
}

impl Report {
    /// A compact readable rendering of the same data the JSON form carries.
    pub fn text(&self) -> String {
        use std::fmt::Write;
        let mut out = String::new();
        let _ = write!(
            out,
            "sim_doctor {} seed {} residents {} for {} minutes, sampled every {} minutes\n\
             state {}  replay {}  workers {}  resume {}\n",
            self.scenario,
            self.seed,
            self.people,
            self.minutes,
            self.sample_minutes,
            self.state_hash,
            yes(self.checks.replay_identical),
            yes(self.checks.worker_identical),
            yes(self.checks.resume_identical),
        );
        let _ = writeln!(
            out,
            "\nkernel   {} ms for {} resident minutes, {} actions per 1k resident minutes",
            self.kernel.advance_ms,
            self.kernel.resident_minutes,
            round(self.kernel.actions_per_1k_resident_minutes),
        );
        let _ = writeln!(
            out,
            "{} us evaluate and {} us commit per decision",
            round(self.kernel.evaluate_us_per_decision),
            round(self.kernel.commit_us_per_decision),
        );
        let _ = writeln!(
            out,
            "output   {} completions, {} decisions, {} crossings, {} dropped events",
            self.completions, self.decisions, self.crossings, self.dropped_events,
        );
        let _ = writeln!(
            out,
            "social   {} talks, {} assists, {} declines, {} interruptions, {} trust changes, {} reports, {} reroutes",
            self.social.talk,
            self.social.assist,
            self.social.declined,
            self.social.interrupted,
            self.social.trust_changes,
            self.social.reports,
            self.social.reroutes,
        );
        let _ = writeln!(
            out,
            "travel   {} legs, min {} mean {} max {} minutes (leg minutes are sampled to {})",
            self.travel.legs,
            self.travel.minutes_min,
            round(self.travel.minutes_mean),
            self.travel.minutes_max,
            self.travel.granularity_minutes,
        );
        let _ = writeln!(
            out,
            "anomaly  {} stalls, {} failure loops, {} reversals, {} starved, {} isolated",
            self.anomalies.stall_episodes,
            self.anomalies.failure_loops,
            self.anomalies.reversals,
            self.anomalies.starved_residents,
            self.anomalies.isolated_residents,
        );
        let _ = writeln!(out, "budget");
        for (act, minutes) in self.activity_minutes.iter() {
            let _ = writeln!(
                out,
                "  {act:<9} {:>9} minutes {:>6.1}%",
                minutes,
                100. * self.activity_share.get(act).copied().unwrap_or_default()
            );
        }
        let _ = writeln!(out, "needs");
        for need in self.needs.iter() {
            let _ = writeln!(
                out,
                "  {:<13} residents {:>3}  peak hunger {:>4}  mean hunger {:>6.1}  hunger minutes {:>7}  unmet meals {:>5}",
                need.settlement,
                need.residents,
                need.peak_hunger,
                need.mean_hunger,
                need.hunger_minutes,
                need.unmet_meals,
            );
        }
        let _ = writeln!(
            out,
            "routine   hours 00 to 23: S most asleep, W most working, T travelling, . ordinary"
        );
        for need in self.needs.iter() {
            let day: String = self
                .routine
                .iter()
                .filter(|hour| hour.settlement == need.settlement)
                .map(glyph)
                .collect();
            let _ = writeln!(out, "  {:<13} {day}", need.settlement);
        }
        let _ = writeln!(
            out,
            "bonds    {} directed, {} mutual, mean strength {}, strongest {}, {} bondless, {} partners each, {} outstanding favors",
            self.bonds.bonds,
            self.bonds.mutual_bonds,
            round(self.bonds.mean_strength),
            self.bonds.strongest,
            self.bonds.bondless,
            round(self.bonds.mean_partners),
            self.bonds.outstanding_favors,
        );
        let _ = writeln!(
            out,
            "rumour   {} of {} residents carried the closure belief, peak {} at once and {} of them by hearsay, first at minute {}",
            self.spread.ever,
            self.spread.residents,
            self.spread.peak_holders,
            self.spread.peak_hearsay,
            self.spread.first_minute.unwrap_or_default(),
        );
        let _ = writeln!(
            out,
            "memory   mean {} memories and {} observations per resident, {} at the memory cap at once, {:.1}% of samples full",
            round(self.memory.mean_memories),
            round(self.memory.mean_observations),
            self.memory.at_capacity,
            self.memory.full_share * 100.,
        );
        let _ = writeln!(
            out,
            "variety  entropy mean {} median {} (min {} max {}), {} of {} on one activity",
            round(self.variety.entropy_mean),
            round(self.variety.entropy_median),
            round(self.variety.entropy_min),
            round(self.variety.entropy_max),
            self.variety.one_activity,
            self.variety.residents,
        );
        let _ = writeln!(
            out,
            "         {} activities each, {} partners each (min {} median {} max {}), {} on their own",
            round(self.variety.activities_mean),
            round(self.variety.contacts_mean),
            self.variety.contacts_min,
            round(self.variety.contacts_median),
            self.variety.contacts_max,
            self.variety.quiet,
        );
        if !self.shapes.is_empty() {
            let _ = writeln!(out, "shapes   flattest residents, hours 00 to 23");
            for shape in self.shapes.iter() {
                let _ = writeln!(
                    out,
                    "  resident {:>3} {:<13} entropy {:>4.2}  {:<8} {:>5.1}%  {}",
                    shape.resident,
                    shape.settlement,
                    shape.entropy,
                    shape.busiest,
                    shape.busiest_share * 100.,
                    shape.day,
                );
            }
        }
        if let Some(focus) = self.focus.as_ref() {
            let _ = writeln!(
                out,
                "resident {} {} {}  home room {}  work room {}",
                focus.resident,
                focus.settlement,
                if focus.is_icon { "icon" } else { "resident" },
                focus.home_room,
                focus.work_room,
            );
            let _ = writeln!(out, "  day        {}", focus.day);
            let _ = writeln!(
                out,
                "  routine    entropy {:>4.2}  {} of 32 memories and {} of 12 observations kept",
                focus.entropy, focus.memories, focus.observations,
            );
            let _ = if focus.is_icon {
                writeln!(
                    out,
                    "  needs      icons carry no hunger; fatigue {} strain {} cold {}",
                    focus.peak_fatigue, focus.peak_strain, focus.peak_cold,
                )
            } else {
                writeln!(
                    out,
                    "  needs      peak hunger {} (mean {}), {} hunger minutes, {} unmet meals, peak fatigue {} strain {} cold {}",
                    focus.peak_hunger,
                    round(focus.mean_hunger),
                    focus.hunger_minutes,
                    focus.unmet_meals,
                    focus.peak_fatigue,
                    focus.peak_strain,
                    focus.peak_cold,
                )
            };
            let _ = writeln!(
                out,
                "  social     {} bonds, {} mutual, strongest trust {}, {} conversation partners",
                focus.bonds, focus.mutual_bonds, focus.strongest_trust, focus.partners,
            );
            let _ = match focus.belief.as_ref() {
                Some(belief) => writeln!(
                    out,
                    "  belief     district {} closed = {} heard from {} ({}), confidence {}, {} minutes old",
                    belief.district,
                    belief.closed,
                    belief.heard_from,
                    if belief.by_hearsay {
                        "second hand"
                    } else {
                        "their own eyes"
                    },
                    belief.confidence,
                    belief.age_minutes,
                ),
                None => writeln!(out, "  belief     none carried"),
            };
            let why = &focus.explanation;
            let _ = writeln!(
                out,
                "  explain    {} in room {} from {} to {}, bound for {}, with {:?}",
                why.doing, focus.ended_in, why.began, why.ends, why.bound_for, why.with,
            );
            let _ = writeln!(
                out,
                "             caused by event {}: {}",
                why.cause,
                why.cause_event
                    .as_deref()
                    .unwrap_or("outside the kernel event ring"),
            );
            let _ = writeln!(out, "             scores   {}", why.scores);
            let _ = writeln!(
                out,
                "  activity   {} completed, {} failed, {} talks, {} assists, {} trips, ended {} in room {}",
                focus.completed,
                focus.failed,
                focus.talks,
                focus.assists,
                focus.travelled,
                focus.ended_doing,
                focus.ended_in,
            );
            for (activity, held) in focus.activity_minutes.iter() {
                let _ = writeln!(out, "  {activity:<12} {held:>7} minutes");
            }
            if !focus.timeline.is_empty() {
                let _ = writeln!(out, "  watched every {} minutes", focus.watch_minutes);
                for moment in focus.timeline.iter() {
                    let _ = writeln!(
                        out,
                        "  minute {:>6}  {:<8} room {:>3} bound for {:>3}  hunger {:>4} fatigue {:>5} mood {:>4} emotion {:>4}",
                        moment.minute,
                        moment.doing,
                        moment.room,
                        moment.bound_for,
                        moment.hunger,
                        moment.fatigue,
                        moment.mood,
                        moment.emotion,
                    );
                }
            }
            for finding in focus.findings.iter() {
                let _ = writeln!(
                    out,
                    "  {:<11} minute {:>7}  {}",
                    finding.kind, finding.minute, finding.detail,
                );
            }
        }
        if !self.failures.is_empty() {
            let _ = writeln!(out, "failures");
            for (reason, count) in self.failures.iter() {
                let _ = writeln!(out, "  {reason:<28} {count:>6}");
            }
        }
        if !self.findings.is_empty() {
            let _ = writeln!(
                out,
                "findings{} ({} listed)",
                if self.findings_truncated {
                    " truncated"
                } else {
                    ""
                },
                self.findings.len()
            );
            for finding in self.findings.iter() {
                let _ = writeln!(
                    out,
                    "  {:<15} resident {:>3} {:<13} minute {:>7}  {}",
                    finding.kind,
                    finding.resident.unwrap_or_default(),
                    finding.settlement.clone().unwrap_or_default(),
                    finding.minute,
                    finding.detail,
                );
            }
        }
        out
    }
}

/// The spread of routine variety and conversation across the village. A mean alone
/// hides a village where half the inhabitants are isolated, so the tails are kept.
fn variety(shapes: &[ResidentRoutine], activities: &[u64], contacts: &[u64]) -> Variety {
    let entropies: Vec<f64> = shapes.iter().map(|shape| shape.entropy).collect();
    Variety {
        residents: shapes.len() as u64,
        entropy_mean: mean(&entropies),
        entropy_median: median(&entropies),
        entropy_min: least(&entropies),
        entropy_max: most(&entropies),
        one_activity: entropies.iter().filter(|entropy| **entropy == 0.).count() as u64,
        activities_mean: mean(
            &activities
                .iter()
                .map(|count| *count as f64)
                .collect::<Vec<_>>(),
        ),
        activities_min: activities.iter().copied().min().unwrap_or_default(),
        activities_max: activities.iter().copied().max().unwrap_or_default(),
        contacts_mean: mean(
            &contacts
                .iter()
                .map(|count| *count as f64)
                .collect::<Vec<_>>(),
        ),
        contacts_median: median(
            &contacts
                .iter()
                .map(|count| *count as f64)
                .collect::<Vec<_>>(),
        ),
        contacts_min: contacts.iter().copied().min().unwrap_or_default(),
        contacts_max: contacts.iter().copied().max().unwrap_or_default(),
        quiet: contacts.iter().filter(|count| **count <= 1).count() as u64,
    }
}

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

fn median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let middle = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[middle]
    } else {
        (sorted[middle - 1] + sorted[middle]) / 2.
    }
}

fn least(values: &[f64]) -> f64 {
    values
        .iter()
        .copied()
        .min_by(|a, b| a.total_cmp(b))
        .unwrap_or(0.)
}

fn most(values: &[f64]) -> f64 {
    values
        .iter()
        .copied()
        .max_by(|a, b| a.total_cmp(b))
        .unwrap_or(0.)
}

fn yes(check: bool) -> &'static str {
    if check { "identical" } else { "DIFFERENT" }
}

fn round(value: f64) -> f64 {
    (value * 100.).round() / 100.
}

/// One inhabitant's day shape, activity entropy and dominant activity, from the
/// minutes they spent in each activity in each hour. Shared by the flattest-resident
/// list and by `--resident`, so the two cannot drift apart.
fn profile(hours: &[[u32; 24]; ACTS.len()]) -> (String, f64, String, f64) {
    let mut day = String::new();
    for hour in 0..24 {
        let total: u32 = hours.iter().map(|by_hour| by_hour[hour]).sum();
        let busiest = (0..ACTS.len()).max_by_key(|a| hours[*a][hour]);
        day.push(match busiest {
            Some(a) if total > 0 => mark(ACTS[a], hours[a][hour], total),
            _ => '.',
        });
    }
    let week: Vec<u64> = (0..ACTS.len())
        .map(|a| hours[a].iter().map(|minutes| *minutes as u64).sum())
        .collect();
    let total: u64 = week.iter().sum();
    let kinds = week.iter().filter(|minutes| **minutes > 0).count() as f64;
    let entropy = if total == 0 || kinds < 2. {
        0.
    } else {
        -week
            .iter()
            .filter(|minutes| **minutes > 0)
            .map(|minutes| {
                let share = *minutes as f64 / total as f64;
                share * share.ln()
            })
            .sum::<f64>()
            / kinds.ln()
    };
    let (busiest, minutes) = week
        .iter()
        .enumerate()
        .max_by_key(|(_, minutes)| *minutes)
        .map(|(a, minutes)| (format!("{:?}", ACTS[a]), *minutes))
        .unwrap_or_default();
    (
        day,
        entropy,
        busiest,
        if total == 0 {
            0.
        } else {
            minutes as f64 / total as f64
        },
    )
}

/// The dominant activity of one hour, for the compact day shape.
fn mark(act: Act, minutes: u32, total: u32) -> char {
    match act {
        Act::Sleep if minutes * 2 > total => 'S',
        Act::Work if minutes * 2 > total => 'W',
        Act::Travel if minutes * 4 > total => 'T',
        _ => '.',
    }
}

/// The dominant activity of one settlement hour, for the compact day shape.
fn glyph(hour: &RoutineHour) -> char {
    if hour.samples == 0 {
        '.'
    } else if hour.asleep * 2 > hour.samples {
        'S'
    } else if hour.working * 2 > hour.samples {
        'W'
    } else if hour.travelling * 4 > hour.samples {
        'T'
    } else {
        '.'
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hour(asleep: u64, working: u64, travelling: u64, samples: u64) -> RoutineHour {
        RoutineHour {
            settlement: "Kettle Reach".into(),
            hour: 3,
            samples,
            asleep,
            working,
            travelling,
            at_home: 0,
            at_work: 0,
        }
    }

    #[test]
    fn the_resident_shape_marks_the_same_thresholds() {
        assert_eq!(mark(Act::Sleep, 600, 1000), 'S');
        assert_eq!(mark(Act::Work, 600, 1000), 'W');
        assert_eq!(mark(Act::Travel, 300, 1000), 'T');
        assert_eq!(mark(Act::Travel, 200, 1000), '.');
        assert_eq!(mark(Act::Eat, 1000, 1000), '.');
        assert_eq!(mark(Act::Sleep, 400, 1000), '.');
    }

    #[test]
    fn a_distribution_reports_its_tails() {
        let shapes: Vec<ResidentRoutine> = [0.2, 0.6, 1.0]
            .into_iter()
            .map(|entropy| ResidentRoutine {
                resident: 0,
                settlement: String::new(),
                day: String::new(),
                entropy,
                busiest: String::new(),
                busiest_share: 0.,
            })
            .collect();
        let spread = variety(&shapes, &[2, 5, 9], &[0, 1, 9]);
        assert_eq!(spread.residents, 3);
        assert_eq!((spread.entropy_min, spread.entropy_max), (0.2, 1.0));
        assert_eq!(spread.entropy_median, 0.6);
        assert!((spread.entropy_mean - 0.6).abs() < 1e-9);
        assert_eq!((spread.activities_min, spread.activities_max), (2, 9));
        assert!((spread.activities_mean - 16. / 3.).abs() < 1e-9);
        assert_eq!((spread.contacts_min, spread.contacts_max), (0, 9));
        assert_eq!(spread.contacts_median, 1.);
        assert_eq!(spread.quiet, 2, "one partner or none is a quiet inhabitant");
        assert_eq!(spread.one_activity, 0);
        let empty = variety(&[], &[], &[]);
        assert_eq!(empty, Variety::default(), "an empty village reports zero");
    }

    #[test]
    fn a_median_finds_the_middle_of_an_unsorted_window() {
        assert_eq!(median(&[]), 0.);
        assert_eq!(median(&[7.]), 7.);
        assert_eq!(median(&[3., 1., 2.]), 2.);
        assert_eq!(median(&[4., 1., 3., 2.]), 2.5);
        assert_eq!(mean(&[]), 0.);
        assert_eq!(mean(&[2., 4.]), 3.);
        assert_eq!((least(&[]), most(&[])), (0., 0.));
        assert_eq!((least(&[3., -1., 9.]), most(&[3., -1., 9.])), (-1., 9.));
    }

    #[test]
    fn the_day_shape_shows_the_dominant_activity() {
        assert_eq!(glyph(&hour(600, 0, 0, 1000)), 'S');
        assert_eq!(glyph(&hour(100, 600, 0, 1000)), 'W');
        assert_eq!(glyph(&hour(100, 100, 300, 1000)), 'T');
        assert_eq!(glyph(&hour(100, 100, 100, 1000)), '.');
        assert_eq!(glyph(&hour(0, 0, 0, 0)), '.');
        assert_eq!(glyph(&hour(400, 1200, 0, 2000)), 'W', "the largest wins");
    }
}
