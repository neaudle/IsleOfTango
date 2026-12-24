//! Tides and wind waves, derived from the clock, the moon and the wind.
//!
//! Pure queries; nothing is stored. The tide is semi-diurnal with the
//! spring/neap swing that follows the lunar cycle, and the sea state is a
//! plain function of the wind sample the weather already gives.

use super::*;

/// Principal lunar semi-diurnal period in minutes (12 h 25.2 min).
const M2_MIN: f64 = 745.2;
/// Mean half-range in metres; Aleutian tides run about 1.2 m mean range.
const HALF_RANGE_M: f64 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TideState {
    Rising,
    Falling,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeaState {
    Calm,
    Slight,
    Moderate,
    Rough,
    VeryRough,
}

impl Sim {
    /// Tide height in metres relative to mean sea level.
    pub fn tide_m(&self) -> f64 {
        self.tide_at(self.s.clock.now)
    }
    fn tide_at(&self, t: Minute) -> f64 {
        tide_height(t)
    }

    pub(crate) fn crossing_exposed_for(&self, crossing: Id, minutes: Minute) -> bool {
        self.s.data.crossings()[crossing]
            .tidal_sill
            .is_none_or(|sill| {
                let now = self.s.clock.now;
                (now..=now.saturating_add(minutes)).all(|t| self.tide_at(t) < sill - 0.1)
            })
    }
}

/// Tide height relative to mean sea level at the given simulation minute.
pub fn tide_height(t: Minute) -> f64 {
    // Spring tides at new and full moon: amplitude peaks twice a cycle.
    let age = ((t as f64 + 3.0 * 1440.0) % (29.530588 * 1440.0)) / (29.530588 * 1440.0);
    let spring = 1.0 + 0.3 * (std::f64::consts::TAU * 2.0 * age).cos();
    HALF_RANGE_M * spring * (std::f64::consts::TAU * t as f64 / M2_MIN).sin()
}
impl Sim {
    pub fn tide_state(&self) -> TideState {
        let t = self.s.clock.now;
        if self.tide_at(t + 5) >= self.tide_at(t) {
            TideState::Rising
        } else {
            TideState::Falling
        }
    }
    /// True when the water is in the lowest quarter of today's reach, so
    /// tidal flats and the lower shore are exposed.
    pub fn flats_exposed(&self) -> bool {
        self.tide_m() < -0.5 * HALF_RANGE_M
    }
    /// Significant wave height in metres from the current wind.
    pub fn wave_height_m(&self) -> f64 {
        let v = self.weather().wind_kmh as f64 / 3.6;
        // Fully developed sea scaling, softened for a short fetch.
        (0.0213 * v * v * 0.5).min(8.0)
    }
    pub fn sea_state(&self) -> SeaState {
        match self.wave_height_m() {
            h if h < 0.1 => SeaState::Calm,
            h if h < 0.5 => SeaState::Slight,
            h if h < 1.25 => SeaState::Moderate,
            h if h < 2.5 => SeaState::Rough,
            _ => SeaState::VeryRough,
        }
    }
}
