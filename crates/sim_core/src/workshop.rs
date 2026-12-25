//! A workplace tool moves through inspection and repair on the ordinary clock.
//!
//! A resident's own tool can come the same way. When it loses its last use
//! in its owner's hands, the owner settles on one resident who works at the
//! workshop that can repair it, the one they trust most (`repair_prospect`,
//! `choose_repairer`). They then speak to that resident where the two share
//! a room, or walk to the workshop in its working hours and ask at the door
//! (`repair_errand`, offered by the `Mending` provider in `decide.rs`). A
//! request that is agreed to hands the tool over, leaves the repairer with a
//! job for that exact tool, and leaves the asker owing them a favour
//! (`request_repair`). The job then goes through the same two stations as
//! the workshop's own tools, and the owner comes back for the tool a day
//! later (`collect_repair`). Nothing here says how the favour is returned.
use super::*;

/// The name the `Mending` provider signs its options with. A plan that
/// carries it is the word, or the walk, to ask for a repair or collect one.
pub(super) const REPAIR: &str = "repair";
/// After a wasted walk, or a repairer with no time, the owner waits this
/// long before trying again.
const REPAIR_RETRY: Minute = 20 * 60;
/// The repairer is given this long before the owner comes back for the tool.
const REPAIR_WAIT: Minute = 1440;
/// A broken tool nobody has agreed to mend in this long is thrown away.
const REPAIR_LAPSE: Minute = 7 * 1440;

pub(super) const NET_SHED: &str = "bay-needle-cove-shed";
pub(super) const ISLAND_NET: &str = "kitt-groundfish-net";

/// First point in a net's working life where the mesh loses its bonus.
pub(super) fn torn_at(item: &Item) -> Option<i32> {
    item.components
        .iter()
        .filter(|c| c.name == "netting")
        .flat_map(|c| &c.faults)
        .map(|f| f.at_uses as i32)
        .max()
}

impl Sim {
    fn workshop_room(&self, key: &str) -> Option<Id> {
        self.s.data.rooms.iter().position(|r| r.key == key)
    }

    /// The workshop that can repair this kind of tool: the one with the two
    /// repair stations and either a matching recipe or a net patch job.
    pub(super) fn repair_shop(&self, item: Id) -> Option<Id> {
        if self.s.data.items[item].key == "kelp-knife" {
            return self.workshop_room("bay-forge");
        }
        if self.s.data.items[item].key == ISLAND_NET {
            return self.workshop_room(NET_SHED);
        }
        let shop = self.workshop_room("reach-workshop")?;
        self.workshop_room("reach-prep-room")?;
        self.workshop_room("reach-repair-room")?;
        if self.s.data.items[item].key == "groundfish-net" {
            return Some(shop);
        }
        let recipes = &self.s.data.recipes;
        recipes
            .iter()
            .any(|r| r.work_room == shop && r.output_item == item)
            .then_some(shop)
    }

    // The cooperative makes nets, but the workshop can patch torn netting.
    // Use the same wear threshold that disables the mesh harvest bonus.
    pub(super) fn torn_net(&self, thing: u32) -> bool {
        let Some(r) = self.thing(thing) else {
            return false;
        };
        self.item_of(thing).is_some_and(|item| {
            matches!(item.key.as_str(), "groundfish-net" | ISLAND_NET)
                && torn_at(item).is_some_and(|at| r.left <= at)
        })
    }

    fn dull_kelp_knife(&self, thing: u32) -> bool {
        self.thing(thing).is_some_and(|r| {
            self.item_of(thing)
                .is_some_and(|item| item.key == "kelp-knife" && r.left * 2 < item.uses as i32)
        })
    }

    pub(super) fn seek_workplace_repair(&mut self, i: Id, thing: u32) {
        if self.get(i).repair_ask.is_some()
            || !(self.torn_net(thing) || self.dull_kelp_knife(thing))
        {
            return;
        }
        let r = self.thing(thing).unwrap();
        let work = self.s.data.people[i].job;
        if r.owner != Owner::Workplace(work)
            || r.loan.is_some()
            || self.s.data.people[i].machine.is_some()
        {
            return;
        }
        let Some(j) = self.choose_repairer(i, r.item.unwrap(), &[]) else {
            return;
        };
        match r.place {
            Place::Carried(k) if k == i => {}
            Place::Stored(c) if self.take_thing(i, thing, c) => {}
            Place::Room(room) if room == work && self.pick_up(i, thing) => {}
            _ => return,
        }
        self.open_repair_ask(i, j, thing);
    }

