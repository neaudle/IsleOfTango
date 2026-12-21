//! Short stays after an ordinary visit across the water.

use super::*;

pub const DESK: &str = "bay-bakery";

pub fn is_guest_room(room: &Room) -> bool {
    room.key.starts_with("bay-inn-room-")
}

pub fn rooms(data: &Content) -> impl Iterator<Item = Id> + '_ {
    data.rooms
        .iter()
        .enumerate()
        .filter(|(_, r)| is_guest_room(r))
        .map(|(id, _)| id)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) enum Stay {
    Seeking {
        until: Minute,
        welcome: u64,
    },
    Booked {
        room: Id,
        slot: Id,
        night: Minute,
        outing: bool,
        leaving: bool,
        checkin: u64,
    },
    Returning {
        checkout: u64,
    },
}

impl State {
    /// The guest room a resident has booked for tonight, where they may sleep.
    pub(super) fn inn_sleep_room(&self, guest: Id) -> Option<Id> {
        match self.inn_stays.get(&guest)? {
            Stay::Booked { room, .. } => Some(*room),
            _ => None,
        }
    }

    pub(super) fn validate_inn(&self, residents: usize) -> Result<(), String> {
        let mut beds = BTreeSet::new();
        for (&guest, stay) in &self.inn_stays {
            if guest >= residents {
                return Err("invalid inn guest".into());
            }
            if let Stay::Booked { room, slot, .. } = *stay
                && (!self
                    .data
                    .rooms
                    .get(room)
                    .is_some_and(|r| is_guest_room(r) && slot < r.beds.len())
                    || !beds.insert((room, slot)))
            {
                return Err("invalid or duplicate inn bed claim".into());
            }
        }
        Ok(())
    }
}

impl Sim {
    pub fn inn_bed(&self, guest: Id) -> Option<(Id, Id)> {
        if let Some(trip) = self.s.tourists.trips.get(&guest) {
            return Some((trip.room, trip.slot));
        }
        match self.s.inn_stays.get(&guest)? {
            Stay::Booked { room, slot, .. } => Some((*room, *slot)),
            _ => None,
        }
    }

    fn inn_desk(&self) -> Option<Id> {
        self.s.data.rooms.iter().position(|r| r.key == DESK)
    }

    pub(super) fn seek_inn_after_visit(&mut self, guest: Id, venue: Id, welcome: u64) {
        let Some(desk) = self.inn_desk() else { return };
        let data = &self.s.data;
        let home = data.people[guest].home;
        let now = self.s.clock.now;
        if data.district(venue) != data.district(desk)
            || data.district(home) == data.district(desk)
            || !(10 * 60..17 * 60).contains(&(now % 1440))
            || rooms(data).next().is_none()
            || !data.route_for(guest, venue, home).is_some_and(|route| {
                route
                    .windows(2)
                    .any(|leg| data.ferry_between(leg[0], leg[1]).is_some())
            })
        {
            return;
        }
        self.s.inn_stays.entry(guest).or_insert(Stay::Seeking {
            until: now + 120,
            welcome,
        });
    }

    pub(super) fn inn_walk(&mut self, i: Id, to: Id) {
        self.edit(i).plan = None;
        self.run_activity_plan(
            i,
            Plan {
                act: Rest,
                to,
                peer: None,
                score: 0,
                visit: None,
                packed: None,
                errand: None,
                chore: None,
                why: None,
            },
        );
    }

    fn inn_event(
        &mut self,
        i: Id,
        kind: &str,
        peer: Option<Id>,
        detail: String,
        parent: u64,
    ) -> u64 {
        self.log(i, "inn", kind, peer, detail, Payload::InnStay, vec![parent])
    }

    pub(super) fn staff_inn(&mut self, i: Id) -> bool {
        let now = self.s.clock.now;
        let Some(desk) = self.inn_desk() else {
            return false;
        };
        if self.s.data.people[i].job != desk {
            return false;
        }
        let resident_waiting = self
            .s
            .inn_stays
            .values()
            .any(|stay| matches!(stay, Stay::Seeking { until, .. } if now < *until));
        let visitor_waiting = self.present[desk]
            .iter()
            .any(|&visitor| self.visitor_needs_innkeeper(visitor, i));
        if !(resident_waiting || visitor_waiting)
            || self.s.data.specialty_proprietor(desk) != Some(i)
            || self.get(i).hunger >= 280
            || self.get(i).ill_until > now
            || self
                .get(i)
                .plan
                .as_ref()
                .is_some_and(|plan| plan.to != desk)
            || self.present[desk]
                .iter()
                .any(|&j| j != i && self.staffing_shop(j, desk))
        {
            return false;
        }
        if self.get(i).room == desk {
            self.edit(i).plan = None;
            self.start(i, Assist, desk, 15);
        } else {
            self.inn_walk(i, desk);
        }
        true
    }

