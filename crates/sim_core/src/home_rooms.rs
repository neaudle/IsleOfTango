//! Rooms inside a home. A cottage hall is the household's kitchen and common
//! room; the bedrooms and bathroom that open off it (`content/rooms/`, a
//! private room whose parent is the hall) are where a resident goes for a wash
//! or some quiet. When a resident rests at home they choose between these
//! rooms by what the body wants (a wash after a long shift or a cold walk, a
//! lie-down when ill or worn out), by their temper for company, and by who is
//! already in each room or on the way to it. A room someone else holds is
//! passed over for the next best, and a room taken while they were walking
//! home is given up at the hall door for another, so two bodies never share
//! one bathroom.
//!
//! Homes without inner rooms keep resting in their one room, as before.

use super::*;

/// What a room inside a home is for, read from its key's last word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomUse {
    /// The hall: kitchen, table and the household's company.
    Common,
    Bedroom,
    Bathroom,
}

/// Strain at which a resident home from work wants a wash first: about four
/// hours on their feet.
const WASH_STRAIN: i32 = 240;
/// Cold at which a resident in from the weather wants a hot wash.
const WASH_COLD: i32 = 30;
pub(super) const HYGIENE: &str = "personal wash";
const WASH_THRESHOLD: u16 = 200;

pub(super) const fn full_freshness() -> u16 {
    1000
}

pub(super) const MORNING_WASH: &str = "morning wash";
/// Fatigue at which a rest is a lie-down in a bedroom.
const LIE_DOWN: i32 = 600;
/// Below this sociability a resident would rather rest out of company.
const RESERVED: i32 = 40;

impl Content {
    /// What a room is for. Only rooms that open off a hall of the same
    /// household are bedrooms or bathrooms; every home's own room is its hall.
    pub fn room_use(&self, room: Id) -> RoomUse {
        let Some(r) = self.rooms.get(room) else {
            return RoomUse::Common;
        };
        if r.rule() != Entry::Household || self.household_room(room) == room {
            RoomUse::Common
        } else if r.key.ends_with("bathroom") {
            RoomUse::Bathroom
        } else if r.key.ends_with("bedroom") {
            RoomUse::Bedroom
        } else {
            RoomUse::Common
        }
    }

    /// The rooms that open off a home's hall, in content order.
    pub fn home_annexes(&self, home: Id) -> Vec<Id> {
        (0..self.rooms.len())
            .filter(|&j| {
                j != home
                    && self.rooms[j].rule() == Entry::Household
                    && self.household_room(j) == home
            })
            .collect()
    }

    /// Prefer bedrooms, then other private inner rooms, then the hall.
    pub(super) fn home_bed_rooms(&self, home: Id) -> impl Iterator<Item = Id> + '_ {
        let inner = self.rooms.iter().enumerate().filter(move |(room, r)| {
            *room != home
                && !r.beds.is_empty()
                && r.rule() == Entry::Household
                && self.household_room(*room) == home
        });
        inner
            .clone()
            .filter(|(room, _)| self.room_use(*room) == RoomUse::Bedroom)
            .chain(inner.filter(|(room, _)| self.room_use(*room) != RoomUse::Bedroom))
            .map(|(room, _)| room)
            .chain(std::iter::once(home).filter(|&room| !self.rooms[room].beds.is_empty()))
    }

    /// Whether this room is the main room of a home with sleeping places.
    pub fn is_home(&self, room: Id) -> bool {
        self.rooms[room].rule() == Entry::Household
            && self.household_room(room) == room
            && (!self.rooms[room].beds.is_empty() || self.home_bed_rooms(room).next().is_some())
    }

    /// The part of an inner room's name after its hall's: "west bedroom".
    pub fn inner_room_name(&self, room: Id) -> &str {
        let name = self.rooms[room].name.as_str();
        let hall = &self.rooms[self.household_room(room)].name;
        name.strip_prefix(hall.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(name)
    }
}

/// Where at home a rest is taken, and the plain reason when the choice is
/// worth telling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HomeRoom {
    pub room: Id,
    pub why: Option<String>,
}

