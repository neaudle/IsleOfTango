//! The Reach freight shuttle exchanges stock with a mainland depot.
use super::*;

const DAY: u64 = 1440;
const DISPATCH: u64 = 10 * 60;
const RETRY: u64 = 14 * 60 + 59;
const APPROACH: u64 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AirDisruption {
    #[default]
    None,
    Delayed,
    Diverted,
    Incident,
}

#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct AirService {
    pub dispatched: Option<u64>,
    pub held: bool,
    #[serde(default)]
    pub disruption: AirDisruption,
    #[serde(default)]
    response: Option<u64>,
    #[serde(default)]
    event: Option<u64>,
    pub unloaded: usize,
    pub returned: usize,
}

impl AirService {
    pub const LOAD: usize = 4;
    pub const RETRY_MINUTE: u64 = RETRY;

    pub fn responding(self) -> bool {
        self.response.is_some()
    }

    pub fn disruption(self) -> AirDisruption {
        if self.held && self.disruption == AirDisruption::None {
            AirDisruption::Delayed
        } else {
            self.disruption
        }
    }
}

impl Sim {
    fn air_freight_shelf(&self) -> Option<(Id, Id)> {
        let data = &self.s.data;
        Some((
            data.containers
                .iter()
                .position(|c| c.key == "reach-air-freight")?,
            data.items.iter().position(|i| i.key == "rye-flour")?,
        ))
    }

    /// Current flight and the freight still waiting for pickup at the strip.
    pub fn air_service(&self) -> Option<(AirService, usize)> {
        let (shelf, item) = self.air_freight_shelf()?;
        Some((
            self.s.air_service,
            self.s.container_inventory[shelf][item].count,
        ))
    }

    pub(super) fn air_service_deadline(&self) -> u64 {
        let now = self.s.clock.now;
        let dispatch = now / DAY * DAY + DISPATCH;
        if now < dispatch {
            return dispatch;
        }
        let flight = self.s.air_service;
        let retry = dispatch + RETRY - DISPATCH;
        if now < retry
            && flight.dispatched == Some(dispatch)
            && flight.disruption() == AirDisruption::Delayed
        {
            return retry;
        }
        if let Some(start) = flight.dispatched
            && start >= dispatch
            && flight.disruption() == AirDisruption::None
        {
            return [APPROACH, 12, 50]
                .into_iter()
                .map(|offset| start + offset)
                .find(|&time| time > now)
                .unwrap_or(dispatch + DAY);
        }
        if flight.disruption() == AirDisruption::Diverted
            && let Some(start) = flight.dispatched
            && start >= dispatch
            && now < start + 50
        {
            return start + 50;
        }
        dispatch + DAY
    }

    fn air_weather_hazard(&self) -> bool {
        let weather = self.weather();
        weather.fog || weather.wind_kmh >= 45
    }

    fn airstrip_staff(&self) -> Option<(Id, Id)> {
        let (shelf, _) = self.air_freight_shelf()?;
        let room = self.s.data.containers[shelf].room?;
        self.active_residents()
            .find(|p| self.s.data.rooms[p.job].key == "reach-airstrip")
            .map(|p| (p.id, room))
    }

    fn air_note(&mut self, kind: &str, detail: String) {
        if let Some((staff, room)) = self.airstrip_staff() {
            let event = self.log(
                staff,
                "air service",
                kind,
                None,
                detail,
                Payload::AirService { room },
                self.s.air_service.event.into_iter().collect(),
            );
            self.s.air_service.event = Some(event);
        }
    }

    pub(super) fn continue_air_response(&mut self, person: Id) -> bool {
        let flight = self.s.air_service;
        if flight.disruption() != AirDisruption::Incident
            || flight.response.is_some()
            || !flight
                .dispatched
                .is_some_and(|start| self.s.clock.now < start / DAY * DAY + DAY + DISPATCH)
        {
            return false;
        }
        let Some((staff, room)) = self.airstrip_staff() else {
            return false;
        };
        if person != staff {
            return false;
        }
        if self.get(person).room != room {
            self.run_plan(
                person,
                Plan {
                    act: Wait,
                    to: room,
                    score: 0,
                    peer: None,
                    packed: None,
                    visit: None,
                    errand: None,
                    chore: None,
                    why: None,
                },
            );
            return self.get(person).end > self.s.clock.now;
        }
        self.start(person, Wait, room, 25);
        self.s.air_service.response = Some(self.s.clock.now);
        self.air_note(
            "response",
            format!(
                "{} reached the strip and is keeping it clear for the response.",
                self.s.data.people[person].name
            ),
        );
        true
    }

