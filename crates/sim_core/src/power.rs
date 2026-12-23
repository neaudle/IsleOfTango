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
const TANK: u64 = 870 * CAPACITY;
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

#[cfg(test)]
impl Grid {
    pub(crate) fn set_test_fuel(&mut self, fuel: u64) {
        self.fuel = fuel;
        self.fault_at = Minute::MAX;
    }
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

#[cfg(test)]
fn powered_duty(key: &str) -> bool {
    duty_feeder(key).is_some()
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
        if now != previous && now % 1440 == DELIVERY {
            self.s.power.fuel = TANK;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outage_cookout_draws_cold_stock_only_when_power_fails() {
        // Wake the two participants when the last fuel is spent. If they are
        // due a minute earlier they can start another activity before the call.
        let cutoff = SCENE_START + 11;
        let mut probe = Sim::reach_power_scene(42, false);
        let (mut state, mut agents) = probe.snapshot();
        probe.s.clock.now = cutoff;
        state.seed = (0..1000)
            .find(|&seed| {
                probe.s.seed = seed;
                let f = probe.forecast(45);
                f.celsius_low >= 8
                    && f.precip_chance_pct < 35
                    && f.wind_peak_kmh < 35
                    && (cutoff..cutoff + 45).all(|t| {
                        let w = probe.weather_at(t);
                        !w.precip && w.wind_kmh < 35
                    })
            })
            .unwrap();
        let room = |key| state.data.rooms.iter().position(|r| r.key == key).unwrap();
        let cafe = room(CAFE);
        let yard = room("reach-hall-yard");
        let counter = state
            .data
            .objects
            .iter()
            .position(|o| o.key == "reach-main")
            .unwrap();
        let mut locals = probe.active_residents().filter(|p| {
            p.machine.is_none()
                && state.data.district(p.home) == state.data.district(yard)
                && !probe.on_shift(p.id)
        });
        let host = locals.next().unwrap();
        let guest = locals.find(|p| p.home != host.home).unwrap();
        for (i, a) in agents.iter_mut().enumerate() {
            a.end = cutoff + 90;
            a.act = Wait;
            a.duty = None;
            if i == host.id || i == guest.id {
                a.room = if i == host.id { cafe } else { yard };
                a.target = a.room;
                a.end = cutoff;
                a.hunger = 100;
                a.fatigue = 0;
            }
        }
        state.stock[counter] = 10;
        state.reach_aged = 10;
        for (fuel, aged, served) in [
            (state.power.fuel, 10, true),
            (TANK, 10, false),
            (state.power.fuel, 0, false),
        ] {
            let mut initial = state.clone();
            initial.power.fuel = fuel;
            initial.reach_aged = aged;
            let mut sim = Sim::restore(initial, agents.clone()).unwrap();
            sim.advance(cutoff + 22);
            let events: Vec<_> = sim
                .s
                .events
                .iter()
                .filter(|e| e.system == "potluck")
                .collect();
            assert_eq!(
                events.iter().filter(|e| e.kind == "ate").count(),
                if served { 2 } else { 0 }
            );
            if served {
                let invitation = events.iter().find(|e| e.kind == "invited").unwrap();
                assert!(invitation.parents.iter().any(|&id| {
                    sim.s.event(id).is_some_and(|e| {
                        matches!(e.payload, Payload::GridPower { serving: false, .. })
                    })
                }));
                assert_eq!(sim.s.stock[counter], 8);
                assert_eq!(sim.s.reach_aged, 8);
                assert_eq!(sim.potluck_fire(), Some(yard));
            } else {
                assert!(events.is_empty());
                assert_eq!(sim.s.stock[counter], 10);
            }
        }
    }

    #[test]
    fn fuel_cutoff_changes_shifts_and_survives_restore() {
        let mut supplied = Sim::reach_power_scene(42, true);
        let mut cutoff = Sim::reach_power_scene(42, false);
        let brownout_minute = SCENE_START + 8;
        let cutoff_minute = SCENE_START + 11;
        assert_eq!(cutoff.s.power.fuel, 11 * cutoff.s.power.demand());
        cutoff.advance(brownout_minute - 1);
        assert_eq!(cutoff.s.power.room_service(WORKSHOP), Service::Normal);
        cutoff.advance(brownout_minute);
        assert_eq!(cutoff.s.power.fuel, LOW_FUEL_RESERVE);
        assert_eq!(cutoff.s.power.room_service(WORKSHOP), Service::Reduced);
        assert_eq!(cutoff.s.power.room_service(CAFE), Service::Normal);
        assert!(cutoff.duty_has_power(RANGE));
        assert!(!cutoff.duty_has_power(LATHE));
        let counter = cutoff
            .s
            .data
            .objects
            .iter()
            .position(|o| o.key == "reach-main")
            .unwrap();
        cutoff.s.stock[counter] = 20;
        cutoff.s.reach_aged = 4;
        let (state, agents) = cutoff.snapshot();
        let mut restored = Sim::restore(state, agents).unwrap();

        supplied.advance(SCENE_MINUTE);
        cutoff.advance(SCENE_MINUTE);
        restored.advance(SCENE_MINUTE);
        assert!(supplied.s.power.serving());
        assert_eq!(supplied.s.power.fuel, TANK - 13 * supplied.s.power.demand());
        assert!(!cutoff.s.power.serving());
        assert_eq!(cutoff.s.power.room_service(WORKSHOP), Service::Unavailable);
        assert_eq!(cutoff.s.power.room_service(CAFE), Service::Unavailable);
        assert_eq!(cutoff.s.power.fuel, 0);
        assert_eq!(restored.s.power.fuel, 0);
        assert!(cutoff.s.reach_aged > 0);
        assert_eq!(cutoff.s.stock[counter], restored.s.stock[counter]);
        for (person, expected) in [
            ("Lio Park", RANGE),
            ("Bo Vale", LATHE),
            ("Kit Snow", "reach-workshop-stock"),
        ] {
            let i = supplied
                .s
                .data
                .people
                .iter()
                .find(|p| p.name == person)
                .unwrap()
                .id;
            let a = supplied.get(i);
            let b = cutoff.get(i);
            assert_eq!(a.act, Act::Work);
            assert_eq!(b.act, Act::Work);
            assert_eq!(supplied.s.data.duties[a.duty.unwrap()].key, expected);
            assert_eq!(b.duty, restored.get(i).duty);
            if powered_duty(expected) {
                assert_eq!(
                    b.start,
                    if expected == LATHE {
                        brownout_minute
                    } else {
                        cutoff_minute
                    }
                );
                assert!(!powered_duty(&cutoff.s.data.duties[b.duty.unwrap()].key));
            } else {
                assert_eq!((a.duty, a.start, a.end), (b.duty, b.start, b.end));
            }
        }
        let outages = |sim: &Sim| {
            sim.s
                .events
                .iter()
                .filter_map(|e| {
                    matches!(e.payload, Payload::GridPower { serving: false, .. })
                        .then_some((e.id, e.time))
                })
                .collect::<Vec<_>>()
        };
        assert!(outages(&supplied).is_empty());
        assert_eq!(outages(&cutoff).len(), 1);
        assert_eq!(outages(&cutoff)[0].1, cutoff_minute);
        assert_eq!(outages(&cutoff), outages(&restored));
        let dawn = 1440 + DELIVERY;
        cutoff.advance(dawn);
        assert_eq!(cutoff.s.power.fuel, TANK);
        assert!(cutoff.s.power.serving());
    }

    #[test]
    fn fridge_lag_preserves_matched_stock_until_warm_and_repair_cannot_revive_it() {
        let mut powered = Sim::new(42, VILLAGE);
        let home = (0..powered.s.data.rooms.len())
            .find(|&room| {
                powered.s.data.rooms[room].town == "reach" && powered.larder(room).is_some()
            })
            .expect("a Reach fridge");
        let larder = powered.larder(home).unwrap();
        let meal = powered.s.data.item_id("fish-porridge").unwrap();
        powered.s.container_inventory[larder][meal].count = 2;
        powered.sync_lots(larder, 0);
        let (state, agents) = powered.snapshot();
        let mut cut = Sim::restore(state, agents).unwrap();
        let start = crate::freshness::MEAL_LIFE - 90;
        powered.s.clock.now = start;
        cut.s.clock.now = start;
        cut.open_workshop_feeder();
        assert!(cut.s.power.workshop_isolated());
        assert_eq!(
            cut.s.power.cold_store(true),
            ("priority generator circuit", true)
        );
        for sim in [&mut powered, &mut cut] {
            sim.s.clock.now = start + 40;
            sim.settle_refrigeration(start);
            assert_eq!(sim.fresh_in(larder, meal), 2);
            sim.s.clock.now = start + 60;
            sim.settle_refrigeration(start + 40);
        }
        assert_eq!(powered.fresh_in(larder, meal), 2);
        assert_eq!(cut.spoiled_in(larder, meal), 2);
        assert_eq!(cut.s.power.cold_store(false), ("unpowered", false));

        // Reconnect the same supply without touching the stored lots.
        cut.s.power.repair = powered.s.power.repair.clone();
        cut.s.clock.now += 20;
        cut.settle_refrigeration(start + 60);
        assert_eq!(cut.s.power.cold_store(false), (NAME, true));
        assert_eq!(cut.spoiled_in(larder, meal), 2);
        assert!(!cut.use_stores(home, meal, 1));
    }

    #[test]
    fn workshop_feeder_needs_the_carried_relay_and_survives_resume() {
        let mut supplied = Sim::reach_repair_scene(42, true);
        let mut missing = Sim::reach_repair_scene(42, false);
        let fault = repair::FAULT_MINUTE;
        let kit = supplied
            .s
            .data
            .people
            .iter()
            .find(|p| p.name == "Kit Snow")
            .unwrap()
            .id;
        let bo = supplied
            .s
            .data
            .people
            .iter()
            .find(|p| p.name == "Bo Vale")
            .unwrap()
            .id;
        let item = supplied.s.data.item_id(PART).unwrap();

        supplied.advance(fault + 11);
        assert!(supplied.s.power.room_powered(CAFE));
        assert!(!supplied.s.power.room_powered(WORKSHOP));
        let duty = supplied.get(bo).duty.unwrap();
        assert!(!workshop_powered_duty(&supplied.s.data.duties[duty].key));
        assert_eq!(supplied.get(kit).act, Travel);
        let part = supplied
            .carried_things(kit)
            .into_iter()
            .find(|&thing| supplied.thing_item(thing) == Some(item))
            .unwrap();
        let (state, agents) = supplied.snapshot();
        let mut resumed = Sim::restore(state, agents).unwrap();

        supplied.advance(REPAIR_SCENE_MINUTE);
        missing.advance(REPAIR_SCENE_MINUTE);
        resumed.advance(REPAIR_SCENE_MINUTE);

        assert!(supplied.duty_has_power(LATHE));
        assert!(!missing.duty_has_power(LATHE));
        assert!(missing.duty_has_power(RANGE));
        assert!(!missing.feeder_replacement_due());
        let housing = supplied
            .s
            .data
            .containers
            .iter()
            .position(|c| c.key == "reach-feeder-housing")
            .unwrap();
        let installed = |sim: &Sim| {
            sim.things()
                .iter()
                .filter(|thing| thing.item == Some(item))
                .map(|thing| (thing.serial, thing.place))
                .collect::<Vec<_>>()
        };
        assert_eq!(installed(&supplied), vec![(part, Place::Stored(housing))]);
        assert_eq!(installed(&supplied), installed(&resumed));
        assert!(installed(&missing).is_empty());

        let story = |sim: &Sim| {
            sim.s
                .events
                .iter()
                .filter(|e| {
                    matches!(e.payload, Payload::FeederRepair { .. }) && e.kind != "changed shift"
                })
                .map(|e| (e.id, e.time, e.kind.clone(), e.parents.clone()))
                .collect::<Vec<_>>()
        };
        let actual = story(&supplied);
        assert_eq!(actual, story(&resumed));
        assert!(
            actual
                .windows(2)
                .all(|steps| { steps[0].1 <= steps[1].1 && steps[1].3.contains(&steps[0].0) })
        );
        let kinds: Vec<_> = actual.iter().map(|e| e.2.as_str()).collect();
        assert!(kinds.starts_with(&[
            "outage",
            "diagnosed",
            "part collected",
            "part installed",
            "restored"
        ]));
        assert!(actual[3].1 > actual[2].1);
        assert_eq!(kinds.last(), Some(&"work resumed"));
        // Each stage follows the one before by type, and every changed shift
        // stands on the outage itself at the dark Workshop, saved and resumed alike.
        let outage = actual[0].0;
        for w in actual.windows(2) {
            let step = supplied.s.event(w[1].0).unwrap();
            assert_eq!(step.cause(w[0].0).why, Why::Follows, "{}", step.kind);
        }
        let changed = |sim: &Sim| {
            sim.s
                .events
                .iter()
                .filter(|e| e.kind == "changed shift")
                .map(|e| (e.id, e.actor, e.links.clone()))
                .collect::<Vec<_>>()
        };
        let shifts = changed(&supplied);
        assert!(!shifts.is_empty(), "the outage moved a shift");
        assert_eq!(shifts, changed(&resumed));
        for (id, _, _) in &shifts {
            let c = supplied.s.event(*id).unwrap().cause(outage);
            assert_eq!(c.why, Why::Disrupted);
            assert!(c.place.is_some());
            assert_eq!(c.at, supplied.s.event(outage).map(|e| e.time));
            assert!(
                supplied.chain(*id).0.contains(&outage),
                "traced to the outage"
            );
        }
        let bo_duty = supplied.get(bo).duty.unwrap();
        assert!(workshop_powered_duty(&supplied.s.data.duties[bo_duty].key));
        let bo_duty = missing.get(bo).duty.unwrap();
        assert!(!workshop_powered_duty(&missing.s.data.duties[bo_duty].key));
        assert_eq!(
            story(&missing)
                .iter()
                .map(|e| e.2.as_str())
                .collect::<Vec<_>>(),
            ["outage", "diagnosed", "waiting for part"]
        );

        missing.advance(1440 + DELIVERY);
        assert!(missing.feeder_replacement_due());
        assert!(missing.duty_has_power(RANGE));
        assert!(!missing.duty_has_power(LATHE));
    }
}