    /// Whom the owner of a broken tool would ask: a resident who works at
    /// the workshop that can repair it, the one the owner trusts most, a
    /// friend before the rest. Someone the owner already owes a favour, has
    /// an open quarrel with or is feuding with is not asked, nor is anyone
    /// in `skip`.
    fn choose_repairer(&self, owner: Id, item: Id, skip: &[Id]) -> Option<Id> {
        let shop = self.repair_shop(item)?;
        let bonds = &self.get(owner).bonds;
        let mut best: Option<(i32, bool, Id)> = None;
        for q in self.active_residents() {
            if q.id == owner || q.job != shop || q.machine.is_some() || skip.contains(&q.id) {
                continue;
            }
            let bond = bonds.get(&q.id);
            if self.s.data.rooms[shop].key != NET_SHED
                && bond.is_some_and(|b| b.owed > 0 || b.rift.is_some() || b.feud.is_some())
            {
                continue;
            }
            let trust = bond.map_or(0, |b| b.trust);
            let friend = bond.is_some_and(|b| b.friends.is_some());
            let warmth = trust + if friend { 10 } else { 0 };
            let known = bond.is_some();
            // The most trusted; then someone known before a stranger; then
            // the first in content order.
            if best.is_none_or(|(w, k, _)| (warmth, known) > (w, k)) {
                best = Some((warmth, known, q.id));
            }
        }
        best.map(|(_, _, id)| id)
    }

    /// Whether a tool that has just lost its last use is kept to be
    /// repaired, and if so by whose asking: the owner and the resident they
    /// would ask. The tool must be a resident's own and in their own hands,
    /// of a kind that is not one workplace's kit, with nothing else of
    /// theirs already waiting on a repair, and somebody must be able to
    /// repair it.
    pub(super) fn repair_prospect(&self, serial: u32) -> Option<(Id, Id)> {
        let r = self.thing(serial)?;
        let item = r.item?;
        let Owner::Person(owner) = r.owner else {
            return None;
        };
        if r.place != Place::Carried(owner)
            || r.loan.is_some()
            || self.s.data.items[item].work_room.is_some()
            || self.s.data.people[owner].machine.is_some()
            || self.get(owner).repair_ask.is_some()
        {
            return None;
        }
        let repairer = self.choose_repairer(owner, item, &[])?;
        Some((owner, repairer))
    }

    /// The owner settles on whom to ask, and the island is told.
    pub(super) fn open_repair_ask(&mut self, owner: Id, repairer: Id, serial: u32) {
        let Some(item) = self.thing_item(serial) else {
            return;
        };
        let now = self.s.clock.now;
        self.edit(owner).repair_ask = Some(RepairAsk {
            thing: serial,
            item,
            repairer,
            since: now,
            next: now,
            turned_down: vec![],
            accepted: None,
        });
        self.log_repair(owner, repairer, serial, item, RepairStage::Chosen, "seek");
    }

    /// One step of a repair request, told with all three names: the asker,
    /// the repairer and the tool. Returns the event.
    fn log_repair(
        &mut self,
        asker: Id,
        repairer: Id,
        thing: u32,
        item: Id,
        stage: RepairStage,
        kind: &str,
    ) -> u64 {
        let people = &self.s.data.people;
        let (who, whom) = (&people[asker].name, &people[repairer].name);
        let tool = self.things.name(thing);
        let detail = match stage {
            RepairStage::Chosen if self.torn_net(thing) => format!(
                "{who} found torn mesh in the netting of {tool} and will ask {whom} to patch it"
            ),
            RepairStage::Chosen => format!("{who} means to ask {whom} to repair {tool}"),
            RepairStage::Accepted => format!("{who} asked {whom} to repair {tool}: agreed"),
            RepairStage::Refused => format!("{who} asked {whom} to repair {tool}: refused"),
            RepairStage::Busy if kind == "needs-twine" => {
                format!("{who} must bring {tool} back another day. {whom} is out of tarred twine.")
            }
            RepairStage::Busy if kind == "needs-steel" => {
                format!("{who} must bring {tool} back another day. {whom} is out of repair steel.")
            }
            RepairStage::Busy => format!("{who} asked {whom} to repair {tool}: no time yet"),
            RepairStage::GivenUp => format!("{who} gave up on having {tool} repaired"),
            RepairStage::Collected => format!("{who} has {tool} back, mended by {whom}"),
        };
        let payload = Payload::RepairAsk {
            asker,
            repairer,
            thing,
            item,
            stage,
        };
        self.log(
            asker,
            "workshop",
            kind,
            Some(repairer),
            detail,
            payload,
            vec![],
        )
    }