    pub(super) fn run_air_service(&mut self) {
        let Some((shelf, item)) = self.air_freight_shelf() else {
            return;
        };
        let now = self.s.clock.now;
        let minute = now % DAY;
        if minute == DISPATCH || minute == RETRY {
            if minute == DISPATCH {
                self.s.air_service = AirService::default();
            }
            if self.air_weather_hazard() {
                if minute == DISPATCH {
                    self.s.air_service.dispatched = Some(now);
                }
                self.s.air_service.held = true;
                self.s.air_service.disruption = AirDisruption::Delayed;
                self.air_note("delayed", if minute == DISPATCH {
                    "Fog or wind held the freight shuttle at the mainland depot. The flour will miss its morning delivery."
                } else {
                    "The weather held through the second departure window. The flour stayed at the mainland depot."
                }.into());
            } else {
                self.s.air_service.dispatched = Some(now);
                self.s.air_service.held = false;
                self.s.air_service.disruption = AirDisruption::None;
            }
            return;
        }
        let Some(start) = self.s.air_service.dispatched else {
            return;
        };
        match now - start {
            APPROACH => {
                if self.air_weather_hazard() {
                    self.s.air_service.disruption = AirDisruption::Diverted;
                    self.air_note("diverted", "The freight shuttle turned back from Reach. Its flour will go back to the mainland depot.".into());
                } else if draw(self.s.seed, 87139, start) % 4096 == 0 {
                    // A fictional accident is an independent, rare outcome of a clear approach.
                    self.s.air_service.disruption = AirDisruption::Incident;
                    self.air_note("incident", "An accident closed the Reach runway. The freight did not arrive and the strip crew was called.".into());
                }
            }
            12 => {
                let occupied: usize = self.s.container_inventory[shelf]
                    .iter()
                    .map(|s| s.count)
                    .sum();
                let space = self.s.data.containers[shelf]
                    .capacity
                    .saturating_sub(occupied);
                let unloaded = AirService::LOAD.min(space);
                self.s.container_inventory[shelf][item].count += unloaded;
                self.s.air_service.unloaded = unloaded;
                if self.s.air_service.event.is_some() {
                    self.air_note("landed", format!("The delayed freight shuttle reached Reach and unloaded {unloaded} sacks of rye flour."));
                }
            }
            50 => {
                self.s.air_service.returned = AirService::LOAD - self.s.air_service.unloaded;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheduled_weather_and_rare_incident_keep_distinct_outcomes() {
        for (seed, until, expected, cargo) in [
            (42, DISPATCH + 50, AirDisruption::None, (3, 1)),
            (16, RETRY + 50, AirDisruption::None, (3, 1)),
            (0, RETRY + 50, AirDisruption::Delayed, (0, 0)),
            (2, RETRY + 50, AirDisruption::Diverted, (0, 4)),
            // This approach has the rare draw but is diverted by weather first.
            (36105, RETRY + 50, AirDisruption::Diverted, (0, 4)),
            (206, DISPATCH + 50, AirDisruption::Incident, (0, 0)),
        ] {
            let mut sim = Sim::new(seed, VILLAGE);
            sim.advance(until);
            let (flight, _) = sim.air_service().unwrap();
            assert_eq!(flight.disruption(), expected, "seed {seed}");
            assert_eq!((flight.unloaded, flight.returned), cargo, "seed {seed}");
        }
    }

    #[test]
    fn scheduled_freight_reaches_the_shelf_and_returns_the_excess() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.advance(DISPATCH + 11);
        let (flight, stock) = sim.air_service().unwrap();
        assert_eq!(flight.dispatched, Some(DISPATCH));
        assert!(!flight.held);
        assert_eq!(stock, 0);
        sim.advance(DISPATCH + 12);
        let (flight, stock) = sim.air_service().unwrap();
        assert_eq!(stock, 3);
        assert_eq!(flight.unloaded, stock);
        assert_eq!(flight.returned, 0);
        sim.advance(DISPATCH + 50);
        assert_eq!(
            sim.air_service().unwrap().0.returned,
            AirService::LOAD - stock
        );
        sim.advance(2 * DAY + DISPATCH + 50);
        let (flight, stock_after_hold) = sim.air_service().unwrap();
        assert!(flight.held);
        assert_eq!(flight.dispatched, Some(2 * DAY + DISPATCH));
        assert_eq!((flight.unloaded, flight.returned), (0, 0));
        assert_eq!(stock_after_hold, stock);
    }
}
