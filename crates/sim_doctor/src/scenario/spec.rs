//! Versioned scenario files: one seeded world, one named resident to follow and one
//! reversible condition, run twice so the intervention has a matched control.
//!
//! A spec is plain JSON, read with `sim_doctor --spec FILE`. Both runs build the same
//! world from the same seed through `Scenario::Baseline`, advance it with the real
//! kernel and pass through the same save/restore seams at `from` and `until`. Only
//! the intervention run changes the named condition there, so every difference in the
//! paired report is caused by the condition. Events are reported with the kernel's
//! own durable event IDs, so `sim_cli --trace ID` can follow any of them on a
//! matching run.
//!
//! ```json
//! {
//!   "schema": 1,
//!   "id": "reach-counter-short",
//!   "seed": 7,
//!   "people": 91,
//!   "length": "1:00:00",
//!   "follow": "Eva Holt",
//!   "from": "0:06:00",
//!   "until": "0:14:00",
//!   "condition": { "stock": { "service": "reach-main", "meals": 0 } }
//! }
//! ```

use super::Scenario;
use crate::Error;
use serde::{Deserialize, Serialize};
use sim_core::{Agent, Bond, ISLAND, Sim, State};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// The only spec schema this build reads. Bump it when a field changes meaning.
pub const SCHEMA: u32 = 1;
/// Seeds stay small enough to type and to keep exactly in any JSON reader.
pub const MAX_SEED: u64 = 1 << 32;
/// A paired run is a focused comparison, not a soak test.
pub const MAX_MINUTES: u64 = 7 * 1440;
/// Advance in the same small steps the doctor samples with, so the event ring
/// never wraps between reads.
const STEP: u64 = 15;
/// Resident lines kept per side of the comparison.
const RESIDENT_LINES: usize = 12;
/// Event kinds kept in the changed-count table.
const KIND_LINES: usize = 12;

/// One scenario file as written. Unknown fields are rejected so a typo never runs
/// the default by accident.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub schema: u32,
    /// Short stable name: lower-case letters, digits and dashes.
    pub id: String,
    /// The story the spec tells, in one plain line, shown when Preview opens
    /// it. Optional, so files written before it existed still read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub seed: u64,
    #[serde(default = "default_people")]
    pub people: usize,
    /// Total run length as `D:HH:MM`.
    pub length: String,
    /// The resident whose life is compared, by exact name (case ignored).
    pub follow: String,
    /// When the condition starts, as `D:HH:MM`.
    pub from: String,
    /// When the condition is lifted, as `D:HH:MM`. Absent keeps it to the end.
    #[serde(default)]
    pub until: Option<String>,
    pub condition: Condition,
}

fn default_people() -> usize {
    sim_core::VILLAGE
}

/// The single condition a spec changes. Each kind records what it replaced so
/// lifting it restores the world's own value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Condition {
    /// Set one meal counter's stock to `meals`; lifting it returns the meals held
    /// back (or removes the ones added). The window must stay inside one day,
    /// because the dawn restock would silently undo it.
    Stock { service: String, meals: usize },
    /// Hold the wind between `min_kmh` and `max_kmh`; lifting it restores the
    /// island climate.
    Weather { min_kmh: u64, max_kmh: u64 },
    /// Cut every bond to and from `resident`; lifting it gives back each bond
    /// that has not been rebuilt in the meantime.
    Social { resident: String },
}

impl Condition {
    pub fn summary(&self) -> String {
        match self {
            Condition::Stock { service, meals } => {
                format!("counter {service} holds {meals} meals")
            }
            Condition::Weather { min_kmh, max_kmh } => {
                format!("wind held at {min_kmh}-{max_kmh} km/h")
            }
            Condition::Social { resident } => format!("{resident} loses every bond"),
        }
    }
}

/// A spec checked against the world it will run in: names resolved to the
/// kernel's durable IDs and times to minutes.
#[derive(Clone, Debug)]
pub struct Plan {
    pub spec: Spec,
    pub minutes: u64,
    pub from: u64,
    pub until: Option<u64>,
    pub follow: usize,
    target: Target,
}

#[derive(Clone, Copy, Debug)]
enum Target {
    Service(usize),
    Weather,
    Resident(usize),
}

