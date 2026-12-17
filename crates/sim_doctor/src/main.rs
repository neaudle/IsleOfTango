//! Command line for the behavioural evaluation harness.

use sim_core::VILLAGE;
use sim_doctor::{Config, Error, Scenario, evaluate};
use std::process::ExitCode;

const HELP: &str = "\
sim_doctor: measure a simulated world and report behavioural findings

  cargo run --release -p sim_doctor -- --seed 42 --days 7 [--scenario baseline]
      [--people 74] [--chunk 15] [--workers 1] [--stall-minutes 360]
      [--failure-loop 4] [--reversals 3] [--json] [--check] [--list]

Measured: activity budget per activity, per-settlement needs, travel legs, social
activity, failure reasons, kernel cost, and three determinism checks.
Reported: stalled residents, repeated failure loops, plan reversals, activity
starvation and social isolation.
Anomalies and findings are diagnostics, not proof that the world is broken.
Scenarios: baseline, newcomer, storm, outage, isolation.
Exit code 0 is clean, 1 is findings under --check, 3 is a determinism failure and
2 is a usage error.\n";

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
const FLAGS: [&str; 12] = [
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
    let number = |key: &str, default: u64| -> sim_doctor::Result<u64> {
        let text = value(args, key, &default.to_string());
        text.parse()
            .map_err(|_| Error(format!("{key} needs a number, not {text:?}")))
    };
    let days = number("--days", 7)?;
    let config = Config {
        seed: number("--seed", 42)?,
        people: number("--people", VILLAGE as u64)? as usize,
        minutes: number("--minutes", days.saturating_mul(1440))?,
        chunk: number("--chunk", 15)?,
        workers: number("--workers", 1)? as usize,
        scenario: Scenario::parse(&value(args, "--scenario", "baseline"))?,
        stall_minutes: number("--stall-minutes", 360)?,
        loop_threshold: number("--failure-loop", 4)? as usize,
        reversal_threshold: number("--reversals", 3)?,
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
    let broken = !report.checks.replay_identical
        || !report.checks.worker_identical
        || !report.checks.resume_identical
        || report.dropped_events > 0;
    if broken {
        eprintln!("sim_doctor: determinism check failed");
        return Ok(ExitCode::from(3));
    }
    if args.iter().any(|a| a == "--check") && !report.findings.is_empty() {
        eprintln!("sim_doctor: {} findings", report.findings.len());
        return Ok(ExitCode::from(1));
    }
    Ok(ExitCode::SUCCESS)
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
    fn every_scenario_is_listed_and_named() {
        for pack in Scenario::all() {
            assert_eq!(Scenario::parse(pack.name()).unwrap(), pack);
        }
    }
}