fn names(d: &Content, who: &[Id]) -> String {
    let names: Vec<&str> = who.iter().map(|&j| d.people[j].name.as_str()).collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => (*one).into(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

impl Sim {
    /// Who besides `i` is in `room`, or has set out for it.
    pub(super) fn room_holders(&self, i: Id, room: Id) -> Vec<Id> {
        let home = self.s.data.household_room(room);
        let mut out: Vec<Id> = self.present[room]
            .iter()
            .copied()
            .filter(|&j| j != i)
            .collect();
        for j in self.household(home) {
            let b = self.get(j);
            if j != i
                && !out.contains(&j)
                && b.room != room
                && b.plan.as_ref().is_some_and(|p| p.to == room)
            {
                out.push(j);
            }
        }
        out
    }

    /// Who besides `i` is in `room` or stepping through its door this minute.
    fn room_taken_by(&self, i: Id, room: Id) -> Vec<Id> {
        let home = self.s.data.household_room(room);
        let mut out: Vec<Id> = self.present[room]
            .iter()
            .copied()
            .filter(|&j| j != i)
            .collect();
        for j in self.household(home) {
            let b = self.get(j);
            if j != i && !out.contains(&j) && b.act == Travel && b.target == room {
                out.push(j);
            }
        }
        out
    }

    fn bathroom_usable_now(&self, _room: Id) -> bool {
        #[cfg(test)]
        if self.unavailable_bathroom == Some(_room) {
            return false;
        }
        // Add water and warmth checks here when utilities-water-supply-and-interruptions
        // and thermal-room-zones-and-local-warmth are ready for integration.
        true
    }

    pub(super) fn wash_route_open(&self, i: Id, to: Id) -> bool {
        let here = self.get(i).room;
        self.bathroom_usable_now(to)
            && self.wastewater_room_open(to)
            && self.access(i, here, to, Some(Rest)).is_ok_and(|route| {
                std::iter::once(here)
                    .chain(route.path.iter().copied())
                    .zip(route.path.iter().copied())
                    .all(|(from, next)| self.closure_on(i, from, next).is_none())
            })
    }

    /// A short wash before the day's first choice, when waking in a home bed.
    pub(super) fn morning_wash_plan(&self, i: Id) -> Option<Plan> {
        let d = &self.s.data;
        let a = self.get(i);
        if !matches!(a.act, Wake | Sleep)
            || !(5..11).contains(&(self.s.clock.now % 1440 / 60))
            || d.bed_location(i)?.0 != a.room
        {
            return None;
        }
        let to = d.home_annexes(d.people[i].home).into_iter().find(|&room| {
            d.room_use(room) == RoomUse::Bathroom
                && self.room_holders(i, room).is_empty()
                && self.wash_route_open(i, room)
        })?;
        Some(Plan {
            visit: None,
            packed: None,
            act: Rest,
            to,
            peer: None,
            score: 0,
            errand: None,
            chore: None,
            why: Some(Reason {
                provider: MORNING_WASH.into(),
                need: Need::Ease,
                room_choice: Some("They went for a wash after waking up.".into()),
                committed: true,
                ..Reason::default()
            }),
        })
    }

    pub(super) fn hygiene_plan(&self, i: Id) -> Option<Plan> {
        let d = &self.s.data;
        let a = self.get(i);
        let person = &d.people[i];
        if person.machine.is_some()
            || person.is_tourist()
            || a.freshness > WASH_THRESHOLD
            || a.retry_hygiene > self.s.clock.now
        {
            return None;
        }
        let rooms = d.home_annexes(person.home);
        let mut baths = rooms
            .into_iter()
            .filter(|&r| d.room_use(r) == RoomUse::Bathroom);
        let first = baths.next();
        let to = first
            .into_iter()
            .chain(baths)
            .find(|&r| self.wash_route_open(i, r) && self.room_holders(i, r).is_empty())
            .or(first)
            .unwrap_or(a.room);
        Some(Plan {
            visit: None,
            packed: None,
            act: Rest,
            to,
            peer: None,
            score: 0,
            errand: None,
            chore: None,
            why: Some(Reason {
                provider: HYGIENE.into(),
                need: Need::Ease,
                room_choice: Some("They wanted a wash because they felt unclean.".into()),
                committed: true,
                ..Reason::default()
            }),
        })
    }

    /// Recheck in turn order, including after each leg of a queued walk.
    pub(super) fn defer_hygiene(&mut self, i: Id, to: Id) -> bool {
        let d = &self.s.data;
        let here = self.get(i).room;
        let person = &d.people[i];
        let (reason, holder) =
            if d.room_use(to) != RoomUse::Bathroom || d.household_room(to) != person.home {
                ("there was no bathroom at home".to_owned(), None)
            } else if !self.wash_route_open(i, to) {
                (
                    format!("{} was closed or unreachable", d.rooms[to].name),
                    None,
                )
            } else if let Some(&holder) = self.room_holders(i, to).first() {
                (
                    format!(
                        "{} was using or heading to {}",
                        d.people[holder].name, d.rooms[to].name
                    ),
                    Some(holder),
                )
            } else {
                return false;
            };
        let detail = format!("{} put off washing because {reason}.", person.name);
        self.log(
            i,
            "home",
            "wash deferred",
            holder,
            detail,
            Payload::HomeRoom {
                wanted: to,
                chose: here,
            },
            vec![],
        );
        let retry = self.s.clock.now + if holder.is_some() { 30 } else { 360 };
        self.edit(i).retry_hygiene = retry;
        true
    }

    pub(super) fn settle_hygiene(&mut self, i: Id, act: Act, room: Id, minutes: Minute) {
        if self.s.data.people[i].machine.is_some() {
            return;
        }
        if act == Rest
            && self.s.data.room_use(room) == RoomUse::Bathroom
            && self.get(i).room == room
            && self.wash_route_open(i, room)
        {
            self.edit(i).freshness = full_freshness();
            self.soil(self.s.data.household_room(room), 1, 0);
            self.note_hygiene(
                i,
                room,
                "wash finished",
                "finished washing and felt fresh again in",
            );
            return;
        }
        let rate = match act {
            Work => 3,
            Travel => 2,
            _ => 1,
        };
        let loss = minutes
            .saturating_mul(rate)
            .min(u64::from(full_freshness())) as u16;
        let a = self.edit(i);
        a.freshness = a.freshness.saturating_sub(loss);
    }

    pub(super) fn note_hygiene(&mut self, i: Id, room: Id, kind: &str, action: &str) {
        let d = &self.s.data;
        self.log(
            i,
            "home",
            kind,
            None,
            format!("{} {action} {}.", d.people[i].name, d.rooms[room].name),
            Payload::HomeRoom {
                wanted: room,
                chose: room,
            },
            vec![],
        );
    }

    /// The room a resident rests in at home. Read-only, so the decision can
    /// weigh it.
    pub fn home_rest_room(&self, i: Id) -> HomeRoom {
        let d = &self.s.data;
        let p = &d.people[i];
        let home = p.home;
        let plain = HomeRoom {
            room: home,
            why: None,
        };
        if p.machine.is_some() {
            return plain;
        }
        let annexes = d.home_annexes(home);
        if annexes.is_empty() {
            return plain;
        }
        let a = self.get(i);
        // Company is whoever is in the hall now, not on the way to it.
        let company: Vec<Id> = self.present[home]
            .iter()
            .copied()
            .filter(|&j| j != i && d.people.get(j).is_some_and(|q| q.machine.is_none()))
            .collect();
        // The first room they wanted and who holds it, once one is passed over.
        let mut taken: Option<(Id, Vec<Id>)> = None;
        let cold = a.cold >= WASH_COLD;
        if (cold || a.strain >= WASH_STRAIN)
            && let Some(&bath) = annexes
                .iter()
                .find(|&&r| d.room_use(r) == RoomUse::Bathroom)
        {
            let held = self.room_holders(i, bath);
            if held.is_empty() && self.wash_route_open(i, bath) {
                let why = if cold {
                    "They came in cold and wanted a hot wash."
                } else {
                    "They wanted a wash after a long day's work."
                };
                return HomeRoom {
                    room: bath,
                    why: Some(why.into()),
                };
            }
            if !held.is_empty() {
                taken = Some((bath, held));
            }
        }
        let ill = a.ill_until > self.s.clock.now;
        let tired = a.fatigue >= LIE_DOWN;
        let shy =
            p.social < RESERVED || matches!(p.dislikes.as_str(), "noise" | "crowds" | "gossip");
        if ill || tired || (shy && !company.is_empty()) {
            for &r in annexes
                .iter()
                .filter(|&&r| d.room_use(r) == RoomUse::Bedroom)
            {
                let held = self.room_holders(i, r);
                if !held.is_empty() {
                    if taken.is_none() {
                        taken = Some((r, held));
                    }
                    continue;
                }
                let why = match &taken {
                    Some((first, held)) => format!(
                        "{} had the {}, so they went to the {} instead.",
                        names(d, held),
                        d.inner_room_name(*first),
                        d.inner_room_name(r)
                    ),
                    None if ill => "They were unwell and wanted a quiet room.".into(),
                    None if tired => "They were worn out and went to lie down.".into(),
                    None => format!(
                        "{} {} in the hall, so they went somewhere quiet.",
                        names(d, &company),
                        if company.len() == 1 { "was" } else { "were" }
                    ),
                };
                return HomeRoom {
                    room: r,
                    why: Some(why),
                };
            }
        }
        let why = match taken {
            Some((first, held)) => Some(format!(
                "{} had the {}, so they rested in the hall.",
                names(d, &held),
                d.inner_room_name(first)
            )),
            None if !company.is_empty() => Some(format!(
                "They sat down in the hall with {}.",
                names(d, &company)
            )),
            None => None,
        };
        HomeRoom { room: home, why }
    }

    pub(super) fn note_snow_company(&mut self, i: Id, plan: &Plan) {
        let home = self.s.data.people[i].home;
        if plan.to != home || !matches!(plan.act, Personal | Eat) || !self.snowed_in(i) {
            return;
        }
        let Some(peer) = self.present[home].iter().copied().find(|&j| {
            j != i
                && self.s.data.people[j].home == home
                && self.s.data.people[j].machine.is_none()
                && matches!(self.get(j).act, Personal | Eat | Talk | Rest)
        }) else {
            return;
        };
        let today = self.s.clock.now / 1440;
        if self
            .s
            .events
            .iter()
            .rev()
            .take_while(|e| e.time / 1440 == today)
            .any(|e| e.room == home && e.kind == "sheltering from snow")
        {
            return;
        }
        self.log(
            i,
            "home",
            "sheltering from snow",
            Some(peer),
            format!(
                "{} spent time indoors with {} at {} while snow fell.",
                self.s.data.people[i].name,
                self.s.data.people[peer].name,
                self.s.data.rooms[home].name
            ),
            Payload::Activity {
                act: plan.act,
                object: None,
                hobby: self.get(i).session,
                precip: false,
            },
            vec![],
        );
    }

    /// At the hall door: a resident heading into an inner room that someone
    /// else has just taken turns to the next best room instead, and the
    /// household sees them do it. Returns whether the plan changed.
    pub(super) fn reroute_at_home_door(&mut self, i: Id, plan: &mut Plan) -> bool {
        let d = &self.s.data;
        let to = plan.to;
        let home = d.people[i].home;
        if plan.act != Rest || to == home || d.household_room(to) != home {
            return false;
        }
        let morning = plan
            .why
            .as_ref()
            .is_some_and(|why| why.provider == MORNING_WASH);
        if morning && !self.wash_route_open(i, to) {
            plan.to = home;
            if let Some(reason) = &mut plan.why {
                reason.room_choice =
                    Some("The bathroom was closed, so they went to the hall.".into());
            }
            return true;
        }
        if !morning && d.rooms[to].parent != self.get(i).room {
            return false;
        }
        let held = if morning {
            self.room_holders(i, to)
        } else {
            self.room_taken_by(i, to)
        };
        if held.is_empty() {
            return false;
        }
        let pick = self.home_rest_room(i);
        if pick.room == to {
            return false;
        }
        let d = &self.s.data;
        let detail = format!(
            "{} found the {} taken by {} and went to the {} instead.",
            d.people[i].name,
            d.inner_room_name(to),
            names(d, &held),
            if pick.room == home {
                "hall"
            } else {
                d.inner_room_name(pick.room)
            }
        );
        let why = format!(
            "{} had the {}, so they changed rooms.",
            names(d, &held),
            d.inner_room_name(to)
        );
        self.log(
            i,
            "home",
            "room taken",
            held.first().copied(),
            detail,
            Payload::HomeRoom {
                wanted: to,
                chose: pick.room,
            },
            vec![],
        );
        plan.to = pick.room;
        if let Some(reason) = &mut plan.why {
            reason.room_choice = Some(why);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(d: &Content, key: &str) -> Id {
        crate::tests::room(d, key)
    }

    /// Stand resident `i` in `room`, as a finished walk would leave them.
    fn put(sim: &mut Sim, i: Id, room: Id) {
        let old = sim.get(i).room;
        sim.present[old].remove(&i);
        sim.present[room].insert(i);
        let a = sim.edit(i);
        a.room = room;
        a.target = room;
        a.act = Wait;
        a.plan = None;
    }

    #[test]
    fn two_homes_have_halls_bedrooms_and_bathrooms() {
        let sim = Sim::new(42, VILLAGE);
        let d = &sim.s.data;
        for hall in ["light-cottage", "kitt-cottage-north"] {
            let hall = room(d, hall);
            let uses: Vec<RoomUse> = d
                .home_annexes(hall)
                .into_iter()
                .map(|r| d.room_use(r))
                .collect();
            assert_eq!(d.room_use(hall), RoomUse::Common);
            assert!(uses.contains(&RoomUse::Bedroom), "{uses:?}");
            assert!(uses.contains(&RoomUse::Bathroom), "{uses:?}");
            assert!(!sim.household(hall).is_empty());
            for r in d.home_annexes(hall) {
                let keeper = sim.household(hall)[0];
                assert_eq!(d.route_for(keeper, hall, r), Some(vec![r]));
                assert!(d.door(r).is_some());
            }
        }
        assert_eq!(
            d.inner_room_name(room(d, "kitt-cottage-north-west-bedroom")),
            "west bedroom"
        );
    }

    #[test]
    fn north_cottage_walks_to_separate_beds_at_night() {
        let mut sim = Sim::new(42, ISLAND);
        let d = &sim.s.data;
        let hall = room(d, "kitt-cottage-north");
        let household = sim.household(hall);
        let beds: BTreeMap<_, _> = household
            .iter()
            .map(|&i| (i, d.bed_location(i).expect("a household bed")))
            .collect();
        assert_eq!(beds.len(), 4);
        assert_eq!(beds.values().collect::<BTreeSet<_>>().len(), 4);
        assert!(beds.values().all(|&(room, _)| {
            d.household_room(room) == hall && d.room_use(room) == RoomUse::Bedroom
        }));

        let mut crossed = BTreeSet::new();
        let mut slept = BTreeSet::new();
        for minute in 1..=3 * 1440 {
            sim.advance(minute);
            for (&i, &(bedroom, _)) in &beds {
                let a = sim.get(i);
                if a.act == Travel
                    && a.room == hall
                    && a.target == bedroom
                    && a.plan.as_ref().is_some_and(|p| p.act == Sleep)
                {
                    crossed.insert(i);
                }
                if a.act == Sleep {
                    assert_eq!(a.room, bedroom, "resident {i} at minute {minute}");
                    if crossed.contains(&i) && !(6..22).contains(&(minute % 1440 / 60)) {
                        slept.insert(i);
                    }
                }
            }
            if slept.len() == household.len() {
                sim.check();
                return;
            }
        }
        assert_eq!(
            slept.len(),
            household.len(),
            "slept {slept:?}, crossed {crossed:?}"
        );
    }

    #[test]
    fn hygiene_routes_excludes_defers_and_resumes() {
        let mut sim = Sim::new(42, VILLAGE);
        let hall = room(&sim.s.data, "kitt-cottage-north");
        let bath = room(&sim.s.data, "kitt-cottage-north-bathroom");
        let other_bath = room(&sim.s.data, "light-cottage-bathroom");
        let house = sim.household(hall);
        let (first, second) = (house[0], house[1]);
        for i in [first, second] {
            put(&mut sim, i, hall);
            sim.edit(i).freshness = 100;
        }
        assert!(!sim.wash_route_open(first, other_bath));
        for (act, expected) in [(Rest, 90), (Travel, 80), (Work, 70)] {
            sim.edit(first).freshness = 100;
            sim.settle_hygiene(first, act, hall, 10);
            assert_eq!(sim.get(first).freshness, expected);
        }
        let plan = sim.hygiene_plan(first).unwrap();
        assert_eq!(plan.to, bath);
        sim.unavailable_bathroom = Some(bath);
        sim.run_plan(first, plan.clone());
        assert_eq!(sim.get(first).act, Wait);
        assert_eq!(sim.get(first).room, hall);
        assert!(
            sim.s
                .events
                .iter()
                .any(|event| event.kind == "wash deferred")
        );

        sim.unavailable_bathroom = None;
        sim.run_plan(first, plan);
        assert_eq!(sim.get(first).act, Travel);
        assert_eq!(sim.get(first).target, bath);
        let plan = sim.hygiene_plan(second).unwrap();
        sim.run_plan(second, plan);
        assert_eq!(sim.get(second).act, Wait);
        assert!(sim.get(second).retry_hygiene > sim.s.clock.now);

        fn round_trip(sim: &Sim) -> Sim {
            let saved = serde_json::to_vec(&sim.save_view()).unwrap();
            let (state, agents) = serde_json::from_slice(&saved).unwrap();
            Sim::restore(state, agents).unwrap()
        }
        let mut resumed = round_trip(&sim);
        let arrival = sim.get(first).end;
        for run in [&mut sim, &mut resumed] {
            run.advance(arrival);
            assert_eq!(run.get(first).act, Rest);
            assert_eq!(run.get(first).room, bath);
        }
        let mut mid_wash = round_trip(&sim);
        let end = sim.get(first).end;
        for run in [&mut sim, &mut resumed, &mut mid_wash] {
            run.advance(end);
            assert_eq!(run.get(first).freshness, full_freshness());
            assert!(run.s.events.iter().any(|event| event.actor == first
                && event.room == bath
                && event.kind == "wash finished"));
        }
        assert_eq!(
            serde_json::to_vec(&sim.save_view()).unwrap(),
            serde_json::to_vec(&resumed.save_view()).unwrap()
        );
        assert_eq!(
            serde_json::to_vec(&sim.save_view()).unwrap(),
            serde_json::to_vec(&mid_wash.save_view()).unwrap()
        );
    }

    #[test]
    fn a_taken_bathroom_sends_the_next_resident_to_another_room() {
        let mut sim = Sim::new(42, VILLAGE);
        let d = &sim.s.data;
        let hall = room(d, "kitt-cottage-north");
        let bath = room(d, "kitt-cottage-north-bathroom");
        let house = sim.household(hall);
        assert!(house.len() >= 2);
        let (first, second) = (house[0], house[1]);
        for &i in &[first, second] {
            put(&mut sim, i, hall);
            sim.edit(i).strain = WASH_STRAIN + 10;
        }
        // The first home from work takes the bathroom.
        let pick = sim.home_rest_room(first);
        assert_eq!(pick.room, bath);
        put(&mut sim, first, bath);
        // The second wants it too, finds it held and goes elsewhere.
        let pick = sim.home_rest_room(second);
        assert_ne!(pick.room, bath);
        let why = pick.why.expect("the passed-over bathroom is explained");
        assert!(why.contains("bathroom"), "{why}");
        assert!(why.contains(&sim.s.data.people[first].name), "{why}");
    }

    #[test]
    fn a_resident_at_the_hall_door_turns_away_from_a_room_just_taken() {
        let mut sim = Sim::new(42, VILLAGE);
        let d = &sim.s.data;
        let hall = room(d, "kitt-cottage-north");
        let bath = room(d, "kitt-cottage-north-bathroom");
        let house = sim.household(hall);
        let (first, second) = (house[0], house[1]);
        put(&mut sim, second, hall);
        sim.edit(second).strain = WASH_STRAIN + 10;
        put(&mut sim, first, bath);
        let mut plan = Plan {
            visit: None,
            packed: None,
            act: Rest,
            to: bath,
            peer: None,
            score: 0,
            errand: None,
            chore: None,
            why: Some(Reason::default()),
        };
        assert!(sim.reroute_at_home_door(second, &mut plan));
        assert_ne!(plan.to, bath);
        assert_eq!(sim.s.data.household_room(plan.to), hall);
        assert!(plan.why.as_ref().unwrap().room_choice.is_some());
        // The household's record says who turned away and why.
        sim.run_activity_plan(second, plan);
        assert_ne!(sim.get(second).target, bath);
    }

    #[test]
    fn a_shy_resident_leaves_company_in_the_hall_for_a_bedroom() {
        let mut sim = Sim::new(42, VILLAGE);
        let d = &sim.s.data;
        let hall = room(d, "kitt-cottage-north");
        let house = sim.household(hall);
        let shy = *house
            .iter()
            .find(|&&i| sim.s.data.people[i].dislikes == "noise")
            .expect("Hollis dislikes noise");
        for &i in &house {
            put(&mut sim, i, hall);
            let a = sim.edit(i);
            a.strain = 0;
            a.cold = 0;
            a.fatigue = 0;
        }
        let pick = sim.home_rest_room(shy);
        assert_eq!(sim.s.data.room_use(pick.room), RoomUse::Bedroom);
        assert!(pick.why.unwrap().contains("in the hall"));
    }
}
