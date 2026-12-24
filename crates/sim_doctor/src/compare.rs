//! Run comparison, so a kernel change can be reviewed as a metric diff.
//!
//! A report is a snapshot of behaviour, and a prose claim that a change "made no
//! difference" is not checkable. `Report::metrics` flattens a report to named scalars
//! and `Report::diff` lists the ones two runs disagree about, so the same harness that
//! measures a run can measure the difference between two of them.

use crate::metrics::{FindingChange, LifeChange, MetricChange, Report, ResidentFocus};
use std::collections::BTreeMap;

/// The metrics that measure the machine the run happened to execute on. They belong
/// in a report, and they are never evidence that a kernel change moved behaviour.
const WALL: [&str; 3] = [
    "wall advance ms",
    "wall evaluate us per decision",
    "wall commit us per decision",
];

impl Report {
    /// Every scalar a kernel change can move, under a stable name. The names exist so
    /// two runs built from different code can be compared line by line.
    pub fn metrics(&self) -> BTreeMap<String, f64> {
        let mut out = BTreeMap::new();
        let put = |out: &mut BTreeMap<String, f64>, key: &str, value: f64| {
            out.insert(key.into(), value);
        };
        put(&mut out, "minutes", self.minutes as f64);
        put(&mut out, "people", self.people as f64);
        put(&mut out, "completions", self.completions as f64);
        put(&mut out, "decisions", self.decisions as f64);
        put(&mut out, "crossings", self.crossings as f64);
        put(&mut out, "dropped events", self.dropped_events as f64);
        put(&mut out, "findings", self.findings.len() as f64);
        put(
            &mut out,
            "resident minutes",
            self.kernel.resident_minutes as f64,
        );
        put(
            &mut out,
            "actions per 1k resident minutes",
            self.kernel.actions_per_1k_resident_minutes,
        );
        put(&mut out, "wall advance ms", self.kernel.advance_ms as f64);
        put(
            &mut out,
            "wall evaluate us per decision",
            self.kernel.evaluate_us_per_decision,
        );
        put(
            &mut out,
            "wall commit us per decision",
            self.kernel.commit_us_per_decision,
        );
        for (reason, count) in self.failures.iter() {
            put(&mut out, &format!("failure {reason}"), *count as f64);
        }
        for (activity, share) in self.activity_share.iter() {
            put(&mut out, &format!("share {activity}"), *share);
        }
        put(&mut out, "talk", self.social.talk as f64);
        put(&mut out, "assist", self.social.assist as f64);
        put(&mut out, "declined", self.social.declined as f64);
        put(&mut out, "interrupted", self.social.interrupted as f64);
        put(&mut out, "trust changes", self.social.trust_changes as f64);
        put(&mut out, "reports", self.social.reports as f64);
        put(&mut out, "reroutes", self.social.reroutes as f64);
        put(&mut out, "travel legs", self.travel.legs as f64);
        put(&mut out, "travel mean minutes", self.travel.minutes_mean);
        put(
            &mut out,
            "travel max minutes",
            self.travel.minutes_max as f64,
        );
        put(
            &mut out,
            "peak hunger",
            self.needs
                .iter()
                .map(|need| need.peak_hunger)
                .max()
                .unwrap_or_default() as f64,
        );
        put(
            &mut out,
            "hunger minutes",
            self.needs
                .iter()
                .map(|need| need.hunger_minutes)
                .sum::<u64>() as f64,
        );
        put(
            &mut out,
            "unmet meals",
            self.needs.iter().map(|need| need.unmet_meals).sum::<u64>() as f64,
        );
        let h = &self.hunger;
        let far = h.buckets.get(2).map_or(0., |b| b.hungry_share);
        put(&mut out, "hungry samples", h.hungry_samples as f64);
        put(&mut out, "hungry mornings", h.hungry_mornings as f64);
        put(&mut out, "hungry morning share", h.hungry_morning_share);
        put(&mut out, "far hungry morning share", far);
        put(&mut out, "bonds", self.bonds.bonds as f64);
        put(&mut out, "mutual bonds", self.bonds.mutual_bonds as f64);
        put(&mut out, "mean trust", self.bonds.mean_strength);
        put(&mut out, "strongest trust", self.bonds.strongest as f64);
        put(&mut out, "bondless", self.bonds.bondless as f64);
        put(&mut out, "partners each", self.bonds.mean_partners);
        put(
            &mut out,
            "outstanding favors",
            self.bonds.outstanding_favors as f64,
        );
        put(&mut out, "rumour reach", self.spread.ever as f64);
        put(&mut out, "rumour peak", self.spread.peak_holders as f64);
        put(&mut out, "rumour hearsay", self.spread.peak_hearsay as f64);
        put(&mut out, "mean memories", self.memory.mean_memories);
        put(&mut out, "memory full share", self.memory.full_share);
        put(&mut out, "entropy mean", self.variety.entropy_mean);
        put(&mut out, "entropy median", self.variety.entropy_median);
        put(
            &mut out,
            "one activity residents",
            self.variety.one_activity as f64,
        );
        put(&mut out, "activities each", self.variety.activities_mean);
        put(
            &mut out,
            "partners each median",
            self.variety.contacts_median,
        );
        put(&mut out, "partners max", self.variety.contacts_max as f64);
        put(&mut out, "quiet residents", self.variety.quiet as f64);
        put(&mut out, "stalls", self.anomalies.stall_episodes as f64);
        put(
            &mut out,
            "failure loops",
            self.anomalies.failure_loops as f64,
        );
        put(&mut out, "reversals", self.anomalies.reversals as f64);
        put(
            &mut out,
            "starved residents",
            self.anomalies.starved_residents as f64,
        );
        put(
            &mut out,
            "isolated residents",
            self.anomalies.isolated_residents as f64,
        );
        put(
            &mut out,
            "replay identical",
            self.checks.replay_identical as u8 as f64,
        );
        put(
            &mut out,
            "workers identical",
            self.checks.worker_identical as u8 as f64,
        );
        put(
            &mut out,
            "resume identical",
            self.checks.resume_identical as u8 as f64,
        );
        out
    }

