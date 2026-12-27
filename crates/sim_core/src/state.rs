//! Persistent runtime records. Field order also defines snapshot serialization.

use super::*;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Act {
    Service,
    Wake,
    Travel,
    Sleep,
    Eat,
    Work,
    Rest,
    Personal,
    Talk,
    Assist,
    Wait,
    /// Walking to a room for a material a deferred job is waiting on, and
    /// walking back with it.
    Fetch,
    /// Walking to the shore depot for a part a station's own store is short of,
    /// and walking back with it.
    Supply,
    MendBoat,
}

/// One part or consumable one pair of hands is carrying for one station order.
/// It is written when the resident sets out, filled when the depot's stock is
/// set aside for the walk, and spent when the part is put on the station's
/// own shelf.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarriedPart {
    /// The part, as an item ordinal.
    pub part: Id,
    /// The depot container the stock is set aside from.
    pub cabinet: Id,
    /// The depot room the part is asked at.
    pub from: Id,
    /// The station room whose store is short of it.
    pub to: Id,
    /// The station container it is put on.
    pub shelf: Id,
    /// The choice that asked for it, as an event ordinal.
    pub request: u64,
    /// The minute the part came into hand, or `Minute::MAX` while the depot's
    /// stock is only set aside: the part is in the hands from that minute.
    pub lifted: Minute,
}

/// One line of the island's order book: a station's store short of one part,
/// the depot it was asked of, and the minute the walk brought it. An order is
/// written once and stays in the book after it is filled, so the same part is
/// never asked for twice and a depot with nothing left is not asked again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    /// The part asked for, as an item ordinal.
    pub part: Id,
    /// The depot room it was asked at.
    pub depot: Id,
    /// The station room whose store is short of it.
    pub station: Id,
    /// The minute the order was written.
    pub asked: Minute,
    /// The minute the part came to the station's shelf, and `None` while the
    /// order stands open.
    pub filled: Option<Minute>,
    /// The resident who has the depot's stock set aside for the walk.
    pub carrier: Option<Id>,
    /// The stock the depot has given up for this order, kept by the order while
    /// it is walked: what is spoken for is not on the depot's shelf and is not
    /// in anybody's pocket, and nothing else can take it.
    #[serde(default)]
    pub reserved: Option<u32>,
    /// Units of a counted good (not a registry thing) the carrier took off the
    /// depot's store when they lifted it. A household parcel also reserves the
    /// physical wrapper. The contents stay out of container stock until receipt.
    #[serde(default)]
    pub batch: usize,
    /// A household shipment uses both the counted load and a physical wrapper.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) parcel: Option<crate::supply::Parcel>,
    /// The minute a perishable lot that has left the depot store is past
    /// saving. It is set when the lot comes off the store and cleared if the
    /// lot goes back in, so a save taken on the road keeps the same deadline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spoils: Option<Minute>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FreightStage {
    Loading,
    Outbound,
    Stalled,
    AtPier,
    Returning,
}

/// One of the depot's two road vehicles, shared by the shops it serves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Vehicle {
    /// The depot truck: the big load, at road speed.
    #[default]
    Truck,
    /// The utility cart: a smaller load, slower, for the narrow shed lane.
    Cart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct FreightTrip {
    pub driver: Id,
    /// Index in the existing order book, which owns all cargo.
    pub order: usize,
    pub stage: FreightStage,
    #[serde(default)]
    pub vehicle: Vehicle,
    /// A second shop's order riding along, delivered after `order` by way of
    /// the depot. Its bags are in the order book line, with no carrier yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub then: Option<usize>,
}

fn deserialize_freight_trips<'de, D>(deserializer: D) -> Result<Vec<FreightTrip>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Trips {
        Fleet(Vec<FreightTrip>),
        Truck(FreightTrip),
    }
    Ok(match Trips::deserialize(deserializer)? {
        Trips::Fleet(trips) => trips,
        Trips::Truck(trip) => vec![trip],
    })
}

/// One craft a resident has asked the very hands that taught them the last to
/// show them next: `teacher` is the pair of hands asked, `specialty` the one
/// craft asked for, `lesson` the `skills/learned` telling the ask grew out of,
/// and `asked` the minute it was made at the bench. It is one ask at a time, it
/// is spent the minute the asked craft is learned, and it is an ask, not a
/// promise: nothing is owed by the hands it names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    /// The hands the ask is made to: the ones that taught the last craft.
    pub teacher: Id,
    /// The craft asked to be shown, as a specialty ordinal.
    pub specialty: Id,
    /// The lesson the ask is the follow-up to, as an event ordinal.
    pub lesson: u64,
    /// The minute the ask was made.
    pub asked: Minute,
}

/// Material promised to a bench or carried from a workplace to its store.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Carried {
    /// The material, as a resource ordinal.
    pub resource: Id,
    /// Kilograms in hand. The ask is the same record before the load is lifted.
    pub kg: usize,
    /// The room the material is lifted from.
    pub from: Id,
    /// The room whose work is waiting on it.
    pub to: Id,
    /// The choice that asked for it, as an event ordinal.
    pub request: u64,
    /// The deferred recipe this fetch unblocks. A workplace haul has no recipe.
    pub recipe: Option<Id>,
    /// The minute the load was lifted, or `Minute::MAX` while this is only the
    /// ask: the material is in the hands from that minute, not before.
    pub lifted: Minute,
    /// The cart the load is in, as a thing serial; in the arms without one.
    #[serde(default)]
    pub vehicle: Option<u32>,
}

/// A chore under way: what, where, how much of it is done, what is in the
/// hands for it. It is written when the first minute begins and survives an
/// interruption, so the work can be taken up again or given up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub chore: Id,
    pub room: Id,
    /// Minutes of the work already done.
    pub done: u64,
    pub started: Minute,
    /// The objects taken up for it, by serial.
    pub tools: Vec<u32>,
    /// A household member who is doing it with them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<Id>,
    /// How many times it was broken off.
    #[serde(default)]
    pub broken: u8,
    /// The event that began it.
    #[serde(default)]
    pub cause: u64,
    /// For a cooking chore: the housemate whose favourite the pot is, when
    /// it is not the cook's own (`plate.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_whom: Option<Id>,
}

/// What a resident could not find when they last tried to do something: the
/// thing they would borrow or buy, and when they found it missing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lack {
    /// Equipment that can do this.
    Function(String),
    /// A stackable good, by item.
    Item(Id),
}

