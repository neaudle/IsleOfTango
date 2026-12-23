//! The island's own memory. Every logged event passes through [`History::note`];
//! the significant ones become [`Moment`]s that settle on the place they
//! happened, the people involved and the island chronicle. Places earn a
//! standing (and in time a nickname) from what happens there, and that
//! standing feeds back into decisions through the `history` bias in `decide`.
//!
//! Everything here is derived from the event's structured fields (system,
//! kind, outcome), never its wording, and only from the event stream, so it is
//! deterministic and replays identically.
use super::*;

/// Minutes in an island week and season, for the chronicle's headings.
pub const WEEK: Minute = 7 * 1440;
pub const SEASON: Minute = 28 * 1440;
/// What a place is lately known for fades by half over this long.
const FADE: Minute = 3 * 1440;
/// The fade is taken in quarter steps: each multiplies by `STEP_KEEP`/1000 (four make a half).
const STEP: Minute = FADE / 4;
const STEP_KEEP: i32 = 841;
/// The same thing at the same place is one moment until this long has passed.
const ECHO: Minute = 1440;
/// The most moments the chronicle keeps.
pub const CHRONICLE_CAP: usize = 1024;
const KEEP: usize = 16;
/// The lowest a resident's own feeling for a place can be pushed by routine trouble.
const ROUTINE_FLOOR: i32 = -8;
/// One fresh moment in [`PlaceMemory::recent`].
const FRESH: i32 = 100;
/// A place's standing runs from `-SPAN` (nothing but trouble) to `SPAN` (nothing but good).
pub const SPAN: i32 = 24;
/// How much recent weight (sway x `FRESH`) a place needs before its standing
/// leaves the middle: a place where little happens stays ordinary.
const CALM: i64 = 12 * FRESH as i64;
/// Routine trouble (refusals, mishaps, weather, breakages) counts for no more
/// than this much weight: by itself it makes a place uneasy, never ill-starred.
const ROUTINE_CAP: i64 = 6 * FRESH as i64;
/// Recent strength a trait needs to name a place, and below which a name is dropped.
const EARN_NAME: i32 = 250;
const KEEP_NAME: i32 = 100;
/// A held nickname is safe from rivals this long (unless its own trait fades away).
const NAME_TENURE: Minute = 7 * 1440;
const NAMINGS_CAP: usize = 64;

fn faded(mut n: i32, steps: u64) -> i32 {
    for _ in 0..steps {
        if n == 0 {
            break;
        }
        n = n * STEP_KEEP / 1000;
    }
    n
}

/// What sort of moment it was. The sign of [`Mark::weight`] says how the place remembers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Mark {
    /// The first time this ever happened here.
    First,
    Quarrel,
    Mended,
    Friendship,
    Gift,
    Festival,
    Birthday,
    Birth,
    Stranded,
    Storm,
    Breakdown,
    Mishap,
    Refusal,
    Voyage,
    Find,
    Tale,
    /// Care given, a favour accepted, something shared.
    Kindness,
}
impl Mark {
    pub fn weight(self) -> i32 {
        match self {
            Mark::Birth => 9,
            Mark::Festival => 6,
            Mark::Friendship => 5,
            Mark::Mended | Mark::Birthday => 5,
            Mark::Gift => 4,
            Mark::Find | Mark::Kindness => 3,
            Mark::First | Mark::Voyage | Mark::Tale => 2,
            // Everyday trouble is common; it should colour a place, not damn it.
            Mark::Refusal | Mark::Mishap | Mark::Storm => -1,
            // A quarrel is routine on a small island: it stings, it does not curse.
            Mark::Breakdown | Mark::Quarrel => -2,
            Mark::Stranded => -3,
        }
    }
    /// Everyday trouble: it can sour a resident on a place only so far (see [`ROUTINE_FLOOR`]).
    pub fn routine(self) -> bool {
        matches!(
            self,
            Mark::Quarrel | Mark::Refusal | Mark::Mishap | Mark::Storm | Mark::Breakdown
        )
    }
    /// How hard one moment of this mark pulls on the standing of the place it
    /// happened at. Unlike [`Mark::weight`] trouble counts in full here: a
    /// place's standing is the balance of its recent good against its recent bad.
    pub fn sway(self) -> i32 {
        match self {
            Mark::Birth => 0,
            Mark::Festival => 16,
            Mark::Friendship | Mark::Mended | Mark::Birthday => 5,
            Mark::Gift => 4,
            Mark::Find | Mark::Kindness => 3,
            Mark::Voyage | Mark::Tale => 2,
            // A first is worth telling, but says nothing of the place.
            Mark::First => 0,
            Mark::Refusal | Mark::Storm => -1,
            Mark::Mishap | Mark::Breakdown => -2,
            Mark::Quarrel | Mark::Stranded => -6,
        }
    }
    /// Trouble that is part of ordinary life; see [`ROUTINE_CAP`].
    fn humdrum(self) -> bool {
        matches!(
            self,
            Mark::Refusal | Mark::Mishap | Mark::Storm | Mark::Breakdown
        )
    }
    pub fn trouble(self) -> bool {
        self.weight() < 0
    }
    /// The mark an event earns, if it is worth remembering at all.
    pub fn of(e: &Event) -> Option<Mark> {
        Some(match (e.system.as_str(), e.kind.as_str()) {
            ("social", "quarrel" | "feud") => Mark::Quarrel,
            // Looking in on a neighbour, taking them in, pulling together in a storm.
            (_, "check_on" | "shelter" | "mutual_aid") => Mark::Kindness,
            ("inn", _) => Mark::First,
            ("social", "mend" | "amends") => Mark::Mended,
            ("social", "friends") => Mark::Friendship,
            ("social", "gift") => Mark::Gift,
            (_, "festival") => Mark::Festival,
            (_, "birthday") => Mark::Birthday,
            ("family", "birth") => Mark::Birth,
            ("family", "ready for floor play") => Mark::First,
            ("family", "shared supper") => Mark::Kindness,
            (_, "stranded") => Mark::Stranded,
            ("resources", "rough_seas") | ("weather", "heed") => Mark::Storm,
            ("vessel", "fault") | ("chore", "broken") | ("power", "outage") => Mark::Breakdown,
            ("transport", "line_down" | "works_stood_down") => Mark::Breakdown,
            ("transport", "turned_back" | "care_waiting" | "care_given_up") => Mark::Stranded,
            ("transport", "line_restored") => Mark::Mended,
            ("transport", "pole_delivered" | "care_seen") => Mark::Kindness,
            (_, "voyage") => Mark::Voyage,
            (_, "find") => Mark::Find,
            (_, "tale") => Mark::Tale,
            ("social", "care" | "share" | "accepted") => Mark::Kindness,
            // A rescue's helper thanked at a bonfire in their honor.
            ("thanks", "raised a cup") => Mark::Kindness,
            // A neighbour fed by an older resident, and coming back to them.
            ("welcome", "supper" | "checked in") => Mark::Kindness,
            // A resident going out of their way to welcome a visitor.
            ("tourist", "welcomed") => Mark::Kindness,
            _ => match e.outcome {
                Outcome::Fine => return None,
                Outcome::Refused => Mark::Refusal,
                Outcome::Hindered => Mark::Storm,
                Outcome::Failed => Mark::Mishap,
            },
        })
    }
    /// A plain plural word for this kind of moment, for summaries.
    pub fn word(self) -> &'static str {
        match self {
            Mark::First => "firsts",
            Mark::Quarrel => "quarrels",
            Mark::Mended => "reconciliations",
            Mark::Friendship => "new friendships",
            Mark::Gift => "gifts",
            Mark::Festival => "festivals",
            Mark::Birthday => "birthdays",
            Mark::Birth => "births",
            Mark::Stranded => "strandings",
            Mark::Storm => "weather setbacks",
            Mark::Breakdown => "breakdowns",
            Mark::Mishap => "mishaps",
            Mark::Refusal => "refusals",
            Mark::Voyage => "voyages",
            Mark::Find => "finds",
            Mark::Tale => "tales",
            Mark::Kindness => "kindnesses",
        }
    }
    /// What a season is called when this is what filled it.
    fn era(self) -> &'static str {
        match self {
            Mark::Quarrel | Mark::Refusal => "the Season of Hard Words",
            Mark::Mended => "the Season of Amends",
            Mark::Friendship => "the Season of New Friends",
            Mark::Gift => "the Generous Season",
            Mark::Festival | Mark::Birthday => "the Merry Season",
            Mark::Stranded => "the Season the Ferry Failed",
            Mark::Storm => "the Season of Storms",
            Mark::Breakdown | Mark::Mishap => "the Season of Broken Things",
            Mark::Voyage => "the Season of Sails",
            Mark::Find => "the Season of Finds",
            Mark::Tale => "the Season of Tales",
            Mark::Kindness => "the Kind Season",
            Mark::Birth | Mark::First => "the Season of Beginnings",
        }
    }
    /// How the chronicle words a moment of this mark; `{a}`, `{b}` and `{at}` are filled in.
    fn phrase(self) -> &'static str {
        match self {
            Mark::First => "{a} did something new at {at}",
            Mark::Quarrel => "{a} and {b} quarrelled at {at}",
            Mark::Mended => "{a} and {b} made it up at {at}",
            Mark::Friendship => "{a} and {b} became friends at {at}",
            Mark::Gift => "{a} gave {b} a gift at {at}",
            Mark::Festival => "{a} kept the festival at {at}",
            Mark::Birthday => "{a} marked a birthday at {at}",
            Mark::Birth => "{a} was born at {at}",
            Mark::Stranded => "{a} was stranded at {at}",
            Mark::Storm => "the weather stopped {a} at {at}",
            Mark::Breakdown => "something broke on {a} at {at}",
            Mark::Mishap => "{a}'s work came to nothing at {at}",
            Mark::Refusal => "{a} was turned down by {b} at {at}",
            Mark::Voyage => "{a} set out from {at}",
            Mark::Find => "{a} found something at {at}",
            Mark::Tale => "{a} told {b} a tale at {at}",
            Mark::Kindness => "{a} did {b} a kindness at {at}",
        }
    }
    /// The kind of thing that happened, as a plain lower-case word for the
    /// place list. Marks that share an epithet share a word.
    fn plain(self) -> &'static str {
        match self {
            Mark::Quarrel | Mark::Refusal => "quarrels",
            Mark::Mended => "making up",
            Mark::Friendship => "friendships",
            Mark::Gift => "gifts",
            Mark::Festival | Mark::Birthday => "celebrations",
            Mark::Stranded => "stranding",
            Mark::Storm => "storms",
            Mark::Breakdown | Mark::Mishap => "mishaps",
            Mark::Voyage => "departures",
            Mark::Find => "finds",
            Mark::Tale => "tales",
            Mark::Kindness => "kindness",
            Mark::First => "firsts",
            Mark::Birth => "births",
        }
    }
    /// The nickname a place earns when this is what it is known for.
    pub fn epithet(self) -> &'static str {
        match self {
            Mark::Quarrel | Mark::Refusal => "Quarrel Corner",
            Mark::Mended => "the Mending Place",
            Mark::Friendship => "Friends' Meeting",
            Mark::Gift => "the Giving Spot",
            Mark::Festival | Mark::Birthday => "the Merry Ground",
            Mark::Stranded => "Strandwait",
            Mark::Storm => "Stormwatch",
            Mark::Breakdown | Mark::Mishap => "Hard Luck Yard",
            Mark::Voyage => "Farewell Steps",
            Mark::Find => "Finders' Nook",
            Mark::Tale => "the Telling Place",
            Mark::Kindness => "Good Neighbours' Corner",
            Mark::Birth | Mark::First => "the Old Start",
        }
    }
}

