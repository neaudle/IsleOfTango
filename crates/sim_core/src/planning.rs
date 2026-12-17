//! Read-only utility evaluation for one resident in the current batch.

use super::*;

impl Sim {
    pub(super) fn choose(&self, i: Id) -> (Plan, String) {
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let now = self.s.clock.now;
        let hour = now % 1440 / 60;
        let noise = (draw(self.s.seed, i, now) % 45) as i32;
        let local = self.s.data.district(a.room);
        let towns = &self.s.data.index.towns;
        let town = &towns[local];
        let home = self.s.data.district(p.home);
        let avoid = a.belief.as_ref().is_some_and(|b| {
            b.district == local && b.day == now / 1440 && b.closed && b.confidence >= 40
        });
        let preferred = if avoid || noise < 12 {
            town.backup
        } else {
            town.primary
        };
        let local_population = self.s.data.index.diners[local];
        let meal_reserve = local_population / 2;
        let service = if preferred == town.primary
            && self.s.stock[town.primary] <= meal_reserve
            && self.s.stock[town.backup] > self.s.stock[town.primary]
        {
            town.backup
        } else if preferred == town.backup
            && self.s.stock[town.backup] <= meal_reserve
            && self.s.stock[town.primary] > self.s.stock[town.backup]
        {
            town.primary
        } else {
            preferred
        };
        let waiting = |k: Id| a.retry_meal.get(&k).is_some_and(|&until| now < until);
        let alternate = if service == town.primary {
            town.backup
        } else {
            town.primary
        };
        let service = if waiting(service) { alternate } else { service };
        let mut options = vec![];
        let mut add = |act, to, score, peer| {
            options.push(Plan {
                act,
                to,
                score: score - if a.room == to { 0 } else { 6 },
                peer,
            })
        };
        if p.machine.is_none() {
            add(
                Sleep,
                p.home,
                if a.fatigue > 1030 || !(6..22).contains(&hour) && a.fatigue > 650 {
                    350
                } else {
                    a.fatigue / 12
                },
                None,
            );
            if let Some(item) = self.carried_meal(i)
                && a.hunger >= self.s.data.items[item].hunger
            {
                // Use the portion already paid for before queuing again.
                add(Eat, p.home, a.hunger / 2 + 270, None);
            }
            if !waiting(service) {
                let counter = &self.s.data.objects[service];
                // Leave enough margin to finish breakfast after a full night's sleep.
                let overnight = self.s.data.bodies[p.body].sleep / 3 + counter.minutes;

                add(
                    Eat,
                    counter.room,
                    a.hunger / 2
                        + if i64::from(a.hunger) + overnight as i64 > 430 {
                            250
                        } else {
                            0
                        },
                    None,
                );
            }
        } else {
            add(
                Service,
                p.home,
                if a.fatigue >= 1100 || a.strain > 500 {
                    400
                } else {
                    a.fatigue / 15
                },
                None,
            );
        }
        let work = (if (p.machine.is_some() && (hour + i as u64) % 8 < 4)
            || (8..17).contains(&hour) && now / 1440 % 7 < 5
        {
            90 + p.duty / 3
        } else {
            -30
        }) + self.work_supply_adjustment(p.job)
            - (self.shift_split(i, p.job).1 / 6) as i32;
        // Nobody sets out on a long shift they cannot feed: they go with a
        // packed meal in the bag, or fresh from the table, or not at all.
        let (onsite, walk) = self.shift_split(i, p.job);
        let packed = self
            .carried_meal(i)
            .map_or(0, |item| self.s.data.items[item].hunger.max(0) as u64);
        let work = if walk > 0 && (a.hunger as u64 + onsite + walk).saturating_sub(packed) > 430 {
            work - 200
        } else {
            work
        };
        add(Work, p.job, work, None);
        add(Rest, p.home, a.strain / 4 + a.cold + a.fatigue / 23, None);
        // What the resident does for the pleasure of it. The island has always
        // known this hour: a body with nothing on hand goes to the room it
        // likes, and the day's noise and the resident's own mood decide which.
        // A pastime the content writes a venue for is the same hour spent
        // there, and its appeal is the body's own; the walk to it is the
        // island's, so the body that goes abroad works up an appetite.
        let gather = if self.ids.len() >= VILLAGE
            && p.machine.is_none()
            && local == home
            && now / 1440 % 7 >= 5
            && (9..16).contains(&hour)
            && noise >= 39
            && a.hunger < 175
        {
            towns[town.visit].gather
        } else if noise + p.social > 62 {
            town.gather
        } else {
            p.home
        };
        let (gathering, appeal) = self
            .leisure_offer(i)
            .map_or((gather, 0i64), |(_, room, _, appeal)| (room, appeal));
        // A pastime is worth the hour it takes and no more. The appeal the body
        // has for the venue tips the island's own leisure score; it never
        // outranks a meal that is due or the night's sleep, because the hours
        // left before the lamp going out are the most it is ever worth.
        let appeal = appeal
            .min(((1260i64.saturating_sub((now % 1440) as i64)) / 2).max(0))
            .max(0) as i32;
        add(Personal, gathering, 45 + noise + a.mood + appeal, None);
        if let Some((j, score)) = self.contact(i) {
            add(Talk, a.room, score, Some(j))
        }
        let best = options.iter().max_by_key(|o| o.score).unwrap().clone();
        let mut trace = format!(
            "hunger {} fatigue {} strain {} duty {} mood {} noise {} avoid cafe {} supplies {}/{} | {:?}",
            a.hunger,
            a.fatigue,
            a.strain,
            p.duty,
            a.mood,
            noise,
            avoid,
            self.s.stock[town.primary],
            self.s.stock[town.backup],
            options
        );
        for (&k, &until) in &a.retry_meal {
            if until > now
                && let Some(service) = self.s.data.objects.get(k)
            {
                trace.push_str(&format!(
                    " | {} unavailable, retry after minute {until}",
                    self.s.data.rooms[service.room].name
                ));
            }
        }
        (best, trace)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missed_counters_are_private_and_expire() {
        let mut sim = Sim::new(42, VILLAGE);
        let town = &sim.s.data.index.towns[0];
        let (main, backup) = (town.primary, town.backup);
        let now = sim.s.clock.now;
        sim.edit(0).hunger = 900;
        sim.edit(0).inventory.fill(0);
        for k in [main, backup] {
            sim.edit(0).retry_meal.insert(k, now + 100);
        }
        assert_ne!(sim.choose(0).0.act, Eat);
        assert!(sim.get(1).retry_meal.is_empty());
        sim.s.clock.now += 100;
        assert_eq!(sim.choose(0).0.act, Eat);
    }
    #[test]
    fn meal_and_work_plans_respond_to_local_supply() {
        let mut sim = Sim::new(42, VILLAGE);
        let town = &sim.s.data.index.towns[0];
        let primary = town.primary;
        let backup = town.backup;
        sim.s.stock[primary] = 0;
        sim.s.stock[backup] = 1;
        sim.edit(0).hunger = 430;
        let (meal, _) = sim.choose(0);
        assert_eq!(meal.act, Eat);
        assert_eq!(meal.to, sim.s.data.objects[backup].room);
        sim.s.stock[primary] = 20;
        sim.s.stock[backup] = 100;
        let (meal, _) = sim.choose(0);
        assert_eq!(meal.act, Eat);
        assert_eq!(meal.to, sim.s.data.objects[backup].room);

        let fish = sim
            .s
            .data
            .resources
            .iter()
            .position(|r| r.name == "groundfish")
            .unwrap();
        let work = sim.s.data.resources[fish].work;
        sim.s.data.people[0].job = work;
        sim.s.data.resolve().unwrap();
        sim.s.clock.now = 600;
        sim.s.stock[primary] = 0;
        {
            let mut agent = sim.edit(0);
            agent.hunger = 0;
            agent.fatigue = 0;
            agent.strain = 0;
            agent.cold = 0;
            agent.mood = 0;
        }
        assert_eq!(sim.choose(0).0.act, Work);
        sim.s.data.resources[fish].kg = sim.s.data.resources[fish].limit / 4;
        assert_ne!(sim.choose(0).0.act, Work);

        let water = sim
            .s
            .data
            .resources
            .iter()
            .position(|r| r.name == "spring water")
            .unwrap();
        let water_work = sim.s.data.resources[water].work;
        sim.s.data.people[0].job = water_work;
        sim.s.data.resolve().unwrap();
        sim.s.inventory[water] = sim.s.data.resources[water].storage_capacity.unwrap();
        assert_ne!(sim.choose(0).0.act, Work);
    }
}
