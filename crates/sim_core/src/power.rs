//! Reach uses rooftop power first, then stored water, then biodiesel.
//! Energy is counted in minutes of one feeder load.

mod appliances;
mod repair;
mod works;
pub use appliances::{Appliance, HEAT_BELOW, Reading, Running};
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
const LOW_RESERVE: u64 = 2 * CAPACITY;
const DELIVERY: Minute = 6 * 60;
const SAMPLE: Minute = 15;
const RESERVOIR: u64 = 18 * 60 * CAPACITY;
const TANK: u64 = 36 * 60 * CAPACITY;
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
    #[serde(default)]
    solar: u64,
    #[serde(default)]
    water: u64,
    fuel: u64,
    #[serde(default)]
    pub(super) works: works::Works,
    #[serde(default = "road_fuel_delivery")]
    road_fuel_grams: u32,
    #[serde(default)]
    cafe_warmth: Minute,
    #[serde(default)]
    home_warmth: Minute,
    #[serde(default)]
    pub(super) cafe_warm_age: Minute,
    #[serde(default)]
    repair: repair::FeederRepair,
    #[serde(default = "repair::ordinary_fault_minute")]
    fault_at: Minute,
}


impl Default for Grid {
    fn default() -> Self {
        Self {
            solar: 0,
            water: RESERVOIR / 2,
            fuel: TANK,
            works: Default::default(),
            road_fuel_grams: road_fuel_delivery(),
            cafe_warmth: 0,
            home_warmth: 0,
            cafe_warm_age: 0,
            repair: Default::default(),
            fault_at: repair::ordinary_fault_minute(),
        }
    }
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
            "priority circuit"
        } else {
            "Reach grid"
        };
        (supply, warmth < INSULATION)
    }

    pub fn demand(&self) -> u64 {
        FEEDERS.iter().map(|(_, load)| load).sum()
    }

    fn stored(&self) -> u64 {
        self.water + self.fuel
    }

    pub fn supply(&self) -> u64 {
        let capacity = if self.stored() <= LOW_RESERVE && self.solar < CAPACITY {
            CAPACITY - 1
        } else {
            CAPACITY
        };
        (self.solar + self.stored()).min(capacity)
    }

    pub fn reserves_percent(&self) -> (u64, u64) {
        (100 * self.water / RESERVOIR, 100 * self.fuel / TANK)
    }

    pub fn generator_running(&self, docks: u64) -> bool {
        self.base_load() + docks > self.solar + self.water
    }

    pub fn source(&self, docks: u64) -> &'static str {
        let load = self.base_load() + docks;
        match self.solar.cmp(&load) {
            std::cmp::Ordering::Greater if self.water < RESERVOIR => "Sunlight is pumping water uphill",
            std::cmp::Ordering::Greater => "Solar power · reservoir full",
            std::cmp::Ordering::Equal if load == 0 => "Grid offline",
            std::cmp::Ordering::Equal => "Running on sunlight",
            _ if !self.generator_running(docks) && self.solar > 0 => "Solar panels and water turbines",
            _ if !self.generator_running(docks) => "Running on stored water",
            _ if self.solar > 0 => "Solar panels and biodiesel",
            _ => "Running on biodiesel",
        }
    }

    fn dispatch(&mut self, minutes: Minute, dock_load: u64) {
        let generated = minutes * self.solar;
        let used = minutes * self.base_load() + dock_load;
        if generated >= used {
            self.water = (self.water + (generated - used)).min(RESERVOIR);
        } else {
            let deficit = used - generated;
            let hydro = deficit.min(self.water);
            self.water -= hydro;
            self.fuel -= deficit - hydro;
        }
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


    // Auxiliary dock circuits shed before either building loses its base allocation.
    pub fn dock_powered(&self, feeder: &str) -> bool {
        self.stored() > LOW_RESERVE && self.room_service(feeder) == Service::Normal
    }

    fn connected_load(&self) -> u64 {
        if self.workshop_isolated() {
            FEEDERS[0].1
        } else {
            self.demand()
        }
    }

    fn base_load(&self) -> u64 {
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
    pub(super) fn settle_grid_interval(&mut self, previous: Minute) {
        let elapsed = self.s.clock.now - previous;
        let grid = &mut self.s.power;
        // Process before today's landings or discarded meals enter the vat.
        grid.works.process(elapsed * grid.solar);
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
                self.s.power.works.scraps(None, self.s.clock.now, self.s.reach_aged);
                self.s.stock[counter] = self.s.stock[counter].saturating_sub(self.s.reach_aged);
                self.s.reach_aged = 0;
            }
        }
    }

    pub(super) fn duty_has_power(&self, key: &str) -> bool {
        duty_feeder(key).is_none_or(|room| self.s.power.room_service(room) == Service::Normal)
    }

    fn rooftop_output(&self) -> u64 {
        let altitude = self.sun_altitude();
        if altitude <= 0. {
            return 0;
        }
        let weather = self.weather();
        let peak = if weather.precip {
            6.
        } else if weather.fog {
            10.
        } else {
            24.
        };
        // Tilted collectors do useful work even under a low winter sun.
        (peak * (altitude / 20.).min(1.)).round() as u64
    }

    pub(super) fn power_deadline(&self) -> Minute {
        let now = self.s.clock.now;
        let grid = &self.s.power;
        let mut deadline = (now + SAMPLE - now % SAMPLE).min(self.feeder_fault_deadline());
        // A dock can finish partway through a sample. Bill each charging
        // minute separately so a time skip can't use tomorrow's surplus.
        if self.icon_dock_load() > 0 || grid.stored() <= LOW_RESERVE {
            deadline = deadline.min(now + 1);
        } else if grid.base_load() > grid.solar {
            let net = grid.base_load() - grid.solar;
            deadline = deadline.min(now + (grid.stored() - LOW_RESERVE).div_ceil(net));
        }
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
        let had_power = self.s.power.supply() > 0;
        let workshop_before = self.s.power.room_service(WORKSHOP);
        self.s.power.dispatch(now - previous, dock_load);
        if now != previous && now % SAMPLE == 0 {
            self.s.power.solar = self.rooftop_output();
            if now % 1440 == DELIVERY {
                self.s.power.works.deliver(&mut self.s.power.fuel);
                self.s.power.road_fuel_grams = road_fuel_delivery();
            }
        }
        let was_isolated = self.s.power.workshop_isolated();
        if self.feeder_fault_deadline_from(previous) == now {
            self.open_workshop_feeder();
        }
        let has_power = self.s.power.supply() > 0;
        if had_power != has_power
            && let Some(site) = self.s.data.rooms.iter().position(|r| r.key == SITE)
            && let Some(operator) = {
                let mut residents = self.s.data.active_residents();
                residents.find(|p| p.job == site).map(|p| p.id)
            }
        {
            let (kind, detail) = match (has_power, self.s.power.workshop_isolated()) {
                (true, true) => (
                    "restored",
                    "The café has power again. The Workshop feeder is still waiting for repair.",
                ),
                (true, false) => (
                    "restored",
                    "Power is returning to Reach. The café has priority.",
                ),
                (false, _) => (
                    "outage",
                    "Reach ran through its stored water and biodiesel. The café cold store began warming and powered machinery stopped.",
                ),
            };
            let detail = if !has_power {
                let next = if self.s.power.fuel_runs().0 > 0 {
                    "The works has fuel for the 06:00 run."
                } else {
                    "The fuel store at the works is empty too."
                };
                format!("{detail} {next}")
            } else if now % 1440 == DELIVERY && self.s.power.solar == 0 {
                format!("The morning biodiesel delivery got the generator running. {detail}")
            } else {
                format!("The roof panels caught enough sun to restart the grid. {detail}")
            };
            self.log(
                operator,
                "power",
                kind,
                None,
                detail,
                Payload::GridPower {
                    site,
                    serving: has_power,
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
                "Low reserves left the Workshop on reduced supply. Its lights are dim and the powered benches are idle. The café kept full power.".into(),
                Payload::GridPower { site: workshop, serving: true },
                vec![],
            );
        }
        if (had_power && !has_power)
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

const SCENE_START: Minute = 20 * 60 + 20;
pub const SCENE_MINUTE: Minute = SCENE_START + 12;
pub const REPAIR_SCENE_MINUTE: Minute = repair::FAULT_MINUTE + 125;

impl Sim {
    /// The same evening shifts with the last few litres or a full
    /// spare tank. Both branches start their machinery before the cutoff.
    pub fn reach_power_scene(seed: u64, reserve_fuel: bool) -> Self {
        Self::reach_evening_shifts(seed, SCENE_START - 1, reserve_fuel, None)
    }


    fn reach_evening_shifts(
        seed: u64,
        now: Minute,
        reserve_fuel: bool,
        repair_part: Option<bool>,
    ) -> Self {
        let (mut state, mut agents) = Self::initial_state(seed, VILLAGE);
        state.clock.now = now;
        state.power.water = 0;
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

#[cfg(test)]
mod grid_tests {
    use super::*;

    #[test]
    fn sunlight_fills_the_reservoir_before_the_engine_is_needed() {
        let mut g = Grid {
            solar: 10,
            water: 0,
            ..Grid::default()
        };
        g.dispatch(5, 5);
        assert_eq!((g.water, g.fuel), (30, TANK));
        g.solar = 0;
        g.dispatch(10, 0);
        assert_eq!((g.water, g.fuel), (0, TANK));
        g.dispatch(1, 2);
        assert_eq!(g.fuel, TANK - 5);
        g.solar = 15;
        g.dispatch(1440, 0);
        assert_eq!((g.water, g.fuel), (RESERVOIR, TANK - 5));
    }

    #[test]
    fn a_skip_and_a_minute_at_a_time_have_the_same_reserves() {
        let mut skip = Sim::new(42, VILLAGE);
        let mut watch = Sim::new(42, VILLAGE);
        for end in [360, 720, 1440] {
            skip.advance(end);
            for t in watch.s.clock.now + 1..=end {
                watch.advance(t);
            }
            assert_eq!(skip.s.power, watch.s.power);
        }
    }

    #[test]
    fn an_empty_grid_can_restart_on_sunlight_alone() {
        let mut g = Grid {
            water: 0,
            fuel: 0,
            ..Grid::default()
        };
        assert_eq!(g.supply(), 0);
        assert!(!g.generator_running(0));
        g.solar = 1;
        assert!(g.room_powered(CAFE));
        assert!(!g.room_powered(WORKSHOP));
        g.solar = 2;
        assert_eq!(g.room_service(WORKSHOP), Service::Reduced);
        g.solar = 4;
        assert_eq!(g.room_service(WORKSHOP), Service::Normal);
        assert!(!g.dock_powered(CAFE));
        g.dispatch(10, 0);
        assert!(g.dock_powered(CAFE));
        assert_eq!((g.water, g.fuel), (10, 0));
    }
}