/// What the intervention replaced, kept so lifting it is exact.
#[derive(Debug)]
enum Saved {
    Stock {
        delta: isize,
    },
    Weather {
        min: u64,
        max: u64,
    },
    Social {
        out: BTreeMap<usize, Bond>,
        back: BTreeMap<usize, Bond>,
    },
}

impl Spec {
    pub fn parse(text: &str) -> Result<Self, Error> {
        // Read the schema first, so a newer file gets a version error rather than
        // a confusing field error.
        let raw: serde_json::Value = serde_json::from_str(text)
            .map_err(|e| Error(format!("scenario spec is not valid JSON: {e}")))?;
        match raw.get("schema").and_then(serde_json::Value::as_u64) {
            Some(n) if n == SCHEMA as u64 => {}
            Some(n) => {
                return Err(Error(format!(
                    "scenario spec schema {n} is not supported: this build reads schema {SCHEMA}"
                )));
            }
            None => {
                return Err(Error(format!(
                    "scenario spec needs \"schema\": {SCHEMA} as a whole number"
                )));
            }
        }
        serde_json::from_value(raw).map_err(|e| Error(format!("scenario spec: {e}")))
    }

    /// Checks every bound and resolves every name against the seeded world.
    pub fn plan(self) -> Result<Plan, Error> {
        let bad = |why: String| Err(Error(format!("scenario spec {:?}: {why}", self.id)));
        if self.id.is_empty()
            || self.id.len() > 48
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(Error(format!(
                "scenario spec id {:?} must be 1-48 lower-case letters, digits or dashes",
                self.id
            )));
        }
        if let Some(title) = &self.title
            && (title.trim().is_empty() || title.chars().count() > 80)
        {
            return bad("title must be 1-80 characters".into());
        }
        if self.seed > MAX_SEED {
            return bad(format!("seed {} is above the limit {MAX_SEED}", self.seed));
        }
        if self.people == 0 || self.people > ISLAND {
            return bad(format!(
                "people {} must be between 1 and {ISLAND}",
                self.people
            ));
        }
        let minutes = clock("length", &self.length)?;
        if minutes == 0 || minutes > MAX_MINUTES {
            return bad(format!(
                "length {:?} must be above 0:00:00 and at most 7:00:00",
                self.length
            ));
        }
        let from = clock("from", &self.from)?;
        let until = self
            .until
            .as_deref()
            .map(|t| clock("until", t))
            .transpose()?;
        if from >= minutes {
            return bad(format!(
                "from {:?} must come before the end of the run",
                self.from
            ));
        }
        if let Some(until) = until
            && (until <= from || until > minutes)
        {
            return bad(format!(
                "until {:?} must come after from {:?} and by the end of the run",
                self.until.as_deref().unwrap_or_default(),
                self.from
            ));
        }
        let (state, _) = Sim::initial_state(self.seed, self.people);
        let follow = resident(&state, &self.follow)?;
        let target = match &self.condition {
            Condition::Stock { service, meals } => {
                let k = state
                    .data
                    .objects
                    .iter()
                    .position(|o| &o.key == service)
                    .ok_or_else(|| {
                        let keys: Vec<_> =
                            state.data.objects.iter().map(|o| o.key.as_str()).collect();
                        Error(format!(
                            "unknown meal counter {service:?}: expected one of {}",
                            keys.join(", ")
                        ))
                    })?;
                if *meals > 10_000 {
                    return bad(format!("meals {meals} is above the limit 10000"));
                }
                // The dawn restock runs as the clock reaches midnight, before a
                // lift at that minute, so the lift must come before it.
                let end = until.unwrap_or(minutes - 1);
                if from / 1440 != end / 1440 {
                    return bad(
                        "a stock condition must start and end on the same day: the dawn restock would undo it"
                            .into(),
                    );
                }
                Target::Service(k)
            }
            Condition::Weather { min_kmh, max_kmh } => {
                if min_kmh > max_kmh || *max_kmh > 150 {
                    return bad(format!(
                        "wind {min_kmh}-{max_kmh} km/h must be a range within 0-150"
                    ));
                }
                Target::Weather
            }
            Condition::Social { resident: name } => Target::Resident(resident(&state, name)?),
        };
        Ok(Plan {
            spec: self,
            minutes,
            from,
            until,
            follow,
            target,
        })
    }
}