/// The state of a home: how dirty its floor is, and how many dishes are out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Upkeep {
    pub dirt: i32,
    pub dishes: i32,
    /// Units drawn from the home's water butt since it was last full
    /// (`house_water.rs`). Rain and carried pails put them back; washing
    /// takes them out. Zero is a full butt, so older saves start full.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub water_drawn: i32,
    /// The household member walking home with a filled pail, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pail: Option<Id>,
    /// Who last carried water into the butt, and when.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub water_fetched: Option<(Id, Minute)>,
    /// Who last swept the floor or washed up here, and when: what a visitor
    /// to the room can tell about the last person to care for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cleaned: Option<(Id, Minute)>,
    /// Who last dug the door out of the snow, and when (`snow.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dug: Option<(Id, Minute)>,
}


#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VisitRole {
    Visitor,
    Host,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plan {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visit: Option<VisitRole>,
    /// The specific carried portion selected instead of counter service.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub packed: Option<Id>,
    pub act: Act,
    pub to: Id,
    pub peer: Option<Id>,
    pub score: i32,
    /// The small adventure or task this outing is for, if it is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub errand: Option<Id>,
    /// The chore this plan is the next stage of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chore: Option<Id>,
    /// Why this option was on the table and what moved its worth: the
    /// structured account an observer reads back from the decision event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<Reason>,
}

impl Plan {
    pub fn is_amends_visit(&self) -> bool {
        self.act == Act::Talk
            && self
                .why
                .as_ref()
                .is_some_and(|why| why.provider == crate::social::AMENDS_VISIT)
    }
}

/// What a resident's choice serves. Every option a provider offers names one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Need {
    Food,
    Sleep,
    /// Rest, warmth, an eased back.
    Ease,
    /// Work and what work stands on.
    Purpose,
    Company,
    #[default]
    Play,
    /// The home and its chores.
    Order,
    /// A machine's own servicing.
    Upkeep,
}

/// How pressing each need is, 0 (met) to 100 (cannot wait), read off the body
/// and the day. Derived, never stored: the body is the truth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Needs {
    pub food: i32,
    pub sleep: i32,
    pub ease: i32,
    pub purpose: i32,
    pub company: i32,
    pub play: i32,
    pub order: i32,
}

impl Needs {
    pub fn of(&self, need: Need) -> i32 {
        match need {
            Need::Food => self.food,
            Need::Sleep => self.sleep,
            Need::Ease | Need::Upkeep => self.ease,
            Need::Purpose => self.purpose,
            Need::Company => self.company,
            Need::Play => self.play,
            Need::Order => self.order,
        }
    }
}

/// Why the meal offer went to a different counter, as known at decision time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CounterFallback {
    BelievedClosed(Id),
    RunningLow(Id),
    RecentlyUnavailable(Id),
    SoldOut(Id),
    Shut(Id),
}

/// The structured reason behind one option: who offered it, the need it
/// serves and how pressing that was, the provider's own worth for it, and
/// every named nudge (temperament, bonds, memory, commitment, illness, the
/// bulletin) that moved the worth after.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reason {
    pub provider: String,
    pub need: Need,
    pub urgency: i32,
    pub base: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counter_fallback: Option<CounterFallback>,
    /// The first higher-ranked destination passed over for lack of access.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passed_over_route: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_barrier: Option<Blocked>,
    /// The hiking venue this choice gives up because Needle Peak is capped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capped_outing: Option<Id>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub factors: Vec<(String, i32)>,
    /// Which room at home they chose and why, in plain words, when the
    /// choice is worth telling (`home_rooms.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_choice: Option<String>,
    /// This option carries on the intention the resident already held.
    #[serde(default)]
    pub committed: bool,
    /// The intention dropped for this, if the resident held another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interrupted: Option<Need>,
}

impl Reason {
    /// One line a reader can take in: "food (urgency 80) via meals: base 310, walk -6, commitment +12".
    pub fn explain(&self) -> String {
        let mut s = format!(
            "{:?} (urgency {}) via {}: base {}",
            self.need, self.urgency, self.provider, self.base
        )
        .to_lowercase();
        for (name, d) in &self.factors {
            s.push_str(&format!(", {name} {d:+}"));
        }
        if let Some(room) = &self.room_choice {
            s.push_str(&format!(", {room}"));
        }
        if self.committed {
            s.push_str(", carrying on");
        }
        if let Some(n) = self.interrupted {
            s.push_str(&format!(", dropping {n:?}").to_lowercase());
        }
        s
    }

    /// The same reason in a story's words, without the scores: the need and
    /// how pressing it was, what most drew them to this option, what most
    /// counted against it and what they set aside. "They were hungry and liked
    /// the sound of it, though the cost of eating out counted against it."
    pub fn tell(&self) -> String {
        /// Nudges smaller than this are not worth a reader's attention.
        const NOTABLE: i32 = 5;
        let (strong, plain, mild) = match self.need {
            Need::Food => (
                "They were very hungry",
                "They were hungry",
                "They were a little peckish",
            ),
            Need::Sleep => (
                "They were exhausted",
                "They were tired",
                "They were a little tired",
            ),
            Need::Ease => (
                "They were worn out",
                "They needed a rest",
                "They could do with a rest",
            ),
            Need::Purpose => (
                "They badly wanted to get some work done",
                "They wanted to get some work done",
                "They had work in mind",
            ),
            Need::Company => (
                "They badly wanted company",
                "They wanted company",
                "They felt like some company",
            ),
            Need::Play => (
                "They badly needed some fun",
                "They wanted some fun",
                "They felt like something to enjoy",
            ),
            Need::Order => (
                "They could not bear the mess any longer",
                "They wanted things put in order",
                "They felt like tidying up",
            ),
            Need::Upkeep => (
                "It was overdue for servicing",
                "It was due for servicing",
                "It could do with servicing",
            ),
        };
        let mut s = match self.urgency {
            u if u >= 80 => strong,
            u if u >= 40 => plain,
            _ => mild,
        }
        .to_string();
        let mut notable: Vec<&(String, i32)> = self
            .factors
            .iter()
            .filter(|(name, d)| name != "urgency" && d.abs() >= NOTABLE)
            .collect();
        notable.sort_by_key(|(_, d)| -d.abs());
        let pulls: Vec<String> = notable
            .iter()
            .filter(|(_, d)| *d > 0)
            .take(2)
            .map(|(name, _)| drew(name))
            .collect();
        let against = notable
            .iter()
            .find(|(_, d)| *d < 0)
            .map(|(name, _)| deterred(name));
        match pulls.as_slice() {
            [] => {}
            [one] => s.push_str(&format!(", and {one}")),
            [one, two, ..] => s.push_str(&format!(", {one} and {two}")),
        }
        if self.committed {
            s.push_str(", and they meant to see it through");
        }
        if let Some(against) = against {
            s.push_str(&format!(", though {against} counted against it"));
        }
        if let Some(dropped) = self.interrupted.filter(|&n| n != self.need) {
            let what = match dropped {
                Need::Food => "a meal",
                Need::Sleep => "sleep",
                Need::Ease => "their rest",
                Need::Purpose => "work",
                Need::Company => "company",
                Need::Play => "their own pastime",
                Need::Order => "the chores",
                Need::Upkeep => "servicing",
            };
            s.push_str(&format!(". It meant setting aside {what}"));
        }
        s.push('.');
        s
    }
}

