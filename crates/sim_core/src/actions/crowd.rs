//! Local passage timing over the same occupants and in-flight legs used for arrival.

use super::*;
use crate::walk::{Hop, OpenGround};

const MAX_YIELD_MINUTES: Minute = 60;

impl Sim {
    fn room_has_space(&self, room: Id) -> bool {
        self.present[room].len() + self.reserved[room] < self.s.data.rooms[room].capacity
    }

    /// If the chosen shortcut is crowded, keep moving along the permitted
    /// route. Both hops advance along that route, including after a retry.
    pub(super) fn crowd_step(
        &self,
        i: Id,
        here: Id,
        access: &Access,
    ) -> Option<(Hop, Option<OpenGround>)> {
        let step = access.next()?;
        if step.crossing.is_some()
            && !self.room_has_space(step.to)
            && let Some(&next) = access.path.first()
            && next != step.to
            && self.room_has_space(next)
            && self.closure_on(i, here, next).is_none()
        {
            return Some((
                Hop {
                    to: next,
                    crossing: None,
                },
                None,
            ));
        }
        Some((step, access.open))
    }

    pub(super) fn room_space_at(&self, room: Id) -> Option<Minute> {
        let now = self.s.clock.now;
        self.present[room]
            .iter()
            .map(|&i| self.get(i))
            .filter(|a| a.act == Travel && a.target != room && a.end > now)
            .map(|a| a.end)
            .min()
    }

    pub(crate) fn ferry_space_at(&self, here: Id, next: Id) -> Option<Minute> {
        self.in_flight(here, next)
            .chain(self.in_flight(next, here))
            .map(|i| self.get(i).end)
            .min()
    }

    fn in_flight(&self, from: Id, to: Id) -> impl Iterator<Item = Id> {
        self.present[from].iter().copied().filter(move |&i| {
            let a = self.get(i);
            a.act == Travel && a.target == to && a.end > self.s.clock.now
        })
    }

    fn road_passage_end(&self, i: Id) -> Minute {
        let end = self.get(i).end;
        if self.shared_ride(i).is_some_and(|(_, ride)| ride.refueling) {
            end - REFUEL_MINUTES
        } else {
            end
        }
    }

    /// Same-side departures take separate minutes. Opposing foot traffic
    /// clears the door first. Ferry terminals have separate boarding sides.
    pub(super) fn passage_clear_at(
        &self,
        here: Id,
        next: Id,
        ferry: bool,
        companion: Option<Id>,
    ) -> Option<Minute> {
        let d = &self.s.data;
        let door = d.adjacent(here, next) && {
            let child = if d.rooms[here].parent == next {
                here
            } else {
                next
            };
            matches!(d.rooms[child].portal, Portal::Door | Portal::Stairs)
        };
        if !door && !ferry {
            return None;
        }
        let now = self.s.clock.now;
        // Friends leaving on a shared walk use one departure slot at a door.
        let same_side = self
            .in_flight(here, next)
            .any(|i| self.get(i).start == now && (ferry || companion != Some(i)));
        let opposite = if door && !ferry {
            self.in_flight(next, here)
                .map(|i| self.road_passage_end(i))
                .filter(|&end| end > now)
                .max()
        } else {
            None
        };
        opposite.or_else(|| same_side.then_some(now + 1))
    }

    /// A rider waits at the bay. Use the current legs at the two junctions
    /// so a retry sees the same arrivals and route changes as everyone else.
    pub(super) fn road_ride_clear_at(&self, here: Id, next: Id) -> Option<(Minute, &'static str)> {
        let data = &self.s.data;
        let sections = data.approach(here, next);
        let now = self.s.clock.now;
        self.present[here]
            .iter()
            .chain(&self.present[next])
            .filter_map(|&i| {
                let a = self.get(i);
                if a.act != Travel || a.crossing.is_some() || !data.adjacent(a.room, a.target) {
                    return None;
                }
                let end = self.road_passage_end(i);
                if end <= now {
                    return None;
                }
                let other = data.approach(a.room, a.target);
                let one_lane = sections
                    .iter()
                    .any(|&s| !data.streets()[s].road && other.contains(&s));
                let freight = self.driving_freight(i, a.room, a.target);
                let rider = self.shared_ride(i).is_some();
                let same_leg =
                    (a.room, a.target) == (here, next) || (a.room, a.target) == (next, here);
                if (freight || rider) && (same_leg || one_lane) {
                    let reason = if freight {
                        "Waiting at the roadside for a delivery vehicle to pass"
                    } else {
                        "Waiting at the roadside for another rider to pass"
                    };
                    Some((end, reason))
                } else if !freight && !rider && one_lane {
                    Some((end, "Letting a walker clear the narrow approach"))
                } else if (freight || rider) && a.start == now {
                    Some((now + 1, "Letting another vehicle clear the junction"))
                } else {
                    None
                }
            })
            .max()
    }

