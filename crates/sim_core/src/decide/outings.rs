//! The Errands provider's scoring: what a small adventure is worth right now.

use super::*;
use crate::errands::{ERRAND_END, ERRAND_SPARE, ERRAND_WIND};

impl Sim {
    /// Every errand worth the hour right now, the most wanted first: which,
    /// the room it is done in, and how much it is wanted (a pastime's scale).
    pub(crate) fn errand_offers(&self, i: Id) -> Vec<(Id, Id, i32)> {
        self.errand_scores(i).unwrap_or_default()
    }

    fn errand_scores(&self, i: Id) -> Option<Vec<(Id, Id, i32)>> {
        let data = &self.s.data;
        let p = &data.people[i];
        if p.machine.is_some() || data.errands.is_empty() {
            return None;
        }
        let a = self.get(i);
        let now = self.s.clock.now;
        let (day, minute) = (now / 1440, now % 1440);
        // The island owns the day until the shift is done; a free day is the
        // body's own from the morning. One errand a day is plenty.
        let from = if day % 7 >= 5 {
            540
        } else {
            self.leisure_hour(i)?
        };
        // Some days the body has no mind to go anywhere; how often depends on
        // who they are, not on what they like.
        let restless = (draw(self.s.seed, i, day * 7 + 3) % 100) as i64;
        if minute < from
            || restless >= 15 + (p.social as i64 + p.community as i64) / 2
            || a.fatigue > 850
            || a.errands.values().any(|&(_, last)| last / 1440 == day)
        {
            return None;
        }
        let local = data.district(a.room);
        let weather = self.weather();
        let light = self.daylight();
        // The hunger at which the island sends a body for a meal before bed.
        let due = {
            let body = &data.bodies[p.body];
            let counter = &data.objects[data.index.towns[local].primary];
            430u64.saturating_sub(body.sleep / 3 + counter.minutes)
        };
        let heard = a.heard >= self.bulletin_issued() && self.bulletin_issued() > 0;
        let mut all: Vec<(Id, Id, i32)> = vec![];
        for (k, e) in data.errands.iter().enumerate() {
            if minute < e.from {
                continue;
            }
            let room = if e.venue == "home" {
                p.home
            } else {
                match e.venue_room.get(local) {
                    Some(&room) => room,
                    None => continue,
                }
            };
            if data.district(room) != local {
                continue;
            }
            let (done, last) = a.errands.get(&k).copied().unwrap_or((0, 0));
            // Doing the same thing again soon is rarer each time.
            if done > 0 && now < last + 3 * 1440 * (1 + done.min(4) as u64) {
                continue;
            }
            if !e.indoor && (weather.precip || weather.fog || weather.wind_kmh > ERRAND_WIND) {
                continue;
            }
            if e.low_tide && !self.flats_exposed() {
                continue;
            }
            if data.route_for(i, a.room, room).is_none() {
                continue;
            }
            let out = self.travel_minutes(i, a.room, room);
            let back = self.travel_minutes(i, room, p.home);
            let end = minute + out + e.minutes;
            if a.hunger as u64 + out + e.minutes + back + ERRAND_SPARE >= due
                || end + back > ERRAND_END
            {
                continue;
            }
            // Open air wants daylight for the whole of it.
            if !e.indoor {
                let lit = match (light.sunrise, light.sunset) {
                    (Some(rise), Some(set)) => {
                        minute + out >= rise as u64 && end + 10 <= set as u64
                    }
                    _ => light.hours > 0.0,
                };
                if !lit {
                    continue;
                }
            }
            let family = e.domain_index;
            let weight = match e.weight.as_str() {
                "social" => p.social as i64,
                "duty" => p.duty as i64,
                "community" => p.community as i64,
                _ => 0,
            };
            // First of a kind is worth the most; a thing done often is less so.
            let novelty = if done == 0 {
                if e.novel { 30 } else { 10 }
            } else {
                -(done.min(6) as i64) * 2
            };
            let gale = e.storm
                && heard
                && !self.ignores_bulletin(i)
                && self.expected_gale(i, now, now + 360, ERRAND_WIND).is_some();
            let appeal = a.interest[family] as i64 / 8
                + self.skill_level(i, Domain::ALL[family]) as i64 * 4
                + a.efficacy[family] as i64 / 32
                + e.mood as i64
                + weight / 4
                + novelty
                + if gale { 40 } else { 0 }
                - out as i64 / 5;
            let appeal = appeal
                .min((1260i64.saturating_sub(minute as i64) / 2).max(0))
                .max(0) as i32;
            if appeal > 8 {
                all.push((k, room, appeal));
            }
        }
        all.sort_by_key(|&(_, _, appeal)| std::cmp::Reverse(appeal));
        Some(all)
    }
}