    /// Whether a repairer is in their workshop or at one of its stations.
    fn repair_inside(&self, j: Id) -> bool {
        let shop = self.s.data.people[j].job;
        let room = self.get(j).room;
        room == shop || self.s.data.rooms[room].parent == shop
    }

    /// Whether the two can speak now: in one room, or across the workshop
    /// door, the repairer inside and the asker on the doorstep, as a
    /// neighbour knocks to borrow a pot. Nobody asleep or walking off is
    /// spoken to.
    fn repair_meeting(&self, i: Id, j: Id) -> bool {
        let b = self.get(j);
        if matches!(b.act, Sleep | Travel) {
            return false;
        }
        let here = self.get(i).room;
        let shop = self.s.data.people[j].job;
        let doorstep = self.s.data.rooms[shop].parent;
        if matches!(self.s.data.rooms[shop].key.as_str(), "bay-forge" | NET_SHED) {
            return (here == doorstep || here == shop) && self.staffing_shop(j, shop);
        }
        b.room == here || (here == doorstep && self.repair_inside(j))
    }

    fn repair_contact(&self, customer: Id, ask: &RepairAsk) -> Id {
        let preferred = ask.repairer;
        let shop = self.s.data.people[preferred].job;
        if ask.accepted.is_some() || self.s.data.rooms[shop].key != "bay-forge" {
            return preferred;
        }
        // Anyone working the forge counter can take a new request. Once
        // accepted, the customer returns to the worker holding the knife.
        let available = |i| {
            i != customer
                && self.staffing_shop(i, shop)
                && self.get(i).repair_job.is_none()
                && self.can_hold(i, ask.thing)
        };
        if available(preferred) {
            return preferred;
        }
        self.present[shop]
            .iter()
            .copied()
            .find(|&i| available(i))
            .unwrap_or(preferred)
    }

    /// What the owner of a broken tool does about it next, if anything is
    /// due: the act, the room and the repairer. They speak to the repairer
    /// at once when the two can speak. Otherwise, in the repairer's working
    /// hours they head to the workshop, or to its
    /// doorstep when the workshop is closed to them. They know the working
    /// hours and the door. Needle Cove also serves customers from across the ferry.
    pub(super) fn repair_errand(&self, i: Id) -> Option<(Act, Id, Id)> {
        let a = self.get(i);
        let ask = a.repair_ask.as_ref()?;
        let now = self.s.clock.now;
        if now < ask.next {
            return None;
        }
        let j = self.repair_contact(i, ask);
        let place = self.thing(ask.thing)?.place;
        match ask.accepted {
            // Still to be asked: the tool goes along in the owner's hands.
            None if place != Place::Carried(i) => return None,
            // Agreed: the repairer is given a day before the owner returns.
            Some((_, at)) if now < at + REPAIR_WAIT => return None,
            _ => {}
        }
        // A tool left at the workshop is only handed out from there.
        let asking = ask.accepted.is_none();
        let at_hand = asking || place == Place::Carried(j) || self.repair_inside(j);
        let here = a.room;
        if at_hand && self.repair_meeting(i, j) {
            return Some((Talk, here, j));
        }
        let d = &self.s.data;
        let shop = d.people[j].job;
        let spot = if d.can_enter(i, shop) {
            shop
        } else {
            d.rooms[shop].parent
        };
        let reachable = here != spot
            && (d.rooms[shop].key == NET_SHED || d.district(spot) == d.district(here))
            && (if d.rooms[shop].key == "bay-forge" {
                self.staffing_shop(j, shop)
            } else {
                self.on_shift(j)
            })
            && d.route_for(i, here, spot).is_some();
        reachable.then_some((Personal, spot, j))
    }

    /// Put off the next try at a repair request until `until`.
    fn defer_repair(&mut self, i: Id, until: Minute) {
        if let Some(ask) = self.edit(i).repair_ask.as_mut() {
            ask.next = until;
        }
    }

