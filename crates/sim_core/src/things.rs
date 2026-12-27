//! Things: the made objects that exist one by one, wear, break and are mended.
//!
//! A kind is authored (`content/things/kinds/`): how long it lasts, what it is
//! (traits), what it can do (abilities) and how it goes wrong (faults). A thing
//! is one example of a kind, with its own name, wear, defects and whereabouts,
//! placed by `content/things/placed/`. Each is an entity in an ECS world owned
//! by the `Sim`; its parts are components, so a new part (an owner, a load, a
//! name given by a crew) is a new component and nothing else changes.
//!
//! Boats are the first things. Everything the world knows of one comes from
//! these components and the kind: the speed it makes with a leaking seam, the
//! wind it will go out in, who is aboard.
use super::*;
use bevy_ecs::prelude::*;

/// A way a kind of thing goes wrong.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FaultKind {
    pub key: String,
    pub name: String,
    /// Chance in a thousand, per half hour of use, on a thing that is new.
    /// Wear multiplies it up to four times.
    #[serde(default)]
    pub per_thousand: u32,
    /// What it does to the `speed` ability, in percent.
    #[serde(default)]
    pub speed_pct: i32,
    /// Whether the thing cannot be used until it is mended.
    #[serde(default)]
    pub disables: bool,
    /// Minutes of a shift it takes to put right.
    #[serde(default)]
    pub repair_minutes: u32,
}

/// An authored kind of thing.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ThingKind {
    pub key: String,
    pub name: String,
    /// What it is for: `vessel` for a boat.
    pub class: String,
    /// Wear it can take before it is spent.
    #[serde(default)]
    pub durability: i32,
    #[serde(default)]
    pub traits: Vec<String>,
    /// Named quantities: `speed` (metres a minute), `rough_wind` (km/h it will
    /// put out in), `cargo_kg`, `seats`.
    #[serde(default)]
    pub abilities: BTreeMap<String, i64>,
    #[serde(default)]
    pub faults: Vec<FaultKind>,
}

/// One authored thing, where it begins.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Placed {
    pub key: String,
    pub name: String,
    pub kind: Id,
    pub at: Id,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Place {
    /// Lying in a room: set down, left out, moored.
    Room(Id),
    /// In a resident's hands or on their person.
    Carried(Id),
    /// In a container (cabinet, cupboard, shelf, crate, bag), by container ordinal.
    Stored(Id),
    /// In the resident’s outerwear slot.
    Worn(Id),
}

impl Place {
    /// The resident physically carrying this location, including a personal bag.
    /// A fixed container has no holder even if someone owns it.
    pub fn holder(self, data: &Content) -> Option<Id> {
        match self {
            Self::Carried(who) | Self::Worn(who) => Some(who),
            Self::Stored(id) => data
                .containers
                .get(id)
                .filter(|container| container.room.is_none())
                .and_then(|container| container.owner),
            Self::Room(_) => None,
        }
    }
}

/// Who a thing belongs to. Ownership is separate from where the thing is:
/// a borrowed tool is carried by the borrower and still belongs to its owner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Owner {
    #[default]
    Nobody,
    Person(Id),
    /// Everyone who lives in this home room.
    Household(Id),
    /// The people who work in this room.
    Workplace(Id),
}

/// A thing that is out on loan: who has it, since when, and when it was
/// promised back. `asked` counts the times the owner has asked for it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loan {
    pub to: Id,
    pub since: Minute,
    pub due: Minute,
    #[serde(default)]
    pub asked: u8,
    /// Set when a workplace tool is signed out of its cabinet for a day at
    /// the far site (`tool_checkout.rs`); it comes back through the cabinet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trip: Option<FieldTrip>,
}

/// A workplace tool out at the far site: where it was taken, what it has
/// cut there, and the uses spent on the way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldTrip {
    pub field: Id,
    /// Uses left when it left the cabinet.
    pub uses_out: i32,
    /// Kilograms cut with it on this checkout.
    pub cut: u32,
}

