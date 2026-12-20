//! Optional appointments between established friends. Both walk ordinary plans
//! and can only greet once they are waiting at the same venue.

use crate::decide::{Ctx, Offers};

use super::*;

const GREETING_MINUTES: Minute = 16;
const RETRY: Minute = 1440;
const VISIT_INTERVAL: Minute = 7 * 1440;
/// The welcomed guest waits until they are home before asking back.
const INVITE_AFTER: Minute = 720;
/// How long a return invitation stays open before it lapses.
const INVITE_OPEN: Minute = 6 * 1440;
/// Returned exchanges whose three events stay pinned past the event log.
const PINNED_RETURNS: usize = 16;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum VisitMoment {
    Departed {
        next: Id,
        ferry: bool,
    },
    Reserved,
    Arrived,
    Welcomed {
        trust_delta: [i32; 2],
    },
    Rescheduled {
        retry_at: Minute,
    },
    /// The guest of `welcome` asked their host back to their own settlement.
    Invited {
        welcome: u64,
        until: Minute,
    },
    /// The return invitation ran out before the two could meet.
    Lapsed {
        invite: u64,
    },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Visit {
    host: Id,
    venue: Id,
    until: Minute,
    departure: Option<u64>,
    reservation: Option<u64>,
    arrivals: [Option<u64>; 2],
    /// The return invitation this trip answers, if any.
    #[serde(default)]
    invite: Option<u64>,
}

/// A welcome to be returned. Keyed in `State::returns` by the original host,
/// who becomes the guest; `host` is the friend they welcomed.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct ReturnInvite {
    host: Id,
    /// The original welcome, and where it was given.
    welcome: u64,
    welcomed_at: Id,
    after: Minute,
    /// Once asked: the invitation event, where to meet, and when it lapses.
    invite: Option<(u64, Id, Minute)>,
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
        if let Some(&ReturnInvite {
            host,
            invite: Some((_, venue, until)),
            ..
        }) = self.s.returns.get(&i)
        {
            // An open invitation replaces the usual choice of friend.
            if now < until
                && self.visit_with(host).is_none()
                && self.friends(i, host)
                && self.friends(host, i)
                && let Some(minutes) = self.walk_estimate(i, a.room, venue)
                && minutes <= 150
                && a.hunger + minutes as i32 + GREETING_MINUTES as i32 <= 320
            {
                let trust = a.bonds.get(&host).map_or(0, |b| b.trust);
                let score =
                    100 + cx.needs.company / 4 + trust / 2 + cx.noise / 3 - minutes as i32 / 10;
                out.add(Need::Company, Personal, venue, score, Some(host))
                    .visit = Some(VisitRole::Visitor);
            }
            return;
        }
        let data = &self.s.data;
        let friend = a
            .bonds
            .iter()
            .filter_map(|(&j, bond)| {
                if j == i
                    || self.s.returns.contains_key(&j)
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
        self.update_return_invites();
    }

    /// A visit welcome or invitation of an open or recently returned
    /// exchange, even after it has rolled out of the event log.
    pub fn pinned_visit_event(&self, id: u64) -> Option<&Event> {
        self.s.visit_pins.get(&id)
    }

    /// Keep the event just logged, then drop pins no exchange still needs:
    /// open ones keep their welcome and invitation, and the latest returned
    /// ones keep all three.
    fn pin_visit_event(&mut self, id: u64) {
        if let Some(e) = self.s.events.back().filter(|e| e.id == id) {
            self.s.visit_pins.insert(id, e.clone());
        }
        self.prune_visit_pins();
    }

    fn prune_visit_pins(&mut self) {
        let pins = &self.s.visit_pins;
        let mut keep: BTreeSet<u64> = self
            .s
            .returns
            .values()
            .flat_map(|r| [Some(r.welcome), r.invite.map(|(id, _, _)| id)])
            .flatten()
            .collect();
        let returned = pins.values().rev().filter(|e| {
            e.kind == "welcomed"
                && e.parents
                    .iter()
                    .any(|p| pins.get(p).is_some_and(|x| x.kind == "invited"))
        });
        for back in returned.take(PINNED_RETURNS) {
            keep.insert(back.id);
            for p in &back.parents {
                if let Some(invite) = pins.get(p).filter(|x| x.kind == "invited") {
                    keep.insert(invite.id);
                    keep.extend(invite.parents.iter().copied());
                }
            }
        }
        self.s.visit_pins.retain(|id, _| keep.contains(id));
    }

    /// Ask the original host back once the guest is home, and let an
    /// unanswered invitation lapse.
    fn update_return_invites(&mut self) {
        let now = self.s.clock.now;
        let due: Vec<_> = self
            .s
            .returns
            .iter()
            .filter(|(_, r)| match r.invite {
                None => now >= r.after,
                Some((_, _, until)) => now >= until,
            })
            .map(|(&guest, &r)| (guest, r))
            .collect();
        for (guest, r) in due {
            if let Some((invite, venue, _)) = r.invite {
                if self.visit_with(guest).is_some() {
                    continue;
                }
                self.s.returns.remove(&guest);
                let detail = format!(
                    "{}'s invitation to {} lapsed before they could meet at {}.",
                    self.name(r.host),
                    self.name(guest),
                    self.venue_name(venue)
                );
                self.visit_event(
                    r.host,
                    guest,
                    "lapsed",
                    venue,
                    VisitMoment::Lapsed { invite },
                    detail,
                    vec![invite],
                );
                continue;
            }
            if !self.friends(guest, r.host) || !self.friends(r.host, guest) {
                self.s.returns.remove(&guest);
                continue;
            }
            let data = &self.s.data;
            let host = self.get(r.host);
            let town = data.district(data.people[r.host].home);
            if host.act == Travel || data.district(host.room) != town {
                continue;
            }
            let Some(venue) = self.return_venue(r.host, town) else {
                self.s.returns.remove(&guest);
                continue;
            };
            let until = now + INVITE_OPEN;
            let detail = format!(
                "{} invited {} to {} to return the welcome at {}.",
                self.name(r.host),
                self.name(guest),
                self.venue_name(venue),
                self.venue_name(r.welcomed_at)
            );
            let id = self.visit_event(
                r.host,
                guest,
                "invited",
                venue,
                VisitMoment::Invited {
                    welcome: r.welcome,
                    until,
                },
                detail.clone(),
                vec![r.welcome],
            );
            self.s.returns.get_mut(&guest).unwrap().invite = Some((id, venue, until));
            self.pin_visit_event(id);
            let a = self.edit(guest);
            a.visit_after = a.visit_after.min(now);
            self.remember(guest, id, detail.clone());
            self.remember(r.host, id, detail);
        }
    }

    /// The host's own local: the nearest open, indoor public room in their
    /// settlement other than their workplace.
    fn return_venue(&self, host: Id, town: Id) -> Option<Id> {
        let data = &self.s.data;
        let home = data.people[host].home;
        data.rooms
            .iter()
            .enumerate()
            .filter(|(r, room)| {
                *r != home
                    && *r != data.people[host].job
                    && !room.private
                    && !room.outdoor
                    && room.ferry.is_none()
                    && room.restricted != Some(true)
                    && room.beds.is_empty()
                    && data.district(*r) == town
            })
            .filter_map(|(r, _)| Some((self.walk_estimate(host, home, r)?, r)))
            .min()
            .map(|(_, r)| r)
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
            let invite = self
                .s
                .returns
                .get(&i)
                .filter(|r| r.host == host)
                .and_then(|r| r.invite)
                .filter(|&(_, venue, _)| venue == plan.to)
                .map(|(id, _, _)| id);
            self.s.visits.insert(
                i,
                Visit {
                    host,
                    venue: plan.to,
                    until: now + minutes + 65,
                    departure: None,
                    reservation: None,
                    arrivals: [None; 2],
                    invite,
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
                    let why = if visit.invite.is_some() {
                        format!(", accepting {}'s invitation", self.name(host))
                    } else {
                        String::new()
                    };
                    let detail = if ferry {
                        format!(
                            "{} boarded the ferry to visit {} at {label}{why}.",
                            self.name(i),
                            self.name(host)
                        )
                    } else {
                        format!(
                            "{} set out to visit {} at {label}{why}.",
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
                        visit.invite.into_iter().collect(),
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
        let returned = visit
            .invite
            .and_then(|_| self.s.returns.remove(&visitor))
            .map(|r| self.venue_name(r.welcomed_at));
        let detail = match &returned {
            Some(first) => format!(
                "{} welcomed {} at {label}, returning the welcome at {first}. They spent a quarter hour catching up.",
                self.name(host),
                self.name(visitor)
            ),
            None => format!(
                "{} welcomed {} at {label}. They spent a quarter hour catching up.",
                self.name(host),
                self.name(visitor)
            ),
        };
        let id = self.visit_event(
            host,
            visitor,
            "welcomed",
            venue,
            VisitMoment::Welcomed { trust_delta },
            detail.clone(),
            visit
                .arrivals
                .into_iter()
                .flatten()
                .chain(visit.invite)
                .collect(),
        );
        // A first welcome is owed back: the guest will ask the host over
        // once home. A returned welcome closes the exchange.
        if returned.is_none() && !self.s.returns.contains_key(&host) {
            self.s.returns.insert(
                host,
                ReturnInvite {
                    host: visitor,
                    welcome: id,
                    welcomed_at: venue,
                    after: now + INVITE_AFTER,
                    invite: None,
                },
            );
        }
        // Both welcomes of an exchange outlive the event log: the first
        // while it is owed, the return while it is recent news.
        if returned.is_some() || self.s.returns.get(&host).is_some_and(|r| r.welcome == id) {
            self.pin_visit_event(id);
        }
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
        for (&guest, r) in &self.returns {
            if guest >= agents.len()
                || r.host >= agents.len()
                || guest == r.host
                || r.welcomed_at >= self.data.rooms.len()
                || r.invite
                    .is_some_and(|(_, venue, _)| venue >= self.data.rooms.len())
            {
                return Err("invalid return invitation".into());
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

    #[test]
    fn welcomed_guest_invites_the_host_back_and_the_host_makes_the_return_trip() {
        let mut sim = Sim::new(42, VILLAGE);
        let resident = |name| {
            sim.s
                .data
                .people
                .iter()
                .position(|p| p.name == name)
                .unwrap()
        };
        let (pia, ana) = (resident("Pia Vale"), resident("Ana Li"));
        let cafe = crate::tests::room(&sim.s.data, "reach-cafe");
        let bay = sim.s.data.district(sim.s.data.people[pia].home);
        let find = |sim: &Sim, kind: &str, actor: Id| {
            sim.s
                .events
                .iter()
                .find(|e| e.system == "visit" && e.kind == kind && e.actor == actor)
                .cloned()
        };
        let mut first = None;
        let mut back = None;
        while sim.s.clock.now < 10 * 1440 && back.is_none() {
            let next = sim.s.clock.now + 60;
            sim.advance(next);
            first = first.or_else(|| find(&sim, "welcomed", ana));
            back = find(&sim, "welcomed", pia);
            // The invitation stays open across a save.
            if sim.s.returns.values().any(|r| r.invite.is_some()) && next % 1440 == 0 {
                let (state, residents) = sim.save_view();
                sim = Sim::restore(state.clone(), residents.to_vec()).unwrap();
            }
        }
        let first = first.expect("Ana welcomed Pia at the cafe first");
        assert_eq!((first.peer, first.room), (Some(pia), cafe));
        let back = back.expect("Pia welcomed Ana back in her own settlement");
        assert_eq!(back.peer, Some(ana));
        assert_eq!(sim.s.data.district(back.room), bay);
        assert!(back.detail.contains("returning the welcome at the Cafe"));
        let invite = sim
            .s
            .events
            .iter()
            .find(|e| e.kind == "invited" && back.parents.contains(&e.id))
            .expect("the return welcome names the invitation as a cause");
        assert_eq!((invite.actor, invite.peer), (pia, Some(ana)));
        assert!(invite.parents.contains(&first.id));
        assert!(matches!(invite.payload, Payload::Visit { venue, .. } if venue == back.room));
        // A real trip: Ana set out from Reach on the invitation and arrived.
        assert!(sim.s.events.iter().any(|e| e.actor == ana
            && matches!(e.kind.as_str(), "departed" | "ferry")
            && e.parents.contains(&invite.id)));
        assert!(sim.s.events.iter().any(|e| e.actor == ana
            && e.kind == "arrived"
            && e.room == back.room
            && back.parents.contains(&e.id)));
        assert!(sim.get(ana).memories.iter().any(|m| m.0 == invite.id));
        assert!(sim.s.returns.is_empty());
    }
}
