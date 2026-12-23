//! Authored world schema and defaults. Layout resolves keys into indices.

use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Portal {
    #[serde(rename = "ferry")]
    Ferry,
    #[serde(rename = "stairs")]
    Stairs,
    #[serde(rename = "door")]
    Door,
    #[serde(rename = "path")]
    Path,
    /// A far place joined to its parent by a regional trail, not a local street.
    #[serde(rename = "trail")]
    Trail,
    /// A place on open water, reached by boat from its parent harbor over a
    /// straight run of sea. Its `trail` is the water line sailed.
    #[serde(rename = "sea")]
    Sea,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FerryService {
    pub capacity: usize,
    pub max_wind_kmh: u64,
    pub fog_delay_minutes: u64,
    /// Crossing time in clear weather. Authored per leg: a longer water gap
    /// to a farther island takes longer.
    #[serde(default = "default_crossing")]
    pub minutes: u64,
}

fn default_crossing() -> u64 {
    36
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Room {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beds: Vec<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ferry: Option<FerryService>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry: Option<Entry>,
    #[serde(default)]
    pub door_x: f64,
    /// A point on the ground, in island metres, that the door looks toward:
    /// a home in a row faces its street. Without one the door faces the
    /// parent room's anchor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<[f64; 2]>,
    /// Intermediate points, from the door or outdoor anchor toward the parent.
    /// Routes that share a section use the same endpoints.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub street: Vec<[f64; 2]>,
    #[serde(default)]
    pub street_road: bool,
    pub key: String,
    pub town: String,
    pub outdoor: bool,
    pub width: f64,
    pub depth: f64,
    pub building: String,
    pub private: bool,
    pub portal: Portal,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub parent: Id,
    pub capacity: usize,
    pub temperature: i32,
    pub restricted: Option<bool>,
    /// The skill family work here builds, named in `content/rooms/`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    /// For a `Trail` room: the ground walked from the parent's anchor to this
    /// room's, in island metres. Rooms are saved, so the walk persists.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trail: Vec<[f64; 3]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Body {
    #[serde(default)]
    pub key: String,
    pub name: String,
    pub ideal: i32,
    pub sleep: u64,
    /// How far the body reaches, in centimetres: the work it can lay hands on.
    #[serde(default = "full_reach")]
    pub reach: u32,
    /// How far it covers in a minute of walking, as a percentage of a full
    /// stride. A body with a short pace is simply further from everywhere.
    #[serde(default = "full_pace")]
    pub pace: u32,
    /// The temperature a room has to hold for this body to rest at ease.
    #[serde(default)]
    pub warm: i32,
    /// The heart this body wakes up in, above or below the plain.
    #[serde(default)]
    pub mood: i32,
    /// The tail a garment has to clear: `none`, `slender` or `thick`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tail: String,
    /// `plantigrade` or `digitigrade`. A long hem catches on raised heels.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub stance: String,
}

fn full_reach() -> u32 {
    100
}
fn full_pace() -> u32 {
    100
}

// Room-local table centers used by saves predating explicit furniture.
fn legacy_tables() -> Vec<[f64; 2]> {
    vec![[-6., -4.], [6., -4.], [-6., 6.]]
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Object {
    #[serde(default = "legacy_tables")]
    pub tables: Vec<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub meals: Vec<String>,
    #[serde(skip)]
    pub resolved_meals: Vec<Id>,
    pub key: String,
    pub location: String,
    pub supply: usize,
    #[serde(skip)]
    pub room: Id,
    pub name: String,
    pub slots: usize,
    pub minutes: u64,
}

impl Object {
    /// Six chairs per table. Synthetic benchmark seats can exceed the physical layout.
    pub fn chair(&self, slot: usize) -> Option<[f64; 2]> {
        if slot >= self.slots {
            return None;
        }
        let [x, y] = *self.tables.get(slot / 6)?;
        Some(Self::chair_at([x, y], slot).0)
    }

    /// Room-local cushion center and the direction towards the chair back.
    pub fn chair_at([x, y]: [f64; 2], slot: usize) -> ([f64; 2], f64) {
        let back = if slot % 6 < 3 { -1. } else { 1. };
        ([x + ((slot % 3) as f64 - 1.) * 1.7, y + back * 1.35], back)
    }
}
// Optional machine embodiment is separate from personal identity and social state.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Machine {
    pub platform: String,
    pub onboard_compute: u64,
    pub interfaces: Vec<String>,
}

/// One of the island's working hours, named in `content/craft/`. `open`
/// is the minute of the day the hour begins at, and `minutes` how long it
/// keeps a resident away from their own time.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shift {
    pub key: String,
    pub open: u64,
    pub minutes: u64,
}

/// One kind of thing a shift can be spent on at a workplace, named in
/// `content/craft/duties/`. A resident picks one for each shift from the
/// duties of their own workplace; nothing here decides what the shift yields.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Duty {
    pub key: String,
    /// The workplace (a room) this is done at.
    pub room: Id,
    pub name: String,
    /// How it reads in a chronicle, after the resident's name.
    pub line: String,
    /// How the body is placed to do it: `bench`, `counter`, `desk`, `rounds`
    /// or `carry`.
    pub stance: String,
    /// Minutes the shift takes when this is what it is spent on.
    #[serde(default = "Duty::usual")]
    pub minutes: u64,
    /// Strain per minute in percent of an ordinary shift's.
    #[serde(default = "Duty::level")]
    pub effort: i32,
    /// The one part or consumable this cannot be done without, as an item
    /// position. A shift spent on it where the place has none of it is spent in
    /// the dark: the work is done, the thing it was for is not kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<Id>,
    /// The workplace tool the work is done with, as an item position: a shift
    /// spent on it starts by taking that tool from the room's cabinet and
    /// hanging up any other of the room's tools still in hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<Id>,
    /// Roles (lower case, as written in `content/people/`) that do this;
    /// empty means anyone posted to the workplace.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roles: Vec<String>,
    /// Minute of the day it can be started from, and the minute it is over.
    #[serde(default)]
    pub from: u64,
    #[serde(default = "Duty::midnight")]
    pub until: u64,
}
impl Duty {
    fn usual() -> u64 {
        100
    }
    fn level() -> i32 {
        100
    }
    fn midnight() -> u64 {
        1440
    }
    pub const STANCES: [&'static str; 5] = ["bench", "counter", "desk", "rounds", "carry"];
}

/// One small off-work adventure or task, named in `content/craft/errands/`.
/// A resident takes one up in the hours the day leaves over, walks to its
/// venue in their own settlement and back, and whether anything comes of it
/// is the day's: the weather, their skill and a roll.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Errand {
    pub key: String,
    pub name: String,
    /// How it reads in a chronicle, after the resident's name, when it went well.
    pub line: String,
    /// The same, when nothing came of it.
    pub thin: String,
    /// The skill family the minutes practise.
    pub domain: String,
    /// A kind of room, resolved per settlement like a pastime's venue, or
    /// `home` for the resident's own door.
    pub venue: String,
    #[serde(default = "Errand::usual")]
    pub minutes: u64,
    /// Heart lifted per hour, as for a pastime.
    pub mood: i32,
    pub indoor: bool,
    /// Only worth doing when the sea has drawn back from the lower shore.
    #[serde(default)]
    pub low_tide: bool,
    /// More worth doing when the bulletin they have heard expects a blow.
    #[serde(default)]
    pub storm: bool,
    /// Worth most the first time: a place or a thing not yet seen.
    #[serde(default)]
    pub novel: bool,
    /// The trait that makes it more worth doing: `social`, `duty`,
    /// `community` or `none`.
    #[serde(default = "Errand::plain")]
    pub weight: String,
    /// Minute of the day it can be started from.
    #[serde(default)]
    pub from: u64,
    /// Keys of small things a good errand can bring home (`trinket` items).
    #[serde(default)]
    pub finds: Vec<String>,
    #[serde(skip, default)]
    pub find_items: Vec<Id>,
    #[serde(skip, default)]
    pub domain_index: usize,
    /// The venue room in each settlement; empty for `home`.
    #[serde(skip, default)]
    pub venue_room: Vec<Id>,
}
impl Errand {
    fn usual() -> u64 {
        60
    }
    fn plain() -> String {
        "none".into()
    }
    pub const WEIGHTS: [&'static str; 4] = ["social", "duty", "community", "none"];
}

/// A quantity of a stackable item, by key.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChoreItem {
    pub item: String,
    pub count: usize,
    #[serde(skip, default)]
    pub item_id: Id,
}

