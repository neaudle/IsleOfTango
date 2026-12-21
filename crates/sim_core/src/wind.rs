//! Wind direction, terrain sheltering and exposure.
//!
//! The regional wind speed comes from the weather sample. Locally it is
//! reduced behind high ground (looking upwind along the terrain) and raised
//! on exposed ridges. Pure queries; nothing is stored.

use super::*;

/// How far upwind the terrain is inspected, metres.
const REACH_M: f64 = 1500.0;

impl Sim {
    /// Direction the wind blows FROM, degrees clockwise from north, 0..360.
    /// Veers slowly through the day and swings with the weather systems.
    pub fn wind_from_deg(&self) -> f64 {
        self.wind_from_deg_at(self.s.clock.now)
    }
    /// The same bearing at any minute; pure in the seed and the clock.
    pub fn wind_from_deg_at(&self, t: Minute) -> f64 {
        let base = (draw(self.s.seed, 8820, t / 1440) % 360) as f64;
        let veer = (draw(self.s.seed, 8821, t / 360) % 61) as f64 - 30.0;
        (base + veer).rem_euclid(360.0)
    }
    /// Multiplier on regional wind at a map position: below 1 in the lee of
    /// high ground, above 1 on a summit that stands clear of its surroundings.
    pub fn wind_exposure(&self, x: f64, y: f64) -> f64 {
        self.wind_exposure_from(x, y, self.wind_from_deg())
    }
    /// Exposure to a wind blowing from this bearing, whatever blows now.
    pub fn wind_exposure_from(&self, x: f64, y: f64, from_deg: f64) -> f64 {
        let from = from_deg.to_radians();
        // Map y runs south; wind "from" bearings run clockwise from north.
        let (dx, dy) = (from.sin(), -from.cos());
        let here = crate::geography::relief(self.s.seed, x, y);
        let mut worst = 0.0f64;
        let mut best = 0.0f64;
        for k in 1..=6 {
            let d = REACH_M * k as f64 / 6.0;
            let up = crate::geography::relief(self.s.seed, x + dx * d, y + dy * d);
            // Rise per unit distance shelters; a drop upwind exposes.
            worst = worst.max((up - here) / d);
            best = best.max((here - up) / d);
        }
        let shelter = (worst * 6.0).clamp(0.0, 0.6);
        let summit = (best * 2.0).clamp(0.0, 0.35);
        1.0 - shelter + summit
    }
    /// Local wind speed in km/h at a map position.
    pub fn wind_at(&self, x: f64, y: f64) -> f64 {
        self.weather().wind_kmh as f64 * self.wind_exposure(x, y)
    }
}

#[test]
fn wind_direction_is_a_bearing() {
    let mut sim = Sim::new(42, 15);
    for d in 0..10u64 {
        sim.s.clock.now = d * 500;
        let w = sim.wind_from_deg();
        assert!((0.0..360.0).contains(&w), "{w}");
    }
}

#[test]
fn terrain_shelters_and_exposes() {
    let mut sim = Sim::new(42, 15);
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for d in 0..60u64 {
        sim.s.clock.now = d * 700;
        for &(x, y) in &[
            (9500.0, -2200.0),
            (580.0, 500.0),
            (13600.0, -900.0),
            (4900.0, -3200.0),
        ] {
            let e = sim.wind_exposure(x, y);
            lo = lo.min(e);
            hi = hi.max(e);
            assert!((0.4..=1.35).contains(&e), "{e}");
        }
    }
    assert!(hi - lo > 0.1, "terrain made no difference: {lo}..{hi}");
}
