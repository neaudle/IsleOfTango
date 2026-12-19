//! Optional appointments between established friends. Both walk ordinary plans
//! and can only greet once they are waiting at the same venue.

use crate::decide::{Ctx, Offers};

use super::*;

const GREETING_MINUTES: Minute = 16;
const RETRY: Minute = 1440;
const VISIT_INTERVAL: Minute = 7 * 1440;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum VisitMoment {
    Departed { next: Id, ferry: bool },
    Reserved,
    Arrived,
    Welcomed { trust_delta: [i32; 2] },
    Rescheduled { retry_at: Minute },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Visit {
    host: Id,
    venue: Id,
    until: Minute,
    departure: Option<u64>,
    reservation: Option<u64>,
    arrivals: [Option<u64>; 2],
}

impl Sim {
    fn visit_with(&self, i: Id) -> Option<(Id, Visit)> {
        self.s.visits.iter().find_map(|(&visitor, &visit)| {
            (i == visitor || i == visit.host).then_some((visitor, visit))
        })
    }

    fn free_to_visit(&self, i: Id) -> bool {
        let a = self.get(i);
        !self.on_shift(i) && a.hunger < 280 && a.fatigue < 850 && a.ill_until <= self.s.clock.now
    }

    pub(super) fn offer_visit(&self, cx: &Ctx, out: &mut Offers) {
        let (i, a, now) = (cx.i, cx.a, cx.now);
        if cx.p.machine.is_some() || !self.free_to_visit(i) {
            return;
        }
        if let Some((visitor, visit)) = self.visit_with(i) {
            if i == visit.host && visit.reservation.is_none() {
                out.add(Need::Company, Personal, visit.venue, 120, Some(visitor))
                    .visit = Some(VisitRole::Host);
            }
            return;
        }
        if now < a.visit_after || cx.local != cx.home || !(10..19).contains(&cx.hour) {
            return;
        }
        let data = &self.s.data;
        let friend = a
            .bonds
            .iter()
            .filter_map(|(&j, bond)| {
                if j == i
                    || bond.friends.is_none()
                    || bond.rift.is_some()
                    || self.visit_with(j).is_some()
                {
                    return None;
                }
                let host = &data.people[j];
                let town = data.district(host.home);
                if town == cx.home || host.machine.is_some() || !self.friends(j, i) {
                    return None;
                }
                // This pass uses the existing public cafe as the meeting place.
                let venue = data
                    .rooms
                    .iter()
                    .position(|room| room.key == "reach-cafe")?;
                if data.district(venue) != town {
                    return None;
                }
                let minutes = self.walk_estimate(i, a.room, venue)?;
                if minutes > 125 || a.hunger + minutes as i32 + GREETING_MINUTES as i32 > 320 {
                    return None;
                }
                Some((bond.trust, std::cmp::Reverse(j), venue, minutes))
            })
            .max();
        if let Some((trust, std::cmp::Reverse(host), venue, minutes)) = friend {
            let score = 88 + cx.needs.company / 4 + trust / 2 + cx.noise / 3 - minutes as i32 / 10;
            out.add(Need::Company, Personal, venue, score, Some(host))
                .visit = Some(VisitRole::Visitor);
        }
    }

    pub(super) fn update_visits(&mut self) {
        let now = self.s.clock.now;
        let expired: Vec<_> = self
            .s
            .visits
            .iter()
            .filter_map(|(&i, v)| {
                let reason = if !self.friends(i, v.host) || !self.friends(v.host, i) {
                    "their plans changed"
                } else if now >= v.until {
                    "they could not meet in time"
                } else {
                    return None;
                };
                Some((i, reason))
            })
            .collect();
        for (i, reason) in expired {
            self.reschedule_visit(i, reason);
        }
    }

    pub(super) fn run_visit(&mut self, i: Id, plan: Plan) {
        let now = self.s.clock.now;
        let Some(role) = plan.visit else {
            unreachable!()
        };
        let peer = plan.peer.expect("a visit has a friend");
        let (visitor, host, side) = match role {
            VisitRole::Visitor => (i, peer, 0),
            VisitRole::Host => (peer, i, 1),
        };
        if role == VisitRole::Visitor
            && self.visit_with(i).is_none()
            && now >= self.get(i).visit_after
            && self.visit_with(host).is_none()
        {
            let minutes = self.travel_minutes(i, self.get(i).room, plan.to);
            self.s.visits.insert(
                i,
                Visit {
                    host,
                    venue: plan.to,
                    until: now + minutes + 65,
                    departure: None,
                    reservation: None,
                    arrivals: [None; 2],
                },
            );
        }
        let here = self.get(i).room;
        let Some(visit) = self
            .s
            .visits
            .get(&visitor)
            .copied()
            .filter(|v| v.host == host && v.venue == plan.to)
        else {
            self.start(i, Wait, here, 1);
            return;
        };
        if role == VisitRole::Host && visit.reservation.is_none() {
            let label = self.venue_name(visit.venue);
            let id = self.visit_event(
                i,
                visitor,
                "reserved",
                visit.venue,
                VisitMoment::Reserved,
                format!(
                    "{} set aside time to meet {} at {label}.",
                    self.name(i),
                    self.name(visitor)
                ),
                visit.departure.into_iter().collect(),
            );
            self.s.visits.get_mut(&visitor).unwrap().reservation = Some(id);
        }
        if here != visit.venue {
            self.run_activity_plan(i, plan);
            if self.get(i).act != Travel {
                self.cancel_visit_journey(i, "the way to the meeting was blocked");
                return;
            }
            if role == VisitRole::Visitor {
                let next = self.get(i).target;
                let ferry = self.s.data.ferry_between(here, next).is_some();
                if visit.departure.is_none() || ferry {
                    let label = self.venue_name(visit.venue);
                    let detail = if ferry {
                        format!(
                            "{} boarded the ferry to visit {} at {label}.",
                            self.name(i),
                            self.name(host)
                        )
                    } else {
                        format!(
                            "{} set out to visit {} at {label}.",
                            self.name(i),
                            self.name(host)
                        )
                    };
                    let id = self.visit_event(
                        i,
                        host,
                        if ferry { "ferry" } else { "departed" },
                        visit.venue,
                        VisitMoment::Departed { next, ferry },
                        detail,
                        vec![],
                    );
                    if visit.departure.is_none() {
                        self.s.visits.get_mut(&visitor).unwrap().departure = Some(id);
                    }
                }
            }
            return;
        }
        if visit.arrivals[side].is_none() {
            let label = self.venue_name(visit.venue);
            let id = self.visit_event(
                i,
                peer,
                "arrived",
                visit.venue,
                VisitMoment::Arrived,
                format!(
                    "{} reached {label} to meet {}.",
                    self.name(i),
                    self.name(peer)
                ),
                visit.departure.into_iter().collect(),
            );
            self.s.visits.get_mut(&visitor).unwrap().arrivals[side] = Some(id);
        }
        let other = self.get(peer);
        if other.room == here
            && other.act == Wait
            && other.end > now
            && other
                .plan
                .as_ref()
                .is_some_and(|p| p.visit.is_some() && p.peer == Some(i))
        {
            self.welcome(visitor, visit.host, here);
        } else if role == VisitRole::Visitor
            && (self.on_shift(host) || (other.act == Work && other.end > now))
        {
            self.reschedule_visit(visitor, "the host was at work");
            self.start(i, Wait, here, 1);
        } else {
            self.edit(i).plan = Some(plan);
            self.start(i, Wait, here, (visit.until - now).min(8));
        }
    }

    fn welcome(&mut self, visitor: Id, host: Id, venue: Id) {
        let visit = self.s.visits.remove(&visitor).unwrap();
        let now = self.s.clock.now;
        // One may already have waited here. Account for that partial wait
        // before replacing its scheduled end with the conversation.
        for i in [visitor, host] {
            if self.get(i).end > now {
                let (start, end) = (self.get(i).start, self.get(i).end);
                self.s.clock.queue.remove(&(end, i));
                if start < now {
                    self.edit(i).end = now;
                    self.finish(i);
                }
            }
        }
        let label = self.venue_name(venue);
        let pair = [(visitor, host), (host, visitor)];
        let trust_delta = pair.map(|(i, j)| {
            let trust = self.get(i).bonds[&j].trust;
            (40 - trust).clamp(0, 2)
        });
        let detail = format!(
            "{} welcomed {} at {label}. They spent a quarter hour catching up.",
            self.name(host),
            self.name(visitor)
        );
        let id = self.visit_event(
            host,
            visitor,
            "welcomed",
            venue,
            VisitMoment::Welcomed { trust_delta },
            detail.clone(),
            visit.arrivals.into_iter().flatten().collect(),
        );
        self.s.stats.social += 1;
        for ((i, j), lift) in pair.into_iter().zip(trust_delta) {
            let a = self.edit(i);
            let bond = a.bonds.get_mut(&j).unwrap();
            bond.trust += lift;
            bond.familiar += 1;
            if lift > 0 {
                bond.cause = id;
                self.s.stats.changes += 1;
            }
            let a = self.edit(i);
            a.cause = id;
            a.last_chat = now;
            a.emotion = (a.emotion + 8).min(1000);
            a.visit_after = now + VISIT_INTERVAL;
            a.plan = None;
            self.remember(i, id, detail.clone());
            self.start(i, Talk, venue, GREETING_MINUTES);
            self.edit(i).partner = Some(j);
        }
    }

    pub(super) fn cancel_visit_journey(&mut self, i: Id, reason: &str) {
        if let Some((visitor, _)) = self.visit_with(i) {
            self.reschedule_visit(visitor, reason);
        }
    }

    fn reschedule_visit(&mut self, visitor: Id, reason: &str) {
        let visit = self.s.visits.remove(&visitor).unwrap();
        let retry_at = self.s.clock.now + RETRY;
        for i in [visitor, visit.host] {
            let a = self.edit(i);
            a.visit_after = a.visit_after.max(retry_at);
            if a.plan.as_ref().is_some_and(|p| p.visit.is_some()) {
                a.plan = None;
            }
        }
        let detail = format!(
            "{} put off visiting {} until another day because {reason}.",
            self.name(visitor),
            self.name(visit.host)
        );
        let id = self.visit_event(
            visitor,
            visit.host,
            "rescheduled",
            visit.venue,
            VisitMoment::Rescheduled { retry_at },
            detail.clone(),
            visit
                .departure
                .into_iter()
                .chain(visit.reservation)
                .collect(),
        );
        self.remember(visitor, id, detail);
    }

    fn venue_name(&self, venue: Id) -> String {
        let d = &self.s.data;
        format!(
            "the {} in {}",
            d.rooms[venue].name,
            d.settlements[d.district(venue)].name
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn visit_event(
        &mut self,
        i: Id,
        peer: Id,
        kind: &str,
        venue: Id,
        moment: VisitMoment,
        detail: String,
        parents: Vec<u64>,
    ) -> u64 {
        self.log(
            i,
            "visit",
            kind,
            Some(peer),
            detail,
            Payload::Visit { venue, moment },
            parents,
        )
    }
}

impl State {
    pub(super) fn validate_visits(&self, agents: &[Agent]) -> Result<(), String> {
        let mut participants = BTreeSet::new();
        for (&visitor, v) in &self.visits {
            if v.venue >= self.data.rooms.len()
                || [visitor, v.host]
                    .into_iter()
                    .any(|i| i >= agents.len() || !participants.insert(i))
            {
                return Err("invalid visit appointment".into());
            }
        }
        for (i, agent) in agents.iter().enumerate() {
            let Some(plan) = &agent.plan else { continue };
            let appointment = match plan.visit {
                Some(VisitRole::Visitor) => {
                    self.visits.get(&i).filter(|v| plan.peer == Some(v.host))
                }
                Some(VisitRole::Host) => plan
                    .peer
                    .and_then(|j| self.visits.get(&j))
                    .filter(|v| v.host == i),
                None => continue,
            };
            if plan.act != Personal || appointment.is_none_or(|v| v.venue != plan.to) {
                return Err("invalid visit plan".into());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn personal_visit_by_ferry_welcomes_both_friends_or_reschedules_if_host_is_working() {
        let mut sim = Sim::new(42, VILLAGE);
        let resident = |name| {
            sim.s
                .data
                .people
                .iter()
                .position(|p| p.name == name)
                .unwrap()
        };
        let pia = resident("Pia Vale");
        let ana = resident("Ana Li");
        let cafe = crate::tests::room(&sim.s.data, "reach-cafe");
        sim.advance(1072);
        assert!(sim.friends(pia, ana) && sim.friends(ana, pia));
        assert_eq!(sim.get(pia).act, Travel);
        let (from, to) = (sim.get(pia).room, sim.get(pia).target);
        assert!(sim.s.data.ferry_between(from, to).is_some());
        assert!(sim.s.events.iter().any(|e| e.actor == pia
            && e.peer == Some(ana)
            && matches!(
                e.payload,
                Payload::Visit {
                    moment: VisitMoment::Departed { ferry: false, .. },
                    ..
                }
            )));

        let (state, residents) = sim.save_view();
        let mut busy_residents = residents.to_vec();
        let host = &mut busy_residents[ana];
        let job = state.data.people[ana].job;
        host.room = job;
        host.target = job;
        host.act = Work;
        host.start = state.clock.now;
        host.end = 1200;
        host.plan = None;
        host.session = None;
        host.seat = None;
        let mut busy = Sim::restore(state.clone(), busy_residents).unwrap();
        let mut resumed = Sim::restore(state.clone(), residents.to_vec()).unwrap();

        for run in [&mut sim, &mut resumed] {
            run.advance(1121);
            let welcome = run
                .s
                .events
                .iter()
                .find(|e| {
                    matches!(
                        e.payload,
                        Payload::Visit {
                            moment: VisitMoment::Welcomed {
                                trust_delta: [2, 2]
                            },
                            ..
                        }
                    )
                })
                .unwrap();
            assert_eq!(
                (welcome.actor, welcome.peer, welcome.room),
                (ana, Some(pia), cafe)
            );
            assert!(
                run.s
                    .events
                    .iter()
                    .any(|e| e.actor == ana && e.kind == "reserved" && e.system == "visit")
            );
            for (i, friend) in [(pia, ana), (ana, pia)] {
                let a = run.get(i);
                assert_eq!((a.room, a.act, a.partner), (cafe, Talk, Some(friend)));
                assert_eq!(a.bonds[&friend].cause, welcome.id);
                assert!(a.memories.iter().any(|m| m.0 == welcome.id));
                assert!(welcome.parents.iter().any(|&id| {
                    run.s.events.iter().any(|e| {
                        e.id == id && e.actor == i && e.room == cafe && e.kind == "arrived"
                    })
                }));
            }
        }

        busy.advance(1121);
        assert_eq!(busy.get(ana).act, Work);
        let postponed = busy
            .s
            .events
            .iter()
            .find(|e| {
                matches!(
                    e.payload,
                    Payload::Visit {
                        moment: VisitMoment::Rescheduled { .. },
                        ..
                    }
                )
            })
            .unwrap();
        assert_eq!(
            (postponed.actor, postponed.peer, postponed.room),
            (pia, Some(ana), cafe)
        );
        assert!(postponed.detail.contains("host was at work"));
        assert!(busy.get(pia).visit_after > busy.s.clock.now);
        assert!(busy.s.visits.is_empty());
        assert!(
            !busy
                .s
                .events
                .iter()
                .any(|e| e.system == "visit" && e.kind == "welcomed")
        );
    }
}
