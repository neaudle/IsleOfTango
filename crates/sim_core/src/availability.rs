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
    /// Seeded Preview comparison. Ada makes her usual meal choice while the
    /// same planned crossing is attempted from Reach in both runs.
    pub fn service_availability_scene(interrupted: bool) -> Self {
        let (mut state, mut agents) = Self::initial_state(42, VILLAGE);
        state.clock.now = 720;
        let room = |key| state.data.rooms.iter().position(|r| r.key == key).unwrap();
        let bakery = room("bay-bakery");
        let ferry = room("bay-ferry");
        let harbor = state.data.rooms[ferry].parent;
        let resident = |name| {
            state
                .data
                .people
                .iter()
                .position(|p| p.name == name)
                .unwrap()
        };
        let (ada, mona) = (resident("Ada Cho"), resident("Mona Lim"));
        let traveler = state
            .data
            .active_residents()
            .find(|p| {
                p.machine.is_none()
                    && p.id != ada
                    && p.id != mona
                    && Some(p.id) != Self::clinic_nurse(&state.data)
                    && state.data.can_enter(p.id, harbor)
                    && state.data.can_enter(p.id, ferry)
            })
            .unwrap()
            .id;
        let counter = state.data.counter(bakery);
        state.stock[counter] = 40;
        state.data.people[ada].favorite_meal = Some("berry-kelp-loaf".into());
        state.data.rooms[ferry].ferry.as_mut().unwrap().capacity = 1;
        let wind = if interrupted { 55 } else { 20 };
        state.data.climate.wind_min = wind;
        state.data.climate.wind_max = wind;
        for p in state.data.active_residents() {
            agents[p.id].start = state.clock.now;
            agents[p.id].end = state.clock.now + 180;
        }
        for (i, room, act) in [
            (ada, bakery, Wait),
            (mona, bakery, if interrupted { Wait } else { Work }),
            (traveler, harbor, Wait),
        ] {
            agents[i].room = room;
            agents[i].target = room;
            agents[i].act = act;
        }
        agents[ada].hunger = 900;
        agents[ada].end = state.clock.now + 1;
        agents[traveler].end = state.clock.now + 1;
        state.assigned.insert(
            traveler,
            Plan {
                act: Rest,
                to: ferry,
                why: None,
                packed: None,
                peer: None,
                score: 0,
                errand: None,
                chore: None,
                visit: None,
            },
        );
        let mut sim = Self::restore(state, agents).expect("service availability fixture");
        if let Some(larder) = sim.larder(sim.s.data.people[ada].home) {
            for (slot, item) in sim.s.container_inventory[larder]
                .iter_mut()
                .zip(&sim.s.data.items)
            {
                if item.category == "meal" {
                    slot.count = 0;
                }
            }
        }
        sim.advance(721);
        sim
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::room;

    #[test]
    fn seeded_services_change_the_actual_meal_and_crossing() {
        for interrupted in [false, true] {
            let sim = Sim::service_availability_scene(interrupted);
            let d = &sim.s.data;
            let bakery = room(d, "bay-bakery");
            let ferry = room(d, "bay-ferry");
            let harbor = d.rooms[ferry].parent;
            let ada = d.people.iter().position(|p| p.name == "Ada Cho").unwrap();
            let counter = d.counter(bakery);
            let town = &d.index.towns[d.district(bakery)];
            let choice = sim
                .s
                .events
                .iter()
                .find_map(|e| match &e.payload {
                    Payload::Decision(plan) if e.actor == ada => Some(plan),
                    _ => None,
                })
                .expect("Ada's lunch decision");
            assert_eq!(choice.act, Eat);
            if interrupted {
                assert_eq!(
                    sim.meal_counter_availability(bakery),
                    Availability::Unavailable(ServiceReason::NoStaff)
                );
                assert_eq!(
                    sim.ferry_availability(harbor, ferry),
                    Availability::Unavailable(ServiceReason::HighWind)
                );
                assert_eq!(choice.to, d.objects[town.backup].room);
                assert_eq!(
                    choice.why.as_ref().unwrap().counter_fallback,
                    Some(CounterFallback::Shut(counter))
                );
                assert_eq!(sim.ferry_reserved[ferry], 0);
                assert!(
                    sim.s
                        .events
                        .iter()
                        .any(|e| e.detail == "ferry suspended by wind")
                );
            } else {
                assert_eq!(
                    sim.meal_counter_availability(bakery),
                    Availability::Available
                );
                assert!(matches!(
                    sim.ferry_availability(harbor, ferry),
                    Availability::Queueable { retry } if retry > sim.s.clock.now
                ));
                assert_eq!(choice.to, bakery);
                assert_eq!(sim.get(ada).act, Eat);
                assert_eq!(sim.ferry_reserved[ferry], 1);
            }
        }
    }
}
