//! A road machine occupies one parking bay or one resident's active road leg.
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

const TANK_GRAMS: u32 = 4_000;
const TOP_UP_GRAMS: u32 = 300;
pub const REFUEL_MINUTES: Minute = 2;

fn full_tank() -> u32 {
    TANK_GRAMS
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoadRideFill {
    pub rider: Id,
    pub at: Minute,
    pub grams: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoadRide {
    pub kind: RoadRideKind,
    pub parked: Id,
    pub rider: Option<Id>,
    pub loaded: bool,
    #[serde(default)]
    pub owner: Option<Id>,
    #[serde(default = "full_tank")]
    pub fuel_grams: u32,
    #[serde(default)]
    pub last_fill: Option<RoadRideFill>,
    #[serde(default)]
    pub refueling: bool,
}

impl RoadRide {
    pub fn parked(kind: RoadRideKind, room: Id) -> Self {
        Self {
            kind,
            parked: room,
            rider: None,
            loaded: false,
            owner: None,
            fuel_grams: full_tank(),
            last_fill: None,
            refueling: false,
        }
    }

    pub(super) fn opening(data: &Content) -> Vec<Self> {
        use RoadRideKind::*;
        let owners = [
            ("Rui Lane", "reach-market-walk", Motorcycle),
            ("Paz Moss", power::SITE, Atv),
        ];
        let shared = [
            ("reach-hill-path", Atv),
            ("bay-pier-walk", Atv),
            ("light-yard", Atv),
            ("alder-road-yard", Atv),
        ];
        owners
            .into_iter()
            .filter_map(|(name, key, kind)| {
                let person = data.active_residents().find(|p| p.name == name)?;
                let room = data.rooms.iter().position(|r| r.key == key && r.outdoor)?;
                Some(Self {
                    owner: Some(person.id),
                    ..Self::parked(kind, room)
                })
            })
            .chain(shared.into_iter().filter_map(|(key, kind)| {
                let room = data.rooms.iter().position(|r| r.key == key && r.outdoor)?;
                Some(Self::parked(kind, room))
            }))
            .collect()
    }

    pub fn fuel_capacity(self) -> u32 {
        TANK_GRAMS
    }

    fn leg_fuel(self, data: &Content, to: Id) -> u32 {
        let grams_per_km = match self.kind {
            RoadRideKind::Motorcycle => 28.,
            RoadRideKind::Atv => 55.,
        };
        (data.leg(self.parked, to).length() * grams_per_km / 1_000.).ceil() as u32
    }

    pub(super) fn validate(fleet: &[Self], data: &Content, agents: &[Agent]) -> Result<(), String> {
        let mut riders = BTreeSet::new();
        if fleet.iter().filter(|ride| ride.refueling).count() > 1 {
            return Err("multiple road vehicles claiming the Relay Yard fuel stop".into());
        }
        for ride in fleet {
            if !data.rooms.get(ride.parked).is_some_and(|r| r.outdoor)
                || ride.fuel_grams > TANK_GRAMS
                || ride.owner.is_some_and(|owner| owner >= agents.len())
                || ride
                    .last_fill
                    .is_some_and(|fill| fill.rider >= agents.len())
                || (ride.refueling
                    && !ride.rider.is_some_and(|i| {
                        agents.get(i).is_some_and(|a| {
                            data.rooms
                                .get(a.target)
                                .is_some_and(|r| r.key == power::SITE)
                                && a.end.saturating_sub(a.start) > REFUEL_MINUTES
                        })
                    }))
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
                return Err("invalid road vehicle state".into());
            }
        }
        Ok(())
    }

    pub fn bay(self, data: &Content, slot: usize, room: Id) -> (Waypoint, f64) {
        let parent = data.rooms[room].parent;
        let [x, y, z] = data.anchor(room);
        let heading = if parent != room && data.rooms[parent].outdoor {
            data.leg(room, parent).sample(0.02).1
        } else {
            0.
        };
        let (sin, cos) = heading.sin_cos();
        let side = if slot % 2 == 0 { 1. } else { -1. };
        let along = 4. + (slot / 2) as f64 * 3.;
        let across = 5. * side;
        (
            [
                x + cos * along - sin * across,
                y + sin * along + cos * across,
                z,
            ],
            heading,
        )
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
        let (arrival_bay, arrival_heading) = self.bay(data, slot, to);
        let travel = minutes
            - if self.refueling {
                REFUEL_MINUTES as f64
            } else {
                0.
            };
        let elapsed = progress * minutes;
        let service_side = [arrival_bay[0] + 1., arrival_bay[1], arrival_bay[2]];
        if self.refueling && elapsed >= travel {
            let exit = ((elapsed - (minutes - 0.5)) / 0.5).clamp(0., 1.);
            let anchor = data.anchor(to);
            let person =
                std::array::from_fn(|k| service_side[k] + (anchor[k] - service_side[k]) * exit);
            return (arrival_bay, arrival_heading, person, 0.);
        }
        let leg = data.leg(self.parked, to);
        let progress = elapsed / travel;
        let edge = (0.5 / travel).min(0.23);
        let t = ((progress - edge) / (1. - 2. * edge)).clamp(0., 1.);
        let (mut vehicle, heading) = leg.sample(t);
        let (departure_bay, departure_heading) = self.bay(data, slot, self.parked);
        let (room, bay, walk) = if t < 0.5 {
            (self.parked, departure_bay, progress / edge)
        } else {
            (to, arrival_bay, (1. - progress) / edge)
        };
        let anchor = data.anchor(room);
        let from_anchor = t.min(1. - t) * leg.length();
        let merge = (1. - from_anchor / 20.).max(0.);
        for k in 0..3 {
            vehicle[k] += (bay[k] - anchor[k]) * merge;
        }
        let bay_heading = if room == to {
            arrival_heading
        } else {
            departure_heading
        };
        let turn = bay_heading - heading;
        let heading = heading + turn.sin().atan2(turn.cos()) * merge;
        let end = if room == to && self.refueling {
            service_side
        } else {
            anchor
        };
        let person = std::array::from_fn(|k| end[k] + (vehicle[k] - end[k]) * walk.min(1.));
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

    pub(super) fn release_road_ride(&mut self, i: Id, arrival: Option<Id>) -> Option<usize> {
        let (slot, mut ride) = self.shared_ride(i)?;
        if let Some(to) = arrival {
            ride.fuel_grams = ride
                .fuel_grams
                .saturating_sub(ride.leg_fuel(&self.s.data, to));
            ride.parked = to;
        }
        ride.rider = None;
        ride.loaded = false;
        ride.refueling = false;
        self.s.road_rides[slot] = ride;
        Some(slot)
    }

    pub(super) fn wants_road_fuel(&self, slot: usize, to: Id) -> bool {
        let ride = self.road_rides()[slot];
        let after_leg = ride
            .fuel_grams
            .saturating_sub(ride.leg_fuel(&self.s.data, to));
        self.s.data.rooms[to].key == power::SITE
            && TANK_GRAMS - after_leg >= TOP_UP_GRAMS
            && self.s.power.road_fuel_grams() > 0
            && !self.road_rides().iter().any(|ride| ride.refueling)
    }

    pub(super) fn fill_road_ride(&mut self, slot: usize, i: Id) {
        let ride = &mut self.s.road_rides[slot];
        let grams = self
            .s
            .power
            .dispense_road_fuel(TANK_GRAMS - ride.fuel_grams);
        if grams == 0 {
            return;
        }
        ride.fuel_grams += grams;
        ride.last_fill = Some(RoadRideFill {
            rider: i,
            at: self.s.clock.now,
            grams,
        });
        let detail = format!(
            "Added {:.2} kg of petrol to the {} at Relay Yard",
            grams as f64 / 1_000.,
            ride.kind.name()
        );
        self.log(
            i,
            "road",
            "refueled",
            None,
            detail,
            Payload::RoadRefuel {
                vehicle: slot,
                grams,
            },
            vec![],
        );
    }

    pub(super) fn choose_road_ride(
        &self,
        i: Id,
        here: Id,
        next: Id,
        plan: &Plan,
        access: &Access,
    ) -> Option<(usize, Minute)> {
        let d = &self.s.data;
        let weather = self.weather();
        if access.mode != Mode::Foot
            || plan.peer.is_some()
            || d.ferry_between(here, next).is_some()
            || d.rooms[here].town != d.rooms[next].town
            || d.people[i].age < 18
            || d.people[i].machine.is_some()
            || d.people[i].needs_step_free_path
            || !d.rooms[here].outdoor
            || !d.rooms[next].outdoor
            || self.driving_freight(i, here, next)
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
        self.road_rides()
            .iter()
            .enumerate()
            .filter(|(_, ride)| {
                ride.parked == here
                    && ride.rider.is_none()
                    && ride.owner.is_none_or(|owner| owner == i)
                    && ride.fuel_grams >= ride.leg_fuel(d, next)
            })
            .filter_map(|(slot, ride)| {
                let speed = match ride.kind {
                    RoadRideKind::Atv if paved => 280.,
                    RoadRideKind::Atv if !weather.precip => 210.,
                    RoadRideKind::Motorcycle if paved && !loaded && !weather.precip => 390.,
                    _ => return None,
                };
                let minutes = (metres / speed).ceil() as Minute + 1;
                (metres >= 160. && minutes < foot).then_some((slot, minutes))
            })
            .min_by_key(|&(slot, minutes)| (self.road_rides()[slot].owner.is_none(), minutes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_relay_commutes_park_owned_machines_and_draw_real_fuel() {
        let mut sim = Sim::new(42, ISLAND);
        sim.event_capture = Some(crate::events::EventCapture {
            filter: |e| {
                e.detail.starts_with("parked their ")
                    || matches!(e.payload, Payload::RoadRefuel { .. })
            },
            captured: Vec::new(),
            last: sim.s.stats.events,
        });
        let owners: Vec<_> = sim
            .road_rides()
            .iter()
            .filter_map(|ride| ride.owner)
            .collect();
        assert_eq!(owners.len(), 2);
        for day in 1..=14 {
            sim.advance(day * 1440);
            let events = &sim.event_capture.as_ref().unwrap().captured;
            if owners.iter().all(|&owner| {
                events
                    .iter()
                    .any(|event| event.actor == owner && event.detail.starts_with("parked their "))
            }) && events
                .iter()
                .any(|event| matches!(event.payload, Payload::RoadRefuel { .. }))
            {
                break;
            }
        }
        let events = &sim.event_capture.as_ref().unwrap().captured;
        for owner in owners {
            let parked = events
                .iter()
                .find(|event| event.actor == owner && event.detail.starts_with("parked their "))
                .unwrap_or_else(|| panic!("{} never parked an owned machine", sim.name(owner)));
            eprintln!(
                "Minute {} · {} {}",
                parked.time,
                sim.name(owner),
                parked.detail
            );
        }
        let fill = events
            .iter()
            .find(|event| matches!(event.payload, Payload::RoadRefuel { .. }))
            .expect("an ordinary trip reached the yard with a low tank");
        assert_eq!(sim.s.data.rooms[fill.room].key, power::SITE);
        eprintln!(
            "Minute {} · {} {}",
            fill.time,
            sim.name(fill.actor),
            fill.detail
        );

        let Payload::RoadRefuel { vehicle, grams } = fill.payload else {
            unreachable!()
        };
        assert!(grams >= TOP_UP_GRAMS);

        // The same Relay approach to a depleted depot leaves the tank low.
        let mut control = Sim::new(42, ISLAND);
        let relay = fill.room;
        let from = control.s.data.rooms[relay].parent;
        control.s.road_rides[vehicle].parked = from;
        control.s.road_rides[vehicle].fuel_grams = TANK_GRAMS - TOP_UP_GRAMS;
        assert!(control.wants_road_fuel(vehicle, relay));
        control.s.power.dispense_road_fuel(u32::MAX);
        assert!(!control.wants_road_fuel(vehicle, relay));
    }

    #[test]
    fn a_shared_atv_stays_with_its_rider_until_parked() {
        let mut sim = Sim::new(42, VILLAGE);
        let slot = sim
            .road_rides()
            .iter()
            .position(|ride| ride.kind == RoadRideKind::Atv && ride.owner.is_none())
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
