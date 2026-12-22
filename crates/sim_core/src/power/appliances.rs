//! Household appliance readings share the same feeder as cooking and lighting.

use super::*;

/// Outdoor temperature below which a home heater holds the room's own
/// temperature. Above it the house keeps warm without help.
pub const HEAT_BELOW: i32 = 14;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appliance {
    Lights,
    Fridge,
    Heater,
    Stove,
}

impl Appliance {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lights => "Lamps",
            Self::Fridge => "Fridge",
            Self::Heater => "Heater",
            Self::Stove => "Stove",
        }
    }

    /// Draw while running at full supply, in watts.
    pub fn watts(self) -> u32 {
        match self {
            Self::Lights => 60,
            Self::Fridge => 150,
            Self::Heater => 1500,
            Self::Stove => 2000,
        }
    }
}

/// What an appliance is doing now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Running {
    /// The feeder is off: no supply reaches the house.
    Disconnected,
    /// The feeder is on reduced supply and this load is kept off it.
    LoadShed,
    /// Supplied but not needed or not in use.
    Idle,
    /// Drawing power now.
    Operating,
}

impl Running {
    pub fn label(self) -> &'static str {
        match self {
            Self::Disconnected => "no power",
            Self::LoadShed => "load shed",
            Self::Idle => "idle",
            Self::Operating => "running",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub appliance: Appliance,
    pub running: Running,
    pub watts: u32,
    /// Why it is in this state, in words.
    pub why: String,
    /// The resident using it, when someone is.
    pub user: Option<Id>,
}

impl Grid {
    /// The supply reaching Reach homes: they share the Workshop feeder.
    pub fn home_service(&self) -> Service {
        self.room_service(WORKSHOP)
    }
}

impl Sim {
    /// A room in a Reach home (hall or an inner room) on the home circuit.
    pub fn on_home_circuit(&self, room: Id) -> bool {
        let Some(place) = self.s.data.rooms.get(room) else {
            return false;
        };
        if place.town != "reach" || place.outdoor {
            return false;
        }
        let hall = self.s.data.household_room(room);
        self.s.data.rooms[hall].key != CAFE && self.larder(hall).is_some()
    }

    /// The home's stove has the full supply it needs to cook. Homes off the
    /// grid cook on their own fire and always can.
    pub fn stove_live(&self, home: Id) -> bool {
        !self.on_home_circuit(home) || self.s.power.home_service() == Service::Normal
    }

    /// Every appliance in the home holding `room`, or `None` for a room that
    /// is not a Reach home.
    pub fn home_appliances(&self, room: Id) -> Option<Vec<Reading>> {
        if !self.on_home_circuit(room) {
            return None;
        }
        let d = &self.s.data;
        let hall = d.household_room(room);
        let grid = &self.s.power;
        let service = grid.home_service();
        let rooms: Vec<Id> = std::iter::once(hall).chain(d.home_annexes(hall)).collect();
        let awake = rooms.iter().find_map(|&r| {
            self.present[r].iter().copied().find(|&i| {
                d.people[i].machine.is_none() && !matches!(self.get(i).act, Sleep | Travel)
            })
        });
        let reading =
            |appliance: Appliance, running: Running, why: String, user: Option<Id>| Reading {
                appliance,
                running,
                watts: match running {
                    Running::Operating if service == Service::Reduced => appliance.watts() / 2,
                    Running::Operating => appliance.watts(),
                    _ => 0,
                },
                why,
                user,
            };
        let off = "The Workshop feeder is off, so no supply reaches the house.";
        let shed = "The feeder is on reduced supply; the heavy loads are kept off it.";

        let lights = match (service, awake) {
            (Service::Unavailable, Some(i)) => reading(
                Appliance::Lights,
                Running::Disconnected,
                format!("{} is home in the dark. {off}", d.people[i].name),
                Some(i),
            ),
            (Service::Unavailable, None) => {
                reading(Appliance::Lights, Running::Disconnected, off.into(), None)
            }
            (_, None) => reading(
                Appliance::Lights,
                Running::Idle,
                "Nobody is up at home.".into(),
                None,
            ),
            (_, Some(_)) if self.light() == Light::Day => reading(
                Appliance::Lights,
                Running::Idle,
                "Daylight; no lamps needed.".into(),
                None,
            ),
            (Service::Reduced, Some(i)) => reading(
                Appliance::Lights,
                Running::Operating,
                format!(
                    "Dimmed for {}: the feeder is on reduced supply.",
                    d.people[i].name
                ),
                Some(i),
            ),
            (_, Some(i)) => reading(
                Appliance::Lights,
                Running::Operating,
                format!("On for {}.", d.people[i].name),
                Some(i),
            ),
        };

        let (_, cold) = grid.cold_store(false);
        let fridge = match service {
            Service::Unavailable if cold => reading(
                Appliance::Fridge,
                Running::Disconnected,
                "Off, still holding cold behind a shut door.".into(),
                None,
            ),
            Service::Unavailable => reading(
                Appliance::Fridge,
                Running::Disconnected,
                "Off and warming; the food inside is ageing faster.".into(),
                None,
            ),
            _ if grid.home_warmth > 0 => reading(
                Appliance::Fridge,
                Running::Operating,
                "Pulling back down to cold after the outage.".into(),
                None,
            ),
            _ => reading(
                Appliance::Fridge,
                Running::Idle,
                "Cold; the compressor is resting.".into(),
                None,
            ),
        };

        let outside = self.weather().celsius;
        let inside = self.temperature(hall);
        let heater_state = self.heater_state(hall, outside).unwrap_or(Running::Idle);
        let heater = reading(
            Appliance::Heater,
            heater_state,
            match heater_state {
                Running::Disconnected => format!("{off} The hall is {inside}°C."),
                Running::LoadShed => format!("{shed} The hall is {inside}°C."),
                Running::Idle => format!("Idle at {inside}°C inside and {outside}°C outside."),
                Running::Operating => {
                    format!("Heating the hall. {inside}°C inside and {outside}°C outside.")
                }
            },
            None,
        );

        let cook = self.stove_cook(hall);
        let stove = match (service, cook) {
            (Service::Unavailable, _) => reading(
                Appliance::Stove,
                Running::Disconnected,
                "Cold. Nobody can cook here until the supply is back.".into(),
                None,
            ),
            (Service::Reduced, _) => reading(
                Appliance::Stove,
                Running::LoadShed,
                format!("{shed} Cooking waits."),
                None,
            ),
            (_, Some(i)) => {
                let verb = self.get(i).chore_run.map(|k| d.chores[k].verb.as_str());
                reading(
                    Appliance::Stove,
                    Running::Operating,
                    format!("{} is {}.", d.people[i].name, verb.unwrap_or("cooking")),
                    Some(i),
                )
            }
            _ => reading(
                Appliance::Stove,
                Running::Idle,
                "Off; nobody is cooking.".into(),
                None,
            ),
        };
        Some(vec![lights, fridge, heater, stove])
    }

