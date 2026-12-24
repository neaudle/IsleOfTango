//! Reach's isolated grid. Fuel is measured in load-minutes. An isolated
//! workshop feeder leaves the café's range and cold store on the generator.

mod appliances;
mod range_mount;
mod repair;
pub use appliances::{Appliance, HEAT_BELOW, Reading, Running};
pub use range_mount::{RANGE_SCENE_MINUTE, RangeRepair};
pub(super) use repair::{PART, SPARES};

use super::*;

pub const SITE: &str = "reach-relay-yard";
pub const NAME: &str = "Relay Yard Generator";
pub const CAFE: &str = "reach-cafe";
pub const WORKSHOP: &str = "reach-workshop";
pub const FEEDERS: [(&str, u64); 2] = [(CAFE, 1), (WORKSHOP, 2)];
const CAPACITY: u64 = 3;
// Save the last two full-load minutes for the café and the Workshop's
// essential loads. The lathe and welder need the full Workshop allocation.
const LOW_FUEL_RESERVE: u64 = 2 * CAPACITY;
const DELIVERY: Minute = 6 * 60;
// A short load: what the fuel boat lands when the morning is too rough to
// pump a full one. It runs dry in the evening.
const TANK: u64 = 870 * CAPACITY;
// An ordinary delivery carries the generator and the charging docks to the
// next morning.
const FULL_TANK: u64 = 1440 * (CAPACITY + 2);
// A near gale at the Reach landing: about five mornings a month.
const ROUGH_LANDING_KMH: u64 = 55;
// The yard's delivery also carries a separate petrol allowance for road machines.
fn road_fuel_delivery() -> u32 {
    8_000
}

const INSULATION: Minute = 45;
const ROOM_WARMTH: Minute = 60;
const CAFE_WARM_LIFE: Minute = 120;
const RANGE: &str = "reach-cafe-range";
const LATHE: &str = "reach-workshop-lathe";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    Unavailable,
    Reduced,
    Normal,
}

impl Service {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unavailable => "Blackout",
            Self::Reduced => "Brownout",
            Self::Normal => "Power on",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grid {
    fuel: u64,
    #[serde(default = "road_fuel_delivery")]
    road_fuel_grams: u32,
    #[serde(default)]
    cafe_warmth: Minute,
    #[serde(default)]
    home_warmth: Minute,
    /// Old saves stored one cooling timer for all Reach homes.
    #[serde(default, skip_serializing_if = "legacy_chill_empty")]
    home_chill: Minute,
    #[serde(default)]
    pub(super) cafe_warm_age: Minute,
    #[serde(default)]
    repair: repair::FeederRepair,
    #[serde(default = "repair::ordinary_fault_minute")]
    fault_at: Minute,
    /// The café range's stand: wear from cooking shifts and any re-seating.
    #[serde(default)]
    range: range_mount::RangeMount,
}


impl Default for Grid {
    fn default() -> Self {
        Self {
            fuel: TANK,
            road_fuel_grams: road_fuel_delivery(),
            cafe_warmth: 0,
            home_warmth: 0,
            home_chill: 0,
            cafe_warm_age: 0,
            repair: Default::default(),
            fault_at: repair::ordinary_fault_minute(),
            range: Default::default(),
        }
    }
}

fn legacy_chill_empty(chill: &Minute) -> bool {
    *chill == 0
}

impl Grid {
    pub fn road_fuel_grams(&self) -> u32 {
        self.road_fuel_grams
    }

    pub(crate) fn dispense_road_fuel(&mut self, requested: u32) -> u32 {
        let dispensed = requested.min(self.road_fuel_grams);
        self.road_fuel_grams -= dispensed;
        dispensed
    }

    pub(crate) fn take_legacy_home_chill(&mut self) -> Minute {
        std::mem::take(&mut self.home_chill)
    }

    /// Minutes of insulation left without power, and minutes of continuous
    /// power required to restore the full reserve.
    pub fn cooling_times(&self, cafe: bool) -> (Minute, Minute) {
        let warmth = if cafe { self.cafe_warmth } else { self.home_warmth };
        (INSULATION.saturating_sub(warmth), warmth)
    }

    pub fn cold_store(&self, cafe: bool) -> (&'static str, bool) {
        let (feeder, warmth) = if cafe {
            (CAFE, self.cafe_warmth)
        } else {
            (WORKSHOP, self.home_warmth)
        };
        let supply = if !self.room_powered(feeder) {
            "unpowered"
        } else if cafe && self.workshop_isolated() {
            "priority generator circuit"
        } else {
            "Relay Yard Generator"
        };
        (supply, warmth < INSULATION)
    }

