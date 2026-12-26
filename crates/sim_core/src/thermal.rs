//! Room air follows weather and sources on a bounded cadence. Between samples
//! a room's temperature is projected from one saved segment, even if nobody
//! is awake there. Stable rooms at their authored temperature need no record.

use super::*;

pub const WARMING_UP: &str = "Home had cooled, so they went to the café to warm up.";

pub const STOVE_REST: &str = "They sat by the cooking stove to warm up.";
pub const COOL_OFF: &str = "The room was too warm, so they stepped outside to cool off.";
pub const STOVE_SEATS: [[f64; 2]; 2] = [[-1.8, 0.], [-1.5, 1.65]];

const SAMPLE: Minute = 10;
const SCALE: i32 = 60;
const RATE: i32 = 6; // One degree per ten minutes.
const STOVE_REACH: f64 = 4.0;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Zone {
    start: Minute,
    from: i32,
    target: i32,
}

impl Zone {
    fn at(self, now: Minute) -> i32 {
        let step = (now.saturating_sub(self.start).min(1440) as i32) * RATE;
        self.from + (self.target - self.from).clamp(-step, step)
    }
}

fn stove_radiance(distance: f64) -> i32 {
    (4. * (1. - distance / STOVE_REACH).max(0.)).round() as i32
}

pub(crate) struct Zones {
    homes: Vec<(Id, Id)>,
    service: power::Service,
    cafe: Option<Id>,
}

#[derive(Clone, Copy, Debug)]
pub struct RoomHeat {
    pub celsius: i32,
    pub target: i32,
    pub heater: Option<power::Running>,
    pub stove: Option<(Id, i32)>,
    pub off_grid_stove: bool,
}

impl Zones {
    pub(crate) fn new(data: &Content, service: power::Service) -> Self {
        let homes = data.rooms.iter().enumerate().filter_map(|(room, place)| {
            if place.outdoor {
                return None;
            }
            let hall = data.household_room(room);
            (data.rooms[hall].key != power::CAFE && data.index.larders[hall].is_some())
                .then_some((room, hall))
        });
        Self {
            homes: homes.collect(),
            service,
            cafe: data.rooms.iter().position(|r| r.key == power::CAFE),
        }
    }

    fn hall(&self, room: Id) -> Option<Id> {
        let index = self
            .homes
            .binary_search_by_key(&room, |&(room, _)| room)
            .ok()?;
        Some(self.homes[index].1)
    }
}

impl Room {
    /// A home of ordinary size: one room some eight metres deep, as against
    /// the lofts and keepers' quarters that are halls with beds in. Its
    /// furniture stands closer together (`sim_preview::furniture`).
    pub fn is_cottage(&self) -> bool {
        !self.outdoor && (self.depth < 11. || Self::hut(self.width, self.depth))
    }

    /// A wartime sheet hut somebody moved into: narrow and deep under one
    /// vault, the door in an end wall. People sleep at the far end behind a
    /// partition and live in the long room in front of it.
    pub fn hut(width: f64, depth: f64) -> bool {
        width <= 9. && depth >= width + 3.
    }

    pub fn is_hut(&self) -> bool {
        !self.outdoor && Self::hut(self.width, self.depth)
    }

    /// From this depth a hut has two rows of beds.
    pub const LONG_HUT: f64 = 15.;
    /// From one row of beds to the next.
    pub const BED_ROW: f64 = 3.6;
    /// A hut's door stands right of the middle of its end wall, so the way
    /// in passes the table on its left.
    pub const HUT_DOOR: f64 = 1.8;
    /// The huts people live in: across, and from the door to the far end
    /// with one row of beds or with two.
    pub const HUT_WIDTH: f64 = 8.;
    pub const HUT_DEPTH: f64 = 13.5;
    pub const LONG_HUT_DEPTH: f64 = 17.;

    /// A hut's beds: three across the far end, heads to the wall, and in
    /// the long hut two more in a second row either side of the way through.
    pub fn hut_beds(depth: f64, count: usize) -> Vec<[f64; 2]> {
        let back = -depth / 2. + 2.1;
        let mut places = vec![[-2.2, back], [2.2, back], [0., back]];
        if depth >= Self::LONG_HUT {
            places.extend([[-2.2, back + Self::BED_ROW], [2.2, back + Self::BED_ROW]]);
        }
        places.truncate(count);
        places
    }

    /// Where a hut's bedroom partition crosses it.
    pub fn hut_partition(depth: f64) -> f64 {
        let rows = if depth >= Self::LONG_HUT { Self::BED_ROW } else { 0. };
        -depth / 2. + 4.3 + rows
    }

    /// Shared room-local position for the kitchen stove and its radiated
    /// heat: the back right corner of a cottage; in a hut, backed onto the
    /// bedroom partition right of its doorway.
    pub fn stove_anchor(width: f64, depth: f64) -> [f64; 2] {
        if Self::hut(width, depth) {
            [width / 2. - 1.25, Self::hut_partition(depth) + 0.9]
        } else {
            [width / 2. - 1.55, -depth / 2. + 1.38]
        }
    }

