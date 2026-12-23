//! Reach's fitted home docks share the generator, with their auxiliary
//! circuits shed before building loads. Charge is counted in battery units.

use super::*;

pub const CAPACITY: u64 = 1440;
pub const RESERVE: u64 = 240;
const RETURN_CHARGE: u64 = 480;
const READY_CHARGE: u64 = 1200;
const CHARGE_RATE: u64 = 12;
const TRAVEL_DRAW: u64 = 4;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Battery {
    pub charge: u64,
    pub returning: bool,
}

impl Default for Battery {
    fn default() -> Self {
        Self {
            charge: CAPACITY,
            returning: false,
        }
    }
}

impl Battery {
    pub(crate) fn is_full(&self) -> bool {
        self.charge == CAPACITY && !self.returning
    }
}

pub fn feeder(home: &str) -> Option<&'static str> {
    match home {
        "reach-perch" | "reach-apron" => Some(power::CAFE),
        "reach-dock" | "reach-vault" => Some(power::WORKSHOP),
        _ => None,
    }
}

pub fn draw(act: Act, returning: bool) -> u64 {
    match act {
        Travel if returning => 2,
        Travel => TRAVEL_DRAW,
        Work | Assist | MendBoat => 5,
        Service | Sleep | Rest | Wait | Wake => 0,
        _ => 1,
    }
}

pub fn docked(agent: &Agent, home: Id) -> bool {
    agent.room == home && agent.act == Service
}

pub fn charging(agent: &Agent, home: Id, key: &str, grid: &power::Grid) -> bool {
    docked(agent, home)
        && agent.icon_battery.charge < READY_CHARGE
        && feeder(key).is_some_and(|key| grid.dock_powered(key))
}

impl Sim {
    fn icon_call_cost(&self, i: Id, doorstep: Id, walk: Minute) -> Option<u64> {
        let home = self.s.data.people[i].home;
        let back = self.walk_estimate(i, doorstep, home)?;
        Some(RESERVE + (walk + back) * TRAVEL_DRAW + 10)
    }

    pub(crate) fn icon_can_call(&self, i: Id, doorstep: Id, walk: Minute) -> bool {
        let p = &self.s.data.people[i];
        if feeder(&self.s.data.rooms[p.home].key).is_none() {
            return true;
        }
        let battery = self.get(i).icon_battery;
        !battery.returning
            && self
                .icon_call_cost(i, doorstep, walk)
                .is_some_and(|cost| battery.charge >= cost)
    }

    pub(super) fn icon_work_minutes(&self, i: Id, minutes: Minute) -> Minute {
        let p = &self.s.data.people[i];
        if p.machine.is_none() || feeder(&self.s.data.rooms[p.home].key).is_none() {
            return minutes;
        }
        let a = self.get(i);
        let back = self.walk_estimate(i, a.room, p.home).unwrap_or_default();
        let budget = a
            .icon_battery
            .charge
            .saturating_sub(RESERVE + back * TRAVEL_DRAW);
        minutes.min((budget / draw(Work, false)).max(1))
    }

    pub(super) fn icon_dock_load(&self) -> u64 {
        self.s
            .data
            .active_residents()
            .filter(|p| {
                p.machine.is_some()
                    && charging(
                        self.get(p.id),
                        p.home,
                        &self.s.data.rooms[p.home].key,
                        &self.s.power,
                    )
            })
            .count() as u64
    }

    // Called before any action changes at this clock boundary, so the load
    // is billed to the feeder state that supplied the elapsed minutes.
    pub(super) fn settle_icons(&mut self, previous: Minute) -> u64 {
        let elapsed = self.s.clock.now - previous;
        let mut load = 0;
        for p in self
            .s
            .data
            .active_residents()
            .filter(|p| p.machine.is_some())
        {
            let key = &self.s.data.rooms[p.home].key;
            if feeder(key).is_none() {
                continue;
            }
            let a = &mut self.agents[p.id];
            let battery = &mut a.icon_battery;
            if a.room == p.home && a.act == Service {
                if feeder(key).is_some_and(|key| self.s.power.dock_powered(key)) {
                    let minutes = READY_CHARGE
                        .saturating_sub(battery.charge)
                        .div_ceil(CHARGE_RATE)
                        .min(elapsed);
                    load += minutes;
                    battery.charge = (battery.charge + minutes * CHARGE_RATE).min(CAPACITY);
                }
            } else {
                battery.charge = battery
                    .charge
                    .saturating_sub(elapsed * draw(a.act, battery.returning));
            }
        }
        load
    }

    pub(super) fn continue_icon_charge(&mut self, i: Id) -> bool {
        let p = &self.s.data.people[i];
        let home = p.home;
        if p.machine.is_none() || feeder(&self.s.data.rooms[home].key).is_none() {
            return false;
        }
        let a = self.get(i);
        let (here, battery) = (a.room, a.icon_battery);
        if battery.returning && battery.charge >= READY_CHARGE {
            let detail = format!("{} is charged and available again.", p.name);
            self.log(
                i,
                "icon-power",
                "ready",
                None,
                detail,
                Payload::IconCharge { dock: home },
                vec![],
            );
            self.edit(i).icon_battery.returning = false;
            return false;
        }
        if !battery.returning {
            let deferred = self.candidate_neighbourly_call(i).filter(|(intro, walk)| {
                self.icon_call_cost(i, intro.doorstep, *walk)
                    .is_some_and(|cost| {
                        cost <= READY_CHARGE && battery.charge < cost.max(RETURN_CHARGE + 1)
                    })
            });
            let return_budget = self.walk_estimate(i, here, home).unwrap_or_default() * TRAVEL_DRAW;
            if battery.charge > RETURN_CHARGE.max(RESERVE + return_budget) && deferred.is_none() {
                return false;
            }
            let name = &p.name;
            let dock = &self.s.data.rooms[home].name;
            let (kind, peer, detail) = match deferred {
                Some((intro, _)) => (
                    "call delayed",
                    Some(intro.member),
                    format!(
                        "{name} needs to charge at {dock} before calling on {}.",
                        self.s.data.people[intro.member].name
                    ),
                ),
                None => (
                    "return to charge",
                    None,
                    format!("{name} is low on charge and is returning to {dock}."),
                ),
            };
            self.log(
                i,
                "icon-power",
                kind,
                peer,
                detail,
                Payload::IconCharge { dock: home },
                vec![],
            );
            self.edit(i).icon_battery.returning = true;
        }
        self.edit(i).plan = None;
        if here == home {
            self.start(i, Service, home, 10);
        } else {
            self.run_activity_plan(
                i,
                Plan {
                    act: Service,
                    to: home,
                    score: 0,
                    peer: None,
                    visit: None,
                    packed: None,
                    chore: None,
                    errand: None,
                    why: None,
                },
            );
        }
        true
    }
}
