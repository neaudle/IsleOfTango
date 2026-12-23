//! Individual physical objects: tools and household equipment.
//!
//! A particular broom or boat has one record in `things.rs`. That record tracks
//! its serial number, owner, location, wear, and any loan. Meals and groceries
//! that don't need individual records are counted in `inventory.rs` instead.
//! Moving or lending an object updates its one record and records what happened.

use super::*;
use crate::things::{Handled, Instance, Lent, Owned};

/// Household and personal objects a resident can hold at once.
pub const HANDS: usize = 2;
/// Workplace tools a resident can carry on the belt and in the work bag.
pub const WORK_KIT: usize = 3;

/// What happened to an object, for events and narrative.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectAct {
    Took,
    Put,
    Set,
    Lent,
    Returned,
    Overdue,
    Asked,
    Gave,
    Bought,
    Broke,
    Made,
    Mended,
    Lost,
    Dressed,
    Hung,
}

impl State {
    /// Validate the save records before inserting them into the serial index.
    pub(super) fn validate_object_identities(&self) -> Result<(), String> {
        let d = &self.data;
        let mut serials = BTreeSet::new();
        let mut worn_outerwear = BTreeSet::new();
        let mut worn_neckerchiefs = BTreeSet::new();
        for record in &self.things {
            if record.serial == u32::MAX || !serials.insert(record.serial) {
                return Err(format!(
                    "invalid or duplicate object serial #{}",
                    record.serial
                ));
            }
            let place_exists = match record.place {
                Place::Room(room) => room < d.rooms.len(),
                Place::Stored(container) => container < d.containers.len(),
                Place::Carried(who) => who < d.people.len(),
                Place::Worn(who) => {
                    who < d.people.len()
                        && record.owner == Owner::Person(who)
                        && record.loan.is_none()
                        && record
                            .item
                            .and_then(|item| d.items.get(item))
                            .is_some_and(|item| match item.category.as_str() {
                                "outerwear" => worn_outerwear.insert(who),
                                "handiwork" if item.key == crate::trends::NECKERCHIEF => {
                                    worn_neckerchiefs.insert(who)
                                }
                                _ => false,
                            })
                }
            };
            let owner_exists = match record.owner {
                Owner::Nobody => true,
                Owner::Person(who) => who < d.people.len(),
                Owner::Workplace(room) | Owner::Household(room) => room < d.rooms.len(),
            };
            if !place_exists
                || !owner_exists
                || record.loan.is_some_and(|loan| loan.to >= d.people.len())
                || record
                    .item
                    .is_some_and(|item| !d.items.get(item).is_some_and(|item| item.is_individual()))
            {
                return Err(format!(
                    "invalid custody or item for object #{}",
                    record.serial
                ));
            }
        }
        Ok(())
    }
}

impl Sim {
    pub fn thing(&self, serial: u32) -> Option<ThingRecord> {
        self.things.record(serial)
    }

    /// Everything at a place, in serial order.
    pub fn things_at(&self, place: Place) -> Vec<u32> {
        self.things.at(place).collect()
    }

    /// What a resident holds in their hands.
    pub fn carried_things(&self, i: Id) -> Vec<u32> {
        self.things_at(Place::Carried(i))
    }

    /// Borrowed things the resident is holding, by serial.
    pub fn loans_held(&self, i: Id) -> Vec<u32> {
        self.carried_things(i)
            .into_iter()
            .filter(|&t| {
                self.thing(t)
                    .is_some_and(|r| r.loan.is_some_and(|l| l.to == i))
            })
            .collect()
    }

    pub(super) fn item_of(&self, serial: u32) -> Option<&Item> {
        let e = *self.things.index.get(&serial)?;
        let item = self.things.world.get::<Instance>(e)?.0?;
        self.s.data.items.get(item)
    }

    pub(super) fn thing_item(&self, serial: u32) -> Option<Id> {
        let e = *self.things.index.get(&serial)?;
        self.things.world.get::<Instance>(e)?.0
    }

