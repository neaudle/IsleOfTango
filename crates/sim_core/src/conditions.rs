//! Conditions derived from the weather samples: precipitation kind, snow
//! cover, frozen ground and visibility, all by elevation.
//!
//! The weather is a pure function of the clock, so snow cover and ground
//! frost are found by walking the recent past rather than by storing state.

use super::*;

/// Temperature lapse with height, degrees C per metre.
const LAPSE: f64 = 0.0065;
/// Wet snow falls, and lies, a little above freezing.
const SNOW_CELSIUS: f64 = 1.0;
/// The most that lies anywhere: about three feet and a bit.
pub const SNOW_DEEPEST_CM: f64 = 100.0;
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
    pub(crate) fn celsius_at(&self, t: Minute, elevation_m: f64) -> f64 {
        self.weather_at(t).celsius as f64 - LAPSE * elevation_m
    }
    pub fn precip_kind(&self, t: Minute, elevation_m: f64) -> Precip {
        if !self.weather_at(t).precip {
            return Precip::None;
        }
        match self.celsius_at(t, elevation_m) {
            c if c <= SNOW_CELSIUS => Precip::Snow,
            c if c <= 2.5 => Precip::Sleet,
            // Hail needs warm-air updraughts: rare, short-lived summer cells.
            c if c >= 12.0 && draw(self.s.seed, 8805, t / 60) % 25 == 0 => Precip::Hail,
            _ => Precip::Rain,
        }
    }
    /// Snow depth in centimetres at the current minute.
    pub fn snow_cm(&self, elevation_m: f64) -> f64 {
        self.snow_cm_at(self.s.clock.now, elevation_m)
    }
    /// Snow lying at a given minute and elevation. An ordinary winter shower
    /// leaves a centimetre or two; a cold snap is a snowstorm, and the worst
    /// of them leaves three feet in the streets. It thaws by degree-hours, so
    /// a big fall is still about a week later.
    pub fn snow_cm_at(&self, now: Minute, elevation_m: f64) -> f64 {
        self.snow_walk(now, elevation_m, |_, _| {})
    }
    /// Walk the last month of weather to the depth lying at `now`, telling
    /// `fell` each sample that added snow and how many centimetres.
    pub(crate) fn snow_walk(
        &self,
        now: Minute,
        elevation_m: f64,
        mut fell: impl FnMut(Minute, f64),
    ) -> f64 {
        let mut depth = 0.0f64;
        let start =
            now.saturating_sub(MEMORY_DAYS * 1440) / SNOW_SAMPLE_MINUTES * SNOW_SAMPLE_MINUTES;
        let mut t = start;
        while t <= now {
            let c = self.celsius_at(t, elevation_m);
            if self.precip_kind(t, elevation_m) == Precip::Snow {
                let add = match storms::spell_at(self.s.seed, t) {
                    Some(s) if s.kind == storms::SpellKind::ColdSnap => {
                        [3.0, 6.5, 10.0][(s.severity.clamp(1, 3) - 1) as usize]
                    }
                    _ => 1.5,
                };
                depth += add;
                fell(t, add);
            } else if c > 0.0 {
                // Degree-hour melt, four-hour step; deep snow has settled
                // and goes more slowly than a dusting.
                depth -= if depth > 20.0 { 0.17 } else { 0.25 } * c;
            }
            depth = depth.clamp(0.0, SNOW_DEEPEST_CM);
            t += SNOW_SAMPLE_MINUTES;
        }
        depth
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
    fn air_at(&self, elevation_m: f64) -> AirConditions {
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
