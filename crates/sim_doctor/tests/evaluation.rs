//! End-to-end checks on a built release of the harness. These run the same public
//! API the command line uses, so a passing suite means the shipped tool works.

use sim_core::VILLAGE;
use sim_doctor::{Config, Report, Scenario, evaluate};

#[test]
fn a_week_of_the_fixture_stays_inside_its_measured_bounds() {
    let report = evaluate(&Config::new(42, VILLAGE, 7 * 1440)).unwrap();
    assert_eq!(report.scenario, "baseline");
    assert_eq!(report.people, VILLAGE);
    assert!(
        report.completions > 10_000,
        "the fixture is not busy: {} completions",
        report.completions
    );
    assert_eq!(report.dropped_events, 0);
    assert!(
        report.anomalies.stall_episodes <= 20,
        "stalls grew: {:?}. First stall findings: {:?}",
        report.anomalies,
        report
            .findings
            .iter()
            .filter(|finding| finding.kind == "stalled")
            .take(8)
            .collect::<Vec<_>>()
    );
    assert_eq!(report.anomalies.failure_loops, 0);
    assert_eq!(report.anomalies.starved_residents, 0);
    assert_eq!(report.anomalies.isolated_residents, 0);
    assert!(report.checks.replay_identical);
    assert!(report.checks.worker_identical);
    assert!(report.checks.resume_identical);
    // Seed 42 once shows a keeper at Storm Cape Light alternating Work and Eat
    // (hunger 200+ every 130 minutes on a small-relief meal, no chore or object
    // involved; trace with CHORES_TRACE=78,5800,6700 on the chores example).
    // One such reversal is measured and allowed; more would be a regression.
    assert!(report.anomalies.reversals <= 1, "{:?}", report.anomalies);
    for finding in report.findings.iter() {
        assert!(
            matches!(finding.kind.as_str(), "stalled" | "oscillating"),
            "new finding kind: {finding:?}"
        );
    }
    let json = serde_json::to_string(&report).unwrap();
    let restored: Report = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, report);
}

#[test]
fn a_finer_sample_grid_measures_travel_in_more_detail() {
    let coarse = evaluate(&Config::new(9, VILLAGE, 2 * 1440)).unwrap();
    let fine = evaluate(&Config {
        minutes: 2 * 1440,
        chunk: 1,
        ..Config::new(9, VILLAGE, 2 * 1440)
    })
    .unwrap();
    assert_eq!(
        coarse.travel.legs, fine.travel.legs,
        "the sample grid changed the world"
    );
    assert_eq!(coarse.kernel.resident_minutes, fine.kernel.resident_minutes);
    assert_eq!(coarse.state_hash, fine.state_hash, "state hash changed");
    assert_eq!(coarse.travel.granularity_minutes, 15);
    assert_eq!(fine.travel.granularity_minutes, 1);
    assert!(
        fine.travel.minutes_min < coarse.travel.minutes_min,
        "a coarse grid rounds every short leg up to one whole sample: {:?} vs {:?}",
        coarse.travel,
        fine.travel
    );
    assert!(
        fine.travel.minutes_min > 0,
        "every leg is at least a minute"
    );
}

#[test]
fn a_month_of_autonomous_simulation_stays_inside_its_measured_bounds() {
    // A week hides what a month exposes: need pressure keeps climbing, plan
    // reversals only ever appear in a long run, and personal memory reaches its cap.
    // These bounds are the measured seed-42 month, so a kernel change that makes the
    // world worse in any of those three ways fails here.
    let report = evaluate(&Config::new(42, VILLAGE, 30 * 1440)).unwrap();
    // Printed before any assertion so an earlier failure (stalls, reversals)
    // cannot hide the hunger figures that triage compares between commits.
    eprintln!("month needs: {:?}", report.needs);
    eprintln!("month anomalies: {:?}", report.anomalies);
    assert_eq!(report.minutes, 30 * 1440);
    assert!(report.completions > 90_000, "the month is not busy");
    assert_eq!(report.dropped_events, 0, "the sample grid lost events");
    assert!(report.checks.replay_identical);
    assert!(report.checks.worker_identical);
    assert!(report.checks.resume_identical);
    assert_eq!(report.anomalies.starved_residents, 0);
    assert_eq!(report.anomalies.isolated_residents, 0);
    assert_eq!(report.anomalies.failure_loops, 0);
    assert!(
        // Excessive oscillation. The detector itself is covered in anomaly.rs. Before the
        // weather bulletin the month had a few reversals from ferry suspensions that
        // residents set out into; heeding it leaves none.
        report.anomalies.reversals <= 40,
        "plan reversal moved: {:?}",
        report.anomalies
    );
    if report.anomalies.stall_episodes > 60 {
        for finding in report.findings.iter().filter(|f| f.kind == "stalled") {
            eprintln!("month stall: {finding:?}");
        }
        if report.findings_truncated {
            eprintln!("month findings were truncated");
        }
    }
    assert!(
        report.anomalies.stall_episodes <= 60,
        "stalls grew: {:?}",
        report.anomalies
    );
    for need in report.needs.iter() {
        assert!(
            need.peak_hunger > 0 && need.peak_hunger <= 600,
            "{need:?} has missing hunger measurements or excessive hunger"
        );
        // Measured 18 December 2026, 30 days, main against main plus the lamp
        // supply and the sea bulletin: Lantern Bay alone moved 59 -> 71 (seed
        // 42), 55 -> 25 (7), 36 -> 41 (11), 59 -> 69 (5) with the island total
        // flat (95/96, 73/61, 46/57, 85/88). One settlement's count is chaos
        // around its mean, so it is bounded loosely here and the island total
        // carries the tight bound below.
        assert!(need.unmet_meals <= 80, "{need:?} is starving");
    }
    let unmet: u64 = report.needs.iter().map(|need| need.unmet_meals).sum();
    assert!(unmet <= 120, "{unmet} unmet meals across the island");
    assert!(
        report.memory.full_share > 0.5,
        "memory stopped filling: {:?}",
        report.memory
    );
    assert!(report.memory.mean_memories <= 32.);
    assert!(report.bonds.bonds > report.people as u64 * 20);
    assert!(report.bonds.bondless == 0);
    assert!((1..=report.bonds.bonds).contains(&report.bonds.outstanding_favors));
    assert!(!report.shapes.is_empty());
    assert_eq!(report.memory.residents as usize, report.people - 4);
    assert_eq!(report.variety.residents, report.memory.residents);
    assert!(
        // 0.78 for the two villages alone. Moved to 0.77 +/- 0.02 on 18 December 2026
        // (measured 0.780 on seed 42): feast evenings, storm nights at the hall and
        // days in with a cold spread residents over more rooms and activities.
        // 0.78 for the two villages alone. The lighthouse crew and the island
        // hamlet live in towns of four to eight places, so their routines spread
        // over fewer rooms and the median over everyone settled at 0.760.
        (report.variety.entropy_median - 0.77).abs() < 0.02,
        "the month's routine spread moved: {:?}",
        report.variety.entropy_median
    );
    assert!(
        report.variety.contacts_min >= 5,
        "the loneliest inhabitant moved: {:?}",
        report.variety
    );
    assert_eq!(
        report.variety.quiet, 0,
        "somebody lost everyone they talk to: {:?}",
        report.variety
    );
}