    /// Units and things in a container together: its capacity counts both.
    pub(super) fn container_load(&self, c: Id) -> usize {
        self.s.container_inventory[c]
            .iter()
            .map(|slot| slot.count)
            .sum::<usize>()
            + self.things.at(Place::Stored(c)).count()
    }

    pub fn container_has_room(&self, c: Id) -> bool {
        self.s
            .data
            .containers
            .get(c)
            .is_some_and(|container| self.container_load(c) < container.capacity)
    }

    /// Free slots for this item after protecting space for the market's salt
    /// order and for refit pieces that will come back (`refit_away`).
    pub(super) fn container_room_for(&self, c: Id, item: Option<Id>) -> usize {
        self.s.data.containers[c]
            .capacity
            .saturating_sub(self.shop_restock_space(c, item))
            .saturating_sub(self.container_load(c))
            .saturating_sub(self.smokehouse_dispatch_space(c))
            .saturating_sub(self.refit_away(c).len())
            .min(self.pocket_room_for(c, item))
    }

    /// Storage in a room, in content order.
    pub(super) fn cabinets(&self, room: Id) -> Vec<Id> {
        self.s
            .data
            .containers
            .iter()
            .enumerate()
            .filter_map(|(id, c)| (c.category == "storage" && c.room == Some(room)).then_some(id))
            .collect()
    }

    /// Whether a resident may open this container where they stand: a shelf
    /// in the room they are in and are allowed into, or their own bag.
    pub(super) fn can_reach_container(&self, i: Id, container: Id) -> bool {
        let (Some(c), Some(agent)) = (self.s.data.containers.get(container), self.agents.get(i))
        else {
            return false;
        };
        match c.category.as_str() {
            "storage" => c.room == Some(agent.room) && self.s.data.can_enter(i, agent.room),
            "backpack" | "bag" => c.owner == Some(i),
            "pocket" => c.pocket.is_some_and(|mount| self.pocket_access(i, mount)),
            _ => false,
        }
    }
    pub(super) fn can_stow_in(&self, i: Id, container: Id) -> bool {
        self.can_reach_container(i, container)
    }

    /// Whether the resident has a hand (or a loop on the work belt) free for
    /// this object.
    pub(super) fn can_hold(&self, i: Id, serial: u32) -> bool {
        // A pocketed thing (spectacles) never needs a free hand, nor takes one.
        if self.item_of(serial).is_some_and(|item| item.pocket) {
            return true;
        }
        let workplace = self
            .thing(serial)
            .is_some_and(|r| matches!(r.owner, Owner::Workplace(_)));
        let held = self
            .carried_things(i)
            .into_iter()
            .filter(|&t| {
                !self.item_of(t).is_some_and(|item| item.pocket)
                    && self
                        .thing(t)
                        .is_some_and(|r| matches!(r.owner, Owner::Workplace(_)) == workplace)
            })
            .count();
        held < if workplace { WORK_KIT } else { HANDS }
    }

    fn describe(&self, serial: u32) -> String {
        self.things.name(serial)
    }

    pub(super) fn log_object(
        &mut self,
        who: Id,
        peer: Option<Id>,
        kind: &str,
        serial: u32,
        from: Place,
        act: ObjectAct,
        detail: String,
    ) -> u64 {
        let r = self.things.record(serial).unwrap();
        self.log(
            who,
            "objects",
            kind,
            peer,
            detail,
            Payload::Object {
                thing: serial,
                item: r.item,
                from,
                to: r.place,
                owner: r.owner,
                act,
            },
            vec![],
        )
    }

    /// Where a place is, as words.
    pub fn place_name(&self, place: Place) -> String {
        match place {
            Place::Room(r) => self.s.data.rooms[r].name.clone(),
            Place::Worn(i) => format!("worn by {}", self.s.data.people[i].name),
            Place::Carried(i) => format!("{}'s hands", self.s.data.people[i].name),
            Place::Stored(c) => self.s.data.containers[c].name.clone(),
        }
    }

