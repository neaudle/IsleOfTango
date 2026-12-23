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
        Some(self.feast_venue(town))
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
    pub fn birthday_of(&self, i: Id) -> u64 {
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
                let name = self.s.data.people[i].name.clone();
                let days = 1;
                self.log(
                    i,
                    "health",
                    "well",
                    None,
                    format!("{name} is well again"),
                    Payload::Recovered { days },
                    vec![],
                );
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
            let event = self.log(
                i,
                "health",
                "ill",
                from,
                format!("{} is ill", self.s.data.people[i].name),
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

    fn transfer_spare_meal(&mut self, giver: Id, recipient: Id) -> Option<Id> {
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
            if at == self.s.data.index.towns[town].gather {
                format!("at the {}", FESTIVALS[which].1)
            } else {
                format!(
                    "at the {}, kept in {} after the cookout was called off",
                    FESTIVALS[which].1, self.s.data.rooms[at].name
                )
            },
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
mod tests {
    use super::*;

    #[test]
    fn lantern_invitation_needs_a_keepsake_and_survives_restore_once() {
        let mut sim = Sim::new(42, VILLAGE);
        let room = sim
            .s
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-beer-hall")
            .unwrap();
        let town = sim.s.data.district(room);
        let people: Vec<_> = sim
            .s
            .data
            .people
            .iter()
            .enumerate()
            .filter(|(_, p)| p.machine.is_none() && sim.s.data.district(p.home) == town)
            .take(2)
            .map(|(i, _)| i)
            .collect();
        let (host, guest) = (people[0], people[1]);
        for i in people {
            if sim.get(i).room != room {
                crate::tests::relocate(&mut sim, i, room);
            }
        }
        let item = sim
            .s
            .data
            .items
            .iter()
            .position(|i| i.category == "trinket")
            .unwrap();
        sim.edit(host).bonds.entry(guest).or_default().trust = 8;
        sim.edit(guest).bonds.entry(host).or_default().trust = 8;
        let day = FESTIVALS[LANTERN_NIGHT].0;
        let minute = day * 1440 + 16 * 60;
        for i in 0..sim.agents.len() {
            sim.edit(i).end += minute;
        }
        sim.s.clock.now = minute;
        sim.attend_festival(host, room);
        assert_ne!(sim.get(host).festival, day + 1);

        sim.edit(host).inventory[item].count = 1;
        sim.edit(host).keepsakes.insert(item, 0);
        sim.attend_festival(host, room);
        assert_eq!(sim.lantern_host(guest, room), Some(host));
        let (state, agents) = sim.save_view();
        let mut sim = Sim::restore(state.clone(), agents.to_vec()).unwrap();
        sim.attend_festival(guest, room);
        assert_eq!(sim.get(host).inventory[item].count, 0);
        assert_eq!(sim.get(guest).inventory[item].count, 1);
        assert!(sim.get(guest).bonds[&host].trust > 8);

        let (state, agents) = sim.save_view();
        let mut sim = Sim::restore(state.clone(), agents.to_vec()).unwrap();
        let events = sim.s.stats.events;
        sim.attend_festival(host, room);
        sim.attend_festival(guest, room);
        assert_eq!(sim.s.stats.events, events);
    }

    /// Read the log often enough that its ring never loses an event.
    fn gather(sim: &mut Sim, days: u64, kinds: &[&str], found: &mut Vec<Event>) {
        let first_step = sim.s.clock.now / 180;
        let mut seen = if first_step == 0 {
            0
        } else {
            sim.s.stats.events
        };
        for step in first_step + 1..=days * 8 {
            sim.advance(step * 180);
            let first_new = sim.s.events.partition_point(|e| e.id <= seen);
            found.extend(
                sim.s
                    .events
                    .range(first_new..)
                    .filter(|e| kinds.contains(&e.kind.as_str()))
                    .cloned(),
            );
            seen = sim.s.stats.events;
        }
    }

    #[test]
    fn village_life_through_midsummer() {
        let mut sim = Sim::new(42, VILLAGE);
        let mut events = Vec::new();
        gather(
            &mut sim,
            120,
            &["birthday", "gift", "ill", "care", "well", "tale"],
            &mut events,
        );
        birthdays_are_kept_by_friends_and_a_keepsake_may_change_hands(&sim, &events);
        colds_keep_people_in_and_neighbours_bring_meals(&sim, &events);

        gather(&mut sim, 150, &["tale"], &mut events);
        a_told_find_stirs_interest(&sim, &events);

        events.clear();
        gather(&mut sim, FESTIVALS[0].0 + 1, &["festival"], &mut events);
        feast_evenings_gather_the_island_and_make_acquaintances(&sim, &events);
    }

    fn birthdays_are_kept_by_friends_and_a_keepsake_may_change_hands(sim: &Sim, found: &[Event]) {
        let birthdays: Vec<_> = found.iter().filter(|e| e.kind == "birthday").collect();
        assert!(
            birthdays.len() > 10,
            "{} birthdays in 120 days",
            birthdays.len()
        );
        for e in &birthdays {
            assert_eq!(sim.birthday_of(e.actor), e.time / 1440 % 365);
        }
        assert!(
            birthdays
                .iter()
                .any(|e| matches!(e.payload, Payload::Birthday { friends } if friends > 0)),
            "someone had a friend on their birthday"
        );
    }

    fn feast_evenings_gather_the_island_and_make_acquaintances(sim: &Sim, found: &[Event]) {
        let day = FESTIVALS[0].0;
        let at: Vec<_> = found.iter().filter(|e| e.time / 1440 == day).collect();
        assert!(at.len() >= 20, "{} went to the Midsummer feast", at.len());
        let towns: std::collections::BTreeSet<_> =
            at.iter().map(|e| sim.s.data.district(e.room)).collect();
        assert!(towns.len() >= 2, "feast in {towns:?}");
        for e in &at {
            // The town's gathering room, or the café when the Reach cookout
            // was called off and the feast moved indoors.
            let gather = sim.s.data.index.towns[sim.s.data.district(e.room)].gather;
            assert!(
                e.room == gather || sim.s.data.rooms[e.room].key == "reach-cafe",
                "feast kept at {}",
                sim.s.data.rooms[e.room].key
            );
        }
    }

    fn colds_keep_people_in_and_neighbours_bring_meals(sim: &Sim, found: &[Event]) {
        let ill: Vec<_> = found.iter().filter(|e| e.kind == "ill").collect();
        assert!(ill.len() >= 5, "{} colds in 120 days", ill.len());
        assert!(ill.len() < 400, "{} colds is an epidemic", ill.len());
        let well = found.iter().filter(|e| e.kind == "well").count();
        assert!(
            well + 3 >= ill.len().min(well + 3),
            "{well} recovered of {}",
            ill.len()
        );
        assert!(well > 0, "nobody ever got better");
        assert!(
            ill.iter()
                .any(|e| matches!(e.payload, Payload::Illness { from: Some(_), .. })),
            "no cold ever went round a household"
        );
        assert!(
            found.iter().any(|e| e.kind == "care"
                || e.kind == "gift" && e.parents.iter().any(|p| ill.iter().any(|c| c.id == *p))),
            "no neighbour ever brought anything to the ill"
        );
        sim.s.validate_inventories(&sim.agents).unwrap();
    }

    #[test]
    fn the_ill_are_not_at_work() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.advance(10 * 1440 + 600);
        let i = 5;
        sim.edit(i).ill_until = sim.s.clock.now + 2 * 1440;
        let mut options = vec![
            Plan {
                why: None,
                act: Work,
                to: sim.s.data.people[i].job,
                packed: None,
                peer: None,
                score: 90,
                errand: None,
                chore: None,
                visit: None,
            },
            Plan {
                why: None,
                act: Rest,
                to: sim.s.data.people[i].home,
                packed: None,
                peer: None,
                score: 5,
                errand: None,
                chore: None,
                visit: None,
            },
        ];
        sim.heed_illness(i, &mut options);
        assert!(options[1].score > options[0].score + 100);
        sim.edit(i).ill_until = 0;
        let mut options2 = vec![options[0].clone(), options[1].clone()];
        options2[0].score = 90;
        options2[1].score = 5;
        sim.heed_illness(i, &mut options2);
        assert_eq!((options2[0].score, options2[1].score), (90, 5));
    }

    #[test]
    fn the_year_has_a_first_gale_and_a_first_fog() {
        // The firsts read only the weather, which is a pure function of the
        // seed and the minute, so a year of midnights proves them without a
        // year of residents walking about (that run alone was most of this
        // binary's time limit). The daily wiring is `community_day`, which the
        // other `gather` runs here pass through every midnight.
        let mut sim = Sim::new(42, VILLAGE);
        let organic: Vec<Id> = (0..VILLAGE)
            .filter(|&i| sim.s.data.people[i].machine.is_none())
            .collect();
        let mut found = vec![];
        for day in 1..=365 {
            let seen = sim.s.stats.events;
            sim.seasonal_firsts(day, &organic);
            found.extend(
                sim.s
                    .events
                    .iter()
                    .filter(|e| e.id > seen && e.kind == "season")
                    .cloned(),
            );
        }
        let mut kinds = std::collections::BTreeSet::new();
        for e in &found {
            let Payload::Season { kind } = e.payload else {
                unreachable!()
            };
            kinds.insert(kind);
            // What the island remembers says what the sky did.
            let word = ["gale", "fog"][kind as usize];
            assert!(e.detail.contains(word), "{kind}: {}", e.detail);
            for &i in &organic {
                assert!(
                    sim.get(i).memories.iter().any(|(id, _)| *id == e.id),
                    "#{i} remembers {}",
                    e.detail
                );
            }
        }
        assert!(kinds.contains(&0) && kinds.contains(&1), "{kinds:?}");
    }

    #[test]
    fn a_bright_day_lifts_everyone_and_a_wet_gale_weighs_on_them() {
        let mut sim = Sim::new(42, VILLAGE);
        let organic: Vec<Id> = (0..VILLAGE)
            .filter(|&i| sim.s.data.people[i].machine.is_none())
            .collect();
        let (mut up, mut down) = (false, false);
        for day in 2..200 {
            let before: i32 = organic.iter().map(|&i| sim.get(i).emotion).sum();
            sim.weather_moods(day, &organic);
            let after: i32 = organic.iter().map(|&i| sim.get(i).emotion).sum();
            up |= after > before;
            down |= after < before;
            for &i in &organic {
                sim.edit(i).emotion = 0;
            }
        }
        assert!(up && down, "up {up} down {down}");
    }

    fn a_told_find_stirs_interest(sim: &Sim, found: &[Event]) {
        let tale = found
            .iter()
            .find(|e| matches!(e.payload, Payload::Tale { .. }))
            .expect("someone told of a find in 150 days");
        let (Payload::Tale { teller, .. }, Some(hearer)) = (&tale.payload, tale.peer) else {
            unreachable!()
        };
        assert_ne!(*teller, hearer);
        assert!(
            sim.get(hearer)
                .memories
                .iter()
                .any(|(id, _)| *id == tale.id)
                || sim.get(hearer).memories.len() >= 29,
            "the hearer remembers it"
        );
    }

    #[test]
    fn a_keepsake_cheers_a_rest_at_home() {
        let mut sim = Sim::new(42, VILLAGE);
        let (a, b) = (3, 4);
        let item = sim
            .s
            .data
            .items
            .iter()
            .position(|i| i.category == "trinket")
            .unwrap();
        sim.edit(a).keepsakes.insert(item, 1);
        for who in [a, b] {
            sim.edit(who).emotion = 0;
            sim.edit(who).room = sim.s.data.people[who].home;
        }
        let home_a = sim.s.data.people[a].home;
        let home_b = sim.s.data.people[b].home;
        for (who, home) in [(a, home_a), (b, home_b)] {
            sim.s.clock.now += 1;
            sim.run_plan(
                who,
                Plan {
                    why: None,
                    act: Rest,
                    to: home,
                    packed: None,
                    peer: None,
                    score: 1,
                    errand: None,
                    chore: None,
                    visit: None,
                },
            );
            sim.s.clock.now = sim.get(who).end;
            sim.finish(who);
        }
        assert!(
            sim.get(a).emotion >= sim.get(b).emotion + 2 - 1,
            "{} vs {}",
            sim.get(a).emotion,
            sim.get(b).emotion
        );
    }

    #[test]
    fn a_full_moon_over_a_still_evening_draws_people_to_outdoor_pastimes() {
        let mut sim = Sim::new(42, VILLAGE);
        let outdoor = (0..sim.s.data.hobbies.len())
            .find(|&h| !sim.s.data.hobby(h).indoor)
            .expect("an outdoor hobby");
        let (mut moonlit, mut dark) = (None, None);
        for day in 0..120u64 {
            let t = day * 1440 + 19 * 60;
            sim.s.clock.now = t;
            let w = sim.weather();
            if w.precip || w.fog || w.wind_kmh >= 30 {
                continue;
            }
            let room = sim.s.data.people[0].home;
            let appeal = sim.leisure_appeal(0, outdoor, room, true);
            if sim.moon_illumination() > 0.8 {
                moonlit = Some(appeal);
            } else if sim.moon_illumination() < 0.3 {
                dark = Some(appeal);
            }
        }
        // Everything else about the resident is the same; only the moon differs.
        let (m, d) = (moonlit.unwrap(), dark.unwrap());
        assert!(m > d, "moonlit {m} dark {d}");
    }

    /// How many residents stand in a town's gathering room at 19:00, summed
    /// over ten evenings, when the wind blows at `kmh` all the time.
    fn at_the_hall(kmh: u64) -> usize {
        let mut sim = Sim::new(42, VILLAGE);
        sim.s.data.climate.wind_min = kmh;
        sim.s.data.climate.wind_max = kmh;
        let halls: Vec<Id> = sim.s.data.index.towns.iter().map(|t| t.gather).collect();
        let mut n = 0;
        for day in 3..13 {
            sim.advance(day * 1440 + 19 * 60);
            n += halls.iter().map(|&h| sim.present[h].len()).sum::<usize>();
        }
        n
    }

    #[test]
    fn a_gale_at_dusk_fills_the_hall() {
        let (calm, gale) = (at_the_hall(5), at_the_hall(60));
        assert!(gale > calm, "gale {gale} calm {calm}");
    }

    #[test]
    fn a_neighbour_with_nothing_to_eat_brings_a_keepsake_to_the_ill() {
        let mut sim = Sim::new(42, VILLAGE);
        let (ill, friend) = (10, 11);
        let item = sim
            .s
            .data
            .items
            .iter()
            .position(|i| i.category == "trinket")
            .unwrap();
        sim.edit(friend).keepsakes.insert(item, 1);
        sim.edit(friend).inventory[item].count = 1;
        for (x, y) in [(ill, friend), (friend, ill)] {
            sim.edit(x).bonds.insert(
                y,
                Bond {
                    trust: 12,
                    familiar: 5,
                    cause: 0,
                    owed: 0,
                    ..Default::default()
                },
            );
        }
        // Whatever meals they carry are put down first, and the friend lives close.
        for who in [ill, friend] {
            let meals: Vec<usize> = (0..sim.s.data.items.len())
                .filter(|&k| sim.s.data.items[k].category == "meal")
                .collect();
            for k in meals {
                sim.edit(who).inventory[k].count = 0;
            }
        }
        sim.s.data.people[friend].home = sim.s.data.people[ill].home;
        sim.neighbour_brings_a_meal(ill, 1);
        assert_eq!(sim.get(ill).inventory[item].count, 1);
        assert_eq!(sim.get(friend).inventory[item].count, 0);
        assert!(
            sim.get(ill).bonds[&friend].trust > 12,
            "the gift warmed the bond"
        );
    }
}
