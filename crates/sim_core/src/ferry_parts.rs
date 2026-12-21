//! The Lantern Bay service can hold departures while its crew repairs the launch.
use super::*;

pub const SERVICE: &str = "bay-ferry";
pub const SPARES: &str = "bay-launch-spares";
pub const KIND: &str = "passenger-ferry";
const DIAGNOSIS: Minute = 12;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Launch {
    pub serial: Option<u32>,
    pub berth: Id,
    pub wear: Vec<u32>,
    pub fault: Option<usize>,
    pub phase: Phase,
    pub last_install: Option<(Id, usize, Minute)>,
    last_return: Option<Minute>,
    incident: Option<u64>,
    service_news: Vec<Event>,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub enum Phase {
    #[default]
    Idle,
    Diagnosing(Id),
    WaitingForPart,
    Installing {
        crew: Id,
        spare: u32,
        due: Minute,
    },
}

impl Launch {
    pub(super) fn opening(serial: u32, berth: Id, count: usize) -> Self {
        Self {
            serial: Some(serial),
            berth,
            wear: vec![0; count],
            ..Self::default()
        }
    }

    pub fn service_news(&self) -> &[Event] {
        &self.service_news
    }

    pub fn stopped(&self) -> bool {
        self.fault.is_some()
    }
}

impl Sim {
    pub(super) fn ferry_out_of_service(&self, ferry: Id) -> bool {
        self.s.ferry_launch.stopped() && ferry == self.s.ferry_launch.berth
    }

    pub(super) fn launch_blocks_route(&self, here: Id, path: &[Id]) -> bool {
        std::iter::once(here)
            .chain(path.iter().copied())
            .zip(path.iter().copied())
            .any(|(from, to)| {
                self.s
                    .data
                    .ferry_between(from, to)
                    .is_some_and(|ferry| self.ferry_out_of_service(ferry))
            })
    }

    pub(super) fn ferry_blocks_route(&self, here: Id, path: &[Id]) -> bool {
        self.gangway_blocks_route(here, path) || self.launch_blocks_route(here, path)
    }

    pub(super) fn ferry_sailed(&mut self, i: Id, ferry: Id, to: Id, start: Minute) {
        let launch = &mut self.s.ferry_launch;
        let Some(serial) = launch.serial else { return };
        // Inspect at the home berth once the last crossing is clear.
        if ferry != launch.berth
            || to != ferry
            || self.ferry_reserved[ferry] != 0
            || launch.stopped()
            || launch.last_return == Some(start)
        {
            return;
        }
        launch.last_return = Some(start);
        let vessel = self.things.record(serial).unwrap();
        let faults = &self.s.data.thing_kinds[vessel.kind].faults;
        let now = self.s.clock.now;
        let mut failed = None;
        for (k, (wear, fault)) in launch.wear.iter_mut().zip(faults).enumerate() {
            *wear = wear.saturating_add(1);
            let chance = u64::from(fault.per_thousand * (1 + (*wear / 100).min(3)));
            if failed.is_none()
                && draw(self.s.seed, serial as usize, now * 8 + k as u64) % 1000 < chance
            {
                failed = Some(k);
            }
        }
        if let Some(k) = failed {
            self.open_ferry_fault(i, k);
        }
    }

    pub(super) fn ferry_replacement_due(&self, recipe: &str) -> bool {
        let launch = &self.s.ferry_launch;
        let (Some(vessel), Some(fault)) = (launch.serial, launch.fault) else {
            return false;
        };
        matches!(launch.phase, Phase::WaitingForPart)
            && recipe.strip_prefix("ferry-spare-")
                == Some(self.kind_of(vessel).faults[fault].key.as_str())
    }

    fn open_ferry_fault(&mut self, i: Id, k: usize) {
        self.s.ferry_launch.fault = Some(k);
        let serial = self.s.ferry_launch.serial.unwrap();
        let now = self.s.clock.now;
        self.things
            .set::<things::Defects>(serial, |defects| defects.0.push((k, now)));
        self.s.stats.faults += 1;
        let event = self.ferry_news(i, "out of service", None,
            "The Lantern Bay ferry tied up at its home berth. Departures are suspended while the crew checks the launch.".into());
        self.s.ferry_launch.incident = Some(event);
    }

    fn ferry_news(&mut self, i: Id, kind: &str, part: Option<u32>, detail: String) -> u64 {
        let id = self.log(
            i,
            "ferry",
            kind,
            None,
            detail,
            Payload::FerryService {
                ferry: self.s.ferry_launch.berth,
                part,
            },
            self.s.ferry_launch.incident.into_iter().collect(),
        );
        if matches!(
            kind,
            "out of service" | "waiting for part" | "installing" | "restored"
        ) && let Some(event) = self.s.events.back().filter(|event| event.id == id).cloned()
        {
            let news = &mut self.s.ferry_launch.service_news;
            if kind == "out of service" {
                news.clear();
            }
            news.retain(|previous| previous.kind != kind);
            news.push(event);
        }
        id
    }

    pub(super) fn continue_ferry_repair(&mut self, i: Id) -> bool {
        let launch = &self.s.ferry_launch;
        let (Some(serial), Some(k)) = (launch.serial, launch.fault) else {
            return false;
        };
        let berth = launch.berth;
        let a = self.get(i);
        let person = &self.s.data.people[i];
        if a.room != berth
            || a.end != self.s.clock.now
            || person.job != berth
            || person.machine.is_some()
            || !matches!(a.act, Work | Wait | Travel)
            || a.workshop_task.is_some()
        {
            return false;
        }
        let crew_name = person.name.clone();
        let fault = &self.kind_of(serial).faults[k];
        let name = fault.name.to_lowercase();
        let duration = Minute::from(fault.repair_minutes);
        let item = self.s.data.item_id(&format!("ferry-spare-{}", fault.key));
        let locker = self.s.data.containers.iter().position(|c| c.key == SPARES);
        match launch.phase {
            Phase::Idle => {
                self.s.ferry_launch.phase = Phase::Diagnosing(i);
                self.start(i, Wait, berth, DIAGNOSIS);
                true
            }
            Phase::Diagnosing(crew) if crew == i => {
                self.s.ferry_launch.phase = Phase::WaitingForPart;
                self.ferry_news(i, "waiting for part", None, format!(
                    "{crew_name} found a failed {name} and requested a replacement from the Ferry spare-parts locker."
                ));
                self.continue_ferry_repair(i)
            }
            Phase::WaitingForPart => {
                let (Some(locker), Some(item)) = (locker, item) else {
                    return false;
                };
                let Some(spare) = self.parts_in(locker, item).first().copied() else {
                    return false;
                };
                self.return_tools(i, berth);
                if !self.take_thing(i, spare, locker) {
                    return false;
                }
                self.s.ferry_launch.phase = Phase::Installing {
                    crew: i,
                    spare,
                    due: self.s.clock.now + duration,
                };
                self.ferry_news(i, "installing", Some(spare), format!(
                    "{crew_name} took the replacement {name} from the Ferry spare-parts locker and started fitting it."
                ));
                self.start(i, Wait, berth, duration);
                true
            }
            Phase::Installing { crew, spare, due } if crew == i => {
                if self.s.clock.now < due {
                    self.start(i, Wait, berth, due - self.s.clock.now);
                    return true;
                }
                if !self
                    .thing(spare)
                    .is_some_and(|part| part.place == Place::Carried(i) && part.item == item)
                {
                    self.s.ferry_launch.phase = Phase::WaitingForPart;
                    return false;
                }
                self.things.remove(spare);
                self.things
                    .set::<things::Defects>(serial, |defects| defects.0.retain(|d| d.0 != k));
                let launch = &mut self.s.ferry_launch;
                launch.wear[k] = 0;
                launch.fault = None;
                launch.phase = Phase::Idle;
                launch.last_install = Some((i, k, self.s.clock.now));
                self.ferry_news(i, "restored", Some(spare), format!(
                    "{crew_name} installed the replacement {name}. The launch is ready to sail again."
                ));
                self.s.ferry_launch.incident = None;
                false
            }
            _ => false,
        }
    }

    pub(super) fn note_ferry_turned_back(&mut self, i: Id) {
        let who = &self.s.data.people[i].name;
        self.ferry_news(
            i,
            "turned back",
            None,
            format!("{who} could not board because the ferry was tied up for repair."),
        );
    }

    pub(super) fn note_ferry_detour(&mut self, i: Id, skipped: Id, chosen: Id) {
        let d = &self.s.data;
        self.ferry_news(
            i,
            "changed plans",
            None,
            format!(
                "{} chose {} instead of {} while the ferry was tied up.",
                d.people[i].name, d.rooms[chosen].name, d.rooms[skipped].name
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::availability::{Availability, ServiceReason};

    #[test]
    fn ferry_fault_holds_departures_until_the_carried_spare_is_installed() {
        let control = Sim::movement_crowd_scene(true, false);
        let berth = control.s.ferry_launch.berth;
        let approach = control.s.data.rooms[berth].parent;
        let rider = *control.s.assigned.keys().next().unwrap();
        let crew = control
            .s
            .data
            .active_residents()
            .find(|p| {
                p.job == berth && p.machine.is_none() && !control.s.assigned.contains_key(&p.id)
            })
            .unwrap()
            .id;
        let (state, mut agents) = control.snapshot();
        agents[crew].room = berth;
        agents[crew].target = berth;
        agents[crew].act = Wait;
        agents[crew].end = state.clock.now + 1;
        // Calm weather is shared by both arms. Exercise the service gate and
        // the real crew/stock path independently of the rare wear roll.
        let mut control = Sim::restore(state.clone(), agents.clone()).unwrap();
        let mut faulted = Sim::restore(state, agents).unwrap();
        faulted.open_ferry_fault(crew, 0);
        assert_eq!(
            faulted.ferry_leg_availability(approach, berth, berth, 0),
            Availability::Unavailable(ServiceReason::FerryOutOfService)
        );
        control.advance(601);
        assert_eq!(control.get(rider).act, Travel);
        let arrival = control.get(rider).end;
        control.advance(arrival);
        assert_eq!(control.get(rider).room, berth);

        faulted.advance(601);
        assert_eq!(faulted.ferry_reserved[berth], 0);
        assert!(matches!(faulted.s.ferry_launch.phase, Phase::Diagnosing(who) if who == crew));
        faulted.advance(601 + DIAGNOSIS);
        let Phase::Installing {
            crew: fitter,
            spare,
            ..
        } = faulted.s.ferry_launch.phase
        else {
            panic!("crew should collect the spare");
        };
        assert_eq!(faulted.thing(spare).unwrap().place, Place::Carried(fitter));
        let due = faulted.get(fitter).end;
        let (state, agents) = faulted.snapshot();
        let mut restored = Sim::restore(state, agents).unwrap();
        restored.advance(due - 1);
        assert!(restored.s.ferry_launch.stopped());
        restored.advance(due);
        assert!(!restored.s.ferry_launch.stopped());
        assert!(restored.thing(spare).is_none());
        assert_eq!(restored.s.ferry_launch.last_install, Some((fitter, 0, due)));
        assert!(matches!(
            restored.ferry_leg_availability(approach, berth, berth, 0),
            Availability::Available
        ));
    }
}