    /// Whose a thing is, as words.
    pub fn owner_name(&self, owner: Owner) -> String {
        match owner {
            Owner::Nobody => "nobody's".into(),
            Owner::Person(i) => format!("{}'s", self.s.data.people[i].name),
            Owner::Household(room) => format!("the {} household's", self.s.data.rooms[room].name),
            Owner::Workplace(room) => format!("the {}'s", self.s.data.rooms[room].name),
        }
    }

    /// A new individual object comes into being (made, bought, found).
    pub(super) fn spawn_object(&mut self, item: Id, owner: Owner, place: Place) -> u32 {
        let def = &self.s.data.items[item];
        let kind = self.s.data.implement_kind();
        let record = ThingRecord {
            serial: 0,
            kind,
            name: def.name.clone(),
            left: def.uses as i32,
            defects: vec![],
            place,
            user: None,
            item: Some(item),
            owner,
            loan: None,
            handler: None,
            refit: None,
            garment_mended: false,
        };
        self.things.add(record)
    }

    pub(super) fn log_object_made(&mut self, who: Id, serial: u32, note: String) {
        let place = self.things.record(serial).unwrap().place;
        self.log_object(who, None, "made", serial, place, ObjectAct::Made, note);
    }

    pub(super) fn handle(&mut self, serial: u32, who: Id) {
        self.things.set::<Handled>(serial, |h| h.0 = Some(who));
    }

    pub(super) fn set_place(&mut self, serial: u32, place: Place) {
        self.things.move_to(serial, place);
    }
    /// Move an existing object without changing its owner or loan.
    /// The caller must first check who can reach it and who reserved it.
    /// If the object isn't where expected, is in use, or won't fit, leave it
    /// where it is. Count individual objects and stacked goods against the
    /// same space in a container.
    pub(super) fn transfer_thing(
        &mut self,
        serial: u32,
        from: Place,
        to: Place,
        handler: Id,
    ) -> bool {
        let Some(record) = self.thing(serial) else {
            return false;
        };
        if record.place != from
            || from == to
            || record.user.is_some()
            || handler >= self.agents.len()
        {
            return false;
        }
        let fits = match to {
            Place::Worn(_) => false,
            Place::Room(room) => room < self.s.data.rooms.len(),
            Place::Carried(who) => who < self.agents.len() && self.can_hold(who, serial),
            Place::Stored(container) => {
                self.s.data.containers.get(container).is_some()
                    && self.container_room_for(container, record.item)
                        + usize::from(self.refit_away(container).contains(&serial))
                        > 0
            }
        };
        if !fits {
            return false;
        }
        // Only change the object after all checks pass. A failed move must not
        // leave it missing from the old location or mark the handler as changed.
        self.set_place(serial, to);
        self.handle(serial, handler);
        true
    }

    /// Settle a loan only after the object reaches its return destination.
    /// The receiving handler may be someone other than the borrower.
    pub(super) fn return_thing_to(
        &mut self,
        serial: u32,
        borrower: Id,
        to: Place,
        handler: Id,
    ) -> bool {
        if self
            .thing(serial)
            .and_then(|thing| thing.loan)
            .is_some_and(|loan| loan.to != borrower)
            || !self.transfer_thing(serial, Place::Carried(borrower), to, handler)
        {
            return false;
        }
        self.set_loan(serial, None);
        true
    }

    pub(super) fn set_owner(&mut self, serial: u32, owner: Owner) {
        self.things.set::<Owned>(serial, |o| o.0 = owner);
    }
    pub(super) fn set_loan(&mut self, serial: u32, loan: Option<Loan>) {
        self.things.set::<Lent>(serial, |l| l.0 = loan);
    }