    pub(super) fn continue_inn(&mut self, i: Id) -> bool {
        let Some(stay) = self.s.inn_stays.get(&i).copied() else {
            return false;
        };
        let Some(desk) = self.inn_desk() else {
            self.s.inn_stays.remove(&i);
            return false;
        };
        let now = self.s.clock.now;
        let here = self.get(i).room;
        let home = self.s.data.people[i].home;
        match stay {
            Stay::Seeking { until, welcome } => {
                if here != desk && now < until {
                    self.inn_walk(i, desk);
                    return true;
                }
                let keeper = self
                    .s
                    .data
                    .specialty_proprietor(desk)
                    .filter(|&j| self.staffing_shop(j, desk))
                    .or_else(|| {
                        self.present[desk]
                            .iter()
                            .copied()
                            .find(|&j| self.staffing_shop(j, desk))
                    });
                if here == desk && now < until && keeper.is_none() {
                    self.edit(i).plan = None;
                    self.start(i, Wait, desk, (until - now).min(10));
                    return true;
                }
                let bed = self.available_inn_bed();
                if let (true, Some(keeper), Some((room, slot))) =
                    (here == desk && now < until, keeper, bed)
                {
                    let checkin = self.inn_event(
                        i,
                        "checked in",
                        Some(keeper),
                        format!(
                            "{} checked {} into {}, bed {}.",
                            self.name(keeper),
                            self.name(i),
                            self.s.data.rooms[room].name,
                            slot + 1
                        ),
                        welcome,
                    );
                    self.s.inn_stays.insert(
                        i,
                        Stay::Booked {
                            room,
                            slot,
                            night: now / 1440 * 1440 + 20 * 60,
                            outing: false,
                            leaving: false,
                            checkin,
                        },
                    );
                    self.inn_walk(i, room);
                } else {
                    let reason = if bed.is_none() {
                        "all beds were taken"
                    } else {
                        "the desk was closed"
                    };
                    let checkout = self.inn_event(
                        i,
                        "went home instead",
                        keeper,
                        format!(
                            "{} headed home because {reason} at the Bakery Inn.",
                            self.name(i)
                        ),
                        welcome,
                    );
                    self.s.inn_stays.insert(i, Stay::Returning { checkout });
                    self.inn_walk(i, home);
                }
            }
            Stay::Booked {
                room,
                slot,
                night,
                outing,
                leaving,
                checkin,
            } => {
                if leaving || now >= night + 10 * 60 || (here == room && self.get(i).act == Sleep) {
                    // Keep the bed assigned until the guest reaches the desk.
                    // A deadline releases it if the route becomes blocked.
                    if here != desk && now < night + 12 * 60 {
                        self.s.inn_stays.insert(
                            i,
                            Stay::Booked {
                                room,
                                slot,
                                night,
                                outing,
                                leaving: true,
                                checkin,
                            },
                        );
                        self.inn_walk(i, desk);
                    } else {
                        let checkout = self.inn_event(
                            i,
                            "checked out",
                            None,
                            format!(
                                "{} checked out of the Bakery Inn. Bed {} in {} is free.",
                                self.name(i),
                                slot + 1,
                                self.s.data.rooms[room].name
                            ),
                            checkin,
                        );
                        self.s.inn_stays.insert(i, Stay::Returning { checkout });
                        self.inn_walk(i, home);
                    }
                } else if now >= night && here == room {
                    let sleep = self.s.data.bodies[self.s.data.people[i].body].sleep;
                    self.inn_event(
                        i,
                        "went to bed",
                        None,
                        format!(
                            "{} settled into bed {} in {}.",
                            self.name(i),
                            slot + 1,
                            self.s.data.rooms[room].name
                        ),
                        checkin,
                    );
                    self.start(i, Sleep, room, sleep);
                } else if now < night && here == room && !outing {
                    self.s.inn_stays.insert(
                        i,
                        Stay::Booked {
                            room,
                            slot,
                            night,
                            outing: true,
                            leaving,
                            checkin,
                        },
                    );
                    let pavilion = self
                        .s
                        .data
                        .rooms
                        .iter()
                        .position(|r| r.key == "bay-pavilion");
                    if let Some(pavilion) = pavilion {
                        self.inn_walk(i, pavilion);
                    } else {
                        self.start(i, Wait, here, night - now);
                    }
                } else if now < night && self.get(i).plan.as_ref().is_some_and(|p| p.to != room) {
                    let to = self.get(i).plan.as_ref().unwrap().to;
                    self.inn_walk(i, to);
                } else if here != room {
                    self.inn_walk(i, room);
                } else {
                    self.start(i, Wait, here, night - now);
                }
            }
            Stay::Returning { checkout } => {
                if self.s.data.district(here) == self.s.data.district(home) {
                    self.s.inn_stays.remove(&i);
                    self.inn_event(
                        i,
                        "left the Bay",
                        None,
                        format!(
                            "{} made it back across the water after visiting Lantern Bay.",
                            self.name(i)
                        ),
                        checkout,
                    );
                    return false;
                }
                self.inn_walk(i, home);
            }
        }
        true
    }

