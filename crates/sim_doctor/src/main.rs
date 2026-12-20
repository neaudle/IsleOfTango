//! Command line for the behavioural evaluation harness.

use sim_core::ISLAND;
use sim_doctor::scenario::spec::Spec;
use sim_doctor::{Config, Error, HungerBounds, Report, Scenario, evaluate};
use std::process::ExitCode;

const HELP: &str = "\
sim_doctor: measure a simulated world and report behavioural findings

  cargo run --release -p sim_doctor -- --seed 42 --days 7 [--minutes 600]
      [--scenario baseline]
      [--people N] [--chunk 15] [--workers 1] [--stall-minutes 360]
      [--failure-loop 4] [--reversals 3] [--against earlier.json [--timings]]
      [--resident INDEX_OR_NAME | --watch INDEX_OR_NAME [--every 60]] [--json] [--check]
      [--peak-hunger 900] [--hungry-mornings 10] [--far-hungry-mornings 15]
      [--list] [--help | -h]
  cargo run --release -p sim_doctor -- --spec crates/sim_doctor/scenarios/reach-counter-short.json [--json]

--minutes sets the simulation length in minutes and overrides --days.
--resident and --watch accept an index or a name (for example, \"Ada Cho\").
Names ignore case. An exact match wins, otherwise the first partial match is used.
--timings adds wall-clock metrics to an --against comparison.
--list prints the available scenarios and exits.
--spec runs a versioned scenario file (schema 1) twice from its own seed: a matched
control and the same world with its one condition (stock, weather or social) applied
from `from` to `until`. It reports where the two runs diverge, which event kinds
moved and the followed resident's events only one run recorded, all by event ID.
--spec takes only --json besides; the file holds the seed, people and length.
`sim_preview --scenario FILE [--scenario-control]` opens either run in Preview.
--help or -h prints this help and exits.

Measured: activity budget per activity, per-settlement needs, travel legs, social
activity, failure reasons, kernel cost, the daily routine, the bond network, the
closure rumour, memory pressure, per-resident hunger with morning episodes by
home-to-counter walk (near, middle, far) and three determinism checks.
Hunger bounds: the highest peak hunger, and the percent of mornings hungry before the
first meal, overall and for far homes. Each is reported as pass or FAIL; --check
also exits 1 when one fails.
Reported: stalled residents, repeated failure loops, plan reversals, activity
starvation and social isolation.
--against reads a --json report from an earlier build and lists the metrics that
moved, the findings that moved between inhabitants, and where the focused inhabitant's
recorded life diverged, so a kernel change is reviewed as a diff instead of a claim.
Anomalies and findings are diagnostics, not proof that the world is broken.
Scenarios: baseline, newcomer, storm, outage, isolation.
Exit code 0 is clean, 1 is findings under --check, 3 is a determinism failure or a
broken world invariant (listed under `invariants`) and
2 is a usage error.\n";

/// Runs one scenario file as a matched control and intervention.
fn run_spec(args: &[String]) -> sim_doctor::Result<ExitCode> {
    let path = value(args, "--spec", "");
    if path.is_empty() || path.starts_with('-') {
        return Err(Error("--spec needs a scenario file".into()));
    }
    if let Some(other) = args
        .iter()
        .find(|a| a.starts_with('-') && *a != "--spec" && *a != "--json")
    {
        return Err(Error(format!(
            "{other} does not combine with --spec: the scenario file sets the seed, people and length"
        )));
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| Error(format!("cannot read scenario file {path:?}: {e}")))?;
    let paired = Spec::parse(&text)?.plan()?.compare()?;
    if args.iter().any(|a| a == "--json") {
        println!(
            "{}",
            serde_json::to_string_pretty(&paired).map_err(|e| Error(e.to_string()))?
        );
    } else {
        print!("{}", paired.text());
        // The same file opens either run in Preview, where the Log, News and
        // inspector show these events in the live world.
        println!(
            "open the intervention in Preview: cargo run --release -p sim_preview -- --scenario {path}"
        );
        println!(
            "open the control in Preview:      cargo run --release -p sim_preview -- --scenario {path} --scenario-control"
        );
    }
    if paired.control.dropped_events > 0 || paired.intervention.dropped_events > 0 {
        eprintln!("sim_doctor: the paired runs lost events between reads");
        return Ok(ExitCode::from(3));
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    if has("--help") || has("-h") {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if has("--list") {
        for pack in Scenario::all() {
            println!("{:<10} {}", pack.name(), pack.summary());
        }
        return ExitCode::SUCCESS;
    }
    match run(&args) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("sim_doctor: {error}");
            ExitCode::from(2)
        }
    }
}

/// Every flag the harness understands, so a typo fails loudly instead of
/// silently running the default scenario.
const FLAGS: [&str; 21] = [
    "--spec",
    "--seed",
    "--people",
    "--days",
    "--minutes",
    "--chunk",
    "--workers",
    "--scenario",
    "--stall-minutes",
    "--failure-loop",
    "--reversals",
    "--against",
    "--timings",
    "--resident",
    "--watch",
    "--every",
    "--peak-hunger",
    "--hungry-mornings",
    "--far-hungry-mornings",
    "--json",
    "--check",
];

fn run(args: &[String]) -> sim_doctor::Result<ExitCode> {
    if let Some(unknown) = args
        .iter()
        .map(String::as_str)
        .find(|a| a.starts_with('-') && !FLAGS.contains(a))
    {
        return Err(Error(format!(
            "unknown flag {unknown}: expected one of {}",
            FLAGS.join(", ")
        )));
    }
    if args.iter().any(|a| a == "--spec") {
        return run_spec(args);
    }
    let number = |key: &str, default: u64| -> sim_doctor::Result<u64> {
        let text = value(args, key, &default.to_string());
        text.parse()
            .map_err(|_| Error(format!("{key} needs a number, not {text:?}")))
    };
    let days = number("--days", 7)?;
    // Hunger bounds: the peak as a hunger value, the two shares as whole percents.
    let share = |key: &str, default: f64| -> sim_doctor::Result<f64> {
        Ok(number(key, (default * 100.).round() as u64)? as f64 / 100.)
    };
    let d = HungerBounds::default();
    let peak = number("--peak-hunger", d.max_peak_hunger as u64)?;
    let all = share("--hungry-mornings", d.max_hungry_morning_share)?;
    let far = share("--far-hungry-mornings", d.max_far_hungry_morning_share)?;
    let resident = value(args, "--resident", "");
    let watch = value(args, "--watch", "");
    let mut config = Config {
        seed: number("--seed", 42)?,
        people: number("--people", ISLAND as u64)? as usize,
        minutes: number("--minutes", days.saturating_mul(1440))?,
        chunk: number("--chunk", 15)?,
        workers: number("--workers", 1)? as usize,
        scenario: Scenario::parse(&value(args, "--scenario", "baseline"))?,
        stall_minutes: number("--stall-minutes", 360)?,
        loop_threshold: number("--failure-loop", 4)? as usize,
        reversal_threshold: number("--reversals", 3)?,
        focus: None,
        watch_minutes: if watch.is_empty() {
            0
        } else {
            number("--every", 60)?
        },
        hunger_bounds: HungerBounds {
            max_peak_hunger: peak.min(i32::MAX as u64) as i32,
            max_hungry_morning_share: all,
            max_far_hungry_morning_share: far,
        },
        walk_cuts: None,
        fabric_bounds: Default::default(),
    };
    config.focus = match (resident.as_str(), watch.as_str()) {
        ("", "") => None,
        ("", text) | (text, "") => Some(resident_index(&config, text)?),
        _ => {
            return Err(Error(format!(
                "--resident {resident:?} and --watch {watch:?} name the same inhabitant: pick one"
            )));
        }
    };
    config.validate()?;
    if config.chunk > 1 {
        eprintln!(
            "sim_doctor: activity minutes are exact, leg minutes are sampled to {} minutes",
            config.chunk
        );
    }
    let report = evaluate(&config)?;
    if args.iter().any(|a| a == "--json") {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).map_err(|e| Error(e.to_string()))?
        );
    } else {
        print!("{}", report.text());
    }
    let against = value(args, "--against", "");
    if !against.is_empty() {
        let timings = args.iter().any(|a| a == "--timings");
        print!("{}", compare(&report, &against, timings)?);
    }
    let broken = !report.checks.replay_identical
        || !report.checks.worker_identical
        || !report.checks.resume_identical
        || report.dropped_events > 0;
    if !report.invariants.is_empty() {
        eprintln!(
            "sim_doctor: {} world invariants violated",
            report.invariants.len()
        );
        return Ok(ExitCode::from(3));
    }
    if broken {
        eprintln!("sim_doctor: determinism check failed");
        return Ok(ExitCode::from(3));
    }
    if args.iter().any(|a| a == "--check") && !report.findings.is_empty() {
        eprintln!("sim_doctor: {} findings", report.findings.len());
        return Ok(ExitCode::from(1));
    }
    if args.iter().any(|a| a == "--check") && !report.hunger.pass {
        eprintln!("sim_doctor: a hunger bound failed");
        return Ok(ExitCode::from(1));
    }
    if args.iter().any(|a| a == "--check") && !report.fabric.pass {
        eprintln!("sim_doctor: a fabric or ecology value is runaway or collapsed");
        return Ok(ExitCode::from(1));
    }
    Ok(ExitCode::SUCCESS)
}