/// One remembered moment: a pointer back at its event plus who, where and what.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Moment {
    pub time: Minute,
    pub event: u64,
    pub mark: Mark,
    pub room: Id,
    pub actor: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peer: Option<Id>,
    /// The event's system and kind, so a `First` says a first of what.
    pub what: String,
    /// The event's own wording, kept for stories.
    pub detail: String,
}
impl Moment {
    pub fn week(&self) -> u64 {
        self.time / WEEK
    }
    pub fn season(&self) -> u64 {
        self.time / SEASON
    }
    pub fn weight(&self) -> i32 {
        self.mark.weight()
    }
}

/// What a place has seen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlaceMemory {
    /// What has lately happened here, by mark: `FRESH` per thing per day,
    /// fading by half every `FADE`. Standing and nickname are both read from it.
    #[serde(default)]
    pub recent: BTreeMap<Mark, i32>,
    /// The minute `recent` was last faded to.
    #[serde(default)]
    pub touched: Minute,
    /// When each thing last added to `recent` (at most once per `ECHO`).
    #[serde(default)]
    pub stirred: BTreeMap<String, Minute>,
    /// How many moments of each mark, ever.
    #[serde(default)]
    pub tally: BTreeMap<Mark, u32>,
    /// Things that have happened here at least once, and when last.
    #[serde(default)]
    pub seen: BTreeMap<String, Minute>,
    /// The latest moments here, oldest first.
    #[serde(default)]
    pub moments: VecDeque<Moment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nickname: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named_at: Option<Minute>,
}
impl PlaceMemory {
    /// The standing as felt now, in `-SPAN..=SPAN`: the balance of recent good
    /// against recent bad, damped where little has happened. Because it is a
    /// balance and not a running sum, a busy place does not drift to the top:
    /// only one where the good plainly outweighs the trouble does.
    pub fn standing(&self, now: Minute) -> i32 {
        let steps = now.saturating_sub(self.touched) / STEP;
        let (mut good, mut grave, mut humdrum) = (0i64, 0i64, 0i64);
        for (m, n) in &self.recent {
            let pull = m.sway() as i64 * faded(*n, steps) as i64;
            if pull > 0 {
                good += pull;
            } else if m.humdrum() {
                humdrum -= pull;
            } else {
                grave -= pull;
            }
        }
        let bad = grave + humdrum.min(ROUTINE_CAP);
        (SPAN as i64 * (good - bad) / (good + bad + CALM)) as i32
    }
    /// Bring `recent` up to `now`; true if anything faded.
    fn fade(&mut self, now: Minute) -> bool {
        let steps = now.saturating_sub(self.touched) / STEP;
        if steps == 0 {
            return false;
        }
        self.touched += steps * STEP;
        if self.recent.is_empty() {
            return false;
        }
        for n in self.recent.values_mut() {
            *n = faded(*n, steps);
        }
        self.recent.retain(|_, n| *n > 0);
        true
    }
    /// The place's current character: each nickname it could carry and how
    /// strongly its recent marks speak for it, strongest first (ties to the
    /// earlier-declared mark). Everyday trouble counts a fifth.
    pub fn character(&self) -> Vec<(&'static str, i32)> {
        let mut v: Vec<(&'static str, i32)> = Vec::new();
        for (m, n) in &self.recent {
            let n = if m.humdrum() { *n / 5 } else { *n };
            if *m == Mark::First || n == 0 {
                continue;
            }
            match v.iter_mut().find(|(e, _)| *e == m.epithet()) {
                Some(t) => t.1 += n,
                None => v.push((m.epithet(), n)),
            }
        }
        v.sort_by_key(|t| std::cmp::Reverse(t.1));
        v
    }
    /// The kind of thing that has lately happened most here, as a plain word
    /// (not a nickname) with its recent strength. Counted as in `character`.
    pub fn lately(&self) -> Option<(&'static str, i32)> {
        let mut v: Vec<(&'static str, i32)> = Vec::new();
        for (m, n) in &self.recent {
            let n = if m.humdrum() { *n / 5 } else { *n };
            if *m == Mark::First || n == 0 {
                continue;
            }
            match v.iter_mut().find(|(w, _)| *w == m.plain()) {
                Some(t) => t.1 += n,
                None => v.push((m.plain(), n)),
            }
        }
        v.into_iter().max_by_key(|t| t.1)
    }
    /// What the place is known for: its commonest mark, ties to the earlier-declared.
    pub fn known_for(&self) -> Option<Mark> {
        self.tally
            .iter()
            .filter(|(m, _)| **m != Mark::First)
            .max_by_key(|&(m, n)| (*n, std::cmp::Reverse(*m)))
            .map(|(m, _)| *m)
    }
    /// One word for how the island speaks of the place.
    pub fn reputation(&self, now: Minute) -> &'static str {
        match self.standing(now) {
            i32::MIN..=-14 => "ill-starred",
            -13..=-6 => "uneasy",
            -5..=5 => "ordinary",
            6..=13 => "well-liked",
            _ => "beloved",
        }
    }
}

/// A place gaining, changing or losing its nickname.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Naming {
    pub time: Minute,
    pub room: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<String>,
}

