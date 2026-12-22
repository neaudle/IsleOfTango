//! Seeded regional weather and indoor temperature lookup.

use super::*;

impl Sim {
    pub fn weather(&self) -> Weather {
        self.weather_at(self.s.clock.now)
    }
    /// The weather at any minute; a pure function of the seed and the clock.
    pub fn weather_at(&self, now: Minute) -> Weather {
        let day = (now / 1440 % 365) as i32;
        let warm = 182 - (day - 182).abs();
        let c = &self.s.data.climate;
        let base = c.winter_c + (c.summer_c - c.winter_c) * warm / 182;
        let wind = draw(self.s.seed, 8801, now / 180);
        let wave = draw(self.s.seed, 8802, now / 360);
        let spell = storms::spell_at(self.s.seed, now);
        let (gale, chill) = match spell {
            Some(s) if s.kind == storms::SpellKind::Gale => (s.severity, 0),
            Some(s) => (0, s.severity),
            None => (0, 0),
        };
        Weather {
            celsius: base - 4 * chill - gale + (wave % 5) as i32 - 2
                + if (600..1080).contains(&(now % 1440)) {
                    1
                } else {
                    -1
                },
            wind_kmh: c.wind_min + wind % (1 + c.wind_max - c.wind_min) + 22 * gale as u64,
            fog: draw(self.s.seed, 8803, now / 180) % 5 == 0,
            // The wet hours come round with the weather systems, which turn a
            // good deal slower than the wind does: a wet day is not a wet
            // minute, and the island's people can plan around the rain.
            precip: draw(self.s.seed, 8804, now / 240) % 100 < 34 || gale > 0,
        }
    }
    /// A severe cold snap with snow still falling at the resident's home.
    pub(crate) fn snowed_in(&self, i: Id) -> bool {
        let p = &self.s.data.people[i];
        let now = self.s.clock.now;
        p.machine.is_none()
            && storms::spell_at(self.s.seed, now).is_some_and(|spell| {
                spell.kind == storms::SpellKind::ColdSnap && spell.severity >= 2
            })
            && self.precip_kind(now, self.s.data.rooms[p.home].z) == Precip::Snow
    }

    pub(crate) fn postpone_snow_errand(&self, i: Id, room: Id) -> bool {
        room != self.s.data.people[i].home && self.snowed_in(i)
    }

    pub fn temperature(&self, j: Id) -> i32 {
        let r = &self.s.data.rooms[j];
        if r.outdoor {
            self.weather().celsius
        } else {
            // A Reach home without its heater drifts towards the weather.
            self.chilled_home_temperature(j, r.temperature)
        }
    }
}
#[test]
fn temperate_seasons() {
    let mut sim = Sim::new(42, 15);
    let winter = sim.weather().celsius;
    let inside = sim.temperature(1);
    sim.s.clock.now = 182 * 1440;
    assert!(sim.weather().celsius > winter);
    assert_eq!(sim.temperature(1), inside);
    assert_eq!(sim.temperature(3), sim.weather().celsius);
}