/// Reads `D:HH:MM`, the chronicle's day and time of day.
fn clock(field: &str, text: &str) -> Result<u64, Error> {
    let bad = |why: &str| Error(format!("{field} needs D:HH:MM, not {text:?} ({why})"));
    let parts: Vec<_> = text.split(':').collect();
    let [day, hour, minute] = parts[..] else {
        return Err(bad("expected day, hours and minutes"));
    };
    let part = |p: &str| {
        p.parse::<u64>()
            .ok()
            .filter(|_| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
    };
    let (Some(day), Some(hour), Some(minute)) = (part(day), part(hour), part(minute)) else {
        return Err(bad("each part must be a number"));
    };
    if hour >= 24 || minute >= 60 {
        return Err(bad("hours must be under 24 and minutes under 60"));
    }
    day.checked_mul(1440)
        .and_then(|m| m.checked_add(hour * 60 + minute))
        .ok_or_else(|| bad("too far ahead"))
}

/// Formats a minute as `D:HH:MM`.
pub fn stamp(minute: u64) -> String {
    format!(
        "{}:{:02}:{:02}",
        minute / 1440,
        minute % 1440 / 60,
        minute % 60
    )
}

/// An exact, case-insensitive resident name. Partial names are refused: a spec
/// must name the same person on every build.
fn resident(state: &State, name: &str) -> Result<usize, Error> {
    state
        .data
        .people
        .iter()
        .position(|p| p.name.eq_ignore_ascii_case(name.trim()))
        .ok_or_else(|| {
            Error(format!(
                "no resident is named {name:?} in this world; `sim_cli --list-residents` prints every name"
            ))
        })
}

impl Plan {
    fn apply(&self, state: &mut State, agents: &mut [Agent]) -> Saved {
        match (self.target, &self.spec.condition) {
            (Target::Service(k), Condition::Stock { meals, .. }) => {
                let delta = *meals as isize - state.stock[k] as isize;
                state.stock[k] = *meals;
                Saved::Stock { delta }
            }
            (Target::Weather, Condition::Weather { min_kmh, max_kmh }) => {
                let climate = &mut state.data.climate;
                let saved = Saved::Weather {
                    min: climate.wind_min,
                    max: climate.wind_max,
                };
                climate.wind_min = *min_kmh;
                climate.wind_max = *max_kmh;
                saved
            }
            (Target::Resident(i), _) => {
                let out = std::mem::take(&mut agents[i].bonds);
                let back = agents
                    .iter_mut()
                    .enumerate()
                    .filter_map(|(j, a)| a.bonds.remove(&i).map(|b| (j, b)))
                    .collect();
                Saved::Social { out, back }
            }
            _ => unreachable!("a plan's target always matches its condition"),
        }
    }

    fn lift(&self, saved: Saved, state: &mut State, agents: &mut [Agent]) {
        match (self.target, saved) {
            (Target::Service(k), Saved::Stock { delta }) => {
                state.stock[k] = (state.stock[k] as isize - delta).max(0) as usize;
            }
            (Target::Weather, Saved::Weather { min, max }) => {
                state.data.climate.wind_min = min;
                state.data.climate.wind_max = max;
            }
            (Target::Resident(i), Saved::Social { out, back }) => {
                for (j, bond) in out {
                    agents[i].bonds.entry(j).or_insert(bond);
                }
                for (j, bond) in back {
                    agents[j].bonds.entry(i).or_insert(bond);
                }
            }
            _ => unreachable!("a saved condition always matches its plan"),
        }
    }

    /// Runs the matched control and the intervention and compares them.
    pub fn compare(&self) -> Result<Paired, Error> {
        let control = self.run(false)?;
        let intervention = self.run(true)?;
        Ok(Paired::new(self, control, intervention))
    }

    /// The minute Preview opens this scenario at by default: the moment the
    /// condition is lifted, or the moment it starts when it is never lifted. By
    /// then every seam has been crossed, so the live world carries on exactly as
    /// the paired report's run does.
    pub fn opens_at(&self) -> u64 {
        self.until.unwrap_or(self.from)
    }

    /// Builds the seeded world and advances one arm to `end`, crossing the same
    /// save/restore seams as the paired report. `each` sees the world once before
    /// the first step and again after every step, so a reader can keep up with
    /// the event ring. The report and Preview both open a scenario through here,
    /// so a run opened in Preview is the run the report describes.
    pub fn play(&self, arm: Arm, end: u64, mut each: impl FnMut(&Sim)) -> Result<Sim, Error> {
        let intervene = arm == Arm::Intervention;
        let mut sim = Scenario::Baseline.build(self.spec.seed, self.spec.people)?;
        each(&sim);
        let step = |sim: &mut Sim, to: u64, each: &mut dyn FnMut(&Sim)| {
            while sim.state().clock.now < to {
                sim.advance((sim.state().clock.now + STEP).min(to));
                each(sim);
            }
        };
        step(&mut sim, self.from.min(end), &mut each);
        if end < self.from {
            return Ok(sim);
        }
        let mut saved = None;
        sim = seam(sim, |state, agents| {
            if intervene {
                saved = Some(self.apply(state, agents));
            }
        })?;
        if let Some(until) = self.until {
            step(&mut sim, until.min(end), &mut each);
            if end < until {
                return Ok(sim);
            }
            sim = seam(sim, |state, agents| {
                if let Some(saved) = saved.take() {
                    self.lift(saved, state, agents);
                }
            })?;
        }
        step(&mut sim, end, &mut each);
        Ok(sim)
    }

    fn run(&self, intervene: bool) -> Result<Run, Error> {
        let mut log = Run::default();
        let arm = if intervene {
            Arm::Intervention
        } else {
            Arm::Control
        };
        let sim = self.play(arm, self.minutes, |sim| log.read(sim))?;
        let broken: Vec<String> = sim.audit().iter().map(ToString::to_string).collect();
        if !broken.is_empty() {
            return Err(Error(format!(
                "the {} run broke a world invariant: {}",
                arm.name(),
                broken.join("; ")
            )));
        }
        log.hash = crate::state_hash(&sim)?;
        Ok(log)
    }
}

/// One half of a paired scenario.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Arm {
    /// The unchanged world crossing the same seams.
    Control,
    /// The world with the spec's condition applied for its window.
    Intervention,
}

