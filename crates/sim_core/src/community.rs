//! Shared life of the island: the weather's hold on moods, birthdays, festivals,
//! colds and the neighbours who bring a meal, and the year's first autumn gale and summer fog.
//! Everything here is a consequence of the seeded world and its residents'
//! bonds; nothing is scripted to happen to anyone in particular.

use super::*;

/// The island's feast days, as days of the year.
pub const FESTIVALS: [(u64, &str); 3] = [
    (172, "Midsummer feast"),
    (266, "Harvest supper"),
    (355, "Midwinter lantern night"),
];

pub const LANTERN_NIGHT: usize = 2;

pub fn festival_hours(which: usize) -> std::ops::Range<u64> {
    if which == LANTERN_NIGHT {
        15..19
    } else {
        17..22
    }
}

impl Sim {
    pub fn festival_venue(&self, which: usize, town: Id) -> Option<Id> {
        if which == LANTERN_NIGHT {
            return self.s.data.rooms.iter().enumerate().find_map(|(room, r)| {
                (r.key == "reach-beer-hall" && self.s.data.district(room) == town).then_some(room)
            });
        }
        Some(self.s.data.index.towns[town].gather)
    }

    pub(super) fn lantern_guest(&self, host: Id, room: Id) -> Option<Id> {
        let day = self.s.clock.now / 1440 + 1;
        self.get(host)
            .bonds
            .iter()
            .filter(|&(guest, bond)| {
                bond.trust >= 6
                    && self.s.data.people[*guest].is_active()
                    && self.s.data.people[*guest].machine.is_none()
                    && self.get(*guest).festival != day
                    && self.s.data.district(self.get(*guest).room) == self.s.data.district(room)
                    && self.keepsake_to_give(host, *guest).is_some()
            })
            .max_by_key(|&(guest, bond)| (bond.trust, std::cmp::Reverse(*guest)))
            .map(|(&guest, _)| guest)
    }

    pub(super) fn lantern_host(&self, guest: Id, room: Id) -> Option<Id> {
        let day = self.s.clock.now / 1440 + 1;
        self.present[room].iter().copied().find(|&host| {
            host != guest
                && self.get(host).festival == day
                && self.get(host).lantern_guest == Some(guest)
                && self.keepsake_to_give(host, guest).is_some()
        })
    }

    /// Which feast the island keeps on this day, if any.
    pub fn festival_on(&self, day: u64) -> Option<usize> {
        FESTIVALS.iter().position(|&(d, _)| d == day % 365)
    }

    /// The day of the year a resident's birthday falls on.
    pub(super) fn birthday_of(&self, i: Id) -> u64 {
        self.s.data.people[i]
            .born_at
            .map_or_else(|| draw(self.s.seed, i, 8841) % 365, |at| at / 1440 % 365)
    }

    /// Everything the island does when a new day begins.
    pub(super) fn community_day(&mut self, day: u64) {
        let organic: Vec<Id> = self
            .active_residents()
            .filter(|p| p.machine.is_none())
            .map(|p| p.id)
            .collect();
        self.weather_moods(day, &organic);
        for &i in &organic {
            if self.s.data.people[i]
                .born_at
                .is_some_and(|born| day == born / 1440 + crate::births::FIRST_PLAY_DAYS)
            {
                self.record_first_floor_play(i);
            }
            if self.birthday_of(i) == day % 365 {
                if let Some(born) = self.s.data.people[i].born_at {
                    self.s.data.people[i].age = ((day - born / 1440) / 365) as u32;
                }
                self.birthday(i, day);
            }
        }
        for &i in &organic {
            let until = self.get(i).ill_until;
            if until != 0 && until <= day * 1440 {
                self.edit(i).ill_until = 0;
                let a = self.edit(i);
                a.emotion = (a.emotion + 20).min(1000);
                let at = self.morning(i, day);
                self.s.health_news.push((at, i, None, 0));
            }
        }
        let working_age: Vec<_> = organic
            .into_iter()
            .filter(|&i| self.s.data.people[i].born_at.is_none())
            .collect();
        self.fall_ill(day, &working_age);
        self.seasonal_firsts(day, &working_age);
    }

