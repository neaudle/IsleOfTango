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

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::VILLAGE;

    fn week() -> Config {
        Config::new(42, VILLAGE, 6 * 1440)
    }

    /// Only read when the routine check fails: where each resident of the
    /// settlement is and what they are doing on the hour from 19:00 to 03:00
    /// over the first two nights, so a lost night shift shows whether the
    /// keepers left the tower, never reached it, or slept through.
    fn night_shift_trace(cfg: &Config, settlement: &str) -> String {
        let mut sim = cfg.scenario.build(cfg.seed, cfg.people).unwrap();
        let data = &sim.state().data;
        let Some(town) = data.settlements.iter().position(|t| t.name == settlement) else {
            return format!("no settlement named {settlement}");
        };
        let keepers: Vec<usize> = (0..data.people.len())
            .filter(|&i| {
                data.people[i].machine.is_none() && data.district(data.people[i].home) == town
            })
            .collect();
        let mut out = String::from("night trace (resident: act@room per hour):");
        for night in 0..2u64 {
            for hour in 19..=27u64 {
                let at = night * 1440 + hour * 60;
                sim.advance(at);
                let data = &sim.state().data;
                let line: Vec<String> = keepers
                    .iter()
                    .map(|&i| {
                        let a = sim.get(i);
                        format!(
                            "{} {:?}@{}",
                            data.people[i].name, a.act, data.rooms[a.room].key
                        )
                    })
                    .collect();
                out += &format!(
                    "\n  day {} {:02}:00 {}",
                    at / 1440 + 1,
                    hour % 24,
                    line.join("; ")
                );
            }
        }
        out
    }

    #[test]
    fn a_week_of_the_fixture_needs_no_operator() {
        let report = evaluate(&week()).unwrap();
        assert_eq!(report.people, VILLAGE);
        assert_eq!(report.settlements, 7);
        assert!(
            report.checks.replay_identical,
            "the same seed stopped matching itself"
        );
        assert!(
            report.checks.worker_identical,
            "the worker count changed the world"
        );
        assert!(
            report.checks.resume_identical,
            "a save and restore changed the world"
        );
        assert_eq!(report.dropped_events, 0, "the sample grid lost events");
        // The fixture chains work blocks for hours, so a handful of long unbroken
        // work streaks is the measured baseline at this seed, not a defect.
        assert!(
            report.anomalies.stall_episodes <= 10,
            "stalls grew: {:?}",
            report.anomalies
        );
        assert_eq!(report.anomalies.failure_loops, 0);
        assert_eq!(report.anomalies.isolated_residents, 0);
        assert!(report.crossings > 0, "the weekly visit never happens");
        assert!(
            report.travel.minutes_max >= 36,
            "the ferry crossing is not measured: {:?}",
            report.travel
        );
        assert!(report.travel.legs > 0);
        assert!(report.social.talk > 0 && report.social.reports > 0);
        assert!(report.social.trust_changes > 0);
        assert!(report.activity_share["Sleep"] > 0.1);
        assert!(report.activity_share["Work"] > 0.05);
        for need in report.needs.iter() {
            assert!(
                need.peak_hunger > 300,
                "{} never got hungry",
                need.settlement
            );
        }
        assert!(report.kernel.evaluate_us_per_decision > 0.);
        assert!(report.text().contains("needs"));
        assert_eq!(report.routine.len(), report.settlements * 24);
        for need in report.needs.iter() {
            let day: Vec<&RoutineHour> = report
                .routine
                .iter()
                .filter(|hour| hour.settlement == need.settlement)
                .collect();
            assert_eq!(day.len(), 24);
            let share =
                |hour: &RoutineHour, minutes: u64| minutes as f64 / hour.samples.max(1) as f64;
            let asleep: Vec<f64> = day.iter().map(|hour| share(hour, hour.asleep)).collect();
            let working: Vec<f64> = day.iter().map(|hour| share(hour, hour.working)).collect();
            let peak = |share: &[f64]| {
                share
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
                    .map(|(hour, _)| hour)
                    .unwrap()
            };
            let asleep_at = peak(&asleep);
            assert!(
                !(8..=20).contains(&asleep_at) && asleep[asleep_at] > 0.5,
                "{} is most awake at {asleep_at}: {asleep:?}",
                need.settlement
            );
            let working_at = peak(&working);
            // Three of the five lighthouse residents work the 19:00–03:00 shift.
            let on_shift = if need.settlement == "Storm Cape Light" {
                working_at >= 19 || working_at < 3
            } else {
                (8..17).contains(&working_at)
            };
            if !(on_shift && working[working_at] > 0.3) {
                panic!(
                    "{} is most working at {working_at}: {working:?}\n{}",
                    need.settlement,
                    night_shift_trace(&week(), &need.settlement)
                );
            }
            assert!(
                day.iter()
                    .map(|hour| share(hour, hour.at_home))
                    .sum::<f64>()
                    > 6.,
                "{} spends under six hours a day at home",
                need.settlement
            );
        }
        assert!(report.bonds.bonds > 100, "the village has no bonds");
        assert!(report.bonds.mutual_bonds > 50, "no bond is mutual");
        assert!(report.bonds.mean_strength > 0.);
        assert!(report.bonds.strongest >= 8);
        assert_eq!(report.bonds.bondless, 0, "someone has no bonds at all");
        assert!(report.bonds.mean_partners > 1.);
        let biological: usize = report.needs.iter().map(|need| need.residents).sum();
        assert_eq!(report.variety.residents, biological as u64);
        assert!(
            (0.7..=1.).contains(&report.variety.entropy_median),
            "the village went monotone: {:?}",
            report.variety
        );
        assert!(report.variety.entropy_min <= report.variety.entropy_median);
        assert!(report.variety.entropy_median <= report.variety.entropy_max);
        assert_eq!(report.variety.one_activity, 0);
        assert!(
            report.variety.activities_min >= 5,
            "one inhabitant only does a few things: {:?}",
            report.variety
        );
        assert!(
            report.variety.contacts_min >= 1,
            "one inhabitant is alone all week: report the isolation finding"
        );
        assert!(report.variety.contacts_max > report.variety.contacts_min);
        assert!(report.variety.contacts_median >= 5., "nobody keeps company");
        assert!(
            report.variety.quiet * 20 <= report.variety.residents,
            "{} of {} inhabitant has almost nobody to talk to",
            report.variety.quiet,
            report.variety.residents
        );
        assert!(report.text().contains("variety"));
        assert_eq!(biological, report.people - 4, "icons do not eat here");
        assert_eq!(report.spread.residents as usize, biological);
        assert_eq!(
            report.spread.ever, report.spread.residents,
            "the closure rumour stops short of the whole village"
        );
        assert!(
            report.spread.peak_hearsay > 0,
            "the rumour only ever spreads by direct observation"
        );
        assert!(report.spread.peak_holders >= report.spread.peak_same_day);
        assert!(report.spread.peak_holders <= report.spread.residents);
        assert!(report.spread.curve.len() <= 64, "the curve grew unbounded");
        for pair in report.spread.curve.windows(2) {
            assert!(
                pair[1].minute > pair[0].minute,
                "the curve went back in time"
            );
            assert!(
                pair[1].holders >= pair[0].holders,
                "the curve lost holders: {pair:?}"
            );
        }
        let first = report.spread.first_minute.unwrap();
        let last = report.spread.last_minute.unwrap();
        assert!(first <= last && last <= report.minutes, "{first} to {last}");
        assert_eq!(report.memory.residents as usize, biological);
        assert!(report.memory.samples > 0);
        assert!(report.memory.mean_memories > 0. && report.memory.mean_memories <= 32.);
        assert!(report.memory.mean_observations <= 12.);
        assert!(report.memory.full_share > 0., "nobody fills their memory");
        assert!(report.memory.full_share <= 1.);
        assert!(report.memory.at_capacity <= report.memory.residents);
        assert!(!report.shapes.is_empty(), "nobody has a routine");
        for shape in report.shapes.iter() {
            assert_eq!(shape.day.len(), 24, "the day shape is not a day");
            assert!((0. ..=1.).contains(&shape.entropy), "{shape:?}");
            assert!((0. ..=1.).contains(&shape.busiest_share));
        }
        assert!(
            report
                .shapes
                .windows(2)
                .all(|pair| pair[0].entropy <= pair[1].entropy),
            "the flattest residents are not sorted"
        );
        for need in report.needs.iter() {
            assert!(need.residents > 0, "{} has no residents", need.settlement);
        }
    }

    #[test]
    fn one_life_can_be_inspected_without_changing_the_world() {
        let plain = evaluate(&Config::new(42, VILLAGE, 720)).unwrap();
        assert!(plain.focus.is_none(), "a plain report names nobody");
        let focused = evaluate(&Config {
            focus: Some(5),
            ..Config::new(42, VILLAGE, 720)
        })
        .unwrap();
        assert!(
            focused.same_state(&plain),
            "inspecting one life changed the world"
        );
        let one = focused.focus.clone().unwrap();
        assert_eq!(one.resident, 5);
        assert!(!one.settlement.is_empty());
        assert_eq!(one.day.len(), 24, "the day shape is not a day");
        assert!((0. ..=1.).contains(&one.entropy));
        assert!(one.completed > 0, "resident 5 did nothing all window");
        assert_eq!(one.memories.min(32), one.memories, "memory passed its cap");
        assert_eq!(
            one.observations.min(12),
            one.observations,
            "observations passed their cap"
        );
        assert_eq!(
            one.findings
                .iter()
                .filter(|f| f.resident != Some(5))
                .count(),
            0,
            "the report blamed somebody else for this life"
        );
        assert!(focused.text().contains("resident 5 "));
        let json = serde_json::to_string(&focused).unwrap();
        assert_eq!(serde_json::from_str::<Report>(&json).unwrap(), focused);
    }

    #[test]
    fn a_life_can_be_watched_without_blowing_up_the_report() {
        let report = evaluate(&Config {
            focus: Some(3),
            watch_minutes: 16,
            ..Config::new(42, VILLAGE, 1440)
        })
        .unwrap();
        let one = report.focus.clone().unwrap();
        assert_eq!(one.timeline.len(), 48);
        assert_eq!(one.watch_minutes, 30);
        for pair in one.timeline.windows(2) {
            assert!(
                pair[1].minute > pair[0].minute,
                "the timeline went back in time"
            );
        }
        assert!(report.text().contains("watched every 30 minutes"));
        let inspected = evaluate(&Config {
            focus: Some(3),
            ..Config::new(42, VILLAGE, 1440)
        })
        .unwrap();
        let plain = inspected.focus.as_ref().unwrap();
        assert!(plain.timeline.is_empty());
        assert_eq!(plain.watch_minutes, 0);
        let mut old_report = serde_json::to_value(&inspected).unwrap();
        let old_focus = old_report["focus"].as_object_mut().unwrap();
        for key in ["explanation", "timeline", "watch_minutes"] {
            old_focus.remove(key);
        }
        assert!(serde_json::from_value::<Report>(old_report).is_ok());
        // A month sampled every minute would be 43,200 rows, so the interval widens.
        let long = evaluate(&Config {
            focus: Some(3),
            watch_minutes: 1,
            ..Config::new(42, VILLAGE, 30 * 1440)
        })
        .unwrap();
        let long = long.focus.clone().unwrap();
        assert!(long.watch_minutes > 1, "the interval did not widen");
        assert!(
            long.timeline.len() <= 600,
            "{} timeline points",
            long.timeline.len()
        );
    }

    #[test]
    fn the_kernel_explains_the_focused_inhabitants_current_action() {
        let report = evaluate(&Config {
            focus: Some(12),
            ..Config::new(42, VILLAGE, 1440)
        })
        .unwrap();
        let why = &report.focus.clone().unwrap().explanation;
        assert!(
            !why.scores.is_empty(),
            "the kernel published no utility trace"
        );
        assert!(
            why.scores.contains("Plan {"),
            "the trace names no candidate plans: {why:?}"
        );
        assert!(
            why.scores.contains("hunger"),
            "the trace has no needs: {why:?}"
        );
        assert!(why.began <= 1440, "{why:?} began after the window");
        assert!(why.ends > why.began, "{why:?} has no duration");
        assert!(!why.doing.is_empty());
        assert!(report.text().contains("caused by event"));
    }

    #[test]
    fn a_focus_outside_the_fixture_is_rejected() {
        let error = Config {
            focus: Some(VILLAGE),
            ..Config::new(42, VILLAGE, 600)
        }
        .validate()
        .err()
        .unwrap()
        .to_string();
        assert!(error.contains("outside"), "{error}");
    }

    #[test]
    fn a_short_window_reports_no_per_resident_findings() {
        let report = evaluate(&Config::new(42, VILLAGE, 1440)).unwrap();
        assert!(report.completions > 500, "one day is a busy day");
        assert_eq!(report.anomalies.starved_residents, 0);
        assert_eq!(report.anomalies.isolated_residents, 0);
    }

    #[test]
    fn the_json_form_carries_the_same_report() {
        let report = evaluate(&week()).unwrap();
        let json = serde_json::to_string(&report).unwrap();
        let restored: Report = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.state_hash, report.state_hash);
        assert_eq!(restored.findings, report.findings);
        assert!(json.contains("activity_share"));
    }

    #[test]
    fn an_outage_shows_up_as_a_meal_shortage() {
        let report = evaluate(&week().scenario(Scenario::Outage)).unwrap();
        assert!(
            report
                .failures
                .get("no seat or meal")
                .is_some_and(|&count| count > 0),
            "an empty world produced no meal shortage: {:?}",
            report.failures
        );
        assert!(
            report
                .needs
                .iter()
                .map(|need| need.hunger_minutes)
                .sum::<u64>()
                > 0
        );
    }

    #[test]
    fn a_storm_shows_up_as_suspended_crossings() {
        let report = evaluate(&week().scenario(Scenario::Storm)).unwrap();
        assert!(
            report
                .failures
                .get("ferry suspended by wind")
                .is_some_and(|&count| count > 0),
            "a storm produced no suspended departures: {:?}",
            report.failures
        );
    }

    #[test]
    fn isolation_tracks_completed_contact_instead_of_initial_bonds() {
        use rayon::prelude::*;
        // Seeds are independent worlds: evaluate them in parallel, assert per seed.
        let seeds: Vec<u64> = (0..=19).chain([42]).collect();
        let outcomes: Vec<_> = seeds
            .into_par_iter()
            .map(|seed| {
                let scenario = Scenario::Isolation;
                let outsider = {
                    let (state, agents) = sim_core::Sim::initial_state(seed, VILLAGE);
                    crate::scenario::villager(&state, &agents).unwrap()
                };
                let report = evaluate(&Config {
                    seed,
                    focus: Some(outsider),
                    ..week().scenario(scenario)
                })
                .unwrap_or_else(|err| panic!("isolation evaluation failed on seed {seed}: {err}"));
                let life = report.focus.unwrap();
                let isolated = life.talks + life.assists == 0;
                assert_eq!(
                    life.findings.iter().any(|f| f.kind == "isolated"),
                    isolated,
                    "seed {seed}, {} talks, {} assists",
                    life.talks,
                    life.assists
                );
                if isolated {
                    assert!(report.anomalies.isolated_residents > 0);
                } else {
                    assert!(
                        life.partners > 0,
                        "the invited resident also has a partner (seed {seed}, {} talks, {} assists)",
                        life.talks,
                        life.assists
                    );
                }
                (seed, isolated)
            })
            .collect();
        assert!(
            outcomes.iter().any(|&(_, isolated)| isolated)
                && outcomes.iter().any(|&(_, isolated)| !isolated),
            "expected both isolated and reconnected residents by the end of the run: {outcomes:?}"
        );
    }

    #[test]
    fn a_newcomer_still_lives_a_full_life() {
        let report = evaluate(&week().scenario(Scenario::Newcomer)).unwrap();
        assert!(report.completions > 1_000);
        assert_eq!(report.dropped_events, 0);
        assert!(report.checks.replay_identical);
    }

    #[test]
    fn a_one_minute_grid_measures_individual_legs() {
        let report = evaluate(&Config {
            minutes: 2 * 1440,
            chunk: 1,
            ..week()
        })
        .unwrap();
        assert!(report.travel.minutes_max >= report.travel.minutes_min);
        assert!(report.travel.minutes_max > 0, "no leg was measured");
        assert!(report.travel.longest_leg.is_some());
        assert_eq!(report.travel.granularity_minutes, 1);
    }

    #[test]
    fn configurations_the_kernel_cannot_run_are_rejected() {
        assert!(Config::new(1, 14, 1440).validate().is_err());
        assert!(Config::new(1, 15, 0).validate().is_err());
        assert!(
            Config {
                chunk: 0,
                ..Config::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            Config {
                workers: 0,
                ..Config::default()
            }
            .validate()
            .is_err()
        );
        assert!(Config::default().validate().is_ok());
    }

    #[test]
    fn hashes_separate_seeds_and_follow_the_state() {
        let one = fingerprint(&week(), 1).unwrap();
        assert_eq!(one, fingerprint(&week(), 1).unwrap());
        assert_eq!(one, resume_fingerprint(&week()).unwrap());
        assert_ne!(
            one,
            fingerprint(&Config::new(7, VILLAGE, 6 * 1440), 1).unwrap()
        );
        assert_eq!(
            state_hash(&Scenario::Baseline.build(42, VILLAGE).unwrap())
                .unwrap()
                .len(),
            16
        );
    }
}
