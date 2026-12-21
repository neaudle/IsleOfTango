//! Occasional tourists: one or two visitors from the mainland who step off
//! the boat at the Reach harbour, cross on the Bay ferry, take a bed at the
//! Bakery Inn, see a few places through their ordinary day and go home the
//! same way. They have their own wake-ups and choices, but they are never
//! residents: population, site and census figures leave them out.

use super::*;

/// The ferry a party crosses on. Its far landing is where the mainland boat calls.
pub const FERRY: &str = "bay-ferry";
/// The places a visitor comes over to see, in the order a guide would list them.
pub const SIGHTS: [&str; 5] = [
    "bay-pier-walk",
    "bay-pavilion",
    "bay-market",
    "bay-strand",
    "bay-fort",
];
/// The only providers a visitor's day is drawn from: no shifts, chores or hauling.
pub(crate) const PROVIDERS: [&str; 6] = [
    "body",
    "rest",
    "leisure",
    "company",
    "festival",
    "sightseeing",
];
const SALT: Id = 8970;
/// The chance, in percent, that a party is booked on any one day.
const CHANCE: u64 = 28;
/// What a visitor carries to spend.
const PURSE: u64 = 12;
/// How long a visitor lingers at a place they came to see.
const LINGER: Minute = 50;
/// A visitor who has not reached the inn or the boat by then gives up the walk.
const STRANDED: Minute = 8 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    /// Off the mainland boat, on the way to the inn.
    Arriving,
    /// Checked in: the ordinary day, with the sights in it.
    Staying,
    /// Checked out, on the way back to the boat.
    Leaving,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trip {
    /// The inn bed held for the whole stay.
    pub room: Id,
    pub slot: Id,
    pub arrived: Minute,
    pub leave_at: Minute,
    pub stage: Stage,
    /// The places this visitor means to see, and those already seen.
    pub sights: Vec<Id>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seen: Vec<Id>,
    /// The latest event of the stay, so the log reads as one thread.
    pub event: u64,
}

/// A party booked onto today's boat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrival {
    pub at: Minute,
    pub party: usize,
    pub nights: u64,
}

/// Why a booked party did not come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refusal {
    /// A storm is on or about to break.
    Storm,
    /// The wind is over what the ferry sails in.
    Wind,
    /// Every inn bed is taken.
    InnFull,
}

impl Refusal {
    pub fn reason(self) -> &'static str {
        match self {
            Refusal::Storm => "a storm was on the water",
            Refusal::Wind => "the wind was too strong for the ferry",
            Refusal::InnFull => "every bed at the Bakery Inn was taken",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Tourists {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) trips: BTreeMap<Id, Trip>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) due: Option<Arrival>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) refused: Option<(Minute, Refusal)>,
    /// Visitors who have come and gone.
    #[serde(default)]
    pub(crate) departed: usize,
}

impl Tourists {
    pub fn is_empty(&self) -> bool {
        self.trips.is_empty() && self.due.is_none() && self.refused.is_none() && self.departed == 0
    }
}

impl State {
    pub(super) fn validate_tourists(&self, agents: usize) -> Result<(), String> {
        let mut beds = BTreeSet::new();
        for (&i, trip) in &self.tourists.trips {
            if i >= agents
                || self
                    .data
                    .people
                    .get(i)
                    .is_none_or(|p| !p.is_tourist() || !p.is_active())
            {
                return Err("invalid tourist".into());
            }
            let resident_guest = self.inn_stays.values().any(|stay| {
                matches!(stay, inn::Stay::Booked { room, slot, .. }
                    if (*room, *slot) == (trip.room, trip.slot))
            });
            if !self
                .data
                .rooms
                .get(trip.room)
                .is_some_and(|r| inn::is_guest_room(r) && trip.slot < r.beds.len())
                || !beds.insert((trip.room, trip.slot))
                || resident_guest
            {
                return Err("invalid or duplicate tourist bed".into());
            }
        }
        Ok(())
    }
}

impl Sim {
    /// The Bay ferry and the harbour at its far end.
    fn tourist_ferry(&self) -> Option<(Id, Id)> {
        let ferry = self.s.data.rooms.iter().position(|r| r.key == FERRY)?;
        Some((ferry, self.s.data.rooms[ferry].parent))
    }

