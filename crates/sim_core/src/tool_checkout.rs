//! Track tools from the cabinet to the quarry or fishing grounds and back.
use super::*;

/// The name the standing order signs its walks with.
pub(super) const CHECKOUT: &str = "tool checkout";
const SLEDGE: &str = "hand-sledge";
use crate::workshop::ISLAND_NET as KITT_NET;
const CHISEL: &str = "stone-chisel";

impl Sim {
    /// The workplace tool this resident has signed out for the far site.
    pub(super) fn checked_out(&self, i: Id) -> Option<u32> {
        self.things
            .at(Place::Carried(i))
            .chain(
                self.worn_pocket(i)
                    .into_iter()
                    .chain(self.bag_pockets(i))
                    .flat_map(|pocket| self.things.at(Place::Stored(pocket))),
            )
            .find(|&t| {
                self.thing(t).is_some_and(|r| {
                    matches!(r.owner, Owner::Workplace(_))
                        && r.loan.is_some_and(|l| l.to == i && l.trip.is_some())
                })
            })
    }

    pub(super) fn field_tool_in_hand(&self, i: Id, t: u32, resource: Id) -> bool {
        self.thing(t)
            .and_then(|r| (r.place == Place::Carried(i)).then_some(r.loan).flatten())
            .is_some_and(|loan| {
                loan.to == i
                    && loan.trip.is_some_and(|trip| {
                        trip.field == self.get(i).room
                            && self.s.data.resources[resource].field == Some(trip.field)
                    })
            })
    }

    /// Unpack only at the work site. The serial stays signed out while stowed.
    pub(super) fn unpack_field_tool(&mut self, i: Id, field: Id) {
        if !self
            .s
            .data
            .field_workplace(field, self.s.data.people[i].job)
        {
            return;
        }
        let Some(t) = self.checked_out(i) else { return };
        if let Some(r) = self.thing(t)
            && r.loan
                .and_then(|l| l.trip)
                .is_some_and(|trip| trip.field == field)
            && let Place::Stored(bag) = r.place
        {
            self.take_thing(i, t, bag);
        }
    }

    fn pack_field_tool(&mut self, i: Id, serial: u32) -> Option<Id> {
        let item = self.thing_item(serial);
        let pocket = self
            .worn_pocket(i)
            .into_iter()
            .chain(self.bag_pockets(i))
            .find(|&pocket| self.container_room_for(pocket, item) > 0)?;
        self.put_thing(i, serial, pocket).then_some(pocket)
    }

    pub(super) fn repack_field_tool(&mut self, i: Id) {
        if !self
            .s
            .data
            .field_workplace(self.get(i).room, self.s.data.people[i].job)
        {
            return;
        }
        if let Some(serial) = self.checked_out(i)
            && let Some(r) = self.thing(serial)
            && r.place == Place::Carried(i)
            && r.loan
                .and_then(|l| l.trip)
                .is_some_and(|trip| trip.field == self.get(i).room)
        {
            self.pack_field_tool(i, serial);
        }
    }

    /// Whether this tool is the kind that is signed out to the far site, and
    /// so only cuts there in the hands of whoever took it.
    pub(super) fn goes_to_the_field(&self, t: u32) -> bool {
        self.item_of(t)
            .is_some_and(|x| matches!(x.key.as_str(), SLEDGE | CHISEL | KITT_NET))
    }

    /// Whether a tool of this item is out at the far site on a checkout.
    pub(super) fn signed_out(&self, item: Id) -> bool {
        let world = &self.things.world;
        self.things.index.values().any(|&e| {
            world
                .get::<crate::things::Lent>(e)
                .is_some_and(|l| l.0.is_some_and(|l| l.trip.is_some()))
                && world
                    .get::<crate::things::Instance>(e)
                    .is_some_and(|x| x.0 == Some(item))
        })
    }

