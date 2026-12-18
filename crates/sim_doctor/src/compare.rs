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

#[cfg(test)]
mod tests {
    use crate::{Config, Finding, evaluate};

    #[test]
    fn every_metric_has_a_stable_name_and_a_finite_value() {
        let report = evaluate(&Config::new(5, 20, 480)).unwrap();
        let metrics = report.metrics();
        assert!(metrics.len() > 40, "only {} metrics", metrics.len());
        for (name, value) in metrics.iter() {
            assert!(value.is_finite(), "{name} is not finite");
        }
        for name in [
            "completions",
            "talk",
            "bonds",
            "rumour reach",
            "mean memories",
            "entropy mean",
            "partners each median",
            "stalls",
            "resume identical",
            "wall advance ms",
        ] {
            assert!(metrics.contains_key(name), "no metric named {name}");
        }
        assert!(report.same_state(&report));
    }

    #[test]
    fn a_run_does_not_differ_from_itself() {
        let report = evaluate(&Config::new(5, 20, 480)).unwrap();
        let changes = report.diff(&report);
        assert!(changes.is_empty(), "{changes:?}");
        assert!(report.diff_wall(&report).is_empty());
    }

    #[test]
    fn a_moved_metric_is_the_difference_between_two_runs() {
        let before = evaluate(&Config::new(5, 20, 480)).unwrap();
        let mut after = before.clone();
        after.completions += 10;
        after.anomalies.stall_episodes += 1;
        let changes = before.diff(&after);
        assert_eq!(changes.len(), 2, "{changes:?}");
        let stalls = changes
            .iter()
            .find(|change| change.metric == "stalls")
            .unwrap()
            .clone();
        assert_eq!((stalls.before, stalls.after), (0., 1.));
        assert_eq!(stalls.delta(), 1.);
        assert_eq!(stalls.relative(), f64::INFINITY, "0 to 1 has no ratio");
        after.completions = before.completions - 10;
        let moved = before
            .diff(&after)
            .into_iter()
            .find(|change| change.metric == "completions")
            .unwrap();
        assert_eq!(moved.delta(), -10.);
        assert!(moved.relative() < 0., "a fall reads as a fall");
        assert!(
            before.same_state(&after),
            "the state hash records the world, not the report"
        );
        let mut other = after.clone();
        other.state_hash = "0000000000000000".into();
        assert!(
            !before.same_state(&other),
            "a different world reports the same state"
        );
    }

    #[test]
    fn a_collapse_outranks_a_rise() {
        let before = evaluate(&Config::new(5, 20, 480)).unwrap();
        let mut after = before.clone();
        after.completions = 0;
        after.decisions += 1;
        let changes = before.diff(&after);
        assert_eq!(changes.len(), 2, "{changes:?}");
        assert_eq!(
            changes[0].metric, "completions",
            "the metric that vanished is the one worth reading first"
        );
        assert!(changes[0].relative() < 0.);
    }

    #[test]
    fn wall_clock_metrics_never_lead_the_behaviour_diff() {
        let before = evaluate(&Config::new(5, 20, 480)).unwrap();
        let mut after = before.clone();
        after.kernel.advance_ms += 500;
        after.kernel.evaluate_us_per_decision += 9.;
        after.social.assist += 3;
        let behaviour = before.diff(&after);
        assert_eq!(behaviour.len(), 1, "{behaviour:?}");
        assert_eq!(behaviour[0].metric, "assist");
        let timings = before.diff_wall(&after);
        assert_eq!(timings.len(), 2, "{timings:?}");
        assert!(
            timings
                .iter()
                .all(|change| change.metric.starts_with("wall "))
        );
        for name in before
            .metrics()
            .keys()
            .filter(|name| name.starts_with("wall "))
        {
            assert!(
                !behaviour.iter().any(|change| &change.metric == name),
                "{name} leaked into the behaviour diff"
            );
        }
    }

