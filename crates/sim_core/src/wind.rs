//! Wind direction, terrain sheltering and exposure.
//!
//! The regional wind speed comes from the weather sample. Locally it is
//! reduced behind high ground (looking upwind along the terrain) and raised
//! on exposed ridges. Pure queries; nothing is stored.

use super::*;

/// How far upwind the terrain is inspected, metres.
const REACH_M: f64 = 1500.0;

impl Sim {
    /// The same bearing at any minute; pure in the seed and the clock.
    pub fn wind_from_deg_at(&self, t: Minute) -> f64 {
        let base = (draw(self.s.seed, 8820, t / 1440) % 360) as f64;
        let veer = (draw(self.s.seed, 8821, t / 360) % 61) as f64 - 30.0;
        (base + veer).rem_euclid(360.0)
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
}
