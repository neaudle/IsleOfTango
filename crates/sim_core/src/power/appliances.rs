//! The appliances in a Reach home: lamps, the fridge, a wall heater and the
//! electric stove. Reach homes hang off the Workshop feeder, the same line
//! whose supply already keeps their fridges cold, so one feeder state decides
//! all four. Nothing here keeps its own on/off flag: each reading is worked
//! out from the feeder, who is home and what they are doing, the daylight,
//! the weather and the two thermal lags the grid already settles (the
//! fridge's warmth and the house's chill). Preview shows these readings; it
//! never decides them.
//!
//! What the appliances change in the world:
//! - the stove: a cook chore is only offered while the stove has full supply,
//!   and a pot on the stove when the supply drops is broken off (`chores.rs`);
//! - the heater: without it on a cold day the house cools towards the
//!   weather (`Sim::temperature`), and residents at home feel that cold;
//! - the fridge: unchanged, the larder lots warm while it is off (`power.rs`).
//!
//! The feeder's fuel allowance is still a fixed share, so these loads explain
//! what the supply is doing in the house; they do not yet change how fast the
//! generator burns fuel.

use super::*;

/// Outdoor temperature below which a home heater holds the room's own
/// temperature. Above it the house keeps warm without help.
pub const HEAT_BELOW: i32 = 14;
/// Minutes without heat for an unheated house to fall halfway to the
/// weather, and for a heater back on to win it back.
pub const HOME_COOL: Minute = 120;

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

    /// Minutes of heat the house has lost, up to `HOME_COOL`.
    pub fn home_chill(&self) -> Minute {
        self.home_chill
    }
}

/// Track how long Reach homes have gone without heat. A house loses heat
/// only when it needs heating and the heater cannot run; it wins it back at
/// the same rate once the heater runs or the weather turns mild.
pub(super) fn settle_chill(chill: &mut Minute, heated: bool, elapsed: Minute) {
    *chill = if heated {
        chill.saturating_sub(elapsed)
    } else {
        (*chill + elapsed).min(HOME_COOL)
    };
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

    /// The heaters can run: the feeder gives full supply, or nobody needs heat.
    pub(super) fn homes_heated(&self) -> bool {
        self.s.power.home_service() == Service::Normal || self.weather().celsius >= HEAT_BELOW
    }

    /// An indoor room in a Reach home that has lost heat: part of the way
    /// from its own temperature towards the weather outside.
    pub(crate) fn chilled_home_temperature(&self, room: Id, own: i32) -> i32 {
        let chill = self.s.power.home_chill;
        if chill == 0 || !self.on_home_circuit(room) {
            return own;
        }
        let outside = self.weather().celsius;
        let gap = (own - outside).max(0) as i64;
        own - (gap * chill as i64 / (2 * HOME_COOL as i64)) as i32
    }

    /// The resident cooking at this home's stove now, if any.
    fn cook_at(&self, hall: Id) -> Option<Id> {
        self.household(hall).into_iter().find(|&i| {
            let a = self.get(i);
            a.room == hall
                && a.act == Personal
                && a.chore_run
                    .is_some_and(|k| self.s.data.chores[k].kind == "cook")
        })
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
        let needed = outside < HEAT_BELOW;
        let heater = match service {
            Service::Unavailable if needed => reading(
                Appliance::Heater,
                Running::Disconnected,
                format!("{outside}°C outside; the house is at {inside}°C with no heat."),
                None,
            ),
            Service::Unavailable => reading(
                Appliance::Heater,
                Running::Disconnected,
                format!("Off, but {outside}°C outside keeps the house warm enough."),
                None,
            ),
            _ if !needed => reading(
                Appliance::Heater,
                Running::Idle,
                format!("{outside}°C outside; no heat needed."),
                None,
            ),
            Service::Reduced => reading(
                Appliance::Heater,
                Running::LoadShed,
                format!("{shed} The house is at {inside}°C."),
                None,
            ),
            _ if grid.home_chill > 0 => reading(
                Appliance::Heater,
                Running::Operating,
                format!("Warming the house back up: {inside}°C, {outside}°C outside."),
                None,
            ),
            _ => reading(
                Appliance::Heater,
                Running::Operating,
                format!("Holding {inside}°C against {outside}°C outside."),
                None,
            ),
        };

        let cook = self.cook_at(hall);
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

    #[test]
    fn an_unheated_house_cools_towards_the_weather_and_warms_back() {
        let mut sim = Sim::new(42, VILLAGE);
        let home = reach_home(&sim);
        let own = sim.s.data.rooms[home].temperature;
        let outside = sim.weather().celsius;
        assert!(outside < own, "a winter start");
        assert_eq!(sim.temperature(home), own);
        let mut chill = 0;
        settle_chill(&mut chill, false, 60);
        sim.s.power.home_chill = chill;
        let half = sim.temperature(home);
        assert!(half < own && half > outside);
        settle_chill(&mut chill, false, 600);
        assert_eq!(chill, HOME_COOL);
        sim.s.power.home_chill = chill;
        assert!(sim.temperature(home) < half);
        settle_chill(&mut chill, true, HOME_COOL);
        sim.s.power.home_chill = chill;
        assert_eq!(sim.temperature(home), own);
    }
}
