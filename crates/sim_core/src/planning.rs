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
        // They can see a thin counter in front of them, not the exact
        // supplies at two distant establishments.
        let service = if self.s.data.index.counters[a.room] == Some(preferred)
            && self.s.stock[preferred] <= self.s.data.index.diners[local] / 2
        {
            if preferred == town.primary {
                town.backup
            } else {
                town.primary
            }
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
        let packed = self.carried_meal(i);
        let mut options = vec![];
        let mut add = |act, to, score, peer| {
            options.push(Plan {
                packed: if act == Eat { packed } else { None },
                act,
                to,
                score: score - if a.room == to { 0 } else { 6 },
                peer,
            })
        };
        if p.machine.is_none() {
            let bedtime = a.fatigue > 1030 || !(6..22).contains(&hour) && a.fatigue > 650;
            add(
                Sleep,
                p.home,
                if bedtime { 350 } else { a.fatigue / 12 },
                None,
            );
            if let Some(item) = packed {
                // Prefer a full portion, but don't buy a second meal just
                // because the one in hand is a little larger than needed.
                let due = a.hunger >= self.s.data.items[item].hunger
                    || (bedtime
                        && a.hunger + self.s.data.bodies[p.body].sleep as i32 / 3 + 25 > 430);
                add(Eat, a.room, a.hunger / 2 + if due { 270 } else { 0 }, None);
            } else if !waiting(service) {
                let counter = &self.s.data.objects[service];
                // Leave enough margin to finish breakfast after a full night's sleep.
                let body = &self.s.data.bodies[p.body];
                let mut overnight = body.sleep / 3 + counter.minutes;
                if bedtime {
                    overnight += self.travel_minutes(i, a.room, p.home)
                        + self.travel_minutes(i, p.home, counter.room);
                }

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
        }) + self.work_supply_adjustment_for(i, p.job);
        add(Work, p.job, work, None);
        // A bench that cannot be worked for want of a material is worth the
        // walk to the room the material lies in. The resident sees their own
        // bench, the store their own work fills, and the rooms they may enter;
        // a fetch is worth the work it unblocks and no more, so it is done on
        // the clock the work it frees is done on.
        if p.machine.is_none()
            && (8..17).contains(&hour)
            && now / 1440 % 7 < 5
            && let Some(asked) = self.material_request(i)
        {
            add(Act::Fetch, asked.from, work + 45, None);
        }
        add(Rest, p.home, a.strain / 3 + a.cold + a.fatigue / 23, None);
        // What the resident does for the pleasure of it. The island has always
        // known this hour: a body with nothing on hand goes to the room it
        // likes, and the day's noise and the resident's own mood decide which.
        // A pastime the content writes a venue for is the same hour spent
        // there, and its appeal is the body's own; the walk to it is the
        // island's, so the body that goes abroad works up an appetite.
        let gather = if self.agents.len() >= VILLAGE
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
        // Look where the favor happened. The creditor may be elsewhere.
        if (17..21).contains(&hour)
            && a.hunger < 230
            && a.fatigue < 900
            && now >= a.last_chat + 115
            && let Some((j, room, _)) = a
                .bonds
                .iter()
                .filter_map(|(&j, b)| {
                    let (room, when) = b.revisit?;
                    (now >= when + 1440 && self.s.data.district(room) == local && room != a.room)
                        .then_some((j, room, when))
                })
                .min_by_key(|&(_, _, when)| when)
        {
            add(
                Personal,
                room,
                44 + p.community / 2 + p.duty / 4 + noise / 2,
                Some(j),
            );
        }
        if let Some((j, score)) = self.contact(i) {
            add(Talk, a.room, score, Some(j))
        }
        let best = options.iter().max_by_key(|o| o.score).unwrap().clone();
        let mut trace = format!(
            "hunger {} fatigue {} strain {} duty {} mood {} noise {} avoid cafe {} local counter {:?} | {:?}",
            a.hunger,
            a.fatigue,
            a.strain,
            p.duty,
            a.mood,
            noise,
            avoid,
            self.s.data.index.counters[a.room].map(|k| self.s.stock[k]),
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
    fn packed_food_does_not_pull_a_hungry_visitor_across_the_ferry() {
        let mut sim = Sim::new(42, VILLAGE);
        let data = &sim.s.data;
        let local = data.index.towns[data.district(data.people[0].home)].visit;
        let room = data.index.towns[local].gather;
        let meal = data
            .items
            .iter()
            .position(|m| m.category == "meal")
            .unwrap();
        crate::tests::relocate(&mut sim, 0, room);
        let a = sim.edit(0);
        a.inventory[meal].count = 1;
        a.hunger = 390;
        let plan = sim.choose(0).0;
        assert_eq!(plan.act, Eat);
        assert_eq!(plan.to, room);
        assert_eq!(plan.packed, Some(meal));
        sim.run_plan(0, plan);
        let end = sim.get(0).end;
        sim.advance(end);
        assert_eq!(sim.get(0).inventory[meal].count, 0);
        assert!(
            sim.state()
                .events
                .iter()
                .any(|e| e.actor == 0 && e.room == room && e.kind == "use")
        );
    }
    #[test]
    fn a_portion_in_hand_is_the_only_meal_its_carrier_is_offered() {
        // A portion in hand cancels the counter offer. Offering the counter
        // beside it was measured on this tree: the seed-42 month went from 6
        // unmet hunger checks to 14 and the year from 247 checks and 98 episodes
        // to 391 and 160, with 1,783 more ferry departures suspended by wind,
        // while the portion was still spent mid-morning at hunger 238 against a
        // line of 430 and every check landed on a day with no portion wrapped
        // yet. See docs/investigations/hunger-counter-2026-12-17.md.
        let mut sim = Sim::new(42, VILLAGE);
        let (meal, relief, overnight) = {
            let data = &sim.s.data;
            let meal = data
                .items
                .iter()
                .enumerate()
                .filter(|(_, m)| m.category == "meal")
                .max_by_key(|(_, m)| m.hunger)
                .unwrap()
                .0;
            let body = &data.bodies[data.people[0].body];
            let town = &data.index.towns[data.district(data.people[0].home)];
            (
                meal,
                data.items[meal].hunger,
                (body.sleep / 3 + data.objects[town.primary].minutes) as i64,
            )
        };
        // An evening that already owes a breakfast: the full portion in hand is
        // a minute short of being due, while a counter meal across the night is.
        let hunger = (0..relief)
            .rev()
            .find(|&h| i64::from(h) + overnight > 430)
            .expect("an evening that owes a breakfast");
        let room = sim.get(0).room;
        {
            let a = sim.edit(0);
            a.inventory.fill(ItemStack::default());
            a.inventory[meal].count = 1;
            (a.hunger, a.fatigue, a.strain, a.cold, a.mood) = (hunger, 0, 0, 0, 0);
        }
        let (plan, trace) = sim.choose(0);
        assert_eq!(
            (plan.act, plan.packed, plan.to),
            (Eat, Some(meal), room),
            "{trace}"
        );
        assert_eq!(
            trace.matches("act: Eat").count(),
            1,
            "a portion in hand leaves the counter off the offer: {trace}"
        );
        // Empty the same hands and the breakfast the evening owes is offered.
        sim.edit(0).inventory.fill(ItemStack::default());
        let (plan, trace) = sim.choose(0);
        assert_eq!((plan.act, plan.packed), (Eat, None), "{trace}");
        assert_ne!(plan.to, room, "{trace}");
        assert_eq!(trace.matches("act: Eat").count(), 1, "{trace}");
    }
    #[test]
    fn lunch_from_an_owned_bag_uses_no_service_even_at_an_empty_counter() {
        let (mut s, mut people) = Sim::initial_state(42, VILLAGE);
        let counter = s.data.index.towns[0].primary;
        let room = s.data.objects[counter].room;
        s.stock[counter] = 0;
        let bag = s
            .data
            .containers
            .iter()
            .position(|c| c.owner == Some(0))
            .unwrap();
        let meal = s
            .data
            .items
            .iter()
            .position(|m| m.key == "pantry-bread")
            .unwrap();
        let relief = s.data.items[meal].hunger;
        s.container_inventory[bag][meal].count = 1;
        people[0].room = room;
        people[0].target = room;
        people[0].hunger = 390;
        let mut sim = Sim::restore(s, people).unwrap();
        let plan = sim.choose(0).0;
        assert_eq!(plan.packed, Some(meal));
        assert!(sim.reason(0, &plan).is_empty());
        sim.run_plan(0, plan);
        assert_eq!(sim.container_item_count(bag, meal), Some(0));
        assert_eq!(sim.get(0).seat, None);
        let (s, people) = sim.snapshot();
        let mut sim = Sim::restore(s, people).unwrap();
        assert_eq!(sim.occupied_seats()[counter], 0);
        sim.advance(25);
        assert_eq!(sim.get(0).inventory[meal].count, 0);
        assert_eq!(sim.get(0).hunger, 390 + 25 - relief);
        assert_eq!(sim.state().stock[counter], 0);
        assert!(sim.state().events.iter().any(|e| e.actor == 0
            && matches!(
                e.payload,
                Payload::Activity {
                    act: Eat,
                    object: None,
                    ..
                }
            )));
        sim.check();
    }
    #[test]
    fn distant_stock_does_not_change_a_private_meal_decision() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.edit(0).hunger = 390;
        let first = sim.choose(0).0;
        let counter = sim.s.data.counter(first.to);
        sim.s.stock[counter] = 0;
        assert_eq!(sim.choose(0).0.to, first.to);
        crate::tests::relocate(&mut sim, 0, first.to);
        assert_ne!(sim.choose(0).0.to, first.to);
    }
    #[test]
    fn missed_counters_are_private_and_expire() {
        let mut sim = Sim::new(42, VILLAGE);
        let town = &sim.s.data.index.towns[0];
        let (main, backup) = (town.primary, town.backup);
        let now = sim.s.clock.now;
        sim.edit(0).hunger = 900;
        sim.edit(0).inventory.fill(ItemStack::default());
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
        let sim_room = sim.s.data.objects[primary].room;
        crate::tests::relocate(&mut sim, 0, sim_room);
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
            let agent = sim.edit(0);
            agent.hunger = 0;
            agent.fatigue = 0;
            agent.strain = 0;
            agent.cold = 0;
            agent.mood = 0;
        }
        assert_eq!(sim.choose(0).0.act, Work);
        sim.s.resources[fish].source = sim.s.data.resources[fish].limit / 4;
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
        sim.s.resources[water].stored = sim.s.data.resources[water].storage_capacity.unwrap();
        assert_ne!(sim.choose(0).0.act, Work);
    }
}
