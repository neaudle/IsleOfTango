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
    /// The walk is the one home: the part lies in the hands and is carried back
    /// to the depot it came from, so `from` is the station room, `to` the depot
    /// room, `shelf` the shelf it was taken off and `cabinet` the depot container
    /// it is handed into. A part only spoken for at the depot is never one of
    /// these, and no part of this kind is counted as the depot's serviceable
    /// stock: a worked-down part is not a spare.
    #[serde(default)]
    pub home: bool,
    /// The keeper's own look at the part this walk is for, as the keeper carries
    /// it: a report written at the station, carried over the cape by the hands
    /// that wrote it, and told to whoever stands at the depot on the minute the
    /// keeper walks in. An empty report is no report: a keeper who never looked at
    /// the lamp carries nothing to tell, and while the walk is only spoken for at
    /// the depot there is nothing to tell yet, because the look was taken at the
    /// station the walk walked to.
    #[serde(default)]
    pub report: Seen,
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
    pub reserved: ItemStack,
}

/// One keeper's own look at a station's part, as the keeper carries it: the
/// `work/seen` telling by its id, the shift and the room it was taken in, and the
/// wear that was read off the shelf it lies on. It is copied out of the keeper's
/// own telling on the minute it is taken, so the report a walk carries home is
/// the keeper's knowledge and not a line in a log the island has room for only a
/// few thousand of. `id` is `0` when there is no such look: a keeper who never
/// looked at the lamp carries nothing to tell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    /// The keeper's own `work/seen` telling, as an event ordinal.
    pub id: u64,
    /// The shift the look was taken on.
    pub duty: Id,
    /// The room the look was taken in.
    pub room: Id,
    /// Uses left of the uses the part was made with, as they were read.
    pub uses: usize,
    pub made: usize,
}

/// One word one pair of hands carries for another pair of lips: the news a
/// resident gives away on the minute the carrier stands in their room with the
/// walk already begun, named for the one resident it is for, and told to that
/// one resident on the minute the carrier walks into their room. It carries the
/// day's weather as the speaker had it, no more and no less; `issued` is the
/// bulletin heard, and `said` is the `word/spoke` telling that gave the word in
/// charge, so the word's whole life is two events the island already keeps.
/// `said` is `0` when there is no word: hands that were asked to carry nothing
/// carry nothing, and the island writes no word for a walk it did not speak.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Word {
    /// The resident who spoke it.
    pub from: Id,
    /// The resident it is named for, and the only one it is told to.
    pub to: Id,
    /// The room it was spoken in, which is the room the carrier walked out of.
    pub room: Id,
    /// The issue minute of the bulletin the word carries.
    pub issued: Minute,
    /// The `word/spoke` telling that gave the word in charge.
    pub said: u64,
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

/// One day's extension of one counter's own hours: the counter that stood shut
/// that day, the hands working the settlement's workshop on the minute it was
/// kept open, the ONE late visitor it was kept open for, and the day it was
/// kept on. One line per counter per day, and no more: the hands at the workshop
/// hold the door for one body, not for the settlement, and they hold it only
/// while they stand there. Nothing is opened on a schedule and nothing is asked
/// of the hands that keep it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// The counter that was kept open, as a service ordinal.
    pub counter: Id,
    /// The pair of hands working the workshop on that minute.
    pub worker: Id,
    /// The one late visitor the counter was kept open for.
    pub visitor: Id,
    /// The day it was kept open on.
    pub day: u64,
}

/// One disagreement as each half of it remembers it: the other pair of hands
/// it was with, the `social/accepted` telling it was, and where and when it
/// was spoken. It is a memory, not a ledger - nothing is owed by it, nothing
/// settles it by itself, and each of the pair keeps their own copy of what
/// happened. A resident carrying one may speak to the other half of it; a
/// resident who has spoken is carrying nothing, and the other half is left
/// standing in the disagreement exactly as long as they choose to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Breach {
    /// The other pair of hands in it.
    pub peer: Id,
    /// The `social/accepted` telling the disagreement was.
    pub said: u64,
    /// The room it was spoken in.
    pub room: Id,
    /// The minute it was.
    pub at: Minute,
}

