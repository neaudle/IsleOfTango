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
    /// The resident learns the current bulletin by `channel` (see `Payload::Heard`).
    pub(super) fn hear_bulletin(&mut self, i: Id, channel: u8) {
        let issued = self.bulletin_issued();
        if self.get(i).heard >= issued && issued > 0 || self.s.data.people[i].machine.is_some() {
            return;
        }
        self.edit(i).heard = issued;
        self.log(
            i,
            "weather",
            "heard",
            None,
            [
                "on the radio",
                "at the quay notice",
                "from a neighbour",
                "at the station notice",
            ][channel as usize]
                .into(),
            Payload::Heard { channel },
            vec![],
        );
    }
    /// What a resident picks up where they have arrived: the radio at home
    /// (some do not keep it on), the notice at the ferry quay, the board by the
    /// landing place of a station reached on foot, where the keeper posts the
    /// bulletin for the relief that walks out.
    pub(super) fn pick_up_bulletin(&mut self, i: Id, at: Id, arrived: bool) {
        let seed = self.s.seed;
        // The news is pinned up where people land: on the ferry quay, and at
        // the landing place of a station reached by one trail, where the keeper
        // posts the bulletin for the relief that walks out.
        let notice = match self.s.data.rooms[at].portal {
            Portal::Ferry => Some(1),
            Portal::Trail
                if arrived && self.s.data.index.towns[self.s.data.district(at)].center == at =>
            {
                Some(3)
            }
            _ => None,
        };
        if let Some(channel) = notice {
            self.hear_bulletin(i, channel);
        } else if at == self.s.data.people[i].home
            && draw(seed, i, self.bulletin_issued() + 51) % 100 < 75
        {
            self.hear_bulletin(i, 0);
        }
    }
    /// A resident who has the bulletin mentions it to the one they talk to.
    pub(super) fn pass_bulletin(&mut self, i: Id, j: Id) {
        let issued = self.bulletin_issued();
        let (a, b) = (self.get(i).heard >= issued, self.get(j).heard >= issued);
        if a != b && draw(self.s.seed, i * 131 + j, self.s.clock.now + 9) % 100 < 60 {
            self.hear_bulletin(if a { j } else { i }, 2);
        }
    }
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

/// A bulletin loses all skill on wind two days after it was issued.
const WIND_SKILL_MIN: f64 = 2.0 * 1440.0;

impl Sim {
    /// The minute of the latest 06:00 or 18:00 bulletin.
    pub fn bulletin_issued(&self) -> Minute {
        ((self.s.clock.now + 360) / 720 * 720).saturating_sub(360)
    }
    /// The wind the latest bulletin gave for the three-hour block holding `t`.
    /// The error grows with the lead and is fixed per bulletin, so every
    /// resident who read it holds the same belief and it never peeks at later
    /// weather. Past the skill limit it is the climate's middle wind.
    pub fn wind_outlook(&self, t: Minute) -> u64 {
        let issue = self.bulletin_issued();
        let lead = t.saturating_sub(issue) as f64;
        let skill = (1.0 - lead / WIND_SKILL_MIN).clamp(0.0, 1.0);
        let c = &self.s.data.climate;
        let mid = (c.wind_min + c.wind_max) as f64 / 2.0;
        let truth = self.weather_at(t / 180 * 180).wind_kmh as f64;
        let spread = 3 + (lead / 60.0 * 1.2) as u64;
        let noise = (draw(self.s.seed, 8812, issue * 7 + t / 180) % (2 * spread + 1)) as f64
            - spread as f64;
        (skill * truth + (1.0 - skill) * mid + noise * skill).clamp(0.0, 100.0) as u64
    }
    /// The first minute in `from..=to` at which the bulletin expects wind above
    /// `limit`, if any.
    pub fn expected_gale(&self, from: Minute, to: Minute, limit: u64) -> Option<Minute> {
        let mut t = from;
        while t <= to {
            if self.wind_outlook(t) > limit {
                return Some(t);
            }
            t = (t / 180 + 1) * 180;
        }
        None
    }
}

#[test]
fn a_walk_out_to_the_lighthouse_teaches_the_current_bulletin_on_arrival() {
    let mut sim = Sim::new(42, VILLAGE);
    let pier = crate::tests::room(&sim.s.data, "bay-pier-walk");
    let yard = crate::tests::room(&sim.s.data, "light-yard");
    sim.advance(360);
    let issue = sim.bulletin_issued();
    assert!(issue > 0);
    let resident = sim
        .s
        .data
        .people
        .iter()
        .enumerate()
        .find_map(|(id, person)| {
            (person.machine.is_none()
                && sim.s.data.district(person.home) == sim.s.data.district(pier)
                && sim.get(id).heard < issue)
                .then_some(id)
        })
        .expect("a Bay resident who has yet to hear this issue");
    crate::tests::relocate(&mut sim, resident, pier);
    sim.run_plan(
        resident,
        Plan {
            act: Act::Rest,
            to: yard,
            packed: None,
            peer: None,
            score: 1,
            errand: None,
        },
    );
    let arrival = sim.get(resident).end;
    assert_eq!(sim.get(resident).act, Act::Travel);
    assert_eq!(sim.get(resident).target, yard);
    assert!(arrival > sim.s.clock.now);
    sim.advance(arrival - 1);
    assert_eq!(sim.get(resident).room, pier);
    assert!(sim.get(resident).heard < issue);
    sim.advance(arrival);

    assert_eq!(sim.get(resident).room, yard);
    assert_eq!(sim.get(resident).heard, sim.bulletin_issued());
    let mut notices = sim.state().events.iter().filter(|e| {
        e.actor == resident
            && e.system == "weather"
            && e.kind == "heard"
            && matches!(e.payload, Payload::Heard { channel: 3 })
    });
    let heard = notices.next().expect("the walker reads the station notice");
    assert_eq!((heard.time, heard.room, heard.peer), (arrival, yard, None));
    assert_eq!(heard.detail, "at the station notice");
    assert!(notices.next().is_none());
}

#[test]
fn bulletin_is_fixed_between_issues_and_fades_with_lead() {
    let mut sim = Sim::new(42, 15);
    sim.advance(1440 + 400);
    assert_eq!(sim.bulletin_issued(), 1440 + 360);
    let a = sim.wind_outlook(1440 + 900);
    sim.advance(1440 + 700);
    assert_eq!(sim.wind_outlook(1440 + 900), a);
    // Beyond two days the bulletin is only the climate's middle wind.
    let c = &sim.s.data.climate;
    let far = sim.s.clock.now + 4 * 1440;
    assert_eq!(sim.wind_outlook(far), (c.wind_min + c.wind_max) / 2);
    // Close in, it is usually within a few km/h of what then blows.
    let mut close = 0;
    for d in 0..60u64 {
        sim.advance(2 * 1440 + d * 720);
        let t = sim.s.clock.now + 120;
        if sim
            .wind_outlook(t)
            .abs_diff(sim.weather_at(t / 180 * 180).wind_kmh)
            <= 8
        {
            close += 1;
        }
    }
    assert!(close >= 45, "{close}/60");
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
