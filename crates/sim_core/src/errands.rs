//! Little adventures and off-work tasks. The island authors the kinds
//! (`content/craft/errands/`): beachcombing, a pot carried to a neighbour, a
//! walk out to the far country. A resident weighs them against their own
//! evening the way they weigh a pastime: their liking and skill, their mood,
//! what the day is like, how far it is and how long they can last without a
//! meal. Nothing here decides who goes or what comes of it. A trip is a real
//! walk out and back, so the body that goes abroad works up an appetite.

use super::*;

/// Minutes of hunger to spare: the body that sets out must be home with the
/// meal still this far from falling due (see `due` in `errand_offer`).
/// Measured over six seeds and sixty days (`spread::hungry_checks_across_seeds`):
/// no errands 354 hungry checks, 60 minutes spare 370 with 4,608 errands, 100
/// spare 292 with 3,992. A single seed swings by tens either way, so only
/// totals mean anything.
const ERRAND_SPARE: u64 = 100;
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
        let chance = 50 + skill.saturating_sub(LEVELS).min(20) as i64 * 3
            - if wet { 25 } else { 0 }
            - if gale { 15 } else { 0 };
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
        if good && !e.find_items.is_empty() {
            let pick =
                e.find_items[(draw(self.s.seed, i, now + 91) % e.find_items.len() as u64) as usize];
            let (stack, name) = {
                let item = &self.s.data.items[pick];
                (item.stack, item.name.clone())
            };
            // Whatever the tideline gave, a hand holds only so many of a kind.
            if self.get(i).inventory[pick].count < stack {
                self.edit(i).inventory[pick].count += 1;
                self.edit(i).keepsakes.insert(pick, id);
                let note = format!("{who} came home with {}", with_article(&name));
                let found = self.log(
                    i,
                    "errand",
                    "find",
                    None,
                    note.clone(),
                    Payload::Find {
                        errand: k,
                        item: pick,
                    },
                    vec![id],
                );
                self.remember(i, found, note);
            }
        }
    }

    /// After a friendly exchange, someone holding a keepsake the other lacks
    /// may give it away. Only a bond that already has some warmth is offered
    /// one, and a seeded roll decides; the gift is never promised.
    pub(super) fn maybe_gift(&mut self, i: Id, j: Id, exchange: u64) {
        let now = self.s.clock.now;
        self.tell_of_finds(i, j);
        let flip = draw(self.s.seed, i, now + 17) % 2 == 0;
        for (giver, receiver) in if flip {
            [(i, j), (j, i)]
        } else {
            [(j, i), (i, j)]
        } {
            let warm = self
                .get(giver)
                .bonds
                .get(&receiver)
                .is_some_and(|b| b.trust >= 6);
            if !warm || draw(self.s.seed, giver, now + 29) % 100 >= 30 {
                continue;
            }
            if self.give_keepsake(giver, receiver, exchange) {
                return;
            }
        }
    }

    /// Someone with a keepsake from an errand may mention where it came from;
    /// the other takes a little more interest in that sort of outing.
    fn tell_of_finds(&mut self, i: Id, j: Id) {
        let now = self.s.clock.now;
        for (teller, hearer) in [(i, j), (j, i)] {
            if draw(self.s.seed, teller * 7 + hearer, now + 41) % 100 >= 35 {
                continue;
            }
            let Some((&item, &source)) = self.get(teller).keepsakes.iter().next() else {
                continue;
            };
            let Some(domain) = self
                .s
                .data
                .errands
                .iter()
                .find(|e| e.find_items.contains(&item))
                .map(|e| e.domain_index)
            else {
                continue;
            };
            let a = self.edit(hearer);
            a.interest[domain] = (a.interest[domain] + 40).min(EFFICACY_MAX as u16);
            let name = self.s.data.items[item].name.clone();
            let tale = self.log(
                teller,
                "social",
                "tale",
                Some(hearer),
                format!("told #{hearer} about {}", with_article(&name)),
                Payload::Tale { item, teller },
                vec![source],
            );
            self.remember(
                hearer,
                tale,
                format!("#{teller} found {}", with_article(&name)),
            );
        }
    }

    /// `giver` hands `receiver` a keepsake the receiver lacks, if they hold
    /// one: the gift names the exchange or occasion it came out of and the
    /// walk that first found it. Both bonds warm and both remember it.
    pub(super) fn give_keepsake(&mut self, giver: Id, receiver: Id, exchange: u64) -> bool {
        let item = self.get(giver).keepsakes.keys().copied().find(|&item| {
            self.get(giver).inventory[item].count > 0
                && self.get(receiver).inventory[item].count == 0
        });
        let Some(item) = item else {
            return false;
        };
        let found = self.get(giver).keepsakes.get(&item).copied();
        self.edit(giver).inventory[item].count -= 1;
        if self.get(giver).inventory[item].count == 0 {
            self.edit(giver).keepsakes.remove(&item);
        }
        self.edit(receiver).inventory[item].count += 1;
        self.edit(receiver).keepsakes.insert(item, exchange);
        let (from, to) = (
            self.s.data.people[giver].name.clone(),
            self.s.data.people[receiver].name.clone(),
        );
        let name = self.s.data.items[item].name.clone();
        let note = format!("{from} gave {to} {}", with_article(&name));
        let mut parents = vec![exchange];
        parents.extend(found);
        let gift = self.log(
            giver,
            "social",
            "gift",
            Some(receiver),
            note.clone(),
            Payload::Gift {
                giver,
                receiver,
                item,
                found,
            },
            parents,
        );
        for (x, y) in [(giver, receiver), (receiver, giver)] {
            let a = self.edit(x);
            if let Some(bond) = a.bonds.get_mut(&y) {
                bond.trust = (bond.trust + if x == receiver { 4 } else { 2 }).min(40);
                bond.cause = gift;
            }
            a.emotion = (a.emotion + 12).min(1000);
            self.s.stats.changes += 1;
            self.remember(x, gift, note.clone());
        }
        self.spread_gift(giver, receiver, gift);
        true
    }
}

