// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The weather over the island. It is a pure function of the seed, the
//! island clock and a spot on the map. Banks of cloud drift in from the
//! south-west; the thick of a bank rains, the ground under it stays wet for
//! a while after, high ground stands in the cloud, and on a still morning
//! fog lies on the water.
//!
//! Every couple of days there is a gale. It is as much a function of the seed and
//! the clock as the rest, so it can be seen coming: there is a mast by the depot
//! with a lantern run up it (`signal`), and it is on the almanac. What a gale does to
//! a rover and what the sea leaves behind it are in `wrack.rs`.

use crate::game::DAY;
use crate::noise::{fbm, mix, noise, rand01, smoothstep};
use glam::Vec2;

/// How fast a bank of cloud crosses the map, metres per island second,
/// towards the north-east.
pub const DRIFT: Vec2 = Vec2::new(0.62, -0.26);
/// How long wet ground takes to dry, island minutes.
const DRYING: f32 = 100.0;
/// Rain heavier than this sends people in.
pub const SHELTER: f32 = 0.3;

const HOUR: f64 = 3600.0;
/// There is one gale to every so many days, somewhere in them.
const SPELL: f64 = 1.5 * DAY;
/// The first is on the first evening anybody plays, from half past five.
const FIRST: i64 = 2;
const FIRST_FROM: f64 = 3.0 * DAY + 17.5 * HOUR;
/// How long one takes to get up, and to go down again.
const RISES: f64 = 2.0 * HOUR;
/// The wind at the height of it, m/s, before the gusts.
const BLOWS: f32 = 19.0;
/// How long before the wind gets up the lantern goes up the mast, and how long that takes.
const WARNS: f64 = 5.0 * HOUR;
const HOISTS: f64 = 600.0;
/// More of a gale than this and nobody stays out in it.
pub const BATTENS: f32 = 0.3;

/// One gale, by the island clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gale {
    /// They are counted, so that what each leaves behind is only left once.
    pub n: i64,
    /// When the wind starts to get up, and when it has gone down.
    pub from: f64,
    pub to: f64,
}

impl Gale {
    /// How hard it blows, 0..1.
    pub fn at(&self, clock: f64) -> f32 {
        let part = |t: f64| smoothstep(0.0, 1.0, (t / RISES) as f32);
        part(clock - self.from) * part(self.to - clock)
    }
}

/// What the air is doing at one spot.
#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Sky {
    /// How much of the sky is cloud, 0 clear .. 1 a solid lid.
    pub cover: f32,
    /// 0 dry .. 1 a downpour.
    pub rain: f32,
    /// 0 clear .. 1 the far side of the road is gone.
    pub fog: f32,
    /// How wet the ground is, 0 dry .. 1 running.
    pub wet: f32,
    /// Where the wind is going and how hard, m/s.
    pub wind: Vec2,
}

impl Sky {
    pub const FAIR: Sky = Sky { cover: 0.15, rain: 0.0, fog: 0.0, wet: 0.0, wind: Vec2::new(3.5, -1.5) };

    /// How much daylight the cloud and fog take away, in units of sun height.
    pub fn gloom(&self) -> f32 {
        0.2 * smoothstep(0.55, 1.0, self.cover) + 0.2 * self.rain + 0.45 * self.fog
    }

    /// How far you can see, metres.
    pub fn visibility(&self) -> f32 {
        let clear = mix(9000.0, 2600.0, self.rain.max(smoothstep(0.6, 1.0, self.cover) * 0.5));
        clear * (120.0 / clear).powf(self.fog)
    }