    /// Yesterday's sky leaves its mark: a bright, still day lifts everyone a
    /// little and a wet gale drags them down, some far more than others.
    fn weather_moods(&mut self, day: u64, organic: &[Id]) {
        let w = self.weather_at(day.saturating_sub(1) * 1440 + 720);
        let sign = if w.precip && w.wind_kmh >= 35 || w.fog {
            -1
        } else if !w.precip && w.wind_kmh < 30 {
            1
        } else {
            0
        };
        if sign == 0 {
            return;
        }
        for &i in organic {
            let keen = 1 + (draw(self.s.seed, i, 8840) % 3) as i32;
            let a = self.edit(i);
            a.emotion = (a.emotion + sign * (2 + 2 * keen)).clamp(-1000, 1000);
        }
    }

    /// A resident's birthday: friends are glad of the day, and close friends
    /// living nearby may make a supper of it.
    fn birthday(&mut self, i: Id, day: u64) {
        let mut friends: Vec<(Id, i32)> = self
            .get(i)
            .bonds
            .iter()
            .filter(|(j, b)| {
                let j = **j;
                b.trust >= 10
                    && self.active_resident(j).is_some_and(|p| p.machine.is_none())
                    && self.get(j).bonds.contains_key(&i)
            })
            .map(|(j, b)| (*j, b.trust))
            .collect();
        // The closest eight are the ones who come round.
        friends.sort_by_key(|&(j, trust)| (-trust, j));
        friends.truncate(8);
        let event = self.log(
            i,
            "social",
            "birthday",
            None,
            format!("{} has a birthday", self.s.data.people[i].name),
            Payload::Birthday {
                friends: friends.len().min(255) as u8,
            },
            vec![],
        );
        self.edit(i).emotion = (self.get(i).emotion + 40).min(1000);
        self.remember(i, event, "my birthday".into());
        for &(j, _) in &friends {
            let a = self.edit(j);
            a.emotion = (a.emotion + 10).min(1000);
            if let Some(bond) = a.bonds.get_mut(&i) {
                bond.trust = (bond.trust + 1).min(40);
            }
            self.remember(j, event, format!("#{i}'s birthday"));
        }
        // A gift changes hands only in person: at the supper a close friend
        // may put on for the evening (`birthday.rs`). Without one, the
        // birthday stays an ordinary day.
        if self.s.data.people[i].born_at.is_none() {
            self.plan_birthday_supper(i, day, &friends, event);
        }
    }

    /// A cold: the island's chill and a seeded chance, so the poorly dressed
    /// and the long outdoors get ill more often. The ill stay in; a bonded
    /// neighbour who has a portion in hand leaves it with them.
    fn fall_ill(&mut self, day: u64, organic: &[Id]) {
        let now = day * 1440;
        let sick: Vec<Id> = organic
            .iter()
            .copied()
            .filter(|&j| self.get(j).ill_until > now)
            .collect();
        let mut fresh = vec![];
        for &i in organic {
            let a = self.get(i);
            if a.ill_until > now {
                continue;
            }
            // A cold goes round a household and, more slowly, a workplace.
            let p = &self.s.data.people[i];
            let catch = sick.iter().copied().find(|&j| {
                let q = &self.s.data.people[j];
                let odds = if q.home == p.home {
                    250
                } else if q.job == p.job {
                    40
                } else {
                    0
                };
                odds > 0 && draw(self.s.seed, i * 131 + j, 8844 + day) % 1000 < odds
            });
            let chance = 2 + (a.cold.max(0) as u64).pow(2) / 40;
            if catch.is_none() && draw(self.s.seed, i, 8842 + day) % 1000 >= chance {
                continue;
            }
            fresh.push((i, catch));
        }
        for (i, from) in fresh {
            let days = 1 + draw(self.s.seed, i, 8843 + day) % 2;
            let until = now + days * 1440;
            self.edit(i).ill_until = until;
            let at = self.morning(i, day);
            self.s.health_news.push((at, i, from, until));
        }
    }

    /// The hour of the morning a household notices who is ill or better:
    /// 07:00, 08:00 or 09:00. The cold itself comes and goes in the night.
    fn morning(&self, i: Id, day: u64) -> u64 {
        day * 1440 + 420 + 60 * (draw(self.s.seed, i, 8845 + day) % 3)
    }