    /// A plan the `Mending` provider signed has brought the owner to where
    /// they meant to speak to the repairer. Returns whether the plan was
    /// such a plan; if it was, it has been carried out.
    pub(super) fn pursue_repair(&mut self, i: Id, plan: &Plan) -> bool {
        if plan.why.as_ref().is_none_or(|w| w.provider != REPAIR) {
            return false;
        }
        let here = self.get(i).room;
        let now = self.s.clock.now;
        let Some(mut ask) = self.get(i).repair_ask.clone() else {
            self.fail(i, "nothing left to have repaired");
            return true;
        };
        let contact = self.repair_contact(i, &ask);
        if !self.repair_meeting(i, contact) {
            // Nobody answered the door: another day.
            self.defer_repair(i, now + REPAIR_RETRY);
            self.start(i, Wait, here, 10);
            return true;
        }
        if ask.accepted.is_some() {
            self.collect_repair(i, &ask);
        } else {
            ask.repairer = contact;
            self.request_repair(i, &ask);
        }
        true
    }

    /// Whether the repairer says yes: their own good nature and what they
    /// make of the asker, with a little of the day's mood. An open quarrel
    /// or a feud between the two, on either side, is a no.
    fn grants_repair(&self, asker: Id, repairer: Id) -> bool {
        let q = &self.s.data.people[repairer];
        let sour = |x: Id, y: Id| {
            let bond = self.get(x).bonds.get(&y);
            bond.is_some_and(|b| b.rift.is_some() || b.feud.is_some())
        };
        if sour(asker, repairer) || sour(repairer, asker) {
            return false;
        }
        let bond = self.get(repairer).bonds.get(&asker);
        let trust = bond.map_or(0, |b| b.trust);
        let friend = i32::from(self.friends(repairer, asker)) * 15;
        let roll = (draw(self.s.seed, repairer, self.s.clock.now + 29) % 40) as i32;
        q.community / 2 + q.social / 4 + trust * 2 + friend + roll > 45
    }

    /// The request itself, made face to face or across the workshop door.
    fn request_repair(&mut self, i: Id, ask: &RepairAsk) {
        let (j, thing, item) = (ask.repairer, ask.thing, ask.item);
        let here = self.get(i).room;
        let now = self.s.clock.now;
        self.edit(i).last_chat = now;
        let place = self.thing(thing).map(|r| r.place);
        if place != Some(Place::Carried(i)) {
            // The tool is not in hand to be passed over: another day.
            self.defer_repair(i, now + REPAIR_RETRY);
            return self.start(i, Wait, here, 5);
        }
        if self.get(j).repair_job.is_some() || !self.can_hold(j, thing) {
            // One promised repair at a time, and a hand free for the tool.
            self.log_repair(i, j, thing, item, RepairStage::Busy, "busy");
            self.defer_repair(i, now + REPAIR_RETRY);
            return self.start(i, Wait, here, 5);
        }
        let forge = self.s.data.rooms[self.s.data.people[j].job].key == "bay-forge";
        if forge && self.forge_steel().is_none() {
            self.log_repair(i, j, thing, item, RepairStage::Busy, "needs-steel");
            self.defer_repair(i, now + REPAIR_RETRY);
            return self.start(i, Wait, here, 5);
        }
        let net_shed = self.s.data.rooms[self.s.data.people[j].job].key == NET_SHED;
        if net_shed && self.net_twine(self.s.data.people[j].job).is_none() {
            self.log_repair(i, j, thing, item, RepairStage::Busy, "needs-twine");
            self.defer_repair(i, now + REPAIR_RETRY);
            return self.start(i, Wait, here, 5);
        }
        if !forge && !net_shed && !self.grants_repair(i, j) {
            self.log_repair(i, j, thing, item, RepairStage::Refused, "refused");
            self.snub(i, j);
            self.edit(i).emotion = -3;
            return self.reconsider_repair(i, j);
        }
        // Agreed. The tool changes hands, the repairer has a job for that
        // exact tool, and the asker owes them for it.
        self.set_place(thing, Place::Carried(j));
        self.handle(thing, j);
        let request = self.log_repair(i, j, thing, item, RepairStage::Accepted, "request");
        self.edit(j).repair_job = Some(RepairJob {
            thing,
            asker: i,
            request,
            accepted: now,
        });
        if let Some(mine) = self.edit(i).repair_ask.as_mut() {
            mine.repairer = j;
            mine.accepted = Some((request, now));
            mine.next = now + REPAIR_WAIT;
        }
        let tool = self.things.name(thing);
        let event = if net_shed {
            request
        } else {
            self.owe_favour(i, j, &format!("repairing {tool}"), request)
        };
        let asker = self.s.data.people[i].name.clone();
        let repairer = self.s.data.people[j].name.clone();
        self.remember(i, event, format!("{repairer} agreed to repair {tool}"));
        self.remember(j, event, format!("agreed to repair {tool} for {asker}"));
        self.start(i, Wait, here, 10);
    }