    /// Give a fresh chisel its first cut before choosing the heavier sledge.
    fn checkout_tool(&self, i: Id, work: Id) -> Option<(Place, u32)> {
        self.cabinets(work)
            .into_iter()
            .map(Place::Stored)
            .chain([Place::Room(work), Place::Carried(i)])
            .flat_map(|place| self.things_at(place).into_iter().map(move |t| (place, t)))
            .filter_map(|(place, t)| {
                let r = self.thing(t)?;
                let item = self.item_of(t)?;
                if (place == Place::Carried(i) && item.key != KITT_NET)
                    || r.owner != Owner::Workplace(work)
                    || r.loan.is_some()
                    || r.left <= 0
                    || item.work_room != Some(work)
                    || self.spoken_for(t)
                    || self
                        .get(i)
                        .repair_ask
                        .as_ref()
                        .is_some_and(|ask| ask.thing == t)
                    || (place != Place::Carried(i) && !self.can_hold(i, t))
                {
                    return None;
                }
                let priority = match item.key.as_str() {
                    CHISEL if r.left as usize == item.uses => 0,
                    SLEDGE => 1,
                    CHISEL => 2,
                    KITT_NET => 0,
                    _ => return None,
                };
                Some((priority, t, place))
            })
            .min_by_key(|&(priority, t, _)| (priority, t))
            .map(|(_, t, place)| (place, t))
    }

    /// Walk to the workshop to collect a tool or return it after fieldwork.
    pub(super) fn checkout_plan(&self, i: Id) -> Option<Plan> {
        let p = &self.s.data.people[i];
        let a = self.get(i);
        let work = p.job;
        if p.machine.is_some() || a.workshop_task.is_some() {
            return None;
        }
        let going_out = |via| {
            self.field_day(i, via)
                .is_some_and(|site| self.s.data.field_workplace(site, work))
        };
        let out_today = self.on_shift(i) && going_out(None);
        if self.checked_out(i).is_some() {
            // Brought back in daylight, by someone not about to drop.
            let hour = self.s.clock.now % 1440 / 60;
            if out_today || a.hunger >= 300 || a.fatigue >= 900 || !(6..20).contains(&hour) {
                return None;
            }
        } else if !out_today || !going_out(Some(work)) || self.checkout_tool(i, work).is_none() {
            return None;
        }
        if a.room != work && self.s.data.route_for(i, a.room, work).is_none() {
            return None;
        }
        Some(Plan {
            why: None,
            packed: None,
            act: Personal,
            to: work,
            peer: None,
            score: 0,
            errand: None,
            chore: None,
            visit: None,
        })
    }

    /// At the workshop on the checkout walk: sign the tool out, or hang it
    /// back up.
    pub(super) fn arrive_for_checkout(&mut self, i: Id, plan: &Plan) -> bool {
        if plan.why.as_ref().is_none_or(|w| w.provider != CHECKOUT) {
            return false;
        }
        let work = self.s.data.people[i].job;
        let mut done = false;
        if plan.to == work && self.get(i).room == work {
            if let Some(t) = self.checked_out(i) {
                done = self.check_in(i, t);
            } else if let Some(field) = self.field_day(i, None) {
                done = self.check_out(i, field);
            }
        }
        // A walk that found nothing to do does not come straight round again.
        self.start(i, Wait, plan.to, if done { 1 } else { 30 });
        true
    }

    /// The far-site resource this workplace cuts.
    fn field_resource(&self, work: Id) -> Option<Id> {
        self.s
            .data
            .resources
            .iter()
            .position(|r| r.work == work && r.field.is_some())
    }