    /// This visitor's stay, while they are on the island.
    pub fn tourist_trip(&self, i: Id) -> Option<&Trip> {
        self.s.tourists.trips.get(&i)
    }

    /// Visitors on the island now, in ID order.
    pub fn tourists(&self) -> impl Iterator<Item = (Id, &Trip)> {
        self.s.tourists.trips.iter().map(|(&i, trip)| (i, trip))
    }

    /// The party booked onto today's boat, if any.
    pub fn tourist_arrival(&self) -> Option<Arrival> {
        self.s.tourists.due
    }

    /// The last party that did not come, and why.
    pub fn tourist_refusal(&self) -> Option<(Minute, Refusal)> {
        self.s.tourists.refused
    }

    /// Visitors who have come and gone home.
    pub fn tourists_departed(&self) -> usize {
        self.s.tourists.departed
    }

    /// At midnight: whether a party is booked onto today's boat and when it
    /// lands. A storm forecast or a bulletin wind over the ferry's limit
    /// cancels the booking; so does a full inn.
    pub(super) fn plan_tourists(&mut self, day: u64) {
        self.s.tourists.due = None;
        let seed = self.s.seed;
        if day == 0
            || self.tourist_ferry().is_none()
            || inn::rooms(&self.s.data).next().is_none()
            || draw(seed, SALT, day) % 100 >= CHANCE
        {
            return;
        }
        let d = draw(seed, SALT + 1, day);
        let arrival = Arrival {
            at: day * 1440 + 9 * 60 + d % 240,
            party: 1 + (d / 240 % 2) as usize,
            nights: 1 + d / 480 % 2,
        };
        if let Some(reason) = self.landing_refusal(arrival.at, self.wind_outlook(arrival.at)) {
            self.refuse_tourists(arrival, reason);
            return;
        }
        self.s.tourists.due = Some(arrival);
    }

    /// Whether a boat landing at `at` in this wind is turned away.
    pub(super) fn landing_refusal(&self, at: Minute, wind_kmh: u64) -> Option<Refusal> {
        let (ferry, _) = self.tourist_ferry()?;
        let seed = self.s.seed;
        let gale =
            |spell: Option<storms::Spell>| spell.is_some_and(|s| s.kind == storms::SpellKind::Gale);
        if gale(storms::spell_at(seed, at)) || gale(storms::spell_ahead(seed, at, 180)) {
            Some(Refusal::Storm)
        } else if wind_kmh > self.s.data.ferry_max_wind(ferry) {
            Some(Refusal::Wind)
        } else if self.free_inn_beds() == 0 {
            Some(Refusal::InnFull)
        } else {
            None
        }
    }

    fn refuse_tourists(&mut self, arrival: Arrival, reason: Refusal) {
        self.s.tourists.refused = Some((arrival.at, reason));
        let Some(desk) = self.s.data.rooms.iter().position(|r| r.key == inn::DESK) else {
            return;
        };
        let Some(keeper) = self.s.data.specialty_proprietor(desk) else {
            return;
        };
        let party = if arrival.party == 1 {
            "a visitor"
        } else {
            "two visitors"
        };
        self.log(
            keeper,
            "tourist",
            "visit called off",
            None,
            format!(
                "{} heard that {party} from the mainland would not come over today: {}.",
                self.name(keeper),
                reason.reason()
            ),
            Payload::InnStay,
            vec![],
        );
    }

    /// The minute the booked party lands, or never.
    pub(super) fn tourist_deadline(&self) -> Minute {
        self.s
            .tourists
            .due
            .map_or(Minute::MAX, |a| a.at.max(self.s.clock.now))
    }

    /// The booked boat is in: the party steps off at the far harbour if the
    /// weather and the inn still allow, each with a bed held for them.
    pub(super) fn land_tourists(&mut self) {
        let Some(arrival) = self.s.tourists.due.take() else {
            return;
        };
        let Some((_, harbor)) = self.tourist_ferry() else {
            return;
        };
        let now = self.s.clock.now;
        if let Some(reason) = self.landing_refusal(now, self.weather().wind_kmh) {
            self.refuse_tourists(arrival, reason);
            return;
        }
        let party = arrival.party.min(self.free_inn_beds());
        let leave_at = (now / 1440 + arrival.nights) * 1440
            + 10 * 60
            + draw(self.s.seed, SALT + 2, now / 1440) % 150;
        let mut first = None;
        for n in 0..party {
            let Some((room, slot)) = self.available_inn_bed() else {
                break;
            };
            let id = self.add_tourist(harbor, room, slot, leave_at, n, first);
            first.get_or_insert(id);
        }
    }