/// What a named nudge in favour of an option says in a story.
fn drew(name: &str) -> String {
    let tip = crate::ecology::SIGHTING_TIP;
    match name {
        "returning a favor" => "they owed a favor".into(),
        "appetite" => "they had an appetite for it".into(),
        "family table" => "the household was sitting down together".into(),
        "snow falling outside" => "snow was falling outside".into(),
        "temperament" => "it suited their temperament".into(),
        "bond" => "they were fond of the company".into(),
        "standing" => "they thought well of the company".into(),
        "commitment" => "they had already set their mind on it".into(),
        "plan" => "it was in their plans".into(),
        "bulletin" => "the forecast favoured it".into(),
        "weather" => "the weather suited it".into(),
        "scarcity" => "there was little of it about".into(),
        n if n.starts_with(tip) => format!("{} had passed on word of a sighting", &n[tip.len()..]),
        n if n.starts_with("won at ") => format!("they had won at {} before", &n[7..]),
        n => format!("{n} drew them"),
    }
}

/// What a named nudge against an option says in a story.
fn deterred(name: &str) -> String {
    match name {
        "walk" => "the walk".into(),
        "eating out" => "the cost of eating out".into(),
        "temperament" => "their temperament".into(),
        "memory" => "being turned back at the ferry the day before".into(),
        "bond" => "bad blood with the other".into(),
        "standing" => "a grudge".into(),
        "bulletin" => "the forecast".into(),
        "weather" => "the weather".into(),
        "illness" => "feeling ill".into(),
        "run down" => "feeling run down".into(),
        n if n.starts_with("lost at ") => format!("losing at {} last time", &n[8..]),
        n => n.into(),
    }
}

/// The plan's reason bound to the particular activity it started.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityReason {
    pub act: Act,
    pub start: Minute,
    pub reason: Reason,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hall_chair: Option<usize>,
}

pub const ISLAND_HALL: &str = "kitt-hall";
pub const HALL_BREAK: &str = "taking a seated break";
pub const HALL_WARMTH: &str = "warming up indoors";
pub const HALL_CHAIRS: [[f32; 2]; 6] = [
    [-15.0, -7.5],
    [-15.0, -4.5],
    [-15.0, -1.5],
    [-15.0, 1.5],
    [-15.0, 4.5],
    [-15.0, 7.5],
];

impl Agent {
    pub fn hall_chair(&self) -> Option<usize> {
        let active = self.activity_reason.as_ref()?;
        (self.act == Act::Rest && active.act == self.act && active.start == self.start)
            .then_some(active.hall_chair)
            .flatten()
    }
}

/// What a resident has set out to do and means to keep doing: the goal that
/// outlasts one activity. Options that carry it on are worth `commitment`
/// more; a different pick interrupts it and is recorded as such.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Intention {
    pub need: Need,
    pub act: Act,
    pub to: Id,
    pub since: Minute,
    pub commitment: i32,
    /// Decisions in a row that carried it on.
    pub steps: u32,
}

/// One step of the small plan a resident follows after what they are doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub need: Need,
    pub act: Act,
    pub to: Id,
}

/// The option the wind bulletin talked a resident out of at a decision: what
/// they would otherwise have done and where, the wind the bulletin gave, and
/// the ferry's limit it was over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GaveWay {
    pub act: Act,
    pub to: Id,
    pub wind_kmh: u64,
    pub limit: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Belief {
    pub district: usize,
    pub day: u64,
    pub closed: bool,
    pub source: Id,
    pub confidence: i32,
    pub evidence: u64,
    pub time: u64,
}

/// What happened between two residents that either of them cannot yet put
/// down: held by each side on their own bond, in their own words of blame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rift {
    /// The `social/quarrel` event that opened it.
    pub event: u64,
    pub since: Minute,
    /// Who this side holds in the wrong; the holder can name themselves.
    pub blame: Id,
    /// A friend of both who urged this side to make it up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mediator: Option<Id>,
}

/// What the pair can quote after the original event leaves the log.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RiftLine {
    pub event: u64,
    pub over: Over,
    pub words: String,
    pub refused_by: Option<Id>,
    pub refusals: u32,
}

/// The kinds of news that travel by word of mouth.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Tale {
    Helped,
    Repaid,
    Gift,
    Friends,
    Quarrel,
    Amends,
}