/// Days of summaries the ledger keeps: one island year of four seasons.
pub const DAYS_KEEP: usize = 4 * (SEASON / 1440) as usize;
/// The busiest residents and places a closed day keeps.
const DAY_TOP: usize = 3;

/// The most cause chains one day keeps, and how many steps each keeps before
/// and after its moment.
pub const DAY_CHAINS: usize = 16;
pub const CHAIN_BEFORE: usize = 4;
pub const CHAIN_AFTER: usize = 3;

/// One event in a kept cause chain, worded when it was still in the ring so
/// the chain reads after the event itself has gone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub event: u64,
    pub time: Minute,
    pub actor: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peer: Option<Id>,
    pub room: Id,
    /// How the event after it in the chain names it as a cause.
    #[serde(default)]
    pub why: Why,
    /// The event's own first clause, or its system and kind in words.
    pub said: String,
}
impl Step {
    fn of(e: &Event, why: Why) -> Self {
        let said = e.detail.split('|').next().unwrap_or("").trim();
        Self {
            event: e.id,
            time: e.time,
            actor: e.actor,
            peer: e.peer,
            room: e.room,
            why,
            said: if said.is_empty() {
                format!("{} {}", e.system, e.kind).replace(['-', '_', '/'], " ")
            } else {
                said.to_string()
            },
        }
    }
}

/// What led to one remembered moment and what came straight of it, captured
/// while those events were still in the ring.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chain {
    /// The moment's own event.
    pub event: u64,
    pub mark: Mark,
    /// Its causes, oldest first, ending with the direct cause.
    pub before: Vec<Step>,
    /// Whether the record held earlier causes than `before` shows.
    #[serde(default)]
    pub earlier: bool,
    /// Events that named it as a cause, oldest first.
    #[serde(default)]
    pub after: Vec<Step>,
}
impl Chain {
    /// Which chain a full day gives up first: a first-time moment before
    /// anything else, then the shortest.
    fn rank(&self) -> (bool, usize) {
        (self.mark != Mark::First, self.before.len())
    }
}

/// One island day, counted from every logged event as it is noted, so the
/// summary survives after the events themselves leave the bounded log.
/// Nothing here is estimated: each figure is a count of recorded events.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DayRecord {
    pub day: u64,
    /// The minutes of the first and last event counted this day.
    pub first: Minute,
    pub last: Minute,
    /// Whether the ledger saw this day from its start. False for the day a
    /// ledger began on (an older save resumed part way through).
    #[serde(default)]
    pub whole: bool,
    pub events: u32,
    /// Events that ended refused, hindered or failed.
    #[serde(default)]
    pub setbacks: u32,
    /// Completed activities, by `Act` name.
    #[serde(default)]
    pub acts: BTreeMap<String, u32>,
    /// Kilograms harvested.
    #[serde(default)]
    pub kg: u32,
    /// Moments the chronicle recorded this day, by mark.
    #[serde(default)]
    pub marks: BTreeMap<Mark, u32>,
    /// Events per resident, as actor; trimmed to the busiest few once the day ends.
    #[serde(default)]
    pub people: BTreeMap<Id, u32>,
    /// Moments per place; trimmed to the busiest few once the day ends.
    #[serde(default)]
    pub places: BTreeMap<Id, u32>,
    /// The day has ended and been trimmed.
    #[serde(default)]
    pub closed: bool,
    /// The day's notable cause chains, in time order, at most [`DAY_CHAINS`].
    /// Not folded into weeks or seasons: each belongs to its moment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chains: Vec<Chain>,
}
impl DayRecord {
    pub fn moments(&self) -> u32 {
        self.marks.values().sum()
    }
    /// The kept cause chain of a moment on this day.
    pub fn chain(&self, event: u64) -> Option<&Chain> {
        self.chains.iter().find(|c| c.event == event)
    }
    /// Keep a chain, giving up the day's least telling one when full.
    fn keep_chain(&mut self, c: Chain) {
        if self.chains.len() >= DAY_CHAINS {
            let Some((i, worst)) = self.chains.iter().enumerate().min_by_key(|(_, c)| c.rank())
            else {
                return;
            };
            if worst.rank() >= c.rank() {
                return;
            }
            self.chains.remove(i);
        }
        self.chains.push(c);
    }
    /// Add another day's counts to this one (for a week or season).
    pub fn fold(&mut self, o: &DayRecord) {
        self.events += o.events;
        self.setbacks += o.setbacks;
        self.kg += o.kg;
        for (k, n) in &o.acts {
            *self.acts.entry(k.clone()).or_default() += n;
        }
        for (k, n) in &o.marks {
            *self.marks.entry(*k).or_default() += n;
        }
        for (k, n) in &o.people {
            *self.people.entry(*k).or_default() += n;
        }
        for (k, n) in &o.places {
            *self.places.entry(*k).or_default() += n;
        }
    }
    /// The `n` largest entries of a count map, largest first, ties to the lower id.
    pub fn top(map: &BTreeMap<Id, u32>, n: usize) -> Vec<(Id, u32)> {
        let mut v: Vec<(Id, u32)> = map.iter().map(|(k, c)| (*k, *c)).collect();
        v.sort_by_key(|&(k, c)| (std::cmp::Reverse(c), k));
        v.truncate(n);
        v
    }
    fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.people = Self::top(&self.people, DAY_TOP).into_iter().collect();
        self.places = Self::top(&self.places, DAY_TOP).into_iter().collect();
    }
}

