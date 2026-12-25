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
        // A notice sets right what a retelling got wrong.
        let correction =
            previous.heard == issued && previous.wind_slip != 0 && matches!(channel, 1 | 3);
        if (previous.heard >= issued
            && (issued > 0 || previous.bulletin_event > 0)
            && !correction)
            || self.s.data.people[i].machine.is_some()
        {
            return;
        }
        // The radio at home is every morning's routine: believed, not recorded.
        if channel == 0 {
            let resident = self.edit(i);
            resident.heard = issued;
            resident.wind_slip = slip;
            return;
        }
        let source = teller.map(|j| self.get(j).bulletin_event);
        let channel_name = [
            "on the radio",
            "at the quay notice",
            "from a neighbour",
            "at the station notice",
        ][channel as usize];
        let event = self.log(
            i,
            "weather",
            "heard",
            teller,
            channel_name.into(),
            Payload::Heard { channel, slip },
            source.into_iter().filter(|id| *id != 0).collect(),
        );
        let resident = self.edit(i);
        resident.heard = issued;
        resident.wind_slip = slip;
        resident.bulletin_event = event;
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
            // What the two say on the quay: the one just turned back speaks
            // for what they knew, the one already waiting answers.
            const WARNED: [&str; 3] = [
                "They said it would blow. I thought I'd beat it.",
                "I heard the bulletin. I just didn't believe it.",
                "I knew, I knew. I came down to look at it anyway.",
            ];
            const CAUGHT: [&str; 3] = [
                "Nobody told me it would blow like this.",
                "It was flat calm when I set out.",
                "I'd no notion it was this bad.",
            ];
            // The answer depends on what the one waiting knew themselves, so
            // the two lines read as one exchange.
            const BOTH_KNEW: [&str; 3] = [
                "Then we're both fools. Walk up with me.",
                "So did I, and here I stand. Come on, I'll put the kettle on.",
                "I heard it too. I wanted to see it for myself.",
            ];
            const I_KNEW: [&str; 3] = [
                "It was on the bulletin. I came down all the same, so I can't talk.",
                "They did say. I didn't believe it either. Walk up with me.",
                "I'd heard, and I still came. Come on, I'll put the kettle on.",
            ];
            const NEITHER_KNEW: [&str; 3] = [
                "Nor me. Look at it. No crossing's worth that.",
                "Nobody told me either. The water will still be there tomorrow.",
                "I only found out when I got here. Come on, walk up with me.",
            ];
            const YOU_KNEW: [&str; 3] = [
                "You knew, and you came? I had no idea, and I feel the wiser of us.",
                "Nobody told me a thing. Next time, tell me.",
                "I never heard a word of it. Walk up with me and tell me the rest.",
            ];
            let seed = self.s.seed;
            let pick = |who: Id, lines: &[&'static str]| {
                lines[(draw(seed, who, now + 5519) % lines.len() as u64) as usize]
            };
            let answer: &[&'static str] = match (mine > 0, heeded > mine) {
                (true, true) => &BOTH_KNEW,
                (false, true) => &I_KNEW,
                (false, false) => &NEITHER_KNEW,
                (true, false) => &YOU_KNEW,
            };
            let said = vec![
                crate::dialogue::Line {
                    who: i,
                    text: pick(i, if mine > 0 { &WARNED } else { &CAUGHT }).to_string(),
                },
                crate::dialogue::Line { who: j, text: pick(j, answer).to_string() },
            ];
            if let Some(e) = self.s.event_mut(event) {
                e.said = said;
            }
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
