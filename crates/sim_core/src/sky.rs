//! Sun and moon: seasonal daylight, twilight and lunar phase.
//!
//! Pure functions of the clock and the island's latitude. Nothing here is
//! stored, so saves and replays are unaffected.

use super::*;

/// Mean synodic month in minutes (29.530588 days).
const SYNODIC_MIN: f64 = 29.530588 * 1440.0;
/// Phase offset so that day 0 of the calendar sits a few days after new moon.
const MOON_EPOCH_MIN: f64 = 3.0 * 1440.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoonPhase {
    New,
    WaxingCrescent,
    FirstQuarter,
    WaxingGibbous,
    Full,
    WaningGibbous,
    LastQuarter,
    WaningCrescent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Night,
    Twilight,
    Day,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Daylight {
    /// Minute of day the sun rises, or None under polar night / midnight sun.
    pub sunrise: Option<u32>,
    pub sunset: Option<u32>,
    /// Hours of direct sun, 0.0 to 24.0.
    pub hours: f64,
}

/// Solar declination in degrees for a day of the 365-day year (day 0 = 1 Jan).
fn declination(day: u64) -> f64 {
    // Summer solstice falls on day 172.
    23.44 * (std::f64::consts::TAU * (day as f64 - 81.0) / 365.0).sin()
}

/// Local hour angle (degrees) at which the sun centre sits `alt` degrees
/// above the horizon, or None when it never gets that low/high that day.
fn hour_angle(lat: f64, day: u64, alt: f64) -> Option<f64> {
    let (l, d, a) = (
        lat.to_radians(),
        declination(day).to_radians(),
        alt.to_radians(),
    );
    let c = (a.sin() - l.sin() * d.sin()) / (l.cos() * d.cos());
    (-1.0..=1.0).contains(&c).then(|| c.acos().to_degrees())
}

impl Sim {
    fn sky_day(&self) -> u64 {
        self.s.clock.now / 1440 % 365
    }
    /// Sunrise, sunset and day length for the current day.
    pub fn daylight(&self) -> Daylight {
        let day = self.sky_day();
        let lat = self.s.data.latitude;
        match hour_angle(lat, day, -0.833) {
            Some(h) => {
                let half = h / 15.0 * 60.0;
                Daylight {
                    sunrise: Some((720.0 - half).round() as u32),
                    sunset: Some((720.0 + half).round() as u32),
                    hours: 2.0 * h / 15.0,
                }
            }
            None => Daylight {
                sunrise: None,
                sunset: None,
                // Sun never sets when the horizon cosine is below -1.
                hours: if declination(day) * lat.signum() > 0.0 {
                    24.0
                } else {
                    0.0
                },
            },
        }
    }
    /// Sun elevation in degrees at the current minute (solar noon at 12:00).
    pub fn sun_altitude(&self) -> f64 {
        let (l, d) = (
            self.s.data.latitude.to_radians(),
            declination(self.sky_day()).to_radians(),
        );
        let h = ((self.s.clock.now % 1440) as f64 - 720.0) / 4.0;
        (l.sin() * d.sin() + l.cos() * d.cos() * h.to_radians().cos())
            .asin()
            .to_degrees()
    }
    /// Day above the horizon, twilight down to -12 degrees (nautical), else night.
    pub fn light(&self) -> Light {
        match self.sun_altitude() {
            a if a > -0.833 => Light::Day,
            a if a > -12.0 => Light::Twilight,
            _ => Light::Night,
        }
    }
    /// Fraction of the lunar cycle elapsed, 0.0 = new moon.
    pub fn moon_age(&self) -> f64 {
        ((self.s.clock.now as f64 + MOON_EPOCH_MIN) % SYNODIC_MIN) / SYNODIC_MIN
    }
    pub fn moon_phase(&self) -> MoonPhase {
        use MoonPhase::*;
        [
            New,
            WaxingCrescent,
            FirstQuarter,
            WaxingGibbous,
            Full,
            WaningGibbous,
            LastQuarter,
            WaningCrescent,
        ][((self.moon_age() * 8.0 + 0.5) as usize) % 8]
    }
    /// Illuminated fraction of the lunar disc, 0.0 to 1.0.
    pub fn moon_illumination(&self) -> f64 {
        (1.0 - (std::f64::consts::TAU * self.moon_age()).cos()) / 2.0
    }
}

#[test]
fn daylight_follows_the_seasons() {
    let mut sim = Sim::new(42, 15);
    let winter = sim.daylight();
    sim.advance(172 * 1440);
    let summer = sim.daylight();
    assert!(winter.hours < 9.0, "{winter:?}");
    assert!(summer.hours > 15.5, "{summer:?}");
    assert!(summer.sunrise.unwrap() < winter.sunrise.unwrap());
    assert!(summer.sunset.unwrap() > winter.sunset.unwrap());
}

#[test]
fn light_tracks_the_hour() {
    let mut sim = Sim::new(42, 15);
    sim.advance(172 * 1440 + 720);
    assert_eq!(sim.light(), Light::Day);
    assert!(sim.sun_altitude() > 40.0);
    sim.advance(173 * 1440);
    assert_ne!(sim.light(), Light::Day);
}

#[test]
fn moon_cycles_through_its_phases() {
    let mut sim = Sim::new(42, 15);
    let mut seen = BTreeSet::new();
    for _ in 0..30 {
        seen.insert(format!("{:?}", sim.moon_phase()));
        let t = sim.s.clock.now + 1440;
        sim.advance(t);
    }
    assert_eq!(seen.len(), 8, "{seen:?}");
    let lit = sim.moon_illumination();
    assert!((0.0..=1.0).contains(&lit));
}
