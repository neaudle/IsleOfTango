//! Commit plans, reserve capacity and apply elapsed activity effects.

use super::planning::{WORK_END, WORK_START};
use super::*;

impl Sim {
    pub(super) fn fatigue_after(fatigue: i32, act: Act, d: i32) -> i32 {
        if act == Rest {
            (fatigue - d / 2).max(0)
        } else {
            fatigue + d
        }
    }
    pub(super) fn start(&mut self, i: Id, act: Act, target: Id, d: u64) {
        let now = self.s.clock.now;
        // A body that moves slowly is simply further from everywhere.
        let d = if act == Travel {
            self.paced_minutes(i, d)
        } else {
            d
        };
        if act == Travel && self.get(i).room != target {
            self.return_tools(i, self.get(i).room);
        }
        let session = if act == Personal {
            self.leisure_offer(i)
                .filter(|(_, room, ..)| *room == target)
                .map(|(h, ..)| h)
        } else {
            None
        };
        self.edit(i).session = session;
        self.s.clock.schedule(now + d, i);
        let a = self.edit(i);
        a.partner = None;
        a.start = now;
        a.end = now + d;
        a.act = act;
        a.target = target;
    }
    pub(super) fn finish(&mut self, i: Id) {
        let a = self.get(i);
        let (act, old, to, d) = (a.act, a.room, a.target, (a.end - a.start) as i32);
        assert_eq!(a.end, self.s.clock.now);
        if act == Travel {
            self.traffic(old, to);
            self.reserved[to] -= 1;
            if let Some(ferry) = self.s.data.ferry_between(old, to) {
                self.ferry_reserved[ferry] -= 1;
            }
            assert!(self.present[old].remove(&i) && self.present[to].insert(i))
        }
        let service = self.get(i).seat.map(|_| self.s.data.counter(old));
        if let Some(k) = service {
            self.seats[k] -= 1;
            self.edit(i).seat = None;
        }
        let p = &self.s.data.people[i];
        let machine = p.machine.is_some();
        let temp = self.temperature(to);
        let ideal = self.s.data.bodies[p.body].ideal;
        if act != Wake {
            self.s.stats.completed += 1;
        }
        // The seated serving was paid for on entry. Packing costs another serving.
        let mut relief = None;
        if act == Eat {
            if let Some(k) = service {
                let menu = &self.s.data.objects[k].resolved_meals;
                relief = Some(i32::MAX);
                if !menu.is_empty() {
                    // A dish is cooked from the day's harvest, so a cook reaches for
                    // it in proportion to how well stocked its scarcest ingredient is.
                    // Pantry fare is always at hand (weight 2), and nothing is ever off the menu.
                    let weight = |m: Id| {
                        self.s.data.items[m]
                            .resolved_ingredients
                            .iter()
                            .map(|&r| {
                                let limit = self.s.data.resources[r].limit;
                                (self.s.resources[r].source * 4 / limit.max(1)).min(3) as u64 + 1
                            })
                            .min()
                            .unwrap_or(2)
                    };
                    let total: u64 = menu.iter().map(|&m| weight(m)).sum();
                    let mut pick = draw(self.s.seed, i, self.s.clock.now) as u64 % total;
                    let item = *menu
                        .iter()
                        .find(|&&m| {
                            let w = weight(m);
                            let hit = pick < w;
                            pick = pick.saturating_sub(w);
                            hit
                        })
                        .unwrap();
                    let food = &self.s.data.items[item];
                    let note = format!("Ate {} at {}", food.name, self.s.data.rooms[old].name);
                    self.log(
                        i,
                        "items",
                        "ate",
                        None,
                        note,
                        Payload::Item {
                            item,
                            container: None,
                            quantity: 1,
                            used: true,
                        },
                        vec![],
                    );
                    let food = &self.s.data.items[item];
                    relief = Some(food.hunger);
                    let reserve = self.s.data.index.diners[self.s.data.district(old)] / 2;
                    // Before a shift even someone without a bag can carry
                    // one wrapped portion. A bag lets them pack at other times.
                    let capacity = self.carried_capacity(i);
                    let (open, work) = self.workday(i);
                    let now = self.s.clock.now % 1440;
                    // The hours a portion is wrapped for are the hours the resident is
                    // put to work in, not the shift they were written into: a shift that
                    // opens in the small hours has no counter serving in front of it, and
                    // a shift that runs past the island's working day is met at the last
                    // hour of it. The written opening still decides that there is a shift.
                    let start = open.max(WORK_START).min(WORK_END);
                    let before_work = work > 0
                        && now <= start
                        && start - now <= 180
                        && self.s.clock.now / 1440 % 7 < 5;
                    if self.s.stock[k] > reserve
                        && self.carried_meal(i).is_none()
                        && self.get(i).inventory[item].count < food.stack
                        && self.personal_item_count(i) < capacity.max(usize::from(before_work))
                    {
                        let note =
                            format!("Packed {} at {}", food.name, self.s.data.rooms[old].name);
                        self.s.stock[k] -= 1;
                        self.edit(i).inventory[item].count += 1;
                        self.s.stats.item_taken += 1;
                        self.log(
                            i,
                            "items",
                            "packed",
                            None,
                            note,
                            Payload::Item {
                                item,
                                container: None,
                                quantity: 1,
                                used: false,
                            },
                            vec![],
                        );
                    }
                }
            } else if let Some(item) = self.edit(i).packed.take() {
                relief = Some(self.consume_meal(i, item).expect("reserved meal"));
            }
        }
        {
            let a = self.edit(i);
            a.room = to;
            *a.counts.entry(act).or_default() += 1;
            if act != Wake {
                if !machine {
                    a.hunger += if act == Sleep { d / 3 } else { d };
                }
                // A break eases fatigue without replacing a night of sleep.
                a.fatigue = Self::fatigue_after(a.fatigue, act, d);
                a.cold = (temp - ideal).abs();
                a.strain = (a.strain
                    + match act {
                        Work | Travel | Assist => d,
                        Rest | Service | Sleep => -3 * d,
                        _ => -d / 2,
                    })
                .max(0);
                if let Some(hunger) = relief {
                    a.hunger = a.hunger.saturating_sub(hunger).max(0);
                }
                if matches!(act, Sleep | Service) {
                    a.fatigue = 0
                }
                if a.hunger > 430 {
                    a.hungry += 1
                }
                a.mood = (a.mood * 9 + a.emotion * 3) / 10;
                a.emotion /= 2;
            }
        }
        // What the minutes just spent leave behind in the hands, in the skill,
        // and in the belief in it. A trade is only ever added to; the belief
        // moves both ways, and it is the leisure of the day that builds it.
        let session = self.edit(i).session.take();
        let family = if machine || act == Wake {
            None
        } else if act == Personal {
            session.map(|k| self.s.data.hobby(k).domain_index)
        } else {
            self.work_domain(i).map(|d| d.index())
        };
        if let Some(family) = family {
            let builds = family;
            match act {
                Work | Service | Assist => {
                    self.practise(i, builds, d as u64);
                    self.mastery(i, builds, d as u64, false);
                }
                Personal => {
                    self.take_up(i, builds, d as u64);
                    self.mastery(i, builds, d as u64, true);
                    self.practise(i, builds, d as u64 / 4);
                }
                _ => self.decay(i, builds, d as u64),
            }
            for other in Domain::ALL {
                if other.index() != family {
                    self.neglect(i, other.index(), d as u64);
                }
            }
        }
        // What the minutes of a pastime leave behind is the heart, and the
        // reach of the body for it: the weather, the warmth of the room and the
        // crowd all decide what the minutes were worth. Tiredness is not among
        // it: the island takes the tiredness out of a body in its sleep, and
        // the body that is tired goes to bed.
        if !machine {
            if let Some(hobby) = session {
                let (name, mood) = {
                    let h = self.s.data.hobby(hobby);
                    (h.name.clone(), h.mood)
                };
                let at_venue = self
                    .s
                    .data
                    .hobby(hobby)
                    .venue_room
                    .iter()
                    .any(|&venue| venue == to);
                let body = &self.s.data.bodies[self.s.data.people[i].body];
                let (warm, reach, ideal) = (body.warm, body.reach, body.ideal);
                let wet = self.weather().precip && self.s.data.rooms[to].outdoor;
                // A room that warms the body is a room worth sitting in; a room
                // that chills it is a room the body pays for.
                let chill = (ideal + warm - self.temperature(to)).max(0);
                let crowd = self.present[to].len().min(6) as i32;
                // What the pastime does to the heart is the island's own
                // arithmetic: it moves the emotion of the day, which the
                // resident's mood follows and forgets in its own time. A lift
                // written straight into the mood would feed the score the next
                // pastime is chosen on, and the island would spend its whole
                // day on pastimes and forget to eat.
                let lift = mood as i32 * d / 60 * (100 + 5 * crowd) / 100;
                let cost = (if wet { 16 * d / 60 } else { 0 }
                    + if at_venue { 0 } else { 5 * d / 60 }
                    + chill * d / 120
                    + if reach < 70 { 6 * d / 60 } else { 0 }) as i32;
                self.edit(i).emotion = (self.get(i).emotion + lift - cost).clamp(-1000, 1000);
                self.log(
                    i,
                    "leisure",
                    "leisure",
                    None,
                    format!("{name} at the {}", self.s.data.rooms[to].name),
                    Payload::Activity {
                        act,
                        object: None,
                        hobby: Some(hobby),
                        precip: wet,
                    },
                    vec![],
                );
                self.record_visit(i, lift - cost);
            }
        }
        self.log(
            i,
            "activity",
            "complete",
            None,
            format!("{act:?}"),
            Payload::Activity {
                act,
                object: service,
                hobby: session,
                precip: self.weather().precip,
            },
            vec![],
        );
        if self.s.data.district(old) != self.s.data.district(to) {
            self.s.stats.crossings += 1;
        }
        self.expire_trial(i);
        if act == Work {
            self.apprentice(i, to, d as u64);
            self.complete_work(i, to);
            // The work takes its tool with it, if the tool is in the room's
            // cabinet and the resident's hands are empty of it.
            self.borrow_tool(i, to);
        }
        if self.s.data.primary(to) && act == Travel {
            self.observe(i)
        }
    }
    fn paced_minutes(&self, i: Id, duration: Minute) -> Minute {
        (duration * 100 / self.s.data.bodies[self.s.data.people[i].body].pace.max(25) as u64).max(1)
    }