fn resident_index(config: &Config, text: &str) -> sim_doctor::Result<usize> {
    if let Ok(index) = text.parse() {
        return Ok(index);
    }
    // Check the fixture size before building the lookup world.
    config.validate()?;
    let sim = config.scenario.build(config.seed, config.people)?;
    let index = sim_core::narrative::resident(&sim, text)
        .ok_or_else(|| Error(format!("no resident named {text:?}")))?;
    let people = &sim.state().data.people;
    let needle = text.to_lowercase();
    if people
        .iter()
        .any(|p| p.id != index && p.name.to_lowercase().contains(&needle))
    {
        eprintln!(
            "sim_doctor: {text:?} matches several residents, using {} (index {index})",
            people[index].name
        );
    }
    Ok(index)
}

/// The metric diff between this run and a saved report, biggest relative move
/// first. A kernel change should be reviewed as a list of moved metrics, not prose.
/// Wall-clock metrics are kept out of the headline list because they move on every
/// run; `--timings` lists them on their own.
fn compare(report: &Report, path: &str, timings: bool) -> sim_doctor::Result<String> {
    use std::fmt::Write;
    let text =
        std::fs::read_to_string(path).map_err(|e| Error(format!("cannot read {path}: {e}")))?;
    let earlier: Report = serde_json::from_str(&text)
        .map_err(|e| Error(format!("{path} is not a sim_doctor report: {e}")))?;
    let mut out = String::new();
    let _ = writeln!(
        out,
        "\ncompare  {path}: seed {} vs {}, {} vs {} minutes, state {}",
        earlier.seed,
        report.seed,
        earlier.minutes,
        report.minutes,
        if earlier.same_state(report) {
            "identical"
        } else {
            "DIFFERENT"
        },
    );
    let sections = [
        ("behaviour", earlier.diff(report)),
        ("timings", earlier.diff_wall(report)),
    ];
    for (label, changes) in sections {
        if label == "timings" && !timings {
            continue;
        }
        let _ = writeln!(out, "         {label}:");
        if changes.is_empty() {
            let _ = writeln!(out, "           no metric moved");
            continue;
        }
        let _ = writeln!(
            out,
            "           {:<32}{:>12}{:>12}{:>12}",
            "metric", "before", "after", "move"
        );
        for change in changes.iter().take(14) {
            let _ = writeln!(
                out,
                "           {:<32}{:>12.4}{:>12.4}{:>11.1}%",
                change.metric,
                change.before,
                change.after,
                change.relative() * 100.,
            );
        }
        if changes.len() > 14 {
            let _ = writeln!(out, "           and {} more", changes.len() - 14);
        }
    }
    let findings = earlier.diff_findings(report);
    let _ = writeln!(out, "         findings:");
    if findings.is_empty() {
        let _ = writeln!(out, "           no finding moved");
    } else {
        if earlier.findings_truncated || report.findings_truncated {
            let _ = writeln!(
                out,
                "           the finding list is capped in one run, so a move can hide"
            );
        }
        for change in findings.iter().take(14) {
            let _ = writeln!(
                out,
                "           {:<12}{:<12}{:>4} ->{:<4}{}",
                change.kind,
                match change.resident {
                    Some(resident) => format!("resident {resident}"),
                    None => "village".into(),
                },
                change.before,
                change.after,
                clip(&change.detail, 44),
            );
        }
        if findings.len() > 14 {
            let _ = writeln!(out, "           and {} more", findings.len() - 14);
        }
    }
    if let Some(life) = earlier.diff_life(report) {
        let _ = match (life.compared, life.divergence) {
            (0, _) => writeln!(
                out,
                "         life     resident {}: neither run recorded a life, so run both sides with --watch",
                life.resident,
            ),
            (_, Some(minute)) => writeln!(
                out,
                "         life     resident {}: {} of {} recorded minutes differ, first at minute {minute}",
                life.resident, life.differing, life.compared,
            ),
            (_, None) => writeln!(
                out,
                "         life     resident {}: all {} recorded minutes agree",
                life.resident, life.compared,
            ),
        };
        if life.day_before != life.day_after {
            let _ = writeln!(
                out,
                "                    day    {} -> {}",
                life.day_before, life.day_after
            );
        }
        if life.entropy_before != life.entropy_after {
            let _ = writeln!(
                out,
                "                    entropy {:>4.2} -> {:<4.2}",
                life.entropy_before, life.entropy_after
            );
        }
        for change in life.moves.iter().take(6) {
            let _ = writeln!(
                out,
                "                    {:<20}{:>8.1}%{:>8.1}%",
                change.metric,
                change.before * 100.,
                change.after * 100.,
            );
        }
    }
    Ok(out)
}