/// A kind of everyday physical activity, authored in `content/craft/chores/`.
/// It names what it needs (functions of equipment, units of supplies), where it
/// is done, how long it takes and what it leaves behind. One mechanism
/// (`chores.rs`) runs every one: precondition check, gathering, preparation,
/// the work over time, interruption, completion and consequences.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Chore {
    pub key: String,
    pub name: String,
    /// What a chronicle says while it is being done: "cooking fish porridge".
    pub verb: String,
    /// How it reads when done, after the resident's name.
    pub line: String,
    /// What the planner and the settling code do with it: `cook`, `sweep`,
    /// `wash`, `mend`, `maintain`, `shop`, `store`, `tidy`, `retrieve`, `discard` (spoiled
    /// food out of the larder, `freshness.rs`), `fetch-water` (a pail from
    /// the town's water point to the home's butt, `house_water.rs`), the
    /// pottering kinds `straighten` and `keepsake` (`chores/pottering.rs`),
    /// and `tend` (a grow bed, `greenhouse.rs`).
    pub kind: String,
    /// A meal prepared without using the stove.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cold_prep: bool,
    /// `home`, `shop` (the settlement's reserve counter room), `neighbour`
    /// (the doorstep of another household) or `bed` (a grow bed's room,
    /// `greenhouse.rs`).
    pub venue: String,
    pub minutes: u64,
    /// Functions of equipment it needs in hand (`cook`, `sweep`).
    #[serde(default)]
    pub needs: Vec<String>,
    /// Stackable goods used up from the household's stores at the start.
    #[serde(default)]
    pub consumes: Vec<ChoreItem>,
    /// Stackable goods it leaves in the household's stores at the end.
    #[serde(default)]
    pub produces: Vec<ChoreItem>,
    /// Uses taken from each piece of equipment it needs.
    #[serde(default = "Chore::one")]
    pub wear: i32,
    /// Dirt it leaves behind (negative: takes away) in the room.
    #[serde(default)]
    pub dirt: i32,
    /// Dishes it leaves (negative: washes).
    #[serde(default)]
    pub dishes: i32,
    /// Units of water it draws from the home's butt (`house_water.rs`).
    /// A chore that needs water is not begun without it.
    #[serde(default, skip_serializing_if = "Chore::dry")]
    pub water: i32,
    /// The skill family the minutes practise.
    pub domain: String,
    /// Heart lifted per hour of it.
    #[serde(default)]
    pub mood: i32,
    /// Another household member can join and halve the time.
    #[serde(default)]
    pub crew: bool,
    #[serde(default)]
    pub from: u64,
    #[serde(default = "Chore::late")]
    pub until: u64,
    /// Only done when a scenario assigns it (`State::assigned`): never
    /// offered to the planner or a potluck, so the default world's chores
    /// are as they were.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub assigned_only: bool,
    #[serde(skip, default)]
    pub domain_index: usize,
    #[serde(skip, default)]
    pub venue_room: Vec<Id>,
}
impl Chore {
    pub(crate) fn uses_stove(&self) -> bool {
        self.kind == "cook" && !self.cold_prep
    }

