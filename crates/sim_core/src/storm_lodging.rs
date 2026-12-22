//! Overnight hospitality after a storm strips a front-room roof.

use super::*;

impl Sim {
    pub(super) fn resident_route(
        &self,
        i: Id,
        from: Id,
        to: Id,
        act: Option<Act>,
    ) -> Result<Vec<Id>, Blocked> {
        let room = self
            .agents
            .get(i)
            .and_then(|a| a.storm_lodging)
            .map(|bed| bed.room);
        let path =
            self.s
                .data
                .lodging_route(i, from, to, room, room.filter(|_| act == Some(Sleep)))?;
        let path = self.route_during_ferry_outage(i, from, to, act, path);
        self.check_steps(i, from, &path)?;
        Ok(path)
    }

    pub(super) fn decision_route(&self, i: Id, from: Id, plan: &Plan) -> Result<Vec<Id>, Blocked> {
        let held = self.get(i).storm_lodging.map(|bed| bed.room);
        // The sleep provider has already checked the host and an available
        // place. Dispatch checks both again before granting entry.
        let offered = (plan.act == Sleep && self.front_room_lost(self.s.data.people[i].home))
            .then_some(plan.to);
        let path = self.s.data.lodging_route(i, from, plan.to, held, offered)?;
        let path = self.route_during_ferry_outage(i, from, plan.to, Some(plan.act), path);
        self.check_steps(i, from, &path)?;
        Ok(path)
    }

    pub(super) fn storm_lodging_offer(&self, i: Id) -> Option<StormLodging> {
        let d = &self.s.data;
        let home = d.people[i].home;
        if !self.front_room_lost(home) || d.people[i].machine.is_some() {
            return None;
        }
        let a = self.get(i);
        if let Some(bed) = a.storm_lodging
            && (a.room == bed.room
                || !self.front_room_lost(bed.room)
                    && !self.door_stuck(bed.room)
                    && self.wastewater_room_open(bed.room))
        {
            return Some(bed);
        }
        let family = self.household(home);
        let local = d.district(home);
        let available = |room: Id, host: Option<Id>| {
            if !self.wastewater_room_open(room) {
                return None;
            }
            let r: &Room = &d.rooms[room];
            let residents = if host.is_some() {
                self.household(room).len()
            } else {
                0
            };
            let slots = r.capacity.saturating_sub(residents);
            let slot = (0..slots).find(|&slot| {
                d.storm_bedroll(room, slot).is_some()
                    && !self.agents.iter().any(|guest| {
                        guest
                            .storm_lodging
                            .is_some_and(|bed| bed.room == room && bed.slot == slot)
                    })
            })?;
            let from = a.storm_lodging.map(|bed| bed.room);
            let path = d.lodging_route(i, a.room, room, from, Some(room)).ok()?;
            self.check_steps(i, a.room, &path).ok()?;
            (!self.ferry_blocks_route(a.room, &path)).then_some(StormLodging { room, slot, host })
        };
        let host = self
            .active_residents()
            .filter(|p| {
                let room = p.home;
                p.machine.is_none()
                    && p.age >= 18
                    && p.community >= 20
                    && room != home
                    && d.district(room) == local
                    && d.rooms[room].rule() == Entry::Household
                    && d.is_home(room)
                    && !self.front_room_lost(room)
                    && !self.door_stuck(room)
            })
            .filter_map(|p| {
                let bonds = &self.get(p.id).bonds;
                if family
                    .iter()
                    .any(|j| bonds.get(j).is_some_and(|b| b.rift.is_some()))
                {
                    return None;
                }
                let trust = family
                    .iter()
                    .filter_map(|j| bonds.get(j))
                    .map(|b| b.trust)
                    .max()
                    .unwrap_or(0);
                let together = family.iter().any(|&j| {
                    self.get(j)
                        .storm_lodging
                        .is_some_and(|bed| bed.room == p.home)
                });
                let r = &d.rooms[p.home];
                let h = &d.rooms[home];
                let distance = (r.x - h.x).hypot(r.y - h.y);
                Some(((together, trust), distance, available(p.home, Some(p.id))?))
            })
            .min_by(|a, b| {
                b.0.cmp(&a.0)
                    .then(a.1.total_cmp(&b.1))
                    .then(a.2.room.cmp(&b.2.room))
            })
            .map(|(_, _, bed)| bed);
        host.or_else(|| {
            let gather = self.storm_refuge(home)?;
            // Two towns gather outside. Their indoor meeting rooms take the
            // bedrolls when the yard or pavilion can't shelter sleepers.
            let room = if d.rooms[gather].outdoor {
                let key = match d.rooms[gather].key.as_str() {
                    "reach-hall-yard" => "reach-cooperative",
                    "bay-pavilion" => "bay-council",
                    _ => return None,
                };
                d.rooms.iter().position(|r| r.key == key)?
            } else {
                gather
            };
            available(room, None)
        })
    }

    pub(super) fn home_sleep_room(&self, i: Id) -> Id {
        let d = &self.s.data;
        #[cfg(test)]
        if self.control == crate::controls::Arm::HomeSleep {
            return d.people[i].home;
        }
        d.bed_location(i).map_or(d.people[i].home, |(room, _)| room)
    }

