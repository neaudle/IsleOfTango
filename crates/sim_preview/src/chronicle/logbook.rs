//! Physical accounts from the same event stream as the CLI logbook.
use std::collections::{BTreeMap, VecDeque};

use sim_core::{Act, Catch, Event, Id, Minute, Payload, Sim, Supply};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Category {
    #[default]
    Sea,
    Repairs,
    Weather,
    Goods,
    Errands,
    Gatherings,
    Disruptions,
}

impl Category {
    pub(crate) const ALL: [Self; 7] = [
        Self::Sea,
        Self::Repairs,
        Self::Weather,
        Self::Goods,
        Self::Errands,
        Self::Gatherings,
        Self::Disruptions,
    ];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Sea => "Transport at sea",
            Self::Repairs => "Maintenance",
            Self::Weather => "When the weather turned",
            Self::Goods => "Island goods",
            Self::Errands => "Off the clock",
            Self::Gatherings => "Gatherings",
            Self::Disruptions => "Ferry disruptions",
        }
    }
}

/// Event IDs distinguish repeated trips and repairs. Shipment numbers are
/// assigned by the supply ledger and survive changes of carrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Story {
    Voyage(u64),
    Repair(u64),
    Weather(Minute),
    Shipment(u64),
    Material(u64),
    Errand(u64),
    Gathering(u64),
    FerryStop(u64),
}

#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub event: u64,
    pub time: Minute,
    pub actor: Id,
    pub peer: Option<Id>,
    pub rooms: Vec<Id>,
    pub boat: Option<u32>,
    pub object: Option<u32>,
    pub text: String,
    pub story: Option<Story>,
    pub linked_story: Option<Story>,
    pub setback: bool,
    pub closes: bool,
    pub closes_linked: bool,
}

impl Entry {
    pub(crate) fn closes_story(&self, story: Story) -> bool {
        self.story == Some(story) && self.closes
            || self.linked_story == Some(story) && self.closes_linked
    }

    pub(crate) fn day(&self) -> u64 {
        self.time / super::DAY
    }
}

const KEEP: usize = 1024;

#[derive(Clone, Debug, Default)]
pub(crate) struct Logbook {
    sections: BTreeMap<Category, VecDeque<Entry>>,
}

impl Logbook {
    pub(crate) fn entries(&self, category: Category) -> impl DoubleEndedIterator<Item = &Entry> {
        self.sections.get(&category).into_iter().flatten()
    }

    pub(crate) fn object_entries(&self, serial: u32) -> impl Iterator<Item = &Entry> {
        self.sections
            .values()
            .flatten()
            .filter(move |row| row.boat == Some(serial) || row.object == Some(serial))
    }

    fn push(&mut self, category: Category, entry: Entry) {
        let rows = self.sections.entry(category).or_default();
        rows.push_back(entry);
        if rows.len() > KEEP {
            rows.pop_front();
        }
    }
}

#[derive(Clone, Copy)]
struct Voyage {
    event: u64,
    boat: u32,
    from: Id,
    to: Id,
    arrived: bool,
}

struct Errand {
    choice: u64,
    latest: u64,
    task: Id,
    destination: Id,
}

#[derive(Default)]
pub(crate) struct Reader {
    gatherings: BTreeMap<Id, u64>,
    ferry_stops: BTreeMap<Id, u64>,
    voyages: BTreeMap<Id, Voyage>,
    faults: BTreeMap<(u32, Id), u64>,
    rescues: BTreeMap<Id, (u64, u64)>,
    errands: BTreeMap<Id, Errand>,
    finds: BTreeMap<Id, (u64, Id, u64)>,
}