    pub(super) fn travel_minutes(&self, i: Id, mut from: Id, to: Id) -> Minute {
        let mut total = 0;
        for next in self.s.data.route_for(i, from, to).unwrap_or_default() {
            total += self.paced_minutes(i, self.leg_minutes(from, next));
            from = next;
        }
        total
    }

    /// Unscaled duration of a permitted leg, before applying a resident's pace.
    pub(super) fn leg_minutes(&self, here: Id, next: Id) -> Minute {
        let r = &self.s.data.rooms[next];
        let src = &self.s.data.rooms[here];
        let ferry = self.s.data.ferry_between(here, next);
        if self.s.data.district(next) != self.s.data.district(here) {
            36 + ferry.map_or(0, |ferry| {
                if self.weather().fog {
                    self.s.data.ferry_fog_delay(ferry)
                } else {
                    0
                }
            })
        } else {
            self.walk_minutes(here, next).unwrap_or_else(|| {
                (((r.x - src.x).abs() + (r.y - src.y).abs() + 30.0 * (r.z - src.z).abs()) / 70.0
                    + 1.0) as u64
            })
        }
    }

    pub(super) fn run_plan(&mut self, i: Id, plan: Plan) {
        let current_end = self.get(i).end;
        self.s.clock.queue.remove(&(current_end, i));
        let here = self.get(i).room;
        let p = &self.s.data.people[i];
        let to = plan.to;
        if here != to {
            let Some(path) = self.s.data.route_for(i, here, to) else {
                return self.fail(i, "no permitted route");
            };
            let next = path[0];
            let r = &self.s.data.rooms[next];
            let ferry = self.s.data.ferry_between(here, next);
            let weather = self.weather();
            if let Some(ferry) = ferry {
                if weather.wind_kmh > self.s.data.ferry_max_wind(ferry) {
                    let delay = 180 - self.s.clock.now % 180;
                    return self.fail_after(i, "ferry suspended by wind", delay);
                }
                if self.ferry_reserved[ferry] >= self.s.data.ferry_capacity(ferry) {
                    return self.fail(i, "ferry at capacity");
                }
            }
            if self.present[next].len() + self.reserved[next] >= r.capacity {
                return self.fail(i, "full room");
            }
            let d = self.leg_minutes(here, next);
            self.reserved[next] += 1;
            if let Some(ferry) = ferry {
                self.ferry_reserved[ferry] += 1;
            }
            self.edit(i).plan = Some(plan);
            self.start(i, Travel, next, d);
            return;
        }
        if plan.act == Personal
            && let Some(j) = plan.peer
            && let Some(origin) = self.get(i).bonds[&j].favor_event
        {
            self.edit(i).bonds.get_mut(&j).unwrap().revisit = None;
            let available = self.present[here].contains(&j) && self.available(j);
            self.log(
                i,
                "social",
                "revisit",
                Some(j),
                format!("looking to repay #{origin}, available {available}"),
                Payload::Revisit { origin, available },
                vec![origin],
            );
            if available {
                return self.talk(i, j);
            }
            self.start(i, Personal, here, 30);
            return;
        }
        let d = match plan.act {
            Service => {
                assert!(p.machine.is_some() && here == p.home);
                90
            }
            Sleep => self.s.data.bodies[p.body].sleep,
            Work => {
                assert_eq!(here, p.job);
                100
            }
            Rest => 50,
            // A pastime lasts the hours the day leaves over, and no more: a
            // body that has to be at the mill at six goes home at ten.
            Personal => self
                .leisure_offer(i)
                .filter(|(_, room, _, _)| *room == to)
                .map_or(65, |(_, _, minutes, _)| minutes.clamp(45, 240) as u64),
            Eat => {
                if plan.packed.is_some() || self.s.data.index.counters[here].is_none() {
                    // Legacy v3 plans for home meals have no item ID.
                    let Some(item) = plan.packed.or_else(|| self.carried_meal(i)) else {
                        return self.fail(i, "no carried meal");
                    };
                    if self.get(i).inventory[item].count == 0
                        && let Some(k) = self.bag_with(i, item)
                    {
                        self.take_item_from_container(i, item, k);
                    }
                    if self.s.data.items[item].category != "meal"
                        || self.get(i).inventory[item].count == 0
                    {
                        return self.fail(i, "no carried meal");
                    }
                    self.edit(i).packed = Some(item);
                    25
                } else {
                    let k = self.s.data.counter(here);
                    let obj = &self.s.data.objects[k];
                    assert_eq!(obj.room, here);
                    if self.s.data.primary(here) && self.closed(self.s.data.district(here)) {
                        self.observe(i);
                        self.defer_counter(i, k);
                        return self.fail(i, "counter closed");
                    }
                    if self.seats[k] >= obj.slots || self.s.stock[k] == 0 {
                        if self.s.stock[k] == 0 {
                            self.defer_counter(i, k);
                        }
                        return self.fail(i, "no seat or meal");
                    }
                    let minutes = obj.minutes;
                    let taken: BTreeSet<_> = self.present[here]
                        .iter()
                        .filter_map(|&j| self.get(j).seat)
                        .collect();
                    let slot = (0..obj.slots).find(|s| !taken.contains(s)).unwrap();
                    self.edit(i).seat = Some(slot);
                    self.s.stock[k] -= 1;
                    self.seats[k] += 1;
                    minutes
                }
            }
            Talk => return self.talk(i, plan.peer.unwrap()),
            _ => unreachable!(),
        };
        self.start(i, plan.act, to, d)
    }
    fn defer_counter(&mut self, i: Id, k: Id) {
        let now = self.s.clock.now;
        let until = now + 90 + draw(self.s.seed, i, now) % 61;
        self.edit(i).retry_meal.insert(k, until);
    }
    pub(super) fn fail(&mut self, i: Id, reason: &str) {
        self.fail_after(i, reason, 8)
    }
    fn fail_after(&mut self, i: Id, reason: &str, delay: u64) {
        self.s.stats.failed += 1;
        self.log(
            i,
            "activity",
            "failed",
            None,
            reason.into(),
            Payload::Failure,
            vec![],
        );
        self.start(i, Wait, self.get(i).room, delay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{relocate, room};
    #[test]
    fn vertical_and_locked() {
        let mut sim = Sim::new(42, 15);
        let d = &sim.s.data;
        assert_eq!(d.route(12, 0, 12).unwrap(), [8, 0]);
        assert!(d.route(0, 10, 12).is_none());
        assert!(d.route(0, 13, 12).is_none());
        for m in 360..1440 {
            sim.advance(m);
            let pos = sim.position(14);
            if pos.xyz[2] > 0. && pos.xyz[2] < 4. {
                assert_eq!(pos.xyz[0], 260.125);
                return;
            }
        }
        panic!("no stair use")
    }
    #[test]
    fn diners_keep_their_seats_after_departure_and_restore() {
        let mut sim = Sim::new(42, VILLAGE);
        for minute in 1..2880 {
            let prior: Vec<_> = (0..VILLAGE)
                .filter_map(|i| {
                    let a = sim.get(i);
                    a.seat.map(|slot| (i, a.room, slot, a.end))
                })
                .collect();
            sim.advance(minute);
            for &(i, room, slot, end) in &prior {
                if end > minute
                    && prior
                        .iter()
                        .any(|&(_, r, s, t)| r == room && s < slot && t == minute)
                {
                    assert_eq!(sim.get(i).seat, Some(slot));
                    let (state, agents) = sim.snapshot();
                    let copy = Sim::restore(state.clone(), agents.clone()).unwrap();
                    assert_eq!(copy.get(i).seat, Some(slot));
                    let mut invalid = agents;
                    invalid[i].seat = Some(usize::MAX);
                    assert!(Sim::restore(state, invalid).is_err());
                    return;
                }
            }
        }
        panic!("no overlapping meals")
    }
    #[test]
    fn a_shift_that_opens_before_dawn_is_worked_in_the_islands_own_hours() {
        // Every inhabitant is written into the tide shift, which opens at half past
        // four in the morning. The island calls for work between eight and five, and
        // no counter serves at half past three, so the hours a portion is wrapped for
        // used to fall while the island was asleep: whoever ate on the far side of the
        // ferry set out for the day with nothing in hand. The written opening stands,
        // because it is the shift that says the day has a shift to keep.
        let sim = Sim::new(42, VILLAGE);
        let (open, minutes) = sim.workday(0);
        assert_eq!((open, minutes), (270, 390), "the tide shift opens at 04:30");
        let hours = crate::planning::WORK_START / 60..crate::planning::WORK_END / 60;
        assert!(
            open < crate::planning::WORK_START && !hours.contains(&(open / 60)),
            "the written shift is expected to open outside the hours work pays in"
        );
    }

    #[test]
    fn breakfast_before_the_working_day_wraps_a_portable_meal() {
        // A resident with no lunch bag is given one wrapped portion only in the hours
        // before the day starts, so those hours have to be hours they can spend at a
        // counter. The meal is eaten at one, the portion is wrapped as it ends, and it
        // ends before the island starts work. The seventh day keeps the island's own
        // hours off the rule and wraps nothing.
        for (day, wrapped) in [(0u64, 1usize), (6, 0)] {
            let mut sim = Sim::new(42, VILLAGE);
            // Someone with no lunch bag of their own, eating in their own village: the
            // counter's allowance for the start of a shift is the only hour open to them.
            let walker = 2;
            let counter = sim.s.data.index.towns[0].backup;
            let store = sim.s.data.objects[counter].room;
            assert_eq!(
                sim.carried_capacity(walker),
                0,
                "this resident keeps no lunch bag"
            );
            assert_eq!(
                sim.state().data.district(sim.state().data.people[walker].home),
                0,
                "the counter stands in this resident's own village"
            );
            sim.advance(455 + day * 1440);
            // The island is stood at the opening bell with nothing else on the schedule,
            // so the seat taken here is taken in the breakfast hour and nowhere else. The
            // portion is wrapped when the meal is done, a quarter before the working day
            // starts.
            let from = 420 + day * 1440;
            assert_eq!(from / 1440, day, "the island reached the {day}th morning");
            // The morning is taken from empty hands: what the resident already carries
            // belongs to the night before, and a full lunch bag is the counter's own
            // reason to wrap nothing.
            sim.edit(walker).inventory.fill(ItemStack::default());
            sim.s.stock[counter] = 600;
            relocate(&mut sim, walker, store);
            sim.s.clock.now = from;
            sim.s.clock.queue.clear();
            sim.run_plan(
                walker,
                Plan {
                    packed: None,
                    act: Eat,
                    to: store,
                    peer: None,
                    score: 1,
                },
            );
            assert_eq!(
                sim.get(walker).act,
                Eat,
                "the resident is seated at the counter"
            );
            let end = sim.get(walker).end;
            assert!(
                end <= 480 + day * 1440,
                "the meal is over by the hour the island starts work"
            );
            sim.advance(end);
            // Only the meal taken at the opening bell is of interest: a resident who
            // is still hungry after it sits down again, which is the island's business.
            let seated = sim
                .state()
                .events
                .iter()
                .filter(|e| e.actor == walker && e.time == end && e.kind == "ate")
                .count();
            assert_eq!(seated, 1, "the seat taken at the opening bell was served");
            // The portion the counter wrapped is the portion the resident carries: one
            // item, paid for at the counter, in the hands that cross the ferry. What the
            // counter's shelf is worth at breakfast belongs to the accounting test.
            let wrapped_item = sim.state().events.iter().rev().find_map(|e| match &e.payload {
                Payload::Item { item, .. }
                    if e.kind == "packed" && e.actor == walker && e.time > from =>
                {
                    Some(*item)
                }
                _ => None,
            });
            assert_eq!(
                usize::from(wrapped_item.is_some()),
                wrapped,
                "day {day} at the opening bell"
            );
            if let Some(item) = wrapped_item {
                assert_eq!(
                    sim.get(walker).inventory[item].count,
                    1,
                    "the wrapped portion is in the resident's own hands"
                );
            }
            let served = sim
                .state()
                .events
                .iter()
                .filter(|e| {
                    e.time > from
                        && e.room == store
                        && matches!(e.kind.as_str(), "ate" | "packed")
                })
                .count();
            assert!(served >= 1 + wrapped, "the counter served the resident");
        }
    }

    #[test]
    fn takeaway_needs_surplus_space_and_an_empty_lunch_bag() {
        for (stock, loaded, expected) in [(100, false, 1), (1, false, 0), (100, true, 0)] {
            let mut s = Sim::new(42, VILLAGE);
            let item = s.s.data.objects[0].resolved_meals[0];
            s.edit(0).inventory.fill(ItemStack::default());
            if loaded {
                s.edit(0).inventory[item].count = s.s.data.items[item].stack;
            }
            let before = s
                .get(0)
                .inventory
                .iter()
                .map(|slot| slot.count)
                .sum::<usize>();
            let home = s.get(0).room;
            s.present[home].remove(&0);
            s.present[1].insert(0);
            s.edit(0).room = 1;
            s.s.stock[0] = stock;
            s.run_plan(
                0,
                Plan {
                    packed: None,
                    act: Eat,
                    to: 1,
                    peer: None,
                    score: 1,
                },
            );
            assert_eq!(s.get(0).act, Eat);
            s.s.clock.now = s.get(0).end;
            s.finish(0);
            assert_eq!(s.s.stock[0], stock - 1 - expected);
            assert_eq!(
                s.get(0)
                    .inventory
                    .iter()
                    .map(|slot| slot.count)
                    .sum::<usize>(),
                before + expected
            );
        }
    }
    #[test]
    fn compete_for_last_meal() {
        let mut s = Sim::new(42, 15);
        s.s.stock[0] = 1;
        for i in 0..2 {
            let end = s.get(i).end;
            s.s.clock.queue.remove(&(end, i));
            let home = s.get(i).room;
            s.present[home].remove(&i);
            s.present[1].insert(i);
            s.edit(i).room = 1;
            s.run_plan(
                i,
                Plan {
                    packed: None,
                    act: Eat,
                    to: 1,
                    peer: None,
                    score: 1,
                },
            );
        }
        s.check();
        assert_eq!(s.seats[0], 1);
        assert_eq!(s.s.stock[0], 0);
        assert_eq!(s.get(1).act, Wait)
    }
    #[test]
    fn ferry_capacity_is_shared_restored_and_released() {
        let mut sim = Sim::new(42, VILLAGE);
        let ferry = room(&sim.s.data, "bay-ferry");
        let harbor = room(&sim.s.data, "reach-harbor");
        let pier = room(&sim.s.data, "bay-pier-walk");
        sim.s.data.rooms[ferry].ferry.as_mut().unwrap().capacity = 1;
        sim.s.data.rooms[ferry].ferry.as_mut().unwrap().max_wind_kmh = 62;
        relocate(&mut sim, 0, harbor);
        relocate(&mut sim, 1, ferry);
        sim.run_plan(
            0,
            Plan {
                packed: None,
                act: Personal,
                to: pier,
                peer: None,
                score: 1,
            },
        );
        let arrival = sim.get(0).end;
        assert_eq!(sim.get(0).act, Travel);
        assert_eq!(sim.get(0).target, ferry);
        assert_eq!(sim.ferry_reserved[ferry], 1);
        sim.run_plan(
            1,
            Plan {
                packed: None,
                act: Personal,
                to: harbor,
                peer: None,
                score: 1,
            },
        );
        assert_eq!(sim.get(1).act, Wait);
        assert_eq!(sim.s.events.back().unwrap().detail, "ferry at capacity");

        let (state, mut agents) = sim.snapshot();
        let restored = Sim::restore(state.clone(), agents.clone()).unwrap();
        assert_eq!(restored.ferry_reserved[ferry], 1);
        agents[1].act = Travel;
        agents[1].target = harbor;
        assert!(
            Sim::restore(state, agents)
                .err()
                .unwrap()
                .contains("ferry capacity")
        );

        let end = sim.get(1).end;
        assert!(sim.s.clock.queue.remove(&(end, 1)));
        sim.s.clock.schedule(arrival + 1, 1);
        {
            let agent = sim.edit(1);
            agent.start = 0;
            agent.end = arrival + 1;
            agent.target = ferry;
        }
        sim.advance(arrival);
        assert_eq!(sim.ferry_reserved[ferry], 0);
        sim.check();
    }

    #[test]
    fn wind_suspends_departure_until_next_weather_sample() {
        let mut sim = Sim::new(42, VILLAGE);
        let ferry = room(&sim.s.data, "bay-ferry");
        let harbor = room(&sim.s.data, "reach-harbor");
        let pier = room(&sim.s.data, "bay-pier-walk");
        sim.s.data.rooms[ferry].ferry.as_mut().unwrap().max_wind_kmh = 0;
        relocate(&mut sim, 0, harbor);
        sim.run_plan(
            0,
            Plan {
                packed: None,
                act: Personal,
                to: pier,
                peer: None,
                score: 1,
            },
        );
        assert_eq!(sim.get(0).act, Wait);
        assert_eq!(sim.get(0).end, 180);
        assert_eq!(sim.ferry_reserved[ferry], 0);
        assert_eq!(
            sim.s.events.back().unwrap().detail,
            "ferry suspended by wind"
        );
    }

    #[test]
    fn fog_delay_is_fixed_when_a_ferry_trip_starts() {
        let seed = (0..100)
            .find(|&seed| Sim::new(seed, VILLAGE).weather().fog)
            .expect("a seeded sample with fog");
        let mut sim = Sim::new(seed, VILLAGE);
        let ferry = room(&sim.s.data, "bay-ferry");
        let harbor = room(&sim.s.data, "reach-harbor");
        let pier = room(&sim.s.data, "bay-pier-walk");
        let service = sim.s.data.rooms[ferry].ferry.as_mut().unwrap();
        service.max_wind_kmh = 62;
        service.fog_delay_minutes = 17;
        assert!(sim.weather().fog);
        relocate(&mut sim, 0, harbor);
        sim.run_plan(
            0,
            Plan {
                packed: None,
                act: Personal,
                to: pier,
                peer: None,
                score: 1,
            },
        );
        assert_eq!(sim.get(0).act, Travel);
        assert_eq!(sim.get(0).end - sim.get(0).start, 53);
        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(restored.get(0).end - restored.get(0).start, 53);
    }
}