    /// The benefit of a tool as it is now worn.
    pub(super) fn tool_ability(&self, serial: u32, kind: ItemAbilityKind) -> usize {
        match (self.item_of(serial), self.things.record(serial)) {
            // A broken tool kept to be repaired does nothing until it is mended.
            (Some(item), Some(r)) if r.left > 0 => item.ability(kind, r.left as usize),
            _ => 0,
        }
    }

    /// Whether the thing is some other resident's own: theirs to use, not
    /// this resident's, even while it is in their hands or on a shelf here.
    pub(super) fn anothers(&self, i: Id, serial: u32) -> bool {
        self.thing(serial)
            .is_some_and(|r| matches!(r.owner, Owner::Person(o) if o != i))
    }

    /// Whether the object can do a thing (`cook`, `sweep`) and is not spent.
    pub fn can_do(&self, serial: u32, function: &str) -> bool {
        self.item_of(serial).is_some_and(|i| i.can(function))
            && self.things.record(serial).is_some_and(|r| r.left > 0)
    }

    /// One use of a tool or implement. A spent one broke, and the event says
    /// whose it was and where. It is gone, unless it is a resident's own tool
    /// that someone could repair: that one is kept, with no uses left, and
    /// its owner settles on whom to ask (`workshop.rs`). Returns the uses left.
    pub(super) fn wear_tool(&mut self, who: Id, serial: u32, uses: i32) -> i32 {
        let r = self.things.record(serial).unwrap();
        let left = (r.left - uses).max(0);
        self.things
            .set::<crate::things::Durability>(serial, |d| d.0 = left);
        self.s.stats.item_used += 1;
        if left == 0 {
            let name = self.describe(serial);
            let whose = self.owner_name(r.owner);
            let ask = self.repair_prospect(serial);
            let note = if ask.is_some() {
                format!("{name}, {whose}, wore out and is kept to be repaired")
            } else {
                format!("{name}, {whose}, wore out and was thrown away")
            };
            self.log_object(who, None, "broke", serial, r.place, ObjectAct::Broke, note);
            match ask {
                Some((owner, repairer)) => self.open_repair_ask(owner, repairer, serial),
                None => self.things.remove(serial),
            }
        } else if self
            .item_of(serial)
            .is_some_and(|item| matches!(item.key.as_str(), "groundfish-net" | "kelp-knife"))
        {
            self.seek_workplace_repair(who, serial);
        }
        left
    }

    /// Wear restored by a repair; never above what the item was made with.
    pub(super) fn mend_thing(&mut self, serial: u32, uses: i32) -> i32 {
        let item = self.things.record(serial).unwrap();
        let max = item.item.map_or(0, |i| self.s.data.items[i].uses as i32);
        let left = (item.left + uses).min(max);
        self.things
            .set::<crate::things::Durability>(serial, |d| d.0 = left);
        #[cfg(test)]
        if let Some(id) = item.item {
            *self.things.uses_restored.entry(id).or_default() += left - item.left;
        }
        left
    }

    fn held_for_repair(&self, i: Id, thing: u32) -> bool {
        let a = self.get(i);
        (a.repair_ask.as_ref().is_some_and(|ask| ask.thing == thing)
            || a.repair_job.is_some_and(|job| job.thing == thing))
            && self.item_of(thing).is_some_and(|item| {
                matches!(
                    item.key.as_str(),
                    "groundfish-net" | "kelp-knife" | crate::workshop::ISLAND_NET
                )
            })
    }

