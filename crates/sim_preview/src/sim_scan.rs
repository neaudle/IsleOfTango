//! Shared sim scans for Preview tests.
//!
//! Who mislays a tool, which carrier takes an order and the minute a ferry
//! leaves all move with every population or schedule change. Tests find their
//! subject by what happens to it instead of pinning a resident or a minute:
//! advance the sim until a probe sees the subject, and fail with a plain
//! sentence naming what never happened if the deadline passes first.

use sim_core::Sim;

/// Advance `sim` in `step`-minute strides until `probe` returns a value.
///
/// The probe runs first at the current minute, then after each stride. The
/// last minute probed is the first at or past `deadline`; if the probe still
/// finds nothing there, the scan panics with `missing` and that minute.
pub fn until<T>(
    sim: &mut Sim,
    deadline: u64,
    step: u64,
    missing: impl std::fmt::Display,
    probe: impl FnMut(&Sim) -> Option<T>,
) -> T {
    try_until(sim, deadline, step, probe)
        .unwrap_or_else(|| panic!("{missing} (scanned to minute {})", sim.state().clock.now))
}

/// Scan a candidate that may fail before the caller tries another setup.
pub fn try_until<T>(
    sim: &mut Sim,
    deadline: u64,
    step: u64,
    mut probe: impl FnMut(&Sim) -> Option<T>,
) -> Option<T> {
    assert!(step > 0, "a scan must move forward");
    loop {
        if let Some(found) = probe(sim) {
            return Some(found);
        }
        let now = sim.state().clock.now;
        if now >= deadline {
            return None;
        }
        sim.advance(now + step);
    }
}

/// Advance one minute at a time until `done` holds. See [`until`].
pub fn until_minute(
    sim: &mut Sim,
    deadline: u64,
    missing: impl std::fmt::Display,
    mut done: impl FnMut(&Sim) -> bool,
) {
    until(sim, deadline, 1, missing, |sim| done(sim).then_some(()))
}
