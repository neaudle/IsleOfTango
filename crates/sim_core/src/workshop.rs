//! A workplace tool moves through inspection and repair on the ordinary clock.
use super::*;

impl Sim {
    fn workshop_room(&self, key: &str) -> Option<Id> {
        self.s.data.rooms.iter().position(|r| r.key == key)
    }

    pub(super) fn begin_workshop_repair(&mut self, i: Id, work: Id) {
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