    pub fn demand(&self) -> u64 {
        FEEDERS.iter().map(|(_, load)| load).sum()
    }

    pub fn supply(&self) -> u64 {
        let capacity = if self.fuel <= LOW_FUEL_RESERVE {
            CAPACITY - 1
        } else {
            CAPACITY
        };
        self.fuel.min(capacity)
    }

    pub fn serving(&self) -> bool {
        self.room_powered(CAFE) && self.room_powered(WORKSHOP)
    }

    pub fn room_powered(&self, key: &str) -> bool {
        self.room_service(key) != Service::Unavailable
    }

    pub fn room_service(&self, key: &str) -> Service {
        match (key, self.supply()) {
            (CAFE, 0) => Service::Unavailable,
            (WORKSHOP, _) if self.workshop_isolated() => Service::Unavailable,
            (WORKSHOP, 0..=1) => Service::Unavailable,
            (WORKSHOP, 2) => Service::Reduced,
            _ => Service::Normal,
        }
    }

    pub fn workshop_isolated(&self) -> bool {
        self.repair.isolated()
    }

    pub fn repair_activity(&self, person: Id) -> Option<&'static str> {
        self.repair.activity(person)
    }

    /// What a Workshop hand or the Sunbeam Icon is doing about the loose
    /// café range.
    pub fn kitchen_activity(&self, person: Id) -> Option<&'static str> {
        self.range.activity(person)
    }

    /// The café range is loose on its stand and nobody may cook at it.
    pub fn range_out_of_use(&self) -> bool {
        self.range.out_of_use()
    }

    pub fn last_range_repair(&self) -> Option<RangeRepair> {
        self.range.last()
    }

    // Auxiliary dock circuits shed before either building loses its base allocation.
    pub fn dock_powered(&self, feeder: &str) -> bool {
        self.fuel > LOW_FUEL_RESERVE && self.room_service(feeder) == Service::Normal
    }

    fn connected_load(&self) -> u64 {
        if self.workshop_isolated() {
            FEEDERS[0].1
        } else {
            self.demand()
        }
    }

    fn burn_rate(&self) -> u64 {
        self.supply().min(self.connected_load())
    }
}

pub fn dependent_room(key: &str) -> bool {
    FEEDERS.iter().any(|&(room, _)| room == key)
}


pub(super) fn workshop_powered_duty(key: &str) -> bool {
    duty_feeder(key) == Some(WORKSHOP)
}

fn duty_feeder(key: &str) -> Option<&'static str> {
    match key {
        RANGE => Some(CAFE),
        LATHE | "reach-workshop-weld" => Some(WORKSHOP),
        _ => None,
    }
}

// Return minutes spent warm during the interval. Cooling also takes time.
fn settle_temperature(warmth: &mut Minute, powered: bool, elapsed: Minute) -> Minute {
    let until_warm = INSULATION.saturating_sub(*warmth);
    if powered {
        let warm = elapsed.min((*warmth + 1).saturating_sub(INSULATION));
        *warmth = warmth.saturating_sub(elapsed);
        warm
    } else {
        *warmth = (*warmth + elapsed).min(ROOM_WARMTH);
        elapsed.saturating_sub(until_warm)
    }
}

impl Sim {
    pub(super) fn settle_refrigeration(&mut self, previous: Minute) {
        let elapsed = self.s.clock.now - previous;
        let grid = &mut self.s.power;
        let cafe_powered = grid.room_powered(CAFE);
        let homes_powered = grid.room_powered(WORKSHOP);
        let cafe_warm = settle_temperature(&mut grid.cafe_warmth, cafe_powered, elapsed);
        let homes_warm = settle_temperature(&mut grid.home_warmth, homes_powered, elapsed);
        if homes_warm > 0 {
            self.warm_reach_lots(homes_warm);
        }
        if self.s.reach_aged > 0 {
            self.s.power.cafe_warm_age += cafe_warm;
            if self.s.power.cafe_warm_age >= CAFE_WARM_LIFE
                && let Some(counter) = self
                    .s
                    .data
                    .objects
                    .iter()
                    .position(|o| o.key == "reach-main")
            {
                self.s.stock[counter] = self.s.stock[counter].saturating_sub(self.s.reach_aged);
                self.s.reach_aged = 0;
            }
        }
    }

    pub(super) fn duty_has_power(&self, key: &str) -> bool {
        // A loose range is out of use whatever the supply.
        duty_feeder(key).is_none_or(|room| self.s.power.room_service(room) == Service::Normal)
            && !(key == RANGE && self.s.power.range_out_of_use())
    }

