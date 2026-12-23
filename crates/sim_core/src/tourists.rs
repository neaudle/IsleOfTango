//! Occasional tourists: one or two visitors from the mainland who step off
//! the boat at the Reach harbour, cross on the Bay ferry, take a bed at the
//! Bakery Inn, see a few places through their ordinary day and go home the
//! same way. They have their own wake-ups and choices, but they are never
//! residents: population, site and census figures leave them out.
//!
//! Residents notice them. The innkeeper and the shopkeepers greet a visitor
//! in person (`tourist/welcomed`); a resident who met one tells others about
//! them in ordinary conversation for a few days (`tourist/mentioned`); and a
//! visitor who got on well with the resident they said goodbye to promises
//! to come back, and later takes the boat over again to see them
//! (`tourist/returned`), keeping the bonds and memories of the first stay.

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
pub const STORY: &str = "visitor's ferry story";
const AUDIENCE: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct StoryStop {
    room: Id,
    until: Minute,
    event: u64,
    next: Option<Id>,
    listeners: Vec<(Id, u64)>,
    previous: Vec<(Id, u64)>,
}
/// A visitor who has not reached the inn or the boat by then gives up the walk.
const STRANDED: Minute = 8 * 60;
const CHECK_IN_WAIT: Minute = 120;
/// How long a resident who met a visitor still brings them up in conversation.
const MENTION_FOR: Minute = 3 * 1440;
/// The most residents one resident tells about the same visitor.
const TELL_AT_MOST: usize = 6;
/// The bond a visitor needs with the resident they say goodbye to before
/// they promise to come back: a welcome alone is not enough, a good talk is.
const PROMISE_TRUST: i32 = 8;
const PROMISE_FAMILIAR: u32 = 10;
/// The soonest a visitor who promised comes back, and the most promises kept open.
const RETURN_AFTER: Minute = 4 * 1440;
const PROMISES: usize = 6;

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
    /// Residents who have already welcomed this visitor in person this stay.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub greeted: Vec<Id>,
    /// The resident a returning visitor came back to see.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub friend: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    story: Option<StoryStop>,
}

/// The visitor a resident last met in person, so they can tell others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Met {
    pub visitor: Id,
    pub event: u64,
    pub at: Minute,
    /// Who this resident has already told about the visitor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub told: Vec<Id>,
}

/// A visitor who left on good terms with a resident and said they would be back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Promise {
    pub visitor: Id,
    pub friend: Id,
    pub left: Minute,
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
    /// Per resident, the visitor they last met in person.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) met: BTreeMap<Id, Met>,
    /// Visitors who said they would come back, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) promised: Vec<Promise>,
}

impl Tourists {
    pub fn is_empty(&self) -> bool {
        self.trips.is_empty()
            && self.due.is_none()
            && self.refused.is_none()
            && self.departed == 0
            && self.met.is_empty()
            && self.promised.is_empty()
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
            if let Some(story) = &trip.story {
                let valid_audience = |audience: &[(Id, u64)]| {
                    audience.len() <= AUDIENCE
                        && audience.iter().enumerate().all(|(index, &(who, _))| {
                            who < agents
                                && self.data.people.get(who).is_some_and(|p| !p.is_tourist())
                                && !audience[..index].iter().any(|&(prior, _)| prior == who)
                        })
                };
                if !trip.seen.contains(&story.room)
                    || story.next.is_some_and(|next| !trip.sights.contains(&next))
                    || !valid_audience(&story.listeners)
                    || !valid_audience(&story.previous)
                {
                    return Err("invalid visitor story stop or audience".into());
                }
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
        let tourist = |i: Id| self.data.people.get(i).is_some_and(|p| p.is_tourist());
        let resident = |i: Id| self.data.people.get(i).is_some_and(|p| !p.is_tourist());
        for (&j, met) in &self.tourists.met {
            if j >= agents || !resident(j) || !tourist(met.visitor) {
                return Err("invalid visitor acquaintance".into());
            }
        }
        for promise in &self.tourists.promised {
            if !tourist(promise.visitor)
                || !resident(promise.friend)
                || self.tourists.trips.contains_key(&promise.visitor)
                || promise.visitor >= agents
                || promise.friend >= agents
            {
                return Err("invalid visitor promise".into());
            }
        }
        Ok(())
    }
}

impl Sim {
    /// The Bay ferry and the harbour at its far end.
    pub(super) fn tourist_ferry(&self) -> Option<(Id, Id)> {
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
        // Anyone a hearing ordered away and waiting at the harbour can board.
        self.note_boat_in();
        let party = arrival.party.min(self.free_inn_beds());
        let leave_at = (now / 1440 + arrival.nights) * 1440
            + 10 * 60
            + draw(self.s.seed, SALT + 2, now / 1440) % 150;
        let mut first = None;
        for n in 0..party {
            let Some((room, slot)) = self.available_inn_bed() else {
                break;
            };
            // A visitor who promised a resident they would come back takes
            // the first place on the boat; anyone with them is family.
            let id = match (n, self.take_promise()) {
                (0, Some(promise)) => self.return_tourist(promise, harbor, room, slot, leave_at),
                _ => self.add_tourist(harbor, room, slot, leave_at, n, first),
            };
            first.get_or_insert(id);
        }
    }

