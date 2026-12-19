//! A disabled boat keeps its sailor aboard until a harbor hand can reach it.
use super::*;

const CHECK_AGAIN: Minute = 10;

impl Sim {
    pub(super) fn stop_offshore(
        &mut self,
        i: Id,
        water: Id,
        boat: u32,
        fault: usize,
        incident: u64,
    ) {
        if self.s.boat_assists.contains_key(&i) {
            return;
        }
        // A responder can suffer their own breakdown on the way out.
        if let Some(owner) = self.assisted_by(i) {
            self.s.boat_assists.get_mut(&owner).unwrap().responder = None;
            self.boat_update(
                owner,
                owner,
                "waiting",
                "is still waiting for another seaworthy boat",
            );
        }
        self.s.boat_assists.insert(
            i,
            BoatAssist {
                boat,
                water,
                fault,
                stopped: self.s.clock.now,
                incident,
                latest: self.s.events.back().unwrap().clone(),
                responder: None,
                noticed: false,
                repaired: false,
            },
        );
        self.boat_update(i, i, "waiting", "is signaling for help from");
    }

    fn assisted_by(&self, helper: Id) -> Option<Id> {
        self.s.boat_assists.iter().find_map(|(&owner, call)| {
            call.responder
                .is_some_and(|(id, _)| id == helper)
                .then_some(owner)
        })
    }

    fn boat_update(&mut self, owner: Id, actor: Id, kind: &str, action: &str) {
        let call = &self.s.boat_assists[&owner];
        let name = &self.s.data.people[owner].name;
        let boat = self.things.name(call.boat);
        let water = &self.s.data.rooms[call.water].name;
        let helper = call.responder.map(|(helper, _)| helper);
        let craft = call.responder.map(|(_, craft)| craft);
        let actor_name = &self.s.data.people[actor].name;
        let detail = match kind {
            "noticed" => format!("{actor_name} spotted {name}’s distress signal from {water}."),
            "launched" => format!(
                "{actor_name} set out in {} to help {name} aboard {boat}.",
                self.things.name(craft.unwrap())
            ),
            "alongside" | "repaired" => {
                format!("{actor_name} {action} {name}’s {boat} at {water}.")
            }
            "home" => format!(
                "{name} brought {boat} back to {}.",
                self.s.data.rooms[self.get(owner).room].name
            ),
            "waiting" if !call.noticed => {
                let fault = &self.kind_of(call.boat).faults[call.fault].name;
                format!("{name} is signaling for help at {water}. {boat} stopped with {fault}.")
            }
            _ => format!("{name} {action} aboard {boat} at {water}."),
        };
        self.log(
            actor,
            "boat-assist",
            kind,
            if actor == owner { helper } else { Some(owner) },
            detail,
            Payload::BoatAssist {
                incident: call.incident,
                boat: call.boat,
                occupant: owner,
                water: call.water,
                craft,
                helper,
            },
            vec![call.latest.id],
        );
        self.s.boat_assists.get_mut(&owner).unwrap().latest = self.s.events.back().unwrap().clone();
    }

    fn assist_leg_open(&self, i: Id, to: Id) -> bool {
        let from = self.get(i).room;
        !self.apron_leg_closed(i, from, to)
            && self.present[to].len() + self.reserved[to] < self.s.data.rooms[to].capacity
            && self
                .s
                .data
                .route_for(i, from, to)
                .is_some_and(|path| path.first() == Some(&to))
    }

    fn sail_for_assist(&mut self, i: Id, to: Id) {
        let from = self.get(i).room;
        let boat = self.get(i).boat.unwrap();
        let minutes = self.sail_minutes(boat, self.s.data.leg(from, to).length());
        self.reserved[to] += 1;
        self.start(i, Travel, to, minutes.max(1));
    }