/// The island's memory: the chronicle, and what each place, person and object has seen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct History {
    /// Every notable moment, oldest first, capped.
    #[serde(default)]
    pub chronicle: VecDeque<Moment>,
    #[serde(default)]
    pub places: BTreeMap<Id, PlaceMemory>,
    /// The latest moments each resident was part of (as actor or peer).
    #[serde(default)]
    pub people: BTreeMap<Id, VecDeque<Moment>>,
    /// Moments that befell made things, by thing serial.
    #[serde(default)]
    pub objects: BTreeMap<u32, VecDeque<Moment>>,
    /// How each resident personally feels about each place, from what befell
    /// them there. Does not fade: a person remembers their own quarrel.
    #[serde(default)]
    pub felt: BTreeMap<Id, BTreeMap<Id, i32>>,
    /// What each pair of residents has been through together, by mark.
    #[serde(default)]
    pub pairs: BTreeMap<Id, BTreeMap<Id, BTreeMap<Mark, u32>>>,
    /// The name each finished season earned, by season number.
    #[serde(default)]
    pub eras: BTreeMap<u64, String>,
    /// The latest nicknames given, changed and dropped, oldest first.
    #[serde(default)]
    pub namings: VecDeque<Naming>,
    /// Moments ever recorded, including those the cap has dropped.
    #[serde(default)]
    pub total: u64,
    /// Daily summaries, oldest first, the latest [`DAYS_KEEP`] days.
    #[serde(default)]
    pub days: VecDeque<DayRecord>,
}

fn keep(q: &mut VecDeque<Moment>, m: Moment) {
    q.push_back(m);
    if q.len() > KEEP {
        q.pop_front();
    }
}

impl Event {
    /// The individual thing whose history this event changes. Routine handling
    /// stays in the event log so it cannot crowd out an object's turning points.
    pub fn remembered_object(&self) -> Option<u32> {
        match &self.payload {
            Payload::Postcard { thing, .. }
            | Payload::Workshop { thing, .. }
            | Payload::SledgeRefit { thing, .. }
            | Payload::ToolCheckout { thing, .. }
            | Payload::Voyage { thing, .. }
            | Payload::Fault { thing, .. }
            | Payload::Mend { thing, .. }
            | Payload::RepairAsk { thing, .. } => Some(*thing),
            Payload::BoatAssist { boat, .. } | Payload::HarborAccount { boat, .. } => Some(*boat),
            Payload::LostFound { thing, moment, .. }
                if matches!(
                    moment,
                    crate::FindMoment::SetDown
                        | crate::FindMoment::LeftBehind
                        | crate::FindMoment::Shelved
                        | crate::FindMoment::Returned
                        | crate::FindMoment::Collected
                        | crate::FindMoment::Recovered
                ) =>
            {
                Some(*thing)
            }
            Payload::Object { thing, act, .. }
                if !matches!(act, ObjectAct::Took | ObjectAct::Put | ObjectAct::Set) =>
            {
                Some(*thing)
            }
            _ => None,
        }
    }
}