    fn add_tourist(
        &mut self,
        harbor: Id,
        room: Id,
        slot: Id,
        leave_at: Minute,
        n: usize,
        companion: Option<Id>,
    ) -> Id {
        let now = self.s.clock.now;
        let seed = self.s.seed;
        let id = self.s.data.people.len();
        let d = draw(seed ^ SALT as u64, id, now);
        let surname = match companion {
            Some(j) => self.s.data.people[j]
                .name
                .rsplit_once(' ')
                .map_or_else(|| self.s.data.people[j].name.clone(), |(_, s)| s.into()),
            None => {
                population::FAMILY_NAMES[(d / 7) as usize % population::FAMILY_NAMES.len()].into()
            }
        };
        let names = population::GIVEN_NAMES;
        let start = (d / 3) as usize % names.len();
        let name = names
            .iter()
            .cycle()
            .skip(start)
            .take(names.len())
            .map(|given| format!("{given} {surname}"))
            .find(|name| self.s.data.people.iter().all(|p| &p.name != name))
            .unwrap_or_else(|| format!("{} {surname} {}", names[start], id + 1));
        let bodies: Vec<Id> = self
            .s
            .data
            .people
            .iter()
            .filter(|p| p.machine.is_none() && p.born_at.is_none() && !p.is_tourist())
            .map(|p| p.body)
            .collect();
        let body = bodies[(d / 11) as usize % bodies.len()];
        let desk = self.s.data.rooms.iter().position(|r| r.key == inn::DESK);
        let keeper = desk.and_then(|desk| self.s.data.specialty_proprietor(desk));
        let mut sights: Vec<Id> = SIGHTS
            .iter()
            .filter_map(|key| self.s.data.rooms.iter().position(|r| r.key == *key))
            .collect();
        // Each visitor sees two or three of them, starting where their own
        // interest lies; the market is always among them.
        if !sights.is_empty() {
            let len = sights.len();
            sights.rotate_left((d / 13) as usize % len);
            sights.truncate(2 + (d / 17 % 2) as usize);
        }
        if let Some(market) = self.s.data.rooms.iter().position(|r| r.key == "bay-market")
            && !sights.contains(&market)
        {
            sights.push(market);
        }
        let ferry_name = self.tourist_ferry().map_or_else(
            || "the ferry".to_string(),
            |(ferry, _)| self.s.data.rooms[ferry].name.clone(),
        );
        let history = format!(
            "Came over from the mainland on {} to see Lantern Bay, staying at the Bakery Inn.",
            ferry_name.to_lowercase()
        );
        let person = Person {
            id,
            name,
            born_at: None,
            age: 22 + (d / 19 % 45) as u32,
            home: room,
            job: room,
            role: "Visitor".into(),
            family: Family::default(),
            body,
            inherited_from: None,
            machine: None,
            inactive: false,
            tourist: true,
            skill: String::new(),
            likes: population::LIKES[(d / 23) as usize % population::LIKES.len()].into(),
            dislikes: String::new(),
            favorite_meal: None,
            task: String::new(),
            goal: "See Lantern Bay".into(),
            history,
            memory: String::new(),
            social: 45 + (d / 29 % 40) as i32,
            duty: 0,
            community: 0,
            friend: companion.or(keeper).unwrap_or(id),
            trust: 5,
            specialties: vec![],
            hours: [0; 3],
        };
        let inventory = vec![ItemStack::default(); self.s.data.items.len()];
        let mut agent = Self::opening_agent(seed, &self.s.data, &person, inventory);
        agent.room = harbor;
        agent.target = harbor;
        agent.act = Wait;
        agent.start = now;
        agent.end = now + 2 + n as Minute;
        agent.hunger = 120;
        agent.money = PURSE;
        self.s.data.people.push(person);
        self.s.clock.schedule(agent.end, id);
        self.agents.push(agent);
        self.present[harbor].insert(id);
        if let Some(j) = companion {
            let bond = Bond {
                trust: 12,
                familiar: 20,
                ..Default::default()
            };
            self.edit(j).bonds.insert(id, bond.clone());
            self.edit(id).bonds.insert(j, bond);
        }
        let detail = format!(
            "{} stepped off the mainland boat at {} for {} at the Bakery Inn, bed {} in {}.",
            self.name(id),
            self.s.data.rooms[harbor].name,
            if leave_at / 1440 > now / 1440 + 1 {
                "two nights"
            } else {
                "a night"
            },
            slot + 1,
            self.s.data.rooms[room].name,
        );
        let event = self.log(
            id,
            "tourist",
            "arrived",
            companion,
            detail.clone(),
            Payload::InnStay,
            vec![],
        );
        self.remember(id, event, detail);
        self.s.tourists.trips.insert(
            id,
            Trip {
                room,
                slot,
                arrived: now,
                leave_at,
                stage: Stage::Arriving,
                sights,
                seen: vec![],
                event,
            },
        );
        id
    }

