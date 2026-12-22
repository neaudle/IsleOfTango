//! Appointments between friends and a first visit from Kittiwake. Both walk ordinary plans
//! and can only greet once they are waiting at the same venue.

use crate::decide::{Ctx, Offers};

use super::*;

const GREETING_MINUTES: Minute = 16;
const EXCHANGE_DAY: Minute = 5;
const EXCHANGE_OPEN: Minute = 10 * 60;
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
    MeetingPlanned,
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
    #[serde(default)]
    weather_exchange: bool,
}

/// A welcome to be returned. Keyed in `State::returns` by the original host,
/// who becomes the guest; `host` is the person they welcomed.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct ReturnInvite {
    host: Id,
    /// The original welcome, and where it was given.
    welcome: u64,
    welcomed_at: Id,
    after: Minute,
    /// Once asked: the invitation event, where to meet, and when it lapses.
    invite: Option<(u64, Id, Minute)>,
    #[serde(default)]
    weather_exchange: bool,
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

    /// Whether the resident's written shift keeps them at work at any point
    /// in `from..to`. Friends know each other's hours: nobody sets out to
    /// meet a host who will be at work when they arrive.
    fn works_during(&self, i: Id, from: Minute, to: Minute) -> bool {
        let data = &self.s.data;
        let p = &data.people[i];
        if p.born_at.is_some() || p.is_tourist() {
            return false;
        }
        let (open, minutes) = data.work_schedule(i, false);
        ((from / RETRY).saturating_sub(1)..=to / RETRY)
            .filter(|day| day % 7 < 5)
            .any(|day| {
                let start = day * RETRY + open % RETRY;
                start < to && from < start + minutes
            })
    }

    /// An agreed meeting takes precedence over discretionary plans once
    /// each participant finishes their current activity and is free to go.
    pub(super) fn weather_exchange_plan(&self, i: Id) -> Option<Plan> {
        let (visitor, visit) = self.visit_with(i)?;
        if !visit.weather_exchange || !self.free_to_visit(i) {
            return None;
        }
        let (role, peer) = if i == visitor {
            (VisitRole::Visitor, visit.host)
        } else {
            (VisitRole::Host, visitor)
        };
        Some(Plan {
            why: None,
            act: Personal,
            to: visit.venue,
            peer: Some(peer),
            visit: Some(role),
            score: 0,
            packed: None,
            errand: None,
            chore: None,
        })
    }

    fn plan_weather_exchange(&mut self) {
        let now = self.s.clock.now;
        if self.s.weather_exchange_planned
            || !(EXCHANGE_DAY * RETRY + EXCHANGE_OPEN..EXCHANGE_DAY * RETRY + 12 * 60)
                .contains(&now)
        {
            return;
        }
        let data = &self.s.data;
        let resident = |name| {
            self.active_residents()
                .find(|p| p.name == name)
                .map(|p| p.id)
        };
        let (Some(visitor), Some(host), Some(venue)) = (
            resident("Marit Quill"),
            resident("Cal Hill"),
            data.rooms.iter().position(|r| r.key == "bay-pavilion"),
        ) else {
            return;
        };
        if [visitor, host]
            .into_iter()
            .any(|i| self.visit_with(i).is_some() || self.s.returns.contains_key(&i))
            || data.district(self.get(visitor).room) != data.district(data.people[visitor].home)
            || self
                .walk_estimate(visitor, self.get(visitor).room, venue)
                .is_none()
        {
            return;
        }
        self.s.weather_exchange_planned = true;
        let notice = self.visit_event(
            visitor,
            host,
            "meeting planned",
            venue,
            VisitMoment::MeetingPlanned,
            format!(
                "{} plans to take the ferry from Kittiwake for a day visit and compare weather logs with {} at {}.",
                self.name(visitor),
                self.name(host),
                self.venue_name(venue)
            ),
            vec![],
        );
        self.s.visits.insert(
            visitor,
            Visit {
                host,
                venue,
                until: EXCHANGE_DAY * RETRY + 14 * 60,
                departure: Some(notice),
                reservation: None,
                arrivals: [None; 2],
                invite: None,
                weather_exchange: true,
            },
        );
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
                && self.active_resident(host).is_some()
                && self.visit_with(host).is_none()
                && self.friends(i, host)
                && self.friends(host, i)
                && let Some(minutes) = self.walk_estimate(i, a.room, venue)
                && minutes <= 150
                && a.hunger + minutes as i32 + GREETING_MINUTES as i32 <= 320
                && !self.works_during(host, now, now + minutes + GREETING_MINUTES)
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
                let host = self.active_resident(j)?;
                let town = data.district(host.home);
                if town == cx.home || host.machine.is_some() || !self.friends(j, i) {
                    return None;
                }
                let (_, venue, minutes) = self
                    .visit_venues(j, town)
                    .filter_map(|(host_minutes, venue)| {
                        let minutes = self.walk_estimate(i, a.room, venue)?;
                        (minutes <= 125
                            && a.hunger + minutes as i32 + GREETING_MINUTES as i32 <= 320
                            && !self.works_during(j, now, now + minutes + GREETING_MINUTES))
                        .then_some((host_minutes, venue, minutes))
                    })
                    .min()?;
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
                let reason = if !v.weather_exchange
                    && (!self.friends(i, v.host) || !self.friends(v.host, i))
                {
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
        self.plan_weather_exchange();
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
            if !r.weather_exchange && (!self.friends(guest, r.host) || !self.friends(r.host, guest))
            {
                self.s.returns.remove(&guest);
                continue;
            }
            let data = &self.s.data;
            let host = self.get(r.host);
            let town = data.district(data.people[r.host].home);
            if host.act == Travel || data.district(host.room) != town {
                continue;
            }
            let venue = if r.weather_exchange {
                data.rooms.iter().position(|room| room.key == "kitt-hall")
            } else {
                self.visit_venues(r.host, town)
                    .min()
                    .map(|(_, venue)| venue)
            };
            let Some(venue) = venue else {
                self.s.returns.remove(&guest);
                continue;
            };
            let until = now
                + if r.weather_exchange {
                    4 * 60
                } else {
                    INVITE_OPEN
                };
            if r.weather_exchange
                && [guest, r.host]
                    .into_iter()
                    .any(|i| self.visit_with(i).is_some())
            {
                continue;
            }
            let detail = if r.weather_exchange {
                format!(
                    "After the welcome at the Pavilion, {} set aside time to visit {} at {} and see how Kittiwake keeps its weather records.",
                    self.name(guest),
                    self.name(r.host),
                    self.venue_name(venue)
                )
            } else {
                format!(
                    "{} invited {} to {} to return the welcome at {}.",
                    self.name(r.host),
                    self.name(guest),
                    self.venue_name(venue),
                    self.venue_name(r.welcomed_at)
                )
            };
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
            if r.weather_exchange {
                self.s.visits.insert(
                    guest,
                    Visit {
                        host: r.host,
                        venue,
                        until,
                        departure: Some(id),
                        reservation: None,
                        arrivals: [None; 2],
                        invite: Some(id),
                        weather_exchange: true,
                    },
                );
            }
            let a = self.edit(guest);
            a.visit_after = a.visit_after.min(now);
            self.remember(guest, id, detail.clone());
            self.remember(r.host, id, detail);
        }
    }

    /// The host's own local: the nearest open, indoor public room in their
    /// settlement other than their workplace.
    fn visit_venues(&self, host: Id, town: Id) -> impl Iterator<Item = (Minute, Id)> + '_ {
        let data = &self.s.data;
        let home = data.people[host].home;
        data.rooms
            .iter()
            .enumerate()
            .filter(move |(r, room)| {
                *r != home
                    && *r != data.people[host].job
                    && !room.private
                    && !room.outdoor
                    && room.ferry.is_none()
                    && room.restricted != Some(true)
                    && room.beds.is_empty()
                    && data.district(*r) == town
            })
            .filter_map(move |(r, _)| Some((self.walk_estimate(host, home, r)?, r)))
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
                    weather_exchange: false,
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
            if self.get(i).crowd_wait.is_some() {
                return;
            }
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
                    let cause = if visit.weather_exchange {
                        visit.departure
                    } else {
                        visit.invite
                    };
                    let id = self.visit_event(
                        i,
                        host,
                        if ferry { "ferry" } else { "departed" },
                        visit.venue,
                        VisitMoment::Departed { next, ferry },
                        detail,
                        cause.into_iter().collect(),
                    );
                    if visit.departure.is_none() || (visit.weather_exchange && ferry) {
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
            let trust = self.get(i).bonds.get(&j).map_or(0, |b| b.trust);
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
            None if visit.weather_exchange => format!(
                "{} welcomed {} at {label}. They compared weather logs and agreed to meet again on Kittiwake.",
                self.name(host),
                self.name(visitor),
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
        // The weather exchange is a day visit with a meeting on the other
        // island the next morning. Let the visitor's usual routine take
        // them home instead of asking them to book an overnight stay.
        if !visit.weather_exchange {
            self.seek_inn_after_visit(visitor, venue, id);
        }
        // A first welcome is owed back: the guest will ask the host over
        // once home. A returned welcome closes the exchange.
        if returned.is_none() && !self.s.returns.contains_key(&host) {
            self.s.returns.insert(
                host,
                ReturnInvite {
                    host: visitor,
                    welcome: id,
                    welcomed_at: venue,
                    after: if visit.weather_exchange {
                        (now / RETRY + 1) * RETRY + EXCHANGE_OPEN
                    } else {
                        now + INVITE_AFTER
                    },
                    invite: None,
                    weather_exchange: visit.weather_exchange,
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
            let bond = a.bonds.entry(j).or_default();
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
        if visit.weather_exchange && visit.invite.is_some() {
            self.s.returns.remove(&visitor);
            self.prune_visit_pins();
        }
        for i in [visitor, visit.host] {
            let a = self.edit(i);
            a.visit_after = a.visit_after.max(retry_at);
            if a.plan.as_ref().is_some_and(|p| p.visit.is_some()) {
                a.plan = None;
            }
        }
        let detail = if visit.weather_exchange {
            format!(
                "{} missed the meeting with {} at {} because {reason}.",
                self.name(visitor),
                self.name(visit.host),
                self.venue_name(visit.venue),
            )
        } else {
            format!(
                "{} put off visiting {} until another day because {reason}.",
                self.name(visitor),
                self.name(visit.host)
            )
        };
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
        if visit.weather_exchange {
            self.remember(visit.host, id, detail.clone());
        }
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
    fn ordinary_friends_exchange_welcomes_across_settlements() {
        let mut sim = Sim::new(42, ISLAND);
        sim.advance(14 * RETRY);

        let pins = &sim.s.visit_pins;
        let data = &sim.s.data;
        let mut pairs = BTreeSet::new();
        let mut outside_reach = false;
        for back in pins.values().filter(|event| event.kind == "welcomed") {
            for invite in back.parents.iter().filter_map(|id| pins.get(id)) {
                let Payload::Visit {
                    moment: VisitMoment::Invited { welcome, .. },
                    ..
                } = invite.payload
                else {
                    continue;
                };
                let first = &pins[&welcome];
                // The weather-log meeting has its own scheduled trigger.
                if first.detail.contains("compared weather logs") {
                    continue;
                }
                assert_eq!(first.peer, Some(back.actor));
                assert_eq!(back.peer, Some(first.actor));
                let first_town = data.district(first.room);
                assert_ne!(first_town, data.district(back.room));
                pairs.insert((first.actor.min(back.actor), first.actor.max(back.actor)));
                outside_reach |= data.settlements[first_town].name != "Kettle Reach";
            }
        }
        assert!(pairs.len() >= 2, "completed pairs: {pairs:?}");
        assert!(outside_reach, "all first welcomes were in Kettle Reach");
    }

    #[test]
    fn kittiwake_welcome_changes_the_next_day_only_if_the_ferry_sails() {
        let mut sim = Sim::new(42, ISLAND);
        let data = &sim.s.data;
        let marit = data
            .people
            .iter()
            .position(|p| p.name == "Marit Quill")
            .unwrap();
        let cal = data
            .people
            .iter()
            .position(|p| p.name == "Cal Hill")
            .unwrap();
        let ferry = crate::tests::room(data, "kitt-ferry");
        let pier = crate::tests::room(data, "bay-isle-pier");
        let pavilion = crate::tests::room(data, "bay-pavilion");
        let hall = crate::tests::room(data, "kitt-hall");
        let start = EXCHANGE_DAY * RETRY + EXCHANGE_OPEN;
        sim.advance(start - 1);

        let (mut closed_state, agents) = sim.snapshot();
        closed_state.data.rooms[ferry]
            .ferry
            .as_mut()
            .unwrap()
            .max_wind_kmh = 0;
        let mut closed = Sim::restore(closed_state, agents).unwrap();

        let crossing = |sim: &Sim, i, from, to| {
            let a = sim.get(i);
            (a.act, a.room, a.target) == (Travel, from, to)
                && a.end > sim.s.clock.now
                && a.plan
                    .as_ref()
                    .is_some_and(|p| p.visit == Some(VisitRole::Visitor))
        };
        let mut landing = None;
        let mut welcome = None;
        for t in start..start + 4 * 60 {
            sim.advance(t);
            closed.advance(t);
            assert!(!crossing(&closed, marit, ferry, pier));
            if landing.is_none() && crossing(&sim, marit, ferry, pier) {
                landing = Some(sim.get(marit).end);
                let (state, agents) = sim.snapshot();
                sim = Sim::restore(state, agents).unwrap();
            }
            if Some(t) == landing {
                assert_eq!(sim.get(marit).room, pier);
                assert!(
                    sim.get(marit)
                        .plan
                        .as_ref()
                        .is_some_and(|p| p.to == pavilion)
                );
            }
            if sim.get(marit).act == Talk && sim.get(marit).partner == Some(cal) {
                assert_eq!(sim.get(marit).room, pavilion);
                assert_eq!(sim.get(cal).room, pavilion);
                welcome = sim
                    .s
                    .visit_pins
                    .values()
                    .find(|event| {
                        event.kind == "welcomed" && event.actor == cal && event.peer == Some(marit)
                    })
                    .map(|event| event.id);
            }
        }
        let welcome = welcome.expect("Cal meets Marit after she takes the ferry to the Bay");
        assert!(landing.is_some());
        assert!(closed.s.weather_exchange_planned);
        assert!(!closed.s.returns.contains_key(&cal));
        assert!(
            closed
                .get(marit)
                .memories
                .iter()
                .any(|(_, line)| line.contains("high winds suspended the ferry"))
        );

        let morning = start + RETRY;
        let mut return_crossing = false;
        for t in morning..morning + 4 * 60 {
            sim.advance(t);
            closed.advance(t);
            return_crossing |= crossing(&sim, cal, pier, ferry);
            assert!(!crossing(&closed, cal, pier, ferry));
            if sim.get(cal).act == Talk
                && sim.get(cal).room == hall
                && sim.get(cal).partner == Some(marit)
            {
                break;
            }
        }
        assert!(
            return_crossing,
            "return invitation: {:?}; Cal: {:?}; Marit: {:?}; visit events: {:?}",
            sim.s.returns.get(&cal),
            (sim.get(cal).act, &sim.s.data.rooms[sim.get(cal).room].key),
            (
                sim.get(marit).act,
                &sim.s.data.rooms[sim.get(marit).room].key
            ),
            sim.s
                .events
                .iter()
                .filter(|e| e.time >= morning
                    && e.system == "visit"
                    && [cal, marit].contains(&e.actor))
                .map(|e| (e.time % RETRY, &e.detail))
                .collect::<Vec<_>>(),
        );
        assert_eq!(
            (sim.get(cal).room, sim.get(cal).partner),
            (hall, Some(marit))
        );
        assert!(sim.s.visit_pins.values().any(|e| e.kind == "invited"
            && e.parents.contains(&welcome)
            && e.time / RETRY == EXCHANGE_DAY + 1));
        assert!(
            !closed
                .s
                .visit_pins
                .values()
                .any(|e| e.actor == marit && e.peer == Some(cal))
        );
        assert_eq!(sim.s.data.people.len(), ISLAND);
        assert_eq!(closed.s.data.people.len(), ISLAND);
    }

    fn visit_plan(to: Id, peer: Id, role: VisitRole) -> Plan {
        Plan {
            act: Personal,
            to,
            peer: Some(peer),
            score: 0,
            visit: Some(role),
            packed: None,
            errand: None,
            chore: None,
            why: None,
        }
    }

    fn cafe_visit() -> (Sim, Id, Id, Id) {
        // Begin at the Bay landing with the two friends free to meet.
        let (mut state, mut residents) = Sim::initial_state(42, VILLAGE);
        let resident = |name| {
            state
                .data
                .people
                .iter()
                .position(|p| p.name == name)
                .unwrap()
        };
        let (pia, ana) = (resident("Pia Vale"), resident("Ana Li"));
        let cafe = crate::tests::room(&state.data, "reach-cafe");
        let ferry = crate::tests::room(&state.data, "bay-ferry");
        let now = 17 * 60;
        state.clock.now = now;
        for a in &mut residents {
            a.start = now;
            a.end = now + 180;
        }
        for (who, room, end) in [(pia, ferry, now + 1), (ana, cafe, now + 2)] {
            let a = &mut residents[who];
            a.room = room;
            a.target = room;
            a.act = Wait;
            a.end = end;
        }
        state
            .assigned
            .insert(pia, visit_plan(cafe, ana, VisitRole::Visitor));
        state
            .assigned
            .insert(ana, visit_plan(cafe, pia, VisitRole::Host));
        (Sim::restore(state, residents).unwrap(), pia, ana, cafe)
    }

    #[test]
    fn personal_visit_by_ferry_welcomes_both_friends_or_reschedules_if_host_is_working() {
        let (mut sim, pia, ana, cafe) = cafe_visit();
        let now = sim.s.clock.now;
        sim.advance(now + 1);
        assert!(sim.friends(pia, ana) && sim.friends(ana, pia));
        assert_eq!(sim.get(pia).act, Travel);
        let (from, to) = (sim.get(pia).room, sim.get(pia).target);
        assert!(sim.s.data.ferry_between(from, to).is_some());
        assert!(sim.s.events.iter().any(|e| e.actor == pia
            && e.peer == Some(ana)
            && matches!(
                e.payload,
                Payload::Visit {
                    moment: VisitMoment::Departed { ferry: true, .. },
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
        host.end = now + 180;
        host.plan = None;
        host.session = None;
        host.seat = None;
        let mut busy_state = state.clone();
        busy_state.assigned.remove(&ana);
        let mut busy = Sim::restore(busy_state, busy_residents).unwrap();
        let mut resumed = Sim::restore(state.clone(), residents.to_vec()).unwrap();

        for run in [&mut sim, &mut resumed] {
            while run.s.visits.contains_key(&pia) && run.s.clock.now < now + 120 {
                run.advance(run.s.clock.now + 1);
            }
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

        while busy.s.visits.contains_key(&pia) && busy.s.clock.now < now + 120 {
            busy.advance(busy.s.clock.now + 1);
        }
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
        let (mut sim, pia, ana, cafe) = cafe_visit();
        let deadline = sim.s.clock.now + 120;
        sim.advance(sim.s.clock.now + 1);
        while sim.s.visits.contains_key(&pia) && sim.s.clock.now < deadline {
            sim.advance(sim.s.clock.now + 1);
        }
        let first = sim
            .s
            .visit_pins
            .values()
            .find(|e| e.kind == "welcomed" && e.actor == ana)
            .expect("Ana welcomed Pia at the cafe first");
        assert_eq!((first.peer, first.room), (Some(pia), cafe));
        assert!(
            first
                .detail
                .starts_with("Ana Li welcomed Pia Vale at the Cafe in Kettle Reach.")
        );
        let first = first.id;

        // Give both friends the next evening free and put them back in their
        // own settlements. The kernel still owes and issues the invitation.
        let next_evening = RETRY + 17 * 60;
        let (state, mut residents) = sim.snapshot();
        for a in &mut residents {
            a.end = next_evening + 180;
        }
        for who in [pia, ana] {
            let a = &mut residents[who];
            a.room = state.data.people[who].home;
            a.target = a.room;
            a.act = Wait;
            a.start = state.clock.now;
            a.partner = None;
        }
        sim = Sim::restore(state, residents).unwrap();
        sim.advance(next_evening);
        sim.update_return_invites();
        let (invitation, venue, _) = sim.s.returns[&ana]
            .invite
            .expect("Pia issued the invitation from her own settlement");

        // Save with the invitation open, then let the two residents execute
        // their appointment through the ordinary travel and visit handlers.
        let (mut state, mut residents) = sim.snapshot();
        let bay = state.data.district(state.data.people[pia].home);
        residents[ana].start = next_evening;
        residents[ana].end = next_evening + 1;
        residents[pia].start = next_evening;
        residents[pia].room = venue;
        residents[pia].target = venue;
        residents[pia].end = next_evening + 2;
        state
            .assigned
            .insert(ana, visit_plan(venue, pia, VisitRole::Visitor));
        state
            .assigned
            .insert(pia, visit_plan(venue, ana, VisitRole::Host));
        sim = Sim::restore(state, residents).unwrap();
        sim.advance(next_evening + 1);
        while sim.s.visits.contains_key(&ana) && sim.s.clock.now < next_evening + 150 {
            sim.advance(sim.s.clock.now + 1);
        }
        let back = sim
            .s
            .visit_pins
            .values()
            .find(|e| e.kind == "welcomed" && e.actor == pia && e.parents.contains(&invitation))
            .expect("Pia welcomed Ana back in her own settlement");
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
        assert!(invite.parents.contains(&first));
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
