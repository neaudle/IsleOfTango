//! A workplace tool moves through inspection and repair on the ordinary clock.
use super::*;

impl Sim {
    fn workshop_room(&self, key: &str) -> Option<Id> {
        self.s.data.rooms.iter().position(|r| r.key == key)
    }

    /// Every use of a tool is a use of each of its parts. A part that reaches
    /// zero fails there and then, in the hands of whoever was using it.
    pub(super) fn wear_parts(&mut self, who: Id, serial: u32, uses: i32) {
        let lives: Vec<i32> = match self.item_of(serial) {
            Some(item) if !item.components.is_empty() => {
                item.components.iter().map(|c| c.life as i32).collect()
            }
            _ => return,
        };
        let Some(r) = self.things.record(serial) else {
            return;
        };
        let mut parts = r.parts;
        if parts.len() != lives.len() {
            parts = lives;
        }
        let mut failed = vec![];
        for (k, left) in parts.iter_mut().enumerate() {
            if *left > 0 {
                *left = (*left - uses).max(0);
                if *left == 0 {
                    failed.push(k);
                }
            }
        }
        self.things
            .set::<crate::things::Parts>(serial, |p| p.0 = parts);
        for k in failed {
            self.part_failed(who, serial, k);
        }
    }

    fn part_lost(&self, item: Id, part: usize) -> [usize; 2] {
        let item = &self.s.data.items[item];
        [
            item.part_ability(part, ItemAbilityKind::Harvest),
            item.part_ability(part, ItemAbilityKind::Carry),
        ]
    }

    /// The part gave out mid-shift. The event says whose shift, which part,
    /// how it went, what each later shift now loses and what the crew is left
    /// to work with; the worker then walks it to the bench if they can.
    fn part_failed(&mut self, who: Id, serial: u32, part: usize) {
        let Some(item) = self.thing_item(serial) else {
            return;
        };
        let c = self.s.data.items[item].components[part].clone();
        let lost = self.part_lost(item, part);
        let name = self.things.name(serial);
        let room = self.get(who).room;
        let going = self.carry_to_bench(who, serial);
        let kind = if lost[0] > 0 {
            ItemAbilityKind::Harvest
        } else {
            ItemAbilityKind::Carry
        };
        let fallback = match self.best_tool(who, room, kind) {
            Some(t) if t == serial => "what is left of it still works".to_string(),
            Some(t) if self.things.name(t) == name => format!("the crew falls back on the other {name}"),
            Some(t) => format!("the crew falls back on {}", self.things.name(t)),
            None => "there is nothing else to do the job with".to_string(),
        };
        let cost = match lost {
            [0, 0] => "no lost output".to_string(),
            [h, 0] => format!("{h} kg off every harvest"),
            [0, kg] => format!("{kg} kg off every load"),
            [h, kg] => format!("{h} kg off every harvest and {kg} kg off every load"),
        };
        let worker = self.s.data.people[who].name.clone();
        let trip = match going {
            Ok(()) => format!("{worker} left the shift to carry it to the workshop bench"),
            Err(why) => format!("it stays broken for now: {why}"),
        };
        self.log(
            who,
            "workshop",
            "part_failed",
            None,
            format!(
                "the {} of {name} gave out in {worker}'s hands ({} after {} uses), costing {cost}; {fallback}; {trip}",
                c.name, c.fault, c.life
            ),
            Payload::Part {
                thing: serial,
                item,
                part,
                act: PartAct::Failed,
                lost,
            },
            vec![],
        );
    }