/// A detail long enough to explain a finding, short enough to keep the row one line.
fn clip(text: &str, width: usize) -> String {
    if text.len() <= width {
        return text.into();
    }
    let mut cut = width;
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}...", &text[..cut])
}

fn value(args: &[String], key: &str, default: &str) -> String {
    args.windows(2)
        .find(|pair| pair[0] == key)
        .map(|pair| pair[1].clone())
        .unwrap_or_else(|| default.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_names_every_flag() {
        let words = HELP.split([' ', '\n', '[', ']']);
        for flag in FLAGS.into_iter().chain(["--list", "--help", "-h"]) {
            assert!(words.clone().any(|word| word == flag), "HELP omits {flag}");
        }
    }

    #[test]
    fn an_unknown_flag_is_rejected_before_the_run() {
        let args = ["--scenaro".to_string(), "storm".to_string()];
        let error = run(&args).err().unwrap().to_string();
        assert!(error.contains("unknown flag --scenaro"), "{error}");
    }

    #[test]
    fn a_flag_needs_the_value_it_asks_for() {
        let args = ["--days".to_string(), "soon".to_string()];
        let error = run(&args).err().unwrap().to_string();
        assert!(error.contains("--days needs a number"), "{error}");
        let unknown = run(&["--scenario".to_string(), "monday".to_string()])
            .err()
            .unwrap()
            .to_string();
        assert!(unknown.contains("unknown scenario"), "{unknown}");
    }

    #[test]
    fn a_short_run_reports_clean_determinism() {
        let args = [
            "--minutes".to_string(),
            "600".to_string(),
            "--chunk".to_string(),
            "10".to_string(),
            "--people".to_string(),
            "20".to_string(),
        ];
        assert_eq!(run(&args).ok().unwrap(), ExitCode::SUCCESS);
    }

    #[test]
    fn resident_by_name_accepts_names_and_numbers_and_rejects_unknown_names() {
        let config = Config::new(42, 20, 600);
        let sim = config.scenario.build(config.seed, config.people).unwrap();
        let name = &sim.state().data.people[3].name;
        assert_eq!(resident_index(&config, name).unwrap(), 3);
        assert_eq!(resident_index(&config, "3").unwrap(), 3);

        let args = |flag: &str, text: &str| {
            [
                "--minutes",
                "600",
                "--chunk",
                "10",
                "--people",
                "20",
                flag,
                text,
            ]
            .map(String::from)
        };
        for flag in ["--resident", "--watch"] {
            assert_eq!(run(&args(flag, name)).unwrap(), ExitCode::SUCCESS);
            assert_eq!(run(&args(flag, "3")).unwrap(), ExitCode::SUCCESS);
            let error = run(&args(flag, "Missing Person")).unwrap_err();
            assert!(error.to_string().contains("Missing Person"));
        }
    }

    #[test]
    fn every_scenario_is_listed_and_named() {
        for pack in Scenario::all() {
            assert_eq!(Scenario::parse(pack.name()).unwrap(), pack);
        }
    }

    #[test]
    fn a_detail_is_clipped_on_a_character_boundary() {
        assert_eq!(clip("Work in room 3", 44), "Work in room 3");
        assert_eq!(clip("abdc", 10), "abdc");
        assert_eq!(clip("Work in room 38 for 360 minutes", 10), "Work in ro...");
        assert_eq!(clip("ferry f\u{a9}re", 20), "ferry f\u{a9}re");
        let cut = clip("ferry f\u{a9}re route", 10);
        assert!(cut.ends_with("..."), "{cut}");
        assert!(cut.starts_with("ferry f"), "{cut}");
        assert!(!cut.ends_with("\u{a9}..."), "a cut accent is not a detail");
    }

    #[test]
    fn a_saved_report_compares_against_a_new_run() {
        let earlier = evaluate(&Config::new(5, 20, 240)).unwrap();
        let path = std::env::temp_dir().join(format!(
            "sim_doctor_compare_{}_{}.json",
            std::process::id(),
            file!().len()
        ));
        std::fs::write(&path, serde_json::to_string(&earlier).unwrap()).unwrap();
        let args = [
            "--minutes".to_string(),
            "240".to_string(),
            "--people".to_string(),
            "20".to_string(),
            "--chunk".to_string(),
            "20".to_string(),
            "--resident".to_string(),
            "3".to_string(),
            "--against".to_string(),
            path.to_string_lossy().into_owned(),
        ];
        assert_eq!(run(&args).ok().unwrap(), ExitCode::SUCCESS);
        let missing = ["--against".to_string(), "no-such-report.json".to_string()];
        let error = run(&missing).err().unwrap().to_string();
        assert!(error.contains("cannot read"), "{error}");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn a_broken_report_is_named_not_guessed() {
        let path = std::env::temp_dir().join(format!(
            "sim_doctor_broken_{}_{}.json",
            std::process::id(),
            file!().len()
        ));
        std::fs::write(&path, "{\"seed\": 1}").unwrap();
        let args = ["--against".to_string(), path.to_string_lossy().into_owned()];
        let error = run(&args).err().unwrap().to_string();
        assert!(error.contains("not a sim_doctor report"), "{error}");
        std::fs::remove_file(&path).ok();
    }
}