/// One piece of news a resident carries, first or second hand. It is private:
/// it can be partial, out of date or turned round by retelling, and it is
/// never read back as the truth of what happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tiding {
    pub tale: Tale,
    /// The one the news is mainly about: the helper, the giver, who started it.
    pub who: Id,
    pub other: Id,
    /// For a quarrel, whom this version holds in the wrong.
    pub blame: Option<Id>,
    /// The event the news began as, in the kernel's own record.
    pub origin: u64,
    pub at: Minute,
    /// Who told the holder; the holder themselves when they saw it.
    pub from: Id,
    pub hops: u8,
    pub confidence: i32,
    /// How many times the holder has passed it on.
    #[serde(default)]
    pub told: u8,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Romance {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_by: Option<Id>,
    /// Invitation still weighing on two friends after a refusal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unfinished: Option<u64>,
    pub invited: Minute,
    pub mutual: bool,
    pub evening: Option<Minute>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Bond {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub romance: Option<Romance>,
    pub trust: i32,
    /// What this side thinks of the other, much of it hearsay. -40..40.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub respect: i32,
    /// What this side holds against the other. 0..40.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rivalry: i32,
    /// Since when this side will not sit with the other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feud: Option<Minute>,
    /// When the favor this side owes was done; meaningful while `owed` is 1.
    #[serde(default)]
    pub owed_at: Minute,
    /// The `social/friends` event, once both sides count each other friends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub friends: Option<u64>,
    /// An open quarrel that this side has not put down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rift: Option<Rift>,
    /// Accepted amends awaiting the pair's next completed agreement to help.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amends_before_help: Option<u64>,
    /// When this side last had a sharp exchange with the other. A second one
    /// within a week opens a rift; a lone sharp word does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sharp_at: Option<Minute>,
    /// The speaker keeps the actual words even after the event ring rolls over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sharp_remark: Option<Box<(u64, String)>>,
    /// The words that started the quarrel, on the speaker's side only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rift_line: Option<Box<RiftLine>>,
    pub familiar: u32,
    pub cause: u64,
    pub owed: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favor_event: Option<u64>,
    /// The original exchange can leave the event ring before a resident walks back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_revisitable_favor: Option<Box<crate::Event>>,
    /// One opportunity to look for the helper at the original public venue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revisit: Option<(Id, Minute)>,
    /// Missed at the original venue. One more chance to try the work roster.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missed_favor_at: Option<Minute>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkshopStage {
    ToPrep,
    Preparing,
    ToRepair,
    Repairing,
    ToStore,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct WorkshopTask {
    pub thing: u32,
    pub cabinet: Id,
    pub stage: WorkshopStage,
}

/// A broken tool its owner means to have repaired: the one person they have
/// chosen to ask, and how the asking stands. Written when the tool breaks in
/// its owner's hands, and cleared when the mended tool is back in them or
/// the owner gives up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepairAsk {
    /// The broken tool, by serial.
    pub thing: u32,
    /// The kind of tool, as an item ordinal.
    pub item: Id,
    /// The resident chosen to be asked.
    pub repairer: Id,
    /// The minute the tool broke.
    pub since: Minute,
    /// The owner does not set out for it again before this minute.
    pub next: Minute,
    /// Residents who were asked and said no; they are not asked again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub turned_down: Vec<Id>,
    /// The `workshop/request` event and its minute, once the repairer agreed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted: Option<(u64, Minute)>,
}

/// A repair a workshop resident agreed to do for someone: that exact tool,
/// who asked, and the `workshop/request` event that recorded the agreement.
/// It is kept until the owner has the tool back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepairJob {
    pub thing: u32,
    pub asker: Id,
    pub request: u64,
    pub accepted: Minute,
}

/// A firsthand account, or the one report received in conversation.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct HarborAccount {
    pub boat: u32,
    pub fault: usize,
    pub harbor: Id,
    pub at: Minute,
    pub witness: Id,
    pub incident: u64,
    pub report: Option<u64>,
    /// When the boat came to rest at the harbor; news is fresh from then.
    /// A disabled boat can wait offshore before it is rowed in.
    #[serde(default)]
    pub grounded: Minute,
}

/// A resident waiting in their current room for their next passage to clear.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct CrowdWait {
    pub next: Id,
    pub until: Minute,
}

pub const COUNTER_QUEUE_PLACES: usize = 4;

/// A meal plan held while its owner waits for a dining seat.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CounterWait {
    pub joined: Minute,
    pub plan: Plan,
}

impl CounterWait {
    pub(super) const MAX_MINUTES: Minute = 40;

    pub(super) fn deadline(&self) -> Minute {
        self.joined.saturating_add(Self::MAX_MINUTES)
    }