    fn check_out(&mut self, i: Id, field: Id) -> bool {
        let work = self.s.data.people[i].job;
        let Some(resource) = self.field_resource(work) else {
            return false;
        };
        // A shift tending boats at the mooring isn't a fishing trip.
        if self.s.data.resources[resource].field != Some(field) {
            return false;
        }
        let Some((place, t)) = self.checkout_tool(i, work) else {
            return false;
        };
        if self.torn_net(t) && self.item_of(t).is_some_and(|item| item.key == KITT_NET) {
            self.seek_workplace_repair(i, t);
            return self.get(i).repair_ask.is_some();
        }
        let picked_up = match place {
            Place::Stored(cabinet) => self.take_thing(i, t, cabinet),
            Place::Room(_) => self.pick_up(i, t),
            Place::Carried(holder) => holder == i,
            Place::Worn(_) => false,
        };
        if !picked_up {
            return false;
        }
        let from = self.place_name(place);
        let now = self.s.clock.now;
        let uses = self.thing(t).map_or(0, |r| r.left);
        self.set_loan(
            t,
            Some(Loan {
                to: i,
                since: now,
                due: now + 1440,
                asked: 0,
                trip: Some(FieldTrip {
                    field,
                    uses_out: uses,
                    cut: 0,
                }),
            }),
        );
        let fit = if self.too_long_for_coat_pocket(self.thing_item(t)) {
            "It was too long for a coat pocket. "
        } else {
            ""
        };
        let packing = match self.pack_field_tool(i, t) {
            Some(pocket) => format!(
                "{} packed it in {}.",
                self.s.data.people[i].name, self.s.data.containers[pocket].name
            ),
            None => format!("{} carried it by hand.", self.s.data.people[i].name),
        };
        let task = if matches!(self.s.data.rooms[field].portal, Portal::Sea) {
            "fishing for"
        } else {
            "cutting"
        };
        let detail = format!(
            "{} signed the {} #{} out from {from} for a day {task} {} at {} ({uses} uses left). {fit}{packing}",
            self.s.data.people[i].name,
            self.things.name(t),
            t,
            self.s.data.resources[resource].name,
            self.s.data.rooms[field].spoken(),
        );
        self.log(
            i,
            "tool-checkout",
            "checkout",
            None,
            detail,
            Payload::ToolCheckout {
                thing: t,
                resource,
                field,
                uses_left: uses,
                cut: 0,
                carried: 0,
            },
            vec![],
        );
        true
    }

    /// Record the exact serial at the cut before wear can remove a spent tool.
    pub(super) fn note_field_cut(&mut self, i: Id, t: u32, resource: Id, kg: usize) {
        let Some(r) = self.thing(t) else {
            return;
        };
        let Some(mut loan) = r.loan.filter(|l| l.to == i) else {
            return;
        };
        let Some(trip) = &mut loan.trip else {
            return;
        };
        let field = trip.field;
        trip.cut = trip.cut.saturating_add(kg as u32);
        self.set_loan(t, Some(loan));
        let uses_left = r.left - 1;
        let action = if matches!(self.s.data.rooms[field].portal, Portal::Sea) {
            "caught"
        } else {
            "cut"
        };
        let detail = format!(
            "{} {action} {kg} kg of {} with {} #{} at {} ({uses_left} uses left).",
            self.s.data.people[i].name,
            self.s.data.resources[resource].name,
            r.name,
            t,
            self.s.data.rooms[field].spoken(),
        );
        self.log(
            i,
            "tool-checkout",
            "cut",
            None,
            detail,
            Payload::ToolCheckout {
                thing: t,
                resource,
                field,
                uses_left,
                cut: kg as u32,
                carried: 0,
            },
            vec![],
        );
    }

