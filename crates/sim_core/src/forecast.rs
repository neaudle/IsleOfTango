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
    pub(super) fn hear_bulletin(&mut self, i: Id, channel: u8, slip: i16) {
        self.learn_bulletin(i, channel, slip, None);
    }

    fn learn_bulletin(&mut self, i: Id, channel: u8, slip: i16, teller: Option<Id>) {
        let issued = self.bulletin_issued();
        let previous = self.get(i);
        let correction =
            (previous.heard == issued && previous.wind_slip != 0 && matches!(channel, 1 | 3))
                .then_some(previous.wind_slip);
        if (previous.heard >= issued
            && (issued > 0 || previous.bulletin_event > 0)
            && correction.is_none())
            || self.s.data.people[i].machine.is_some()
        {
            return;
        }
        let source = teller.map(|j| self.get(j).bulletin_event);
        let corrected = correction.map(|_| previous.bulletin_event);
        let channel_name = [
            "on the radio",
            "at the quay notice",
            "from a neighbour",
            "at the station notice",
        ][channel as usize];
        let event = self.log(
            i,
            "weather",
            if correction.is_some() {
                "corrected bulletin"
            } else {
                "heard"
            },
            teller,
            channel_name.into(),
            Payload::Heard { channel, slip },
            source
                .into_iter()
                .chain(corrected)
                .filter(|id| *id != 0)
                .collect(),
        );
        let resident = self.edit(i);
        resident.heard = issued;
        resident.wind_slip = slip;
        resident.bulletin_event = event;
        resident.corrected_wind_slip = correction;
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
            self.hear_bulletin(i, channel, 0);
        } else if at == self.s.data.people[i].home
            && draw(seed, i, self.bulletin_issued() + 51) % 100 < 75
        {
            self.hear_bulletin(i, 0, 0);
        }
    }
    /// A resident who has the bulletin mentions it to the one they talk to.
    pub(super) fn pass_bulletin(&mut self, i: Id, j: Id) {
        let issued = self.bulletin_issued();
        let (a, b) = (self.get(i).heard >= issued, self.get(j).heard >= issued);
        if a != b && draw(self.s.seed, i * 131 + j, self.s.clock.now + 9) % 100 < 60 {
            let (teller, hearer) = if a { (i, j) } else { (j, i) };
            // Retold, the wind grows or shrinks in the telling: up to 8 km/h
            // either way, on top of whatever the teller already had wrong.
            let garble =
                (draw(self.s.seed, teller * 977 + hearer, self.s.clock.now + 13) % 17) as i16 - 8;
            let slip = (self.get(teller).wind_slip + garble).clamp(-25, 25);
            self.learn_bulletin(hearer, 2, slip, Some(teller));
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
    pub(super) fn post_kittiwake_outlook(&mut self, i: Id, room: Id) {
        if self.s.data.rooms[room].key != "kitt-weather-hut" || self.s.data.people[i].job != room {
            return;
        }
        let issue = self.bulletin_issued();
        if self.s.kittiwake_posted_issue == Some(issue) {
            return;
        }
        self.s.kittiwake_posted_issue = Some(issue);
        self.log(
            i,
            "weather",
            "ferry outlook",
            None,
            format!(
                "{} posted the wind outlook for the Kittiwake ferry.",
                self.s.data.people[i].name
            ),
            Payload::FerryOutlookPosted,
            vec![],
        );
    }

    /// The station posts and relays the outlook around Kittiwake. A new
    /// forecast window needs a fresh reading before there is advice to use.
    pub fn kittiwake_outlook_current(&self) -> bool {
        self.s.kittiwake_posted_issue == Some(self.bulletin_issued())
    }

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
    /// Whether a resident who has heard the current bulletin expects the sea
    /// to be too rough for a boat at any time in the next `minutes`. Someone
    /// who has not heard it goes by the sky they can see.
    pub fn bulletin_warns_of_sea(&self, i: Id, minutes: u64) -> bool {
        if self.get(i).heard < self.bulletin_issued() || self.ignores_bulletin(i) {
            return false;
        }
        let now = self.s.clock.now;
        self.expected_gale(i, now, now + minutes, self.boat_wind_limit(None) as u64)
            .is_some()
    }
    /// The wind this resident believes the bulletin promised for `t`: the
    /// issued outlook, off by however far the telling has drifted.
    pub fn believed_wind(&self, who: Id, t: Minute) -> u64 {
        (self.wind_outlook(t) as i64 + self.get(who).wind_slip as i64).max(0) as u64
    }
    /// Some residents pay no heed to the bulletin whatever they have heard: a
    /// fixed tenth of the island, by character, not by anything they were born as.
    pub fn ignores_bulletin(&self, who: Id) -> bool {
        draw(self.s.seed, who, 8820) % 100 < 10
    }
    /// The first minute in `from..=to` at which the bulletin expects wind above
    /// `limit`, if any.
    pub fn expected_gale(&self, who: Id, from: Minute, to: Minute, limit: u64) -> Option<Minute> {
        Self::first_wind_over(from, to, limit, |t| self.believed_wind(who, t))
    }

    pub(super) fn first_wind_over(
        from: Minute,
        to: Minute,
        limit: u64,
        wind: impl Fn(Minute) -> u64,
    ) -> Option<Minute> {
        let mut t = from;
        while t <= to {
            if wind(t) > limit {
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
            why: None,
            act: Act::Rest,
            to: yard,
            packed: None,
            peer: None,
            score: 1,
            errand: None,
            chore: None,
            visit: None,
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
            && matches!(e.payload, Payload::Heard { channel: 3, .. })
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

impl Sim {
    /// Residents turned back at the same quay by the same block's wind have
    /// suffered the call together: each pair grows a little closer, more so
    /// when neither had been warned. Nothing here decides who waits.
    pub(super) fn share_hardship(&mut self, i: Id, wind_kmh: u64) {
        let now = self.s.clock.now;
        let room = self.get(i).room;
        if self.s.data.people[i].machine.is_some() {
            return;
        }
        self.edit(i).turned_back = Some((room, now));
        let issued = self.bulletin_issued();
        let warned = |a: &Agent| u8::from(issued > 0 && a.heard >= issued);
        let mine = warned(self.get(i));
        let mates: Vec<Id> = self.present[room]
            .iter()
            .copied()
            .filter(|&j| {
                j != i
                    && self.s.data.people[j].machine.is_none()
                    && self
                        .get(j)
                        .turned_back
                        .is_some_and(|(r, t)| r == room && t / 180 == now / 180)
            })
            .collect();
        for j in mates {
            let heeded = mine + warned(self.get(j));
            let trust = 2 + i32::from(heeded == 0);
            let event = self.log(
                i,
                "social",
                "stranded",
                Some(j),
                format!("turned back by {wind_kmh} km/h wind with #{j}"),
                Payload::Stranded {
                    wind_kmh,
                    trust,
                    heeded,
                },
                vec![],
            );
            for (x, y) in [(i, j), (j, i)] {
                let a = self.edit(x);
                let bond = a.bonds.entry(y).or_default();
                bond.trust += trust;
                bond.familiar += 1;
                bond.cause = event;
                self.s.stats.changes += 1;
                self.remember(
                    x,
                    event,
                    format!("held back by the wind with #{y}, trust +{trust}"),
                );
            }
        }
    }
}

#[cfg(test)]
mod stranded_tests {
    use super::*;
    #[test]
    fn residents_turned_back_together_grow_closer() {
        let mut sim = Sim::new(42, crate::VILLAGE);
        let mut seen = 0;
        let mut last = 0;
        let mut turned = 0;
        let mut pair = None;
        for day in 1..=60 {
            sim.advance(day * 1440);
            for e in sim.s.events.iter().filter(|e| e.id > last) {
                if let (Payload::Stranded { trust, .. }, Some(j)) = (&e.payload, e.peer) {
                    seen += 1;
                    pair.get_or_insert((e.actor, j, *trust));
                }
                if e.kind == "failed" && e.detail == "ferry suspended by wind" {
                    turned += 1;
                }
            }
            last = sim.s.stats.events;
        }
        eprintln!("turned back {turned}, stranded pairs in ring: {seen}");
        let (a, b, trust) = pair.expect("no pair was stranded together in 60 days");
        assert!(sim.get(a).bonds[&b].trust >= trust.min(1) || sim.get(a).bonds[&b].familiar > 0);
    }
}

#[test]
fn crews_turned_back_from_the_slip_by_rough_water_bond_too() {
    let mut sim = Sim::new(42, VILLAGE);
    let mut last = 0;
    let mut at_slip = 0;
    for day in 1..=90 {
        sim.advance(day * 1440);
        for e in sim.s.events.iter().filter(|e| e.id > last) {
            if matches!(e.payload, Payload::Stranded { .. })
                && !matches!(sim.s.data.rooms[e.room].portal, Portal::Ferry)
            {
                at_slip += 1;
            }
        }
        last = sim.s.stats.events;
    }
    assert!(at_slip > 0, "nobody bonded over a sea turned them back");
}

#[test]
fn a_bulletin_that_expects_high_seas_keeps_only_those_who_heard_it_ashore() {
    let mut sim = Sim::new(42, VILLAGE);
    sim.advance(360);
    let issue = sim.bulletin_issued();
    let (hearer, other) = (0, 1);
    // A climate that never drops below a gale: the bulletin falls back on the
    // middle wind past its skill, and the true wind is above any boat's limit.
    sim.s.data.climate.wind_min = 90;
    sim.s.data.climate.wind_max = 90;
    sim.edit(hearer).heard = issue;
    sim.edit(other).heard = 0;
    assert!(sim.bulletin_warns_of_sea(hearer, 240));
    assert!(!sim.bulletin_warns_of_sea(other, 240));
    sim.s.data.climate.wind_min = 0;
    sim.s.data.climate.wind_max = 0;
    assert!(!sim.bulletin_warns_of_sea(hearer, 240));
}

#[test]
fn a_retold_bulletin_drifts_and_some_residents_ignore_it() {
    let mut sim = Sim::new(42, VILLAGE);
    sim.advance(360);
    let issue = sim.bulletin_issued();
    // Chain of retellings: each hearer is off by what the teller was, plus a new error.
    let mut slips = vec![];
    sim.edit(0).heard = issue;
    for k in 1..12 {
        sim.s.clock.now += 1;
        let before = sim.get(k).heard;
        for t in 0..40 {
            if sim.get(k).heard >= issue && before < issue {
                break;
            }
            sim.s.clock.now += 7 + t;
            sim.pass_bulletin(k - 1, k);
        }
        if sim.get(k).heard >= issue && sim.get(k).heard != before {
            slips.push(sim.get(k).wind_slip);
        }
        sim.edit(k).heard = issue;
    }
    assert!(
        slips.iter().any(|&s| s != 0),
        "retelling never changed the wind: {slips:?}"
    );
    assert!(slips.iter().all(|s| s.abs() <= 25));
    // Radio and notices are never garbled.
    let r = 20;
    sim.edit(r).heard = 0;
    sim.edit(r).wind_slip = 9;
    sim.hear_bulletin(r, 0, 0);
    assert_eq!(sim.get(r).wind_slip, 0);
    // About one resident in ten pays no heed.
    let n = (0..89).filter(|&i| sim.ignores_bulletin(i)).count();
    assert!((3..=18).contains(&n), "{n} ignore it");
}

#[test]
fn a_quay_notice_corrects_only_the_reader_of_a_retold_bulletin() {
    let mut sim = Sim::new(42, VILLAGE);
    let quay = crate::tests::room(&sim.s.data, "bay-ferry");
    sim.advance(360);
    let issue = sim.bulletin_issued();
    let residents: Vec<_> = sim
        .s
        .data
        .people
        .iter()
        .enumerate()
        .filter(|(_, person)| person.machine.is_none())
        .take(3)
        .map(|(id, _)| id)
        .collect();
    let [teller, reader, control] = residents[..] else {
        panic!("three residents")
    };
    for id in residents {
        let a = sim.edit(id);
        a.heard = 0;
        a.bulletin_event = 0;
        a.wind_slip = 0;
    }
    sim.hear_bulletin(teller, 0, 0);
    for (listener, slip) in [(reader, 8), (control, 8)] {
        sim.learn_bulletin(listener, 2, slip, Some(teller));
        let claim = sim.state().event(sim.get(listener).bulletin_event).unwrap();
        assert_eq!(claim.peer, Some(teller));
        assert!(claim.parents.contains(&sim.get(teller).bulletin_event));
    }

    crate::tests::relocate(&mut sim, reader, quay);
    sim.pick_up_bulletin(reader, quay, true);
    let evidence = sim.get(reader).bulletin_event;
    let correction = sim.state().event(evidence).unwrap();
    assert_eq!(correction.room, quay);
    assert_eq!(correction.kind, "corrected bulletin");
    assert!(
        correction
            .parents
            .iter()
            .any(|&id| sim.state().event(id).is_some_and(|e| matches!(
                e.payload,
                Payload::Heard {
                    channel: 2,
                    slip: 8
                }
            ) && e.actor == reader))
    );
    assert_eq!(sim.get(reader).corrected_wind_slip, Some(8));
    assert_eq!(sim.get(reader).heard, issue);
    let now = sim.s.clock.now;
    assert_eq!(sim.believed_wind(reader, now), sim.wind_outlook(now));
    assert_eq!(sim.believed_wind(control, now), sim.wind_outlook(now) + 8);
    sim.pick_up_bulletin(reader, quay, false);
    assert_eq!(sim.get(reader).bulletin_event, evidence);
}