    pub(super) fn valid(&self, a: &Agent, now: Minute) -> bool {
        a.act == Act::Wait
            && a.target == a.room
            && a.seat.is_none()
            && a.packed.is_none()
            && a.crowd_wait.is_none()
            && self.plan.act == Act::Eat
            && self.plan.to == a.room
            && self.plan.packed.is_none()
            && self.plan.visit.is_none()
            && self.joined <= a.start
            && now < self.deadline()
            && a.end <= self.deadline()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Agent {
    /// Personal freshness in thousandths. Clothing has its own condition.
    #[serde(default = "crate::home_rooms::full_freshness")]
    pub freshness: u16,
    #[serde(default)]
    pub(crate) retry_hygiene: Minute,
    /// When they last got up from sleep. Breaks ease fatigue, so a long
    /// evening of sitting in company can hide a whole day awake: bedtime
    /// also goes by this.
    #[serde(default)]
    pub(crate) woke: Minute,
    /// Intake event for the fish and salt already withdrawn for this shift.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) smokehouse_intake: Option<u64>,
    /// An outing with a rod in progress (`angling.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angling: Option<crate::angling::Angling>,
    /// Fish caught on a rod and not yet carried up to a kitchen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub creel: Vec<crate::angling::Fish>,
    #[serde(default)]
    pub(crate) creel_at: Minute,
    /// Their life with a rod: outings, fish, the best and the one that got away.
    #[serde(default, skip_serializing_if = "crate::angling::RodLog::is_empty")]
    pub rod: crate::angling::RodLog,
    /// The umbrella opened for the current walk, if it is still in hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) open_umbrella: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) road_patch: Option<crate::walk::RoadPatch>,
    #[serde(default, skip_serializing_if = "ToolLesson::is_empty")]
    pub tool_lesson: ToolLesson,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workshop_task: Option<WorkshopTask>,
    /// A broken tool of their own they mean to ask someone to repair.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repair_ask: Option<RepairAsk>,
    /// A repair they agreed to do for someone else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repair_job: Option<RepairJob>,
    /// Personal currency earned from completed work and spent in peer sales.
    #[serde(default)]
    pub money: u64,
    /// An Icon's last call at a household's door (`neighbourly.rs`): the
    /// home and the minute, whether the introduction was taken or not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) neighbourly_call: Option<(Id, Minute)>,
    #[serde(default, skip_serializing_if = "icon_power::Battery::is_full")]
    pub icon_battery: icon_power::Battery,
    /// Pay earned but not yet a whole unit, in tenths of a unit times
    /// minutes worked (`economy.rs`). Never reaches 600.
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub pay_accrued: u64,
    /// Personal observations of empty meal counters, keyed by service ID.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub retry_meal: BTreeMap<Id, Minute>,
    #[serde(default)]
    pub inventory: Vec<ItemStack>,
    pub seat: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counter_wait: Option<CounterWait>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub packed: Option<Id>,
    /// The portion being eaten and the pot it came from (`plate.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plate: Option<crate::plate::Plate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub learned_favorite: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub berry_rye_recipe: Option<crate::plate::BerryRyeRecipe>,
    /// Satisfying meals by dish, counted at most once per day.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) meal_appreciation: BTreeMap<Id, (u8, u64)>,
    pub partner: Option<Id>,
    #[serde(default)]
    pub started_talk: bool,
    pub room: Id,
    pub act: Act,
    pub start: u64,
    pub end: u64,
    pub target: Id,
    /// The open-ground line this walk to `target` takes instead of the route.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crossing: Option<Id>,
    /// The reason carried into the activity actually started at a destination.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity_reason: Option<ActivityReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) family_care: Option<(Id, Minute)>,
    /// Last day the resident reached a wildlife lookout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wildwatch_day: Option<u64>,
    /// A recent sighting passed on in conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wildlife_tip: Option<crate::ecology::WildlifeTip>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_exercise_day: Option<u64>,
    #[serde(default)]
    pub ridge_runs: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ridge_date: Option<crate::exercise::RidgeDate>,
    pub plan: Option<Plan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crowd_wait: Option<CrowdWait>,
    /// The goal held across decisions; see [`Intention`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intention: Option<Intention>,
    /// How many intentions this resident has dropped for something else.
    #[serde(default)]
    pub interruptions: u64,
    /// What comes after the present activity, next step first: back to the
    /// bench once the material is fetched, home after a day abroad.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agenda: Vec<Step>,
    /// The minute the agenda was drawn up; it lapses rather than nags.
    #[serde(default)]
    pub agenda_since: Minute,
    /// The material a deferred job at this resident's own bench is waiting on,
    /// asked for by name and carried by hand from the room that has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carried: Option<Carried>,
    /// The part a station order is waiting on: the depot's own stock, set
    /// aside for this resident to walk to the station that asked for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<CarriedPart>,
    pub hunger: i32,
    pub fatigue: i32,
    pub strain: i32,
    /// The start of the spell of hard weather this resident last made ready for.
    #[serde(default)]
    pub storm_ready: Minute,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) storm_call: Option<Box<storms::Call>>,
    pub cold: i32,
    pub mood: i32,
    pub emotion: i32,
    pub bonds: BTreeMap<Id, Bond>,
    pub belief: Option<Belief>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harbor_account: Option<HarborAccount>,
    pub memories: VecDeque<(u64, String)>,
    pub observations: VecDeque<u64>,
    pub scores: String,
    /// The options weighed at the last decision, best first after the
    /// bulletin and illness have had their say; the first is the one taken.
    /// Only the few that came closest are kept, for an observer to read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weighed: Vec<Plan>,
    /// The minute of the last decision `weighed` records.
    #[serde(default)]
    pub decided: u64,
    /// What the bulletin put off at that decision, if it changed the pick.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gave_way: Option<GaveWay>,
    pub cause: u64,
    pub last_chat: u64,
    /// The issue minute of the newest weather bulletin this resident has heard.
    #[serde(default)]
    pub heard: u64,
    /// How many km/h off the wind in the bulletin this resident believes it is:
    /// zero from the radio or a notice, and a little more wrong with every retelling.
    #[serde(default)]
    pub wind_slip: i16,
    #[serde(default)]
    pub(crate) bulletin_event: u64,
    /// Until when a cold keeps this resident in.
    #[serde(default)]
    pub ill_until: u64,
    /// One more than the day of the last feast this resident went to.
    #[serde(default)]
    pub festival: u64,
    /// The guest named on the resident's most recent lantern-night invitation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) lantern_guest: Option<Id>,
    /// A thought of someone the observer whispered, still to be acted on (`whisper.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whisper: Option<crate::whisper::Whisper>,
    /// The last bowl taken from a pot on a communal table (`kitchen.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bowl: Option<crate::kitchen::Bowl>,
    /// A bowl being fetched or carried to someone who went without (`carried.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carrying: Option<crate::carried::Carry>,
    /// A time and place agreed with someone, still to be kept (`meetup.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meetup: Option<crate::meetup::Meetup>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) confidence: Option<crate::romance::Confidence>,
    /// The room and minute of the last time this resident was turned back at a ferry by wind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turned_back: Option<(Id, Minute)>,
    #[serde(default)]
    pub(crate) visit_after: Minute,
    pub counts: BTreeMap<Act, u64>,
    pub hungry: u64,
    /// Minutes of practice behind each skill family, in `Domain::ALL` order.
    /// Practice is only ever added to: nothing spends it, so nothing here can
    /// be spent, and a skill that goes unused for a day rusters by a little.
    #[serde(default, skip_serializing_if = "is_practice")]
    pub practice: [u32; SKILLS],
    /// What the resident believes of their own skill in each family, in
    /// hundredths. This is a belief, not an ability: it moves with what the
    /// resident does, not with what they can do.
    #[serde(default, skip_serializing_if = "is_practice")]
    pub efficacy: [u16; SKILLS],
    /// The pull each family's work holds for the resident, in hundredths.
    #[serde(default, skip_serializing_if = "is_practice")]
    pub interest: [u16; SKILLS],
    /// The minutes of today spent away from each family, which is what a
    /// night's settling is measured against.
    #[serde(default, skip_serializing_if = "is_practice")]
    pub idle: [u32; SKILLS],
    /// Specialties the resident holds, as indexes into `Content::specialties`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub known: Vec<Id>,
    /// Minutes of work beside a holder, toward each specialty not yet held.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lessons: BTreeMap<Id, u32>,
    /// The one craft the resident has asked the hands that taught them the last
    /// to show them next, and the minute they asked at the bench. `None` while
    /// nobody is asked, and again once the asked craft is learned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<Request>,
    /// The leisure activity the resident spends free hours on, named by the
    /// `likes` line in content. Nothing is spent on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hobby: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<Id>,
    /// The day and the minutes of it already given to the pastime, so a day
    /// off holds the hobby to a morning's worth and leaves the rest of the
    /// day to meals, chores and company.
    #[serde(default)]
    pub pastime_today: (u64, u32),
    /// The duty the latest shift was spent on; it is the one just done once
    /// the resident is no longer at work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duty: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trial: Option<Trial>,
    #[serde(default)]
    pub reconsider: Minute,
    /// The boat the resident is out in: the serial of the thing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boat: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) boat_catch: Vec<crate::voyage::BoatCatch>,
    /// The errand being done now; settled when the outing finishes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub errand: Option<Id>,
    /// Errands done: how many times, and when last, by errand.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub errands: BTreeMap<Id, (u32, Minute)>,
    /// The chore being done in the minutes now running.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chore_run: Option<Id>,
    /// The chore begun and not finished.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<Task>,
    /// What was missing when a chore last failed, and since when.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lacks: Option<(Lack, Minute)>,
    /// Chores done: how many times, and when last, by chore.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub chores: BTreeMap<Id, (u32, Minute)>,
    /// News heard or seen, newest last; bounded, and old news is dropped.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tidings: Vec<Tiding>,
    /// Trinkets kept in a pocket or on a shelf: item to the event that found
    /// or gave it, so a gift can be traced back to the walk that found it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keepsakes: BTreeMap<Id, u64>,
    /// Who handed over each keepsake that came as a gift, so it is not
    /// handed straight back to them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keepsake_from: BTreeMap<Id, Id>,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Trial {
    pub source: Id,
    pub previous: Id,
    pub started: Minute,
    pub last_day: Option<u64>,
    pub visits: u8,
    pub enjoyment: i32,
    pub root: u64,
    pub last: u64,
}

fn is_practice(empty: &[impl Default + PartialEq]) -> bool {
    empty.iter().all(|v| *v == Default::default())
}
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Stats {
    /// Faults that have begun in made things, and shifts spent mending them.
    #[serde(default)]
    pub faults: u64,
    #[serde(default)]
    pub mended: u64,
    /// Loans of objects between residents, returns, and loans that ran late.
    #[serde(default)]
    pub lent: u64,
    #[serde(default)]
    pub returned: u64,
    /// Chores finished, broken off and given up; meals cooked at home and eaten there.
    #[serde(default)]
    pub chores_done: u64,
    #[serde(default)]
    pub chores_broken: u64,
    #[serde(default)]
    pub chores_abandoned: u64,
    #[serde(default)]
    pub home_meals: u64,
    #[serde(default)]
    pub bought: u64,
    #[serde(default)]
    pub overdue: u64,
    #[serde(default)]
    pub item_taken: u64,
    #[serde(default)]
    pub item_used: u64,
    pub crossings: u64,
    #[serde(default)]
    pub harvested: Vec<usize>,
    #[serde(default)]
    pub crafted: u64,
    /// Kilograms carried from the source of a resource to the room that uses it.
    #[serde(default)]
    pub hauled: u64,
    /// Kilograms carried by hand to a bench whose job was waiting on them.
    #[serde(default)]
    pub fetched: u64,
    /// Parts and consumables carried by hand from a depot to a station whose
    /// own store asked for one.
    #[serde(default)]
    pub supplied: u64,
    /// Units of counted stock carried from the depot's store to a shop shelf.
    #[serde(default)]
    pub restocked: u64,
    /// Crafts a resident asked the very hands that taught them the last to show
    /// them next, at the bench the lesson landed at: counted once each.
    #[serde(default)]
    pub asks: u64,
    /// Shifts spent at a place that had nothing to do the job with: the work
    /// was done, the thing it was for was not kept.
    #[serde(default)]
    pub dark: u64,
    /// Falling-outs begun, made up, friendships declared and tidings passed
    /// on by word of mouth.
    #[serde(default)]
    pub quarrels: u64,
    #[serde(default)]
    pub amends: u64,
    #[serde(default)]
    pub friendships: u64,
    #[serde(default)]
    pub told: u64,
    pub events: u64,
    pub decisions: u64,
    pub completed: u64,
    pub failed: u64,
    pub social: u64,
    pub changes: u64,
    pub transfers: u64,
    pub reroutes: u64,
    /// Choices the weather bulletin changed.
    #[serde(default)]
    pub heeded: u64,
    pub interrupted: u64,
    pub declined: u64,
    #[serde(default)]
    pub help_outcomes: u64,
    #[serde(default)]
    pub help_declined: u64,
    /// The times a help was the passing of a thing from one pair of hands to
    /// another, rather than only company.
    #[serde(default)]
    pub help_items: u64,
    /// The practice the island's work has added up, by skill family.
    #[serde(default)]
    pub skills: SkillLedger,
    pub example: Option<String>,
    /// Packed servings shared between the two residents of one coast outing.
    /// Appended last, defaulting to 0 for older saves.
    #[serde(default)]
    pub shared: u64,
}
/// One row per resource. All three quantities are kilograms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceStock {
    pub source: usize,
    pub gathered: usize,
    pub stored: usize,
}