    pub(super) fn continue_boat_assist(&mut self, i: Id) -> bool {
        if self.s.boat_assists.is_empty() {
            return false;
        }
        let room = self.get(i).room;
        if let Some(call) = self.s.boat_assists.get(&i) {
            let harbor = self.s.data.rooms[call.water].parent;
            if call.repaired && room == harbor {
                self.boat_update(i, i, "home", "");
                self.s.boat_assists.remove(&i);
                return false;
            }
            self.edit(i).plan = None;
            if self.s.boat_assists[&i].repaired && self.assist_leg_open(i, harbor) {
                self.boat_update(i, i, "returning", "is heading back to harbor");
                self.sail_for_assist(i, harbor);
            } else {
                self.start(i, Wait, room, CHECK_AGAIN);
            }
            return true;
        }
        if let Some(owner) = self.assisted_by(i) {
            let call = &self.s.boat_assists[&owner];
            if room != call.water {
                // Arrived home. The owner may still be on their way in.
                return false;
            }
            let harbor = self.s.data.rooms[room].parent;
            if !call.repaired {
                if self.get(i).act == Travel {
                    let minutes = self.kind_of(call.boat).faults[call.fault]
                        .repair_minutes
                        .max(1);
                    self.boat_update(owner, i, "alongside", "came alongside to mend");
                    self.start(i, Wait, room, minutes.into());
                    return true;
                }
                let (boat, fault, stopped) = (call.boat, call.fault, call.stopped);
                self.mend_boat_fault(boat, fault, stopped);
                self.s.boat_assists.get_mut(&owner).unwrap().repaired = true;
                self.boat_update(owner, i, "repaired", "mended");
            }
            // If the slip is full, use the normal plan to retry the return after
            // the assistance ends. Both sailors have held on to their own boats.
            if self.assist_leg_open(i, harbor) {
                self.sail_for_assist(i, harbor);
                return true;
            }
            return false;
        }
        let p = &self.s.data.people[i];
        if p.job != room || p.machine.is_some() || self.get(i).boat.is_some() {
            return false;
        }
        let Some((&owner, _)) = self.s.boat_assists.iter().find(|(_, call)| {
            !call.repaired
                && call.responder.is_none()
                && self.s.data.rooms[call.water].parent == room
        }) else {
            return false;
        };
        let call = &self.s.boat_assists[&owner];
        if !call.noticed {
            if self.weather().fog || self.sun_altitude() < -6. {
                return false;
            }
            self.s.boat_assists.get_mut(&owner).unwrap().noticed = true;
            self.boat_update(owner, i, "noticed", "");
        }
        let call = &self.s.boat_assists[&owner];
        let water = call.water;
        let record = self.things.record(call.boat).unwrap();
        let kind = self.kind_of(call.boat);
        let repairable = record.left > 0
            && record.defects.iter().all(|&(fault, at)| {
                (fault, at) == (call.fault, call.stopped) || !kind.faults[fault].disables
            });
        let ready = self.ready_boat_for(room, false);
        if !repairable
            || ready.is_none()
            || self.rough_water(water, ready)
            || !self.assist_leg_open(i, water)
        {
            if self.s.boat_assists[&owner].latest.kind != "waiting" {
                let reason = if repairable {
                    "is waiting for a boat that can reach them"
                } else {
                    "needs more than an on-water mend"
                };
                self.boat_update(owner, owner, "waiting", reason);
            }
            return false;
        }
        let craft = self.board(i, room, false).unwrap();
        self.drop_ask(i);
        self.drop_order(i);
        self.edit(i).plan = None;
        self.s.boat_assists.get_mut(&owner).unwrap().responder = Some((i, craft));
        self.boat_update(owner, i, "launched", "");
        self.sail_for_assist(i, water);
        true
    }
}

impl Sim {
    /// Recreate the playtest on Tess's seed-42 South Shoals voyage, with a
    /// sprung plank on arrival. The control starts with the local fleet due for maintenance.
    pub fn boat_assist_scene(no_ready_boats: bool) -> Self {
        let mut sim = Self::new(42, VILLAGE);
        sim.advance(4941);
        let i = sim
            .s
            .data
            .people
            .iter()
            .position(|p| p.name == "Tess Pike")
            .unwrap();
        let a = sim.get(i);
        let water = a.room;
        let boat = a.boat.expect("Tess has reached the Shoals in her boat");
        assert_eq!(sim.s.data.rooms[water].key, "sea-south-shoals");
        let fault = sim
            .kind_of(boat)
            .faults
            .iter()
            .position(|f| f.key == "sprung-plank")
            .unwrap();
        if no_ready_boats {
            let harbor = sim.s.data.rooms[water].parent;
            for serial in sim.things.serials() {
                let r = sim.things.record(serial).unwrap();
                if serial != boat
                    && sim.kind_of(serial).class == "vessel"
                    && matches!(r.place, Place::Room(room) if room == harbor || room == water)
                {
                    // Crews already afloat have enough hull left to finish
                    // coming in. Their worn boats are then out of service.
                    sim.things.set::<crate::things::Durability>(serial, |d| {
                        d.0 = i32::from(r.user.is_some())
                    });
                }
            }
        }
        let end = sim.get(i).end;
        assert_eq!(sim.get(i).start, sim.s.clock.now);
        sim.s.clock.queue.remove(&(end, i));
        sim.record_boat_fault(i, water, boat, fault);
        assert!(sim.continue_boat_assist(i));
        sim.sync_things();
        sim
    }
}
