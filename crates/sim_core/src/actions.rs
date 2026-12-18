//! Commit plans, reserve capacity and apply elapsed activity effects.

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
            let room = self.get(i).room;
            // Going out to the room's field, the harvest tool goes too.
            let outbound = self.get(i).plan.as_ref().is_some_and(|p| {
                p.act == Work && self.s.data.field_of(room) == Some(p.to)
            });
            if outbound {
                if let Some((item, Some(cabinet))) = self.best_tool(i, room, |t| t.harvest_bonus) {
                    self.take_item_from_container(i, item, cabinet);
                }
            } else {
                self.return_tools(i, room);
            }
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
                    let before_work = work > 0
                        && now <= open
                        && open - now <= 180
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
            if self.s.data.field_resource(to).is_some() {
                // Out at the field the shift is the harvest, and nothing else.
                self.harvest(i, self.s.data.workplace(to));
            } else {
                self.complete_work(i, to);
            }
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
            // A field walk no road makes is not a free one: count a day.
            total += self.paced_minutes(i, self.leg_minutes(from, next).unwrap_or(1440));
            from = next;
        }
        total
    }

    /// Unscaled minutes of the permitted route, or `None` if there is none or
    /// one of its legs is a field walk no road makes.
    pub(super) fn open_route(&self, i: Id, mut from: Id, to: Id) -> Option<Minute> {
        let mut total = 0;
        for next in self.s.data.route_for(i, from, to)? {
            total += self.leg_minutes(from, next)?;
            from = next;
        }
        Some(total)
    }

    /// Unscaled duration of a permitted leg, before applying a resident's pace.
    /// A field walk takes the regional road's minutes, and `None` when no
    /// road reaches the field: such a leg cannot be walked at all.
    pub(super) fn leg_minutes(&self, here: Id, next: Id) -> Option<Minute> {
        if let Some(field) = self.s.data.field_leg(here, next) {
            return self.s.data.outing_minutes(field);
        }
        let r = &self.s.data.rooms[next];
        let src = &self.s.data.rooms[here];
        let ferry = self.s.data.ferry_between(here, next);
        Some(if self.s.data.district(next) != self.s.data.district(here) {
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
        })
    }

    /// At the work room, a shift that would harvest a resource with a field
    /// is spent in the field: the plan goes on out along the road. With no
    /// road the plan stays at the bench and the shift cuts nothing.
    fn field_shift(&mut self, i: Id, plan: Plan) -> Plan {
        let work = plan.to;
        let Some(field) = self.s.data.field_of(work) else {
            return plan;
        };
        let Some(j) = self.harvest_due(i, work) else {
            return plan;
        };
        let d = &self.s.data;
        let (resource, town, site) = (
            d.resources[j].name.clone(),
            d.settlements[d.district(work)].name.clone(),
            d.rooms[field].name.clone(),
        );
        match self.open_route(i, work, field) {
            Some(minutes) => {
                // A field day is out, a shift and back. With no meal in hand,
                // a round trip that carries hunger past the usual limit is not
                // workable: eat in town first, at a counter that has food.
                let round = 2 * self.paced_minutes(i, minutes) + 100;
                if self.carried_meal(i).is_none()
                    && i64::from(self.get(i).hunger) + round as i64 > 430
                {
                    let t = &self.s.data.index.towns[self.s.data.district(work)];
                    if let Some(k) = [t.primary, t.backup]
                        .into_iter()
                        .find(|&k| self.s.stock[k] > 0)
                    {
                        let room = self.s.data.objects[k].room;
                        let eat = Plan {
                            act: Eat,
                            to: room,
                            packed: None,
                            ..plan
                        };
                        self.log(
                            i,
                            "travel",
                            "stays_in_town",
                            None,
                            format!(
                                "{resource} to cut: {round} min round trip, no meal packed: eats in {town} first"
                            ),
                            Payload::Decision(eat.clone()),
                            vec![],
                        );
                        return eat;
                    }
                }
                let out = Plan { to: field, ..plan };
                let detail = format!(
                    "{resource} to cut: out from {} to {site}, {} min by road",
                    self.s.data.rooms[work].name,
                    self.paced_minutes(i, minutes)
                );
                self.log(
                    i,
                    "travel",
                    "outing",
                    None,
                    detail,
                    Payload::Decision(out.clone()),
                    vec![],
                );
                out
            }
            None => {
                self.log(
                    i,
                    "travel",
                    "no_route",
                    None,
                    format!("no road from {town} to {site}: {resource} not cut"),
                    Payload::Failure,
                    vec![],
                );
                plan
            }
        }
    }

    pub(super) fn run_plan(&mut self, i: Id, plan: Plan) {
        let current_end = self.get(i).end;
        self.s.clock.queue.remove(&(current_end, i));
        let here = self.get(i).room;
        let plan = if plan.act == Work && plan.to == here && here == self.s.data.people[i].job {
            self.field_shift(i, plan)
        } else {
            plan
        };
        let p = &self.s.data.people[i];
        let to = plan.to;
        if here != to {
            let Some(path) = self.s.data.route_for(i, here, to) else {
                return self.fail(i, "no permitted route");
            };
            // A walk no road makes is refused before the first step, never
            // taken in no time.
            let mut at = here;
            for &step in &path {
                if self
                    .s
                    .data
                    .field_leg(at, step)
                    .is_some_and(|f| self.s.data.outing_minutes(f).is_none())
                {
                    return self.fail(i, "no road to the field");
                }
                at = step;
            }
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
            let d = self.leg_minutes(here, next).expect("every leg checked open");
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
                assert_eq!(self.s.data.workplace(here), p.job);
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

    /// A Workshop hand at the bench, the bench with nothing to make, the
    /// roads sound and the cooperative short of stone, so the shift is a
    /// harvest. Their own tools are cleared so the cabinet's is the one used.
    fn at_the_workshop() -> (Sim, Id, Id, Id, Id, Id) {
        let mut sim = Sim::new(42, VILLAGE);
        let d = &sim.s.data;
        let workshop = room(d, "reach-workshop");
        let field = room(d, "reach-basalt-cut");
        let centre = d.rooms[field].parent;
        let basalt = d.resources.iter().position(|r| r.key == "basalt").unwrap();
        let w = d.people.iter().position(|p| p.job == workshop).unwrap();
        sim.s.data.recipes.retain(|r| r.work_room != workshop);
        for s in &mut sim.s.surfaces {
            s.wear = 0;
        }
        sim.s.resources[basalt].gathered = 0;
        sim.s.resources[basalt].stored = 0;
        for k in 0..sim.s.data.items.len() {
            if sim.s.data.items[k].category == "tool" {
                sim.edit(w).inventory[k] = ItemStack::default();
            }
        }
        relocate(&mut sim, w, workshop);
        (sim, w, workshop, field, centre, basalt)
    }

    fn work_at(to: Id) -> Plan {
        Plan {
            packed: None,
            act: Work,
            to,
            peer: None,
            score: 1,
        }
    }

    #[test]
    fn a_hungry_hand_without_a_meal_eats_in_town_before_the_cut() {
        let (mut sim, w, workshop, field, _, _) = at_the_workshop();
        let t = &sim.s.data.index.towns[sim.s.data.district(workshop)];
        let (primary, backup) = (t.primary, t.backup);
        sim.s.stock[primary] = sim.s.stock[primary].max(1);
        for k in 0..sim.s.data.items.len() {
            sim.edit(w).inventory[k] = ItemStack::default();
        }
        let out = sim.s.data.outing_minutes(field).unwrap();
        let round = 2 * sim.paced_minutes(w, out) + 100;
        // Fed: the trip is a workable day and goes out as before.
        sim.edit(w).hunger = 0;
        let go = sim.field_shift(w, work_at(workshop));
        assert_eq!(go.to, field);
        // Hungry enough that the trip cuts into time to eat: stay and eat,
        // at a counter that has food, with no meal conjured.
        sim.edit(w).hunger = 431 - round as i32;
        let stay = sim.field_shift(w, work_at(workshop));
        assert_eq!(stay.act, Eat);
        assert_eq!(stay.to, sim.s.data.objects[primary].room);
        assert!(stay.packed.is_none() && sim.carried_meal(w).is_none());
        // With every counter empty there is nothing to wait for.
        sim.s.stock[primary] = 0;
        sim.s.stock[backup] = 0;
        assert_eq!(sim.field_shift(w, work_at(workshop)).to, field);
    }

    #[test]
    fn a_workshop_hand_walks_the_road_to_basalt_cut_works_there_and_returns() {
        let (mut sim, w, workshop, field, centre, basalt) = at_the_workshop();
        let d = &sim.s.data;
        // Appended after every saved room, beside the town centre's street.
        assert_eq!(field, d.rooms.len() - 1);
        assert_eq!(d.field_of(workshop), Some(field));
        assert!(d.approach(field, centre).is_empty());
        let out = d.outing_minutes(field).expect("a road reaches Basalt Cut");
        let by_road = sim.foot_minutes(0, d.resources[basalt].site).unwrap();
        assert!(out >= by_road && out > 30, "{out} min, {by_road} by road alone");
        let leg = d.leg(centre, field);
        assert_eq!(leg.points()[0], d.anchor(centre));
        assert_eq!(*leg.points().last().unwrap(), d.anchor(field));
        assert!(leg.points().len() > 3, "the walk follows the road");

        // Sent to work at the bench, the shift turns out to be at the cut.
        sim.edit(w).hunger = 0;
        assert_eq!(sim.harvest_due(w, workshop), Some(basalt));
        sim.run_plan(w, work_at(workshop));
        let a = sim.get(w);
        assert_eq!((a.room, a.act, a.target), (workshop, Travel, centre));
        assert_eq!(a.plan.as_ref().map(|p| p.to), Some(field));
        let outing = sim
            .s
            .events
            .iter()
            .rfind(|e| e.actor == w && e.kind == "outing")
            .expect("the outing is recorded");
        assert!(matches!(&outing.payload, Payload::Decision(p) if p.act == Work && p.to == field));
        let tool = (0..sim.s.data.items.len())
            .find(|&k| sim.get(w).inventory[k].uses > 0)
            .expect("the harvest tool leaves the cabinet with them");
        assert!(sim.s.data.items[tool].harvest_bonus > 0);

        let paced = sim.paced_minutes(w, out);
        let mut trace = vec![];
        let mut last = None;
        let (mut worked, mut back) = (false, false);
        for t in 1..2880 {
            sim.advance(t);
            let a = sim.get(w);
            let now = (a.room, a.act, a.target, a.start, a.end);
            if last != Some(now) {
                trace.push(now);
                last = Some(now);
            }
            if a.act == Work && a.room == field {
                worked = true;
                // At the cut, and only at the cut.
                let rooms = (0..sim.s.data.rooms.len())
                    .filter(|&r| sim.occupants(r).contains(&w))
                    .collect::<Vec<_>>();
                assert_eq!(rooms, [field]);
                let at = sim.position(w).xyz;
                let r = &sim.s.data.rooms[field];
                assert_eq!([at[0], at[1]], [r.x, r.y]);
            }
            if worked && a.room == centre {
                back = true;
                break;
            }
        }
        println!("state trace (room, act, target, start, end): {trace:?}");
        let has = |room, act, target, minutes| {
            trace
                .iter()
                .any(|&(r, a, to, s, e)| (r, a, to) == (room, act, target) && e - s == minutes)
        };
        assert!(has(centre, Travel, field, paced), "out by road: {trace:?}");
        assert!(has(field, Work, field, 100), "a shift at the cut: {trace:?}");
        assert!(has(field, Travel, centre, paced), "back by road: {trace:?}");
        assert!(worked && back);
        let cut = sim
            .s
            .events
            .iter()
            .find(|e| e.actor == w && e.kind == "harvest")
            .expect("stone cut");
        assert_eq!(cut.room, field);
        assert!(matches!(cut.payload, Payload::Harvest { tool: Some(t), tool_container: None, .. } if t == tool));
        assert!(sim.s.stats.harvested[basalt] > 0);
        sim.check();
        let (state, agents) = sim.snapshot();
        let copy = Sim::restore(state, agents).unwrap();
        assert_eq!(copy.s.data.outing_minutes(field), Some(out));
    }

    #[test]
    fn without_a_road_nobody_walks_to_basalt_cut_and_no_stone_is_cut() {
        let (mut sim, w, workshop, field, centre, basalt) = at_the_workshop();
        sim.network = std::sync::Arc::new(geography::network::RoadNetwork::default());
        crate::sites::survey(&mut sim.s.data, sim.s.seed, &sim.network);
        // The rooms still join; only the walk between them is missing, and
        // a missing walk is no walk, never a free one.
        assert!(sim.s.data.route_for(w, workshop, field).is_some());
        assert_eq!(sim.s.data.outing_minutes(field), None);
        assert_eq!(sim.leg_minutes(centre, field), None);
        assert_eq!(sim.leg_minutes(field, centre), None);
        assert_eq!(sim.open_route(w, workshop, field), None);
        assert!(sim.travel_minutes(w, workshop, field) >= 1440);
        let source = sim.s.resources[basalt].source;

        // Told to go there outright, they do not set off.
        sim.run_plan(w, work_at(field));
        let a = sim.get(w);
        assert_eq!((a.room, a.act, a.target), (workshop, Wait, workshop));
        assert_eq!(sim.s.events.back().unwrap().detail, "no road to the field");
        assert_eq!(sim.inbound()[centre], 0);

        // Sent to work, the shift stays at the bench and says why.
        sim.run_plan(w, work_at(workshop));
        let a = sim.get(w);
        assert_eq!((a.room, a.act, a.target, a.end - a.start), (workshop, Work, workshop, 100));
        assert!(sim.s.events.iter().any(|e| e.actor == w
            && e.kind == "no_route"
            && matches!(e.payload, Payload::Failure)));
        for t in 1..=1440 {
            sim.advance(t);
            for i in 0..VILLAGE {
                let a = sim.get(i);
                assert_ne!(a.room, field);
                assert!(!(a.act == Travel && a.target == field));
            }
        }
        assert_eq!(sim.s.resources[basalt].source, source);
        assert_eq!(sim.s.stats.harvested[basalt], 0);
        sim.check();
    }

    #[test]
    fn saves_without_the_field_keep_the_workshop_harvest() {
        // Older saves carry their own content: no field room, no `field` key.
        let (mut state, agents) = Sim::new(42, VILLAGE).snapshot();
        let basalt = state.data.resources.iter().position(|r| r.key == "basalt").unwrap();
        let field = state.data.resources[basalt].field_room.unwrap();
        assert_eq!(field, state.data.rooms.len() - 1);
        state.data.resources[basalt].field = None;
        state.data.rooms.pop();
        let mut sim = Sim::restore(state, agents).unwrap();
        let workshop = room(&sim.s.data, "reach-workshop");
        assert_eq!(sim.s.data.field_of(workshop), None);
        let w = sim.s.data.people.iter().position(|p| p.job == workshop).unwrap();
        sim.s.data.recipes.retain(|r| r.work_room != workshop);
        for s in &mut sim.s.surfaces {
            s.wear = 0;
        }
        relocate(&mut sim, w, workshop);
        sim.run_plan(w, work_at(workshop));
        assert_eq!((sim.get(w).act, sim.get(w).room), (Work, workshop));
        sim.complete_work(w, workshop);
        assert!(sim.s.stats.harvested[basalt] > 0);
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
