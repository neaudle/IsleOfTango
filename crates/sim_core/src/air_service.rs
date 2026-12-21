//! The Reach freight shuttle exchanges stock with a mainland depot.
use super::*;

const DAY: u64 = 1440;
const DISPATCH: u64 = 10 * 60;

#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct AirService {
    pub dispatched: Option<u64>,
    pub held: bool,
    pub unloaded: usize,
    pub returned: usize,
}

impl AirService {
    pub const LOAD: usize = 4;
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
            dispatch
        } else if self.s.air_service.dispatched == Some(dispatch) && !self.s.air_service.held {
            [12, 50]
                .into_iter()
                .map(|offset| dispatch + offset)
                .find(|&time| time > now)
                .unwrap_or(dispatch + DAY)
        } else {
            dispatch + DAY
        }
    }

    pub(super) fn run_air_service(&mut self) {
        let Some((shelf, item)) = self.air_freight_shelf() else {
            return;
        };
        let now = self.s.clock.now;
        match now % DAY {
            DISPATCH => {
                let weather = self.weather();
                self.s.air_service = AirService {
                    dispatched: Some(now),
                    held: weather.fog || weather.wind_kmh >= 45,
                    ..Default::default()
                };
            }
            minute if minute == DISPATCH + 12 => {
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
            }
            _ => {
                self.s.air_service.returned = AirService::LOAD - self.s.air_service.unloaded;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