    /// The oldest promise that is due: long enough ago, with the friend
    /// still on the island and the visitor still away.
    fn take_promise(&mut self) -> Option<Promise> {
        let now = self.s.clock.now;
        let k = self.s.tourists.promised.iter().position(|p| {
            now >= p.left + RETURN_AFTER
                && self
                    .active_resident(p.friend)
                    .is_some_and(|q| !q.is_tourist())
                && !self.s.data.people[p.visitor].is_active()
        })?;
        Some(self.s.tourists.promised.remove(k))
    }

    /// The places a visitor means to see: two or three, starting where their
    /// own interest lies, and the market always among them.
    fn tourist_sights(&self, d: u64) -> Vec<Id> {
        let mut sights: Vec<Id> = SIGHTS
            .iter()
            .filter_map(|key| self.s.data.rooms.iter().position(|r| r.key == *key))
            .collect();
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
        sights
    }

    /// Put a visitor on the harbour, a fresh day ahead of them. A new visitor
    /// gets a new slot; a returning one keeps their bonds, memories and the
    /// things they took home, so the island knows them again.
    fn land_visitor(&mut self, id: Id, harbor: Id, n: usize, inventory: Vec<ItemStack>) {
        let now = self.s.clock.now;
        let mut agent = Self::opening_agent(
            self.s.seed,
            &self.s.data,
            &self.s.data.people[id],
            inventory,
        );
        agent.room = harbor;
        agent.target = harbor;
        agent.act = Wait;
        agent.start = now;
        agent.end = now + 2 + n as Minute;
        agent.hunger = 120;
        agent.money = PURSE;
        if let Some(old) = self.agents.get_mut(id) {
            let old = std::mem::replace(old, agent);
            let a = self.edit(id);
            a.bonds = old.bonds;
            a.memories = old.memories;
            a.observations = old.observations;
            a.money = old.money.max(PURSE);
        } else {
            self.agents.push(agent);
        }
        self.s.clock.schedule(now + 2 + n as Minute, id);
        self.present[harbor].insert(id);
    }