    /// The best tool for a job at a room: in hand, or hanging in the room's
    /// storage. Ties go to the lowest serial.
    pub(super) fn best_tool(&self, i: Id, room: Id, kind: ItemAbilityKind) -> Option<u32> {
        let mut candidates = self.carried_things(i);
        // A full cabinet can leave a returned workplace tool on the floor.
        // It remains available to the same room's work, not lost from use.
        candidates.extend(self.things_at(Place::Room(room)).into_iter().filter(|&t| {
            self.thing(t)
                .is_some_and(|r| r.owner == Owner::Workplace(room) && r.loan.is_none())
        }));
        for c in self.cabinets(room) {
            candidates.extend(self.things_at(Place::Stored(c)));
        }
        candidates
            .into_iter()
            .filter(|&t| {
                (kind != ItemAbilityKind::Harvest
                    || !self.goes_to_the_field(t)
                    || (self.get(i).room == room
                        && self.thing(t).is_some_and(|r| r.loan.is_none())))
                    && !self.spoken_for(t)
                    && !self.held_for_repair(i, t)
                    && !self.anothers(i, t)
                    && self.item_of(t).is_some_and(|item| {
                        item.category == "tool" && item.work_room.is_none_or(|r| r == room)
                    })
            })
            .map(|t| (self.tool_ability(t, kind), t))
            .filter(|&(benefit, _)| benefit > 0)
            .max_by_key(|&(benefit, t)| (benefit, std::cmp::Reverse(t)))
            .map(|(_, t)| t)
    }

    /// Whether the thing hangs in a cabinet of this room.
    pub(super) fn stored_in(&self, serial: u32) -> Option<Id> {
        match self.things.record(serial)?.place {
            Place::Stored(c) => Some(c),
            _ => None,
        }
    }

    /// Take something out of a container into the hands. The resident must be
    /// where the container is, allowed in, with a hand free.
    pub fn take_thing(&mut self, i: Id, serial: u32, container: Id) -> bool {
        let Some(r) = self.things.record(serial) else {
            return false;
        };
        if !self.can_reach_container(i, container)
            || !self.transfer_thing(serial, Place::Stored(container), Place::Carried(i), i)
        {
            return false;
        }
        self.s.stats.item_taken += 1;
        let note = format!(
            "{} took {} from {}",
            self.s.data.people[i].name,
            self.describe(serial),
            self.s.data.containers[container].name
        );
        self.log_object(i, None, "take", serial, r.place, ObjectAct::Took, note);
        true
    }

    /// Put something the resident holds into a container.
    pub fn put_thing(&mut self, i: Id, serial: u32, container: Id) -> bool {
        let Some(r) = self.things.record(serial) else {
            return false;
        };
        if !self.can_stow_in(i, container)
            || !self.transfer_thing(serial, Place::Carried(i), Place::Stored(container), i)
        {
            return false;
        }
        self.s.stats.item_taken += 1;
        let note = format!(
            "{} put {} in {}",
            self.s.data.people[i].name,
            self.describe(serial),
            self.s.data.containers[container].name
        );
        self.log_object(i, None, "place", serial, r.place, ObjectAct::Put, note);
        true
    }

    /// Set something down in the room the resident is in.
    pub fn set_down(&mut self, i: Id, serial: u32) -> bool {
        let Some(r) = self.things.record(serial) else {
            return false;
        };
        let Some(agent) = self.agents.get(i) else {
            return false;
        };
        let room = agent.room;
        if !self.transfer_thing(serial, Place::Carried(i), Place::Room(room), i) {
            return false;
        }
        let note = format!(
            "{} left {} lying in the {}",
            self.s.data.people[i].name,
            self.describe(serial),
            self.s.data.rooms[room].name
        );
        self.log_object(i, None, "set", serial, r.place, ObjectAct::Set, note);
        true
    }

    /// Pick up something lying in the room the resident stands in.
    pub fn pick_up(&mut self, i: Id, serial: u32) -> bool {
        let Some(r) = self.things.record(serial) else {
            return false;
        };
        let Some(agent) = self.agents.get(i) else {
            return false;
        };
        let room = agent.room;
        if self.kind_of(serial).class == "fixture"
            || self.kind_of(serial).key == ferry_parts::KIND
            || self.kind_of(serial).key == "delivery-parcel"
            || self.cargo_is_wet(serial)
            || self.flood_blocks_entry(room, self.s.clock.now)
            || !self.transfer_thing(serial, Place::Room(room), Place::Carried(i), i)
        {
            return false;
        }
        let note = format!(
            "{} picked up {} in the {}",
            self.s.data.people[i].name,
            self.describe(serial),
            self.s.data.rooms[self.get(i).room].name
        );
        self.log_object(i, None, "take", serial, r.place, ObjectAct::Took, note);
        true
    }