fn with_article(name: &str) -> String {
    let an = name.starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {name}", if an { "an" } else { "a" })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A good errand can bring something home, and a keepsake can be given
    /// on: the gift event names the exchange it came out of and the walk that
    /// first found it, the pocket moves and both bonds warm.
    #[test]
    fn a_find_is_kept_then_given_to_a_friend_and_traced_back() {
        let mut sim = Sim::new(42, VILLAGE);
        let (mut finds, mut gifts) = (0, 0);
        let mut last = 0;
        for step in 1..=480 {
            sim.advance(step * 360);
            let seen = last;
            for e in sim.s.events.iter().filter(|e| e.id > seen) {
                match &e.payload {
                    Payload::Find { item, .. } => {
                        finds += 1;
                        assert_eq!(sim.s.data.items[*item].category, "trinket");
                        assert!(e.parents.len() == 1);
                    }
                    Payload::Gift {
                        giver,
                        receiver,
                        found,
                        ..
                    } => {
                        gifts += 1;
                        assert_ne!(giver, receiver);
                        if let Some(f) = found {
                            assert!(e.parents.contains(f));
                        }
                    }
                    _ => {}
                }
                last = last.max(e.id);
            }
        }
        println!("finds {finds} gifts {gifts}");
        assert!(finds > 0, "no errand ever brought anything home");
        assert!(gifts > 0, "no keepsake was ever given");
        sim.s.validate_inventories(&sim.agents).unwrap();
    }

    /// A free morning when resident `i`, rested and fed, has an errand on
    /// offer: the weather and the resident's mood for the day are the seed's,
    /// so look through the weeks for one.
    fn a_day_with_an_offer(sim: &mut Sim, i: Id) -> (Id, Id) {
        for week in 0..80u64 {
            sim.s.clock.now = (5 + 7 * week) * 1440 + 600;
            let a = sim.edit(i);
            (a.hunger, a.fatigue, a.strain, a.cold, a.mood) = (0, 0, 0, 0, 0);
            a.errands.clear();
            if let Some((k, room, _)) = sim.errand_offer(i) {
                return (k, room);
            }
        }
        panic!("no free day in eighty weeks offered resident {i} an errand")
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
    fn a_hungry_body_and_a_second_errand_each_keep_the_door_shut() {
        let mut sim = Sim::new(42, VILLAGE);
        let (k, _) = a_day_with_an_offer(&mut sim, 0);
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
        let mut found = None;
        // Look every five minutes so the resident is still where it was settled.
        for tick in 1..=30 * 288 {
            let prior = sim.state().stats.events;
            sim.advance(tick * 5);
            found = sim
                .state()
                .events
                .iter()
                .find(|e| {
                    // The first errand that ran its whole course: one cut short by
                    // a meal or the weather settles with the minutes it got.
                    e.id > prior
                        && matches!(&e.payload, Payload::Errand { errand, minutes, .. }
                            if *minutes == sim.state().data.errands[*errand].minutes)
                })
                .cloned();
            if found.is_some() {
                break;
            }
        }
        let e = found.expect("no errand in a month");
        let Payload::Errand {
            errand, minutes, ..
        } = e.payload
        else {
            unreachable!()
        };
        let a = sim.get(e.actor);
        assert_eq!(a.errand, None, "a settled errand leaves no trace");
        assert_eq!(a.errands[&errand].0, 1);
        assert_eq!(minutes, sim.s.data.errands[errand].minutes);
        assert!(
            a.memories.iter().any(|(id, _)| *id == e.id),
            "the errand is remembered"
        );
        // It was an outing at the venue, not a line in a log: the resident
        // is standing where the errand is done.
        assert_eq!(e.room, a.room);
        sim.check();
    }
}

#[cfg(test)]
mod scenario {
    use super::*;
    use std::collections::BTreeMap;

    /// A season of the seed-42 island: who goes, where, and what it costs.
    fn season(seed: u64, errands: bool) -> (u32, usize, u64, u64, BTreeMap<String, (u32, u32)>) {
        let mut sim = Sim::new(seed, VILLAGE);
        if !errands {
            sim.s.data.errands.clear();
        }
        let mut by_kind: BTreeMap<String, (u32, u32)> = BTreeMap::new();
        let mut who: BTreeMap<Id, u32> = BTreeMap::new();
        let mut days: BTreeMap<(Id, u64), u32> = BTreeMap::new();
        let mut seen = 0;
        for tick in 1..=90 * 4 {
            let prior = sim.state().stats.events;
            sim.advance(tick * 360);
            for e in sim.state().events.iter().filter(|e| e.id > prior) {
                if let Payload::Errand { errand, good, .. } = e.payload {
                    seen += 1;
                    let name = sim.state().data.errands[errand].key.clone();
                    let row = by_kind.entry(name).or_default();
                    row.0 += 1;
                    row.1 += good as u32;
                    *who.entry(e.actor).or_default() += 1;
                    *days.entry((e.actor, e.time / 1440)).or_default() += 1;
                }
            }
        }
        assert!(days.values().all(|&n| n == 1), "one errand a day");
        let hungry: u64 = (0..VILLAGE).map(|i| sim.get(i).hungry).sum();
        let worst = (0..VILLAGE).map(|i| sim.get(i).hungry).max().unwrap();
        (seen, who.len(), hungry, worst, by_kind)
    }

    #[test]
    fn residents_go_on_errands_across_a_season_without_going_hungry() {
        let (mut with, mut without, mut errands) = (0, 0, 0);
        for seed in [42, 7] {
            let (n, goers, hungry, worst, kinds) = season(seed, true);
            let (none, _, base, base_worst, _) = season(seed, false);
            eprintln!(
                "seed {seed}: errands {n} by {goers} of {VILLAGE}; hungry checks {hungry} (worst {worst}) against {base} (worst {base_worst}) with none\n{kinds:?}"
            );
            assert_eq!(none, 0);
            assert!(goers > VILLAGE / 2, "most of the island has a day out");
            (with, without, errands) = (with + hungry, without + base, errands + n);
        }
        assert!(errands > 0, "nobody went on an errand in a season");
        // One seed swings by tens either way; the two together do not.
        assert!(
            with <= without + without / 2 + 20,
            "errands cost too many meals: {with} against {without}"
        );
    }
}

#[cfg(test)]
mod spread {
    use super::*;
    /// Hungry checks over sixty days, summed across seeds, with and without errands.
    #[test]
    #[ignore]
    fn hungry_checks_across_seeds() {
        let (mut with, mut without, mut errands) = (0u64, 0u64, 0u64);
        for seed in [42u64, 7, 11, 23, 5, 99] {
            for on in [true, false] {
                let mut sim = Sim::new(seed, VILLAGE);
                if !on {
                    sim.s.data.errands.clear();
                }
                sim.advance(60 * 1440);
                let h: u64 = (0..VILLAGE).map(|i| sim.get(i).hungry).sum();
                if on {
                    with += h;
                    errands += (0..VILLAGE)
                        .map(|i| {
                            sim.get(i)
                                .errands
                                .values()
                                .map(|&(n, _)| n as u64)
                                .sum::<u64>()
                        })
                        .sum::<u64>();
                } else {
                    without += h;
                }
            }
        }
        eprintln!("six seeds, 60 days: hungry {with} with {errands} errands, {without} without");
    }

    /// Pastime trials that reached a verdict in ninety days, summed across
    /// seeds, with and without errands, and the pastime hours each leaves.
    #[test]
    #[ignore]
    fn pastime_trials_across_seeds() {
        for on in [true, false] {
            let (mut closed, mut sessions, mut first_week) = (0u64, 0u64, 0u64);
            for seed in [42u64, 7, 11, 23, 5, 99] {
                let mut sim = Sim::new(seed, VILLAGE);
                if !on {
                    sim.s.data.errands.clear();
                }
                for tick in 1..=90 * 4 {
                    let prior = sim.state().stats.events;
                    sim.advance(tick * 360);
                    for e in sim.state().events.iter().filter(|e| e.id > prior) {
                        match &e.payload {
                            Payload::Pastime { .. }
                                if matches!(e.kind.as_str(), "adopted" | "resumed" | "lapsed") =>
                            {
                                closed += 1;
                                first_week += (e.time < 7 * 1440) as u64;
                            }
                            Payload::Activity { hobby: Some(_), .. } if e.system == "leisure" => {
                                sessions += 1
                            }
                            _ => {}
                        }
                    }
                }
            }
            eprintln!(
                "errands {on}: trials closed {closed} ({first_week} in the first week), pastime sessions {sessions}"
            );
        }
    }
}