/// One record per caller and destination, even after many runs.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RoverFavor {
    pub who: Id,
    pub station: Id,
    pub runs: u64,
    pub last_minute: u64,
    pub delivery: u64,
}

pub const SAVE_VERSION: u32 = 3;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub(super) pockets_initialized: bool,
    /// Colds caught and shaken off overnight that the household has yet to
    /// find out about: (minute it is noticed, who, caught from, until).
    /// `until` is 0 for a recovery.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) health_news: Vec<(u64, Id, Option<Id>, u64)>,
    #[serde(default)]
    pub power: power::Grid,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) thermal: BTreeMap<Id, thermal::Zone>,
    /// Neighbours an older resident asked round for supper, and whether
    /// the guest came back to look in on them.
    #[serde(default)]
    pub welcomes: welcome::Kitchens,
    /// What the observer has whispered, and what came of it.
    #[serde(default)]
    pub whispers: crate::whisper::Whispers,
    /// Troubles the visitor pointed out to somebody, and their answers
    /// (`pointing.rs`).
    #[serde(default, skip_serializing_if = "crate::pointing::Pointing::is_empty")]
    pub(super) pointing: crate::pointing::Pointing,
    /// The pots on the communal tables (`kitchen.rs`).
    #[serde(default)]
    pub kitchen: crate::kitchen::Kitchens,
    /// Plans to meet made in conversation, and what came of them (`meetup.rs`).
    #[serde(default)]
    pub meetups: crate::meetup::Meetups,
    /// The ferry vessel's serviceable parts and any repair under way.
    #[serde(default)]
    pub ferry_launch: ferry_parts::Launch,
    #[serde(default)]
    pub(super) table_games: table_game::TableGames,
    #[serde(default)]
    pub(super) cups: cups::Cups,
    #[serde(default)]
    pub(super) field_games: field_game::FieldGames,
    #[serde(default)]
    pub(super) tugs: tug::Tugs,
    pub(super) rings: ring::Rings,
    #[serde(default)]
    pub(super) target_range: target_range::RangeState,
    #[serde(default, skip_serializing_if = "clinic::Clinic::is_empty")]
    pub(super) clinic: clinic::Clinic,
    #[serde(default, skip_serializing_if = "transport::Transport::is_empty")]
    pub(super) transport: transport::Transport,
    pub surfaces: Vec<Surface>,
    #[serde(default)]
    pub(super) road_rides: Vec<RoadRide>,
    pub resources: Vec<ResourceStock>,
    #[serde(default)]
    pub container_inventory: Vec<Vec<ItemStack>>,
    pub version: u32,
    pub seed: u64,
    pub clock: Clock,
    pub data: Content,
    pub stats: Stats,
    pub events: VecDeque<Event>,
    pub stock: Vec<usize>,
    /// Portion of reach-main stock that has already seen one dawn.
    /// Older saves keep their full opening stock as fresh.
    #[serde(default)]
    pub reach_aged: usize,
    /// A bag off the depot shelf stays in the rover even while parked.
    #[serde(default)]
    pub rover_loaded: bool,
    /// Bags piled on top of the one in the tray (`bot_pile`).
    #[serde(default)]
    pub rover_pile: u8,
    #[serde(default)]
    pub rover_pile_praised: Minute,
    /// The longest jump anybody has watched the bot land (`bot_jump`).
    #[serde(default)]
    pub rover_jump: Option<crate::Jump>,
    #[serde(default)]
    pub rover_deliveries: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rover_favors: Vec<RoverFavor>,
    /// A serving off a kitchen pot in the rover's tray (`hot_plate.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rover_meal: Option<crate::RoverMeal>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rover_meals: Vec<crate::MealFavor>,
    #[serde(skip)]
    pub rover_word: crate::RoverWord,
    /// Who the bot has driven into lately (`bot_knocks.rs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rover_knocks: Vec<crate::Knock>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rover_bell: Option<crate::Bell>,
    #[serde(default)]
    pub rover_dents: u8,
    /// Holes the bot has left in people's sheds (`bot_shed.rs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rover_holes: Vec<crate::Hole>,
    /// How many times the depot has patched the bot up.
    #[serde(default)]
    pub rover_mends: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rover_bench: Option<crate::Bench>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rover_grounded: Option<crate::Grounded>,
    /// Tips, fitted parts, charge and tyre wear (`bot_kit.rs`).
    #[serde(default)]
    pub rover_kit: crate::Kit,
    /// Old parts lying out on the island and what became of them (`bot_finds.rs`).
    #[serde(default)]
    pub rover_finds: crate::Finds,
    /// What the visitor has found out about the island's places, and the
    /// notebooks in the tins out there (`wiki.rs`).
    #[serde(default, skip_serializing_if = "crate::wiki::Wiki::is_empty")]
    pub wiki: crate::wiki::Wiki,
    /// What people have left on it and who cleans it (`bot_looks.rs`).
    #[serde(default)]
    pub rover_looks: crate::Looks,
    /// The driver's bot left working by itself (`bot_shift.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rover_shift: Option<crate::Shift>,
    /// The island's own delivery bots (`town_bots.rs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub town_bots: Vec<crate::TownBot>,
    /// When each batch of perishable food in a home larder came in, keyed by
    /// larder container (`freshness.rs`). The counts stay in
    /// `container_inventory`; older saves start every batch fresh.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub larder_lots: BTreeMap<Id, Vec<crate::freshness::Lot>>,
    /// The made objects as saved; see `Sim::things`.
    #[serde(default)]
    pub things: Vec<ThingRecord>,
    /// The next thing serial; serials are never reused.
    #[serde(default)]
    pub thing_next: u32,
    /// Floors and dishes in each home, by room.
    #[serde(default)]
    pub upkeep: BTreeMap<Id, Upkeep>,
    /// Long cords run out, and the house breakers they hang on (`cords.rs`).
    #[serde(default)]
    pub cords: crate::cords::Cords,
    /// Figures standing in the snow by people's doors (`snow.rs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub snow_figures: Vec<crate::snow::SnowFigure>,
    /// The order book: one line per part a station has asked a depot for, kept
    /// after it is filled; see `Sim::write_orders`.
    #[serde(default)]
    pub orders: Vec<Order>,
    /// The depot vehicles out on the road, at most one trip per vehicle.
    #[serde(
        default,
        alias = "freight_trip",
        deserialize_with = "deserialize_freight_trips",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub(super) freight_trips: Vec<FreightTrip>,
    #[serde(default)]
    pub(super) truck_wear: Option<u64>,
    #[serde(default)]
    pub(super) road_recovery: Option<crate::RoadRecovery>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roadside_outcome: Option<Event>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missed_freight: Option<crate::MissedFreight>,
    /// The mainland freighter's round (`freighter.rs`).
    #[serde(default)]
    pub freighter: crate::freighter::Freighter,
    /// The school day's record (`school.rs`).
    #[serde(default)]
    pub school: crate::school::School,
    /// A ferry consignment standing in the Island store while a store hand,
    /// and perhaps a neighbour, stacks it (`supply::stack`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) store_stack: Option<crate::StoreStack>,
    /// Allows a replay of the same shop demand with no depot vehicle available.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub freight_truck_unavailable: bool,
    /// The island's memory of its own notable moments; see `history`.
    #[serde(default, skip_serializing_if = "History::is_empty")]
    pub history: History,
    /// The island's wildlife; see `ecology`.
    #[serde(default)]
    pub ecology: ecology::Ecology,
    /// Today's birthday supper and the keepsakes given at one; see `birthday`.
    #[serde(default, skip_serializing_if = "birthday::Birthdays::is_empty")]
    pub(super) birthdays: birthday::Birthdays,
    #[serde(default)]
    pub family_planning: FamilyPlanning,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) family_plans: BTreeMap<Id, births::FamilyPlan>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) visits: BTreeMap<Id, visits::Visit>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) inn_stays: BTreeMap<Id, inn::Stay>,
    /// Trips to far places, planned, under way and remembered (`trek.rs`).
    #[serde(default)]
    pub(super) treks: trek::Treks,
    /// What each resident is after, and the wishes that came true (`wishes.rs`).
    #[serde(default)]
    pub(super) wishes: wishes::Wishes,
    /// What is said of particular things, and the mug (`legends.rs`).
    #[serde(default)]
    pub(super) legends: legends::Legends,
    /// Icons that have stood down for want of company, and who came (`custom.rs`).
    #[serde(default, skip_serializing_if = "custom::Custom::is_empty")]
    pub(super) custom: custom::Custom,
    /// What was set down on a strand and the tide came for (`tideline.rs`).
    #[serde(default, skip_serializing_if = "tideline::Tidelines::is_empty")]
    pub(super) tidelines: tideline::Tidelines,
    /// Corners made over for someone, and where people sit out (`nook.rs`).
    #[serde(default, skip_serializing_if = "nook::Nooks::is_empty")]
    pub(super) nooks: nook::Nooks,
    /// Armfuls of shopping that went down in the lane (`spill.rs`).
    #[serde(default, skip_serializing_if = "spill::Spills::is_empty")]
    pub(super) spills: spill::Spills,
    /// Umbrellas the wind had a go at (`gust.rs`).
    #[serde(default, skip_serializing_if = "gust::Gusts::is_empty")]
    pub(super) gusts: gust::Gusts,
    /// Loads that got away from their haulers on a hill (`runaway.rs`).
    #[serde(default, skip_serializing_if = "runaway::Runaways::is_empty")]
    pub(super) runaways: runaway::Runaways,
    /// Gulls that went for somebody's dinner out of doors (`snatch.rs`).
    #[serde(default, skip_serializing_if = "snatch::Snatches::is_empty")]
    pub(super) snatches: snatch::Snatches,
    /// Tails that came round into somebody, and rags tied on (`sweep.rs`).
    #[serde(default, skip_serializing_if = "sweep::Sweeps::is_empty")]
    pub(super) sweeps: sweep::Sweeps,
    /// Launches that eased off under somebody stepping ashore (`gangway.rs`).
    #[serde(default, skip_serializing_if = "gangway::Gangways::is_empty")]
    pub(super) gangways: gangway::Gangways,
    /// Baskets of fish hauled up a pier and weighed (`landing.rs`).
    #[serde(default, skip_serializing_if = "landing::Baskets::is_empty")]
    pub(super) baskets: landing::Baskets,
    /// Slides made on the lanes in a frost, and who went down them (`ice.rs`).
    #[serde(default, skip_serializing_if = "ice::Ice::is_empty")]
    pub(super) ice: ice::Ice,
    /// Blankets taken out of doors, and what the wind did with them (`picnic.rs`).
    #[serde(default, skip_serializing_if = "picnic::Picnics::is_empty")]
    pub(super) picnics: picnic::Picnics,
    /// Where everyone usually is, hour by hour, and who was missed (`habits.rs`).
    #[serde(default, skip_serializing_if = "habits::Habits::is_empty")]
    pub(super) habits: habits::Habits,
    /// The island's bicycles, who came off one and where (`cycling.rs`).
    #[serde(default, skip_serializing_if = "cycling::Cycling::is_empty")]
    pub(super) cycling: cycling::Cycling,
    /// Who passed whom on the lane, and what it has come to (`passing.rs`).
    #[serde(default, skip_serializing_if = "passing::Passings::is_empty")]
    pub(super) passings: passing::Passings,
    /// The stand's pickups and whom they stopped for (`lifts.rs`).
    #[serde(default, skip_serializing_if = "lifts::Lifts::is_empty")]
    pub(super) lifts: lifts::Lifts,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) weather_exchange_planned: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) returns: BTreeMap<Id, visits::ReturnInvite>,
    /// Welcomes and invitations of open and recently returned exchanges,
    /// kept past the rolling event log so the story can still be told.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) visit_pins: BTreeMap<u64, Event>,
    #[serde(default, skip_serializing_if = "lost_found::LostAndFound::is_empty")]
    pub(super) lost: lost_found::LostAndFound,
    /// The scheduled bulletin issue Marit last checked and posted for the ferry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) kittiwake_posted_issue: Option<Minute>,
    /// Kittiwake's wash-house copper and who used it today.
    #[serde(default, skip_serializing_if = "wash_house::WashHouse::is_default")]
    pub(super) wash_house: wash_house::WashHouse,
    /// Household and co-op hydroponic beds and their saved crop lots.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beds: Vec<greenhouse::GrowBed>,
    /// Plans handed to residents by a scenario, taken up at their next
    /// decision in place of their own choice. Empty in the default world.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub assigned: BTreeMap<Id, Plan>,
}

