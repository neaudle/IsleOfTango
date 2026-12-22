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

impl Content {
    pub(super) fn connect_ferry_bypass(
        &mut self,
        seed: u64,
        roads: &geography::network::RoadNetwork,
    ) {
        let Some((berth_id, berth)) = self
            .rooms
            .iter()
            .enumerate()
            .find(|(_, room)| room.key == SERVICE)
        else {
            return;
        };
        let (a, b) = (self.district(berth.parent), self.district(berth_id));
        let Some((_, _, road)) = roads.path(&self.town_sites()[a].name, &self.town_sites()[b].name)
        else {
            return;
        };
        let ground = geography::ground::Ground::new(seed, self);
        // A regional road end can be snapped away from a town. Use only
        // approaches that can actually be walked from a local public room.
        let approach = |town: Id, end: Waypoint| {
            let local_paths = self.rooms.iter().enumerate().filter_map(|(i, room)| {
                (self.district(i) == town && room.outdoor && matches!(room.portal, Portal::Path))
                    .then_some(i)
            });
            [self.center(town), self.index.towns[town].trail]
                .into_iter()
                .chain(local_paths)
                .find_map(|room| {
                    let start = self.anchor(room);
                    let span = (end[0] - start[0]).hypot(end[1] - start[1]);
                    if span > 2400. || self.rooms[room].rule() != Entry::Public {
                        return None;
                    }
                    let steps = (span / 5.).ceil().max(1.) as usize;
                    let mut points = vec![start];
                    for k in 1..steps {
                        let t = k as f64 / steps as f64;
                        let x = start[0] + t * (end[0] - start[0]);
                        let y = start[1] + t * (end[1] - start[1]);
                        let z = ground.height(x, y);
                        if z < 0. {
                            return None;
                        }
                        points.push([x, y, z]);
                    }
                    Some((room, points))
                })
        };
        let Some((from, mut points)) = approach(a, road[0]) else {
            return;
        };
        let Some((to, other)) = approach(b, *road.last().unwrap()) else {
            return;
        };
        points.extend(road);
        points.extend(other.into_iter().rev());
        points.dedup();
        let forward = Leg::new(points.clone());
        points.reverse();
        self.index.ferry_bypass = Some((from, to, forward, Leg::new(points)));
    }