    /// The two seats by the stove, from its anchor: to its left in a
    /// cottage; in a hut, in front of it along the wall.
    pub fn stove_seats(width: f64, depth: f64) -> [[f64; 2]; 2] {
        if Self::hut(width, depth) {
            [[0.45, 1.95], [-0.5, 2.55]]
        } else {
            STOVE_SEATS
        }
    }
}

pub const SPRINGS_ROOM: &str = "outpost-cold-spring";
pub const SPRINGS_SOAK: &str = "soaking to warm up at Hot Springs";

impl Sim {
    pub(super) fn springs_open(&self, i: Id) -> bool {
        let weather = self.weather();
        !weather.precip
            && !weather.fog
            && weather.celsius > 0
            && weather.wind_kmh < 30
            && self.spell().is_none()
            && !self.snowed_in(i)
    }

    pub(super) fn thermal_deadline(&self) -> Minute {
        if self.thermal.homes.is_empty() {
            Minute::MAX
        } else {
            (self.s.clock.now / SAMPLE + 1) * SAMPLE
        }
    }

    pub(super) fn refresh_thermal(&mut self) {
        let now = self.s.clock.now;
        let service = self.s.power.home_service();
        if now % SAMPLE != 0 && self.thermal.service == service {
            return;
        }
        self.thermal.service = service;
        let outside = self.weather().celsius;
        for &(room, hall) in &self.thermal.homes {
            let place = &self.s.data.rooms[room];
            let nominal = place.temperature * SCALE;
            let saved = self.s.thermal.get(&room).copied();
            let current = saved.map_or(nominal, |zone| zone.at(now));

            // Glazing and the closed outside door still leak heat. An open
            // passage loses more, while an inside door trades air with its hall.
            let exchange = if matches!(place.portal, Portal::Door) {
                2
            } else {
                3
            };
            let ambient = outside * SCALE;
            let passive = nominal + (ambient - nominal) * exchange / 5;
            let target = if room != hall {
                let hall_air = self.room_air(hall);
                (passive + hall_air) / 2
            } else {
                let heat = if self.heater_state(room, outside) == Some(power::Running::Operating) {
                    nominal.max(passive)
                } else {
                    passive
                };
                heat + if self.stove_cook(room).is_some() {
                    2 * SCALE
                } else {
                    0
                }
            };
            if current == nominal && target == nominal {
                self.s.thermal.remove(&room);
            } else if saved.is_none_or(|zone| zone.target != target) {
                self.s.thermal.insert(
                    room,
                    Zone {
                        start: now,
                        from: current,
                        target,
                    },
                );
            }
        }
    }

    fn room_air(&self, room: Id) -> i32 {
        self.s.thermal.get(&room).map_or_else(
            || self.s.data.rooms[room].temperature * SCALE,
            |zone| zone.at(self.s.clock.now),
        )
    }

    pub fn temperature(&self, room: Id) -> i32 {
        if self.s.data.rooms[room].outdoor {
            self.weather().celsius
        } else {
            (self.room_air(room) + SCALE / 2).div_euclid(SCALE)
        }
    }

    pub(crate) fn heater_state(&self, room: Id, outside: i32) -> Option<power::Running> {
        use power::Running::*;
        if self.thermal.hall(room) != Some(room) || !self.on_home_circuit(room) {
            return None;
        }
        Some(match self.s.power.home_service() {
            _ if self.breaker_off(room) => Disconnected,
            power::Service::Unavailable => Disconnected,
            _ if outside >= power::HEAT_BELOW => Idle,
            power::Service::Reduced => LoadShed,
            power::Service::Normal => Operating,
        })
    }

    pub(crate) fn stove_cook(&self, hall: Id) -> Option<Id> {
        if !self.stove_live(hall) {
            return None;
        }
        self.present[hall].iter().copied().find(|&i| {
            let a = self.get(i);
            a.act == Personal
                && a.end > self.s.clock.now
                && a.chore_run
                    .is_some_and(|k| self.s.data.chores[k].kind == "cook")
        })
    }

    pub(super) fn stove_warmth_for(&self, i: Id, room: Id) -> i32 {
        let a = self.get(i);
        if a.room == room
            && a.act == Rest
            && a.activity_reason
                .as_ref()
                .is_some_and(|active| active.reason.room_choice.as_deref() == Some(STOVE_REST))
        {
            return if self.stove_cook(room).is_some() {
                stove_radiance(2.)
            } else {
                0
            };
        }
        if a.room == room
            && a.act == Personal
            && a.chore_run
                .is_some_and(|k| self.s.data.chores[k].kind == "cook")
            && self.thermal.hall(room) == Some(room)
            && self.stove_live(room)
        {
            stove_radiance(1.)
        } else {
            0
        }
    }


