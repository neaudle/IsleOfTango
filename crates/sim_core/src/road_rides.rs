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
/// The last part of a fuel stop: wheel the machine off the pump to its bay.
const WHEEL_MINUTES: f64 = 0.6;
/// Share of a walk-up or step-off spent walking; the rest is the climb.
const REACH: f64 = 0.6;
/// A rider stands this far off the machine's left flank to climb on.
const FLANK: f64 = 0.65;

/// Relay Yard's one shared petrol dispenser, as offsets from the yard's
/// anchor in metres (east, north). It stands in the yard's quiet north-east
/// corner: 8.6 m north of the generator pad's edge, 5 m clear of the route
/// east to the battery shed and well away from the cable stand on the west
/// side and the yard's parking row (`YARD_ROW`). A machine pulls up along its
/// front facing east, and the rider stands between tank and cabinet by the
/// crank.
const PUMP: [f64; 2] = [6., 8.6];
const PUMP_BAY: [f64; 2] = [6., 5.6];
const PUMP_STAND: [f64; 2] = [5.75, 7.3];
/// The west end of Relay Yard's parking row; each slot is 2.4 m further east.
const YARD_ROW: [f64; 2] = [-13., 6.5];

/// Where the Relay Yard fuel stop is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FuelStop {
    pub room: Id,
    /// The foot of the dispenser cabinet.
    pub pump: Waypoint,
    /// The way the cabinet's dial and drip tray face.
    pub pump_facing: f64,
    /// Where a machine stands while it is filled, and the way it points.
    pub bay: Waypoint,
    pub heading: f64,
    /// Where the rider stands to crank and hold the nozzle.
    pub stand: Waypoint,
}

pub fn fuel_stop(data: &Content) -> Option<FuelStop> {
    let room = data.rooms.iter().position(|r| r.key == power::SITE)?;
    let [x, y, z] = data.anchor(room);
    let at = |[dx, dy]: [f64; 2]| [x + dx, y + dy, z];
    Some(FuelStop {
        room,
        pump: at(PUMP),
        pump_facing: -std::f64::consts::FRAC_PI_2,
        bay: at(PUMP_BAY),
        heading: 0.,
        stand: at(PUMP_STAND),
    })
}

/// What a rider's body is doing on one road leg.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RidePhase {
    /// On foot, to or from the machine.
    Walking,
    /// Swinging a leg over and settling onto the seat.
    Mounting,
    Riding,
    /// Swinging a leg back over and standing clear.
    Dismounting,
    /// Cranking the Relay Yard pump with the nozzle in the tank.
    Fueling,
    /// Wheeling the filled machine off the pump to its parking bay.
    Wheeling,
}

/// One instant of a road leg: the machine and the rider's body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiderPose {
    pub vehicle: Waypoint,
    pub heading: f64,
    pub person: Waypoint,
    /// The way the rider's body faces.
    pub facing: f64,
    /// 0 standing, 1 on the seat.
    pub seated: f64,
    pub phase: RidePhase,
    /// How far through the phase, 0 to 1.
    pub phase_t: f64,
}