    /// The next place this visitor came to see, while their stay allows.
    pub(crate) fn next_sight(&self, i: Id) -> Option<Id> {
        let trip = self.s.tourists.trips.get(&i)?;
        if trip.stage != Stage::Staying || self.s.clock.now >= trip.leave_at {
            return None;
        }
        let here = self.get(i).room;
        trip.sights
            .iter()
            .copied()
            .find(|room| !trip.seen.contains(room) && *room != here)
    }

    /// A visitor's own turn: the walk to the inn, the places seen and the
    /// walk back to the boat. Everything else is their ordinary choice.
    pub(super) fn continue_tourist(&mut self, i: Id) -> bool {
        let Some(trip) = self.s.tourists.trips.get(&i).cloned() else {
            return false;
        };
        let Some((_, harbor)) = self.tourist_ferry() else {
            return false;
        };
        let now = self.s.clock.now;
        let here = self.get(i).room;
        match trip.stage {
            Stage::Arriving => {
                if here != trip.room && now < trip.arrived + STRANDED {
                    self.inn_walk(i, trip.room);
                    return true;
                }
                let detail = format!(
                    "{} reached the Bakery Inn after the ferry crossing and took bed {} in {}.",
                    self.name(i),
                    trip.slot + 1,
                    self.s.data.rooms[trip.room].name
                );
                let desk = self.s.data.rooms.iter().position(|r| r.key == inn::DESK);
                let keeper = desk.and_then(|desk| self.s.data.specialty_proprietor(desk));
                let event = self.log(
                    i,
                    "tourist",
                    "checked in",
                    keeper,
                    detail.clone(),
                    Payload::InnStay,
                    vec![trip.event],
                );
                self.remember(i, event, detail);
                if let Some(t) = self.s.tourists.trips.get_mut(&i) {
                    t.stage = Stage::Staying;
                    t.event = event;
                }
                false
            }
            Stage::Staying => {
                if now >= trip.leave_at {
                    let detail = format!(
                        "{} checked out of the Bakery Inn. Bed {} in {} is free, and the ferry is next.",
                        self.name(i),
                        trip.slot + 1,
                        self.s.data.rooms[trip.room].name
                    );
                    let event = self.log(
                        i,
                        "tourist",
                        "checked out",
                        None,
                        detail,
                        Payload::InnStay,
                        vec![trip.event],
                    );
                    if let Some(t) = self.s.tourists.trips.get_mut(&i) {
                        t.stage = Stage::Leaving;
                        t.event = event;
                    }
                    self.inn_walk(i, harbor);
                    return true;
                }
                if !trip.sights.contains(&here) || trip.seen.contains(&here) {
                    return false;
                }
                let detail = format!(
                    "{} spent a while looking round {}.",
                    self.name(i),
                    self.s.data.rooms[here].name
                );
                let event = self.log(
                    i,
                    "tourist",
                    "visited",
                    None,
                    detail.clone(),
                    Payload::InnStay,
                    vec![trip.event],
                );
                self.remember(i, event, detail);
                if let Some(t) = self.s.tourists.trips.get_mut(&i) {
                    t.seen.push(here);
                    t.event = event;
                }
                self.buy_keepsake(i, here, event);
                self.edit(i).plan = None;
                self.start(i, Rest, here, LINGER);
                true
            }
            Stage::Leaving => {
                if here != harbor && now < trip.leave_at + STRANDED {
                    self.inn_walk(i, harbor);
                    return true;
                }
                self.depart_tourist(i, trip);
                true
            }
        }
    }

