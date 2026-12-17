//! Replay on the measurement grid, including a JSON round trip at the midpoint.
use super::{Config, Error};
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