    /// Turned down: the owner thinks of someone else to ask, or gives up.
    fn reconsider_repair(&mut self, i: Id, refuser: Id) {
        let here = self.get(i).room;
        let now = self.s.clock.now;
        if let Some(mut ask) = self.get(i).repair_ask.clone() {
            ask.turned_down.push(refuser);
            let (thing, item) = (ask.thing, ask.item);
            match self.choose_repairer(i, item, &ask.turned_down) {
                Some(next) => {
                    ask.repairer = next;
                    ask.next = now + 60;
                    self.edit(i).repair_ask = Some(ask);
                    self.log_repair(i, next, thing, item, RepairStage::Chosen, "seek");
                }
                None => self.give_up_repair(i, refuser),
            }
        }
        self.start(i, Wait, here, 5);
    }

    /// Whether some chore under way has this thing taken up.
    fn in_a_task(&self, thing: u32) -> bool {
        for a in &self.agents {
            if a.task.as_ref().is_some_and(|t| t.tools.contains(&thing)) {
                return true;
            }
        }
        false
    }

    /// Nobody will mend it: the owner throws the tool away after all.
    /// `last` is the resident they last meant to ask.
    fn give_up_repair(&mut self, i: Id, last: Id) {
        let Some(ask) = self.edit(i).repair_ask.take() else {
            return;
        };
        let (thing, item) = (ask.thing, ask.item);
        self.log_repair(i, last, thing, item, RepairStage::GivenUp, "gave-up");
        let Some(record) = self.thing(thing) else {
            return;
        };
        let broken = record.left == 0 && record.owner == Owner::Person(i);
        if !broken || self.in_a_task(thing) {
            return;
        }
        let whose = self.owner_name(record.owner);
        let name = &record.name;
        let note = format!("{name}, {whose}, could not be repaired and was thrown away");
        let place = record.place;
        self.log_object(i, None, "discard", thing, place, ObjectAct::Lost, note);
        self.things.remove(thing);
    }

    /// Back for the tool a day or more later: it is handed over if it is
    /// mended and the repairer has it at hand.
    fn collect_repair(&mut self, i: Id, ask: &RepairAsk) {
        let (j, thing, item) = (ask.repairer, ask.thing, ask.item);
        let here = self.get(i).room;
        let now = self.s.clock.now;
        self.edit(i).last_chat = now;
        let Some(record) = self.thing(thing) else {
            self.edit(i).repair_ask = None;
            return self.start(i, Wait, here, 5);
        };
        let shop = self.s.data.people[j].job;
        let inside = self.repair_inside(j);
        let at_hand = match record.place {
            Place::Carried(k) => k == j,
            Place::Worn(_) => false,
            Place::Stored(c) => inside && self.s.data.containers[c].room == Some(shop),
            Place::Room(room) => inside && room == shop,
        };
        let task = self.get(j).workshop_task;
        let on_the_bench = task.is_some_and(|t| t.thing == thing);
        if record.left <= 0
            || self.torn_net(thing)
            || self.dull_kelp_knife(thing)
            || on_the_bench
            || !at_hand
            || !self.can_hold(i, thing)
        {
            // Not mended yet, or no hand free for it: another day.
            self.defer_repair(i, now + REPAIR_RETRY);
            return self.start(i, Wait, here, 5);
        }
        self.set_place(thing, Place::Carried(i));
        self.handle(thing, i);
        self.edit(i).repair_ask = None;
        let job = self.get(j).repair_job;
        if job.is_some_and(|k| k.thing == thing) {
            self.edit(j).repair_job = None;
        }
        let event = self.log_repair(i, j, thing, item, RepairStage::Collected, "collected");
        let tool = self.things.name(thing);
        let repairer = self.s.data.people[j].name.clone();
        self.remember(i, event, format!("{repairer} mended {tool}"));
        self.start(i, Wait, here, 5);
    }

    /// Housekeeping at the end of every activity: a broken tool nobody has
    /// agreed to mend for a week is given up on, and a request or a promised
    /// job whose tool no longer exists is forgotten.
    pub(super) fn lapse_repair(&mut self, i: Id) {
        let now = self.s.clock.now;
        if let Some(job) = self.get(i).repair_job
            && self.thing(job.thing).is_none()
        {
            self.edit(i).repair_job = None;
        }
        let Some(ask) = self.get(i).repair_ask.as_ref() else {
            return;
        };
        let (thing, repairer) = (ask.thing, ask.repairer);
        let stale = ask.accepted.is_none() && now >= ask.since + REPAIR_LAPSE;
        if self.thing(thing).is_none() {
            self.edit(i).repair_ask = None;
        } else if stale {
            self.give_up_repair(i, repairer);
        }
    }