    /// A small thing from an open shop, if the purse runs to it.
    fn buy_keepsake(&mut self, i: Id, room: Id, parent: u64) {
        let Some(shelf) = self.shelf(room) else {
            return;
        };
        if self.specialty_shop_open(room) == Some(false)
            || self.personal_item_count(i) >= self.carried_capacity(i).max(4)
        {
            return;
        }
        let money = self.get(i).money;
        let data = &self.s.data;
        let Some(item) = (0..data.items.len())
            .filter(|&k| {
                self.s.container_inventory[shelf][k].count > 0
                    && self.get(i).inventory[k].count < data.items[k].stack
                    && data.items[k].price.max(1) <= money
            })
            .min_by_key(|&k| (data.items[k].price, k))
        else {
            return;
        };
        let price = data.items[item].price.max(1);
        if let Some(owner) = data.specialty_proprietor(room) {
            let Some(balance) = self.get(owner).money.checked_add(price) else {
                return;
            };
            self.edit(owner).money = balance;
        }
        self.edit(i).money -= price;
        self.s.container_inventory[shelf][item].count -= 1;
        self.edit(i).inventory[item].count += 1;
        self.s.stats.bought += 1;
        let note = format!(
            "{} bought {} at {} to take home, for {price}.",
            self.name(i),
            self.s.data.items[item].name.to_lowercase(),
            self.s.data.rooms[room].name
        );
        self.log(
            i,
            "items",
            "bought",
            None,
            note,
            Payload::Item {
                item,
                container: Some(shelf),
                quantity: 1,
                used: false,
            },
            vec![parent],
        );
    }