    pub(super) fn yield_for_crowd(
        &mut self,
        i: Id,
        plan: &Plan,
        next: Id,
        retry: Minute,
        reason: &str,
    ) -> bool {
        let now = self.s.clock.now;
        let prior = self.get(i).crowd_wait;
        let until = prior.map_or(now + MAX_YIELD_MINUTES, |wait| wait.until);
        if now >= until {
            return false;
        }
        let retry = retry.min(until);
        if prior.is_none() {
            self.log(
                i,
                "route",
                "yield",
                None,
                reason.into(),
                Payload::CrowdYield { next, retry },
                vec![],
            );
        }
        self.start(i, Wait, self.get(i).room, retry - now);
        let a = self.edit(i);
        a.plan = Some(plan.clone());
        a.crowd_wait = Some(CrowdWait { next, until });
        true
    }

    /// End one leg of a stop-by-stop walk so its owner rechecks at the next
    /// stop. A leg that opened by giving way keeps its plan: the roadside
    /// wait still owes that step, and a saved wait without one cannot reload.
    pub(crate) fn end_walk_leg(&mut self, i: Id) {
        if self.get(i).crowd_wait.is_none() {
            self.edit(i).plan = None;
        }
    }

    pub(crate) fn continue_crowd_wait(&mut self, i: Id) -> bool {
        if self.get(i).crowd_wait.is_none() {
            return false;
        }
        // Consume the saved intention once. A second yield writes it back.
        let Some(plan) = self.edit(i).plan.take() else {
            self.edit(i).crowd_wait = None;
            return false;
        };
        self.run_plan(i, plan);
        self.get(i).end > self.s.clock.now
    }
}

