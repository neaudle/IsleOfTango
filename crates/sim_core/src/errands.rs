//! Little adventures and off-work tasks. The island authors the kinds
//! (`content/craft/errands/`): beachcombing, a pot carried to a neighbour, a
//! walk out to the far country. A resident weighs them against their own
//! evening the way they weigh a pastime: their liking and skill, their mood,
//! what the day is like, how far it is and how long they can last without a
//! meal. Nothing here decides who goes or what comes of it. A trip is a real
//! walk out and back, so the body that goes abroad works up an appetite.

use super::*;

/// Hunger above which nobody sets out on an errand: the walk out, the errand
/// and the walk home must all fit under it.
const ERRAND_HUNGER: u64 = 330;
/// Wind (km/h) above which nobody takes an open-air errand.
const ERRAND_WIND: u64 = 40;
/// Latest minute of the day an errand can end, so the lamp is out by eleven.
const ERRAND_END: u64 = 1290;

impl Sim {
    /// The errand this resident would most like to take up now: which, the
    /// room it is done in, and how much they want it (in the same scale as a
    /// pastime's appeal). None when nothing is worth the hour, or the body
    /// cannot last it.
    pub(super) fn errand_offer(&self, i: Id) -> Option<(Id, Id, i32)> {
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
        if minute < from
            || a.fatigue > 850
            || a.errands.values().any(|&(_, last)| last / 1440 == day)
        {
            return None;
        }
        let local = data.district(a.room);
        let weather = self.weather();
        let light = self.daylight();
        let heard = a.heard >= self.bulletin_issued() && self.bulletin_issued() > 0;
        let mut best: Option<(Id, Id, i32)> = None;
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
            if done > 0 && now < last + 3 * 1440 {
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
            if a.hunger as u64 + out + e.minutes + back >= ERRAND_HUNGER || end + back > ERRAND_END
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
            let gale =
                e.storm && heard && self.expected_gale(now, now + 360, ERRAND_WIND).is_some();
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
            if best.is_none_or(|(_, _, b)| appeal > b) {
                best = Some((k, room, appeal));
            }
        }
        best.filter(|&(_, _, appeal)| appeal > 8)
    }