impl Reader {
    pub(crate) fn entry(&mut self, sim: &Sim, e: &Event) -> Option<(Category, Entry)> {
        // The kernel threads each resident's preceding cause through its
        // events. A gap or a new decision ends the old plan's evidence.
        if let Some(errand) = self.errands.get_mut(&e.actor) {
            if e.parents.contains(&errand.latest) || e.parents.contains(&errand.choice) {
                errand.latest = e.id;
            } else {
                self.errands.remove(&e.actor);
            }
        }
        let d = &sim.state().data;
        let who = &d.people[e.actor].name;
        let room = |id: Id| &d.rooms[id].name;
        let vessel = |serial| {
            sim.things()
                .iter()
                .find(|t| t.serial == serial && d.thing_kinds[t.kind].class == "vessel")
        };
        let boat_name = |serial| vessel(serial).map_or("a skiff", |t| t.name.as_str());
        let mut row = Entry {
            event: e.id,
            time: e.time,
            actor: e.actor,
            peer: e.peer,
            rooms: vec![e.room],
            boat: None,
            object: e.remembered_object(),
            text: e
                .detail
                .split('|')
                .next()
                .unwrap_or_default()
                .trim()
                .to_string(),
            story: None,
            linked_story: None,
            setback: e.outcome.went_wrong(),
            closes: false,
            closes_linked: false,
        };
        let category = match &e.payload {
            Payload::Potluck { venue, .. } => {
                match e.kind.as_str() {
                    "invited" => {
                        self.gatherings.insert(*venue, e.id);
                        row.story = Some(Story::Gathering(e.id));
                    }
                    "served" | "banked" | "cleared" | "interrupted" | "postponed" => {
                        let (&yard, &root) = self
                            .gatherings
                            .iter()
                            .find(|(_, root)| e.parents.contains(root))?;
                        row.story = Some(Story::Gathering(root));
                        row.closes = e.kind != "served";
                        if row.closes {
                            self.gatherings.remove(&yard);
                        }
                    }
                    _ => return None,
                }
                row.rooms = vec![*venue];
                Category::Gatherings
            }
            Payload::FerryService { ferry, .. } => {
                if e.kind == "out of service" {
                    self.ferry_stops.insert(*ferry, e.id);
                }
                let root = *self.ferry_stops.get(ferry)?;
                if e.id != root && !e.parents.contains(&root) {
                    return None;
                }
                row.story = Some(Story::FerryStop(root));
                if !row.rooms.contains(ferry) {
                    row.rooms.push(*ferry);
                }
                row.closes = e.kind == "restored";
                if row.closes {
                    self.ferry_stops.remove(ferry);
                }
                Category::Disruptions
            }
            Payload::InnStay => Category::Errands,
            Payload::Activity { .. } if e.system == "home" && e.kind == "sheltering from snow" => {
                row.text.clone_from(&e.detail);
                Category::Weather
            }
            Payload::Voyage {
                thing,
                from,
                to,
                minutes,
            } => {
                self.voyages.retain(|_, trip| trip.boat != *thing);
                self.voyages.insert(
                    e.actor,
                    Voyage {
                        event: e.id,
                        boat: *thing,
                        from: *from,
                        to: *to,
                        arrived: false,
                    },
                );
                row.story = Some(Story::Voyage(e.id));
                row.boat = Some(*thing);
                row.rooms = vec![*from, *to];
                row.text = format!(
                    "{who} put out in {} from {} for {}. The planned leg was {minutes} min.",
                    boat_name(*thing),
                    room(*from),
                    room(*to)
                );
                Category::Sea
            }
            Payload::Activity {
                act: Act::Travel, ..
            } if e.kind == "complete" => {
                if !self.voyages.contains_key(&e.actor)
                    && let Some(errand) = self.errands.get(&e.actor)
                    && e.room == errand.destination
                {
                    row.story = Some(Story::Errand(errand.choice));
                    row.text = format!(
                        "{who} reached {} for {}.",
                        room(errand.destination),
                        d.errands[errand.task].name.to_lowercase()
                    );
                    return Some((Category::Errands, row));
                }
                let trip = self.voyages.get_mut(&e.actor)?;
                row.story = Some(Story::Voyage(trip.event));
                row.boat = Some(trip.boat);
                let boat = boat_name(trip.boat);
                if !trip.arrived && e.room == trip.to {
                    trip.arrived = true;
                    row.text = format!("{who} reached {} aboard {boat}.", room(e.room));
                } else {
                    let trip = self.voyages.remove(&e.actor)?;
                    if !trip.arrived || e.room != trip.from {
                        return None;
                    }
                    row.text = format!("{who} came back to {} in {boat}.", room(e.room));
                    row.closes = true;
                }
                Category::Sea
            }
            Payload::Harvest { .. } => {
                let catch = Catch::of(d, e)?;
                let trip = self
                    .voyages
                    .get(&e.actor)
                    .filter(|trip| trip.arrived && trip.to == catch.water);
                let boat = catch.boat.or_else(|| trip.map(|trip| trip.boat))?;
                row.story = trip.map(|trip| Story::Voyage(trip.event));
                row.boat = Some(boat);
                row.text = format!(
                    "{who} harvested {} kg of {} from {} at {}.",
                    catch.kg,
                    d.resources[catch.resource].name,
                    boat_name(boat),
                    room(catch.water)
                );
                Category::Sea
            }
            Payload::BoatAssist {
                incident,
                boat,
                occupant,
                water,
                ..
            } => {
                let trip = self
                    .voyages
                    .get(occupant)
                    .filter(|trip| trip.boat == *boat && trip.to == *water);
                let root = self
                    .rescues
                    .get(occupant)
                    .filter(|(id, _)| id == incident)
                    .map_or_else(
                        || trip.map_or(*incident, |trip| trip.event),
                        |&(_, root)| root,
                    );
                row.story = Some(Story::Voyage(root));
                row.boat = Some(*boat);
                if e.room != *water {
                    row.rooms.push(*water);
                }
                row.closes = e.kind == "home";
                row.linked_story = Some(Story::Repair(*incident));
                row.closes_linked = e.kind == "repaired";
                if row.closes_linked {
                    self.faults.retain(|_, id| *id != *incident);
                }
                if row.closes {
                    self.rescues.remove(occupant);
                    if trip.is_some() {
                        self.voyages.remove(occupant);
                    }
                } else {
                    self.rescues.insert(*occupant, (*incident, root));
                }
                Category::Sea
            }
            Payload::Fault { thing, fault, .. } => {
                vessel(*thing)?;
                self.faults.insert((*thing, *fault), e.id);
                row.boat = Some(*thing);
                row.story = Some(Story::Repair(e.id));
                row.linked_story = self
                    .voyages
                    .get(&e.actor)
                    .filter(|trip| trip.boat == *thing)
                    .map(|trip| Story::Voyage(trip.event));
                row.text = format!("{} while {who} was using it.", row.text);
                Category::Repairs
            }
            Payload::Mend { thing, fault, .. } => {
                vessel(*thing)?;
                let root = fault
                    .and_then(|fault| self.faults.remove(&(*thing, fault)))
                    .or_else(|| {
                        harbor_report(sim, e)
                            .filter(|(boat, _)| boat == thing)
                            .map(|(_, incident)| incident)
                    });
                row.boat = Some(*thing);
                row.story = Some(Story::Repair(root.unwrap_or(e.id)));
                row.text = format!(
                    "{who} finished work on {} at {}. {}",
                    boat_name(*thing),
                    room(e.room),
                    row.text
                );
                row.closes = true;
                Category::Repairs
            }
            Payload::HarborAccount {
                boat,
                harbor,
                incident,
                ..
            } => {
                row.boat = Some(*boat);
                row.story = Some(Story::Repair(*incident));
                if e.room != *harbor {
                    row.rooms.push(*harbor);
                }
                Category::Repairs
            }
            Payload::Activity {
                act: Act::MendBoat, ..
            } if e.kind == "repair begun" => {
                let (boat, incident) = harbor_report(sim, e)?;
                row.boat = Some(boat);
                row.story = Some(Story::Repair(incident));
                Category::Repairs
            }
            Payload::Weather { starts, .. } => {
                row.story = Some(Story::Weather(*starts));
                row.closes = e.kind == "aftermath";
                Category::Weather
            }
            Payload::Surge { apron, starts, .. } => {
                row.story = Some(Story::Weather(*starts));
                if e.room != *apron {
                    row.rooms.push(*apron);
                }
                row.setback |=
                    matches!(e.kind.as_str(), "gangway_detour" | "gangway_shift_delayed");
                Category::Weather
            }
            Payload::Heard { .. } if e.kind == "corrected bulletin" => {
                let teller = e.parents.iter().find_map(|&id| {
                    let claim = sim.state().event(id)?;
                    if claim.actor == e.actor
                        && matches!(claim.payload, Payload::Heard { channel: 2, .. })
                    {
                        claim.peer.map(|peer| d.people[peer].name.as_str())
                    } else {
                        None
                    }
                });
                let claim = teller.map_or_else(
                    || "a neighbour's account".into(),
                    |teller| format!("{teller}'s account"),
                );
                row.text = format!(
                    "{who} checked the wind bulletin {} and corrected {claim}.",
                    e.detail
                );
                Category::Weather
            }
            Payload::BulletinChangedTrip {
                earlier,
                destination,
            } => {
                row.text = format!(
                    "{who} chose {} over {} after checking the wind bulletin.",
                    room(*destination),
                    room(*earlier)
                );
                if !row.rooms.contains(destination) {
                    row.rooms.push(*destination);
                }
                Category::Weather
            }
            Payload::Heed {
                instead,
                wind_kmh,
                limit,
            } => {
                let plan = e.parents.iter().find_map(|&id| {
                    let choice = sim.state().event(id)?;
                    match &choice.payload {
                        Payload::Decision(plan) if choice.actor == e.actor => Some(plan),
                        _ => None,
                    }
                });
                let change = plan.map_or_else(
                    || "changed plans".into(),
                    |plan| {
                        if plan.act == *instead {
                            // The same thing, on this side of the water.
                            return format!(
                                "gave up the crossing and took {} at {} instead",
                                activity(plan.act),
                                room(plan.to)
                            );
                        }
                        format!(
                            "chose {} at {} instead of {}",
                            activity(plan.act),
                            room(plan.to),
                            activity(*instead)
                        )
                    },
                );
                row.text = format!(
                    "{who} {change} after a bulletin warned of {wind_kmh} km/h winds against a {limit} km/h ferry limit."
                );
                Category::Weather
            }
            Payload::Stranded { wind_kmh, .. } => {
                row.text = format!(
                    "{who} was turned back at {} in {wind_kmh} km/h winds. {}",
                    room(e.room),
                    row.text
                );
                Category::Weather
            }
            Payload::Supply {
                order,
                part,
                from,
                to,
                stage,
            } => {
                row.story = Some(Story::Shipment(*order));
                row.rooms = vec![*from, *to];
                row.setback = *stage == Supply::Deferred;
                row.closes = *stage == Supply::Delivered;
                row.text = format!(
                    "{} · {} to {}. {who}: {}",
                    d.items[*part].name,
                    room(*from),
                    room(*to),
                    row.text
                );
                Category::Goods
            }
            Payload::Freight { order, to } => {
                row.story = Some(Story::Shipment(*order));
                if e.room != *to {
                    row.rooms.push(*to);
                }
                row.text = format!("{who}: {}", row.text);
                Category::Goods
            }
            Payload::Fetch {
                resource,
                kg,
                from,
                to,
                request,
                ..
            }
            | Payload::Deliver {
                resource,
                kg,
                from,
                to,
                request,
                ..
            } => {
                row.story = (*request != 0).then_some(Story::Material(*request));
                row.rooms = vec![*from, *to];
                row.closes = matches!(e.payload, Payload::Deliver { .. });
                let material = &d.resources[*resource].name;
                row.text = if row.closes {
                    format!(
                        "{who} delivered {kg} kg of {material} from {} to {}.",
                        room(*from),
                        room(*to)
                    )
                } else {
                    format!(
                        "{who} picked up {kg} kg of {material} at {} for {}.",
                        room(*from),
                        room(*to)
                    )
                };
                Category::Goods
            }
            Payload::Craft { .. }
                if matches!(e.kind.as_str(), "preserved catch" | "cured kelp") =>
            {
                row.text = e.detail.clone();
                Category::Goods
            }
            Payload::Craft {
                inputs,
                item,
                container,
                ..
            } => {
                let stock = inputs
                    .iter()
                    .map(|(r, kg)| format!("{kg} kg of {}", d.resources[*r].name))
                    .collect::<Vec<_>>()
                    .join(" and ");
                row.text = format!(
                    "{who} made {} at {} using {stock} and put it in {}.",
                    d.items[*item].name,
                    room(e.room),
                    d.containers[*container].name
                );
                Category::Goods
            }
            Payload::Trade {
                seller,
                buyer,
                item,
                quantity,
                price,
            } => {
                row.text = format!(
                    "At {}, {} paid {} {price} in local currency for {quantity} × {}.",
                    room(e.room),
                    d.people[*buyer].name,
                    d.people[*seller].name,
                    d.items[*item].name
                );
                row.actor = *buyer;
                row.peer = Some(*seller);
                Category::Goods
            }
            Payload::Barter {
                first,
                second,
                first_item,
                second_item,
            } => {
                row.text = format!(
                    "At {}, {} traded {} to {} for {}.",
                    room(e.room),
                    d.people[*first].name,
                    d.items[*first_item].name,
                    d.people[*second].name,
                    d.items[*second_item].name
                );
                row.actor = *first;
                row.peer = Some(*second);
                Category::Goods
            }
            Payload::NeighbourlyCall {
                member,
                neighbour: Some(n),
                take: Some(take),
                accepted,
                ..
            } => {
                row.text = format!(
                    "At {}, {} told {} that {} had {} spare{}.",
                    room(e.room),
                    d.people[e.actor].name,
                    d.people[*member].name,
                    d.people[*n].name,
                    d.items[*take].name.to_lowercase(),
                    if *accepted {
                        " and put them in touch"
                    } else {
                        "; they said they would manage"
                    }
                );
                row.peer = Some(*member);
                Category::Goods
            }
            Payload::Item { item, .. } if e.kind == "handover" => {
                let giver = e.peer?;
                row.text = format!(
                    "At {}, {} passed {} to {who}.",
                    room(e.room),
                    d.people[giver].name,
                    d.items[*item].name
                );
                Category::Goods
            }
            Payload::Decision(plan) => {
                self.errands.remove(&e.actor);
                let errand = plan.errand?;
                self.errands.insert(
                    e.actor,
                    Errand {
                        choice: e.id,
                        latest: e.id,
                        task: errand,
                        destination: plan.to,
                    },
                );
                row.story = Some(Story::Errand(e.id));
                row.rooms = vec![plan.to];
                row.text = format!(
                    "{who} planned to spend time at {} on {}.",
                    room(plan.to),
                    d.errands[errand].name.to_lowercase()
                );
                Category::Errands
            }
            Payload::Errand {
                errand,
                minutes,
                good,
            } => {
                let root = self
                    .errands
                    .remove(&e.actor)
                    .filter(|plan| plan.task == *errand && plan.destination == e.room)
                    .map_or(e.id, |plan| plan.choice);
                self.finds.insert(e.actor, (e.id, *errand, root));
                row.story = Some(Story::Errand(root));
                row.setback = !good;
                row.closes = true;
                row.text = format!(
                    "{} The outing took {minutes} min at {}.",
                    sentence(&row.text),
                    room(e.room)
                );
                Category::Errands
            }
            Payload::CappedOuting { destination, home } => {
                for &place in [destination, home] {
                    if !row.rooms.contains(&place) {
                        row.rooms.push(place);
                    }
                }
                row.story = Some(Story::Errand(
                    self.errands
                        .remove(&e.actor)
                        .map_or(e.id, |plan| plan.choice),
                ));
                row.setback = true;
                row.closes = true;
                Category::Errands
            }
            Payload::Find { errand, .. } => {
                let &(result, k, root) = self.finds.get(&e.actor)?;
                if k != *errand || !e.parents.contains(&result) {
                    return None;
                }
                row.story = Some(Story::Errand(root));
                Category::Errands
            }
            Payload::Failure if e.detail == "the reported skiff no longer needs that repair" => {
                let (boat, incident) = harbor_report(sim, e).or_else(|| {
                    e.parents.iter().find_map(|&id| {
                        let choice = sim.state().event(id)?;
                        if !matches!(&choice.payload, Payload::Decision(plan) if plan.act == Act::MendBoat) {
                            return None;
                        }
                        harbor_report(sim, choice)
                    })
                })?;
                row.boat = Some(boat);
                row.story = Some(Story::Repair(incident));
                row.text = format!(
                    "{who} could not start the repair at {}. The reported fault no longer needed that work.",
                    room(e.room)
                );
                row.setback = true;
                Category::Repairs
            }
            Payload::Failure | Payload::Access { .. }
                if e.system == "activity" || e.kind == "rough_seas" =>
            {
                // A refused departure names the real room or closure.
                if let Payload::Access { to, blocked, .. } = &e.payload {
                    row.text = blocked.describe(&sim.state().data, *to);
                }
                let weather = e.kind == "rough_seas"
                    || matches!(
                        e.detail.as_str(),
                        "ferry suspended by wind" | "too rough to put out"
                    );
                let errand = (e.system == "activity")
                    .then(|| self.errands.remove(&e.actor))
                    .flatten();
                if let Some(plan) = &errand {
                    row.story = Some(Story::Errand(plan.choice));
                    row.closes = true;
                    if plan.destination != e.room {
                        row.rooms.push(plan.destination);
                    }
                }
                let trip = self.voyages.get(&e.actor).filter(|t| t.to == e.room);
                if let Some(trip) = trip {
                    let voyage = Some(Story::Voyage(trip.event));
                    if row.story.is_some() {
                        row.linked_story = voyage;
                    } else {
                        row.story = voyage;
                    }
                    row.boat = Some(trip.boat);
                }
                row.setback = true;
                row.text = format!("{who} at {}: {}", room(e.room), row.text);
                if weather {
                    Category::Weather
                } else if errand.is_some() {
                    Category::Errands
                } else if trip.is_some() {
                    Category::Sea
                } else {
                    return None;
                }
            }
            _ if row.object.is_some_and(|serial| {
                sim.history()
                    .of_object(serial)
                    .any(|moment| moment.event == e.id)
            }) =>
            {
                row.text = format!("{who} at {} · {}", room(e.room), row.text);
                Category::Goods
            }
            _ => return None,
        };
        Some((category, row))
    }

    pub(crate) fn observe(&mut self, book: &mut std::sync::Arc<Logbook>, sim: &Sim, e: &Event) {
        if let Some((category, row)) = self.entry(sim, e) {
            std::sync::Arc::make_mut(book).push(category, row);
        }
    }
}

fn harbor_report(sim: &Sim, e: &Event) -> Option<(u32, u64)> {
    e.parents.iter().find_map(|&id| {
        let parent = sim.state().event(id)?;
        match parent.payload {
            Payload::HarborAccount { boat, incident, .. } => Some((boat, incident)),
            _ => None,
        }
    })
}

fn sentence(s: &str) -> String {
    if s.ends_with(['.', '!', '?']) {
        s.into()
    } else {
        format!("{s}.")
    }
}

fn activity(act: Act) -> &'static str {
    match act {
        Act::Eat => "a meal",
        Act::Work => "work",
        Act::Personal => "time off",
        Act::Rest => "rest",
        Act::Sleep => "sleep",
        Act::Talk => "a conversation",
        Act::Fetch | Act::Supply => "a supply run",
        _ => "another activity",
    }
}