    /// Says what the night changed once people are up: who woke with a cold
    /// (a neighbour may then bring a meal round) and who is well again.
    pub(super) fn tell_health_news(&mut self) {
        let now = self.s.clock.now;
        if self.s.health_news.iter().all(|n| n.0 > now) {
            return;
        }
        let (due, later): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.s.health_news).into_iter().partition(|n| n.0 <= now);
        self.s.health_news = later;
        for (_, i, from, until) in due {
            let name = self.s.data.people[i].name.clone();
            if until == 0 {
                self.log(
                    i,
                    "health",
                    "well",
                    None,
                    format!("{name} is well again"),
                    Payload::Recovered { days: 1 },
                    vec![],
                );
                continue;
            }
            let event = self.log(
                i,
                "health",
                "ill",
                from,
                format!("{name} is ill"),
                Payload::Illness { until, from },
                vec![],
            );
            self.remember(i, event, "I was ill".into());
            self.neighbour_brings_a_meal(i, event);
        }
    }

    pub(crate) fn neighbour_brings_a_meal(&mut self, ill: Id, event: u64) {
        for j in self.meal_neighbours(ill) {
            if self.carried_meal(j).is_none() {
                if self.give_keepsake(j, ill, event) {
                    return;
                }
                continue;
            }
            let Some(item) = self.transfer_spare_meal(j, ill) else {
                continue;
            };
            let meal = self.s.data.items[item].name.clone();
            let care = self.log(
                j,
                "social",
                "care",
                Some(ill),
                format!("left {meal} for the ill #{ill}"),
                Payload::Care { item, ill },
                vec![event],
            );
            for (x, y, gain) in [(j, ill, 2), (ill, j, 4)] {
                let a = self.edit(x);
                if let Some(bond) = a.bonds.get_mut(&y) {
                    bond.trust = (bond.trust + gain).min(40);
                    bond.cause = care;
                }
                a.emotion = (a.emotion + 15).min(1000);
                self.s.stats.changes += 1;
                self.remember(x, care, format!("a meal for the ill, #{x} and #{y}"));
            }
            return;
        }
    }

    fn meal_neighbours(&self, recipient: Id) -> Vec<Id> {
        let home = self.s.data.people[recipient].home;
        let town = self.s.data.district(home);
        let mut friends: Vec<_> = self
            .get(recipient)
            .bonds
            .iter()
            .filter(|&(&j, b)| {
                b.trust >= 8
                    && self.active_resident(j).is_some_and(|p| p.machine.is_none())
                    && self.get(j).ill_until <= self.s.clock.now
                    && self.s.data.district(self.s.data.people[j].home) == town
            })
            .map(|(&j, b)| (j, b.trust))
            .collect();
        friends.sort_by_key(|&(j, trust)| (-trust, j));
        friends.into_iter().map(|(j, _)| j).collect()
    }

    pub(super) fn share_neighbour_meal(&mut self, recipient: Id) -> Option<(Id, Id)> {
        let home = self.s.data.people[recipient].home;
        for j in self.meal_neighbours(recipient) {
            if self.s.data.people[j].home != home
                && let Some(item) = self.transfer_spare_meal(j, recipient)
            {
                return Some((j, item));
            }
        }
        None
    }

    pub(super) fn transfer_spare_meal(&mut self, giver: Id, recipient: Id) -> Option<Id> {
        let item = self.carried_meal(giver)?;
        // Leave the portion the giver has set aside for their own meal.
        let count = self.get(giver).inventory[item].count;
        if count == 0
            || (self.get(giver).packed == Some(item) && count == 1)
            || self.get(recipient).inventory[item].count >= self.s.data.items[item].stack
        {
            return None;
        }
        self.edit(giver).inventory[item].count -= 1;
        self.edit(recipient).inventory[item].count += 1;
        Some(item)
    }

    /// The ill rest at home: sleep, a meal and rest are all that are worth
    /// anything, and no shift or outing is.
    pub(super) fn heed_illness(&self, i: Id, options: &mut [Plan]) {
        if self.get(i).ill_until <= self.s.clock.now && !self.clinic_recovery_pending(i) {
            return;
        }
        let home = self.s.data.people[i].home;
        for o in options.iter_mut() {
            match o.act {
                Rest if self.s.data.household_room(o.to) == home => o.score += 300,
                Sleep | Eat => {}
                _ => o.score -= 200,
            }
        }
    }

    /// The first autumn gale, the summer's first fog: told once, as the
    /// island's own news, and felt by everyone.
    fn seasonal_firsts(&mut self, day: u64, organic: &[Id]) {
        let Some(&keeper) = organic.first() else {
            return;
        };
        let noon = day * 1440 + 720;
        let doy = day % 365;
        let fog = |t: Minute| self.weather_at(t).fog;
        let gale = |t: Minute| self.weather_at(t).wind_kmh >= 56;
        let quiet_for = |f: &dyn Fn(Minute) -> bool, days: u64| {
            (1..=days).all(|d| noon < d * 1440 || !f(noon - d * 1440))
        };
        let kind = if (244..335).contains(&doy) && gale(noon) && quiet_for(&gale, 14) {
            Some(0u8)
        } else if (100..300).contains(&doy) && fog(noon) && quiet_for(&fog, 7) {
            Some(1)
        } else {
            None
        };
        let Some(kind) = kind else { return };
        let what = [
            "The first autumn gale blew",
            "The first fog of the summer rolled in",
        ][kind as usize];
        let event = self.log(
            keeper,
            "world",
            "season",
            None,
            what.into(),
            Payload::Season { kind },
            vec![],
        );
        for &i in organic {
            self.remember(i, event, what.into());
        }
    }

    /// Arriving at the town's gathering room on a feast evening: the island
    /// is there, and everyone who is there meets a few of the others.
    pub(super) fn attend_festival(&mut self, i: Id, at: Id) {
        let now = self.s.clock.now;
        let Some(which) = self.festival_on(now / 1440) else {
            return;
        };
        let hour = now % 1440 / 60;
        let town = self.s.data.district(at);
        if !festival_hours(which).contains(&hour)
            || self.festival_venue(which, town) != Some(at)
            || self.s.data.people[i].machine.is_some()
            || self.get(i).festival == now / 1440 + 1
        {
            return;
        }
        if which == LANTERN_NIGHT {
            let host = self.lantern_host(i, at);
            let guest = host.is_none().then(|| self.lantern_guest(i, at)).flatten();
            let Some(other) = host.or(guest) else {
                return;
            };
            let name = &self.s.data.people[other].name;
            let detail = if host.is_some() {
                format!("joined {name} at the Lantern Beer Hall for Midwinter lantern night")
            } else {
                format!(
                    "brought a keepsake to the Lantern Beer Hall for {name} and asked them to join Midwinter lantern night"
                )
            };
            self.edit(i).festival = now / 1440 + 1;
            self.edit(i).lantern_guest = guest;
            let event = self.log(
                i,
                "community",
                "festival",
                Some(other),
                detail,
                Payload::Festival { which: which as u8 },
                vec![],
            );
            self.remember(i, event, FESTIVALS[which].1.into());
            if let Some(host) = host {
                self.give_keepsake(host, i, event);
            }
            return;
        }
        self.edit(i).festival = now / 1440 + 1;
        let event = self.log(
            i,
            "community",
            "festival",
            None,
            format!("at the {}", FESTIVALS[which].1),
            Payload::Festival { which: which as u8 },
            vec![],
        );
        self.edit(i).emotion = (self.get(i).emotion + 25).min(1000);
        self.remember(i, event, FESTIVALS[which].1.into());
        let others: Vec<Id> = self.present[at]
            .iter()
            .copied()
            .filter(|&j| j != i && self.s.data.people[j].machine.is_none())
            .take(6)
            .collect();
        for &j in &others {
            if draw(self.s.seed, i * 53 + j, now + 7) % 100 < 20
                && self.get(i).bonds.get(&j).is_some_and(|b| b.trust >= 6)
                && self.give_keepsake(i, j, event)
            {
                break;
            }
        }
        for j in others {
            for (x, y) in [(i, j), (j, i)] {
                let bond = self.edit(x).bonds.entry(y).or_default();
                bond.trust = (bond.trust + 1).min(40);
                bond.familiar += 1;
                bond.cause = event;
            }
            self.s.stats.changes += 1;
        }
    }
}

#[cfg(test)]
mod health_news_tests {
    use crate::*;

    #[test]
    fn a_cold_is_noticed_in_the_morning_not_at_midnight() {
        let mut sim = Sim::new(42, VILLAGE);
        let who = sim.active_residents().find(|p| p.machine.is_none()).unwrap().id;
        let at = sim.morning(who, 0);
        assert!((420..=540).contains(&at) && at % 60 == 0);
        sim.s.health_news.push((at, who, None, 1440));
        let told = |sim: &Sim| {
            sim.s.events.iter().any(|e| e.system == "health" && e.kind == "ill" && e.actor == who)
        };
        sim.advance(at - 1);
        assert!(!told(&sim));
        sim.advance(at);
        assert!(told(&sim));
        assert!(sim.s.health_news.is_empty());
    }
}