    /// True when both runs ended in exactly the same serialised state.
    pub fn same_state(&self, other: &Self) -> bool {
        self.state_hash == other.state_hash
    }

    /// The metrics two runs disagree about, biggest move first in either direction: a
    /// metric that collapses to zero is the change an observer came to read. A metric
    /// only one run reports is not a disagreement, so a new metric cannot show up as
    /// an infinite move.
    ///
    /// Metrics that measure the machine rather than the world are kept out of the
    /// ordinary diff: a wall-clock timing moves on every run, so it buries the metrics
    /// a kernel change is supposed to be reviewed by. `diff_wall` reports them alone.
    pub fn diff(&self, other: &Self) -> Vec<MetricChange> {
        Self::compare_with(self, other, false)
    }

    /// The wall-clock metrics two runs disagree about. These measure the machine the
    /// earlier run happened to run on, so they are a lead, not a verdict.
    pub fn diff_wall(&self, other: &Self) -> Vec<MetricChange> {
        Self::compare_with(self, other, true)
    }

    /// The findings two runs disagree about, counted per inhabitant. The metric diff
    /// compares counts, so a stall that moves from one resident to another leaves the
    /// count untouched and reads as no change; this is the view that shows the move.
    pub fn diff_findings(&self, other: &Self) -> Vec<FindingChange> {
        let (before, after) = (self.tally(), other.tally());
        let mut keys: Vec<(String, Option<usize>)> =
            before.keys().chain(after.keys()).cloned().collect();
        keys.sort();
        keys.dedup();
        let mut changes: Vec<FindingChange> = keys
            .into_iter()
            .filter_map(|key| {
                let was = before.get(&key).map(|t| t.0).unwrap_or_default();
                let now = after.get(&key).map(|t| t.0).unwrap_or_default();
                (was != now).then(|| FindingChange {
                    detail: after
                        .get(&key)
                        .or(before.get(&key))
                        .map(|t| t.2.clone())
                        .unwrap_or_default(),
                    kind: key.0.clone(),
                    resident: key.1,
                    before: was,
                    after: now,
                })
            })
            .collect();
        changes.sort_by(|a, b| {
            b.delta()
                .abs()
                .cmp(&a.delta().abs())
                .then(a.kind.cmp(&b.kind))
                .then(a.resident.cmp(&b.resident))
        });
        changes
    }