    /// The visitor boards the mainland boat. The roster keeps their slot for
    /// history; the island no longer schedules them, and their bed is free.
    fn depart_tourist(&mut self, i: Id, trip: Trip) {
        self.s.tourists.trips.remove(&i);
        let here = self.get(i).room;
        // The resident they got to know best keeps the goodbye.
        let friend = self
            .get(i)
            .bonds
            .iter()
            .filter(|&(&j, b)| {
                b.familiar > 6
                    && self
                        .s
                        .data
                        .people
                        .get(j)
                        .is_some_and(|p| p.is_active() && !p.is_tourist())
            })
            .max_by_key(|&(&j, b)| (b.familiar, b.trust, std::cmp::Reverse(j)))
            .map(|(&j, _)| j);
        let seen: Vec<String> = trip
            .seen
            .iter()
            .map(|&room| self.s.data.rooms[room].name.clone())
            .collect();
        let mut detail = format!(
            "{} took the boat home from {}",
            self.name(i),
            self.s.data.rooms[here].name
        );
        if !seen.is_empty() {
            detail += &format!(" after seeing {}", seen.join(", "));
        }
        if let Some(j) = friend {
            detail += &format!(", and said goodbye to {}", self.name(j));
        }
        detail.push('.');
        let event = self.log(
            i,
            "tourist",
            "left",
            friend,
            detail.clone(),
            Payload::InnStay,
            vec![trip.event],
        );
        if let Some(j) = friend {
            self.remember(j, event, detail);
        }
        self.present[here].remove(&i);
        let a = self.edit(i);
        a.act = Wake;
        a.start = 0;
        a.end = 0;
        a.target = here;
        a.seat = None;
        a.partner = None;
        a.counter_wait = None;
        a.crowd_wait = None;
        a.plan = None;
        a.packed = None;
        self.s.data.people[i].inactive = true;
        self.s.tourists.departed += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn landing(sim: &mut Sim) -> Id {
        let (_, harbor) = sim.tourist_ferry().expect("the Bay ferry");
        let (room, slot) = sim.available_inn_bed().expect("a free inn bed");
        let now = sim.s.clock.now;
        sim.add_tourist(harbor, room, slot, now + 1440, 0, None)
    }

    #[test]
    fn a_storm_keeps_the_boat_in_port() {
        let sim = Sim::new(42, VILLAGE);
        let gale = (0..4000)
            .filter_map(|w| storms::spell_in(42, w))
            .find(|s| s.kind == storms::SpellKind::Gale)
            .expect("a gale in the record");
        let during = (gale.starts + gale.ends) / 2;
        assert_eq!(sim.landing_refusal(during, 10), Some(Refusal::Storm));
        assert_eq!(
            sim.landing_refusal(gale.starts.saturating_sub(60), 10),
            Some(Refusal::Storm),
            "a storm about to break also keeps the boat in"
        );
        let (ferry, _) = sim.tourist_ferry().unwrap();
        let calm = (0..400)
            .map(|day| day * 1440 + 11 * 60)
            .find(|&t| {
                storms::spell_at(42, t).is_none() && storms::spell_ahead(42, t, 180).is_none()
            })
            .unwrap();
        assert_eq!(sim.landing_refusal(calm, 10), None);
        let gusty = sim.s.data.ferry_max_wind(ferry) + 1;
        assert_eq!(sim.landing_refusal(calm, gusty), Some(Refusal::Wind));
    }

    #[test]
    fn a_full_inn_turns_the_party_away() {
        let mut sim = Sim::new(42, VILLAGE);
        let calm = (0..400)
            .map(|day| day * 1440 + 11 * 60)
            .find(|&t| {
                storms::spell_at(42, t).is_none() && storms::spell_ahead(42, t, 180).is_none()
            })
            .unwrap();
        let mut guest = 0;
        while let Some((room, slot)) = sim.available_inn_bed() {
            sim.s.inn_stays.insert(
                guest,
                inn::Stay::Booked {
                    room,
                    slot,
                    night: 1200,
                    outing: false,
                    leaving: false,
                    checkin: 0,
                },
            );
            guest += 1;
        }
        assert!(guest >= 2, "the inn has beds to fill");
        assert_eq!(sim.free_inn_beds(), 0);
        assert_eq!(sim.landing_refusal(calm, 10), Some(Refusal::InnFull));
        sim.s.inn_stays.remove(&0);
        assert_eq!(sim.landing_refusal(calm, 10), None);
    }

    #[test]
    fn tourists_are_not_residents() {
        let mut sim = Sim::new(42, VILLAGE);
        let data = &sim.s.data;
        let residents: usize = data.sites().iter().map(|s| s.residents).sum();
        let background = data.background_population();
        let roster = data.resident_count();
        let visitor = landing(&mut sim);
        let data = &sim.s.data;
        assert!(data.people[visitor].is_tourist());
        assert_eq!(
            data.sites().iter().map(|s| s.residents).sum::<usize>(),
            residents
        );
        assert_eq!(data.background_population(), background);
        assert_eq!(data.resident_count(), roster);
        // The visitor's bed is theirs and no resident guest can take it.
        let (room, slot) = sim.inn_bed(visitor).expect("a held bed");
        assert!(sim.available_inn_bed() != Some((room, slot)));
        // A save holds the visit, and the island still checks out.
        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).expect("a visit survives a save");
        assert_eq!(restored.tourist_trip(visitor), sim.tourist_trip(visitor));
    }

    #[test]
    fn a_visitor_boards_and_leaves_the_roster() {
        let mut sim = Sim::new(42, VILLAGE);
        let visitor = landing(&mut sim);
        let (_, harbor) = sim.tourist_ferry().unwrap();
        let bed = sim.inn_bed(visitor).unwrap();
        let mut trip = sim.tourist_trip(visitor).unwrap().clone();
        trip.stage = Stage::Leaving;
        sim.s.tourists.trips.insert(visitor, trip);
        assert_eq!(sim.get(visitor).room, harbor);
        assert!(sim.continue_tourist(visitor));
        assert!(!sim.s.data.people[visitor].is_active());
        assert!(sim.tourist_trip(visitor).is_none());
        assert_eq!(sim.tourists_departed(), 1);
        assert!(!sim.present[harbor].contains(&visitor));
        assert!(sim.inn_bed(visitor).is_none());
        assert_eq!(sim.available_inn_bed().map(|(room, _)| room), Some(bed.0));
        let left = sim
            .s
            .events
            .iter()
            .rev()
            .find(|e| e.system == "tourist")
            .expect("a departure event");
        assert_eq!((left.actor, left.kind.as_str()), (visitor, "left"));
        // The archived visitor is no longer scheduled, and a save restores.
        let (state, agents) = sim.snapshot();
        Sim::restore(state, agents).expect("a departure survives a save");
    }
}