    /// The supply has dropped: a pot on a Reach home's stove comes off it.
    /// The cook keeps the minutes already done and can take the pot up again
    /// once the stove is live, while the task is still fresh.
    pub(super) fn stop_unpowered_stoves(&mut self) {
        let now = self.s.clock.now;
        for i in 0..self.s.data.people.len() {
            let a = self.get(i);
            if a.act != Personal
                || a.end <= now
                || !a
                    .chore_run
                    .is_some_and(|k| self.s.data.chores[k].kind == "cook")
                || self.stove_live(a.room)
            {
                continue;
            }
            let (room, end) = (a.room, a.end);
            self.s.clock.queue.remove(&(end, i));
            self.break_off_because(i, Some("the stove lost power"));
            self.start(i, Wait, room, 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reach_home(sim: &Sim) -> Id {
        (0..sim.s.data.rooms.len())
            .find(|&room| {
                sim.on_home_circuit(room)
                    && sim.s.data.household_room(room) == room
                    && !sim.household(room).is_empty()
            })
            .expect("a lived-in Reach home")
    }

    fn state(readings: &[Reading], appliance: Appliance) -> Running {
        readings
            .iter()
            .find(|r| r.appliance == appliance)
            .unwrap()
            .running
    }

    #[test]
    fn a_feeder_cut_darkens_a_reach_home_but_not_an_off_grid_cottage() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.s.power.set_test_fuel(TANK);
        let home = reach_home(&sim);
        let cottage = (0..sim.s.data.rooms.len())
            .find(|&r| sim.s.data.rooms[r].key == "kitt-cottage-north")
            .expect("the Kittiwake cottage");
        assert!(!sim.on_home_circuit(cottage));
        assert!(sim.home_appliances(cottage).is_none());
        assert!(sim.stove_live(cottage));

        let powered = sim.home_appliances(home).unwrap();
        assert!(sim.stove_live(home));
        assert_ne!(state(&powered, Appliance::Stove), Running::Disconnected);
        assert_ne!(state(&powered, Appliance::Fridge), Running::Disconnected);

        sim.open_workshop_feeder();
        assert_eq!(sim.s.power.home_service(), Service::Unavailable);
        let cut = sim.home_appliances(home).unwrap();
        assert!(
            cut.iter()
                .all(|r| r.running == Running::Disconnected && r.watts == 0)
        );
        assert!(!sim.stove_live(home));
        assert!(sim.stove_live(cottage), "the cottage cooks on its own fire");
    }
}

#[cfg(test)]
mod thermal_tests {
    use super::*;

    #[test]
    fn room_heat_follows_feeder_loss_and_recovery_with_a_control_room() {
        let mut sim = Sim::new(42, VILLAGE);
        let room = |sim: &Sim, key| sim.s.data.rooms.iter().position(|r| r.key == key).unwrap();
        let tern = room(&sim, "reach-tern");
        let glass = room(&sim, "reach-glass");
        let cafe = room(&sim, CAFE);
        sim.s.clock.now = 600;
        sim.refresh_thermal();
        let control = sim.temperature(cafe);
        let supplied = sim.temperature(tern);
        assert_eq!(
            sim.room_heat(tern).unwrap().heater,
            Some(Running::Operating)
        );
        let normal = sim.s.power.clone();

        sim.open_workshop_feeder();
        sim.refresh_thermal();
        assert_eq!(
            sim.temperature(tern),
            supplied,
            "heat should not vanish at the cut"
        );
        sim.s.clock.now += 60;
        sim.refresh_thermal();
        for home in [tern, glass] {
            let heat = sim.room_heat(home).unwrap();
            assert_eq!(heat.heater, Some(Running::Disconnected));
            assert!(heat.celsius < sim.s.data.rooms[home].temperature);
            assert!(heat.celsius > sim.weather().celsius);
        }
        assert_eq!(sim.temperature(cafe), control);
        let cooled = sim.temperature(tern);

        sim.s.power = normal;
        sim.refresh_thermal();
        assert_eq!(sim.temperature(tern), cooled);
        sim.s.clock.now += 10;
        sim.refresh_thermal();
        assert!(sim.temperature(tern) > cooled);
        assert_eq!(sim.temperature(cafe), control);
    }
}
