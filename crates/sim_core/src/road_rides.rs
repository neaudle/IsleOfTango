//! Shared vehicles occupy one parking bay or one resident's active road leg.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoadRideKind {
    Atv,
    Motorcycle,
}

impl RoadRideKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Atv => "ATV",
            Self::Motorcycle => "motorcycle",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct RoadRide {
    pub kind: RoadRideKind,
    pub parked: Id,
    pub rider: Option<Id>,
    pub loaded: bool,
}

impl RoadRide {
    pub(super) fn opening(data: &Content) -> Vec<Self> {
        use RoadRideKind::*;
        [
            ("reach-market-walk", Motorcycle),
            ("reach-hall-yard", Motorcycle),
            ("reach-hill-path", Atv),
            ("reach-airstrip", Motorcycle),
            ("bay-pier-walk", Atv),
            ("alder-road-yard", Atv),
        ]
        .into_iter()
        .filter_map(|(key, kind)| {
            Some(Self {
                kind,
                parked: data.rooms.iter().position(|r| r.key == key && r.outdoor)?,
                rider: None,
                loaded: false,
            })
        })
        .collect()
    }

    pub(super) fn validate(fleet: &[Self], data: &Content, agents: &[Agent]) -> Result<(), String> {
        let mut riders = BTreeSet::new();
        for ride in fleet {
            if !data.rooms.get(ride.parked).is_some_and(|r| r.outdoor)
                || ride.rider.is_some_and(|i| {
                    !riders.insert(i)
                        || !agents.get(i).is_some_and(|a| {
                            a.act == Travel
                                && a.room == ride.parked
                                && a.crossing.is_none()
                                && a.target != a.room
                                && data.rooms.get(a.target).is_some_and(|r| r.outdoor)
                                && data.adjacent(a.room, a.target)
                        })
                })
            {
                return Err("invalid shared road vehicle custody".into());
            }
        }
        Ok(())
    }

    pub fn bay(self, data: &Content, slot: usize, room: Id) -> Waypoint {
        let [x, y, z] = data.anchor(room);
        [x + 3. + slot as f64 * 1.9, y - 3., z]
    }

    /// Walk out to the bay, climb on, ride the road, then step off at the far bay.
    pub fn pose(
        self,
        data: &Content,
        slot: usize,
        to: Id,
        progress: f64,
        minutes: f64,
    ) -> (Waypoint, f64, Waypoint, f64) {
        let leg = data.leg(self.parked, to);
        let edge = (1. / minutes).min(0.23);
        let t = ((progress - edge) / (1. - 2. * edge)).clamp(0., 1.);
        let (mut vehicle, heading) = leg.sample(t);
        let bay = self.bay(data, slot, self.parked);
        let anchor = data.anchor(self.parked);
        let merge = (1. - t.min(1. - t) * leg.length() / 20.).max(0.);
        for k in 0..3 {
            vehicle[k] += (bay[k] - anchor[k]) * merge;
        }
        let (room, walk) = if progress < edge {
            (self.parked, progress / edge)
        } else {
            (to, (1. - progress) / edge)
        };
        let anchor = data.anchor(room);
        let person = std::array::from_fn(|k| anchor[k] + (vehicle[k] - anchor[k]) * walk.min(1.));
        let seated = ((walk - 0.5) * 2.).clamp(0., 1.);
        (vehicle, heading, person, seated)
    }
}

impl Sim {
    pub fn road_rides(&self) -> &[RoadRide] {
        &self.s.road_rides
    }

    pub(crate) fn shared_ride(&self, i: Id) -> Option<(usize, RoadRide)> {
        self.road_rides()
            .iter()
            .copied()
            .enumerate()
            .find(|(_, ride)| ride.rider == Some(i))
    }

    pub(super) fn release_road_ride(&mut self, i: Id, arrival: Option<Id>) -> Option<RoadRideKind> {
        let (slot, ride) = self.shared_ride(i)?;
        self.s.road_rides[slot] = RoadRide {
            parked: arrival.unwrap_or(ride.parked),
            rider: None,
            loaded: false,
            ..ride
        };
        Some(ride.kind)
    }

    pub(super) fn choose_road_ride(
        &self,
        i: Id,
        here: Id,
        next: Id,
        plan: &Plan,
        access: &Access,
    ) -> Option<(usize, Minute, bool)> {
        let d = &self.s.data;
        let weather = self.weather();
        if access.mode != Mode::Foot
            || plan.peer.is_some()
            || d.ferry_between(here, next).is_some()
            || d.people[i].age < 18
            || !d.rooms[here].outdoor
            || !d.rooms[next].outdoor
            || self.get(i).order.is_some()
            || plan.act == Supply
            || weather.fog
            || weather.wind_kmh >= 50
        {
            return None;
        }
        let sections = d.approach(here, next);
        if sections.is_empty() || sections.iter().any(|&s| self.s.surfaces[s].worn != 0) {
            return None;
        }
        let paved = sections.iter().all(|&s| d.streets()[s].road);
        let metres = d.leg(here, next).length();
        let foot = self.paced_minutes(i, self.leg_minutes(here, next));
        let loaded = access.load.is_some();
        let rack_load = self.get(i).carried.is_some_and(|c| c.lifted != u64::MAX);
        self.road_rides()
            .iter()
            .enumerate()
            .filter(|(_, ride)| ride.parked == here && ride.rider.is_none())
            .filter_map(|(slot, ride)| {
                let speed = match ride.kind {
                    RoadRideKind::Atv if paved => 280.,
                    RoadRideKind::Atv if !weather.precip => 210.,
                    RoadRideKind::Motorcycle if paved && !loaded && !weather.precip => 390.,
                    _ => return None,
                };
                let minutes = (metres / speed).ceil() as Minute + 2;
                (metres >= 160. && minutes < foot).then_some((slot, minutes, rack_load))
            })
            .min_by_key(|&(_, minutes, _)| minutes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_atv_stays_with_its_rider_until_parked() {
        let mut sim = Sim::new(42, VILLAGE);
        let slot = sim
            .road_rides()
            .iter()
            .position(|ride| ride.kind == RoadRideKind::Atv)
            .unwrap();
        let here = sim.road_rides()[slot].parked;
        let to = sim
            .s
            .data
            .rooms
            .iter()
            .position(|room| room.key == "reach-airstrip")
            .unwrap();
        let i = sim
            .s
            .data
            .active_residents()
            .find(|p| p.machine.is_none())
            .unwrap()
            .id;
        let plan = Plan {
            act: Personal,
            to,
            visit: None,
            packed: None,
            peer: None,
            score: 0,
            errand: None,
            chore: None,
            why: None,
        };
        let mut available = None;
        for hour in 0..48 {
            sim.s.clock.now = hour * 60;
            let mut access = sim.access(i, here, to, Some(Personal)).unwrap();
            access.load = Some("a load for the rack");
            if sim.choose_road_ride(i, here, to, &plan, &access).is_some() {
                available = Some(access);
                break;
            }
        }
        let access = available
            .expect("the ATV can carry a load from Hill path to the airstrip in clear weather");
        sim.s.road_rides[slot].rider = Some(i);
        assert!(sim.choose_road_ride(i, here, to, &plan, &access).is_none());
        sim.release_road_ride(i, Some(to));
        assert_eq!(sim.road_rides()[slot].parked, to);
        assert_eq!(sim.road_rides()[slot].rider, None);
        assert!(sim.choose_road_ride(i, here, to, &plan, &access).is_none());
    }
}
