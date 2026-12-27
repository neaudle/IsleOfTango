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

/// The feeder of a dock at an Icon's place of work. The pole line up the
/// hill path carries the café feeder to the Lookout and the landing ground,
/// so a watch need not be broken by a walk home to charge.
pub fn work_feeder(job: &str) -> Option<&'static str> {
    match job {
        "reach-lookout" | "reach-airstrip" => Some(power::CAFE),
        _ => None,
    }
}

/// The feeder of the dock this Icon can use in `room`: the one at home, or
/// the one where they work. Only Icons with a fitted home dock use either.
pub fn dock_feeder(d: &Content, p: &Person, room: Id) -> Option<&'static str> {
    let home = feeder(&d.rooms[p.home].key)?;
    if room == p.home {
        Some(home)
    } else if room == p.job {
        work_feeder(&d.rooms[room].key)
    } else {
        None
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

/// Standing at a dock they can use, plugged in: the dock's feeder.
pub fn docked(d: &Content, p: &Person, agent: &Agent) -> Option<&'static str> {
    (agent.act == Service)
        .then(|| dock_feeder(d, p, agent.room))
        .flatten()
}

pub fn charging(d: &Content, p: &Person, agent: &Agent, grid: &power::Grid) -> bool {
    agent.icon_battery.charge < READY_CHARGE
        && docked(d, p, agent).is_some_and(|key| grid.dock_powered(key))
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
        let back = if dock_feeder(&self.s.data, p, a.room).is_some() {
            0
        } else {
            self.walk_estimate(i, a.room, p.home).unwrap_or_default()
        };
        let budget = a
            .icon_battery
            .charge
            .saturating_sub(RESERVE + back * TRAVEL_DRAW);
        minutes.min((budget / draw(Work, false)).max(1))
    }

    pub fn icon_dock_load(&self) -> u64 {
        self.s
            .data
            .active_residents()
            .filter(|p| {
                p.machine.is_some() && charging(&self.s.data, p, self.get(p.id), &self.s.power)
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
            let dock = docked(&self.s.data, p, &self.agents[p.id]);
            let a = &mut self.agents[p.id];
            let battery = &mut a.icon_battery;
            if let Some(dock) = dock {
                if self.s.power.dock_powered(dock) {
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
        // At work with a dock on the spot, plug in there and stay. On the
        // road, make for whichever dock is the shorter walk: an Icon
        // already climbing to its post does not turn back down the hill.
        let job = p.job;
        let at_work = here != home && dock_feeder(&self.s.data, p, here).is_some();
        let nearer_work = !at_work
            && here != home
            && dock_feeder(&self.s.data, p, job).is_some()
            && self.walk_estimate(i, here, job).is_some_and(|up| {
                self.walk_estimate(i, here, home).is_none_or(|down| up < down)
            });
        let at_work = at_work || nearer_work;
        let home = if nearer_work { job } else if at_work { here } else { home };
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
                None if at_work && here == home => (
                    "return to charge",
                    None,
                    format!("{name} is low on charge and is plugging in at the {dock}."),
                ),
                None if at_work => (
                    "return to charge",
                    None,
                    format!("{name} is low on charge and is going on to the {dock} to plug in."),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The watch is not broken by walks home to charge: an Icon whose work
    /// has a dock plugs in there, and is at its post through the day.
    #[test]
    fn an_icon_on_watch_plugs_in_at_the_lookout() {
        let mut sim = Sim::new(42, crate::VILLAGE);
        let tanny = sim.s.data.people.iter().position(|p| p.name == "Tanny").unwrap();
        let (home, job) = (sim.s.data.people[tanny].home, sim.s.data.people[tanny].job);
        assert!(dock_feeder(&sim.s.data, &sim.s.data.people[tanny], job).is_some());
        let (mut at_post, mut plugged_in, mut walked_home) = (0, 0, 0);
        for minute in 1..=1440 {
            sim.advance(minute);
            let a = sim.get(tanny);
            if !(8 * 60..17 * 60).contains(&minute) {
                continue;
            }
            at_post += usize::from(a.room == job);
            plugged_in += usize::from(a.room == job && a.act == Service);
            walked_home += usize::from(a.room == home && a.act == Service);
        }
        assert!(plugged_in >= 30, "charged at the Lookout for {plugged_in} minutes");
        // All but the midday hours a sociable Icon keeps for the village.
        assert!(at_post >= 6 * 60, "at the Lookout for {at_post} of 540 minutes");
        assert_eq!(walked_home, 0, "went home to charge in the middle of the watch");
    }
}