    /// Hang the signed-out tool back in the cabinet, and set down a hand
    /// load of what it cut for the store.
    fn check_in(&mut self, i: Id, t: u32) -> bool {
        let work = self.s.data.people[i].job;
        let Some(r) = self.thing(t) else {
            return false;
        };
        let Some(trip) = r
            .loan
            .filter(|loan| loan.to == i)
            .and_then(|loan| loan.trip)
        else {
            return false;
        };
        let Some(resource) = self.field_resource(work) else {
            return false;
        };
        let to = match self
            .cabinets(work)
            .into_iter()
            .find(|&c| self.container_room_for(c, r.item) > 0)
        {
            Some(c) => Place::Stored(c),
            // A full cabinet leaves it on the floor, still the room's tool.
            None => Place::Room(work),
        };
        if !self.transfer_thing(t, r.place, to, i) {
            return false;
        }
        self.set_loan(t, None);
        self.s.stats.item_taken += 1;
        // The boat unloads the catch at landing. Returning its net must
        // never take a second load out of the store's incoming stock.
        let fishing = matches!(self.s.data.rooms[trip.field].portal, Portal::Sea);
        let pooled = trip.cut > 0 && self.has_basalt_cart(i, work, resource);
        let carried = if trip.cut > 0 && !pooled && !fishing {
            let room = self.s.data.resources[resource]
                .storage_capacity
                .map_or(usize::MAX, |c| {
                    c.saturating_sub(self.s.resources[resource].stored)
                });
            let kg = self.s.resources[resource]
                .gathered
                .min(trip.cut as usize)
                .min(crate::production::HAND_KG)
                .min(room);
            self.s.resources[resource].gathered -= kg;
            self.s.resources[resource].stored += kg;
            self.s.stats.hauled += kg as u64;
            kg
        } else {
            0
        };
        let uses = r.left;
        let worn = trip.uses_out - uses;
        let name = format!("{} #{t}", r.name);
        let resource_name = self.s.data.resources[resource].name.clone();
        let place = match to {
            Place::Stored(c) => format!("back in the {}", self.s.data.containers[c].name),
            _ => format!(
                "down in {} beside the full tool cabinet",
                self.s.data.rooms[work].spoken()
            ),
        };
        let me = &self.s.data.people[i].name;
        let detail = if fishing && trip.cut > 0 {
            format!(
                "{me} put the {name} {place} after catching {} kg of {resource_name} at {} ({uses} uses left).",
                trip.cut, self.s.data.rooms[trip.field].spoken(),
            )
        } else if fishing {
            format!("{me} put the {name} {place} unused.")
        } else if pooled {
            format!(
                "{me} put the {name} {place} after cutting {} kg of {resource_name} \
                 at {}. Left the cut for the cart ({worn} uses worn, {uses} left).",
                trip.cut, self.s.data.rooms[trip.field].spoken(),
            )
        } else if trip.cut > 0 {
            format!(
                "{me} put the {name} {place} after cutting {} kg of {resource_name} \
                 at {}. Delivered {carried} kg of {resource_name} to the store \
                 ({worn} uses worn, {uses} left).",
                trip.cut, self.s.data.rooms[trip.field].spoken(),
            )
        } else {
            format!(
                "{me} put the {name} {place} unused. Delivered 0 kg of {resource_name} \
                 ({worn} uses worn, {uses} left)."
            )
        };
        self.log(
            i,
            "tool-checkout",
            "return",
            None,
            detail,
            Payload::ToolCheckout {
                thing: t,
                resource,
                field: trip.field,
                uses_left: uses,
                cut: trip.cut,
                carried,
            },
            vec![],
        );
        if self.item_of(t).is_some_and(|item| item.key == KITT_NET) {
            self.seek_workplace_repair(i, t);
        }
        true
    }
}

#[test]
fn a_small_catch_can_tear_the_net_and_send_it_back_for_repair() {
    let mut sim = Sim::new(42, crate::ISLAND);
    let resource = sim
        .s
        .data
        .resources
        .iter()
        .position(|r| r.key == "kitt-groundfish")
        .unwrap();
    let fish = &sim.s.data.resources[resource];
    let (work, field, reserve) = (fish.work, fish.field.unwrap(), fish.limit / 4);
    let crew = sim
        .active_residents()
        .find(|p| p.job == work && p.machine.is_none())
        .unwrap()
        .id;
    sim.edit(crew).room = work;
    let (_, net) = sim.checkout_tool(crew, work).unwrap();
    assert!(sim.torn_net(net));
    sim.mend_thing(net, 1);
    assert!(!sim.check_out(crew, sim.s.data.rooms[field].parent));
    assert!(sim.check_out(crew, field));

    // One kilogram above reserve, too little for any harvest bonus.
    sim.s.resources[resource].source = reserve + 1;
    sim.edit(crew).room = field;
    sim.edit(crew).boat = Some(1);
    sim.complete_work(crew, field);
    assert_eq!(sim.get(crew).boat_catch[0].kg, 1);
    assert!(sim.torn_net(net));
    assert_eq!(sim.thing(net).unwrap().loan.unwrap().trip.unwrap().cut, 1);

    // Unloading is the boat's job. An unrelated load stays where it was.
    sim.edit(crew).room = work;
    sim.s.resources[resource].gathered = 5;
    assert!(sim.check_in(crew, net));
    assert_eq!(sim.s.resources[resource].gathered, 5);
    assert_eq!(sim.get(crew).repair_ask.as_ref().unwrap().thing, net);
    assert_eq!(sim.thing(net).unwrap().place, Place::Carried(crew));
}