/// The save form of a thing: its components, plainly.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThingRecord {
    pub serial: u32,
    pub kind: Id,
    pub name: String,
    pub left: i32,
    /// Index into the kind's faults, and the minute it began.
    pub defects: Vec<(usize, Minute)>,
    pub place: Place,
    /// The resident aboard or in charge of it, when it is in use.
    #[serde(default)]
    pub user: Option<Id>,
    /// The authored item this is one example of, for tools and household
    /// equipment. Wear is `left`, counted in uses.
    #[serde(default)]
    pub item: Option<Id>,
    #[serde(default)]
    pub owner: Owner,
    #[serde(default)]
    pub loan: Option<Loan>,
    /// The last resident to put it somewhere: the one who knows where it is.
    #[serde(default)]
    pub handler: Option<Id>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub garment_mended: bool,
}

#[derive(Component, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Serial(pub(super) u32);
#[derive(Component, Clone, Copy)]
pub(super) struct Of(pub(super) Id);
#[derive(Component, Clone)]
pub(super) struct Called(pub(super) String);
#[derive(Component, Clone, Copy)]
pub(super) struct Durability(pub(super) i32);
#[derive(Component)]
pub(super) struct GarmentMended;
#[derive(Component, Clone)]
pub(super) struct Defects(pub(super) Vec<(usize, Minute)>);
#[derive(Component, Clone, Copy)]
pub(super) struct Whereabouts(pub(super) Place);
#[derive(Component, Clone, Copy)]
pub(super) struct User(pub(super) Option<Id>);
#[derive(Component, Clone, Copy)]
pub(super) struct Instance(pub(super) Option<Id>);
#[derive(Component, Clone, Copy)]
pub(super) struct Owned(pub(super) Owner);
#[derive(Component, Clone, Copy)]
pub(super) struct Lent(pub(super) Option<Loan>);
#[derive(Component, Clone, Copy)]
pub(super) struct Handled(pub(super) Option<Id>);

/// The ECS world of things and the index that orders it.
#[derive(Default)]
pub(super) struct Things {
    pub(super) world: World,
    pub(super) index: BTreeMap<u32, Entity>,
    // Derived from Whereabouts. Keep serial order for deterministic choices.
    by_place: BTreeMap<Place, BTreeSet<u32>>,
    // Derived from Lent: the few things signed out for a trip to a far site.
    trips: BTreeSet<u32>,
    // What the saved records have not caught up with: the things changed
    // since they were last written out, and whether any came or went.
    changed: BTreeSet<u32>,
    reshaped: bool,
    // Derived from Owned: what each workplace owns.
    workplace: BTreeMap<Id, BTreeSet<u32>>,
    /// The next serial to hand out. Serials are never reused.
    pub(super) next: u32,
}

impl Things {
    pub(super) fn spawn(records: &[ThingRecord], next: u32) -> Self {
        let mut t = Self::default();
        t.next = next;
        for r in records {
            t.insert(r);
        }
        t
    }
    pub(super) fn insert(&mut self, r: &ThingRecord) {
        let e = self
            .world
            .spawn((
                Serial(r.serial),
                Of(r.kind),
                Called(r.name.clone()),
                Durability(r.left),
                Defects(r.defects.clone()),
                Whereabouts(r.place),
                User(r.user),
                Instance(r.item),
                Owned(r.owner),
                Lent(r.loan),
                Handled(r.handler),
            ))
            .id();
        if r.garment_mended {
            self.world.entity_mut(e).insert(GarmentMended);
        }
        self.index.insert(r.serial, e);
        self.reshaped = true;
        self.by_place.entry(r.place).or_default().insert(r.serial);
        if r.loan.is_some_and(|l| l.trip.is_some()) {
            self.trips.insert(r.serial);
        }
        if let Owner::Workplace(room) = r.owner {
            self.workplace.entry(room).or_default().insert(r.serial);
        }
        self.next = self.next.max(r.serial + 1);
    }
    /// A new thing: it takes the next serial.
    pub(super) fn add(&mut self, mut r: ThingRecord) -> u32 {
        r.serial = self.next;
        self.insert(&r);
        r.serial
    }
    pub(super) fn remove(&mut self, serial: u32) {
        if let Some(e) = self.index.remove(&serial) {
            self.reshaped = true;
            let place = self.world.get::<Whereabouts>(e).unwrap().0;
            self.remove_from_place(serial, place);
            self.trips.remove(&serial);
            if let Some(Owner::Workplace(room)) = self.world.get::<Owned>(e).map(|o| o.0)
                && let Some(owned) = self.workplace.get_mut(&room)
            {
                owned.remove(&serial);
            }
            self.world.despawn(e);
        }
    }
    fn remove_from_place(&mut self, serial: u32, place: Place) {
        let serials = self.by_place.get_mut(&place).expect("indexed place");
        serials.remove(&serial);
        if serials.is_empty() {
            self.by_place.remove(&place);
        }
    }

