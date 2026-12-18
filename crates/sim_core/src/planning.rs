//! Read-only utility evaluation for one resident in the current batch.

use super::*;

/// How many of the options weighed at a decision the resident keeps for the observer.
const WEIGHED: usize = 4;

impl Sim {
    /// The plan taken, the score trace, the few options that came closest,
    /// best first, and what the bulletin talked the resident out of, if it
    /// changed the pick: the observer's account of why.
    pub(super) fn choose(&self, i: Id) -> (Plan, String, Vec<Plan>, Option<GaveWay>) {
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
        // A meal in hand, or else one in the larder of the home they are in.
        let packed = self.carried_meal(i).or_else(|| {
            (a.room == p.home && p.machine.is_none())
                .then(|| self.larder_meal(p.home))
                .flatten()
        });
        let mut options = vec![];
        let mut add = |act, to, score, peer| {
            options.push(Plan {
                packed: if act == Eat { packed } else { None },
                errand: None,
                chore: None,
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
                            if bedtime { 270 } else { 250 }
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
        }) + self.work_supply_adjustment_for(i, p.job)
            - (a.money.min(40) / 2) as i32;
        // A day at the far site is only for someone who can last it: fed well
        // enough for the walk out, the shift and the walk back, and home
        // before dark. Otherwise the shift is at the workplace.
        let site = self
            .field_trip(i, p.job)
            .filter(|&field| {
                let out = self.travel_minutes(i, a.room, field);
                let back = self.travel_minutes(i, field, p.home);
                a.hunger as u64 + out + 100 + back < 420
                    && now % 1440 + out + 100 + back < 19 * 60
                    && !(matches!(self.s.data.rooms[field].portal, Portal::Sea)
                        && self.bulletin_warns_of_sea(i, out + 100 + back))
            })
            .unwrap_or(p.job);
        add(Work, site, work, None);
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
        // A station whose own shelf is out of a part the shore depot has is
        // worth the walk over the cape: the keeper sees their own empty shelf,
        // the depot they may enter, and the road they may walk. The run is worth
        // the shift it stands in for and no more, so it is done on the clock the
        // work it frees is done on.
        if p.machine.is_none()
            && (8..17).contains(&hour)
            && now / 1440 % 7 < 5
            && let Some(run) = self.order_offer(i)
            // The walk costs meals like any far trip: only for one fed enough
            // to last out, over and back with the hour at the depot.
            && a.hunger as u64
                + self.travel_minutes(i, a.room, run.depot)
                + self.travel_minutes(i, run.depot, run.station)
                + 60
                < 420
        {
            add(Act::Supply, run.depot, work + 40, None);
        }
        // The same walk walked back, with the part in hand.
        if let Some(to) = self.carry_home(i) {
            add(Act::Supply, to, work + 40, None);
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
            && a.hunger < 175
            // A handful of neighbours is a short list of company: the crew of a
            // station or a hamlet wants the weekend in the larger town more
            // than a village that has everyone it knows around it.
            && noise >= if self.settlement_size(local) < 12 { 30 } else { 39 }
        {
            // A settlement can also visit places that name it as their destination.
            // This lets a hub return visits to the smaller communities it serves.
            let mut destinations = vec![town.visit];
            destinations.extend(towns.iter().enumerate().filter_map(|(id, other)| {
                (id != local && other.visit == local && id != town.visit).then_some(id)
            }));
            let choice = draw(self.s.seed, i, now + 31) as usize % destinations.len();
            towns[destinations[choice]].gather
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
        // A gale blowing at dusk makes people want company: the evening goes
        // to the hall rather than to the walls of a house with the wind in them.
        if self.weather().wind_kmh >= 45
            && (17..21).contains(&hour)
            && local == home
            && p.machine.is_none()
            && a.hunger < 230
            && a.fatigue < 900
        {
            add(Personal, town.gather, 60 + noise + p.social / 4, None);
        }
        if let Some((room, score)) = self.festival_pull(i, local) {
            add(Personal, room, score + noise, None);
        }
        // Return close to when the favor happened, using only the debtor's own
        // memory of the time and place. The creditor may be elsewhere.
        if a.hunger < 230
            && a.fatigue < 900
            && now >= a.last_chat + 115
            && let Some((j, room, _, walk)) = a
                .bonds
                .iter()
                .filter_map(|(&j, b)| {
                    let (room, when) = b.revisit?;
                    if now < when + 1440 || self.s.data.district(room) != local || room == a.room {
                        return None;
                    }
                    let walk = self.travel_minutes(i, a.room, room);
                    let arrival = now + walk;
                    let gap = (arrival % 1440).abs_diff(when % 1440);
                    (gap.min(1440 - gap) <= 60).then_some((j, room, when, walk))
                })
                .min_by_key(|&(_, _, when, _)| when)
        {
            add(
                Personal,
                room,
                44 + p.community / 2 + p.duty / 4 + noise / 2 - (walk / 5) as i32,
                Some(j),
            );
        }
        if let Some((j, score)) = self.contact(i) {
            add(Talk, a.room, score, Some(j))
        }
        // A small adventure or task, weighed beside the pastime: the same
        // hour, the same body, the same noise.
        if let Some((k, room, appeal)) = self.errand_offer(i) {
            options.push(Plan {
                packed: None,
                act: Personal,
                to: room,
                score: 45 + noise + a.mood + appeal - if a.room == room { 0 } else { 6 },
                peer: None,
                errand: Some(k),
                chore: None,
            });
        }
        // An everyday chore: the floor, the dishes, the larder, a pot to
        // borrow, whatever the home and the hands say wants doing.
        if let Some(o) = self.chore_offer(i) {
            options.push(Plan {
                packed: None,
                errand: None,
                chore: Some(o.chore),
                act: Personal,
                to: o.room,
                peer: o.peer,
                score: o.score - if a.room == o.room { 0 } else { 6 },
            });
        }
        let unheeded = options
            .iter()
            .enumerate()
            .max_by_key(|&(k, o)| (o.score, std::cmp::Reverse(k)))
            .map(|(k, _)| k)
            .unwrap();
        self.heed_illness(i, &mut options);
        let outlook = self.heed_bulletin(i, &mut options);
        let chosen = options
            .iter()
            .enumerate()
            .max_by_key(|&(k, o)| (o.score, std::cmp::Reverse(k)))
            .map(|(k, _)| k)
            .unwrap();
        let best = options[chosen].clone();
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
        let gave_way = outlook
            .filter(|_| chosen != unheeded)
            .map(|(wind_kmh, limit)| GaveWay {
                act: options[unheeded].act,
                to: options[unheeded].to,
                wind_kmh,
                limit,
            });
        let mut weighed = options.clone();
        weighed.sort_by_key(|o| std::cmp::Reverse(o.score));
        let mut seen = vec![];
        weighed.retain(|o| {
            let key = (o.act, o.to, o.peer, o.errand, o.chore);
            let fresh = !seen.contains(&key);
            seen.push(key);
            fresh
        });
        weighed.truncate(WEIGHED);
        (best, trace, weighed, gave_way)
    }

    /// Where the bulletin changes the ferry's worth to this resident: a
    /// crossing the bulletin expects the wind to suspend is not worth setting
    /// out for, and a resident on the far shore with a gale expected within
    /// five hours wants to be home before it. Returns the forecast wind and
    /// the ferry's limit when it applied.
    fn heed_bulletin(&self, i: Id, options: &mut [Plan]) -> Option<(u64, u64)> {
        let a = self.get(i);
        // Only a resident who has heard the current bulletin plans by it.
        if a.heard < self.bulletin_issued() || self.ignores_bulletin(i) {
            return None;
        }
        let home = self.s.data.people[i].home;
        let now = self.s.clock.now;
        let local = self.s.data.district(a.room);
        let mut used = None;
        for o in options.iter_mut() {
            // A meal that is due is never worth less for the wind. Measured over
            // a month, beating the gale home on a hungry stomach left 73 unmet
            // meals against 6 when only the well fed hurry.
            if o.act == Eat {
                continue;
            }
            // Going home to rest, or to bed after dark, is never worth less for
            // the wind, and the well fed hurry to it.
            let home_bound = o.to == home
                && self.s.data.district(home) != local
                && (o.act == Rest || o.act == Sleep && !(6..18).contains(&(now % 1440 / 60)));
            if home_bound && a.hunger >= HOME_HUNGER {
                continue;
            }
            let homeward = home_bound;
            if self.s.data.district(o.to) == local && !homeward {
                continue;
            }
            let Some((depart, limit)) = self.ferry_leg(i, a.room, o.to) else {
                continue;
            };
            if homeward {
                if let Some(t) = self.expected_gale(i, depart, now + 300, limit) {
                    o.score += 60;
                    used = Some((self.believed_wind(i, t), limit));
                }
            } else if let Some(t) = self.expected_gale(i, depart, depart, limit) {
                o.score -= 70;
                used = Some((self.believed_wind(i, t), limit));
            }
        }
        used
    }

    /// How many residents call this settlement home.
    fn settlement_size(&self, town: Id) -> usize {
        let d = &self.s.data;
        d.people
            .iter()
            .filter(|p| p.machine.is_none() && d.district(p.home) == town)
            .count()
    }

    /// The minute the resident would board the ferry on the way to `to`, and
    /// the wind that ferry will not sail in.
    fn ferry_leg(&self, i: Id, from: Id, to: Id) -> Option<(Minute, u64)> {
        let (mut at, mut t) = (from, self.s.clock.now);
        for next in self.s.data.route_for(i, from, to)? {
            if let Some(ferry) = self.s.data.ferry_between(at, next) {
                return Some((t, self.s.data.ferry_max_wind(ferry)));
            }
            t += self.paced_minutes(i, self.leg_minutes(at, next));
            at = next;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_forecast_gale_keeps_a_resident_ashore_and_sends_a_visitor_home() {
        let mut sim = Sim::new(42, VILLAGE);
        let ferry = crate::tests::room(&sim.s.data, "bay-ferry");
        sim.s.data.rooms[ferry].ferry.as_mut().unwrap().max_wind_kmh = 0;
        let home = sim.s.data.people[0].home;
        let local = sim.s.data.district(home);
        let away = sim
            .s
            .data
            .index
            .towns
            .iter()
            .position(|t| sim.s.data.district(t.gather) != local)
            .map(|k| sim.s.data.index.towns[k].gather)
            .unwrap();
        crate::tests::relocate(&mut sim, 0, away);
        {
            let a = sim.edit(0);
            a.hunger = 0;
            a.fatigue = 700;
            a.mood = 200;
        }
        // The bulletin cannot promise calm against a ferry that sails in no wind.
        let option = |act, to| Plan {
            packed: None,
            errand: None,
            chore: None,
            act,
            to,
            peer: None,
            score: 0,
        };
        let mut options = [option(Rest, home), option(Personal, away)];
        let (wind, limit) = sim.heed_bulletin(0, &mut options).unwrap();
        assert!(wind > limit);
        assert_eq!(
            options[0].score, 60,
            "the one at the far shore hurries home"
        );
        // A resident ashore at home does not cross for pleasure.
        let mut ashore = Sim::new(42, VILLAGE);
        ashore.s.data.rooms[ferry]
            .ferry
            .as_mut()
            .unwrap()
            .max_wind_kmh = 0;
        let mut options = [option(Personal, away), option(Rest, home)];
        assert!(ashore.heed_bulletin(0, &mut options).is_some());
        assert_eq!(options[0].score, -70);
        assert_eq!(options[1].score, 0);
        // A hungry visitor is not sent home by the same bulletin.
        sim.edit(0).hunger = 400;
        let mut options = [option(Rest, home)];
        assert!(sim.heed_bulletin(0, &mut options).is_none());
        // Where the ferry sails in any wind the bulletin changes nothing.
        let mut calm = Sim::new(42, VILLAGE);
        crate::tests::relocate(&mut calm, 0, away);
        calm.edit(0).hunger = 0;
        assert!(calm.choose(0).3.is_none());
    }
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
        let (plan, trace, _, _) = sim.choose(0);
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
        let (plan, trace, _, _) = sim.choose(0);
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
        sim.s.rebase_food();
        assert_eq!(sim.choose(0).0.to, first.to);
        crate::tests::relocate(&mut sim, 0, first.to);
        assert_ne!(sim.choose(0).0.to, first.to);
    }
    #[test]
    fn a_counter_meal_can_win_against_sleep_to_cover_a_long_morning_walk() {
        // Recreate a choice the year-scale experiment produced at the Reach counter.
        let mut sim = Sim::new(42, VILLAGE);
        let resident = 65;
        let room = sim
            .s
            .data
            .objects
            .iter()
            .find(|counter| counter.key == "reach-main")
            .unwrap()
            .room;
        sim.s.clock.now = 4363;
        crate::tests::relocate(&mut sim, resident, room);
        let agent = sim.edit(resident);
        agent.inventory.fill(ItemStack::default());
        agent.fatigue = 1039;
        agent.hunger = 165;
        let (plan, trace, _, _) = sim.choose(resident);
        assert_eq!(
            (plan.act, plan.to, plan.packed),
            (Eat, room, None),
            "{trace}"
        );

        sim.edit(resident).hunger = 0;
        assert_eq!(sim.choose(resident).0.act, Sleep);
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
        sim.s.rebase_food();
        sim.s.stock[backup] = 1;
        sim.s.rebase_food();
        sim.edit(0).hunger = 430;
        let (meal, _, _, _) = sim.choose(0);
        assert_eq!(meal.act, Eat);
        assert_eq!(meal.to, sim.s.data.objects[backup].room);
        sim.s.stock[primary] = 20;
        sim.s.rebase_food();
        sim.s.stock[backup] = 100;
        sim.s.rebase_food();
        let (meal, _, _, _) = sim.choose(0);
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
        sim.s.rebase_food();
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
/// Hunger above which nobody cuts the evening short to beat the wind home.
const HOME_HUNGER: i32 = 120;