fn is_zero_u64(x: &u64) -> bool {
    *x == 0
}
fn is_zero(x: &i32) -> bool {
    *x == 0
}

#[cfg(test)]
mod reason_tests {
    use super::*;

    fn reason(need: Need, urgency: i32, factors: &[(&str, i32)]) -> Reason {
        Reason {
            provider: "company".into(),
            need,
            urgency,
            base: 100,
            factors: factors.iter().map(|(n, d)| (n.to_string(), *d)).collect(),
            ..Reason::default()
        }
    }

    #[test]
    fn a_story_tells_the_reason_without_its_scores() {
        let mut r = reason(
            Need::Company,
            45,
            &[
                ("walk", -6),
                ("returning a favor", 24),
                ("urgency", 2),
                ("temperament", 1),
                ("weather", -14),
            ],
        );
        r.interrupted = Some(Need::Play);
        assert_eq!(
            r.tell(),
            "They wanted company, and they owed a favor, though the weather counted against it. \
             It meant setting aside their own pastime."
        );
        let r = reason(
            Need::Play,
            90,
            &[("eating out", -12), ("appetite", 8), ("bond", 6)],
        );
        assert_eq!(
            r.tell(),
            "They badly needed some fun, they had an appetite for it and they were fond of \
             the company, though the cost of eating out counted against it."
        );
        let told = reason(Need::Order, 20, &[("walk", -2)]).tell();
        assert_eq!(told, "They felt like tidying up.");
        assert!(!told.chars().any(|c| c.is_ascii_digit()));
    }
}