impl Sim {
    /// Repeatable traffic at the Reach Café or Reach ferry landing. The
    /// staggered control sends the same eight residents on the same trips.
    pub fn movement_crowd_scene(ferry: bool, staggered: bool) -> Self {
        let seed = 42;
        let (mut state, mut agents) = Self::initial_state(seed, VILLAGE);
        let key = if ferry { "bay-ferry" } else { "reach-cafe" };
        let destination = state.data.rooms.iter().position(|r| r.key == key).unwrap();
        let approach = state.data.rooms[destination].parent;
        state.clock.now = 600;
        let nurse = Self::clinic_nurse(&state.data);
        // Park residents outside the fixture for the measurement window,
        // so the control changes only departure timing.
        for p in state.data.active_residents() {
            agents[p.id].start = state.clock.now;
            agents[p.id].end = state.clock.now + 180;
        }
        let travelers: Vec<_> = state
            .data
            .active_residents()
            .filter(|p| {
                p.machine.is_none()
                    && Some(p.id) != nurse
                    && state.data.can_enter(p.id, approach)
                    && state.data.can_enter(p.id, destination)
            })
            .take(8)
            .map(|p| p.id)
            .collect();
        assert_eq!(travelers.len(), 8);
        for (slot, i) in travelers.into_iter().enumerate() {
            let (from, to) = if !ferry && slot % 2 == 1 {
                (destination, approach)
            } else {
                (approach, destination)
            };
            let a = &mut agents[i];
            a.room = from;
            a.target = from;
            a.act = Wait;
            a.end = state.clock.now + 1 + if staggered { 4 * slot as Minute } else { 0 };
            state.assigned.insert(
                i,
                Plan {
                    act: Rest,
                    to,
                    why: None,
                    packed: None,
                    peer: None,
                    score: 0,
                    errand: None,
                    chore: None,
                    visit: None,
                },
            );
        }
        Self::restore(state, agents).expect("movement crowd fixture")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rider_waits_for_an_opposing_ride_until_it_clears() {
        let mut sim = Sim::new(42, VILLAGE);
        let next = sim
            .s
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-airstrip")
            .unwrap();
        let slot = sim.road_rides().len();
        sim.s
            .road_rides
            .push(RoadRide::parked(RoadRideKind::Atv, next));
        let here = sim.s.data.rooms[next].parent;
        let i = sim.s.data.active_residents().next().unwrap().id;
        let old = sim.get(i).room;
        sim.present[old].remove(&i);
        sim.present[next].insert(i);
        let now = sim.s.clock.now;
        let agent = sim.edit(i);
        agent.act = Travel;
        agent.room = next;
        agent.target = here;
        agent.crossing = None;
        agent.start = now;
        agent.end = now + 3;

        let paved = sim
            .s
            .data
            .approach(here, next)
            .iter()
            .all(|&s| sim.s.data.streets()[s].road);
        let walking = sim.road_ride_clear_at(here, next);
        assert_eq!(walking.is_none(), paved);

        sim.s.road_rides[slot].rider = Some(i);
        assert_eq!(
            sim.road_ride_clear_at(here, next).map(|(retry, _)| retry),
            Some(now + 3)
        );

        sim.s.clock.now = now + 3;
        assert_eq!(sim.road_ride_clear_at(here, next), None);
    }

    #[test]
    fn saturated_ferry_postpones_without_claiming_more_seats() {
        let mut sim = Sim::movement_crowd_scene(true, false);
        let start = sim.s.clock.now;
        let ferry = sim.s.assigned.values().next().unwrap().to;
        let service = sim.s.data.rooms[ferry].ferry.as_mut().unwrap();
        service.capacity = 1;
        service.minutes = 180;

        sim.advance(start + 1);
        let waiting: Vec<_> = sim.present[sim.s.data.rooms[ferry].parent]
            .iter()
            .copied()
            .filter(|&i| sim.get(i).crowd_wait.is_some())
            .collect();
        assert_eq!(waiting.len(), 7);
        assert_eq!(sim.ferry_reserved[ferry], 1);

        sim.advance(start + 1 + MAX_YIELD_MINUTES);
        assert_eq!(sim.ferry_reserved[ferry], 1);
        assert_eq!(sim.reserved[ferry], 1);
        for i in waiting {
            let a = sim.get(i);
            assert_eq!(
                (a.act, a.room, a.target),
                (Wait, sim.s.data.rooms[ferry].parent, a.room)
            );
            assert!(a.crowd_wait.is_none() && a.plan.is_none());
            assert!(sim.s.events.iter().any(|e| {
                e.actor == i
                    && e.time == sim.s.clock.now
                    && e.detail == "ferry at capacity"
                    && matches!(e.payload, Payload::Failure)
            }));
        }
    }

    #[test]
    fn cafe_and_ferry_crowds_yield_resume_and_arrive() {
        for ferry in [false, true] {
            for staggered in [false, true] {
                let mut sim = Sim::movement_crowd_scene(ferry, staggered);
                let start = sim.s.clock.now;
                let cohort: Vec<_> = sim.s.assigned.iter().map(|(&i, p)| (i, p.to)).collect();
                let mut arrivals = vec![None; cohort.len()];
                let mut waits = vec![0; cohort.len()];
                for now in start + 1..=start + 120 {
                    sim.advance(now);
                    if !staggered && now == start + 1 {
                        assert!(cohort.iter().any(|&(i, _)| sim.get(i).crowd_wait.is_some()));
                        // Keep measuring the resumed run, including its waiting plans.
                        let (state, agents) = sim.snapshot();
                        let (finish_ns, commit_ns) = (sim.finish_ns, sim.commit_ns);
                        sim = Sim::restore(state, agents).unwrap();
                        sim.finish_ns = finish_ns;
                        sim.commit_ns = commit_ns;
                    }
                    for (slot, &(i, to)) in cohort.iter().enumerate() {
                        let a = sim.get(i);
                        if arrivals[slot].is_none() {
                            waits[slot] += usize::from(a.crowd_wait.is_some());
                            if a.room == to {
                                arrivals[slot] = Some(now - start);
                            }
                        }
                    }
                }
                assert!(
                    arrivals.iter().all(Option::is_some),
                    "{ferry}: {arrivals:?}"
                );
                assert!(waits.iter().all(|&wait| wait <= MAX_YIELD_MINUTES as usize));
                if !staggered {
                    assert!(waits.iter().sum::<usize>() > 0);
                }
                eprintln!(
                    "ferry={ferry} staggered={staggered} arrivals={arrivals:?} wait_minutes={waits:?} finish_ns={} commit_ns={}",
                    sim.finish_ns, sim.commit_ns
                );
            }
        }
    }
}
