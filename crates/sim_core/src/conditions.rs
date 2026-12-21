//! Conditions derived from the weather samples: precipitation kind, snow
//! cover, frozen ground and visibility, all by elevation.
//!
//! The weather is a pure function of the clock, so snow cover and ground
//! frost are found by walking the recent past rather than by storing state.

use super::*;

/// Temperature lapse with height, degrees C per metre.
const LAPSE: f64 = 0.0065;
const SNOW_CELSIUS: f64 = -0.5;
/// Samples are taken every four hours over this many days.
const MEMORY_DAYS: u64 = 30;
/// Interval between changes to the historical snow depth.
pub const SNOW_SAMPLE_MINUTES: Minute = 240;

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

/// A sample of the air at a given elevation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirConditions {
    pub humidity_pct: f32,
    pub visibility: Visibility,
}

impl Visibility {
    pub fn metres(self) -> u32 {
        match self {
            Self::Fog => 300,
            Self::Poor => 800,
            Self::Haze => 4_000,
            Self::Clear => 20_000,
        }
    }
}

/// Sample elevations for the air column used by the island cloud layer.
pub const AIR_HEIGHTS: [f32; 7] = [0., 250., 500., 750., 1000., 1250., 1500.];

/// The height where the air column first gets humid enough to condense.
fn condensation_height(air: &[AirConditions; AIR_HEIGHTS.len()]) -> Option<f32> {
    const CLOUD_HUMIDITY: f32 = 94.;
    let mut previous = air[0].humidity_pct;
    if previous >= CLOUD_HUMIDITY {
        return Some(AIR_HEIGHTS[0]);
    }
    for (i, sample) in air.iter().enumerate().skip(1) {
        if sample.humidity_pct >= CLOUD_HUMIDITY {
            let fraction = (CLOUD_HUMIDITY - previous) / (sample.humidity_pct - previous);
            return Some(AIR_HEIGHTS[i - 1] + fraction * (AIR_HEIGHTS[i] - AIR_HEIGHTS[i - 1]));
        }
        previous = sample.humidity_pct;
    }
    None
}

/// Height of the cloud layer above the sea. Preview's forced rain supplies
/// a saturated column even if the island's weather is dry.
pub fn cloud_base(
    air: &[AirConditions; AIR_HEIGHTS.len()],
    wet: bool,
    forced_rain: bool,
) -> Option<f32> {
    let visibility = air[0].visibility.metres();
    let visibility = if wet {
        visibility.min(4_000)
    } else {
        visibility
    };
    let floor: f32 = match visibility {
        0..=300 => 200.,
        301..=800 => 280.,
        801..=4_000 => 420.,
        _ => 900.,
    };
    let condensation = if forced_rain {
        0.
    } else {
        condensation_height(air)?
    };
    Some(floor.max(condensation))
}

impl Sim {
    pub fn needle_peak_capped(&self) -> bool {
        let weather = self.weather();
        (weather.fog || weather.precip)
            && self.s.data.landmarks.iter().any(|peak| {
                peak.name == "Needle Peak"
                    && cloud_base(&self.air_column(), weather.precip, false)
                        .is_some_and(|base| f64::from(base) < peak.z)
            })
    }

    pub fn air_column(&self) -> [AirConditions; AIR_HEIGHTS.len()] {
        AIR_HEIGHTS.map(|height| self.air_at(f64::from(height)))
    }

    /// Air temperature at the given elevation in metres above sea level.
    pub fn celsius_at(&self, t: Minute, elevation_m: f64) -> f64 {
        self.weather_at(t).celsius as f64 - LAPSE * elevation_m
    }
    pub fn precip_kind(&self, t: Minute, elevation_m: f64) -> Precip {
        if !self.weather_at(t).precip {
            return Precip::None;
        }
        match self.celsius_at(t, elevation_m) {
            c if c <= SNOW_CELSIUS => Precip::Snow,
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
        let start =
            now.saturating_sub(MEMORY_DAYS * 1440) / SNOW_SAMPLE_MINUTES * SNOW_SAMPLE_MINUTES;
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
            t += SNOW_SAMPLE_MINUTES;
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
        self.air_at(0.).humidity_pct as u32
    }
    pub fn visibility(&self) -> Visibility {
        self.air_at(0.).visibility
    }
    /// Approximate sea-level visibility distance in metres.
    pub fn visibility_m(&self) -> u32 {
        self.visibility().metres()
    }

    /// Humidity and visibility at the current minute and elevation.
    pub fn air_at(&self, elevation_m: f64) -> AirConditions {
        let w = self.weather();
        let day = (600..1080).contains(&(self.s.clock.now % 1440));
        let base = 78 - (w.wind_kmh.min(60) as i32) / 4 - if day { 8 } else { 0 };
        let cooling = LAPSE * elevation_m.max(0.);
        let humidity_pct = if w.fog || w.precip {
            100.
        } else {
            // At fixed water content, cooling raises relative humidity until
            // the air saturates. Near island temperatures, saturation vapour
            // pressure changes by about seven percent per degree.
            (f64::from(base) * (0.07 * cooling).exp()).min(100.) as f32
        };
        let visibility = if w.fog {
            Visibility::Fog
        } else if w.precip && f64::from(w.celsius) - cooling <= SNOW_CELSIUS {
            Visibility::Poor
        } else if w.precip || humidity_pct >= 100. {
            Visibility::Haze
        } else {
            Visibility::Clear
        };
        AirConditions {
            humidity_pct,
            visibility,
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
    let shore = sim.air_at(0.);
    let summit = sim.air_at(1400.);
    assert!((35..=100).contains(&sim.humidity_pct()));
    assert_eq!(shore.humidity_pct, sim.humidity_pct() as f32);
    assert!(sim.visibility_m() >= 300);
    assert_eq!(shore.visibility.metres(), sim.visibility_m());
    assert!(summit.humidity_pct >= shore.humidity_pct);
    assert!(summit.visibility.metres() <= shore.visibility.metres());
}

#[test]
fn snow_survives_a_clear_cold_spell_and_thins_in_the_thaw() {
    let mut sim = Sim::new(42, 15);
    let mut snow_at = |minute| {
        sim.s.clock.now = minute;
        (sim.weather(), sim.snow_cm(600.), sim.snow_cm(0.))
    };
    let (_, before, _) = snow_at(7680);
    let (storm, first, _) = snow_at(8160);
    let (_, built, coast) = snow_at(8400);
    let (clear, held, _) = snow_at(8640);
    let (warm, thinning, _) = snow_at(9600);
    let (_, melted, _) = snow_at(10800);
    assert!(storm.precip && before < first && first < built);
    assert!(built > coast);
    assert!(!clear.precip && clear.celsius < 0 && held == built);
    assert!(!warm.precip && warm.celsius > 0 && thinning > 0.);
    assert!(thinning < held && melted == 0.);
}