    /// The tool this resident agreed to mend, while it is still broken and
    /// in their hands.
    fn promised_repair(&self, i: Id) -> Option<u32> {
        let job = self.get(i).repair_job?;
        let r = self.thing(job.thing)?;
        ((r.left == 0 || self.torn_net(job.thing)) && r.place == Place::Carried(i))
            .then_some(job.thing)
    }

    fn forge_steel(&self) -> Option<Id> {
        self.s
            .data
            .resources
            .iter()
            .enumerate()
            .find_map(|(id, r)| {
                (r.key == "reclaimed-steel" && self.s.resources[id].stored > r.daily_use)
                    .then_some(id)
            })
    }

    /// The forge sharpens the knife entrusted to it during a completed shift.
    pub(super) fn finish_forge_repair(&mut self, i: Id, work: Id) -> bool {
        if self.s.data.rooms[work].key != "bay-forge" || self.s.data.people[i].job != work {
            return false;
        }
        let Some(job) = self.get(i).repair_job else {
            return false;
        };
        let Some(steel) = self.forge_steel() else {
            return false;
        };
        if !self.dull_kelp_knife(job.thing)
            || self
                .thing(job.thing)
                .is_none_or(|r| r.place != Place::Carried(i))
        {
            return false;
        }
        let uses = self.item_of(job.thing).unwrap().uses as i32;
        self.s.resources[steel].stored -= 1;
        let left = self.mend_thing(job.thing, uses);
        self.s.stats.mended += 1;
        let name = &self.s.data.people[i].name;
        let tool = self.things.name(job.thing);
        self.log(
            i,
            "workshop",
            "mended",
            Some(job.asker),
            format!("{name} restored {tool} at the repair counter using 1 kg of reclaimed steel ({left} uses left)"),
            Payload::Workshop {
                thing: job.thing,
                stage: WorkshopStage::Repairing,
                peer: Some(job.asker),
            },
            vec![job.request],
        );
        true
    }

    fn net_twine(&self, work: Id) -> Option<(Id, Id)> {
        let twine = self.s.data.item_id("tarred-twine")?;
        self.cabinets(work)
            .into_iter()
            .find(|&shelf| self.s.container_inventory[shelf][twine].count > 0)
            .map(|shelf| (shelf, twine))
    }

    pub fn mending_island_net(&self, i: Id) -> bool {
        let a = self.get(i);
        self.s.data.rooms[a.room].key == NET_SHED
            && a.act == Work
            && self.net_twine(a.room).is_some()
            && self
                .promised_repair(i)
                .is_some_and(|net| self.torn_net(net))
    }

    pub(super) fn finish_net_repair(&mut self, i: Id, work: Id) -> bool {
        if self.s.data.rooms[work].key != NET_SHED || self.s.data.people[i].job != work {
            return false;
        }
        let Some(job) = self.get(i).repair_job else {
            return false;
        };
        let Some((shelf, twine)) = self.net_twine(work) else {
            return false;
        };
        if self.promised_repair(i) != Some(job.thing) || !self.torn_net(job.thing) {
            return false;
        }
        let uses = self.item_of(job.thing).unwrap().uses as i32;
        self.s.container_inventory[shelf][twine].count -= 1;
        self.mend_thing(job.thing, uses);
        self.s.stats.mended += 1;
        let name = &self.s.data.people[i].name;
        let net = self.things.name(job.thing);
        self.log(
            i,
            "workshop",
            "mended",
            Some(job.asker),
            format!("{name} stitched the torn mesh on {net} with tarred twine at Needle Cove"),
            Payload::Workshop {
                thing: job.thing,
                stage: WorkshopStage::Repairing,
                peer: Some(job.asker),
            },
            vec![job.request],
        );
        true
    }