fn lerp(a: Waypoint, b: Waypoint, t: f64) -> Waypoint {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn toward(from: Waypoint, to: Waypoint, otherwise: f64) -> f64 {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    if dx.hypot(dy) < 1e-6 {
        otherwise
    } else {
        dy.atan2(dx)
    }
}

fn turn(from: f64, to: f64, t: f64) -> f64 {
    let d = to - from;
    from + d.sin().atan2(d.cos()) * t.clamp(0., 1.)
}

fn flank(vehicle: Waypoint, heading: f64) -> Waypoint {
    let (sin, cos) = heading.sin_cos();
    [
        vehicle[0] - sin * FLANK,
        vehicle[1] + cos * FLANK,
        vehicle[2],
    ]
}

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
        if data.rooms[room].key == power::SITE {
            // Relay Yard parks in one row along its north edge, west of the
            // pump and nose toward the exit, so no machine stands on the
            // generator pad or in the cable stand's haul.
            let [x, y, z] = data.anchor(room);
            let [dx, dy] = YARD_ROW;
            return (
                [x + dx + slot as f64 * 2.4, y + dy, z],
                -std::f64::consts::FRAC_PI_2,
            );
        }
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

    /// The machine and its rider at one instant; see `rider_pose`.
    pub fn pose(
        self,
        data: &Content,
        slot: usize,
        to: Id,
        progress: f64,
        minutes: f64,
    ) -> (Waypoint, f64, Waypoint, f64) {
        let p = self.rider_pose(data, slot, to, progress, minutes);
        (p.vehicle, p.heading, p.person, p.seated)
    }

    /// Walk out to the bay, climb on from the left, ride the road, then step
    /// off at the far bay. A fuel stop pulls up at the Relay Yard pump
    /// instead, cranks the tank full and wheels the machine to its bay.
    pub fn rider_pose(
        self,
        data: &Content,
        slot: usize,
        to: Id,
        progress: f64,
        minutes: f64,
    ) -> RiderPose {
        let fuel = if self.refueling {
            REFUEL_MINUTES as f64
        } else {
            0.
        };
        let travel = (minutes - fuel).max(0.01);
        let elapsed = progress * minutes;
        let (slot_bay, slot_heading) = self.bay(data, slot, to);
        let stop = fuel_stop(data).filter(|stop| self.refueling && stop.room == to);
        let (arrival_bay, arrival_heading) = match stop {
            Some(stop) => (stop.bay, stop.heading),
            None => (slot_bay, slot_heading),
        };
        let stand = stop.map_or(
            [arrival_bay[0] + 1., arrival_bay[1], arrival_bay[2]],
            |stop| stop.stand,
        );
        if self.refueling && elapsed >= travel {
            let into = elapsed - travel;
            let filling = (fuel - WHEEL_MINUTES).max(0.);
            if into < filling {
                let facing = stop.map_or(arrival_heading, |stop| toward(stand, stop.pump, 0.));
                return RiderPose {
                    vehicle: arrival_bay,
                    heading: arrival_heading,
                    person: stand,
                    facing,
                    seated: 0.,
                    phase: RidePhase::Fueling,
                    phase_t: into / filling,
                };
            }
            let u = ((into - filling) / (fuel - filling).max(0.01)).clamp(0., 1.);
            let push = (u / 0.7).min(1.);
            let line = toward(arrival_bay, slot_bay, arrival_heading);
            let vehicle = lerp(arrival_bay, slot_bay, smooth(push));
            let heading = if push < 0.2 {
                turn(arrival_heading, line, push / 0.2)
            } else {
                turn(line, slot_heading, (push - 0.8) / 0.2)
            };
            if push < 1. {
                let person = if push < 0.1 {
                    lerp(stand, flank(vehicle, heading), push / 0.1)
                } else {
                    flank(vehicle, heading)
                };
                return RiderPose {
                    vehicle,
                    heading,
                    person,
                    facing: heading,
                    seated: 0.,
                    phase: RidePhase::Wheeling,
                    phase_t: push,
                };
            }
            let off = flank(slot_bay, slot_heading);
            let anchor = data.anchor(to);
            return RiderPose {
                vehicle: slot_bay,
                heading: slot_heading,
                person: lerp(off, anchor, (u - 0.7) / 0.3),
                facing: toward(off, anchor, slot_heading),
                seated: 0.,
                phase: RidePhase::Walking,
                phase_t: (u - 0.7) / 0.3,
            };
        }
        let leg = data.leg(self.parked, to);
        let progress = (elapsed / travel).min(1.);
        let edge = (0.5 / travel).min(0.23);
        let t = ((progress - edge) / (1. - 2. * edge)).clamp(0., 1.);
        let (mut vehicle, heading) = leg.sample(t);
        let (departure_bay, departure_heading) = self.bay(data, slot, self.parked);
        let leaving = t < 0.5;
        let (room, bay, walk) = if leaving {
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
        let bay_heading = if leaving {
            departure_heading
        } else {
            arrival_heading
        };
        let heading = turn(heading, bay_heading, merge);
        if walk >= 1. {
            return RiderPose {
                vehicle,
                heading,
                person: vehicle,
                facing: heading,
                seated: 1.,
                phase: RidePhase::Riding,
                phase_t: t,
            };
        }
        let end = if !leaving && self.refueling {
            stand
        } else {
            anchor
        };
        let side = flank(vehicle, heading);
        if walk >= REACH {
            let climb = (walk - REACH) / (1. - REACH);
            return RiderPose {
                vehicle,
                heading,
                person: lerp(side, vehicle, smooth(climb)),
                facing: heading,
                seated: smooth(climb),
                phase: if leaving {
                    RidePhase::Mounting
                } else {
                    RidePhase::Dismounting
                },
                phase_t: if leaving { climb } else { 1. - climb },
            };
        }
        let step = walk / REACH;
        RiderPose {
            vehicle,
            heading,
            person: lerp(end, side, step),
            facing: if leaving {
                toward(end, side, heading)
            } else {
                toward(side, end, heading)
            },
            seated: 0.,
            phase: RidePhase::Walking,
            phase_t: if leaving { step } else { 1. - step },
        }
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
            || self.clinic_recovery_pending(i)
            || matches!(self.clinic_role(i), Some(ClinicRole::Escort))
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
            .filter(|(slot, ride)| {
                ride.parked == here
                    && ride.rider.is_none()
                    && !self.ride_awaiting_pickup(*slot)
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
    fn a_fuel_stop_pulls_up_at_the_pump_then_wheels_to_the_bay() {
        let sim = Sim::new(42, ISLAND);
        let data = &sim.s.data;
        let stop = fuel_stop(data).expect("Relay Yard has a fuel stop");
        let yard = stop.room;
        // The pump keeps clear of every parking bay in the yard.
        for slot in 0..sim.road_rides().len() {
            let (bay, _) = sim.road_rides()[slot].bay(data, slot, yard);
            let gap = (bay[0] - stop.bay[0]).hypot(bay[1] - stop.bay[1]);
            assert!(gap >= 4., "bay {slot} is {gap:.1} m from the pump");
        }
        let (slot, mut ride) = sim
            .road_rides()
            .iter()
            .copied()
            .enumerate()
            .find(|(_, ride)| ride.owner.is_some())
            .unwrap();
        ride.parked = data.rooms[yard].parent;
        ride.refueling = true;
        let minutes = 8.;
        let steps = 2_000;
        let mut last = ride.rider_pose(data, slot, yard, 0., minutes);
        let mut phases = vec![last.phase];
        for step in 1..=steps {
            let pose = ride.rider_pose(data, slot, yard, step as f64 / steps as f64, minutes);
            let moved = |a: Waypoint, b: Waypoint| (a[0] - b[0]).hypot(a[1] - b[1]);
            assert!(
                moved(pose.person, last.person) < 2.,
                "rider jumped at step {step}"
            );
            assert!(
                moved(pose.vehicle, last.vehicle) < 2.,
                "machine jumped at step {step}"
            );
            if pose.phase == RidePhase::Fueling {
                assert_eq!(pose.vehicle, stop.bay);
                assert_eq!(pose.person, stop.stand);
                assert_eq!(pose.seated, 0.);
            }
            if phases.last() != Some(&pose.phase) {
                phases.push(pose.phase);
            }
            last = pose;
        }
        use RidePhase::*;
        assert_eq!(
            phases,
            [
                Walking,
                Mounting,
                Riding,
                Dismounting,
                Walking,
                Fueling,
                Wheeling,
                Walking
            ]
        );
        let anchor = data.anchor(yard);
        assert!((last.person[0] - anchor[0]).hypot(last.person[1] - anchor[1]) < 1e-6);
        assert_eq!(last.vehicle, ride.bay(data, slot, yard).0);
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
