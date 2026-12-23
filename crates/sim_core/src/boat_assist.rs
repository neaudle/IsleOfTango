//! A disabled boat keeps its sailor aboard until a harbor hand can reach it.
use super::*;

const CHECK_AGAIN: Minute = 10;
/// A sailor rows a disabled boat home rather than arrive hungrier than this.
const ROW_HOME_HUNGER: i32 = 400;
/// Nor will they sit becalmed longer than this waiting for a hand.
const ROW_HOME_WAIT: Minute = 240;
/// Rowing a crippled boat takes this many times the sailing time.
const ROW_SLOWDOWN: Minute = 2;
/// A harbor hand readying a boat for a rescue works on it this long at a go.
const READY_SPELL: Minute = 40;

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

    pub(super) fn assisted_by(&self, helper: Id) -> Option<Id> {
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
            "home" if !call.repaired => format!(
                "{name} rowed {boat} back to {}. It still needs {} put right.",
                self.s.data.rooms[self.get(owner).room].name,
                self.kind_of(call.boat).faults[call.fault].name
            ),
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
        let minutes = self.assist_sail_minutes(i, to);
        self.reserved[to] += 1;
        self.start(i, Travel, to, minutes);
    }

    fn assist_sail_minutes(&self, i: Id, to: Id) -> Minute {
        let from = self.get(i).room;
        let boat = self.get(i).boat.unwrap();
        self.sail_minutes(boat, self.s.data.leg(from, to).length())
            .max(1)
    }

    /// Nobody is coming soon enough: the sailor stops waiting and rows the
    /// crippled boat in themselves before hunger or the long wait tell.
    fn should_row_home(&self, i: Id, harbor: Id) -> bool {
        let call = &self.s.boat_assists[&i];
        if call.repaired || call.responder.is_some() {
            return false;
        }
        let row = ROW_SLOWDOWN * self.assist_sail_minutes(i, harbor);
        let arrive_hunger = i64::from(self.get(i).hunger) + row as i64;
        (arrive_hunger >= i64::from(ROW_HOME_HUNGER)
            || self.s.clock.now >= call.stopped + ROW_HOME_WAIT)
            && self.assist_leg_open(i, harbor)
    }

    pub(super) fn row_home(&mut self, i: Id, harbor: Id, action: &str) {
        self.boat_update(i, i, "rowing", action);
        let minutes = ROW_SLOWDOWN * self.assist_sail_minutes(i, harbor);
        self.reserved[harbor] += 1;
        self.start(i, Travel, harbor, minutes);
    }

    pub(super) fn continue_boat_assist(&mut self, i: Id) -> bool {
        if self.s.boat_assists.is_empty() {
            return false;
        }
        let room = self.get(i).room;
        if let Some(call) = self.s.boat_assists.get(&i) {
            let harbor = self.s.data.rooms[call.water].parent;
            if room == harbor {
                let (boat, fault, stopped, repaired) =
                    (call.boat, call.fault, call.stopped, call.repaired);
                self.boat_update(i, i, "home", "");
                self.s.boat_assists.remove(&i);
                if !repaired {
                    // The boat now lies disabled at its harbor: from here it is
                    // the grounded skiff a witness can tell a friend about.
                    let now = self.s.clock.now;
                    if let Some(account) = self
                        .edit(i)
                        .harbor_account
                        .as_mut()
                        .filter(|a| (a.boat, a.fault, a.at) == (boat, fault, stopped))
                    {
                        account.grounded = now;
                    }
                }
                return false;
            }
            self.edit(i).plan = None;
            if self.s.boat_assists[&i].repaired && self.assist_leg_open(i, harbor) {
                self.boat_update(i, i, "returning", "is heading back to harbor");
                self.sail_for_assist(i, harbor);
            } else if self.should_row_home(i, harbor) {
                self.row_home(i, harbor, "gave up waiting and is rowing home");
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
                let mended = self.s.boat_assists[&owner].latest.id;
                self.owe_thanks(crate::thanks::Rescue::Boat, i, owner, room, mended);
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
        let Some((&owner, _)) = self.s.boat_assists.iter().find(|&(&owner, ref call)| {
            !call.repaired
                && call.responder.is_none()
                && self.get(owner).act != Travel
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
        // With nothing seaworthy at the slip, the hand who has the signal in
        // sight stays on to put a boat right rather than walk off: each spell
        // at the slip ends with one more fault or some wear made good. A rescue
        // can use a freshly rowed-in boat as soon as it is made seaworthy.
        if repairable
            && self.ready_boat_for(room, false).is_none()
            && self.get(i).hunger < ROW_HOME_HUNGER
        {
            if self.get(i).act == Wait && self.get(i).room == room {
                self.tend_boats(i, room, true);
            }
            if self.ready_boat_for(room, false).is_none() && self.boats_need_tending(room, true) {
                if self.s.boat_assists[&owner].latest.kind != "waiting" {
                    self.boat_update(
                        owner,
                        owner,
                        "waiting",
                        "is waiting for a boat that can reach them",
                    );
                }
                self.edit(i).plan = None;
                self.start(i, Wait, room, READY_SPELL);
                return true;
            }
        }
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
    /// Tess Pike's real morning departure from Reach for South Shoals on
    /// day 3 of seed 42, run until she arrives offshore. `prepare` adjusts
    /// the island before the sim is built. Returns the sim, Tess, her
    /// harbor, the water and the boat she sailed out in.
    pub(super) fn tess_sails_to_the_shoals(
        prepare: impl FnOnce(&mut State, &mut [Agent]),
    ) -> (Self, Id, Id, Id, u32) {
        let (mut state, mut agents) = Self::initial_state(42, VILLAGE);
        let i = find_resident(&state, "Tess Pike");
        let water = state
            .data
            .rooms
            .iter()
            .position(|r| r.key == "sea-south-shoals")
            .unwrap();
        // Reach boats lie at the settlement's harbor, which can be a landing
        // away from the crew's workplace.
        let harbor = state.data.rooms[water].parent;
        let town = |room: Id| &state.data.rooms[room].town;
        assert_eq!(town(state.data.people[i].job), town(harbor));

        // Start with the authored fleet at its moorings in the original
        // playtest's morning weather. An ordinary run can send every Reach
        // work skiff out before Tess gets to the slip.
        let departure = 3 * 1440 + 7 * 60 + 18;
        state.clock.now = departure;
        for (person, agent) in state.data.people.iter().zip(&mut agents) {
            if person.is_active() {
                agent.start += departure;
                agent.end += departure;
            }
        }
        let a = &mut agents[i];
        a.room = harbor;
        a.target = harbor;
        a.end = departure + 180;
        a.hunger = 0;
        prepare(&mut state, &mut agents);
        let mut sim = Self::restore(state, agents).expect("valid Shoals departure");
        let crossing = Plan {
            act: Work,
            to: water,
            visit: None,
            packed: None,
            peer: None,
            score: 0,
            errand: None,
            chore: None,
            why: None,
        };
        // The scene follows Cormorant. Keep the other boats out of the
        // departure selection, then make them available for the rescue.
        let cormorant = sim
            .things()
            .iter()
            .find(|v| v.name == "Cormorant" && v.place == Place::Room(harbor))
            .expect("Cormorant is moored at Reach")
            .serial;
        let other_boats: Vec<_> = sim
            .things()
            .iter()
            .filter(|v| {
                v.serial != cormorant
                    && v.place == Place::Room(harbor)
                    && sim.kind_of(v.serial).class == "vessel"
            })
            .map(|v| (v.serial, v.left))
            .collect();
        for &(serial, _) in &other_boats {
            sim.things
                .set::<crate::things::Durability>(serial, |d| d.0 = 0);
        }
        sim.run_plan(i, crossing.clone());
        for (serial, left) in other_boats {
            sim.things
                .set::<crate::things::Durability>(serial, |d| d.0 = left);
        }
        let a = sim.get(i);
        assert_eq!(
            a.boat,
            Some(cormorant),
            "Tess did not board Cormorant for the Shoals: {:?}",
            sim.s
                .events
                .iter()
                .rev()
                .find(|event| event.actor == i)
                .map(|event| &event.detail)
        );
        let arrival = a.end;
        assert_eq!((a.act, a.target), (Travel, water));
        // Give the staged breakdown a chance to start on arrival, before
        // Tess can decide to take the next leg back to shore.
        sim.edit(i).plan = Some(Plan {
            act: Rest,
            ..crossing
        });
        sim.advance(arrival);
        assert_eq!(sim.get(i).room, water);
        (sim, i, harbor, water, cormorant)
    }

    /// Stage a real departure from Reach before the breakdown. The control
    /// starts with the local fleet due for maintenance.
    pub fn boat_assist_scene(no_ready_boats: bool) -> Self {
        let (mut sim, i, harbor, water, boat) = Self::tess_sails_to_the_shoals(|state, agents| {
            let helper = find_resident(state, "Min Wu");
            let water = state
                .data
                .rooms
                .iter()
                .position(|r| r.key == "sea-south-shoals")
                .unwrap();
            let a = &mut agents[helper];
            a.room = state.data.rooms[water].parent;
            a.target = a.room;
            a.end = state.clock.now + 180;
        });
        let helper = find_resident(&sim.s, "Min Wu");
        let job = sim.s.data.people[helper].job;
        assert_eq!(sim.s.data.rooms[job].town, sim.s.data.rooms[harbor].town);
        let fault = sim
            .kind_of(boat)
            .faults
            .iter()
            .position(|f| f.key == "sprung-plank")
            .expect("Tess sailed a work skiff that can spring a plank");
        if no_ready_boats {
            for serial in sim.things.serials() {
                let r = sim.things.record(serial).unwrap();
                if serial != boat
                    && sim.kind_of(serial).class == "vessel"
                    && matches!(r.place, Place::Room(room) if room == harbor || room == water)
                {
                    // Boats already afloat will be worn out when they return.
                    // An idle boat needs a fault repaired before it can launch.
                    let worn_out = r.user.is_some()
                        || !sim
                            .kind_of(serial)
                            .faults
                            .iter()
                            .any(|fault| fault.disables);
                    if worn_out {
                        sim.things.set::<crate::things::Durability>(serial, |d| {
                            d.0 = i32::from(r.user.is_some())
                        });
                    }
                    if r.user.is_none()
                        && let Some(disabling) =
                            sim.kind_of(serial).faults.iter().position(|f| f.disables)
                    {
                        let now = sim.s.clock.now;
                        sim.things
                            .set::<crate::things::Defects>(serial, |d| d.0.push((disabling, now)));
                    }
                }
            }
        }
        // A harbor hand is due to look out from the slip just after the
        // breakdown. In the control, maintenance still has to finish before
        // anyone can launch.
        sim.start(helper, Rest, harbor, 1);
        if !sim.s.boat_assists.contains_key(&i) {
            sim.record_boat_fault(i, water, boat, fault);
        }
        assert!(sim.continue_boat_assist(i));
        sim.sync_things();
        sim
    }
}

pub(super) fn find_resident(state: &State, name: &str) -> Id {
    state
        .data
        .people
        .iter()
        .position(|p| p.name == name)
        .unwrap()
}