    /// Whether a resident guest or a visitor holds this bed.
    fn inn_bed_taken(&self, room: Id, slot: Id) -> bool {
        self.s.inn_stays.values().any(
            |stay| matches!(stay, Stay::Booked { room: r, slot: s, .. } if (*r, *s) == (room, slot)),
        ) || self
            .s
            .tourists
            .trips
            .values()
            .any(|trip| (trip.room, trip.slot) == (room, slot))
    }

    /// Inn beds nobody holds.
    pub fn free_inn_beds(&self) -> usize {
        rooms(&self.s.data)
            .map(|room| {
                (0..self.s.data.rooms[room].beds.len())
                    .filter(|&slot| !self.inn_bed_taken(room, slot))
                    .count()
            })
            .sum()
    }

    pub(super) fn available_inn_bed(&self) -> Option<(Id, Id)> {
        rooms(&self.s.data)
            .filter_map(|room| {
                let occupied = |slot| self.inn_bed_taken(room, slot);
                let beds = self.s.data.rooms[room].beds.len();
                let slot = (0..beds).find(|&slot| !occupied(slot))?;
                Some(((0..beds).any(occupied), room, slot))
            })
            .min()
            .map(|(_, room, slot)| (room, slot))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beds_are_exclusive_and_guests_share_only_when_needed() {
        let mut sim = Sim::new(42, ISLAND);
        let mut claims = Vec::new();
        for guest in 0..3 {
            let (room, slot) = sim.available_inn_bed().expect("a free bed");
            claims.push((room, slot));
            sim.s.inn_stays.insert(
                guest,
                Stay::Booked {
                    room,
                    slot,
                    night: 1200,
                    outing: false,
                    leaving: false,
                    checkin: 0,
                },
            );
        }
        assert_ne!(claims[0].0, claims[1].0);
        assert_eq!(claims[0].0, claims[2].0);
        assert_ne!(claims[0].1, claims[2].1);
        assert_eq!(sim.available_inn_bed(), None);
        sim.s.inn_stays.remove(&0);
        assert_eq!(sim.available_inn_bed(), Some(claims[0]));
    }

    /// A resident who checked in after a visit may sleep in the booked inn
    /// room, but not in another guest room or before booking.
    #[test]
    fn a_booked_guest_may_sleep_only_in_the_booked_room() {
        let mut sim = Sim::new(42, ISLAND);
        let guest = 0;
        let (room, slot) = sim.available_inn_bed().expect("a free bed");
        let other = rooms(&sim.s.data)
            .find(|&r| r != room)
            .expect("a second guest room");
        let mut asleep = sim.get(guest).clone();
        asleep.act = Sleep;
        asleep.room = room;
        asleep.target = room;
        let ok = |sim: &Sim, a: &Agent| {
            sim.s
                .data
                .lodging_location_ok(guest, a, sim.s.inn_sleep_room(guest))
        };
        assert!(!ok(&sim, &asleep), "no booking yet");
        sim.s.inn_stays.insert(
            guest,
            Stay::Booked {
                room,
                slot,
                night: 1200,
                outing: false,
                leaving: false,
                checkin: 0,
            },
        );
        assert!(ok(&sim, &asleep), "asleep in the booked room");
        let mut elsewhere = asleep.clone();
        elsewhere.room = other;
        elsewhere.target = other;
        assert!(!ok(&sim, &elsewhere), "asleep in someone else's room");
    }
}