    fn stalled(resident: usize, minute: u64) -> Finding {
        Finding {
            kind: "stalled".into(),
            resident: Some(resident),
            settlement: Some("Kettle Reach".into()),
            minute,
            detail: format!("Work in room 3 for {minute} minutes"),
        }
    }

    #[test]
    fn a_finding_that_moves_between_residents_is_a_change() {
        let report = evaluate(&Config::new(5, 20, 480)).unwrap();
        let mut earlier = report.clone();
        earlier.findings = vec![stalled(6, 300)];
        let mut later = report.clone();
        later.findings = vec![stalled(7, 300)];
        let changes = earlier.diff_findings(&later);
        assert_eq!(
            changes.len(),
            2,
            "a moved finding is two changes: {changes:?}"
        );
        assert!(
            changes.iter().any(|c| c.resident == Some(6) && c.is_gone()),
            "the resident who stopped stalling is missing: {changes:?}"
        );
        assert!(
            changes.iter().any(|c| c.resident == Some(7) && c.is_new()),
            "the resident who started stalling is missing: {changes:?}"
        );
        assert_eq!(changes[0].detail, "Work in room 3 for 300 minutes");
        assert_eq!(report.diff_findings(&report).len(), 0);
        assert_eq!(earlier.diff_findings(&earlier).len(), 0);
    }

    #[test]
    fn a_counted_finding_reports_the_count_that_moved() {
        let report = evaluate(&Config::new(5, 20, 480)).unwrap();
        let mut earlier = report.clone();
        earlier.findings = vec![stalled(6, 300)];
        let mut later = report.clone();
        later.findings = vec![stalled(6, 300), stalled(6, 900), stalled(6, 1500)];
        let changes = earlier.diff_findings(&later);
        assert_eq!(changes.len(), 1, "{changes:?}");
        assert_eq!(
            (changes[0].before, changes[0].after, changes[0].delta()),
            (1, 3, 2)
        );
        assert!(!changes[0].is_new() && !changes[0].is_gone());
    }

    #[test]
    fn a_life_diff_without_a_recorded_life_says_so() {
        let before = evaluate(&Config {
            focus: Some(3),
            ..Config::new(5, 20, 480)
        })
        .unwrap();
        let after = evaluate(&Config {
            focus: Some(3),
            ..Config::new(6, 20, 480)
        })
        .unwrap();
        let life = before.diff_life(&after).unwrap();
        assert_eq!(life.compared, 0, "neither run recorded a timeline");
        assert_eq!(life.differing, 0);
        assert_eq!(life.divergence, None);
        assert!(
            !life.is_identical(),
            "two seeds moved the budget, so the lives are not identical"
        );
        assert!(!life.moves.is_empty(), "{life:?}");
    }

    #[test]
    fn a_life_diff_names_the_minute_two_lives_parted() {
        let config = Config {
            focus: Some(3),
            watch_minutes: 30,
            ..Config::new(5, 20, 720)
        };
        let before = evaluate(&config).unwrap();
        let after = evaluate(&Config { seed: 6, ..config }).unwrap();
        let life = before.diff_life(&after).unwrap();
        assert_eq!(life.resident, 3);
        assert!(life.compared > 0, "the timelines share no sampled minute");
        assert!(life.differing > 0, "two seeds left one life untouched");
        assert!(life.differing <= life.compared);
        assert!(
            (Some(0)..Some(after.minutes)).contains(&life.divergence),
            "divergence reported outside the window: {:?}",
            life.divergence
        );
        assert!(!life.is_identical());
        assert!(
            before.diff_life(&before).unwrap().is_identical(),
            "a life does not differ from itself"
        );
        let mut moved = before.clone();
        moved.focus.as_mut().unwrap().resident = 4;
        assert!(
            before.diff_life(&moved).is_none(),
            "the two reports follow different inhabitants"
        );
        let plain = evaluate(&Config::new(5, 20, 240)).unwrap();
        assert!(
            plain.diff_life(&before).is_none(),
            "an unfocused run has no life to diff"
        );
    }
}