impl Arm {
    pub fn name(self) -> &'static str {
        match self {
            Arm::Control => "control",
            Arm::Intervention => "intervention",
        }
    }
    pub fn other(self) -> Arm {
        match self {
            Arm::Control => Arm::Intervention,
            Arm::Intervention => Arm::Control,
        }
    }
}

/// Saves and restores the world, changing it in between. Both runs cross the same
/// seams so the control matches the intervention everywhere but the change.
fn seam(sim: Sim, change: impl FnOnce(&mut State, &mut [Agent])) -> Result<Sim, Error> {
    let (mut state, mut agents) = sim.snapshot();
    change(&mut state, &mut agents);
    Ok(Sim::restore(state, agents)?)
}

/// One event as the comparison keeps it.
#[derive(Clone, Debug, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Line {
    pub time: u64,
    pub id: u64,
    pub actor: usize,
    pub kind: String,
    pub detail: String,
}

impl Line {
    fn key(&self) -> (u64, usize, &str, &str) {
        (self.time, self.actor, &self.kind, &self.detail)
    }
}

#[derive(Debug, Default)]
struct Run {
    events: Vec<Line>,
    /// The next event ID to read; unset until the world has been seen once, so
    /// events recorded while building the world are not counted.
    next: Option<u64>,
    dropped: u64,
    hash: String,
}

impl Run {
    fn read(&mut self, sim: &Sim) {
        let Some(next) = self.next else {
            self.next = Some(sim.state().stats.events + 1);
            return;
        };
        let events = &sim.state().events;
        if let Some(first) = events.front().map(|e| e.id)
            && first > next
        {
            self.dropped += first - next;
        }
        for e in events.iter().filter(|e| e.id >= next) {
            self.events.push(Line {
                time: e.time,
                id: e.id,
                actor: e.actor,
                kind: e.kind.clone(),
                detail: e.detail.clone(),
            });
        }
        self.next = Some(sim.state().stats.events + 1);
    }
}

/// One side's totals.
#[derive(Clone, Debug, Serialize)]
pub struct Side {
    pub events: usize,
    pub failures: usize,
    pub resident_events: usize,
    pub dropped_events: u64,
    pub state_hash: String,
}