    pub(super) fn set_loan(&mut self, serial: u32, loan: Option<Loan>) {
        if loan.is_some_and(|l| l.trip.is_some()) {
            self.trips.insert(serial);
        } else {
            self.trips.remove(&serial);
        }
        self.set::<Lent>(serial, |l| l.0 = loan);
    }
    fn disown(&mut self, serial: u32) {
        if let Some(Owner::Workplace(room)) = self.owner(serial)
            && let Some(owned) = self.workplace.get_mut(&room)
        {
            owned.remove(&serial);
        }
    }
    pub(super) fn set_owner(&mut self, serial: u32, owner: Owner) {
        self.disown(serial);
        if let Owner::Workplace(room) = owner {
            self.workplace.entry(room).or_default().insert(serial);
        }
        self.set::<Owned>(serial, |o| o.0 = owner);
    }
    /// What a workplace owns, wherever it is, in serial order.
    pub(super) fn owned_by_workplace(&self, room: Id) -> impl Iterator<Item = u32> + '_ {
        self.workplace.get(&room).into_iter().flatten().copied()
    }
    /// Everything lying in a room, with the room, in serial order.
    pub(super) fn lying_about(&self) -> Vec<(u32, Id)> {
        let mut out: Vec<(u32, Id)> = self
            .by_place
            .range(Place::Room(0)..=Place::Room(Id::MAX))
            .flat_map(|(place, serials)| {
                let Place::Room(room) = *place else { unreachable!() };
                serials.iter().map(move |&t| (t, room))
            })
            .collect();
        out.sort_unstable();
        out
    }
    /// Things signed out for a trip, in serial order.
    pub(super) fn on_trips(&self) -> impl Iterator<Item = u32> + '_ {
        self.trips.iter().copied()
    }
    /// Where a thing is and whose it is, without copying its whole record.
    pub(super) fn place(&self, serial: u32) -> Option<Place> {
        Some(self.world.get::<Whereabouts>(*self.index.get(&serial)?)?.0)
    }
    pub(super) fn owner(&self, serial: u32) -> Option<Owner> {
        Some(self.world.get::<Owned>(*self.index.get(&serial)?)?.0)
    }
    pub(super) fn handler(&self, serial: u32) -> Option<Id> {
        self.world.get::<Handled>(*self.index.get(&serial)?)?.0
    }
    pub(super) fn loan(&self, serial: u32) -> Option<Loan> {
        self.world.get::<Lent>(*self.index.get(&serial)?)?.0
    }

    pub(super) fn at(&self, place: Place) -> impl Iterator<Item = u32> + '_ {
        self.by_place.get(&place).into_iter().flatten().copied()
    }

    pub(super) fn move_to(&mut self, serial: u32, place: Place) {
        let old = self
            .world
            .get::<Whereabouts>(self.index[&serial])
            .unwrap()
            .0;
        if old != place {
            self.remove_from_place(serial, old);
            self.by_place.entry(place).or_default().insert(serial);
            self.set::<Whereabouts>(serial, |w| w.0 = place);
        }
    }

    pub(super) fn records(&self) -> Vec<ThingRecord> {
        self.index.keys().filter_map(|&s| self.record(s)).collect()
    }
    pub(super) fn record(&self, serial: u32) -> Option<ThingRecord> {
        let e = *self.index.get(&serial)?;
        let w = &self.world;
        Some(ThingRecord {
            serial,
            kind: w.get::<Of>(e)?.0,
            name: w.get::<Called>(e)?.0.clone(),
            left: w.get::<Durability>(e)?.0,
            defects: w.get::<Defects>(e)?.0.clone(),
            place: w.get::<Whereabouts>(e)?.0,
            user: w.get::<User>(e)?.0,
            item: w.get::<Instance>(e)?.0,
            owner: w.get::<Owned>(e)?.0,
            loan: w.get::<Lent>(e)?.0,
            handler: w.get::<Handled>(e)?.0,
            garment_mended: w.get::<GarmentMended>(e).is_some(),
        })
    }
    pub(super) fn mark_garment_mended(&mut self, serial: u32) {
        self.changed.insert(serial);
        self.world
            .entity_mut(self.index[&serial])
            .insert(GarmentMended);
    }

    pub(super) fn name(&self, serial: u32) -> String {
        self.record(serial).map_or_else(String::new, |r| r.name)
    }
    pub(super) fn serials(&self) -> Vec<u32> {
        self.index.keys().copied().collect()
    }
    pub(super) fn set<C: Component<Mutability = bevy_ecs::component::Mutable>>(
        &mut self,
        serial: u32,
        f: impl FnOnce(&mut C),
    ) {
        let e = self.index[&serial];
        self.changed.insert(serial);
        f(&mut *self.world.get_mut::<C>(e).expect("component"));
    }

    /// Bring saved records up to date: only the changed ones where nothing
    /// came or went, all of them otherwise.
    fn write_out(&mut self, saved: &mut Vec<ThingRecord>) {
        let whole = self.reshaped || saved.len() != self.index.len();
        let changed = std::mem::take(&mut self.changed);
        self.reshaped = false;
        if !whole
            && changed.iter().all(|&serial| {
                let (Ok(k), Some(r)) =
                    (saved.binary_search_by_key(&serial, |r| r.serial), self.record(serial))
                else {
                    return false;
                };
                saved[k] = r;
                true
            })
        {
            return;
        }
        *saved = self.records();
    }
}