    /// A visitor who promised comes back on the boat to see their friend.
    fn return_tourist(
        &mut self,
        promise: Promise,
        harbor: Id,
        room: Id,
        slot: Id,
        leave_at: Minute,
    ) -> Id {
        let now = self.s.clock.now;
        let (id, friend) = (promise.visitor, promise.friend);
        let inventory = self.get(id).inventory.clone();
        let d = draw(self.s.seed ^ SALT as u64, id, now);
        let sights = self.tourist_sights(d);
        let friend_name = self.name(friend);
        let p = &mut self.s.data.people[id];
        p.inactive = false;
        p.home = room;
        p.job = room;
        p.friend = friend;
        p.goal = format!("See {friend_name} again");
        p.history += &format!(" Came back to see {friend_name}.");
        self.land_visitor(id, harbor, 0, inventory);
        let detail = format!(
            "{} came back over from the mainland to see {friend_name} again, as promised, and has bed {} in {} at the Bakery Inn.",
            self.name(id),
            slot + 1,
            self.s.data.rooms[room].name,
        );
        let event = self.log(
            id,
            "tourist",
            "returned",
            Some(friend),
            detail.clone(),
            Payload::InnStay,
            vec![promise.event],
        );
        self.remember(id, event, detail.clone());
        self.remember(friend, event, detail);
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
                greeted: vec![],
                friend: Some(friend),
                story: None,
            },
        );
        id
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
        // Keep visitor interests drawn from the same real leisure catalog as
        // residents; the former shorthand list had several unresolvable keys.
        let hobbies: Vec<&str> = self.s.data.hobbies.keys().map(String::as_str).collect();
        let desk = self.s.data.rooms.iter().position(|r| r.key == inn::DESK);
        let keeper = desk.and_then(|desk| self.s.data.specialty_proprietor(desk));
        let sights = self.tourist_sights(d);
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
            likes: hobbies[(d / 23) as usize % hobbies.len()].into(),
            dislikes: String::new(),
            favorite_meal: None,
            needs_step_free_path: false,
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
            stature: String::new(),
            build: String::new(),
            favorite_colour: String::new(),
            favorite_fabric: String::new(),
            favorite_brand: String::new(),
        };
        let inventory = vec![ItemStack::default(); self.s.data.items.len()];
        let data = &mut self.s.data;
        data.people.push(person);
        // Keep the bed table the shape a restore rebuilds, so a save taken
        // while a visitor is here resumes exactly (the visitor gets no home
        // bed; their inn bed is held by the stay).
        data.index.beds = data
            .build_beds(&data.index.walks)
            .expect("a visitor leaves home beds as they were");
        self.land_visitor(id, harbor, n, inventory);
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
                greeted: vec![],
                friend: None,
                story: None,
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

    pub(super) fn visitor_needs_innkeeper(&self, visitor: Id, keeper: Id) -> bool {
        self.s.tourists.trips.get(&visitor).is_some_and(|trip| {
            trip.stage == Stage::Arriving
                && self.s.clock.now < trip.arrived + CHECK_IN_WAIT
                && !trip.greeted.contains(&keeper)
        })
    }

    /// A visitor's own turn: the walk to the inn, the places seen and the
    /// walk back to the boat. Everything else is their ordinary choice.
    pub(super) fn continue_tourist(&mut self, i: Id) -> bool {
        if !self.s.tourists.trips.contains_key(&i) {
            return false;
        }
        self.welcome_visitor(i);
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
                let desk = self.s.data.rooms.iter().position(|r| r.key == inn::DESK);
                let keeper = desk.and_then(|desk| self.s.data.specialty_proprietor(desk));
                if let Some(desk) = desk
                    && keeper.is_some_and(|keeper| self.visitor_needs_innkeeper(i, keeper))
                {
                    if here == desk {
                        self.start(i, Rest, desk, 15);
                    } else {
                        self.inn_walk(i, desk);
                    }
                    return true;
                }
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
                self.open_visitor_story(i, &trip, here, event);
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

    fn open_visitor_story(&mut self, visitor: Id, trip: &Trip, room: Id, visit: u64) {
        // A small subset of existing arrivals have a story to share. The draw
        // belongs to the stay, so saving and loading cannot reroll it.
        if draw(self.s.seed ^ 0x5354_4f52_59, visitor, trip.arrived) % 4 != 0
            || self.s.clock.now + LINGER > trip.leave_at
        {
            return;
        }
        let previous = match &trip.story {
            None => vec![],
            // An unheard telling leaves the visitor free to try at another sight.
            Some(stop) if stop.previous.is_empty() && stop.listeners.is_empty() => vec![],
            Some(stop) if stop.next == Some(room) && !stop.listeners.is_empty() => {
                stop.listeners.clone()
            }
            Some(_) => return,
        };
        let next = if previous.is_empty() {
            self.next_sight(visitor)
        } else {
            None
        };
        let place = &self.s.data.rooms[room].name;
        let mut detail = if let Some(first) = trip.story.as_ref().filter(|_| !previous.is_empty()) {
            format!(
                "At {place}, {} picked up the story with their first stop after the inn, {}.",
                self.name(visitor),
                self.s.data.rooms[first.room].name
            )
        } else {
            format!(
                "At {place}, {} told how they changed boats at the Reach and found a bed at the Bakery Inn.",
                self.name(visitor)
            )
        };
        if let Some(next) = next {
            detail.push_str(&format!(
                " They said they were heading to {} next.",
                self.s.data.rooms[next].name
            ));
        }
        let event = self.log(
            visitor,
            "tourist",
            "told ferry story",
            None,
            detail,
            Payload::InnStay,
            vec![visit],
        );
        let now = self.s.clock.now;
        let trip = self.s.tourists.trips.get_mut(&visitor).unwrap();
        trip.story = Some(StoryStop {
            room,
            until: now + LINGER,
            event,
            next,
            listeners: vec![],
            previous,
        });
        trip.event = event;
    }

    fn live_story(&self, visitor: Id) -> Option<&StoryStop> {
        let trip = self.s.tourists.trips.get(&visitor)?;
        let stop = trip.story.as_ref()?;
        let a = self.get(visitor);
        (trip.stage == Stage::Staying
            && self.s.clock.now < stop.until
            && a.act == Rest
            && a.room == stop.room
            && a.end == stop.until)
            .then_some(stop)
    }

    pub(super) fn story_option(&self, i: Id, visitor: Id) -> Option<(Id, Minute, &'static str)> {
        let stop = self.live_story(visitor)?;
        let p = self.active_resident(i)?;
        let a = self.get(i);
        let returning = stop.previous.iter().any(|&(who, _)| who == i);
        if p.is_tourist()
            || p.machine.is_some()
            || p.born_at.is_some()
            || self.on_shift(i)
            || a.hunger >= 190
            || a.fatigue >= 740
            || a.ill_until > self.s.clock.now
            || stop.listeners.len() >= AUDIENCE
            || stop.listeners.iter().any(|&(who, _)| who == i)
            || (!returning && self.s.data.district(a.room) != self.s.data.district(stop.room))
        {
            return None;
        }
        let walk = if a.room == stop.room {
            0
        } else {
            self.walk_estimate(i, a.room, stop.room)?
        };
        // A resident who knows the story can make a longer trip if there is
        // still time to listen. A first encounter stays close to the sight.
        if (!returning && walk > 12) || self.s.clock.now + walk + 8 > stop.until {
            return None;
        }
        let (opens, _) = self.workday(i);
        let now = self.s.clock.now;
        let until_shift = (opens % 1440 + 1440 - now % 1440) % 1440;
        if !self.free_day() && until_shift < stop.until - now {
            return None;
        }
        let motive = if returning {
            "wanted to hear the visitor again"
        } else if p.social >= p.community && p.social >= 45 {
            "was curious about the mainland crossing"
        } else if p.community >= 50 {
            "wanted to hear a newcomer's first impressions"
        } else {
            return None;
        };
        Some((stop.room, walk, motive))
    }

    pub(super) fn listen_to_visitor(&mut self, i: Id, visitor: Id) {
        let Some((room, 0, motive)) = self.story_option(i, visitor) else {
            return self.fail(i, "the visitor's story is no longer an option");
        };
        let stop = self.live_story(visitor).unwrap();
        let (until, story) = (stop.until, stop.event);
        let earlier = stop
            .previous
            .iter()
            .find(|&&(who, _)| who == i)
            .map(|&(_, event)| event);
        let mut parents = vec![story];
        parents.extend(earlier);
        let subject = if stop.previous.is_empty() {
            "account of changing boats at the Reach"
        } else {
            "story of their first stop after the inn"
        };
        let detail = format!(
            "{} {} and stopped to hear {}'s {subject} at {}.",
            self.name(i),
            motive,
            self.name(visitor),
            self.s.data.rooms[room].name
        );
        let kind = if earlier.is_some() {
            "heard visitor again"
        } else {
            "stopped for ferry story"
        };
        let event = self.log(
            i,
            "tourist",
            kind,
            Some(visitor),
            detail.clone(),
            Payload::InnStay,
            parents,
        );
        self.remember(i, event, detail);
        self.s.tourists.met.insert(
            i,
            Met {
                visitor,
                event,
                at: self.s.clock.now,
                told: vec![],
            },
        );
        self.s
            .tourists
            .trips
            .get_mut(&visitor)
            .unwrap()
            .story
            .as_mut()
            .unwrap()
            .listeners
            .push((i, event));
        self.start(i, Rest, room, until - self.s.clock.now);
    }

    /// Speaker, room, and position in the audience. Position zero is the speaker.
    pub fn visitor_story_place(&self, i: Id) -> Option<(Id, Id, usize)> {
        for &visitor in self.s.tourists.trips.keys() {
            let Some(stop) = self.live_story(visitor) else {
                continue;
            };
            if visitor == i {
                return Some((visitor, stop.room, 0));
            }
            let a = self.get(i);
            if a.act == Rest
                && a.end == stop.until
                && a.room == stop.room
                && let Some(slot) = stop.listeners.iter().position(|&(who, _)| who == i)
            {
                return Some((visitor, stop.room, slot + 1));
            }
        }
        None
    }

    /// Whoever keeps the place a visitor has walked into, or the friend they
    /// came back for, says hello in person: the innkeeper at check-in, a
    /// shopkeeper behind their own counter. Each greets a visitor once a stay.
    /// The keeper carries the meeting off as something to tell people about.
    fn welcome_visitor(&mut self, i: Id) {
        let Some(trip) = self.s.tourists.trips.get(&i).cloned() else {
            return;
        };
        if trip.stage == Stage::Leaving {
            return;
        }
        let here = self.get(i).room;
        let desk = self.s.data.rooms.iter().position(|r| r.key == inn::DESK);
        let at_inn = here == trip.room || Some(here) == desk;
        let keeper = self.s.data.specialty_proprietor(here).or_else(|| {
            at_inn
                .then(|| desk.and_then(|d| self.s.data.specialty_proprietor(d)))
                .flatten()
        });
        let near = |sim: &Self, k: Id| {
            let room = sim.get(k).room;
            room == here || (at_inn && Some(room) == desk)
        };
        let host = trip
            .friend
            .filter(|&f| self.get(f).room == here)
            .into_iter()
            .chain(keeper.filter(|&k| near(self, k)))
            .find(|&k| {
                !trip.greeted.contains(&k)
                    && self
                        .active_resident(k)
                        .is_some_and(|p| !p.is_tourist() && p.machine.is_none())
                    && !matches!(self.get(k).act, Sleep | Travel)
            });
        let Some(k) = host else {
            return;
        };
        let place = &self.s.data.rooms[here].name;
        let next = trip
            .sights
            .iter()
            .find(|&&r| !trip.seen.contains(&r) && r != here)
            .map(|&r| self.s.data.rooms[r].name.clone());
        let detail = if trip.friend == Some(k) {
            format!(
                "{} was glad to see {} back on the island and stopped to catch up at {place}.",
                self.name(k),
                self.name(i)
            )
        } else if at_inn {
            let tip = next.map_or(String::new(), |n| format!(" and told them not to miss {n}"));
            format!(
                "{} welcomed {}, a visitor from the mainland, to the Bakery Inn{tip}.",
                self.name(k),
                self.name(i)
            )
        } else {
            format!(
                "{} greeted {}, a visitor from the mainland, at {place} and asked how they were finding Lantern Bay.",
                self.name(k),
                self.name(i)
            )
        };
        let event = self.log(
            k,
            "tourist",
            "welcomed",
            Some(i),
            detail.clone(),
            Payload::InnStay,
            vec![trip.event],
        );
        for (x, y) in [(k, i), (i, k)] {
            let bond = self.edit(x).bonds.entry(y).or_default();
            bond.trust = (bond.trust + 2).min(40);
            bond.familiar += 3;
            bond.cause = event;
        }
        self.remember(k, event, detail.clone());
        self.remember(i, event, detail);
        let now = self.s.clock.now;
        self.s.tourists.met.insert(
            k,
            Met {
                visitor: i,
                event,
                at: now,
                told: vec![],
            },
        );
        if let Some(t) = self.s.tourists.trips.get_mut(&i) {
            t.greeted.push(k);
            t.event = event;
        }
    }

    /// In an ordinary conversation, a resident who met a visitor lately tells
    /// the other about them: who they were, and whether they are still at the
    /// inn or have gone home. Only first-hand meetings are passed on, once to
    /// each listener.
    pub(super) fn mention_visitor(&mut self, i: Id, j: Id, conversation: u64) {
        if self.s.tourists.met.is_empty() {
            return;
        }
        let now = self.s.clock.now;
        for (teller, listener) in [(i, j), (j, i)] {
            let Some(met) = self.s.tourists.met.get(&teller) else {
                continue;
            };
            let resident = |x: Id| !self.s.data.people[x].is_tourist();
            if now > met.at + MENTION_FOR
                || met.told.len() >= TELL_AT_MOST
                || met.told.contains(&listener)
                || listener == met.visitor
                || !resident(teller)
                || !resident(listener)
                || self
                    .s
                    .tourists
                    .met
                    .get(&listener)
                    .is_some_and(|m| m.visitor == met.visitor)
            {
                continue;
            }
            let (visitor, source) = (met.visitor, met.event);
            let whereabouts = match self.s.tourists.trips.get(&visitor) {
                Some(trip) => match trip.seen.last() {
                    Some(&r) => format!(
                        "staying at the Bakery Inn, who had been out to {}",
                        self.s.data.rooms[r].name
                    ),
                    None => "staying at the Bakery Inn".to_string(),
                },
                None => "who has since gone home on the boat".to_string(),
            };
            let note = format!(
                "{} told {} about {}, a visitor from the mainland {whereabouts}.",
                self.name(teller),
                self.name(listener),
                self.name(visitor)
            );
            let event = self.log(
                teller,
                "tourist",
                "mentioned",
                Some(listener),
                note.clone(),
                Payload::InnStay,
                vec![source, conversation],
            );
            self.remember(listener, event, note);
            if let Some(m) = self.s.tourists.met.get_mut(&teller) {
                m.told.push(listener);
            }
            break;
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
        // A visitor who got on well with that resident means to come back.
        let promise = friend.filter(|&j| {
            self.get(i)
                .bonds
                .get(&j)
                .is_some_and(|b| b.trust >= PROMISE_TRUST && b.familiar >= PROMISE_FAMILIAR)
        });
        if let Some(j) = friend {
            detail += &format!(", and said goodbye to {}", self.name(j));
        }
        if promise.is_some() {
            detail += ", promising to come back";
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
        if let Some(j) = promise {
            let promised = &mut self.s.tourists.promised;
            promised.retain(|p| p.visitor != i);
            if promised.len() >= PROMISES {
                promised.remove(0);
            }
            promised.push(Promise {
                visitor: i,
                friend: j,
                left: self.s.clock.now,
                event,
            });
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
pub(crate) mod tests {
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
        assert!(data.hobbies.contains_key(&data.people[visitor].likes));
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

    #[test]
    fn a_visitor_who_got_on_well_comes_back_to_see_their_friend() {
        let mut sim = Sim::new(42, VILLAGE);
        let visitor = landing(&mut sim);
        let (_, harbor) = sim.tourist_ferry().unwrap();
        let friend = sim
            .s
            .data
            .active_residents()
            .find(|p| !p.is_tourist() && p.machine.is_none())
            .map(|p| p.id)
            .unwrap();
        sim.edit(visitor).bonds.insert(
            friend,
            Bond {
                trust: PROMISE_TRUST,
                familiar: PROMISE_FAMILIAR + 5,
                ..Default::default()
            },
        );
        let mut trip = sim.tourist_trip(visitor).unwrap().clone();
        trip.stage = Stage::Leaving;
        sim.s.tourists.trips.insert(visitor, trip);
        // The real loop has already taken this turn off the clock.
        let end = sim.get(visitor).end;
        assert!(sim.s.clock.queue.remove(&(end, visitor)));
        assert!(sim.continue_tourist(visitor));
        let promise = sim.s.tourists.promised.last().cloned().expect("a promise");
        assert_eq!((promise.visitor, promise.friend), (visitor, friend));
        assert!(
            sim.get(friend)
                .memories
                .iter()
                .any(|(e, note)| *e == promise.event && note.contains("promising to come back"))
        );
        // Too soon, nobody comes. When the wait is over the same person does.
        assert!(sim.take_promise().is_none());
        let promise = sim.s.tourists.promised.remove(0);
        let (room, slot) = sim.available_inn_bed().unwrap();
        let now = sim.s.clock.now;
        let back = sim.return_tourist(promise, harbor, room, slot, now + 1440);
        assert_eq!(back, visitor);
        assert!(sim.s.data.people[visitor].is_active());
        assert_eq!(sim.tourist_trip(visitor).unwrap().friend, Some(friend));
        assert!(
            sim.get(visitor).bonds.contains_key(&friend),
            "they know each other"
        );
        let (state, agents) = sim.snapshot();
        Sim::restore(state, agents).expect("a return survives a save");
    }

    #[test]
    fn ordinary_ferry_story_following_survives_reload() {
        let mut sim = Sim::new(42, VILLAGE);
        let mut occasions = BTreeSet::new();
        let mut heard_again = false;
        let mut checked_reload = false;
        for now in (5..=28 * 1440).step_by(5) {
            sim.advance(now);
            let mut first = None;
            for (visitor, _) in sim.tourists() {
                if let Some(stop) = sim.live_story(visitor)
                    && let Some(&(listener, _)) = stop.listeners.first()
                {
                    occasions.insert(visitor);
                    heard_again |= stop
                        .listeners
                        .iter()
                        .any(|&(who, _)| stop.previous.iter().any(|&(prior, _)| prior == who));
                    first = Some((visitor, listener));
                }
            }
            if !checked_reload && let Some((visitor, listener)) = first {
                let (state, agents) = sim.snapshot();
                let mut control = Sim::restore(state.clone(), agents.clone()).unwrap();
                let restored = Sim::restore(state, agents).unwrap();
                let place = sim.visitor_story_place(listener).unwrap();
                assert_eq!(restored.visitor_story_place(listener), Some(place));
                assert!(
                    restored.story_option(listener, visitor).is_none(),
                    "already heard this telling"
                );
                control.s.tourists.trips.get_mut(&visitor).unwrap().story = None;
                assert!(control.visitor_story_place(listener).is_none());
                assert!(
                    (0..control.agents.len()).all(|i| control.story_option(i, visitor).is_none())
                );
                sim = restored;
                checked_reload = true;
            }
            if checked_reload && heard_again && occasions.len() >= 2 {
                return;
            }
        }
        panic!(
            "seed 42 in 28 days: {} visitor occasions, repeat listener {heard_again}, reload {checked_reload}",
            occasions.len()
        );
    }

    /// The acceptance run: an ordinary island over a few days, with no forced
    /// visitor. Somebody who keeps a place greets a visitor, and some
    /// resident remembers a named visitor for more than the goodbye. The
    /// memories are bounded, so each day is checked as it ends.
    #[test]
    pub(crate) fn residents_notice_visitors_in_an_ordinary_run() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.event_capture = Some(crate::events::EventCapture {
            filter: |event| event.system == "tourist",
            captured: Vec::new(),
            last: sim.s.stats.events,
        });
        let (mut welcomed, mut noticed) = (false, false);
        for day in 1..=12 {
            sim.advance(day * 1440);
            let tourist = |i: Id| sim.s.data.people.get(i).is_some_and(|p| p.is_tourist());
            welcomed |= sim
                .event_capture
                .as_ref()
                .unwrap()
                .captured
                .iter()
                .any(|e| e.kind == "welcomed" && !tourist(e.actor) && e.peer.is_some_and(tourist));
            let visitors: Vec<&str> = sim
                .s
                .data
                .people
                .iter()
                .filter(|p| p.is_tourist())
                .map(|p| p.name.as_str())
                .collect();
            noticed |= (0..sim.agents.len())
                .filter(|&i| !tourist(i))
                .flat_map(|i| sim.get(i).memories.iter())
                .any(|(_, note)| {
                    !note.contains("took the boat home")
                        && visitors.iter().any(|v| note.contains(v))
                });
            if welcomed && noticed {
                break;
            }
        }
        let trace = || {
            sim.event_capture
                .as_ref()
                .unwrap()
                .captured
                .iter()
                .map(|e| (e.time, e.detail.as_str()))
                .collect::<Vec<_>>()
        };
        assert!(welcomed, "a resident welcomed a visitor: {:?}", trace());
        assert!(
            noticed,
            "a resident remembers a visitor by name: {:?}",
            trace()
        );
    }
}