    fn one() -> i32 {
        1
    }
    fn dry(water: &i32) -> bool {
        *water == 0
    }
    fn late() -> u64 {
        1320
    }
    pub const KINDS: [&'static str; 25] = [
        "cook",
        "sweep",
        "wash",
        "mend",
        "maintain",
        "shop",
        "store",
        "tidy",
        "retrieve",
        "borrow",
        "return",
        "straighten",
        "keepsake",
        "tend",
        "clear-gutter",
        "ease-door",
        "tar-roof",
        "patch-roof",
        "reroof",
        "shore-storm-house",
        "fetch-storm-timber",
        "reframe-storm-house",
        "discard",
        "swap",
        "fetch-water",
    ];
}

/// Links use the same append-only resident IDs as the rest of the saved world.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Family {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parents: Vec<Id>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub caregivers: Vec<Id>,
}

impl Family {
    fn is_empty(&self) -> bool {
        self.parents.is_empty() && self.caregivers.is_empty()
    }
}

fn unspecified_body() -> Id {
    Id::MAX
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Person {
    pub machine: Option<Machine>,
    /// A lasting walking access need. Fatigue and injuries are tracked separately.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub needs_step_free_path: bool,
    /// Permanent slot in the saved roster. Never compact or reuse it.
    pub id: Id,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) inactive: bool,
    /// A visitor from the mainland: scheduled while on the island, never a resident.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) tourist: bool,
    pub name: String,
    pub age: u32,
    /// The island clock minute when this resident joined their family.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub born_at: Option<Minute>,
    pub home: Id,
    pub job: Id,
    pub role: String,
    pub skill: String,
    pub likes: String,
    pub dislikes: String,
    /// A lasting meal preference, expressed by item key in the resident's authored profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favorite_meal: Option<String>,
    pub task: String,
    pub goal: String,
    pub history: String,
    pub memory: String,
    /// Authored for founders and Icons, resolved from family for descendants.
    #[serde(default = "unspecified_body")]
    pub body: Id,
    #[serde(default, skip_serializing_if = "Family::is_empty")]
    pub family: Family,
    /// Derived from the parents on load. Selects a natural tone within the body plan.
    #[serde(skip)]
    pub(crate) inherited_from: Option<(Id, Id)>,
    pub social: i32,
    pub duty: i32,
    pub community: i32,
    pub friend: Id,
    pub trust: i32,
    /// The specialties this resident arrives holding, by key in
    /// `content/craft/`. Others learn them only from a holder.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub specialties: Vec<String>,
    /// The three working hours this resident is written into, as indexes into
    /// `Content::hours`: the two shifts they work and the full day they are
    /// away for. A resident with no authored day works the island's plain one.
    #[serde(default, skip_serializing_if = "no_hours")]
    pub hours: [usize; 3],
    /// `short`, `middle` or `tall`; empty reads as middle. Clothes are cut
    /// to it, so it is authored per resident rather than per body plan.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub stature: String,
    /// `narrow`, `middle` or `broad` across the shoulders; empty reads as middle.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub build: String,
    /// Personal taste in clothes, matched against a garment's authored
    /// colour, fabric and brand. Empty means no preference.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub favorite_colour: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub favorite_fabric: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub favorite_brand: String,
}

