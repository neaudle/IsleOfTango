//! Replay on the measurement grid, including a JSON round trip at the midpoint.
use super::{Checks, Config, Error};
use sim_core::Sim;

/// A content-free hash of the whole simulation state, so a run can be compared
/// without saving a snapshot. Use byte comparisons when exact equality is required.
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

pub(super) fn with_workers<T: Send>(
    workers: usize,
    run: impl FnOnce() -> Result<T, Error> + Send,
) -> Result<T, Error> {
    if !(1..=64).contains(&workers) {
        return Err(Error("worker count must be between 1 and 64".into()));
    }
    if workers == 1 {
        return run();
    }
    rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .map_err(|e| Error(e.to_string()))?
        .install(run)
}

fn advance_to(sim: &mut Sim, end: u64, chunk: u64, workers: usize) {
    sim.parallel = workers > 1;
    while sim.state().clock.now < end {
        sim.advance(sim.state().clock.now.saturating_add(chunk).min(end));
    }
}

pub fn fingerprint(cfg: &Config, workers: usize) -> Result<String, Error> {
    cfg.validate()?;
    with_workers(workers, || {
        let mut sim = cfg.scenario.build(cfg.seed, cfg.people)?;
        advance_to(&mut sim, cfg.minutes, cfg.chunk, workers);
        state_hash(&sim)
    })
}

pub fn resume_fingerprint(cfg: &Config) -> Result<String, Error> {
    cfg.validate()?;
    with_workers(cfg.workers, || {
        let mut sim = cfg.scenario.build(cfg.seed, cfg.people)?;
        let split = cfg.minutes / 2 / cfg.chunk * cfg.chunk;
        advance_to(&mut sim, split, cfg.chunk, cfg.workers);
        let text = serde_json::to_string(&sim.save_view()).map_err(|e| Error(e.to_string()))?;
        let (state, agents) =
            serde_json::from_str::<(sim_core::State, Vec<sim_core::Agent>)>(&text)
                .map_err(|e| Error(e.to_string()))?;

        let mut sim = Sim::restore(state, agents).map_err(Error)?;
        advance_to(&mut sim, cfg.minutes, cfg.chunk, cfg.workers);
        state_hash(&sim)
    })
}

/// Runs the three replay fingerprints (one worker, four workers, and a JSON round
/// trip at the midpoint) concurrently and compares them with the measured run's
/// `state_hash`. Each run builds its own `Sim`, so they share nothing. Errors are
/// reported in a fixed order (single, four-worker, resume) whatever finishes first.
pub(super) fn replay_checks(cfg: &Config, state_hash: &str) -> Result<Checks, Error> {
    let (single, (four, resume)) = rayon::join(
        || fingerprint(cfg, 1),
        || rayon::join(|| fingerprint(cfg, 4), || resume_fingerprint(cfg)),
    );
    let single = single?;
    let four = four?;
    let resume = resume?;
    Ok(Checks {
        replay_identical: single == state_hash,
        worker_identical: four == single,
        resume_identical: resume == state_hash,
    })
}

#[test]
fn replay_checks_agree_with_evaluate_and_reject_invalid_config() {
    let cfg = Config::new(42, sim_core::VILLAGE, 1440);
    let report = super::evaluate(&cfg).unwrap();
    let checks = replay_checks(&cfg, &report.state_hash).unwrap();
    assert!(checks.replay_identical, "single-worker replay diverged");
    assert!(checks.worker_identical, "four-worker replay diverged");
    assert!(checks.resume_identical, "midpoint resume diverged");
    assert_eq!(report.checks, checks);
    let bad = Config {
        chunk: 0,
        ..cfg.clone()
    };
    assert!(replay_checks(&bad, &report.state_hash).is_err());
}

#[test]
fn parallel_replay_uses_the_requested_pool() {
    for workers in [2, 4] {
        assert_eq!(
            with_workers(workers, || Ok(rayon::current_num_threads())).unwrap(),
            workers
        );
    }
    let cfg = Config {
        chunk: 0,
        ..Config::default()
    };
    assert!(fingerprint(&cfg, 1).is_err());
    assert!(resume_fingerprint(&cfg).is_err());
}

/// Runs one case with 1, 2, 4 and 8 workers and requires every parallel hash to
/// match the sequential one. The worker counts are independent runs, so they are
/// fingerprinted in parallel on rayon; the assertions stay per worker count.
#[cfg(test)]
fn assert_worker_parity(case: &str, cfg: &Config) {
    use rayon::prelude::*;
    let hashes: Vec<(usize, Result<String, Error>)> = vec![1usize, 2, 4, 8]
        .into_par_iter()
        .map(|workers| (workers, fingerprint(cfg, workers)))
        .collect();
    let mut sequential = String::new();
    for (workers, hash) in hashes {
        let hash = match hash {
            Ok(hash) => hash,
            Err(e) => panic!("{case}: {workers} worker(s) failed: {}", e.0),
        };
        if workers == 1 {
            sequential = hash;
        } else if hash != sequential {
            panic!("{case}: {workers} workers gave {hash}, 1 worker gave {sequential}");
        }
    }
}

#[test]
fn worker_parity_village_over_two_days() {
    assert_worker_parity(
        "VILLAGE over two days",
        &Config::new(42, sim_core::VILLAGE, 2 * 1440),
    );
}

#[test]
fn worker_parity_large_roster() {
    // Config::validate accepts 500 residents; a roster this size fills the
    // per-minute batches, so the parallel scoring path really runs.
    assert_worker_parity("500 residents over 720 minutes", &Config::new(42, 500, 720));
}