/// An event kind whose count moved.
#[derive(Clone, Debug, Serialize)]
pub struct KindChange {
    pub kind: String,
    pub control: usize,
    pub intervention: usize,
}

/// The first point where the two runs stop recording the same thing.
#[derive(Clone, Debug, Serialize)]
pub struct Divergence {
    pub time: String,
    pub control: Option<Line>,
    pub intervention: Option<Line>,
}

/// The paired comparison of one spec.
#[derive(Clone, Debug, Serialize)]
pub struct Paired {
    pub schema: u32,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub seed: u64,
    pub people: usize,
    pub length: String,
    pub condition: String,
    pub window: String,
    pub follow: String,
    pub follow_id: usize,
    pub control: Side,
    pub intervention: Side,
    pub divergence: Option<Divergence>,
    pub kinds: Vec<KindChange>,
    /// The followed resident's events only the control recorded.
    pub only_control: Vec<Line>,
    /// The followed resident's events only the intervention recorded.
    pub only_intervention: Vec<Line>,
}

impl Paired {
    fn new(plan: &Plan, control: Run, intervention: Run) -> Self {
        let side = |run: &Run| Side {
            events: run.events.len(),
            failures: run.events.iter().filter(|e| e.kind == "failed").count(),
            resident_events: run.events.iter().filter(|e| e.actor == plan.follow).count(),
            dropped_events: run.dropped,
            state_hash: run.hash.clone(),
        };
        let divergence = control
            .events
            .iter()
            .map(Some)
            .chain(std::iter::repeat(None))
            .zip(
                intervention
                    .events
                    .iter()
                    .map(Some)
                    .chain(std::iter::repeat(None)),
            )
            .take(control.events.len().max(intervention.events.len()))
            .find(|(a, b)| a.map(Line::key) != b.map(Line::key))
            .map(|(a, b)| Divergence {
                time: stamp(a.into_iter().chain(b).map(|e| e.time).min().unwrap_or(0)),
                control: a.cloned(),
                intervention: b.cloned(),
            });
        let count = |run: &Run| {
            let mut kinds = BTreeMap::<String, usize>::new();
            for e in &run.events {
                *kinds.entry(e.kind.clone()).or_default() += 1;
            }
            kinds
        };
        let (a, b) = (count(&control), count(&intervention));
        let mut kinds: Vec<_> = a
            .keys()
            .chain(b.keys())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|k| KindChange {
                kind: k.clone(),
                control: a.get(k).copied().unwrap_or(0),
                intervention: b.get(k).copied().unwrap_or(0),
            })
            .filter(|c| c.control != c.intervention)
            .collect();
        kinds.sort_by_key(|c| std::cmp::Reverse(c.control.abs_diff(c.intervention)));
        kinds.truncate(KIND_LINES);
        let mine = |run: &Run| -> Vec<Line> {
            run.events
                .iter()
                .filter(|e| e.actor == plan.follow)
                .cloned()
                .collect()
        };
        let (mut left, mut right) = (mine(&control), mine(&intervention));
        let keys = |lines: &[Line]| {
            let mut keys = BTreeMap::<(u64, String, String), usize>::new();
            for l in lines {
                *keys
                    .entry((l.time, l.kind.clone(), l.detail.clone()))
                    .or_default() += 1;
            }
            keys
        };
        let (lk, rk) = (keys(&left), keys(&right));
        let only = |lines: &mut Vec<Line>, other: &BTreeMap<(u64, String, String), usize>| {
            let mut seen = BTreeMap::<(u64, String, String), usize>::new();
            lines.retain(|l| {
                let key = (l.time, l.kind.clone(), l.detail.clone());
                let n = seen.entry(key.clone()).or_default();
                *n += 1;
                *n > other.get(&key).copied().unwrap_or(0)
            });
            lines.truncate(RESIDENT_LINES);
        };
        only(&mut left, &rk);
        only(&mut right, &lk);
        let spec = &plan.spec;
        Paired {
            schema: SCHEMA,
            id: spec.id.clone(),
            title: spec.title.clone(),
            seed: spec.seed,
            people: spec.people,
            length: stamp(plan.minutes),
            condition: spec.condition.summary(),
            window: format!(
                "{} to {}",
                stamp(plan.from),
                plan.until.map_or("the end".into(), stamp)
            ),
            follow: spec.follow.clone(),
            follow_id: plan.follow,
            control: side(&control),
            intervention: side(&intervention),
            divergence,
            kinds,
            only_control: left,
            only_intervention: right,
        }
    }

    /// Plain text for a terminal.
    pub fn text(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "scenario {} (schema {}): seed {}, {} people, {}",
            self.id, self.schema, self.seed, self.people, self.length
        );
        if let Some(title) = &self.title {
            let _ = writeln!(out, "story: {title}");
        }
        let _ = writeln!(out, "condition: {} from {}", self.condition, self.window);
        let _ = writeln!(
            out,
            "following: {} (resident {})",
            self.follow, self.follow_id
        );
        let _ = writeln!(
            out,
            "{:<13} {:>7} {:>9} {:>9}  state",
            "", "events", "failures", "resident"
        );
        for (name, s) in [
            ("control", &self.control),
            ("intervention", &self.intervention),
        ] {
            let _ = writeln!(
                out,
                "{name:<13} {:>7} {:>9} {:>9}  {}",
                s.events,
                s.failures,
                s.resident_events,
                &s.state_hash[..s.state_hash.len().min(16)]
            );
        }
        match &self.divergence {
            None => {
                let _ = writeln!(out, "the two runs recorded the same events");
            }
            Some(d) => {
                let _ = writeln!(out, "first divergence at {}:", d.time);
                for (name, line) in [("control", &d.control), ("intervention", &d.intervention)] {
                    match line {
                        Some(l) => {
                            let _ = writeln!(
                                out,
                                "  {name:<13} event {} resident {} {} {}",
                                l.id, l.actor, l.kind, l.detail
                            );
                        }
                        None => {
                            let _ = writeln!(out, "  {name:<13} no further events");
                        }
                    }
                }
            }
        }
        if !self.kinds.is_empty() {
            let _ = writeln!(out, "event kinds that moved (control -> intervention):");
            for k in &self.kinds {
                let _ = writeln!(
                    out,
                    "  {:<24} {:>6} -> {}",
                    k.kind, k.control, k.intervention
                );
            }
        }
        for (name, lines) in [
            ("only in control", &self.only_control),
            ("only in intervention", &self.only_intervention),
        ] {
            if lines.is_empty() {
                continue;
            }
            let _ = writeln!(out, "{}'s events {name}:", self.follow);
            for l in lines {
                let _ = writeln!(
                    out,
                    "  {} event {} {} {}",
                    stamp(l.time),
                    l.id,
                    l.kind,
                    l.detail
                );
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIPPED: &str = include_str!("../../scenarios/reach-counter-short.json");

    fn spec(edit: impl FnOnce(&mut serde_json::Value)) -> Result<Plan, Error> {
        let mut value: serde_json::Value = serde_json::from_str(SHIPPED).unwrap();
        edit(&mut value);
        Spec::parse(&value.to_string())?.plan()
    }

    fn error(edit: impl FnOnce(&mut serde_json::Value)) -> String {
        spec(edit).unwrap_err().0
    }

    #[test]
    fn the_shipped_spec_reads_and_resolves_names() {
        let plan = spec(|_| {}).unwrap();
        assert_eq!(plan.spec.schema, SCHEMA);
        assert_eq!(
            (plan.from, plan.until, plan.minutes),
            (360, Some(840), 1440)
        );
        let (state, _) = Sim::initial_state(plan.spec.seed, plan.spec.people);
        assert_eq!(state.data.people[plan.follow].name, plan.spec.follow);
    }

    #[test]
    fn input_errors_name_the_field_and_the_fix() {
        assert!(error(|v| v["schema"] = 2.into()).contains("schema 2 is not supported"));
        assert!(error(|v| v["seed"] = (MAX_SEED + 1).into()).contains("seed"));
        assert!(error(|v| v["people"] = 0.into()).contains("people 0"));
        assert!(error(|v| v["length"] = "1:25:00".into()).contains("length needs D:HH:MM"));
        assert!(error(|v| v["follow"] = "Eva".into()).contains("no resident is named"));
        assert!(error(|v| v["until"] = "0:05:00".into()).contains("must come after from"));
        assert!(error(|v| v["until"] = "1:00:00".into()).contains("same day"));
        assert!(error(|v| v["id"] = "Bad Id".into()).contains("lower-case"));
        assert!(error(|v| v["extra"] = 1.into()).contains("unknown field"));
        assert!(
            error(|v| v["condition"]["stock"]["service"] = "nowhere".into())
                .contains("unknown meal counter \"nowhere\"")
        );
        assert!(
            error(|v| v["condition"] = serde_json::json!({"weather": {"min_kmh": 9, "max_kmh": 3}}))
                .contains("wind 9-3")
        );
        assert!(
            error(|v| v["condition"] = serde_json::json!({"flood": {}}))
                .contains("unknown variant")
        );
    }

    #[test]
    fn a_reversible_stock_condition_has_a_matched_control() {
        let mut plan = spec(|_| {}).unwrap();
        plan.minutes = 900;
        let paired = plan.compare().unwrap();
        assert_eq!(paired.control.dropped_events, 0);
        assert_eq!(paired.intervention.dropped_events, 0);
        // Nothing differs before the condition starts.
        let divergence = paired
            .divergence
            .as_ref()
            .expect("an empty counter changes the day");
        let first = divergence
            .control
            .iter()
            .chain(&divergence.intervention)
            .map(|l| l.time)
            .min()
            .unwrap();
        assert!(first >= plan.from, "the runs split before the condition");
        // The control run is the unchanged world crossing the same seams.
        let again = plan.run(false).unwrap();
        assert_eq!(again.hash, paired.control.state_hash);
        assert_ne!(paired.control.state_hash, paired.intervention.state_hash);
    }

    #[test]
    fn an_arm_opened_at_the_window_end_holds_the_reported_events() {
        // Preview opens one arm through `play` at the end of the window. It must
        // hold the very events the paired report names, under the same IDs, or
        // the report's links would point at a different world.
        let mut plan = spec(|_| {}).unwrap();
        plan.minutes = 900;
        let paired = plan.compare().unwrap();
        let divergence = paired.divergence.as_ref().unwrap();
        for (arm, line, only) in [
            (
                Arm::Intervention,
                &divergence.intervention,
                &paired.only_intervention,
            ),
            (Arm::Control, &divergence.control, &paired.only_control),
        ] {
            let mut seen = BTreeMap::new();
            let sim = plan
                .play(arm, plan.opens_at(), |sim| {
                    for e in &sim.state().events {
                        seen.insert(e.id, (e.time, e.actor, e.kind.clone(), e.detail.clone()));
                    }
                })
                .unwrap();
            assert_eq!(sim.state().clock.now, plan.opens_at());
            for l in line.iter().chain(only).filter(|l| l.time < plan.opens_at()) {
                assert_eq!(
                    seen.get(&l.id),
                    Some(&(l.time, l.actor, l.kind.clone(), l.detail.clone())),
                    "{} run lost event {}",
                    arm.name(),
                    l.id
                );
            }
        }
    }

    #[test]
    fn lifting_a_condition_restores_the_world_value() {
        let plan = spec(|v| {
            v["condition"] = serde_json::json!({"weather": {"min_kmh": 90, "max_kmh": 99}})
        })
        .unwrap();
        let (mut state, mut agents) = Sim::initial_state(plan.spec.seed, plan.spec.people);
        let before = (state.data.climate.wind_min, state.data.climate.wind_max);
        let saved = plan.apply(&mut state, &mut agents);
        assert_eq!(state.data.climate.wind_min, 90);
        plan.lift(saved, &mut state, &mut agents);
        assert_eq!(
            (state.data.climate.wind_min, state.data.climate.wind_max),
            before
        );

        let plan =
            spec(|v| v["condition"] = serde_json::json!({"social": {"resident": "Eva Holt"}}))
                .unwrap();
        let (mut state, mut agents) = Sim::initial_state(plan.spec.seed, plan.spec.people);
        let i = plan.follow;
        let bonds = agents[i].bonds.len();
        let saved = plan.apply(&mut state, &mut agents);
        assert!(agents[i].bonds.is_empty());
        assert!(agents.iter().all(|a| !a.bonds.contains_key(&i)));
        plan.lift(saved, &mut state, &mut agents);
        assert_eq!(agents[i].bonds.len(), bonds);
    }
}
