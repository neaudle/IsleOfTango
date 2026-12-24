//! A read-only answer about service at the current minute. These two services
//! have no independent customer timetable. Bakery opening follows its staff,
//! and the ferry runs on demand. A resident's route still uses `Sim::access`.

use super::*;

pub const BEER_HALL: &str = "reach-beer-hall";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability {
    Available,
    Queueable { retry: Minute },
    Unavailable(ServiceReason),
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceReason {
    NoStock,
    NoStaff,
    StaffIll { only: Option<Id> },
    NoSeats,
    Gale,
    GangwayBroken,
    FerryOutOfService,
    HighWind,
    FerryFull,
}

impl ServiceReason {
    pub fn describe(self, data: &Content) -> String {
        match self {
            Self::NoStock => "No meals left".into(),
            Self::NoStaff => "Nobody is serving at the counter".into(),
            Self::StaffIll { only: Some(i) } => format!("{} is ill", data.people[i].name),
            Self::StaffIll { only: None } => "The counter staff are ill".into(),
            Self::NoSeats => "All counter seats are taken".into(),
            Self::Gale => "Closed for the storm".into(),
            Self::GangwayBroken => "The ferry gangway is broken".into(),
            Self::FerryOutOfService => "The ferry is tied up for repair".into(),
            Self::HighWind => "High winds suspended the ferry".into(),
            Self::FerryFull => "The ferry is full".into(),
        }
    }
}

impl Sim {
    /// Conditions at a meal counter, assuming the diner can get there.
    pub fn meal_counter_availability(&self, room: Id) -> Availability {
        let Some(counter) = self.s.data.index.counters.get(room).copied().flatten() else {
            return Availability::Unknown;
        };
        if self.s.data.rooms[room].key == BEER_HALL
            && (!(17..22).contains(&(self.s.clock.now % 1440 / 60))
                || !self.present[room].iter().any(|&i| {
                    self.s.data.people[i].job == room
                        && self.get(i).act == Work
                        && self.get(i).ill_until <= self.s.clock.now
                }))
        {
            return Availability::Unavailable(ServiceReason::NoStaff);
        }
        if self.s.data.primary(room)
            && let Some(reason) = self.primary_counter_closure(counter)
        {
            return Availability::Unavailable(reason);
        }
        if self.s.stock[counter] == 0 {
            return Availability::Unavailable(ServiceReason::NoStock);
        }
        if self.seats[counter] >= self.s.data.objects[counter].slots {
            return Availability::Unavailable(ServiceReason::NoSeats);
        }
        Availability::Available
    }

    // The bakery planner has always known just the stock and staffing at
    // this specialty shop. Seats and storms are checked when taking a meal.
    pub(super) fn counter_stock_or_staff(&self, counter: Id) -> Option<ServiceReason> {
        if self.s.stock[counter] == 0 {
            Some(ServiceReason::NoStock)
        } else if self.specialty_shop_open(self.s.data.objects[counter].room) == Some(false) {
            Some(ServiceReason::NoStaff)
        } else {
            None
        }
    }

    pub(super) fn primary_counter_closure(&self, counter: Id) -> Option<ServiceReason> {
        if let Some(reason) = self.counter_stock_or_staff(counter) {
            return Some(reason);
        }
        let now = self.s.clock.now;
        if storms::spell_at(self.s.seed, now).is_some_and(|s| s.kind == storms::SpellKind::Gale) {
            return Some(ServiceReason::Gale);
        }
        let room = self.s.data.objects[counter].room;
        let mut staff = self.active_residents().filter(|p| p.job == room);
        let first = staff.next()?;
        let second = staff.next();
        (self.get(first.id).ill_until > now
            && second.is_none_or(|p| self.get(p.id).ill_until > now)
            && staff.all(|p| self.get(p.id).ill_until > now))
        .then_some(ServiceReason::StaffIll {
            only: second.is_none().then_some(first.id),
        })
    }

    /// The current answer for a single crossing, from either landing.
    pub fn ferry_availability(&self, from: Id, to: Id) -> Availability {
        let d = &self.s.data;
        if d.rooms.get(from).is_none() || d.rooms.get(to).is_none() || !d.adjacent(from, to) {
            return Availability::Unknown;
        }
        let Some(ferry) = d.ferry_between(from, to) else {
            return Availability::Unknown;
        };
        self.ferry_leg_availability(from, to, ferry, self.weather().wind_kmh)
    }

    pub(super) fn ferry_leg_availability(
        &self,
        from: Id,
        to: Id,
        ferry: Id,
        wind_kmh: u64,
    ) -> Availability {
        let d = &self.s.data;
        if self.gangway_blocks_leg(from, to) {
            return Availability::Unavailable(ServiceReason::GangwayBroken);
        }
        if self.ferry_out_of_service(ferry) {
            return Availability::Unavailable(ServiceReason::FerryOutOfService);
        }
        if wind_kmh > d.ferry_max_wind(ferry) {
            return Availability::Unavailable(ServiceReason::HighWind);
        }
        if self.ferry_reserved[ferry] >= d.ferry_capacity(ferry) {
            return self.ferry_space_at(from, to).map_or(
                Availability::Unavailable(ServiceReason::FerryFull),
                |retry| Availability::Queueable { retry },
            );
        }
        Availability::Available
    }
}

impl Sim {
}