    /// One word for the instrument panel, if the weather is worth one.
    pub fn word(&self) -> Option<&'static str> {
        if self.wind.length() > 14.0 {
            Some("GALE")
        } else if self.rain > 0.55 {
            Some("HEAVY RAIN")
        } else if self.rain > 0.04 {
            Some("RAIN")
        } else if self.fog > 0.45 {
            Some("FOG")
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Weather {
    seed: u32,
    /// A sky put there by a test or a playtest tool, everywhere at once.
    pub forced: Option<Sky>,
}

impl Weather {
    pub fn new(seed: u32) -> Weather {
        Weather { seed: seed ^ 0x57ea_70e4, forced: None }
    }

    /// The same spot in the frame that drifts with the cloud.
    fn adrift(clock: f64, at: Vec2) -> (f32, f32) {
        // Wrapped so that a long game keeps its precision: the pattern
        // repeats only after the bank has gone 2000 km.
        let wrap = 2_048_000.0;
        let x = (at.x as f64 - DRIFT.x as f64 * clock).rem_euclid(wrap) as f32;
        let z = (at.y as f64 - DRIFT.y as f64 * clock).rem_euclid(wrap) as f32;
        (x, z)
    }

    /// The gale of the `n`th spell.
    fn gale_of(&self, n: i64) -> Option<Gale> {
        let r = |salt| rand01(n as i32, salt, self.seed ^ 0x6a1e) as f64;
        let from = match n {
            ..FIRST => return None,
            FIRST => FIRST_FROM,
            // Well inside it, so that there is always time between two.
            _ => (n as f64 + 0.12 + 0.5 * r(1)) * SPELL,
        };
        Some(Gale { n, from, to: from + 2.0 * RISES + (3.0 + 2.0 * r(2)) * HOUR })
    }

    /// The gale that is blowing or, if none is, the next.
    pub fn gale_next(&self, clock: f64) -> Option<Gale> {
        if self.forced.is_some() {
            return None;
        }
        let spell = ((clock / SPELL).floor() as i64).max(FIRST);
        [spell, spell + 1].into_iter().filter_map(|n| self.gale_of(n)).find(|g| g.to > clock)
    }

    /// The last gale to have blown itself out.
    pub fn gale_last(&self, clock: f64) -> Option<Gale> {
        if self.forced.is_some() {
            return None;
        }
        let spell = (clock / SPELL).floor() as i64;
        [spell, spell - 1].into_iter().filter_map(|n| self.gale_of(n)).find(|g| g.to <= clock)
    }

    /// How much of a gale is blowing, 0..1.
    pub fn gale(&self, clock: f64) -> f32 {
        self.gale_next(clock).map_or(0.0, |g| g.at(clock))
    }

    /// Whether there will be one within so many hours, for anybody thinking of a trip.
    pub fn threatens(&self, clock: f64, hours: f64) -> bool {
        self.gale_next(clock).is_some_and(|g| g.from < clock + hours * HOUR)
    }

    /// How far up its mast the storm lantern is, 0..1. It comes down when the gale is over.
    pub fn signal(&self, clock: f64) -> f32 {
        let up = self.gale_next(clock).map_or(0.0, |g| (clock - g.from + WARNS) / HOISTS);
        let down = self.gale_last(clock).map_or(0.0, |g| 1.0 - (clock - g.to) / HOISTS);
        up.max(down).clamp(0.0, 1.0) as f32
    }

    /// How much of the cloud a gale has taken off with it, 0..1. It is a bright day after one.
    fn washed(&self, clock: f64) -> f32 {
        let since = self.gale_last(clock).map_or(f64::MAX, |g| clock - g.to);
        let hours = (since / HOUR).min(100.0) as f32;
        0.85 * smoothstep(0.0, 2.0, hours) * (1.0 - smoothstep(9.0, 14.0, hours))
    }

    /// How much of the sky over a spot is cloud.
    pub fn cover(&self, clock: f64, at: Vec2) -> f32 {
        if let Some(sky) = self.forced {
            return sky.cover;
        }
        let (x, z) = Self::adrift(clock, at);
        // Banks several kilometres across, slowly changing shape as they go.
        let age = (clock / 30_000.0).rem_euclid(4096.0) as f32;
        let bank = fbm(x / 6500.0 + age * 0.31, z / 6500.0 - age * 0.17, 3, self.seed);
        // Whole days run fairer or fouler than others.
        let spell = noise((clock / 110_000.0).rem_euclid(4096.0) as f32, 7.3, self.seed ^ 91);
        let cover = smoothstep(-0.34, 0.42, bank + 0.2 * spell - 0.05) * (1.0 - self.washed(clock));
        cover.max(smoothstep(0.0, 0.5, self.gale(clock)))
    }

    pub(crate) fn rain(&self, clock: f64, at: Vec2) -> f32 {
        if let Some(sky) = self.forced {
            return sky.rain;
        }
        let cover = self.cover(clock, at);
        if cover < 0.7 {
            return 0.0;
        }
        // Showers come and go inside the bank.
        let (x, z) = Self::adrift(clock, at);
        let squall = 0.5 + 0.5 * noise(x / 1300.0, z / 1300.0, self.seed ^ 17);
        (smoothstep(0.74, 0.97, cover) * mix(0.35, 1.0, squall)).max(0.55 * smoothstep(0.3, 0.9, self.gale(clock))).min(1.0)
    }

    pub fn wind(&self, clock: f64) -> Vec2 {
        if let Some(sky) = self.forced {
            return sky.wind;
        }
        let t = (clock / 14_000.0).rem_euclid(4096.0) as f32;
        let swing = noise(t, 1.7, self.seed ^ 5) * 0.9;
        let strength = 5.5 + 5.0 * noise(t * 1.9, 4.1, self.seed ^ 6);
        Vec2::from_angle(swing).rotate(DRIFT.normalize()) * mix(strength.clamp(1.0, 13.0), BLOWS, self.gale(clock))
    }

    /// How much of a gust there is at a spot, 0 a lull .. 1 the height of it.
    /// They cross the island one after another, so whoever is upwind gets
    /// each of them first.
    pub fn gust(&self, clock: f64, at: Vec2) -> f32 {
        let way = DRIFT.normalize();
        let since = clock / crate::game::TIME_RATE - (at.dot(way) / 8.0) as f64;
        let t = (since / 9.0).rem_euclid(4096.0) as f32;
        smoothstep(0.1, 0.45, noise(t, at.dot(way.perp()) / 70.0, self.seed ^ 8))
    }

    /// The weather at a spot `height` metres above the sea.
    pub fn at(&self, clock: f64, at: Vec2, height: f32) -> Sky {
        if let Some(sky) = self.forced {
            return sky;
        }
        let cover = self.cover(clock, at);
        let rain = self.rain(clock, at);
        let wind = self.wind(clock);
        // The cloud comes down the hill as it thickens.
        let base = mix(520.0, 105.0, smoothstep(0.55, 1.0, cover));
        let hill = smoothstep(base, base + 70.0, height) * smoothstep(0.45, 0.7, cover);
        // Sea fog: low ground, light wind, mostly before the day warms up.
        let (x, z) = Self::adrift(clock * 0.35, at);
        let minute = (clock.rem_euclid(86_400.0) / 60.0) as f32;
        let morning = smoothstep(90.0, 270.0, minute) * (1.0 - smoothstep(420.0, 660.0, minute));
        let patch = fbm(x / 4200.0, z / 4200.0 + 31.0, 2, self.seed ^ 29);
        let calm = 1.0 - smoothstep(4.0, 8.0, wind.length());
        let sea = smoothstep(0.12, 0.42, patch + 0.22 * morning + 0.12 * calm - 0.1) * (1.0 - smoothstep(60.0, 150.0, height)) * mix(0.5, 0.88, morning);
        let fog = hill.max(sea).max(rain * 0.25);
        // Ground stays wet after the shower has gone over.
        let mut wet = rain.max(fog * 0.3);
        for k in 1..=5 {
            let ago = k as f32 * DRYING / 5.0;
            let then = self.rain(clock - ago as f64 * 60.0, at);
            wet = wet.max((then * 1.6).min(1.0) * (1.0 - ago / (DRYING + 20.0)));
        }
        Sky { cover, rain, fog, wet: (wet * 1.5).min(1.0), wind }
    }
}