    /// Lend a thing the lender holds to someone in the same room. The owner
    /// stays the owner; the borrower holds it until it is returned.
    pub(super) fn lend_thing(
        &mut self,
        from: Id,
        to: Id,
        serial: u32,
        days: u64,
        kind: &str,
    ) -> bool {
        let Some(r) = self.things.record(serial) else {
            return false;
        };
        let (Some(lender), Some(borrower)) = (self.agents.get(from), self.agents.get(to)) else {
            return false;
        };
        if lender.room != borrower.room
            || matches!(r.owner, Owner::Person(owner) if owner != from)
            || r.owner == Owner::Person(to)
            || self.spoken_for(serial)
            || self.held_for_repair(from, serial)
            || r.loan.is_some_and(|loan| {
                loan.trip.is_some() || loan.to != from || !matches!(r.owner, Owner::Workplace(_))
            })
            || !self.transfer_thing(serial, Place::Carried(from), Place::Carried(to), to)
        {
            return false;
        }
        let now = self.s.clock.now;
        let owner = if r.owner == Owner::Nobody {
            Owner::Person(from)
        } else {
            r.owner
        };
        self.set_owner(serial, owner);
        self.set_loan(
            serial,
            Some(Loan {
                to,
                since: now,
                due: now + days * 1440,
                asked: 0,
                trip: None,
            }),
        );
        self.s.stats.lent += 1;
        let note = format!(
            "{} lent {} to {} until day {}",
            self.s.data.people[from].name,
            self.describe(serial),
            self.s.data.people[to].name,
            (now + days * 1440) / 1440
        );
        self.log_object(
            if kind == "handover" { to } else { from },
            Some(if kind == "handover" { from } else { to }),
            kind,
            serial,
            r.place,
            ObjectAct::Lent,
            note,
        );
        true
    }

    /// One resident passing a tool to another who stands where the work is.
    /// The tool stays its owner's, on loan until the borrower leaves the room.
    pub(super) fn hand_over(&mut self, from: Id, to: Id) -> Option<u32> {
        let (room, job) = (self.get(to).room, self.s.data.people[to].job);
        if self.get(from).room != room || !self.s.data.can_enter(to, room) {
            return None;
        }
        // A tool signed out for the far site is not passed on in the room.
        let holds = |sim: &Sim, i: Id| {
            sim.carried_things(i).into_iter().find(|&t| {
                sim.item_of(t)
                    .is_some_and(|item| item.work_room == Some(job))
                    && sim
                        .thing(t)
                        .is_none_or(|r| r.loan.is_none_or(|l| l.trip.is_none()))
            })
        };
        if holds(self, to).is_some() {
            return None;
        }
        let serial = holds(self, from)?;
        if self.lend_thing(from, to, serial, 1, "handover") {
            self.s.stats.lent -= 1;
            Some(serial)
        } else {
            None
        }
    }

    /// Take the room's tool from its cabinet into the hands, if the resident
    /// has none of its kind and a hand free, and it is not a far-site tool
    /// kept for the checkout walk. A shift whose duty names its
    /// tool has already fetched that one (`take_duty_tool`) and takes no other.
    pub(super) fn borrow_tool(&mut self, i: Id, room: Id) {
        if self.duty_tool(i, room).is_some() {
            return;
        }
        for c in self.cabinets(room) {
            for t in self.things_at(Place::Stored(c)) {
                let Some(item) = self.thing_item(t) else {
                    continue;
                };
                // A far-site tool leaves only on a signed checkout
                // (`tool_checkout.rs`); ordinary work at the bench uses it
                // where it hangs, so the cut never finds it gone.
                // The hand cart likewise stays available for the next haul.
                if self.s.data.items[item].work_room != Some(room)
                    || self.s.data.items[item].key == "hand-cart"
                    || self.goes_to_the_field(t)
                    || self.spoken_for(t)
                    || self
                        .carried_things(i)
                        .iter()
                        .any(|&h| self.thing_item(h) == Some(item))
                {
                    continue;
                }
                self.take_thing(i, t, c);
                return;
            }
        }
    }