    pub(super) fn comfort_rest(&self, i: Id, room: Id) -> Option<(Id, &'static str)> {
        let d = &self.s.data;
        let p = &d.people[i];
        let a = self.get(i);
        let home = p.home;
        let outside = d.rooms[home].parent;
        if p.machine.is_some()
            || !d.is_home(home)
            || a.ill_until > self.s.clock.now
            || a.fatigue >= 600
            || d.room_use(room) == crate::home_rooms::RoomUse::Bathroom
            || (d.household_room(a.room) != home && a.room != outside)
        {
            return None;
        }

        let ideal = d.bodies[p.body].ideal;
        let air = self.temperature(room);
        let reachable = |to: Id| {
            (a.room == to || self.present[to].len() + self.reserved[to] < d.rooms[to].capacity)
                && self.access(i, a.room, to, Some(Rest)).is_ok()
        };
        if ideal - air >= 3
            && self.stove_cook(home).is_some()
            && reachable(home)
            && self.temperature(home) + stove_radiance(2.) >= air + 2
            && (ideal - self.temperature(home) - stove_radiance(2.)).abs() <= ideal - air - 2
            && self
                .household(home)
                .into_iter()
                .filter(|&j| j != i && self.has_stove_seat(j, home))
                .count()
                < STOVE_SEATS.len()
        {
            return Some((home, STOVE_REST));
        }

        if air - ideal >= 3 && d.rooms[outside].outdoor {
            let weather = self.weather();
            if weather.celsius < air
                && !weather.precip
                && weather.wind_kmh < 30
                && self.spell().is_none()
                && (ideal - self.outdoor_rest_temperature(i)).abs() <= air - ideal - 2
                && reachable(outside)
            {
                return Some((outside, COOL_OFF));
            }
        }
        None
    }

    fn has_stove_seat(&self, i: Id, home: Id) -> bool {
        let a = self.get(i);
        (a.room == home
            && a.act == Rest
            && a.end > self.s.clock.now
            && a.activity_reason
                .as_ref()
                .is_some_and(|active| active.reason.room_choice.as_deref() == Some(STOVE_REST)))
            || a.plan.as_ref().is_some_and(|plan| {
                plan.to == home
                    && plan
                        .why
                        .as_ref()
                        .is_some_and(|why| why.room_choice.as_deref() == Some(STOVE_REST))
            })
    }

    pub(super) fn outdoor_rest_temperature(&self, i: Id) -> i32 {
        let weather = self.weather();
        let sun = i32::from(!weather.fog && !weather.precip && self.sun_altitude() > 20.) * 2;
        let wind = (weather.wind_kmh / 10).min(4) as i32;
        let air = weather.celsius + sun - wind;
        let p = &self.s.data.people[i];
        let ideal = self.s.data.bodies[p.body].ideal;
        air + if self.warm_outerwear(i) {
            (ideal - air).clamp(0, 4)
        } else {
            0
        }
    }

    /// Keep the existing rest opportunity and its urgency. Only offer a
    /// detour when the nearby café is actually more comfortable than home.
    pub(super) fn warmer_rest_room(&self, i: Id, room: Id) -> Option<Id> {
        let p = &self.s.data.people[i];
        let a = self.get(i);
        let cafe = self.thermal.cafe?;
        if p.machine.is_some()
            || room != p.home
            || !self.on_home_circuit(room)
            || (a.room != room && a.room != cafe)
            || a.ill_until > self.s.clock.now
            || a.fatigue >= 600
            || !(420..1260).contains(&(self.s.clock.now % 1440))
            || !self.s.power.room_powered(power::CAFE)
        {
            return None;
        }
        let body = &self.s.data.bodies[p.body];
        let home_gap = body.ideal - self.temperature(room);
        let cafe_gap = (body.ideal - self.temperature(cafe)).abs();
        (home_gap >= 3 + cafe_gap
            && self.s.data.route_for(i, room, cafe).is_some()
            && self.travel_minutes(i, room, cafe) <= 12)
            .then_some(cafe)
    }

    pub fn room_heat(&self, room: Id) -> Option<RoomHeat> {
        let outside = self.weather().celsius;
        if self.thermal.cafe == Some(room) {
            let celsius = self.temperature(room);
            return Some(RoomHeat {
                celsius,
                target: celsius,
                heater: None,
                stove: None,
                off_grid_stove: false,
            });
        }
        let hall = self.thermal.hall(room)?;
        Some(self.home_heat(room, hall, outside))
    }

    pub fn room_heat_readings(&self) -> Vec<Option<RoomHeat>> {
        let outside = self.weather().celsius;
        let mut readings = vec![None; self.s.data.rooms.len()];
        for &(room, hall) in &self.thermal.homes {
            readings[room] = Some(self.home_heat(room, hall, outside));
        }
        if let Some(cafe) = self.thermal.cafe {
            readings[cafe] = self.room_heat(cafe);
        }
        readings
    }

    fn home_heat(&self, room: Id, hall: Id, outside: i32) -> RoomHeat {
        let celsius = self.temperature(room);
        RoomHeat {
            celsius,
            target: self
                .s
                .thermal
                .get(&room)
                .map_or(celsius, |z| (z.target + SCALE / 2).div_euclid(SCALE)),
            heater: self.heater_state(room, outside),
            stove: (room == hall)
                .then(|| self.stove_cook(hall))
                .flatten()
                .map(|cook| (cook, celsius + stove_radiance(0.))),
            off_grid_stove: room == hall && !self.on_home_circuit(room),
        }
    }
}
