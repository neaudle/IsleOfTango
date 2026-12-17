//! Conditions derived from the weather samples: precipitation kind, snow
//! cover, frozen ground and visibility, all by elevation.
//!
//! The weather is a pure function of the clock, so snow cover and ground
//! frost are found by walking the recent past rather than by storing state.

use super::*;

/// Temperature lapse with height, degrees C per metre.
const LAPSE: f64 = 0.0065;
/// Samples are taken every four hours over this many days.
const MEMORY_DAYS: u64 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Precip {
    None,
    Rain,
    Sleet,
    Snow,
    Hail,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    Clear,
    Haze,
    Poor,
    Fog,
}

impl Sim {
    /// Air temperature at the given elevation in metres above sea level.
    pub fn celsius_at(&self, t: Minute, elevation_m: f64) -> f64 {
        self.weather_at(t).celsius as f64 - LAPSE * elevation_m
    }
    pub fn precip_kind(&self, t: Minute, elevation_m: f64) -> Precip {
        if !self.weather_at(t).precip {
            return Precip::None;
        }
        match self.celsius_at(t, elevation_m) {
            c if c <= -0.5 => Precip::Snow,
            c if c <= 2.0 => Precip::Sleet,
            // Hail needs warm-air updraughts: rare, short-lived summer cells.
            c if c >= 12.0 && draw(self.s.seed, 8805, t / 60) % 25 == 0 => Precip::Hail,
            _ => Precip::Rain,
        }
    }
    /// Snow depth in centimetres at the current minute.
    pub fn snow_cm(&self, elevation_m: f64) -> f64 {
        let now = self.s.clock.now;
        let mut depth = 0.0f64;
        let start = now.saturating_sub(MEMORY_DAYS * 1440) / 240 * 240;
        let mut t = start;
        while t <= now {
            let c = self.celsius_at(t, elevation_m);
            if self.precip_kind(t, elevation_m) == Precip::Snow {
                depth += 1.5;
            } else if c > 0.0 {
                // Degree-hour melt, four-hour step.
                depth -= 0.25 * c;
            }
            depth = depth.max(0.0);
            t += 240;
        }
        depth
    }
    /// Ground is frozen when the last three days averaged below freezing.
    pub fn ground_frozen(&self, elevation_m: f64) -> bool {
        let now = self.s.clock.now;
        let (mut sum, mut n) = (0.0, 0);
        let mut t = now.saturating_sub(3 * 1440);
        while t <= now {
            sum += self.celsius_at(t, elevation_m);
            n += 1;
            t += 240;
        }
        sum / (n as f64) < 0.0
    }
    /// Relative humidity in percent: saturated in fog and rain, drier by day.
    pub fn humidity_pct(&self) -> u32 {
        let w = self.weather();
        if w.fog || w.precip {
            return 100;
        }
        let day = (600..1080).contains(&(self.s.clock.now % 1440));
        let base = 78 - (w.wind_kmh.min(60) as i32) / 4;
        (base - if day { 8 } else { 0 }).clamp(35, 99) as u32
    }
    pub fn visibility(&self) -> Visibility {
        let w = self.weather();
        if w.fog {
            Visibility::Fog
        } else if w.precip && self.precip_kind(self.s.clock.now, 0.0) == Precip::Snow {
            Visibility::Poor
        } else if w.precip {
            Visibility::Haze
        } else {
            Visibility::Clear
        }
    }
    /// Approximate visibility distance in metres.
    pub fn visibility_m(&self) -> u32 {
        match self.visibility() {
            Visibility::Fog => 300,
            Visibility::Poor => 800,
            Visibility::Haze => 4_000,
            Visibility::Clear => 20_000,
        }
    }
}

#[test]
fn high_ground_snows_and_the_shore_does_not() {
    let mut sim = Sim::new(42, 15);
    let (mut high, mut low) = (0.0f64, 0.0f64);
    for d in (0..90).map(|d| d * 1440 + 720) {
        sim.advance(d);
        high = high.max(sim.snow_cm(1400.0));
        low = low.max(sim.snow_cm(0.0));
    }
    assert!(high > 0.0, "no snow on the heights");
    assert!(low <= high);
}

#[test]
fn precip_kind_follows_temperature() {
    let sim = Sim::new(42, 15);
    let wet = (0..20_000u64)
        .map(|i| i * 60)
        .find(|&t| sim.weather_at(t).precip)
        .expect("some rain falls");
    assert_ne!(sim.precip_kind(wet, 0.0), Precip::None);
    assert_eq!(sim.precip_kind(wet, 5000.0), Precip::Snow);
    let dry = (0..20_000u64)
        .map(|i| i * 60)
        .find(|&t| !sim.weather_at(t).precip)
        .unwrap();
    assert_eq!(sim.precip_kind(dry, 0.0), Precip::None);
}

#[test]
fn frost_and_air_are_sane() {
    let sim = Sim::new(42, 15);
    assert!(sim.ground_frozen(5000.0));
    assert!((35..=100).contains(&sim.humidity_pct()));
    assert!(sim.visibility_m() >= 300);
}