    /// The tool the resident's current duty is done with, when that duty
    /// names one kept by this room.
    pub(super) fn duty_tool(&self, i: Id, room: Id) -> Option<Id> {
        let item = self.s.data.duties[self.get(i).duty?].tool?;
        (self.s.data.items[item].work_room == Some(room)).then_some(item)
    }

    /// At the start of a shift whose duty names its tool, hang up any other
    /// of the room's tools still in hand and take that one from the cabinet,
    /// so the tool in a worker's hands follows the work they turn to. A tool
    /// already out in someone else's hands is simply not there to take.
    pub(super) fn take_duty_tool(&mut self, i: Id, room: Id) {
        let Some(item) = self.duty_tool(i, room) else {
            return;
        };
        for t in self.carried_things(i) {
            if self.thing_item(t) != Some(item) {
                self.put_back(i, t, room);
            }
        }
        if self
            .carried_things(i)
            .iter()
            .any(|&h| self.thing_item(h) == Some(item))
        {
            return;
        }
        for c in self.cabinets(room) {
            let found = self
                .things_at(Place::Stored(c))
                .into_iter()
                .find(|&t| self.thing_item(t) == Some(item) && !self.spoken_for(t));
            if let Some(t) = found {
                self.take_thing(i, t, c);
                return;
            }
        }
    }

    /// A resident leaving a room hangs the room's tools back where they came from.
    pub(super) fn return_tools(&mut self, i: Id, room: Id) {
        for t in self.carried_things(i) {
            self.put_back(i, t, room);
        }
    }