    /// Settle an errand the resident has just spent `minutes` on at `room`.
    pub(super) fn complete_errand(&mut self, i: Id, k: Id, room: Id, minutes: u64) {
        let now = self.s.clock.now;
        let e = self.s.data.errands[k].clone();
        let weather = self.weather();
        let skill = self.skill_level(i, Domain::ALL[e.domain_index]) as u64;
        let wet = !e.indoor && weather.precip;
        let gale = !e.indoor && weather.wind_kmh > ERRAND_WIND;
        // Whether anything came of it is the day's: a seeded roll that skill
        // helps and weather spoils. Nobody is promised a find.
        let chance =
            (55 + skill.min(10) * 4) as i64 - if wet { 25 } else { 0 } - if gale { 15 } else { 0 };
        let good = ((draw(self.s.seed, i, now + k as u64) % 100) as i64) < chance;
        let d = minutes as i32;
        let body = &self.s.data.bodies[self.s.data.people[i].body];
        let chill = (body.ideal + body.warm - self.temperature(room)).max(0);
        let lift = e.mood * d / 60 / if good { 1 } else { 3 };
        let cost = if wet { 16 * d / 60 } else { 0 } + chill * d / 120;
        let a = self.edit(i);
        a.emotion = (a.emotion + lift - cost).clamp(-1000, 1000);
        let entry = a.errands.entry(k).or_insert((0, 0));
        *entry = (entry.0 + 1, now);
        self.take_up(i, e.domain_index, minutes);
        self.mastery(i, e.domain_index, minutes, true);
        self.practise(i, e.domain_index, minutes / 4);
        let who = self.s.data.people[i].name.clone();
        let told = format!("{who} {}", if good { &e.line } else { &e.thin });
        let id = self.log(
            i,
            "errand",
            if good { "done" } else { "thin" },
            None,
            told.clone(),
            Payload::Errand {
                errand: k,
                minutes,
                good,
            },
            vec![],
        );
        self.remember(i, id, told);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn free_saturday(sim: &mut Sim, i: Id) {
        // Day 5 of the week, a free day, ten in the morning, a body at ease.
        sim.s.clock.now = 5 * 1440 + 600;
        let a = sim.edit(i);
        (a.hunger, a.fatigue, a.strain, a.cold, a.mood) = (0, 0, 0, 0, 0);
        a.errands.clear();
    }

    #[test]
    fn the_island_keeps_a_variety_of_errands_each_with_a_place() {
        let sim = Sim::new(42, VILLAGE);
        let d = &sim.s.data;
        assert!(d.errands.len() >= 8);
        let mut venues: Vec<_> = d.errands.iter().map(|e| e.venue.as_str()).collect();
        venues.sort();
        venues.dedup();
        assert!(venues.len() >= 5, "{venues:?}");
        for e in &d.errands {
            if e.venue != "home" {
                assert_eq!(e.venue_room.len(), d.settlements.len(), "{}", e.key);
            }
        }
    }

    #[test]
    fn a_hungry_body_a_wet_day_and_a_second_errand_each_keep_the_door_shut() {
        let mut sim = Sim::new(42, VILLAGE);
        free_saturday(&mut sim, 0);
        // Fair day and an empty stomach: something is on offer. The weather
        // is whatever the seed gives, so look for a dry hour on a free day.
        let dry = (0..60u64).find_map(|d| {
            sim.s.clock.now = (5 + 7 * d) * 1440 + 600;
            let w = sim.weather();
            (!w.precip && !w.fog && w.wind_kmh <= ERRAND_WIND).then_some(sim.s.clock.now)
        });
        sim.s.clock.now = dry.expect("a dry free day in sixty weeks");
        let a = sim.edit(0);
        (a.hunger, a.fatigue, a.strain, a.cold, a.mood) = (0, 0, 0, 0, 0);
        a.errands.clear();
        let (k, room, appeal) = sim.errand_offer(0).expect("a fed body on a free day");
        assert!(appeal > 8);
        let _ = room;
        // A body already far from its next meal does not set out.
        sim.edit(0).hunger = 400;
        assert!(sim.errand_offer(0).is_none());
        // One errand a day.
        sim.edit(0).hunger = 0;
        let now = sim.s.clock.now;
        sim.edit(0).errands.insert(k, (1, now - 30));
        assert!(sim.errand_offer(0).is_none());
        // And the same errand is not taken again within three days.
        sim.s.clock.now = now + 1440;
        assert!(sim.errand_offer(0).is_none_or(|(next, _, _)| next != k));
    }

    #[test]
    fn an_errand_is_a_real_outing_that_settles_with_an_event_and_a_memory() {
        let mut sim = Sim::new(42, VILLAGE);
        let dry = (0..60u64)
            .map(|d| (5 + 7 * d) * 1440 + 600)
            .find(|&t| {
                sim.s.clock.now = t;
                let w = sim.weather();
                !w.precip && !w.fog && w.wind_kmh <= ERRAND_WIND
            })
            .expect("a dry free day");
        sim.s.clock.now = dry;
        let home = sim.s.data.people[0].home;
        crate::tests::relocate(&mut sim, 0, home);
        let a = sim.edit(0);
        (a.hunger, a.fatigue, a.strain, a.cold, a.mood) = (0, 0, 0, 0, 0);
        a.errands.clear();
        let (k, room, _) = sim.errand_offer(0).unwrap();
        let before = sim.get(0).memories.len();
        let plan = Plan {
            packed: None,
            act: Personal,
            to: room,
            peer: None,
            score: 1,
            errand: Some(k),
        };
        sim.run_plan(0, plan);
        let mut guard = 0;
        while sim.get(0).errands.is_empty() && guard < 400 {
            let end = sim.get(0).end;
            sim.advance(end);
            guard += 1;
        }
        assert!(
            sim.get(0).errands.contains_key(&k),
            "the errand never settled"
        );
        assert_eq!(sim.get(0).errand, None);
        assert!(sim.get(0).memories.len() > before);
        assert!(sim.state().events.iter().any(|e| e.actor == 0
            && e.system == "errand"
            && matches!(e.payload, Payload::Errand { errand, .. } if errand == k)));
        sim.check();
    }
}