    pub(super) fn ferry_bypass_leg(&self, from: Id, to: Id) -> Option<&Leg> {
        let (a, b, forward, back) = self.index.ferry_bypass.as_ref()?;
        match (from, to) {
            pair if pair == (*a, *b) => Some(forward),
            pair if pair == (*b, *a) => Some(back),
            _ => None,
        }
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

    pub(super) fn route_during_ferry_outage(
        &self,
        i: Id,
        from: Id,
        to: Id,
        act: Option<Act>,
        path: Vec<Id>,
    ) -> Vec<Id> {
        let d = &self.s.data;
        let Some((a, b, _, _)) = &d.index.ferry_bypass else {
            return path;
        };
        if !matches!(act, Some(Work | Sleep))
            || self.load_reason(i, act).is_some()
            || !self.ferry_blocks_route(from, &path)
        {
            return path;
        }
        let (a, b) = if d.district(from) == d.district(*a) {
            (*a, *b)
        } else {
            (*b, *a)
        };
        let held = self.get(i).storm_lodging.map(|bed| bed.room);
        if d.district(a) != d.district(from) || d.district(b) != d.district(to) {
            return path;
        }
        let (Ok(mut bypass), Ok(tail)) = (
            d.lodging_route(i, from, a, held, None),
            d.lodging_route(i, b, to, None, held.filter(|_| act == Some(Sleep))),
        ) else {
            return path;
        };
        bypass.push(b);
        bypass.extend(tail);
        if self.check_steps(i, from, &bypass).is_err() {
            return path;
        }

        let mut minutes = 0;
        for (here, next) in std::iter::once(from)
            .chain(bypass.iter().copied())
            .zip(bypass.iter().copied())
        {
            if d.ferry_between(here, next).is_some()
                || self.travel_mode(i, here, next) != Mode::Foot
                || self.closure_on(i, here, next).is_some()
            {
                return path;
            }
            minutes += self.paced_minutes(
                i,
                self.hop_minutes(
                    i,
                    here,
                    crate::walk::Hop {
                        to: next,
                        crossing: None,
                    },
                ),
            );
        }
        // A shift that would end before arrival is no reason to set out.
        // Give tired or hungry residents the chance to meet those needs locally.
        let resident = self.get(i);
        let (open, length) = self.workday(i);
        let elapsed = (self.s.clock.now % 1440 + 1440 - open % 1440) % 1440;
        let has_time =
            act != Some(Work) || (self.on_shift(i) && minutes < length.saturating_sub(elapsed));
        if !has_time || resident.hunger + minutes as i32 >= 420 || resident.fatigue >= 1100 {
            return path;
        }
        bypass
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
            "out of service"
                | "waiting for part"
                | "installing"
                | "restored"
                | "went around"
                | "changed plans"
                | "turned back"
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

    pub(super) fn note_ferry_bypass(&mut self, i: Id, to: Id, minutes: Minute) {
        let d = &self.s.data;
        let reason = if self.s.ferry_launch.stopped() {
            "the launch is tied up for repair"
        } else {
            "the gangway is broken"
        };
        self.ferry_news(
            i,
            "went around",
            None,
            format!(
                "{} set out by the inland road for {} because {reason}. The road leg will take {minutes} minutes.",
                d.people[i].name, d.rooms[to].name
            ),
        );
    }

    pub(super) fn note_ferry_turned_back(&mut self, i: Id, to: Id) {
        let who = &self.s.data.people[i].name;
        let destination = &self.s.data.rooms[to].name;
        self.ferry_news(
            i,
            "turned back",
            None,
            format!(
                "{who} missed the ferry to {destination} while the launch was tied up for repair."
            ),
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
    fn ferry_fault_sends_a_resident_home_by_road() {
        let control = Sim::new(42, VILLAGE);
        let (from, to, _, _) = control
            .s
            .data
            .index
            .ferry_bypass
            .as_ref()
            .expect("a dry road");
        let (from, to) = (*from, *to);
        let d = &control.s.data;
        let resident = d
            .active_residents()
            .find(|p| p.machine.is_none() && d.district(p.home) == d.district(to))
            .unwrap();
        let i = resident.id;
        let home = control.home_sleep_room(i);
        let (state, mut agents) = control.snapshot();
        agents[i].room = from;
        agents[i].target = from;
        agents[i].hunger = 0;
        agents[i].fatigue = 0;
        let mut faulted = Sim::restore(state, agents).unwrap();
        let normal = faulted.access(i, from, home, Some(Sleep)).unwrap();
        faulted.open_ferry_fault(i, 0);
        assert!(faulted.launch_blocks_route(from, &normal.path));
        let route = faulted.access(i, from, home, Some(Sleep)).unwrap();
        assert_eq!(route.next_room(), Some(to));
        assert_eq!(route.path.last(), Some(&home));
        assert!(!faulted.ferry_blocks_route(from, &route.path));
        assert_eq!(
            faulted
                .resident_route(i, from, home, Some(Personal))
                .unwrap(),
            normal.path
        );
        let island = crate::tests::room(&faulted.s.data, "kitt-ferry");
        let island_route = faulted
            .resident_route(i, from, island, Some(Sleep))
            .unwrap();
        assert!(faulted.launch_blocks_route(from, &island_route));

        faulted.run_plan(
            i,
            Plan {
                act: Sleep,
                to: home,
                peer: None,
                score: 0,
                visit: None,
                packed: None,
                errand: None,
                chore: None,
                why: None,
            },
        );
        assert_eq!((faulted.get(i).act, faulted.get(i).target), (Travel, to));
        let arrival = faulted.get(i).end;
        let (state, agents) = faulted.snapshot();
        let mut replay = Sim::restore(state, agents).unwrap();
        replay.advance(arrival);
        assert_eq!(replay.get(i).room, to);
    }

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