/// One material one pair of hands is carrying for one deferred job. It is
/// written when the resident sets out, filled in when the load is lifted, and
/// spent when it is put into the store of the room that asked for it.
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
    /// The deferred job it is meant to unblock, as a recipe ordinal.
    pub recipe: Id,
    /// The minute the load was lifted, or `usize::MAX` while this is only the
    /// ask: the material is in the hands from that minute, not before.
    pub lifted: Minute,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plan {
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bond {
    pub trust: i32,
    pub familiar: u32,
    pub cause: u64,
    pub owed: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favor_event: Option<u64>,
    /// One opportunity to look for the helper at the original public venue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revisit: Option<(Id, Minute)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Agent {
    /// Personal currency earned from completed work and spent in peer sales.
    #[serde(default)]
    pub money: u64,
    /// Personal observations of empty meal counters, keyed by service ID.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub retry_meal: BTreeMap<Id, Minute>,
    #[serde(default)]
    pub inventory: Vec<ItemStack>,
    pub seat: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub packed: Option<Id>,
    pub partner: Option<Id>,
    pub room: Id,
    pub act: Act,
    pub start: u64,
    pub end: u64,
    pub target: Id,
    pub plan: Option<Plan>,
    /// The material a deferred job at this resident's own bench is waiting on,
    /// asked for by name and carried by hand from the room that has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carried: Option<Carried>,
    /// The part a station order is waiting on: the depot's own stock, set
    /// aside for this resident to walk to the station that asked for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<CarriedPart>,
    /// The word a resident asked this pair of hands to carry, named for one
    /// resident at the far end of a walk these hands are walking anyway: it is
    /// taken up in the room the walk sets out from and given up in the room it
    /// arrives at, and it is told to nobody in between.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word: Option<Word>,
    pub hunger: i32,
    pub fatigue: i32,
    pub strain: i32,
    pub cold: i32,
    pub mood: i32,
    pub emotion: i32,
    pub bonds: BTreeMap<Id, Bond>,
    pub belief: Option<Belief>,
    pub memories: VecDeque<(u64, String)>,
    pub observations: VecDeque<u64>,
    pub scores: String,
    pub cause: u64,
    pub last_chat: u64,
    /// The issue minute of the newest weather bulletin this resident has heard.
    #[serde(default)]
    pub heard: u64,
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
    /// The last disagreement these hands were in, as they themselves carry it:
    /// who it was with and which telling it was. `None` while they carry
    /// nothing, which is also the case once they have spoken to that person
    /// about it. It obliges nobody to answer and settles nothing by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub breach: Option<Breach>,
    /// The leisure activity the resident spends free hours on, named by the
    /// `likes` line in content. Nothing is spent on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hobby: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<Id>,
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
    /// The errand being done now; settled when the outing finishes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub errand: Option<Id>,
    /// Errands done: how many times, and when last, by errand.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub errands: BTreeMap<Id, (u32, Minute)>,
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
    /// Loads a second pair of hands took the other end of, on the minute an
    /// accepted request for help found the hands that asked standing with a
    /// full hand-load in them: one load, two pairs of hands, counted once each.
    #[serde(default)]
    pub co_carried: u64,
    /// Parts and consumables carried by hand from a depot to a station whose
    /// own store asked for one.
    #[serde(default)]
    pub supplied: u64,
    /// Worked-down parts carried by hand from a station back to the depot that
    /// sent the fresh one over: one part, one way home, counted once each.
    #[serde(default)]
    pub returned: u64,
    /// Parts swapped at a working place that keeps a spare: a worked-out core hung
    /// on its cabinet and a whole spare of the same part walked out with, counted
    /// once each.
    #[serde(default)]
    pub swapped: u64,
    /// Words one settlement left with the hands walking out of it, named for one
    /// resident at the far end, and heard there: counted once each, on the walk
    /// the island was walking anyway.
    #[serde(default)]
    pub words: u64,
    /// Crafts a resident asked the very hands that taught them the last to show
    /// them next, at the bench the lesson landed at: counted once each.
    #[serde(default)]
    pub asks: u64,
    /// Shifts spent on a duty that belongs to a pair of hands away from the
    /// settlement it is done at: one qualified peer covering for one named duty,
    /// counted once each.
    #[serde(default)]
    pub covered: u64,
    /// Packed servings shared between the two residents who came out to one
    /// coast outing: one serving spent, two pairs of hands eased by half of it
    /// each, counted once each.
    #[serde(default)]
    pub shared: u64,
    /// Counters that stood shut for the day and were kept open by the hands
    /// working the settlement's own workshop on that minute: one late visitor
    /// fed at each, counted once each.
    #[serde(default)]
    pub kept_open: u64,
    /// Attempts made by one half of a recorded disagreement to speak to the
    /// other half about it: offered, not accepted, not forgiven, and counted
    /// once each.
    #[serde(default)]
    pub apologies: u64,
    /// Shifts spent at a place that had nothing to do the job with: the work
    /// was done, the thing it was for was not kept.
    #[serde(default)]
    pub dark: u64,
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
}
/// One row per resource. All three quantities are kilograms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceStock {
    pub source: usize,
    pub gathered: usize,
    pub stored: usize,
}

pub const SAVE_VERSION: u32 = 3;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub surfaces: Vec<Surface>,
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
    /// The made objects as saved; see `Sim::things`.
    #[serde(default)]
    pub things: Vec<ThingRecord>,
    /// The order book: one line per part a station has asked a depot for, kept
    /// after it is filled; see `Sim::write_orders`.
    #[serde(default)]
    pub orders: Vec<Order>,
    /// The counters kept open past their own hours by workshop hands on site:
    /// one line per counter per day, for one late visitor; see `Sim::kept_open`.
    #[serde(default)]
    pub kept_open: Vec<Kept>,
}