    /// Where two runs diverged for the focused inhabitant, or `None` when either run
    /// has no focus, or they follow different inhabitants. The metric diff says the
    /// village changed; this says at which minute one particular life changed.
    pub fn diff_life(&self, other: &Self) -> Option<LifeChange> {
        let (before, after) = (self.focus.as_ref()?, other.focus.as_ref()?);
        if before.resident != after.resident {
            return None;
        }
        let (before_hours, after_hours) = (Self::timeline(before), Self::timeline(after));
        let mut differing = 0u64;
        let mut divergence = None;
        let mut compared = 0u64;
        for (minute, was) in before_hours.iter() {
            if let Some(now) = after_hours.get(minute) {
                compared += 1;
                if was != now {
                    differing += 1;
                    divergence.get_or_insert(*minute);
                }
            }
        }
        let mut moves = vec![];
        let mut activities: Vec<&String> = before
            .activity_minutes
            .keys()
            .chain(after.activity_minutes.keys())
            .collect();
        activities.sort();
        activities.dedup();
        for name in activities {
            let (was, now) = (Self::share(before, name), Self::share(after, name));
            if was != now {
                moves.push(MetricChange {
                    metric: format!("share {name}"),
                    before: was,
                    after: now,
                });
            }
        }
        moves.sort_by(|a, b| {
            b.relative()
                .abs()
                .total_cmp(&a.relative().abs())
                .then(a.metric.cmp(&b.metric))
        });
        Some(LifeChange {
            resident: before.resident,
            compared,
            differing,
            divergence,
            day_before: before.day.clone(),
            day_after: after.day.clone(),
            entropy_before: before.entropy,
            entropy_after: after.entropy,
            moves,
        })
    }

    /// Episodes per (kind, resident), with the first minute and the first detail.
    /// Findings are sorted, so the first entry per inhabitant is the earliest.
    fn tally(&self) -> BTreeMap<(String, Option<usize>), (u64, u64, String)> {
        let mut out = BTreeMap::new();
        for finding in self.findings.iter() {
            let key = (finding.kind.clone(), finding.resident);
            let entry = out
                .entry(key)
                .or_insert_with(|| (0, finding.minute, finding.detail.clone()));
            entry.0 += 1;
            entry.1 = entry.1.min(finding.minute);
        }
        out
    }

    fn timeline(focus: &ResidentFocus) -> BTreeMap<u64, String> {
        focus
            .timeline
            .iter()
            .map(|moment| (moment.minute, moment.doing.clone()))
            .collect()
    }

    fn share(focus: &ResidentFocus, name: &str) -> f64 {
        let total: u64 = focus.activity_minutes.values().sum();
        if total == 0 {
            0.
        } else {
            *focus.activity_minutes.get(name).unwrap_or(&0) as f64 / total as f64
        }
    }

    fn compare_with(&self, other: &Self, wall: bool) -> Vec<MetricChange> {
        let (before, after) = (self.metrics(), other.metrics());
        let mut changes: Vec<MetricChange> = before
            .iter()
            .filter(|(name, _)| WALL.contains(&name.as_str()) == wall)
            .filter_map(|(name, was)| {
                let now = *after.get(name)?;
                (now != *was).then(|| MetricChange {
                    metric: name.clone(),
                    before: *was,
                    after: now,
                })
            })
            .collect();
        changes.sort_by(|a, b| {
            b.relative()
                .abs()
                .total_cmp(&a.relative().abs())
                .then(a.metric.cmp(&b.metric))
        });
        changes
    }
}
