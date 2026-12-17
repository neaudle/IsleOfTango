//! Commit plans, reserve capacity and apply elapsed activity effects.

use super::*;

impl Sim {
    pub(super) fn start(&mut self, i: Id, act: Act, target: Id, d: u64) {
        let now = self.s.clock.now;
        self.s.clock.schedule(now + d, i);
        let mut a = self.edit(i);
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
            self.reserved[to] -= 1;
            if let Some(ferry) = self.s.data.ferry_between(old, to) {
                self.ferry_reserved[ferry] -= 1;
            }
            assert!(self.present[old].remove(&i) && self.present[to].insert(i))
        }
        if act == Eat && self.s.data.index.counters[old].is_some() {
            self.seats[self.s.data.counter(old)] -= 1;
            self.edit(i).seat = None;
        }
        let p = &self.s.data.people[i];
        let machine = p.machine.is_some();
        let temp = self.temperature(to);
        let ideal = self.s.data.bodies[p.body].ideal;
        if act != Wake {
            self.s.stats.completed += 1;
        }
        let eat_update = if act == Eat {
            if let Some(counter) = self.s.data.index.counters[old] {
                let object = &self.s.data.objects[counter];
                if let Some(&item) = (!object.resolved_meals.is_empty()).then(|| {
                    let choice = draw(self.s.seed, i, self.s.clock.now) as usize
                        % object.resolved_meals.len();
                    &object.resolved_meals[choice]
                }) {
                    let hunger = self.s.data.items[item].hunger;
                    let stack = self.s.data.items[item].stack;
                    let add = self.get(i).inventory[item] < stack;
                    Some((Some(item), hunger, add))
                } else {
                    Some((None, i32::MAX, false))
                }
            } else {
                self.carried_meal(i)
                    .map(|item| (Some(item), self.s.data.items[item].hunger, false))
            }
        } else {
            None
        };
        if let Some((Some(_), _, add)) = eat_update {
            if add {
                self.s.stats.item_taken += 1;
            } else {
                self.s.stats.item_used += 1;
            }
        }
        {
            let mut a = self.edit(i);
            a.room = to;
            *a.counts.entry(act).or_default() += 1;
            if act != Wake {
                if !machine {
                    a.hunger += if act == Sleep { d / 3 } else { d };
                }
                a.fatigue += d;
                a.cold = (temp - ideal).abs();
                a.strain = (a.strain
                    + match act {
                        Work | Travel | Assist => d,
                        Rest | Service | Sleep => -3 * d,
                        _ => -d / 2,
                    })
                .max(0);
                if let Some((item, hunger, add)) = eat_update {
                    if let Some(item) = item {
                        a.hunger = a.hunger.saturating_sub(hunger).max(0);
                        if add {
                            a.inventory[item] += 1;
                        } else {
                            a.inventory[item] -= 1;
                        }
                    } else {
                        a.hunger = 0;
                    }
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
        self.log(i, "activity", "complete", None, format!("{act:?}"), vec![]);
        if self.s.data.district(old) != self.s.data.district(to) {
            self.s.stats.crossings += 1;
        }
        if act == Work {
            self.complete_work(i, to);
        }
        if self.s.data.primary(to) && act == Travel {
            self.observe(i)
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
            let src = &self.s.data.rooms[here];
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
            let d = if self.s.data.district(next) != self.s.data.district(here) {
                36 + ferry.map_or(0, |ferry| {
                    if weather.fog {
                        self.s.data.ferry_fog_delay(ferry)
                    } else {
                        0
                    }
                })
            } else {
                (((r.x - src.x).abs() + (r.y - src.y).abs() + 30.0 * (r.z - src.z).abs()) / 70.0
                    + 1.0) as u64
            };
            self.reserved[next] += 1;
            if let Some(ferry) = ferry {
                self.ferry_reserved[ferry] += 1;
            }
            self.edit(i).plan = Some(plan);
            self.start(i, Travel, next, d);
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
            Personal => 65,
            Eat => {
                if self.s.data.index.counters[here].is_none() {
                    assert_eq!(here, p.home);
                    if self.carried_meal(i).is_none() {
                        return self.fail(i, "no carried meal");
                    }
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
        self.log(i, "activity", "failed", None, reason.into(), vec![]);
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
            let mut agent = sim.edit(1);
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