/// Wear taken on a leg, per minute, before wind adds to it.
const WEAR_PER_MIN: i32 = 1;

impl Sim {
    pub fn things(&self) -> &[ThingRecord] {
        &self.s.things
    }
    pub(super) fn sync_things(&mut self) {
        self.things.write_out(&mut self.s.things);
        self.s.thing_next = self.things.next;
    }
    pub(crate) fn kind_of(&self, serial: u32) -> &ThingKind {
        let e = self.things.index[&serial];
        &self.s.data.thing_kinds[self.things.world.get::<Of>(e).unwrap().0]
    }
    /// What the thing can do now: the kind's ability, bent by its faults and
    /// wear. A spent thing can do nothing.
    pub fn ability(&self, serial: u32, name: &str) -> i64 {
        let Some(r) = self.things.record(serial) else {
            return 0;
        };
        let kind = &self.s.data.thing_kinds[r.kind];
        let base = kind.abilities.get(name).copied().unwrap_or(0);
        if r.left <= 0 {
            return 0;
        }
        if name != "speed" {
            return base;
        }
        let pct: i32 = r
            .defects
            .iter()
            .map(|&(k, _)| kind.faults[k].speed_pct)
            .sum();
        let tired = if r.left * 4 < kind.durability {
            85
        } else {
            100
        };
        (base * (100 + pct as i64).max(10) / 100) * tired / 100
    }
    pub(super) fn usable(&self, serial: u32) -> bool {
        let r = self.things.record(serial).unwrap();
        let kind = &self.s.data.thing_kinds[r.kind];
        r.left > 0 && !r.defects.iter().any(|&(k, _)| kind.faults[k].disables)
    }
    fn boat_crippled(&self, serial: u32) -> bool {
        let r = self.things.record(serial).unwrap();
        let kind = &self.s.data.thing_kinds[r.kind];
        r.defects.iter().any(|&(k, _)| kind.faults[k].disables)
    }
    fn ready_boats(&self, room: Id) -> impl Iterator<Item = u32> + '_ {
        self.things.at(Place::Room(room)).filter(|&serial| {
            self.kind_of(serial).class == "vessel"
                && self.kind_of(serial).key != ferry_parts::KIND
                && self
                    .things
                    .world
                    .get::<User>(self.things.index[&serial])
                    .unwrap()
                    .0
                    .is_none()
                && self.usable(serial)
        })
    }
    /// The boat a resident setting out from this mooring would be given.
    pub(super) fn ready_boat_for(&self, harbor: Id, leisure: bool) -> Option<u32> {
        self.ready_boats(harbor).min_by_key(|&serial| {
            let pleasure = self.kind_of(serial).traits.iter().any(|t| t == "pleasure");
            (pleasure != leisure, -self.ability(serial, "speed"), serial)
        })
    }
    /// Whether a boat is lying ready at this mooring.
    pub(super) fn boat_free_at(&self, harbor: Id) -> bool {
        self.ready_boats(harbor).next().is_some()
    }
    /// Speed of the fastest boat, for estimates made before anyone boards.
    pub(super) fn nominal_boat_speed(&self) -> f64 {
        self.s
            .data
            .thing_kinds
            .iter()
            .filter(|k| k.class == "vessel")
            .filter_map(|k| k.abilities.get("speed"))
            .max()
            .map_or(200., |&v| v as f64)
    }
    /// The wind the boat will put out in, km/h; the sea's own limit still holds.
    pub(super) fn boat_wind_limit(&self, boat: Option<u32>) -> i64 {
        boat.map_or(56, |b| self.ability(b, "rough_wind").max(1))
    }
    /// Take a boat at the mooring for this resident, if one is ready.
    pub(super) fn board(&mut self, i: Id, harbor: Id, leisure: bool) -> Option<u32> {
        let boat = self.ready_boat_for(harbor, leisure)?;
        self.things.set::<User>(boat, |u| u.0 = Some(i));
        self.edit(i).boat = Some(boat);
        Some(boat)
    }
    /// Minutes a boat takes over a stretch of water.
    pub(super) fn sail_minutes(&self, boat: u32, metres: f64) -> Minute {
        let fog = if self.weather().fog { 5 } else { 0 };
        (metres / self.ability(boat, "speed").max(20) as f64).ceil() as Minute + fog
    }
    /// A leg of water is done: the boat is where the resident is now, wear
    /// is taken and a fault may begin.
    pub(super) fn arrive_by_boat(&mut self, i: Id, to: Id, minutes: u64) {
        let Some(boat) = self.get(i).boat else {
            return;
        };
        let docked = !matches!(self.s.data.rooms[to].portal, Portal::Sea);
        self.set_place(boat, Place::Room(to));
        let wind = self.weather().wind_kmh as i32;
        let kind = self.kind_of(boat).clone();
        let wear = (minutes as i32 * WEAR_PER_MIN * (100 + wind * 4)) / 100;
        self.things.set::<Durability>(boat, |d| d.0 -= wear);
        let left = self.things.record(boat).unwrap().left;
        let worn =
            1 + 3 * (kind.durability - left).clamp(0, kind.durability) / kind.durability.max(1);
        let had: Vec<usize> = self
            .things
            .record(boat)
            .unwrap()
            .defects
            .iter()
            .map(|d| d.0)
            .collect();
        for (k, fault) in kind.faults.iter().enumerate() {
            let chance = fault.per_thousand as u64 * worn as u64 * (minutes / 30 + 1);
            if had.contains(&k)
                || draw(self.s.seed, boat as usize, self.s.clock.now * 8 + k as u64) % 1000
                    >= chance
            {
                continue;
            }
            self.record_boat_fault(i, to, boat, k);
        }
        if docked {
            self.things.set::<User>(boat, |u| u.0 = None);
            // Whose basket comes up out of which boat (`landing.rs`).
            self.s.baskets.docked = Some((i, boat));
            self.edit(i).boat = None;
        }
    }
    pub(super) fn record_boat_fault(&mut self, i: Id, to: Id, boat: u32, k: usize) {
        let now = self.s.clock.now;
        let kind = self.kind_of(boat);
        let fault = kind.faults[k].clone();
        let working = kind.traits.iter().any(|t| t == "working");
        let docked = !matches!(self.s.data.rooms[to].portal, Portal::Sea);
        self.things.set::<Defects>(boat, |d| d.0.push((k, now)));
        self.s.stats.faults += 1;
        let record = self.things.record(boat).unwrap();
        let incident = self.log(
            i,
            "vessel",
            "fault",
            None,
            if fault.disables {
                format!("{} put out of service by {}", record.name, fault.name)
            } else {
                format!(
                    "{}: {} ({} wear left)",
                    record.name, fault.name, record.left
                )
            },
            Payload::Fault {
                thing: boat,
                fault: k,
                left: record.left,
            },
            vec![],
        );
        if fault.disables && working {
            self.edit(i).harbor_account = Some(HarborAccount {
                boat,
                fault: k,
                harbor: if docked {
                    to
                } else {
                    self.s.data.rooms[to].parent
                },
                at: now,
                witness: i,
                incident,
                report: None,
                grounded: now,
            });
        }
    }
    /// A boat crippled out on the water is rowed back to its harbor at half
    /// speed, as soon as the slip has room. True while the sailor is held by it.
    pub(super) fn limp_home(&mut self, i: Id) -> bool {
        let a = self.get(i);
        let (Some(boat), water) = (a.boat, a.room) else {
            return false;
        };
        if !matches!(self.s.data.rooms[water].portal, Portal::Sea) || !self.boat_crippled(boat) {
            return false;
        }
        let harbor = self.s.data.rooms[water].parent;
        self.edit(i).plan = None;
        let open = self.present[harbor].len() + self.reserved[harbor]
                < self.s.data.rooms[harbor].capacity
            && self
                .s
                .data
                .route_for(i, water, harbor)
                .is_some_and(|path| path.first() == Some(&harbor));
        if !open {
            self.start(i, Wait, water, 10);
            return true;
        }
        let record = self.things.record(boat).unwrap();
        let detail = format!(
            "{} is rowing {} home from {}.",
            self.s.data.people[i].name, record.name, self.s.data.rooms[water].name
        );
        let left = record.left;
        let fault = record.defects.first().map_or(0, |d| d.0);
        self.log(
            i,
            "vessel",
            "rowing home",
            None,
            detail,
            Payload::Fault {
                thing: boat,
                fault,
                left,
            },
            vec![],
        );
        let minutes = 2 * self
            .sail_minutes(boat, self.s.data.leg(water, harbor).length())
            .max(1);
        self.reserved[harbor] += 1;
        self.start(i, Travel, harbor, minutes);
        true
    }
    pub(super) fn mend_boat_fault(&mut self, boat: u32, fault: usize, at: Minute) {
        self.things
            .set::<Defects>(boat, |d| d.0.retain(|&f| f != (fault, at)));
        self.s.stats.mended += 1;
    }
    /// Give witnesses time to tell friends before the regular crew repairs
    /// the skiff. Rescue work can take priority while the account is untold.
    /// A listener who has begun mending gets to finish.
    fn needing_care(&self, room: Id, urgent: bool) -> Option<u32> {
        self.things.at(Place::Room(room)).find(|&s| {
            let kind = self.kind_of(s);
            if kind.class != "vessel" || kind.key == ferry_parts::KIND {
                return false;
            }
            let r = self.things.record(s).unwrap();
            r.user.is_none()
                && (!r.defects.is_empty() || r.left * 10 < kind.durability * 7)
                && (urgent || r.defects.is_empty() || !self.has_untold_harbor_account(room, s))
                && !self
                    .agents
                    .iter()
                    .any(|a| a.act == MendBoat && a.harbor_account.is_some_and(|h| h.boat == s))
        })
    }
    pub(super) fn boats_need_tending(&self, room: Id, urgent: bool) -> bool {
        self.needing_care(room, urgent).is_some()
    }
    /// A shift at the mooring spent putting a boat right: one fault mended, or
    /// else the hull gone over and some of its wear made good.
    pub(super) fn tend_boats(&mut self, i: Id, room: Id, urgent: bool) -> bool {
        let Some(boat) = self.needing_care(room, urgent) else {
            return false;
        };
        let kind = self.kind_of(boat).clone();
        let defects = self.things.record(boat).unwrap().defects;
        let name = self.things.record(boat).unwrap().name;
        let fault = defects.first().map(|&(k, _)| k);
        if fault.is_some() {
            self.things.set::<Defects>(boat, |d| {
                d.0.remove(0);
            });
        } else {
            self.things.set::<Durability>(boat, |d| {
                d.0 = (d.0 + kind.durability / 4).min(kind.durability)
            });
        }
        let left = self.things.record(boat).unwrap().left;
        self.s.stats.mended += 1;
        let what = fault.map_or("hull gone over".to_string(), |k| {
            format!("{} put right", kind.faults[k].name)
        });
        self.log(
            i,
            "vessel",
            "mend",
            None,
            format!("{name}: {what} ({left} wear left)"),
            Payload::Mend {
                thing: boat,
                fault,
                left,
            },
            vec![],
        );
        true
    }
    /// Spawn from the save. `initial_state` writes the authored boats, tools
    /// and household equipment into `State::things`, so the save is the only
    /// authority on what exists and where.
    pub(super) fn things_from(s: &State) -> Things {
        Things::spawn(&s.things, s.thing_next)
    }
}