    pub(super) fn power_deadline(&self) -> Minute {
        let now = self.s.clock.now;
        let today = now / 1440 * 1440;
        let delivery = today + DELIVERY + if now % 1440 >= DELIVERY { 1440 } else { 0 };
        let burn = self.s.power.burn_rate() + self.icon_dock_load();
        let fuel = if burn == 0 {
            delivery
        } else {
            delivery.min(now + self.s.power.fuel.saturating_sub(LOW_FUEL_RESERVE + 1) / burn + 1)
        };
        let mut deadline = fuel.min(self.feeder_fault_deadline());
        if !self.s.power.room_powered(CAFE) && self.s.reach_aged > 0 {
            deadline = deadline.min(
                now + INSULATION.saturating_sub(self.s.power.cafe_warmth)
                    + CAFE_WARM_LIFE
                        .saturating_sub(self.s.power.cafe_warm_age)
                        .max(1),
            );
        }
        deadline
    }

    /// Finish work through the last supplied minute before opening the feeders.
    /// Starts and choices at this boundary then see the new supply.
    pub(super) fn settle_power(&mut self, previous: Minute, dock_load: u64) {
        let now = self.s.clock.now;
        let had_fuel = self.s.power.supply() > 0;
        let workshop_before = self.s.power.room_service(WORKSHOP);
        self.s.power.fuel -= (now - previous) * self.s.power.burn_rate() + dock_load;
        let mut short_load = false;
        if now != previous && now % 1440 == DELIVERY {
            short_load = self.weather().wind_kmh >= ROUGH_LANDING_KMH;
            self.s.power.fuel = if short_load { TANK } else { FULL_TANK };
            self.s.power.road_fuel_grams = road_fuel_delivery();
        }
        let was_isolated = self.s.power.workshop_isolated();
        if self.feeder_fault_deadline_from(previous) == now {
            self.open_workshop_feeder();
        }
        let has_fuel = self.s.power.supply() > 0;
        if had_fuel != has_fuel
            && let Some(site) = self.s.data.rooms.iter().position(|r| r.key == SITE)
            && let Some(operator) = {
                let mut residents = self.s.data.active_residents();
                residents.find(|p| p.job == site).map(|p| p.id)
            }
        {
            let (kind, detail) = match (has_fuel, self.s.power.workshop_isolated()) {
                (true, true) => (
                    "fuel delivered",
                    "The café has power after the fuel delivery. The Workshop feeder is still waiting for repair.",
                ),
                (true, false) => (
                    "restored",
                    "Relay Yard Generator has fuel again. The café and Workshop have power.",
                ),
                (false, _) => (
                    "outage",
                    "Relay Yard Generator ran out of fuel. The café cold store began warming and powered machinery stopped.",
                ),
            };
            let event = self.log(
                operator,
                "power",
                kind,
                None,
                detail.into(),
                Payload::GridPower {
                    site,
                    serving: has_fuel,
                },
                vec![],
            );
            if !has_fuel {
                // A carried basket warms immediately. Do not count the cold room’s insulation.
                let safe_minutes = CAFE_WARM_LIFE.saturating_sub(self.s.power.cafe_warm_age);
                self.propose_outage_cookout(event, safe_minutes);
            }
        }
        if short_load
            && let Some(site) = self.s.data.rooms.iter().position(|r| r.key == SITE)
            && let Some(operator) = {
                let mut residents = self.s.data.active_residents();
                residents.find(|p| p.job == site).map(|p| p.id)
            }
        {
            self.log(
                operator,
                "power",
                "short delivery",
                None,
                format!(
                    "The fuel boat landed only part of its load at Reach in a {} km/h wind. {NAME} has enough to run until evening.",
                    self.weather().wind_kmh
                ),
                Payload::GridPower {
                    site,
                    serving: true,
                },
                vec![],
            );
        }
        let workshop_after = self.s.power.room_service(WORKSHOP);
        if workshop_before != Service::Normal && workshop_after == Service::Normal {
            self.announce_feeder_restored();
        }
        if workshop_before != Service::Reduced
            && workshop_after == Service::Reduced
            && let Some(workshop) = self.s.data.rooms.iter().position(|r| r.key == WORKSHOP)
            && let Some(operator) = {
                let yard = self.s.data.rooms.iter().position(|r| r.key == SITE);
                let mut residents = self.s.data.active_residents();
                residents.find(|p| Some(p.job) == yard).map(|p| p.id)
            }
        {
            self.log(
                operator,
                "power",
                "brownout",
                None,
                "Low generator fuel left the Workshop on reduced supply. Its lights dimmed and powered benches stopped. The café kept full power.".into(),
                Payload::GridPower { site: workshop, serving: true },
                vec![],
            );
        }
        if (had_fuel && !has_fuel)
            || (!was_isolated && self.s.power.workshop_isolated())
            || (workshop_before == Service::Normal && workshop_after != Service::Normal)
        {
            self.replace_unpowered_duties();
            self.stop_unpowered_stoves();
        }
        self.refresh_thermal();
    }