    pub(super) fn begin_workshop_repair(&mut self, i: Id, work: Id) {
        if self.s.data.people[i].job != work {
            return;
        }
        // Inspect the crew's kit when taking up a shift. A damaged tool
        // can sit unused for days while a better one is available.
        let room = self.s.data.rooms[work].key.as_str();
        if matches!(room, "bay-kelp-shed" | "reach-cooperative") {
            let damaged = self
                .carried_things(i)
                .into_iter()
                .chain(
                    self.cabinets(work)
                        .into_iter()
                        .flat_map(|c| self.things_at(Place::Stored(c))),
                )
                .chain(self.things_at(Place::Room(work)))
                .find(|&t| {
                    self.thing(t).is_some_and(|r| {
                        r.owner == Owner::Workplace(work) && r.loan.is_none()
                    }) && !self.spoken_for(t)
                        && (self.dull_kelp_knife(t) || self.torn_net(t))
                });
            if let Some(tool) = damaged {
                self.seek_workplace_repair(i, tool);
            }
            return;
        }
        if self.get(i).workshop_task.is_some()
            || self.workshop_room("reach-workshop") != Some(work)
            || self.workshop_room("reach-prep-room").is_none()
            || self.workshop_room("reach-repair-room").is_none()
        {
            return;
        }
        // A repair promised to someone comes before the workshop's own tools.
        if let Some(thing) = self.promised_repair(i) {
            let cabinets = self.cabinets(work);
            if let Some(&cabinet) = cabinets.first() {
                self.edit(i).workshop_task = Some(WorkshopTask {
                    thing,
                    cabinet,
                    stage: WorkshopStage::ToPrep,
                });
                return;
            }
        }
        let candidate = self.cabinets(work).into_iter().find_map(|cabinet| {
            self.things_at(Place::Stored(cabinet))
                .into_iter()
                .find(|&t| {
                    !self.spoken_for(t)
                        && self.thing(t).is_some_and(|r| {
                            r.loan.is_none()
                                && r.owner == Owner::Workplace(work)
                                && self.item_of(t).is_some_and(|item| {
                                    item.work_room == Some(work) && r.left * 2 < item.uses as i32
                                })
                        })
                })
                .map(|t| (cabinet, t))
        });
        let Some((cabinet, thing)) = candidate else {
            return;
        };
        if !self.take_thing(i, thing, cabinet) {
            return;
        }
        self.edit(i).workshop_task = Some(WorkshopTask {
            thing,
            cabinet,
            stage: WorkshopStage::ToPrep,
        });
        // The remark names the real tool and its actual wear, and only reaches a
        // colleague who is physically present and working at this moment.
        if let Some(peer) = self.occupants(work).iter().copied().find(|&j| {
            j != i
                && self.s.data.people[j].job == work
                && self.get(j).act == Work
                && self.get(j).end > self.s.clock.now
        }) {
            let left = self.thing(thing).unwrap().left;
            self.log(
                i,
                "workshop",
                "remark",
                Some(peer),
                format!(
                    "{} told {} that {} has {left} uses left and needs inspection",
                    self.s.data.people[i].name,
                    self.s.data.people[peer].name,
                    self.things.name(thing)
                ),
                Payload::Workshop {
                    thing,
                    stage: WorkshopStage::ToPrep,
                    peer: Some(peer),
                },
                vec![],
            );
        }
    }

    pub(super) fn workshop_plan(&self, i: Id) -> Option<Plan> {
        let task = self.get(i).workshop_task?;
        let key = match task.stage {
            WorkshopStage::ToPrep | WorkshopStage::Preparing => "reach-prep-room",
            WorkshopStage::ToRepair | WorkshopStage::Repairing => "reach-repair-room",
            WorkshopStage::ToStore => "reach-workshop",
        };
        Some(Plan {
            why: None,
            packed: None,
            act: Personal,
            to: self.workshop_room(key)?,
            peer: None,
            score: 0,
            errand: None,
            chore: None,
            visit: None,
        })
    }

    pub(super) fn start_workshop_step(&mut self, i: Id, plan: &Plan) -> bool {
        let Some(task) = self.get(i).workshop_task else {
            return false;
        };
        if plan.act != Personal || self.workshop_plan(i).is_none_or(|p| p.to != plan.to) {
            return false;
        }
        if self
            .thing(task.thing)
            .is_none_or(|r| r.place != Place::Carried(i))
        {
            self.edit(i).workshop_task = None;
            self.fail(i, "repair input no longer held");
            return true;
        }
        match task.stage {
            WorkshopStage::ToPrep | WorkshopStage::ToRepair => {
                let stage = if task.stage == WorkshopStage::ToPrep {
                    WorkshopStage::Preparing
                } else {
                    WorkshopStage::Repairing
                };
                self.edit(i).workshop_task.as_mut().unwrap().stage = stage;
                self.log(
                    i,
                    "workshop",
                    "begin",
                    None,
                    format!(
                        "{} began {:?} {} at {}",
                        self.s.data.people[i].name,
                        stage,
                        self.things.name(task.thing),
                        self.s.data.rooms[plan.to].name
                    ),
                    Payload::Workshop {
                        thing: task.thing,
                        stage,
                        peer: None,
                    },
                    vec![],
                );
                self.start(i, Wait, plan.to, 30);
            }
            WorkshopStage::ToStore => {
                let item = self.thing(task.thing).unwrap().item;
                let destination = std::iter::once(task.cabinet)
                    .chain(self.cabinets(plan.to))
                    .find(|&c| self.container_room_for(c, item) > 0);
                if destination.is_none_or(|c| !self.put_thing(i, task.thing, c)) {
                    self.set_down(i, task.thing);
                }
                self.edit(i).workshop_task = None;
                self.start(i, Wait, plan.to, 5);
            }
            _ => self.fail(i, "repair step already in progress"),
        }
        true
    }