impl Person {
    pub fn ready_for_floor_play(&self, now: Minute) -> bool {
        self.born_at
            .is_some_and(|born| now / 1440 >= born / 1440 + crate::births::FIRST_PLAY_DAYS)
    }

    pub fn is_active(&self) -> bool {
        !self.inactive
    }

    /// A visitor from the mainland, kept out of every resident count.
    pub fn is_tourist(&self) -> bool {
        self.tourist
    }

    /// The immediate parent whose body plan passed down to this resident.
    pub fn body_parent(&self) -> Option<Id> {
        self.inherited_from.map(|(parent, _)| parent)
    }

    /// The founder whose natural tone variant passed down that same line.
    pub fn body_tone_source(&self) -> Id {
        self.inherited_from.map_or(self.id, |(_, founder)| founder)
    }
}

fn no_hours(hours: &[usize; 3]) -> bool {
    hours == &[0, 0, 0]
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Landmark {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// An ability supplied by an item component. Values are added to the item's base.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemAbility {
    pub kind: ItemAbilityKind,
    pub value: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemAbilityKind {
    Harvest,
    Carry,
}

/// A wear-triggered fault disables its component's abilities at or below this
/// number of remaining uses. It is derived from the individual tool's wear.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemFault {
    pub name: String,
    pub at_uses: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemComponent {
    pub name: String,
    #[serde(default)]
    pub abilities: Vec<ItemAbility>,
    #[serde(default)]
    pub faults: Vec<ItemFault>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub key: String,
    pub name: String,
    pub category: String,
    pub stack: usize,
    #[serde(default)]
    pub size: Option<PackSize>,
    pub hunger: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<ItemComponent>,
    #[serde(default)]
    pub workplace: Option<String>,
    #[serde(default)]
    pub uses: usize,
    /// What the object can be used for in everyday activities (`cook`,
    /// `sweep`, `mend`, ...). A chore asks for a function, not a named object.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub functions: Vec<String>,
    /// Currency a shop asks for one; zero means one unit.
    #[serde(default)]
    pub price: u64,
    #[serde(default)]
    pub harvest_bonus: usize,
    /// Kilograms a trip carries when the tool is a vehicle; zero for any other tool.
    #[serde(default)]
    pub carry_kg: usize,
    /// Carried in a pocket, not in the hands: it takes no hand from work or chores.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pocket: bool,
    /// How fast a vehicle goes, in percent of a walking pace; zero means walking pace.
    #[serde(default)]
    pub pace: usize,
    /// Edible harvests a meal is cooked from. A dish is only on the menu while
    /// every one of them is above its reserve; empty means pantry fare.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ingredients: Vec<String>,
    #[serde(skip)]
    pub resolved_ingredients: Vec<Id>,
    #[serde(skip)]
    pub work_room: Option<Id>,
    /// Cut, look and fit of a piece of outerwear.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garment: Option<Garment>,
}

/// How a garment is cut and what it looks like. Fit is checked against the
/// wearer's stature, build, tail and stance; the rest is taste.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Garment {
    /// The weather it is for: `rain` or `cold`.
    pub shelter: String,
    pub cut: String,
    pub fabric: String,
    pub colour: String,
    pub brand: String,
    /// Statures the cut fits; empty fits any.
    #[serde(default)]
    pub statures: Vec<String>,
    /// Builds the cut fits; empty fits any.
    #[serde(default)]
    pub builds: Vec<String>,
    /// The largest tail it clears: `none`, `slender` or `thick`.
    #[serde(default)]
    pub tail: String,
    /// Whether the hem clears digitigrade heels.
    #[serde(default)]
    pub digitigrade: bool,
}

impl Content {
    /// The generic kind every authored tool and piece of equipment is an
    /// example of; its wear and abilities come from the item.
    pub fn implement_kind(&self) -> Id {
        self.thing_kinds
            .iter()
            .position(|k| k.class == "implement")
            .expect("content/things/kinds needs an implement kind")
    }
}

impl Item {
    /// Things that exist one by one: tools, household equipment, outerwear and
    /// a resident's own handiwork. Everything else is a stack of
    /// interchangeable units.
    pub fn is_individual(&self) -> bool {
        matches!(
            self.category.as_str(),
            "tool" | "equipment" | "outerwear" | "handiwork"
        )
    }
    pub fn can(&self, function: &str) -> bool {
        self.functions.iter().any(|f| f == function)
    }
    /// Current benefit, accounting for faults on this particular tool.
    pub fn ability(&self, kind: ItemAbilityKind, uses: usize) -> usize {
        let base = match kind {
            ItemAbilityKind::Harvest => self.harvest_bonus,
            ItemAbilityKind::Carry => self.carry_kg,
        };
        self.components
            .iter()
            .filter(|c| !c.faults.iter().any(|f| uses <= f.at_uses))
            .flat_map(|c| &c.abilities)
            .filter(|a| a.kind == kind)
            .fold(base, |sum, a| sum.saturating_add(a.value))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Container {
    pub key: String,
    pub name: String,
    pub category: String,
    pub capacity: usize,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub owner: Option<Id>,
    #[serde(skip)]
    pub room: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pocket: Option<PocketMount>,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceOrigin {
    #[default]
    Natural,
    Manufactured,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Resource {
    #[serde(default)]
    pub origin: ResourceOrigin,
    #[serde(default)]
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storage_capacity: Option<usize>,
    #[serde(default)]
    pub daily_use: usize,
    #[serde(skip)]
    pub destination_room: Option<Id>,
    /// Harvest is done at the landmark itself: the worker walks out to its
    /// outpost room, works there and walks back.
    #[serde(default)]
    pub expedition: bool,
    #[serde(skip)]
    pub field: Option<Id>,
    #[serde(skip)]
    pub service: Option<Id>,
    pub name: String,
    pub site: Id,
    pub work: Id,
    #[serde(rename = "kg")]
    pub initial_kg: usize,
    pub limit: usize,
    pub renew: usize,
    pub take: usize,
    pub edible: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecipeInput {
    pub resource: String,
    pub kg: usize,
    #[serde(skip)]
    pub resource_id: Id,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Recipe {
    pub key: String,
    pub workplace: String,
    pub inputs: Vec<RecipeInput>,
    pub output: String,
    pub container: String,
    /// How many units a batch makes, for stackable goods put on a shop shelf.
    #[serde(default = "Recipe::single")]
    pub count: usize,
    /// Maximum shelf stock after a batch, when this recipe has a local limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock_limit: Option<usize>,
    /// The specialty the maker must hold, by key in `content/craft/`.
    /// Absent: anyone working the room may make it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub specialty: Option<String>,
    #[serde(skip)]
    pub specialty_id: Option<Id>,
    #[serde(skip)]
    pub work_room: Id,
    #[serde(skip)]
    pub output_item: Id,
    #[serde(skip)]
    pub output_container: Id,
}

impl Recipe {
    fn single() -> usize {
        1
    }
    /// A batch of household goods for a shop's shelf rather than a tool for
    /// the maker's own bench.
    pub fn for_shelf(&self, items: &[Item]) -> bool {
        !matches!(items[self.output_item].category.as_str(), "tool")
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Climate {
    pub winter_c: i32,
    pub summer_c: i32,
    pub wind_min: u64,
    pub wind_max: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Weather {
    pub celsius: i32,
    pub wind_kmh: u64,
    pub fog: bool,
    /// Whether the sky is dropping water on the island right now.
    #[serde(default)]
    pub precip: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settlement {
    pub key: String,
    pub name: String,
    pub origin_x: f64,
    pub center: String,
    pub gather: String,
    pub visit: String,
    pub primary: String,
    pub backup: String,
    pub full_slots: usize,
    /// A wild place the settlement's people walk out to for open-air hobbies
    /// on foot: a ridge, a meadow. Absent in older content: they use the center.
    #[serde(default)]
    pub trail: Option<String>,
    /// A stretch of coast the settlement's people go down to for the sea's
    /// hobbies. Absent in older content: they use the center.
    #[serde(default)]
    pub shore: Option<String>,
    /// Where the settlement's boats lie: the room a crew boards from to put out
    /// to the fishing grounds. Absent in older content: its people do not sail.
    #[serde(default)]
    pub harbor: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Content {
    #[serde(default)]
    pub items: Vec<Item>,
    #[serde(default)]
    pub containers: Vec<Container>,
    #[serde(default)]
    pub recipes: Vec<Recipe>,
    pub settlements: Vec<Settlement>,
    #[serde(skip)]
    pub index: Index,
    pub climate: Climate,
    pub population: u32,
    pub port: String,
    pub shore_x: f64,
    pub span_m: f64,
    pub landmarks: Vec<Landmark>,
    pub resources: Vec<Resource>,
    pub year: i32,
    pub latitude: f64,
    pub longitude: f64,
    pub region: String,
    pub version: u32,
    pub island: String,
    pub rooms: Vec<Room>,
    pub people: Vec<Person>,
    pub bodies: Vec<Body>,
    pub objects: Vec<Object>,
    /// The leisure activities the island offers, in content order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hobby_list: Vec<Hobby>,
    /// The working hours the island keeps, in content order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hours: Vec<Shift>,
    /// The kinds of work a shift is spent on, in content order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub duties: Vec<Duty>,
    /// The small adventures and off-work tasks, in content order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errands: Vec<Errand>,
    #[serde(default)]
    pub chores: Vec<Chore>,
    /// Kinds of made thing, and the examples placed on the island at the start.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub thing_kinds: Vec<ThingKind>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub things: Vec<Placed>,
    /// Tasks only trained hands can do, in content order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub specialties: Vec<Specialty>,
    /// The skill families the island's trades belong to, by trade name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skill_families: Vec<SkillFamily>,
    /// A leisure activity by the `likes` line that names it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hobbies: BTreeMap<String, Id>,
    /// The skill family of each trade named in `content/people/`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub skill_domains: BTreeMap<String, String>,
    /// Lines across open ground between places, surveyed from the seeded
    /// ground when the scenario is built and saved with it like a trail.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub crossings: Vec<crate::walk::CrossingLine>,
}