    fn replace_unpowered_duties(&mut self) {
        let now = self.s.clock.now;
        for i in 0..self.s.data.people.len() {
            let a = self.get(i);
            if a.act != Act::Work
                || a.end <= now
                || !a
                    .duty
                    .is_some_and(|k| !self.duty_has_power(&self.s.data.duties[k].key))
            {
                continue;
            }
            let (room, end) = (a.room, a.end);
            self.s.clock.queue.remove(&(end, i));
            self.return_tools(i, room);
            let duration = self.prepare_duty(i, room);
            self.start(i, Act::Work, room, duration);
            self.note_workshop_substitute(i);
        }
    }
}

const SCENE_START: Minute = DELIVERY + TANK / CAPACITY - 10;
pub const SCENE_MINUTE: Minute = SCENE_START + 12;
pub const REPAIR_SCENE_MINUTE: Minute = repair::FAULT_MINUTE + 125;

impl Sim {
    /// The same evening shifts with the ordinary fuel delivery or a full
    /// spare tank. Both branches start their machinery before the cutoff.
    pub fn reach_power_scene(seed: u64, reserve_fuel: bool) -> Self {
        Self::reach_evening_shifts(seed, SCENE_START - 1, reserve_fuel, None)
    }

    pub fn reach_repair_scene(seed: u64, has_part: bool) -> Self {
        Self::reach_evening_shifts(seed, repair::FAULT_MINUTE - 1, true, Some(has_part))
    }

    fn reach_evening_shifts(
        seed: u64,
        now: Minute,
        reserve_fuel: bool,
        repair_part: Option<bool>,
    ) -> Self {
        let (mut state, mut agents) = Self::initial_state(seed, VILLAGE);
        state.clock.now = now;
        state.power.fuel = if reserve_fuel {
            TANK
        } else {
            11 * state.power.demand()
        };
        for a in &mut agents {
            a.start += now;
            a.end += now;
        }
        let crew = [
            ("Lio Park", RANGE),
            ("Bo Vale", LATHE),
            ("Kit Snow", "reach-workshop-stock"),
        ]
        .map(|(person, duty)| {
            let p = state.data.people.iter().find(|p| p.name == person).unwrap();
            let duty = state
                .data
                .duties
                .iter()
                .position(|d| d.key == duty)
                .unwrap();
            let a = &mut agents[p.id];
            a.room = p.job;
            a.target = p.job;
            a.act = Act::Wait;
            a.end = now + 1;
            a.last_chat = now;
            (p.id, p.job, duty)
        });
        if let Some(has_part) = repair_part {
            state.power.fault_at = repair::FAULT_MINUTE;
            let rui = state
                .data
                .people
                .iter()
                .find(|p| p.name == "Rui Lane")
                .unwrap();
            let a = &mut agents[rui.id];
            a.room = rui.job;
            a.target = rui.job;
            a.act = Wait;
            a.end = now + 2;
            if !has_part {
                let item = state.data.item_id(PART).unwrap();
                state.things.retain(|part| part.item != Some(item));
            }
        }
        let mut sim = Self::restore(state, agents).expect("valid Reach generator scene");
        for (i, room, duty) in crew {
            sim.s.clock.queue.remove(&(now + 1, i));
            if repair_part.is_some() && sim.s.data.duties[duty].key == "reach-workshop-stock" {
                // Kit is free to respond once Rui has finished the diagnosis.
                sim.start(i, Wait, room, 12);
                continue;
            }
            sim.edit(i).duty = Some(duty);
            sim.take_duty_tool(i, room);
            sim.start(i, Act::Work, room, sim.s.data.duties[duty].minutes);
            if repair_part.is_some() && sim.s.data.duties[duty].key == LATHE {
                // Keep the same fitter on the next shift in both preview branches.
                sim.s.assigned.insert(
                    i,
                    Plan {
                        act: Work,
                        to: room,
                        peer: None,
                        score: 0,
                        why: None,
                        packed: None,
                        chore: None,
                        visit: None,
                        errand: None,
                    },
                );
            }
        }
        sim
    }
}