    pub(super) fn prepare_sleep(&mut self, i: Id, plan: &mut Plan) {
        let bed = self.storm_lodging_offer(i);
        let old = self.get(i).storm_lodging;
        if old.is_none_or(|bed| bed.room != self.get(i).room) || bed.is_some() {
            self.edit(i).storm_lodging = bed;
        }
        plan.to = bed.map_or_else(|| self.home_sleep_room(i), |bed| bed.room);
        if let Some(why) = &mut plan.why {
            why.room_choice = bed.map(|bed| self.storm_sleep_reason(bed));
        }
    }

    pub(super) fn storm_sleep_reason(&self, bed: StormLodging) -> String {
        let d = &self.s.data;
        let room = &d.rooms[bed.room].name;
        match bed.host {
            Some(host) => format!(
                "{} made up a bed at {room} while the roof is open.",
                d.people[host].name
            ),
            None => format!("There is a bedroll at {room} while the roof is open."),
        }
    }

    pub(super) fn note_storm_sleep(&mut self, i: Id) {
        let Some(bed) = self
            .get(i)
            .storm_lodging
            .filter(|bed| bed.room == self.get(i).room)
        else {
            return;
        };
        let d = &self.s.data;
        let home = d.people[i].home;
        let detail = format!(
            "{} went to sleep on a bedroll at {}. {}",
            d.people[i].name,
            d.rooms[bed.room].name,
            self.storm_sleep_reason(bed)
        );
        self.log(
            i,
            "weather",
            "storm lodging",
            bed.host,
            detail,
            Payload::Activity {
                act: Sleep,
                object: None,
                hobby: None,
                precip: false,
            },
            self.upkeep(home).storm.report.into_iter().collect(),
        );
    }
}

impl Content {
    /// `inn` is the guest room the resident has booked at the inn, if any:
    /// a booked guest sleeps there instead of at home.
    pub(super) fn lodging_location_ok(&self, i: Id, a: &Agent, inn: Option<Id>) -> bool {
        let home = self.people[i].home;
        let bed = a.storm_lodging.filter(|bed| {
            bed.room != home
                && self.rooms.get(bed.room).is_some_and(|r| {
                    r.rule()
                        == if bed.host.is_some() {
                            Entry::Household
                        } else {
                            Entry::Public
                        }
                })
                && self.storm_bedroll(bed.room, bed.slot).is_some()
                && bed.host.is_none_or(|host| self.people.get(host).is_some())
        });
        let guest_at = |room| bed.is_some_and(|bed| bed.room == room);
        (a.storm_lodging.is_none() || bed.is_some())
            && (self.can_enter(i, a.room) || guest_at(a.room))
            && (self.can_enter(i, a.target) || guest_at(a.target))
            && (a.act != Sleep
                || self.household_room(a.room) == home
                || guest_at(a.room)
                || inn == Some(a.room))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_displaced_household_walks_to_bed_then_sleeps_at_home_after_repair() {
        let mut sim = Sim::new(42, ISLAND);
        let i = 0;
        let home = sim.s.data.people[i].home;
        let now = sim.s.clock.now;
        sim.s.upkeep.entry(home).or_default().storm.failed = Some(now);
        let bed = sim.storm_lodging_offer(i).expect("a sheltered place");
        let host = bed.host.expect("a willing neighbour");
        let control = sim.s.data.people[host].home;
        assert!(!sim.front_room_lost(control));
        assert!(sim.storm_lodging_offer(host).is_none());
        assert!(!sim.s.data.can_enter(i, bed.room));

        // A tired resident chooses lodging through the same provider used
        // at bedtime in an ordinary run.
        sim.edit(i).fatigue = 1150;
        sim.edit(i).hunger = 0;
        let (plan, ..) = sim.choose(i);
        assert_eq!((plan.act, plan.to), (Sleep, bed.room));
        sim.run_plan(i, plan);
        assert_eq!(sim.get(i).act, Travel);
        assert_eq!(sim.get(i).plan.as_ref().unwrap().to, bed.room);
        sim.check();
        let (state, agents) = sim.snapshot();
        let mut sim =
            Sim::restore(state, agents).expect("the invitation survives reloading mid-walk");
        for _ in 0..12 {
            if sim.get(i).act == Sleep {
                break;
            }
            sim.advance(sim.get(i).end);
        }
        assert_eq!((sim.get(i).act, sim.get(i).room), (Sleep, bed.room));
        assert_eq!(sim.get(i).storm_lodging, Some(bed));
        assert!(sim.s.data.storm_bed_pose(bed, 0.5, 420.).is_some());
        assert!(sim.resident_route(i, bed.room, home, None).is_ok());
        assert!(sim.resident_route(i, home, bed.room, None).is_err());
        sim.check();

        let wake = sim.get(i).end;
        sim.s.upkeep.get_mut(&home).unwrap().storm = Fixture::default();
        assert!(sim.storm_lodging_offer(i).is_none());
        for t in (wake..wake + 2 * 1440).step_by(15) {
            sim.advance(t);
            if sim.get(i).act == Sleep && sim.get(i).room == home {
                break;
            }
        }
        assert_eq!((sim.get(i).act, sim.get(i).room), (Sleep, home));
        assert!(sim.get(i).storm_lodging.is_none());
        sim.check();
    }
}