    /// Hang one carried tool of this room back in the room's cabinet, unless
    /// it is held for a station order, a repair or a workshop task, or is
    /// signed out for the far site.
    fn put_back(&mut self, i: Id, t: u32, room: Id) {
        // A station order's part leaves the depot as cargo, even when
        // the depot is also the workplace that normally keeps this tool.
        if self.spoken_for(t)
            || self.held_for_repair(i, t)
            || self
                .get(i)
                .workshop_task
                .is_some_and(|task| task.thing == t)
        {
            return;
        }
        let Some(r) = self.things.record(t) else {
            return;
        };
        // A tool signed out for the far site goes back through the
        // cabinet on its own walk (`tool_checkout.rs`), not on the way out.
        if r.loan.is_some_and(|l| l.trip.is_some()) {
            return;
        }
        if self.item_of(t).and_then(|x| x.work_room) != Some(room) {
            return;
        }
        let cabinet = self
            .cabinets(room)
            .into_iter()
            .find(|&c| self.container_room_for(c, r.item) > 0);
        let to = cabinet.map_or(Place::Room(room), Place::Stored);
        if self.return_thing_to(t, i, to, i) {
            let was_loan = r.loan.is_some();
            let destination = match cabinet {
                Some(c) => format!("back in {}", self.s.data.containers[c].name),
                None => format!("down in {}", self.s.data.rooms[room].name),
            };
            let note = format!(
                "{} put {} {}",
                self.s.data.people[i].name,
                self.describe(t),
                destination
            );
            let act = if was_loan {
                ObjectAct::Returned
            } else {
                ObjectAct::Put
            };
            self.log_object(i, None, "place", t, r.place, act, note);
            self.s.stats.item_taken += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{relocate, room};

    #[test]
    fn borrowed_tool_keeps_one_serial_through_bag_and_save() {
        let mut sim = Sim::new(42, VILLAGE);
        let bag = sim
            .s
            .data
            .containers
            .iter()
            .position(|c| c.key == "eva-backpack")
            .unwrap();
        let borrower = sim.s.data.containers[bag].owner.unwrap();
        let shop = room(&sim.s.data, "reach-co-op-shop");
        let lender = (0..sim.agents.len())
            .find(|&i| {
                i != borrower
                    && sim.s.data.people[i].machine.is_none()
                    && sim.s.data.can_enter(i, shop)
            })
            .unwrap();
        for who in [lender, borrower] {
            if sim.get(who).room != shop {
                relocate(&mut sim, who, shop);
            }
        }
        let item = |key| {
            sim.s
                .data
                .items
                .iter()
                .position(|item| item.key == key)
                .unwrap()
        };
        let bread = item("pantry-bread");
        let tool = item("field-kit");
        let owner = Owner::Person(lender);
        let serial = sim.spawn_object(tool, owner, Place::Carried(lender));
        assert!(sim.lend_thing(lender, borrower, serial, 2, "lend"));
        assert!(!sim.lend_thing(borrower, lender, serial, 2, "lend"));
        let loan = sim.thing(serial).unwrap().loan;
        assert_eq!(loan.unwrap().to, borrower);
        let capacity = sim.s.data.containers[bag].capacity;
        // Fill the bag around what Eva already packs (her umbrella) so it
        // is exactly full, then free one slot below.
        let packed = sim.container_load(bag) - sim.s.container_inventory[bag][bread].count;
        let bread_with_tool = capacity - packed - 1;
        sim.s.container_inventory[bag][bread].count = bread_with_tool + 1;
        assert!(!sim.put_thing(borrower, serial, bag));
        assert_eq!(
            sim.carried_things(borrower)
                .iter()
                .filter(|&&t| t == serial)
                .count(),
            1
        );
        sim.s.container_inventory[bag][bread].count -= 1;
        assert!(sim.put_thing(borrower, serial, bag));
        assert!(!sim.put_thing(borrower, serial, bag));
        assert_eq!(sim.container_load(bag), capacity);
        assert_eq!(sim.container_item_count(bag, tool), Some(0));
        assert_eq!(Place::Stored(bag).holder(&sim.s.data), Some(borrower));

        let (saved, agents) = sim.snapshot();
        let mut duplicate = saved.clone();
        let mut other_owner = sim.thing(serial).unwrap();
        other_owner.owner = Owner::Person(borrower);
        duplicate.things.push(other_owner);
        assert!(
            matches!(Sim::restore(duplicate, agents.clone()), Err(err) if err.contains("duplicate object serial"))
        );
        let mut overfull = saved.clone();
        overfull.container_inventory[bag][bread].count += 1;
        assert!(Sim::restore(overfull, agents.clone()).is_err());

        let bytes = serde_json::to_vec(&(saved, agents)).unwrap();
        let (saved, agents) = serde_json::from_slice(&bytes).unwrap();
        let mut restored = Sim::restore(saved, agents).unwrap();
        let stored = restored.thing(serial).unwrap();
        assert_eq!(stored.owner, owner);
        assert_eq!(stored.loan, loan);
        assert_eq!(stored.place, Place::Stored(bag));
        assert!(!restored.take_thing(lender, serial, bag));
        assert!(!restored.take_thing(borrower, u32::MAX, bag));
        assert!(restored.take_thing(borrower, serial, bag));
        assert!(restored.return_thing_to(serial, borrower, Place::Carried(lender), lender));
        let (saved, agents) = restored.snapshot();
        let returned = Sim::restore(saved, agents).unwrap().thing(serial).unwrap();
        assert_eq!(
            (
                returned.serial,
                returned.place,
                returned.owner,
                returned.loan
            ),
            (serial, Place::Carried(lender), owner, None)
        );
        assert_eq!(returned.left, stored.left);
        assert_eq!(
            restored.container_item_count(bag, bread),
            Some(bread_with_tool)
        );
        assert_eq!(restored.container_load(bag), capacity - 1);
    }
}