    /// Start the walk to the bench with a workplace tool. The error is the
    /// plain reason it stays where it is.
    fn carry_to_bench(&mut self, i: Id, thing: u32) -> Result<(), &'static str> {
        let job = self.s.data.people[i].job;
        let (Some(prep), Some(_), Some(r)) = (
            self.workshop_room("reach-prep-room"),
            self.workshop_room("reach-repair-room"),
            self.thing(thing),
        ) else {
            return Err("there is no bench to take it to");
        };
        let Owner::Workplace(home) = r.owner else {
            return Err("it is not a workplace's to send for repair");
        };
        if self.get(i).workshop_task.is_some() {
            return Err("their hands are already full of another repair");
        }
        if r.loan.is_some() || self.spoken_for(thing) {
            return Err("it is promised to someone else");
        }
        if self.s.data.route_for(i, self.get(i).room, prep).is_none() {
            return Err("there is no way from here to the bench");
        }
        let cabinet = match r.place {
            Place::Stored(c) => c,
            Place::Carried(w) if w == i => {
                match self.cabinets(home).into_iter().chain(self.cabinets(job)).next() {
                    Some(c) => c,
                    None => return Err("it has no hook to come home to"),
                }
            }
            // Left on the floor of the room the resident stands in.
            Place::Room(room) if room == self.get(i).room && self.can_hold(i, thing) => {
                match self.cabinets(home).into_iter().chain(self.cabinets(job)).next() {
                    Some(c) => c,
                    None => return Err("it has no hook to come home to"),
                }
            }
            _ => return Err("it is out of reach"),
        };
        if self.s.data.containers[cabinet]
            .room
            .is_none_or(|room| !self.s.data.can_enter(i, room))
        {
            return Err("they could not bring it back to its hook");
        }
        if r.place == Place::Stored(cabinet) && !self.take_thing(i, thing, cabinet) {
            return Err("they could not get it off its hook");
        }
        if matches!(r.place, Place::Room(_)) {
            self.set_place(thing, Place::Carried(i));
            self.handle(thing, i);
        }
        self.edit(i).workshop_task = Some(WorkshopTask {
            thing,
            cabinet,
            stage: WorkshopStage::ToPrep,
        });
        Ok(())
    }

    fn failed_parts(&self, thing: u32) -> Vec<usize> {
        self.thing(thing).map_or(vec![], |r| {
            r.parts
                .iter()
                .enumerate()
                .filter(|&(_, &left)| left <= 0)
                .map(|(k, _)| k)
                .collect()
        })
    }

    /// A broken tool left hanging at the end of a shift goes to the bench with
    /// whoever of its own crew just finished.
    fn collect_broken(&mut self, i: Id, work: Id) {
        if self.s.data.people[i].job != work || self.get(i).workshop_task.is_some() {
            return;
        }
        let mut near = self.carried_things(i);
        if self.get(i).room == work {
            near.extend(self.things_at(Place::Room(work)));
            for c in self.cabinets(work) {
                near.extend(self.things_at(Place::Stored(c)));
            }
        }
        let broken = near
            .into_iter()
            .find(|&t| !self.failed_parts(t).is_empty());
        if let Some(t) = broken
            && self.carry_to_bench(i, t).is_ok()
        {
            let note = format!(
                "{} took the broken {} off its hook to carry it to the workshop bench",
                self.s.data.people[i].name,
                self.things.name(t)
            );
            self.log(
                i,
                "workshop",
                "to_bench",
                None,
                note,
                Payload::Workshop {
                    thing: t,
                    stage: WorkshopStage::ToPrep,
                    peer: None,
                },
                vec![],
            );
        }
    }

    /// Mend one failed part at the bench. A proper repair takes its material
    /// out of the island's stores; without it the part is only lashed up.
    fn mend_part(&mut self, i: Id, thing: u32, part: usize) {
        let Some(item) = self.thing_item(thing) else {
            return;
        };
        let c = self.s.data.items[item].components[part].clone();
        let name = self.things.name(thing);
        let worker = self.s.data.people[i].name.clone();
        let source = c.mend.as_ref().and_then(|m| {
            self.s
                .data
                .resources
                .iter()
                .position(|r| r.key == m.resource)
                .map(|j| (j, m.kg))
        });
        let (life, act, detail) = match source {
            Some((j, kg)) if self.s.resources[j].stored >= kg => {
                self.s.resources[j].stored -= kg;
                (
                    c.life as i32,
                    PartAct::Mended { kg },
                    format!(
                        "{worker} spent a bench shift mending the {} of {name} with {kg} kg of {} from the stores: good for {} more uses",
                        c.name, self.s.data.resources[j].name, c.life
                    ),
                )
            }
            Some((j, kg)) => {
                let life = (c.life as i32 / 2).max(1);
                (
                    life,
                    PartAct::Bodged,
                    format!(
                        "{worker} found the stores short of {} ({kg} kg needed) and lashed the {} of {name} together: {life} uses before it goes again",
                        self.s.data.resources[j].name, c.name
                    ),
                )
            }
            None => (
                c.life as i32,
                PartAct::Mended { kg: 0 },
                format!(
                    "{worker} spent a bench shift mending the {} of {name}: good for {} more uses",
                    c.name, c.life
                ),
            ),
        };
        self.things.set::<crate::things::Parts>(thing, |p| {
            if let Some(left) = p.0.get_mut(part) {
                *left = life;
            }
        });
        let lost = self.part_lost(item, part);
        self.log(
            i,
            "workshop",
            "part_mended",
            None,
            detail,
            Payload::Part {
                thing,
                item,
                part,
                act,
                lost,
            },
            vec![],
        );
    }

    pub(super) fn begin_workshop_repair(&mut self, i: Id, work: Id) {
        self.collect_broken(i, work);
        if self.get(i).workshop_task.is_some()
            || self.workshop_room("reach-workshop") != Some(work)
            || self.s.data.people[i].job != work
            || self.workshop_room("reach-prep-room").is_none()
            || self.workshop_room("reach-repair-room").is_none()
        {
            return;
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
        // The mended tool goes home to the room whose cabinet it came from.
        let to = match task.stage {
            WorkshopStage::ToPrep | WorkshopStage::Preparing => {
                self.workshop_room("reach-prep-room")?
            }
            WorkshopStage::ToRepair | WorkshopStage::Repairing => {
                self.workshop_room("reach-repair-room")?
            }
            WorkshopStage::ToStore => self.s.data.containers.get(task.cabinet)?.room?,
        };
        Some(Plan {
            packed: None,
            act: Personal,
            to,
            peer: None,
            score: 0,
            errand: None,
            chore: None,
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
                // Refitting a failed part is most of a bench shift; an
                // inspection or a touch-up is half an hour.
                let long = stage == WorkshopStage::Repairing
                    && !self.failed_parts(task.thing).is_empty();
                self.start(i, Wait, plan.to, if long { 120 } else { 30 });
            }
            WorkshopStage::ToStore => {
                let destination = std::iter::once(task.cabinet)
                    .chain(self.cabinets(plan.to))
                    .find(|&c| self.container_has_room(c));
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
                let failed = self.failed_parts(task.thing);
                if !failed.is_empty() {
                    for k in failed {
                        self.mend_part(i, task.thing, k);
                    }
                    self.s.stats.mended += 1;
                    self.edit(i).workshop_task.as_mut().unwrap().stage = WorkshopStage::ToStore;
                    return;
                }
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
                    format!(
                        "{} repaired {}: {left} uses left",
                        self.s.data.people[i].name,
                        self.things.name(task.thing)
                    ),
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
mod tests {
    use super::*;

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
}