impl History {
    pub fn is_empty(&self) -> bool {
        self.total == 0
    }
    /// Weigh one freshly logged event and remember it if it matters.
    pub fn note(&mut self, e: &Event) {
        let what = format!("{}/{}", e.system, e.kind);
        self.close_seasons(e.time);
        self.count_day(e);
        if let Some(serial) = e.remembered_object() {
            let mark = Mark::of(e);
            if mark.is_some()
                || !matches!(
                    e.payload,
                    Payload::Postcard { .. } | Payload::Workshop { .. }
                )
                || !self.objects.contains_key(&serial)
            {
                self.note_object(
                    serial,
                    Moment {
                        time: e.time,
                        event: e.id,
                        mark: mark.unwrap_or(Mark::First),
                        room: e.room,
                        actor: e.actor,
                        peer: e.peer,
                        what: what.clone(),
                        detail: e.detail.clone(),
                    },
                );
            }
        }
        let place = self.places.entry(e.room).or_default();
        // Anything at all happening here is the island passing through: what the
        // place was lately known for has faded a little further.
        let mut moved = place.fade(e.time);
        let mark = match Mark::of(e) {
            Some(m) => Some(m),
            // An unremarkable thing is still a moment the first time a place sees it.
            None if !place.seen.contains_key(&what)
                && matches!(
                    e.system.as_str(),
                    "chore" | "community" | "errand" | "vessel" | "road" | "repair" | "social"
                ) =>
            {
                Some(Mark::First)
            }
            None => None,
        };
        // Each kind of thing colours the place once a day, however often it
        // happens: standing follows what goes on here, not how busy it is.
        let quiet = !place.stirred.get(&what).is_some_and(|&t| e.time < t + ECHO);
        if let Some(mark) = mark.filter(|m| quiet && m.sway() != 0) {
            *place.recent.entry(mark).or_default() += FRESH;
            place.stirred.insert(what.clone(), e.time);
            moved = true;
        }
        if moved {
            self.rename(e.room, e.time);
        }
        let Some(mark) = mark else { return };
        let Some(place) = self.places.get_mut(&e.room) else {
            return;
        };
        // The same thing again within a day is not a new moment.
        let echo = place.seen.get(&what).is_some_and(|&t| e.time < t + ECHO);
        place.seen.insert(what.clone(), e.time);
        if echo {
            return;
        }
        *place.tally.entry(mark).or_default() += 1;
        let m = Moment {
            time: e.time,
            event: e.id,
            mark,
            room: e.room,
            actor: e.actor,
            peer: e.peer,
            what,
            detail: e.detail.clone(),
        };
        keep(&mut place.moments, m.clone());
        keep(self.people.entry(e.actor).or_default(), m.clone());
        let feel = |felt: &mut BTreeMap<Id, BTreeMap<Id, i32>>, who: Id| {
            let f = felt.entry(who).or_default().entry(e.room).or_default();
            let was = *f;
            let mut now = was + mark.weight();
            if mark.routine() && now < was {
                now = now.max(was.min(ROUTINE_FLOOR));
            }
            *f = now.clamp(-40, 40);
        };
        feel(&mut self.felt, e.actor);
        if let Some(p) = e.peer {
            keep(self.people.entry(p).or_default(), m.clone());
            feel(&mut self.felt, p);
            *self
                .pairs
                .entry(e.actor.min(p))
                .or_default()
                .entry(e.actor.max(p))
                .or_default()
                .entry(mark)
                .or_default() += 1;
        }
        self.total += 1;
        if let Some(day) = self.days.back_mut() {
            *day.marks.entry(mark).or_default() += 1;
            *day.places.entry(e.room).or_default() += 1;
        }
        self.chronicle.push_back(m);
        if self.chronicle.len() > CHRONICLE_CAP {
            self.chronicle.pop_front();
        }
    }
    /// Count one event into its day's summary, opening (and closing) days as
    /// the clock passes them. Quiet days with no events still get a record.
    fn count_day(&mut self, e: &Event) {
        let day = e.time / 1440;
        match self.days.back().map(|d| d.day) {
            None => {
                // A ledger that starts with the island sees its first day whole;
                // one that starts on a resumed older save does not.
                let whole = self.total == 0 && self.chronicle.is_empty();
                self.days.push_back(DayRecord {
                    day,
                    first: e.time,
                    last: e.time,
                    whole,
                    ..Default::default()
                });
            }
            Some(last) if last < day => {
                if let Some(d) = self.days.back_mut() {
                    d.close();
                }
                // Skip straight past days older than the ledger would keep.
                let from = (last + 1).max(day.saturating_sub(DAYS_KEEP as u64 - 1));
                for quiet in from..day {
                    self.days.push_back(DayRecord {
                        day: quiet,
                        first: quiet * 1440,
                        last: quiet * 1440,
                        whole: true,
                        closed: true,
                        ..Default::default()
                    });
                }
                self.days.push_back(DayRecord {
                    day,
                    first: e.time,
                    last: e.time,
                    whole: true,
                    ..Default::default()
                });
                while self.days.len() > DAYS_KEEP {
                    self.days.pop_front();
                }
            }
            _ => {}
        }
        let Some(d) = self.days.back_mut().filter(|d| d.day == day) else {
            return;
        };
        d.last = d.last.max(e.time);
        d.events += 1;
        if e.outcome != Outcome::Fine {
            d.setbacks += 1;
        }
        *d.people.entry(e.actor).or_default() += 1;
        match (e.system.as_str(), e.kind.as_str(), &e.payload) {
            ("activity", "complete", Payload::Activity { act, .. }) => {
                *d.acts.entry(format!("{act:?}")).or_default() += 1
            }
            ("resources", "harvest", Payload::Harvest { kg, .. }) => d.kg += *kg as u32,
            _ => {}
        }
    }
    /// The day ledger's record of one island day, if it is still kept.
    pub fn day(&self, day: u64) -> Option<&DayRecord> {
        let first = self.days.front()?.day;
        self.days
            .get(day.checked_sub(first)? as usize)
            .filter(|d| d.day == day)
    }
    fn day_mut(&mut self, day: u64) -> Option<&mut DayRecord> {
        let first = self.days.front()?.day;
        self.days
            .get_mut(day.checked_sub(first)? as usize)
            .filter(|d| d.day == day)
    }
    /// The kept cause chain of a moment, from its day's record.
    pub fn chain_of(&self, event: u64, time: Minute) -> Option<&Chain> {
        self.day(time / 1440)?.chain(event)
    }
    /// Hold a place's nickname up against its current character. A name stands
    /// while its own trait is still alive here and is not outweighed two to one
    /// by another; otherwise the place takes the name of its strongest
    /// well-established trait that no other place carries, or goes unnamed.
    fn rename(&mut self, room: Id, now: Minute) {
        let Some(place) = self.places.get(&room) else {
            return;
        };
        let traits = place.character();
        let held = place.nickname.as_deref();
        let top = traits.first().map_or(0, |t| t.1);
        if let Some(name) = held {
            let own = traits.iter().find(|(e, _)| *e == name).map_or(0, |t| t.1);
            let tenured = place.named_at.is_some_and(|t| now < t + NAME_TENURE);
            if own >= KEEP_NAME && (own * 2 >= top || tenured) {
                return;
            }
        }
        // A place is never renamed twice in one day.
        if self
            .namings
            .iter()
            .rev()
            .take_while(|n| now < n.time + ECHO)
            .any(|n| n.room == room)
        {
            return;
        }
        let next = traits
            .iter()
            .filter(|(_, n)| *n >= EARN_NAME)
            .map(|(e, _)| *e)
            .find(|e| {
                held == Some(*e)
                    || !self
                        .places
                        .values()
                        .any(|p| p.nickname.as_deref() == Some(*e))
            })
            .map(str::to_string);
        if next.as_deref() == held {
            return;
        }
        let was = held.map(str::to_string);
        let Some(place) = self.places.get_mut(&room) else {
            return;
        };
        place.named_at = next.as_ref().map(|_| now);
        place.nickname = next.clone();
        self.namings.push_back(Naming {
            time: now,
            room,
            was,
            now: next,
        });
        if self.namings.len() > NAMINGS_CAP {
            self.namings.pop_front();
        }
    }
    /// Name every season that has ended before `now` and is not yet named.
    fn close_seasons(&mut self, now: Minute) {
        let current = now / SEASON;
        let Some(first) = self.chronicle.front().map(|m| m.season()) else {
            return;
        };
        for season in first..current {
            if self.eras.contains_key(&season) {
                continue;
            }
            let mut tally: BTreeMap<Mark, u32> = BTreeMap::new();
            for m in self.season(season) {
                if m.mark != Mark::First {
                    *tally.entry(m.mark).or_default() += 1;
                }
            }
            let name = match tally
                .iter()
                .max_by_key(|&(m, n)| (*n, std::cmp::Reverse(*m)))
            {
                Some((m, _)) => m.era(),
                None => "the Quiet Season",
            };
            self.eras.insert(season, name.to_string());
        }
    }
    /// How one resident feels about one place, from their own moments there.
    pub fn feeling(&self, who: Id, room: Id) -> i32 {
        self.felt
            .get(&who)
            .and_then(|f| f.get(&room))
            .copied()
            .unwrap_or(0)
    }
    /// What two residents have been through together.
    pub fn between(&self, a: Id, b: Id) -> Option<&BTreeMap<Mark, u32>> {
        self.pairs.get(&a.min(b)).and_then(|m| m.get(&a.max(b)))
    }
    pub fn of_object(&self, serial: u32) -> impl Iterator<Item = &Moment> {
        self.objects.get(&serial).into_iter().flatten()
    }
    pub fn era(&self, season: u64) -> Option<&str> {
        self.eras.get(&season).map(String::as_str)
    }
    /// Remember a moment against a made thing (its first mending, the day it broke).
    pub fn note_object(&mut self, serial: u32, m: Moment) {
        keep(self.objects.entry(serial).or_default(), m);
    }
    pub fn place(&self, room: Id) -> Option<&PlaceMemory> {
        self.places.get(&room)
    }
    pub fn standing(&self, room: Id, now: Minute) -> i32 {
        self.places.get(&room).map_or(0, |p| p.standing(now))
    }
    pub fn nickname(&self, room: Id) -> Option<&str> {
        self.places.get(&room).and_then(|p| p.nickname.as_deref())
    }
    pub fn of_person(&self, who: Id) -> impl Iterator<Item = &Moment> {
        self.people.get(&who).into_iter().flatten()
    }
    /// The chronicle's moments in one island week, oldest first.
    pub fn week(&self, week: u64) -> impl Iterator<Item = &Moment> {
        self.chronicle.iter().filter(move |m| m.week() == week)
    }
    pub fn season(&self, season: u64) -> impl Iterator<Item = &Moment> {
        self.chronicle.iter().filter(move |m| m.season() == season)
    }
    /// Choose a week's moments by weight, rarity and variety. With at least
    /// two slots, reserve one for trouble if any occurred. Return all chosen
    /// moments, including trouble, in time order, breaking ties by event ID.
    pub fn notable(&self, week: u64, n: usize) -> Vec<&Moment> {
        let all: Vec<&Moment> = self.week(week).collect();
        let mut count: BTreeMap<Mark, usize> = BTreeMap::new();
        for m in &all {
            *count.entry(m.mark).or_default() += 1;
        }
        // Good moments and rare ones outrank the week's routine trouble.
        let score = |m: &Moment| {
            let w = m.weight();
            let rare = match count[&m.mark] {
                1 => 3,
                2..=3 => 1,
                _ => 0,
            };
            w.abs() + if w > 0 { 1 } else { 0 } + rare
        };
        let mut v = all;
        v.sort_by_key(|m| (std::cmp::Reverse(score(m)), m.time, m.event));
        // The week's one trouble moment: a quarrel if there was one, else its heaviest.
        let trouble = v
            .iter()
            .find(|m| m.mark == Mark::Quarrel)
            .or_else(|| v.iter().find(|m| m.mark.trouble()))
            .copied();
        v.retain(|m| !m.mark.trouble());
        // Reserve room for trouble whenever there is more than one slot.
        let room = if trouble.is_some() && n > 1 { n - 1 } else { n };
        // One of a kind first; only widen when the week has nothing else to say.
        let mut out: Vec<&Moment> = Vec::new();
        let mut cap = 1;
        while out.len() < room.min(v.len()) && cap <= v.len() {
            let mut used: BTreeMap<Mark, usize> = BTreeMap::new();
            out.clear();
            for m in &v {
                let u = used.entry(m.mark).or_default();
                if *u < cap && out.len() < room {
                    *u += 1;
                    out.push(m);
                }
            }
            cap += 1;
        }
        if let Some(t) = trouble.filter(|_| out.len() < n) {
            out.push(t);
        }
        out.sort_by_key(|m| (m.time, m.event));
        out
    }
    /// Places with a name or a strong standing, strongest feeling first.
    pub fn storied_places(&self, now: Minute) -> Vec<(Id, &PlaceMemory)> {
        let mut v: Vec<_> = self
            .places
            .iter()
            .filter(|(_, p)| p.nickname.is_some() || p.standing(now).abs() >= 4)
            .map(|(r, p)| (*r, p))
            .collect();
        v.sort_by_key(|(r, p)| (std::cmp::Reverse(p.standing(now).abs()), *r));
        v
    }
}

