//! Seeded regional weather and indoor temperature lookup.

use super::*;

impl Sim {
    pub fn weather(&self) -> Weather {
        self.weather_at(self.s.clock.now)
    }
    /// Weather at a given minute, determined by the world seed and climate.
    pub fn weather_at(&self, now: Minute) -> Weather {
        let day_of_year = (now / 1440 % 365) as i32;
        let days_from_winter = 182 - (day_of_year - 182).abs();
        let c = &self.s.data.climate;
        let seasonal_c = c.winter_c + (c.summer_c - c.winter_c) * days_from_winter / 182;
        let wind = draw(self.s.seed, 8801, now / 180);
        let temperature_draw = draw(self.s.seed, 8802, now / 360);
        Weather {
            celsius: seasonal_c + (temperature_draw % 5) as i32 - 2
                + if (600..1080).contains(&(now % 1440)) {
                    1
                } else {
                    -1
                },
            wind_kmh: c.wind_min + wind % (1 + c.wind_max - c.wind_min),
            fog: draw(self.s.seed, 8803, now / 180) % 5 == 0,
            // Rain stays fixed for four hours, while wind and fog update every three.
            precip: draw(self.s.seed, 8804, now / 240) % 100 < 34,
        }
    }
    pub fn temperature(&self, j: Id) -> i32 {
        let r = &self.s.data.rooms[j];
        if r.outdoor {
            self.weather().celsius
        } else {
            r.temperature
        }
    }
}
#[test]
fn temperate_seasons() {
    let mut sim = Sim::new(42, 15);
    let winter = sim.weather().celsius;
    let inside = sim.temperature(1);
    sim.advance(182 * 1440);
    assert!(sim.weather().celsius > winter);
    assert_eq!(sim.temperature(1), inside);
    assert_eq!(sim.temperature(3), sim.weather().celsius);
}
