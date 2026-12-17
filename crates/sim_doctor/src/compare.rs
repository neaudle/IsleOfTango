//! Run comparison, so a kernel change can be reviewed as a metric diff.
//!
//! A report is a snapshot of behaviour, and a prose claim that a change "made no
//! difference" is not checkable. `Report::metrics` flattens a report to named scalars
//! and `Report::diff` lists the ones two runs disagree about, so the same harness that
//! measures a run can measure the difference between two of them.

use crate::metrics::{MetricChange, Report};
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
        put(&mut out, "bonds", self.bonds.bonds as f64);
        put(&mut out, "mutual bonds", self.bonds.mutual_bonds as f64);
        put(&mut out, "mean trust", self.bonds.mean_strength);
        put(&mut out, "strongest trust", self.bonds.strongest as f64);
        put(&mut out, "bondless", self.bonds.bondless as f64);
        put(&mut out, "partners each", self.bonds.mean_partners);
        put(&mut out, "rumour reach", self.spread.ever as f64);
        put(&mut out, "rumour peak", self.spread.peak_holders as f64);
        put(&mut out, "rumour hearsay", self.spread.peak_hearsay as f64);
        put(&mut out, "mean memories", self.memory.mean_memories);
        put(&mut out, "memory full share", self.memory.full_share);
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
    use crate::{Config, evaluate};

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
}