#[test]
fn every_scenario_produces_a_full_report() {
    for pack in Scenario::all() {
        let report = evaluate(
            &Config {
                minutes: 3 * 1440,
                ..Config::new(5, VILLAGE, 3 * 1440)
            }
            .scenario(pack),
        )
        .unwrap();
        assert_eq!(report.scenario, pack.name(), "scenario name mismatch");
        assert_eq!(report.scenario_summary, pack.summary());
        assert_eq!(
            report.kernel.resident_minutes,
            report.people as u64 * report.minutes
        );
        assert!(report.kernel.actions_per_1k_resident_minutes > 0.);
        assert_eq!(report.needs.len(), report.settlements);
        assert!(report.travel.legs > 0, "{pack} produced no travel");
        assert!(report.social.talk > 0, "{pack} produced no conversation");
        assert_eq!(report.routine.len(), report.settlements * 24);
        assert!(
            report.spread.residents > 0,
            "{pack} has no residents to hear it"
        );
        assert!(report.spread.ever > 0, "{pack} produced no rumour");
        assert!(report.bonds.bonds > 0, "{pack} produced no bonds");
        assert_eq!(report.bonds.mean_partners, report.variety.contacts_mean);
        assert!(report.bonds.mean_partners > 0., "{pack} produced no talk");
        if matches!(pack, Scenario::Outage) {
            assert!(report.failures["no seat or meal"] < 3000);
            assert!(report.anomalies.stall_episodes < 50);
        }
        assert!(report.memory.residents > 0, "{pack} has no memory to fill");
        assert!(
            report.memory.mean_memories > 0.,
            "{pack} left nobody with memories"
        );
        assert!(report.shapes.len() <= 3, "{pack} listed too many shapes");
        assert_eq!(report.dropped_events, 0, "{pack} lost events");
        assert!(report.checks.replay_identical, "{pack} is not reproducible");
        assert!(!report.text().is_empty());
    }
}

#[test]
fn a_broken_configuration_is_rejected_before_the_run() {
    assert!(evaluate(&Config::new(1, 14, 1440)).is_err());
    assert!(Scenario::parse("nonsense").is_err());
}

#[test]
fn mutual_trust_requires_two_positive_opinions() {
    let cfg = Config::new(42, VILLAGE, 6 * 1440);
    // Use the report's opening scenario so the reference sees the same
    // residents and chores before independently counting reciprocal trust.
    let mut sim = cfg.scenario.build(cfg.seed, cfg.people).unwrap();
    while sim.state().clock.now < cfg.minutes {
        sim.advance((sim.state().clock.now + cfg.chunk).min(cfg.minutes));
    }
    let mut positive = std::collections::BTreeSet::new();
    for i in 0..sim.state().data.people.len() {
        for (&j, bond) in &sim.get(i).bonds {
            if bond.trust > 0 {
                positive.insert((i, j));
            }
        }
    }
    let reciprocal: Vec<_> = positive
        .iter()
        .filter(|&&(i, j)| positive.contains(&(j, i)))
        .collect();
    assert!(reciprocal.len() < positive.len());
    for focus in [0, VILLAGE - 1] {
        let report = evaluate(&Config {
            focus: Some(focus),
            ..cfg.clone()
        })
        .unwrap();
        assert_eq!(report.bonds.mutual_bonds * 2, reciprocal.len() as u64);
        assert_eq!(
            report.focus.unwrap().mutual_bonds,
            reciprocal.iter().filter(|pair| pair.0 == focus).count()
        );
    }
}
