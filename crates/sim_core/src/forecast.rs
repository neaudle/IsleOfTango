//! Weather forecasts with uncertainty.
//!
//! A forecast looks at the real future weather but blurs it: the further
//! ahead it reaches, the more it falls back on climatology and the more
//! seeded error it carries. Nothing is stored, and the true future is never
//! exposed beyond what a forecaster could plausibly say.

use super::*;

/// Climatological chance of a wet hour (matches the weather model).
const CLIMATE_WET_PCT: f64 = 34.0;
/// Horizon at which a forecast carries no skill beyond climatology.
const SKILL_LIMIT_MIN: f64 = 4.0 * 1440.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Forecast {
    pub horizon: Minute,
    /// Chance of rain or snow during the window, percent.
    pub precip_chance_pct: u32,
    /// Expected temperature range over the window, degrees C.
    pub celsius_low: i32,
    pub celsius_high: i32,
    /// Expected peak wind, km/h.
    pub wind_peak_kmh: u64,
    /// Chance of fog during the window, percent.
    pub fog_chance_pct: u32,
    /// 0 to 100: how much to trust it. Falls as the horizon grows.
    pub confidence_pct: u32,
}

impl Sim {
    /// Forecast for the window from now to `horizon` minutes ahead.
    pub fn forecast(&self, horizon: Minute) -> Forecast {
        let now = self.s.clock.now;
        let horizon = horizon.clamp(60, 7 * 1440);
        let skill = (1.0 - horizon as f64 / SKILL_LIMIT_MIN).clamp(0.0, 1.0);
        let (mut wet, mut fog, mut n) = (0u32, 0u32, 0u32);
        let (mut lo, mut hi, mut gust) = (i32::MAX, i32::MIN, 0u64);
        let mut t = now;
        while t < now + horizon {
            let w = self.weather_at(t);
            wet += w.precip as u32;
            fog += w.fog as u32;
            lo = lo.min(w.celsius);
            hi = hi.max(w.celsius);
            gust = gust.max(w.wind_kmh);
            n += 1;
            t += 60;
        }
        let pct = |k: u32, clim: f64| {
            let truth = k as f64 * 100.0 / n as f64;
            let noise = (draw(self.s.seed, 8810, now / 360 + horizon) % 41) as f64 - 20.0;
            (skill * truth + (1.0 - skill) * clim + noise * (1.0 - skill)).clamp(0.0, 100.0) as u32
        };
        let err = ((draw(self.s.seed, 8811, now / 360 + horizon) % 5) as i32 - 2)
            * (1.0 - skill).round() as i32;
        Forecast {
            horizon,
            precip_chance_pct: pct(wet, CLIMATE_WET_PCT),
            celsius_low: lo + err,
            celsius_high: hi + err,
            wind_peak_kmh: gust,
            fog_chance_pct: pct(fog, 20.0),
            confidence_pct: (skill * 100.0) as u32,
        }
    }
}

#[test]
fn near_forecasts_are_sharper_than_far_ones() {
    let sim = Sim::new(42, 15);
    let near = sim.forecast(180);
    let far = sim.forecast(6 * 1440);
    assert!(near.confidence_pct > far.confidence_pct);
    assert_eq!(far.confidence_pct, 0);
    assert!(near.celsius_low <= near.celsius_high);
}

#[test]
fn near_forecast_matches_the_coming_weather() {
    let mut sim = Sim::new(42, 15);
    let (mut right, mut total) = (0, 0);
    for d in 0..40u64 {
        sim.advance(d * 360);
        let f = sim.forecast(120);
        let wet = (0..2).any(|h| sim.weather_at(sim.s.clock.now + h * 60).precip);
        // A 120-minute forecast is sharp enough that wet windows score high.
        if wet == (f.precip_chance_pct >= 50) {
            right += 1;
        }
        total += 1;
    }
    assert!(right * 100 / total >= 75, "{right}/{total}");
}