impl Sim {
    /// Settle a freshly logged event into the day ledger's cause chains while
    /// its causes are still in the ring: if it named a kept moment as a cause
    /// it becomes part of that moment's aftermath, and if it became a moment
    /// itself its chain of causes is worded and kept with its day.
    pub(crate) fn remember_chain(&mut self, id: u64) {
        let Some(e) = self.s.event(id) else { return };
        let moment = self
            .s
            .history
            .chronicle
            .back()
            .filter(|m| m.event == id)
            .map(|m| m.mark);
        // Aftermath: what the moment's own actor did next is routine unless
        // the writer said why, or it was itself worth remembering.
        let mut after = Vec::new();
        for c in e.causes() {
            let Some(p) = self.s.event(c.event) else {
                continue;
            };
            if c.why.typed() || p.actor != e.actor || moment.is_some() {
                after.push((p.time / 1440, p.id, Step::of(e, c.why)));
            }
        }
        for (day, parent, step) in after {
            if let Some(ch) = self
                .s
                .history
                .day_mut(day)
                .and_then(|d| d.chains.iter_mut().find(|c| c.event == parent))
                .filter(|ch| ch.after.len() < CHAIN_AFTER)
            {
                ch.after.push(step);
            }
        }
        let Some(mark) = moment else { return };
        let (ids, lost) = Lookup::chain(&*self, id);
        if ids.len() < 2 {
            return;
        }
        // `ids` runs from the earliest kept cause to this event.
        let skip = (ids.len() - 1).saturating_sub(CHAIN_BEFORE);
        let mut before = Vec::new();
        for w in ids.windows(2).skip(skip) {
            let (Some(cause), Some(next)) = (self.s.event(w[0]), self.s.event(w[1])) else {
                continue;
            };
            before.push(Step::of(cause, next.cause(w[0]).why));
        }
        let chain = Chain {
            event: id,
            mark,
            before,
            earlier: lost || skip > 0,
            after: vec![],
        };
        let day = self.s.clock.now / 1440;
        if let Some(d) = self.s.history.day_mut(day) {
            d.keep_chain(chain);
        }
    }
    /// A place as the island now speaks of it: its nickname if it has earned one.
    pub fn storied_name(&self, room: Id) -> String {
        let plain = self
            .s
            .data
            .rooms
            .get(room)
            .map_or("somewhere", |r| r.name.as_str());
        match self.s.history.nickname(room) {
            Some(n) => format!("{plain} (\"{n}\")"),
            None => plain.to_string(),
        }
    }
    /// One moment as a plain sentence, without its time: "Eva Holt and Ari
    /// Sand became friends at the Harbor Inn".
    pub fn sentence(&self, m: &Moment) -> String {
        let who = |i: Id| {
            self.s
                .data
                .people
                .get(i)
                .map_or("someone", |p| p.name.as_str())
                .to_string()
        };
        let b = m.peer.map_or("a neighbour".to_string(), who);
        let line = m
            .mark
            .phrase()
            .replace("{a}", &who(m.actor))
            .replace("{b}", &b)
            .replace("{at}", &self.storied_name(m.room));
        let mut c = line.chars();
        c.next()
            .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
    }
    /// One moment in the chronicle's own words.
    pub fn tell(&self, m: &Moment) -> String {
        let who = |i: Id| {
            self.s
                .data
                .people
                .get(i)
                .map_or("someone", |p| p.name.as_str())
                .to_string()
        };
        let b = m.peer.map_or("a neighbour".to_string(), who);
        let line = m
            .mark
            .phrase()
            .replace("{a}", &who(m.actor))
            .replace("{b}", &b)
            .replace("{at}", &self.storied_name(m.room));
        format!(
            "day {} {:02}:{:02} — {line} [{}]",
            m.time / 1440,
            m.time % 1440 / 60,
            m.time % 60,
            m.what
        )
    }
    /// The island chronicle: each week's most notable moments, the seasons'
    /// names, and the places that have earned a name or a standing.
    pub fn island_chronicle(&self, per_week: usize) -> String {
        use std::fmt::Write;
        let h = &self.s.history;
        let now = self.s.clock.now;
        let mut out = String::new();
        let _ = writeln!(
            out,
            "island chronicle: {} moments remembered, {} places storied",
            h.total,
            h.storied_places(now).len()
        );
        let (Some(first), Some(last)) = (h.chronicle.front(), h.chronicle.back()) else {
            return out;
        };
        let mut season = u64::MAX;
        for week in first.week()..=last.week() {
            let s = week * WEEK / SEASON;
            if s != season {
                season = s;
                let _ = writeln!(
                    out,
                    "season {} — {}",
                    s + 1,
                    h.era(s).unwrap_or("the season still unfolding")
                );
            }
            let notable = h.notable(week, per_week);
            if notable.is_empty() {
                continue;
            }
            let _ = writeln!(out, "  week {}:", week + 1);
            for m in notable {
                let _ = writeln!(out, "    {}", self.tell(m));
            }
        }
        for (room, p) in h.storied_places(now) {
            let known = p.known_for().map_or(String::new(), |k| {
                format!(", known for {k:?} x{}", p.tally[&k])
            });
            let lately = p
                .lately()
                .map_or(String::new(), |(w, n)| format!(", lately {w} ({n})"));
            let _ = writeln!(
                out,
                "  place: {} — {} (standing {}){known}{lately}",
                self.storied_name(room),
                p.reputation(now),
                p.standing(now)
            );
        }
        let plain = |room: Id| {
            self.s
                .data
                .rooms
                .get(room)
                .map_or("somewhere", |r| r.name.as_str())
        };
        for n in &h.namings {
            let said = match (&n.was, &n.now) {
                (None, Some(new)) => format!("came to be called \"{new}\""),
                (Some(old), Some(new)) => format!("stopped being \"{old}\" and became \"{new}\""),
                (Some(old), None) => format!("is no longer called \"{old}\""),
                (None, None) => continue,
            };
            let _ = writeln!(
                out,
                "  name: day {} — {} {said}",
                n.time / 1440,
                plain(n.room)
            );
        }
        out
    }
    /// The island's memory, for stories, the narrative layer and viewers.
    pub fn history(&self) -> &History {
        &self.s.history
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: Minute = 1440;

    fn ev(id: u64, time: Minute, room: Id, system: &str, kind: &str) -> Event {
        Event {
            payload: Payload::Wage { amount: 0 },
            id,
            time,
            actor: 0,
            room,
            peer: Some(1),
            kind: kind.into(),
            detail: String::new(),
            parents: vec![],
            links: Vec::new(),
            system: system.into(),
            outcome: Outcome::of(system, kind),
        }
    }

    /// Log the same things at one place at 10:00 on each of `days`.
    fn daily(
        h: &mut History,
        id: &mut u64,
        room: Id,
        days: std::ops::Range<u64>,
        things: &[(&str, &str)],
    ) {
        for d in days {
            for (system, kind) in things {
                *id += 1;
                h.note(&ev(*id, d * DAY + 600, room, system, kind));
            }
        }
    }

    #[test]
    fn island_chronicle_day_ledger_counts_every_event_and_stays_bounded() {
        let mut h = History::default();
        let mut id = 0;
        let mut log = |h: &mut History, t: Minute, actor: Id, system: &str, kind: &str| {
            id += 1;
            let mut e = ev(id, t, 7, system, kind);
            e.actor = actor;
            h.note(&e);
        };
        for actor in 0..6 {
            for _ in 0..=actor {
                log(&mut h, 600, actor, "work", "shift");
            }
        }
        log(&mut h, 700, 1, "social", "friends");
        log(&mut h, DAY + 60, 2, "social", "quarrel");
        // Day 2 passes with nothing logged; day 3 has one event.
        log(&mut h, 3 * DAY + 5, 0, "work", "shift");
        let days: Vec<u64> = h.days.iter().map(|d| d.day).collect();
        assert_eq!(days, [0, 1, 2, 3]);
        let d0 = h.day(0).unwrap();
        assert!(d0.whole && d0.closed);
        assert_eq!(d0.events, 22);
        assert_eq!(d0.marks.get(&Mark::Friendship), Some(&1));
        // Closed days keep only the busiest few, busiest first.
        assert_eq!(DayRecord::top(&d0.people, 9), [(5, 6), (4, 5), (3, 4)]);
        assert_eq!(h.day(1).unwrap().moments(), 1);
        assert_eq!(h.day(2).unwrap().events, 0);
        assert!(!h.day(3).unwrap().closed, "today is still open");
        // A long run keeps only the latest year of days.
        log(&mut h, 500 * DAY, 0, "work", "shift");
        assert_eq!(h.days.len(), DAYS_KEEP);
        assert_eq!(h.days.back().unwrap().day, 500);
        assert_eq!(h.days.front().unwrap().day, 500 + 1 - DAYS_KEEP as u64);
        assert!(h.day(3).is_none());
    }

    #[test]
    fn a_moments_causes_stay_readable_after_its_events_leave_the_ring() {
        let mut sim = Sim::new(42, VILLAGE);
        while sim.s.stats.events < causes::RING as u64 * 2 {
            sim.advance(sim.s.clock.now + 360);
        }
        let oldest = sim.s.events.front().unwrap().id;
        let h = sim.history();
        let gone: Vec<&Chain> = h
            .days
            .iter()
            .flat_map(|d| &d.chains)
            .filter(|c| c.event < oldest)
            .collect();
        assert!(!gone.is_empty(), "some chain outlived its events");
        for d in &h.days {
            assert!(d.chains.len() <= DAY_CHAINS);
            for c in &d.chains {
                assert!(!c.before.is_empty() && c.before.len() <= CHAIN_BEFORE);
                assert!(c.after.len() <= CHAIN_AFTER);
                assert!(c.before.windows(2).all(|w| w[0].event < w[1].event));
                assert!(
                    c.before
                        .iter()
                        .all(|s| s.event < c.event && !s.said.is_empty())
                );
                assert!(c.after.iter().all(|s| s.event > c.event));
            }
        }
        // The kept chain is found from the moment alone, its causes in words.
        let c = gone[0];
        let m = h.chronicle.iter().find(|m| m.event == c.event);
        if let Some(m) = m {
            assert_eq!(h.chain_of(m.event, m.time), Some(c));
        }
        assert!(sim.s.event(c.before.last().unwrap().event).is_none());
    }

    #[test]
    fn standings_span_the_range_by_what_happened_at_a_place() {
        let (mut h, mut id) = (History::default(), 0);
        // Room 1: feuds and quarrels three days running.
        daily(
            &mut h,
            &mut id,
            1,
            0..3,
            &[("social", "quarrel"), ("social", "feud")],
        );
        // Room 2: ten days of things breaking and work coming to nothing.
        daily(
            &mut h,
            &mut id,
            2,
            0..10,
            &[("chore", "broken"), ("activity", "failed")],
        );
        // Room 3: a little kindness now and then.
        daily(
            &mut h,
            &mut id,
            3,
            9..10,
            &[("social", "accepted"), ("social", "tale")],
        );
        // Room 4: a feast evening where friends were made and gifts given.
        daily(
            &mut h,
            &mut id,
            4,
            9..10,
            &[
                ("community", "festival"),
                ("social", "friends"),
                ("social", "gift"),
            ],
        );
        // Room 5: somewhere people only pass through.
        daily(&mut h, &mut id, 5, 9..10, &[("work", "shift")]);
        let word = |room: Id, day: u64| h.place(room).unwrap().reputation(day * DAY + 600);
        assert_eq!(
            word(1, 2),
            "ill-starred",
            "standing {}",
            h.standing(1, 2 * DAY + 600)
        );
        assert_eq!(
            word(2, 9),
            "uneasy",
            "routine trouble alone never curses a place: {}",
            h.standing(2, 9 * DAY + 600)
        );
        assert_eq!(
            word(3, 9),
            "well-liked",
            "standing {}",
            h.standing(3, 9 * DAY + 600)
        );
        assert_eq!(
            word(4, 9),
            "beloved",
            "standing {}",
            h.standing(4, 9 * DAY + 600)
        );
        assert_eq!(word(5, 9), "ordinary");
        // Left alone, every one of them drifts back to ordinary.
        for room in 1..=5 {
            assert_eq!(word(room, 40), "ordinary", "room {room}");
        }
    }

    #[test]
    fn a_nickname_is_replaced_once_recent_marks_stop_matching_it() {
        let (mut h, mut id) = (History::default(), 0);
        daily(
            &mut h,
            &mut id,
            7,
            0..3,
            &[("social", "quarrel"), ("social", "feud")],
        );
        assert_eq!(h.nickname(7), Some("Quarrel Corner"));
        // A week of friendships and gifts, a week later.
        daily(
            &mut h,
            &mut id,
            7,
            10..17,
            &[("social", "friends"), ("social", "gift")],
        );
        assert_eq!(
            h.nickname(7),
            Some("Friends' Meeting"),
            "recent {:?}",
            h.place(7).unwrap().recent
        );
        assert!(h.standing(7, 16 * DAY + 600) >= 6);
        let told: Vec<_> = h
            .namings
            .iter()
            .map(|n| (n.was.as_deref(), n.now.as_deref()))
            .collect();
        assert_eq!(
            told,
            [
                (None, Some("Quarrel Corner")),
                (Some("Quarrel Corner"), None),
                (None, Some("Friends' Meeting"))
            ],
            "the old name fell away before the new one was earned"
        );
        // The lifetime tally still remembers the quarrels; the name no longer does.
        assert_eq!(h.place(7).unwrap().tally[&Mark::Quarrel], 6);
    }

    #[test]
    fn a_nickname_is_dropped_when_nothing_like_it_happens_any_more() {
        let (mut h, mut id) = (History::default(), 0);
        daily(
            &mut h,
            &mut id,
            7,
            0..3,
            &[("social", "quarrel"), ("social", "feud")],
        );
        assert_eq!(h.nickname(7), Some("Quarrel Corner"));
        // Three weeks on, an unremarkable shift is all that happens there.
        daily(&mut h, &mut id, 7, 21..22, &[("work", "shift")]);
        assert_eq!(h.nickname(7), None);
        assert_eq!(h.place(7).unwrap().named_at, None);
        // The name is free for another place to earn.
        daily(
            &mut h,
            &mut id,
            8,
            22..25,
            &[("social", "quarrel"), ("social", "feud")],
        );
        assert_eq!(h.nickname(8), Some("Quarrel Corner"));
    }

    #[test]
    fn a_nickname_holds_for_a_week_while_quarrel_and_tale_days_alternate() {
        let (mut h, mut id) = (History::default(), 0);
        for d in 0..21 {
            if d % 2 == 0 {
                daily(
                    &mut h,
                    &mut id,
                    7,
                    d..d + 1,
                    &[("social", "quarrel"), ("social", "feud")],
                );
            } else {
                daily(&mut h, &mut id, 7, d..d + 1, &[("social", "tale")]);
            }
        }
        let times: Vec<Minute> = h
            .namings
            .iter()
            .filter(|n| n.room == 7)
            .map(|n| n.time)
            .collect();
        assert!(!times.is_empty(), "the place earned a name");
        for w in times.windows(2) {
            assert!(w[1] >= w[0] + DAY, "renamed twice in one day: {times:?}");
            assert!(
                w[1] >= w[0] + NAME_TENURE,
                "renamed within a week: {times:?}"
            );
        }
    }

    #[test]
    fn the_lately_text_is_a_plain_word_and_never_another_places_nickname() {
        let mut sim = Sim::new(42, VILLAGE);
        let mut id = 0;
        daily(
            &mut sim.s.history,
            &mut id,
            0,
            0..3,
            &[("social", "quarrel"), ("social", "feud")],
        );
        assert_eq!(sim.s.history.nickname(0), Some("Quarrel Corner"));
        let out = sim.island_chronicle(3);
        assert!(out.contains("lately quarrels ("), "{out}");
        assert!(!out.contains("lately Quarrel Corner"), "{out}");
        assert_eq!(
            sim.s.history.place(0).unwrap().lately().map(|t| t.0),
            Some("quarrels")
        );
    }

    fn troubles(v: &[&Moment]) -> usize {
        v.iter().filter(|m| m.mark.trouble()).count()
    }

    #[test]
    fn weekly_notables_list_moments_in_time_order() {
        let (mut h, mut id) = (History::default(), 0);
        daily(&mut h, &mut id, 3, 3..4, &[("community", "festival")]);
        daily(&mut h, &mut id, 1, 1..2, &[("social", "gift")]);
        daily(&mut h, &mut id, 2, 2..3, &[("social", "quarrel")]);

        let week = h.notable(0, 3);
        let days: Vec<_> = week.iter().map(|m| m.time / DAY).collect();
        assert_eq!(days, [1, 2, 3]);
    }

    #[test]
    fn weekly_notables_hold_one_trouble_moment_only_in_a_week_that_had_one() {
        let (mut h, mut id) = (History::default(), 0);
        // Week 0: several kinds of trouble among the good.
        daily(
            &mut h,
            &mut id,
            1,
            1..2,
            &[
                ("social", "stranded"),
                ("social", "quarrel"),
                ("chore", "broken"),
                ("activity", "failed"),
                ("social", "friends"),
                ("social", "gift"),
                ("community", "festival"),
                ("social", "tale"),
                ("errand", "find"),
            ],
        );
        // Week 1: only good. Week 2: only trouble.
        daily(
            &mut h,
            &mut id,
            2,
            8..9,
            &[
                ("social", "friends"),
                ("social", "gift"),
                ("social", "tale"),
            ],
        );
        daily(
            &mut h,
            &mut id,
            3,
            15..16,
            &[("chore", "broken"), ("social", "stranded")],
        );
        // Week 0 has five good moments, so up to six slots fill.
        for n in 1..=6 {
            let week = h.notable(0, n);
            assert_eq!(week.len(), n);
            assert_eq!(troubles(&week), usize::from(n > 1), "{n} slots");
            if n > 1 {
                assert!(week.iter().any(|m| m.mark == Mark::Quarrel));
            }
            assert_eq!(troubles(&h.notable(1, n)), 0);
            assert_eq!(
                h.notable(2, n).len(),
                1,
                "a week of nothing but trouble owns up to one"
            );
        }
    }

    #[test]
    fn a_seeded_month_gives_places_different_standings() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.advance(30 * DAY);
        let now = sim.s.clock.now;
        let h = sim.history();
        let mut words: BTreeMap<&str, usize> = BTreeMap::new();
        for p in h.places.values() {
            *words.entry(p.reputation(now)).or_default() += 1;
        }
        if words.len() < 3 {
            let mut extremes: Vec<_> = h
                .places
                .iter()
                .map(|(&room, memory)| (memory.standing(now), room, memory))
                .collect();
            extremes.sort_by_key(|&(standing, room, _)| (standing, room));
            let describe = |&(standing, room, memory): &(i32, Id, &PlaceMemory)| {
                format!(
                    "{} ({standing} from {:?})",
                    sim.s.data.rooms[room].name, memory.recent
                )
            };
            panic!(
                "reputations after 30 days: {words:?}; lowest: {:?}; highest: {:?}",
                extremes.first().map(describe),
                extremes.last().map(describe)
            );
        }
        // No name outlives the character that earned it (as of the last thing that happened there).
        for (room, p) in &h.places {
            if let Some(name) = p.nickname.as_deref() {
                let own = p
                    .character()
                    .iter()
                    .find(|(e, _)| *e == name)
                    .map_or(0, |t| t.1);
                assert!(
                    own >= KEEP_NAME,
                    "room {room} is still \"{name}\" on {:?}",
                    p.recent
                );
            }
        }
        for week in 0..=4 {
            let notable = h.notable(week, 5);
            let had = h.week(week).any(|m| m.mark.trouble());
            assert_eq!(troubles(&notable), usize::from(had), "week {week}");
        }
    }
}
