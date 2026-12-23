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
pub(super) const REFIT: &str = "sledge refit";
const REPAIR_RETRY: Minute = 20 * 60;
/// The repairer is given this long before the owner comes back for the tool.
const REPAIR_WAIT: Minute = 1440;
/// A broken tool nobody has agreed to mend in this long is thrown away.
const REPAIR_LAPSE: Minute = 7 * 1440;

pub(super) const NET_SHED: &str = "bay-needle-cove-shed";
pub(super) const ISLAND_NET: &str = "kitt-groundfish-net";

impl Sim {
    fn workshop_room(&self, key: &str) -> Option<Id> {
        self.s.data.rooms.iter().position(|r| r.key == key)
    }

    /// Refit pieces that belong in this cabinet but are out of it: carried
    /// by a fitter, left at a station or set down in the workshop. The
    /// cabinet keeps a slot for each one. The bench makes tools until the
    /// cabinet is full, so without that slot the finished sledge comes back
    /// to the one-place spare-parts shelf and blocks the feeder relay that
    /// a power repair waits for.
    pub(super) fn refit_away(&self, c: Id) -> Vec<u32> {
        let Some(room) = self.s.data.containers.get(c).and_then(|c| c.room) else {
            return vec![];
        };
        if self.s.data.rooms[room].key != "reach-workshop"
            || self.cabinets(room).first() != Some(&c)
        {
            return vec![];
        }
        let rooms = ["reach-workshop", "reach-prep-room", "reach-repair-room"]
            .into_iter()
            .filter_map(|key| self.workshop_room(key))
            .map(Place::Room);
        let hands = (0..self.agents.len())
            .filter(|&i| self.agents[i].workshop_task.is_some())
            .map(Place::Carried);
        rooms
            .chain(hands)
            .flat_map(|place| self.things_at(place))
            .filter(|&t| self.thing(t).is_some_and(|r| r.refit.is_some()))
            .collect()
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
                && item.components.iter().any(|c| {
                    c.name == "netting" && c.faults.iter().any(|f| r.left <= f.at_uses as i32)
                })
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

    fn shift_end(&self, i: Id) -> Minute {
        let (open, length) = self.workday(i);
        let now = self.s.clock.now;
        now + length.saturating_sub((now % 1440 + 1440 - open % 1440) % 1440)
    }

    fn prepared_sledge(&self, i: Id, prep: Id) -> Option<(u32, Id)> {
        self.things_at(Place::Room(prep))
            .into_iter()
            .find_map(|thing| {
                let SledgeRefit::Prepared { by, resume_at } = self.thing(thing)?.refit? else {
                    return None;
                };
                (by != i && self.s.clock.now >= resume_at && self.can_hold(i, thing))
                    .then_some((thing, by))
            })
    }

    pub(super) fn refit_plan(&self, i: Id) -> Option<Plan> {
        let work = self.s.data.people[i].job;
        if self.get(i).act != Work
            || self.get(i).room != work
            || self.workshop_room("reach-workshop") != Some(work)
            || !self.on_shift(i)
            || self.shift_end(i) < self.s.clock.now + 60
        {
            return None;
        }
        let prep = self.workshop_room("reach-prep-room")?;
        if self.occupants(prep).len() + self.reserved[prep] >= self.s.data.rooms[prep].capacity {
            return None;
        }
        self.prepared_sledge(i, prep)?;
        Some(Plan {
            why: None,
            packed: None,
            act: Personal,
            to: prep,
            peer: None,
            score: 0,
            errand: None,
            chore: None,
            visit: None,
        })
    }

    pub(super) fn resume_refit(&mut self, i: Id, plan: &Plan) -> bool {
        if plan.why.as_ref().is_none_or(|w| w.provider != REFIT) {
            return false;
        }
        let work = self.s.data.people[i].job;
        if let Some((thing, by)) = self.prepared_sledge(i, plan.to)
            && self.on_shift(i)
            && let Some(&cabinet) = self.cabinets(work).first()
            && self.pick_up(i, thing)
        {
            self.edit(i).workshop_task = Some(WorkshopTask {
                thing,
                cabinet,
                stage: WorkshopStage::ToRepair,
            });
            let previous = &self.s.data.people[by].name;
            self.refit_news(
                i,
                thing,
                "resume",
                Some(by),
                format!("picked up the hand sledge that {previous} left at the inspection station"),
            );
        }
        self.start(i, Wait, plan.to, 1);
        true
    }

    /// If a station stayed occupied until closing, put the piece back where
    /// the next shift can find it. Timed bench work finishes at the bench.
    pub(super) fn pause_refit(&mut self, i: Id) {
        let Some(task) = self.get(i).workshop_task else {
            return;
        };
        if self.on_shift(i) {
            return;
        }
        let here = self.get(i).room;
        match self.thing(task.thing).and_then(|r| r.refit) {
            Some(SledgeRefit::Loose)
                if task.stage == WorkshopStage::ToPrep && here == self.s.data.people[i].job =>
            {
                if !self.put_thing(i, task.thing, task.cabinet) {
                    self.set_down(i, task.thing);
                }
            }
            Some(SledgeRefit::Prepared { .. })
                if task.stage == WorkshopStage::ToRepair
                    && self.workshop_room("reach-prep-room") == Some(here) =>
            {
                self.set_down(i, task.thing);
            }
            _ => return,
        }
        self.edit(i).workshop_task = None;
        self.edit(i).plan = None;
    }

    fn refit_news(&mut self, i: Id, thing: u32, kind: &str, peer: Option<Id>, action: String) {
        let room = self.get(i).room;
        let piece = self.thing(thing).unwrap();
        self.log(
            i,
            "sledge-refit",
            kind,
            peer,
            format!("{} {action}.", self.s.data.people[i].name),
            Payload::SledgeRefit {
                thing,
                place: piece.place,
                refit: piece.refit,
                room,
            },
            vec![],
        );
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
        if self.s.data.rooms[work].key == "bay-kelp-shed" && self.s.data.people[i].job == work {
            let knife = self
                .carried_things(i)
                .into_iter()
                .chain(
                    self.cabinets(work)
                        .into_iter()
                        .flat_map(|c| self.things_at(Place::Stored(c))),
                )
                .find(|&t| self.dull_kelp_knife(t) && !self.spoken_for(t));
            if let Some(knife) = knife {
                self.seek_workplace_repair(i, knife);
            }
            return;
        }
        if self.get(i).workshop_task.is_some()
            || self.workshop_room("reach-workshop") != Some(work)
            || self.s.data.people[i].job != work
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
        if self.refit_plan(i).is_some() {
            return;
        }
        if self.on_shift(i)
            && (40..=100).contains(&(self.shift_end(i) - self.s.clock.now))
            && let Some(&cabinet) = self.cabinets(work).first()
        {
            let loose = [Place::Stored(cabinet), Place::Room(work)]
                .into_iter()
                .flat_map(|place| self.things_at(place))
                .find(|&thing| {
                    self.thing(thing)
                        .is_some_and(|r| r.refit == Some(SledgeRefit::Loose))
                });
            if let Some(thing) = loose
                && (self.take_thing(i, thing, cabinet) || self.pick_up(i, thing))
            {
                self.edit(i).workshop_task = Some(WorkshopTask {
                    thing,
                    cabinet,
                    stage: WorkshopStage::ToPrep,
                });
                self.refit_news(
                    i,
                    thing,
                    "lift",
                    None,
                    "carried the loose-headed hand sledge to be inspected".into(),
                );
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
                let duration = if stage == WorkshopStage::Preparing
                    && self
                        .thing(task.thing)
                        .is_some_and(|r| r.refit == Some(SledgeRefit::Loose))
                {
                    // Bench prep is the last work of this shift.
                    (self.shift_end(i) - self.s.clock.now).max(30)
                } else {
                    30
                };
                self.start(i, Wait, plan.to, duration);
            }
            WorkshopStage::ToStore => {
                let item = self.thing(task.thing).unwrap().item;
                let destination = std::iter::once(task.cabinet)
                    .chain(self.cabinets(plan.to))
                    .find(|&c| {
                        // The piece's own kept slot counts as room for it.
                        self.container_room_for(c, item)
                            + usize::from(self.refit_away(c).contains(&task.thing))
                            > 0
                    });
                if destination.is_none_or(|c| !self.put_thing(i, task.thing, c)) {
                    self.set_down(i, task.thing);
                }
                let piece = self.thing(task.thing).unwrap();
                if piece.refit == Some(SledgeRefit::Fitted) {
                    let location = self.place_name(piece.place);
                    let entity = self.things.index[&task.thing];
                    self.things.world.entity_mut(entity).remove::<SledgeRefit>();
                    self.refit_news(
                        i,
                        task.thing,
                        "deliver",
                        None,
                        format!("returned the working hand sledge to {location}"),
                    );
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
        let refit = self.thing(task.thing).and_then(|r| r.refit);
        match (task.stage, refit) {
            (WorkshopStage::Preparing, Some(SledgeRefit::Loose)) => {
                let resume_at = self.s.clock.now;
                self.things
                    .world
                    .entity_mut(self.things.index[&task.thing])
                    .insert(SledgeRefit::Prepared { by: i, resume_at });
                self.set_down(i, task.thing);
                self.edit(i).workshop_task = None;
                self.refit_news(i, task.thing, "handoff", None,
                    "left the cleaned sledge head and its handle at the inspection station when the shift ended".into());
                return;
            }
            (WorkshopStage::Repairing, Some(SledgeRefit::Prepared { by, .. })) => {
                let uses = self.item_of(task.thing).unwrap().uses as i32;
                self.mend_thing(task.thing, uses);
                self.things
                    .world
                    .entity_mut(self.things.index[&task.thing])
                    .insert(SledgeRefit::Fitted);
                self.edit(i).workshop_task.as_mut().unwrap().stage = WorkshopStage::ToStore;
                self.s.stats.mended += 1;
                self.refit_news(
                    i,
                    task.thing,
                    "fit",
                    Some(by),
                    "seated the handle in the sledge head at the repair bench".into(),
                );
                return;
            }
            _ => {}
        }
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
                                > self.s.data.resources[k].daily_use + self.commission_reserve(k)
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
                self.log(
                    i,
                    "workshop",
                    "mended",
                    None,
                    format!("{action}: {left} uses left"),
                    Payload::Workshop {
                        thing: task.thing,
                        stage: WorkshopStage::Repairing,
                        peer: None,
                    },
                    vec![],
                );
                WorkshopStage::ToStore
            }
            _ => return,
        };
        self.edit(i).workshop_task.as_mut().unwrap().stage = stage;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn bay_repair_counter_uses_steel_and_returns_the_same_knife() {
        let mut sim = Sim::new(42, VILLAGE);
        let i = sim
            .s
            .data
            .people
            .iter()
            .position(|p| p.name == "Wes Cho")
            .unwrap();
        let shed = sim.s.data.people[i].job;
        let cabinet = sim.cabinets(shed)[0];
        let knife = sim
            .things_at(Place::Stored(cabinet))
            .into_iter()
            .find(|&t| sim.dull_kelp_knife(t))
            .unwrap();
        crate::tests::relocate(&mut sim, i, shed);
        sim.seek_workplace_repair(i, knife);
        let ask = sim.get(i).repair_ask.clone().unwrap();
        let j = ask.repairer;
        let forge = sim.s.data.people[j].job;
        assert_eq!(sim.s.data.rooms[forge].key, "bay-forge");
        let doorstep = sim.s.data.rooms[forge].parent;
        crate::tests::relocate(&mut sim, j, forge);
        assert!(sim.repair_errand(i).is_none());

        let other = sim
            .active_residents()
            .find(|p| p.id != j && p.job == forge && p.machine.is_none())
            .unwrap()
            .id;
        crate::tests::relocate(&mut sim, other, forge);
        sim.edit(other).act = Work;
        assert_eq!(sim.repair_errand(i), Some((Personal, doorstep, other)));

        sim.edit(j).act = Work;
        assert_eq!(sim.repair_errand(i), Some((Personal, doorstep, j)));
        crate::tests::relocate(&mut sim, i, doorstep);
        assert_eq!(sim.repair_errand(i), Some((Talk, doorstep, j)));
        sim.request_repair(i, &ask);
        assert_eq!(sim.thing(knife).unwrap().place, Place::Carried(i));
        assert!(sim.get(j).repair_job.is_none());

        let steel = sim
            .s
            .data
            .resources
            .iter()
            .position(|r| r.key == "reclaimed-steel")
            .unwrap();
        let reserve = sim.s.data.resources[steel].daily_use;
        sim.s.resources[steel].stored = reserve + 1;
        sim.s.clock.now = sim.get(i).repair_ask.as_ref().unwrap().next;
        sim.request_repair(i, &ask);
        assert_eq!(sim.thing(knife).unwrap().place, Place::Carried(j));
        assert!(sim.finish_forge_repair(j, forge));
        assert_eq!(sim.s.resources[steel].stored, reserve);
        assert!(!sim.finish_forge_repair(j, forge));
        let accepted = sim.get(i).repair_ask.clone().unwrap();
        sim.s.clock.now = accepted.next;
        sim.collect_repair(i, &accepted);
        let returned = sim.thing(knife).unwrap();
        assert_eq!(returned.place, Place::Carried(i));
        assert_eq!(returned.owner, Owner::Workplace(shed));
        assert_eq!(returned.left, sim.s.data.items[ask.item].uses as i32);
    }

    #[test]
    fn needle_cove_repairs_the_same_island_net_only_with_twine() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let fisher = sim
            .s
            .data
            .people
            .iter()
            .find(|p| p.name == "Pell Fell")
            .unwrap()
            .id;
        let boatshed = sim.s.data.people[fisher].job;
        let net = sim
            .cabinets(boatshed)
            .into_iter()
            .flat_map(|cabinet| sim.things_at(Place::Stored(cabinet)))
            .find(|&thing| {
                sim.torn_net(thing)
                    && sim
                        .item_of(thing)
                        .is_some_and(|item| item.key == ISLAND_NET)
            })
            .expect("the boatshed starts with a torn island net");
        crate::tests::relocate(&mut sim, fisher, boatshed);
        sim.seek_workplace_repair(fisher, net);
        let ask = sim.get(fisher).repair_ask.clone().unwrap();
        let mender = ask.repairer;
        let shed = sim.s.data.people[mender].job;
        assert_eq!(sim.s.data.rooms[shed].key, NET_SHED);
        let route = sim.s.data.route_for(fisher, boatshed, shed).unwrap();
        assert!(route.contains(&crate::tests::room(&sim.s.data, "kitt-ferry")));

        crate::tests::relocate(&mut sim, mender, shed);
        sim.edit(mender).act = Work;
        crate::tests::relocate(&mut sim, fisher, shed);
        let (shelf, twine) = sim.net_twine(shed).unwrap();
        sim.s.container_inventory[shelf][twine].count = 0;
        sim.request_repair(fisher, &ask);
        assert_eq!(sim.thing(net).unwrap().place, Place::Carried(fisher));
        assert_eq!(sim.tool_ability(net, ItemAbilityKind::Harvest), 0);

        sim.s.container_inventory[shelf][twine].count = 1;
        sim.s.clock.now = sim.get(fisher).repair_ask.as_ref().unwrap().next;
        sim.request_repair(fisher, &ask);
        assert_eq!(sim.thing(net).unwrap().place, Place::Carried(mender));
        assert!(sim.finish_net_repair(mender, shed));
        assert_eq!(sim.s.container_inventory[shelf][twine].count, 0);
        assert!(!sim.finish_net_repair(mender, shed));

        let accepted = sim.get(fisher).repair_ask.clone().unwrap();
        sim.s.clock.now = accepted.next;
        sim.collect_repair(fisher, &accepted);
        let returned = sim.thing(net).unwrap();
        assert_eq!(returned.owner, Owner::Workplace(boatshed));
        assert_eq!(returned.place, Place::Carried(fisher));
        assert_eq!(sim.tool_ability(net, ItemAbilityKind::Harvest), 2);
    }

    #[test]
    fn net_component_repair() {
        let mut sim = Sim::new(42, VILLAGE);
        let net = sim
            .s
            .data
            .items
            .iter()
            .position(|x| x.key == "groundfish-net")
            .unwrap();
        let work = sim.s.data.items[net].work_room.unwrap();
        let shop = sim.repair_shop(net).unwrap();
        let fisher = sim
            .s
            .data
            .people
            .iter()
            .find(|p| p.job == work && p.machine.is_none())
            .unwrap()
            .id;
        let cable = sim
            .s
            .data
            .resources
            .iter()
            .position(|r| r.key == "salvaged-cable")
            .unwrap();
        let reserve = sim.s.data.resources[cable].daily_use;
        let serial = sim.spawn_object(net, Owner::Workplace(work), Place::Carried(fisher));
        let full = sim.tool_ability(serial, ItemAbilityKind::Harvest);
        assert_eq!(sim.wear_tool(fisher, serial, 159), 21);
        assert!(sim.get(fisher).repair_ask.is_none());
        sim.wear_tool(fisher, serial, 1);
        assert!(sim.tool_ability(serial, ItemAbilityKind::Harvest) < full);
        let ask = sim.get(fisher).repair_ask.clone().unwrap();
        let j = ask.repairer;
        assert_eq!(ask.thing, serial);
        assert!(sim.s.events.iter().any(|e| e.actor == fisher
            && e.peer == Some(j)
            && e.detail.contains("torn mesh")
            && e.detail.contains("netting")));
        sim.return_tools(fisher, work);
        assert_eq!(sim.thing(serial).unwrap().place, Place::Carried(fisher));
        sim.edit(fisher).room = work;
        sim.edit(j).room = work;
        sim.edit(j).bonds.entry(fisher).or_default().trust = 40;
        // Schedule only the two participants and follow their timed steps.
        sim.s.clock.queue.clear();
        sim.request_repair(fisher, &ask);
        let finish_wait = |sim: &mut Sim, who: Id| {
            let end = sim.get(who).end;
            assert_eq!(sim.s.clock.next_batch(end), vec![who]);
            sim.finish_workshop_step(who);
        };
        finish_wait(&mut sim, fisher);
        assert_eq!(sim.get(j).repair_job.unwrap().thing, serial);

        // Drive both visits through the same inspection and repair stations.
        let visit = |sim: &mut Sim| {
            sim.edit(j).room = shop;
            sim.begin_workshop_repair(j, shop);
            for room in ["reach-prep-room", "reach-repair-room"] {
                let plan = sim.workshop_plan(j).unwrap();
                assert_eq!(sim.s.data.rooms[plan.to].key, room);
                sim.edit(j).room = plan.to;
                assert!(sim.start_workshop_step(j, &plan));
                finish_wait(sim, j);
            }
        };
        sim.s.resources[cable].stored = reserve;
        visit(&mut sim);
        assert_eq!(sim.s.resources[cable].stored, reserve);
        assert_eq!(sim.thing(serial).unwrap().left, 20);
        assert!(sim.get(j).workshop_task.is_none());
        assert!(sim.s.events.iter().any(|e| {
            e.actor == j
                && e.kind == "shortage"
                && e.detail
                    .contains("1 kg of salvaged cable above the daily reserve")
        }));
        let accepted = sim.get(fisher).repair_ask.clone().unwrap();
        sim.collect_repair(fisher, &accepted);
        assert_eq!(sim.thing(serial).unwrap().place, Place::Carried(j));

        finish_wait(&mut sim, fisher);
        sim.s.resources[cable].stored += 2;
        visit(&mut sim);
        sim.finish_workshop_step(j);
        let plan = sim.workshop_plan(j).unwrap();
        sim.edit(j).room = shop;
        assert!(sim.start_workshop_step(j, &plan));
        finish_wait(&mut sim, j);
        sim.edit(fisher).room = shop;
        sim.collect_repair(fisher, &accepted);
        assert_eq!(sim.s.resources[cable].stored, reserve + 1);
        assert_eq!(sim.s.stats.mended, 1);
        let returned = sim.thing(serial).unwrap();
        assert_eq!(returned.place, Place::Carried(fisher));
        assert_eq!(returned.owner, Owner::Workplace(work));
        assert_eq!(sim.tool_ability(serial, ItemAbilityKind::Harvest), full);
        assert!(sim.get(j).repair_job.is_none());
        assert!(sim.get(fisher).repair_ask.is_none());
    }

    #[test]
    fn worn_tool_travels_through_both_stations_and_returns_once() {
        let (mut state, mut agents) = Sim::initial_state(42, VILLAGE);
        let work = state
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-workshop")
            .unwrap();
        let prep = state
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-prep-room")
            .unwrap();
        let repair = state
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-repair-room")
            .unwrap();
        let workers: Vec<_> = state
            .data
            .people
            .iter()
            .filter(|p| p.job == work)
            .map(|p| p.id)
            .collect();
        let (i, peer) = (workers[0], workers[1]);
        for (who, end) in [(i, 1), (peer, 500)] {
            let a = &mut agents[who];
            a.room = work;
            a.target = work;
            a.act = Work;
            a.start = 0;
            a.end = end;
            a.plan = None;
            a.seat = None;
        }
        let record = state
            .things
            .iter_mut()
            .filter(|r| r.owner == Owner::Workplace(work))
            .last()
            .unwrap();
        record.left = 1;
        let serial = record.serial;
        let mut sim = Sim::restore(state, agents).unwrap();
        sim.advance(100);
        let (state, agents) = sim.snapshot();
        let mut resumed = Sim::restore(state, agents).unwrap();
        resumed.advance(250);
        resumed.check();
        let events: Vec<_> = resumed
            .s
            .events
            .iter()
            .filter(|e| {
                matches!(e.payload,
            Payload::Workshop { thing, .. } if thing == serial)
            })
            .collect();
        assert!(
            events
                .iter()
                .any(|e| e.kind == "remark" && e.peer == Some(peer))
        );
        assert!(events.iter().any(|e| e.room == prep && e.kind == "begin"));
        assert!(
            events
                .iter()
                .any(|e| e.room == repair && e.kind == "mended")
        );
        let thing = resumed.thing(serial).unwrap();
        assert!(thing.left > 1);
        assert!(matches!(thing.place, Place::Stored(_) | Place::Room(_)));
        assert_eq!(
            resumed
                .things
                .serials()
                .iter()
                .filter(|&&t| t == serial)
                .count(),
            1
        );
    }
    #[test]
    fn two_repairs_contend_for_the_single_station() {
        let (mut state, mut agents) = Sim::initial_state(42, VILLAGE);
        let work = state
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-workshop")
            .unwrap();
        let prep = state
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-prep-room")
            .unwrap();
        let repair = state
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-repair-room")
            .unwrap();
        let workers: Vec<_> = state
            .data
            .people
            .iter()
            .filter(|p| p.job == work)
            .map(|p| p.id)
            .take(2)
            .collect();
        for (index, &who) in workers.iter().enumerate() {
            let a = &mut agents[who];
            a.room = work;
            a.target = work;
            a.act = Work;
            a.start = 0;
            a.end = index as u64 + 1;
            a.plan = None;
            a.seat = None;
        }
        let serials: Vec<_> = state
            .things
            .iter_mut()
            .rev()
            .filter(|r| r.owner == Owner::Workplace(work))
            .take(2)
            .map(|r| {
                r.left = 1;
                r.serial
            })
            .collect();
        let mut sim = Sim::restore(state, agents).unwrap();
        for t in 1..=250 {
            sim.advance(t);
            assert!(sim.occupants(prep).len() + sim.inbound()[prep] <= 1);
            assert!(sim.occupants(repair).len() + sim.inbound()[repair] <= 1);
        }
        sim.check();
        for serial in serials {
            assert!(
                sim.thing(serial).unwrap().left > 1,
                "tool {serial} was not repaired"
            );
            assert!(sim.s.events.iter().any(|e| e.kind == "mended"
                && matches!(e.payload,
                Payload::Workshop { thing, .. } if thing == serial)));
        }
        assert!(
            sim.s
                .events
                .iter()
                .any(|e| e.kind == "failed" && e.detail == "full room")
        );
    }
    #[test]
    fn workplace_tool_left_on_floor_remains_available() {
        let (mut state, agents) = Sim::initial_state(42, VILLAGE);
        let work = state
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-workshop")
            .unwrap();
        let worker = state.data.people.iter().find(|p| p.job == work).unwrap().id;
        let item = state
            .data
            .items
            .iter()
            .position(|x| x.key == "basalt-drill")
            .unwrap();
        let serial = state
            .things
            .iter()
            .find(|r| r.item == Some(item) && r.owner == Owner::Workplace(work))
            .unwrap()
            .serial;
        state.things.retain(|r| {
            r.serial == serial
                || (r.owner != Owner::Workplace(work) && r.place != Place::Carried(worker))
        });
        state
            .things
            .iter_mut()
            .find(|r| r.serial == serial)
            .unwrap()
            .place = Place::Room(work);
        let sim = Sim::restore(state, agents).unwrap();
        assert_eq!(
            sim.best_tool(worker, work, ItemAbilityKind::Harvest),
            Some(serial)
        );
    }

    /// Every resident of the workshop's settlement who does not work there
    /// is given a whetstone of their own with one use left, and uses it.
    /// Each must settle at once on a named workshop worker to ask, the first
    /// of them on the worker they trust most. The island then runs until a
    /// request is agreed to, and that request is checked in the minute it
    /// was made: it names the asker, a repairer who works where the tool can
    /// be repaired, and the tool; the repairer holds that tool and a job for
    /// it; and the asker owes the repairer.
    #[test]
    pub(crate) fn broken_tool_asks_a_repairer() {
        let (state, mut agents) = Sim::initial_state(42, VILLAGE);
        let shop = state
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-workshop")
            .unwrap();
        let item = state
            .data
            .items
            .iter()
            .position(|x| x.key == "whetstone")
            .unwrap();
        let town = state.data.district(shop);
        let workers: Vec<Id> = state
            .data
            .people
            .iter()
            .filter(|p| p.job == shop && p.machine.is_none())
            .map(|p| p.id)
            .collect();
        let owners: Vec<Id> = state
            .data
            .people
            .iter()
            .filter(|p| p.job != shop && p.machine.is_none())
            .filter(|p| state.data.district(p.home) == town)
            .map(|p| p.id)
            .collect();
        assert!(workers.len() >= 2 && owners.len() >= 4);
        // Nobody starts out owing, quarrelling or feuding across the bench.
        let settle = |b: &mut Bond| {
            b.owed = 0;
            b.favor_event = None;
            b.revisit = None;
            b.rift = None;
            b.feud = None;
        };
        for &i in &owners {
            for &j in &workers {
                if let Some(b) = agents[i].bonds.get_mut(&j) {
                    settle(b);
                }
                if let Some(b) = agents[j].bonds.get_mut(&i) {
                    settle(b);
                }
            }
        }
        // The first owner trusts one worker far more than the others.
        let (first, favourite) = (owners[0], workers[1]);
        for &j in &workers {
            if let Some(b) = agents[first].bonds.get_mut(&j) {
                b.trust = -5;
            }
        }
        let bond = agents[first].bonds.entry(favourite).or_default();
        bond.trust = 40;

        let mut sim = Sim::restore(state, agents).unwrap();
        assert_eq!(sim.repair_shop(item), Some(shop));
        let mut tools = BTreeMap::new();
        for &i in &owners {
            let tool = sim.spawn_object(item, Owner::Person(i), Place::Carried(i));
            sim.things
                .set::<crate::things::Durability>(tool, |d| d.0 = 1);
            assert_eq!(sim.wear_tool(i, tool, 1), 0);
            tools.insert(i, tool);
        }
        // The broken tool is kept, and its owner means to ask a named worker.
        for &i in &owners {
            let ask = sim.get(i).repair_ask.clone().unwrap();
            assert_eq!(ask.thing, tools[&i]);
            assert!(workers.contains(&ask.repairer));
            assert_eq!(sim.thing(ask.thing).unwrap().left, 0);
        }
        let chosen = sim.get(first).repair_ask.as_ref().unwrap().repairer;
        assert_eq!(chosen, favourite);

        // Five working days, read batch by batch so that each request is
        // checked in the minute it was made.
        let end = 5 * 1440;
        let mut seen = sim.s.stats.events;
        let mut granted = 0;
        while sim.s.clock.now < end && granted == 0 {
            let next = sim.s.clock.queue.first().unwrap().0;
            sim.advance(next.min(end));
            let events = &sim.s.events;
            let fresh: Vec<Event> = events.iter().filter(|e| e.id > seen).cloned().collect();
            seen = sim.s.stats.events;
            for e in &fresh {
                if e.system != "workshop" || e.kind != "request" {
                    continue;
                }
                let (asker, repairer) = (e.actor, e.peer.unwrap());
                let thing = tools[&asker];
                // The request names the asker, the repairer and the tool.
                assert!(matches!(e.payload,
                    Payload::RepairAsk { asker: a, repairer: r, thing: t, stage, .. }
                        if (a, r, t, stage) == (asker, repairer, thing, RepairStage::Accepted)));
                // The repairer works where that tool can be repaired.
                assert_eq!(sim.s.data.people[repairer].job, shop);
                // The agreed request queued the repair of that very tool,
                // which is now in the repairer's hands.
                let job = sim.get(repairer).repair_job.expect("a job is queued");
                assert_eq!(job.thing, thing);
                assert_eq!((job.asker, job.request), (asker, e.id));
                let place = sim.thing(thing).unwrap().place;
                assert_eq!(place, Place::Carried(repairer));
                let ask = sim.get(asker).repair_ask.clone().unwrap();
                assert_eq!(ask.accepted, Some((e.id, e.time)));
                // The favour is told as an accepted request for help, and
                // the asker owes the repairer for it, unless the repairer
                // owed the asker and this was that favour returned.
                let favour = fresh.iter().find(|x| x.id == e.id + 1).unwrap();
                let Payload::Exchange { aid: Some(aid), .. } = &favour.payload else {
                    panic!("the favour is not told as help: {favour:?}");
                };
                assert_eq!((aid.helper, aid.recipient), (repairer, asker));
                let owed = |x: Id, y: Id| sim.get(x).bonds.get(&y).map_or(0, |b| b.owed);
                if aid.repayment {
                    assert_eq!(owed(repairer, asker), 0);
                } else {
                    assert_eq!(owed(asker, repairer), 1, "owed rose from nothing");
                    granted += 1;
                }
            }
        }
        assert!(granted > 0, "no request was agreed to in five days");
        sim.check();
        // The promised job and the broken tool in the repairer's hands
        // survive a save, and the days after leave the world sound.
        let (state, agents) = sim.snapshot();
        let mut sim = Sim::restore(state, agents).unwrap();
        for day in 6..=8 {
            sim.advance(day * 1440);
            sim.check();
        }
        let mended = tools
            .values()
            .filter(|&&t| sim.thing(t).is_some_and(|r| r.left > 0))
            .count();
        eprintln!("{mended} of {} broken tools mended", tools.len());
    }
}