    pub(super) fn finish_workshop_step(&mut self, i: Id) {
        let Some(task) = self.get(i).workshop_task else {
            return;
        };
        let stage = match task.stage {
            WorkshopStage::Preparing => WorkshopStage::ToRepair,
            WorkshopStage::Repairing => {
                if self
                    .thing(task.thing)
                    .is_none_or(|r| r.place != Place::Carried(i))
                {
                    self.edit(i).workshop_task = None;
                    return;
                }
                // Charge at completion only. A shortage releases the station,
                // leaving the promise in hand for the next work shift.
                let name = &self.s.data.people[i].name;
                let tool = self.things.name(task.thing);
                let action = if self.torn_net(task.thing) {
                    let cable = self
                        .s
                        .data
                        .resources
                        .iter()
                        .position(|r| r.key == "salvaged-cable")
                        .filter(|&k| {
                            self.s.resources[k].stored
                                > self.s.data.resources[k].daily_use
                        });
                    let Some(k) = cable else {
                        let detail = format!(
                            "{name} needs 1 kg of salvaged cable above the daily reserve to patch the torn netting on {tool}"
                        );
                        self.edit(i).workshop_task = None;
                        self.log(
                            i,
                            "workshop",
                            "shortage",
                            None,
                            detail,
                            Payload::Workshop {
                                thing: task.thing,
                                stage: WorkshopStage::Repairing,
                                peer: None,
                            },
                            vec![],
                        );
                        return;
                    };
                    self.s.resources[k].stored -= 1;
                    format!("{name} patched the torn netting on {tool} with 1 kg of salvaged cable")
                } else {
                    format!("{name} repaired {tool}")
                };
                let gain = self
                    .item_of(task.thing)
                    .map_or(0, |item| (item.uses as i32 * 4 / 10).max(1));
                let left = self.mend_thing(task.thing, gain);
                self.s.stats.mended += 1;
                let job = self.get(i).repair_job.filter(|j| j.thing == task.thing);
                let peer = job.map(|j| j.asker);
                self.log(
                    i,
                    "workshop",
                    "mended",
                    peer,
                    format!("{action}: {left} uses left"),
                    Payload::Workshop {
                        thing: task.thing,
                        stage: WorkshopStage::Repairing,
                        peer,
                    },
                    job.into_iter().map(|j| j.request).collect(),
                );
                WorkshopStage::ToStore
            }
            _ => return,
        };
        self.edit(i).workshop_task.as_mut().unwrap().stage = stage;
    }
}

#[test]
fn reach_crew_sets_aside_only_the_torn_net() {
    let mut sim = Sim::new(42, crate::ISLAND);
    let work = sim.workshop_room("reach-cooperative").unwrap();
    let crew = sim
        .active_residents()
        .find(|p| p.job == work && p.machine.is_none())
        .unwrap()
        .id;
    sim.edit(crew).room = work;
    sim.begin_workshop_repair(crew, work);

    let ask = sim.get(crew).repair_ask.as_ref().unwrap();
    let net = ask.thing;
    assert_eq!(sim.item_of(net).unwrap().key, "groundfish-net");
    assert!(sim.torn_net(net));
    assert_eq!(sim.thing(net).unwrap().place, Place::Carried(crew));
    assert_eq!(
        sim.s.data.people[ask.repairer].job,
        sim.workshop_room("reach-workshop").unwrap()
    );
    let spare = sim.best_tool(crew, work, ItemAbilityKind::Harvest).unwrap();
    assert_ne!(spare, net);
    assert!(!sim.torn_net(spare));

    // Leaving the shift doesn't hang the damaged gear back up for a colleague.
    sim.return_tools(crew, work);
    assert_eq!(sim.thing(net).unwrap().place, Place::Carried(crew));
}
