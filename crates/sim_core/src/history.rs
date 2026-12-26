//! The island's own memory. Every logged event passes through [`History::note`];
//! the ones worth telling become [`Moment`]s kept against the place, the
//! people and the made things involved. Everyday life is logged, not remembered.
//!
//! Everything here is derived from the event's structured fields, never its
//! wording, so it is deterministic and replays identically.
use super::*;

/// The same thing at the same place is one moment until this long has passed.
const ECHO: Minute = 1440;
/// The most moments the chronicle keeps.
pub const CHRONICLE_CAP: usize = 1024;
const KEEP: usize = 16;
/// Days of cause chains the ledger keeps.
pub const DAYS_KEEP: usize = 112;

/// What sort of moment it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Mark {
    /// The first time this ever happened.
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
    Find,
    Tale,
    /// Care given, a visit, something shared.
    Kindness,
}
impl Mark {
    pub fn trouble(self) -> bool {
        matches!(
            self,
            Mark::Quarrel
                | Mark::Stranded
                | Mark::Storm
                | Mark::Breakdown
                | Mark::Mishap
                | Mark::Refusal
        )
    }
    /// The mark an event earns, if it is worth remembering at all.
    pub fn of(e: &Event) -> Option<Mark> {
        let intent = match &e.payload {
            Payload::Exchange { intent, .. } => intent.as_str(),
            _ => "",
        };
        Some(match (e.system.as_str(), e.kind.as_str()) {
            // Everyday life: chores, a failed attempt, a slow market, a rough
            // road, a neighbour looked in on, news passed on, a boat putting out.
            ("chore", _)
            | ("activity", "failed")
            | ("errand", "thin")
            | ("roads", "worn")
            | ("work", "dark")
            | ("wash house", "soak postponed")
            | ("weather", "check_on")
            | ("social", "share")
            | ("vessel", "voyage") => return None,
            // Favors live in the pair's history and stories. Making amends
            // has its own event naming the quarrel. Only a simple apology
            // needs the exchange itself to appear on the day page.
            ("social", "accepted") if intent == "apologize" => Mark::Mended,
            ("social", "accepted") => return None,
            // A repair favor is recorded when promised. Wait for the owner
            // to actually get the tool back before celebrating it.
            ("workshop", "collected") => Mark::Kindness,
            ("social", "declined") => match intent {
                "request help" | "offer help" | "apologize" | "make amends" => Mark::Refusal,
                _ => return None,
            },
            ("social", "quarrel" | "feud") => Mark::Quarrel,
            // The small scenes the Chronicle tells (`stories.rs`).
            ("meetup", "stood up") | ("romance", "declined") => Mark::Refusal,
            ("meetup", "said sorry") => Mark::Mended,
            ("romance", "mutual interest" | "first evening") => Mark::First,
            ("fishing", "landed a big one") => Mark::First,
            ("kitchen", "gave up a bowl" | "praised the pot") => Mark::Kindness,
            ("kitchen", "remarked on the pot") | ("dice cups", "caught bluffing") => Mark::Mishap,
            (_, "shelter" | "mutual_aid") => Mark::Kindness,
            ("inn", _) => Mark::First,
            (crate::trek::SYSTEM, "came home") => Mark::First,
            (crate::trek::SYSTEM, "found") => Mark::Kindness,
            (crate::trek::SYSTEM, "went for help" | "held up" | "alarm raised") => Mark::Stranded,
            (crate::trek::SYSTEM, "fell out") => Mark::Quarrel,
            (crate::trek::SYSTEM, "on the trail") => Mark::Mishap,
            ("social", "mend" | "amends") => Mark::Mended,
            ("social", "friends") => Mark::Friendship,
            ("social", "gift") => Mark::Gift,
            (_, "festival") => Mark::Festival,
            (_, "birthday") => Mark::Birthday,
            ("family", "birth") => Mark::Birth,
            ("family", "ready for floor play" | "first game") => Mark::First,
            ("family", "shared supper") => Mark::Kindness,
            // What a child brought home from school, and a note about lateness.
            (crate::school::SYSTEM, crate::school::SHOWN) => Mark::Kindness,
            (crate::school::SYSTEM, crate::school::NOTE_HOME) => Mark::Mishap,
            (_, "stranded") => Mark::Stranded,
            ("resources", "rough_seas") => Mark::Storm,
            ("vessel", "fault") | ("power", "outage") => Mark::Breakdown,
            ("transport", "line_down" | "works_stood_down") => Mark::Breakdown,
            ("transport", "turned_back" | "care_waiting" | "care_given_up") => Mark::Stranded,
            ("transport", "line_restored") => Mark::Mended,
            ("transport", "pole_delivered" | "care_seen") => Mark::Kindness,
            ("lost", "returned" | "collected") | (_, "find") => Mark::Find,
            (_, "tale") => Mark::Tale,
            ("social", "care") => Mark::Kindness,
            ("welcome", "supper" | "checked in") => Mark::Kindness,
            _ => match e.outcome {
                Outcome::Fine => return None,
                Outcome::Refused => Mark::Refusal,
                Outcome::Hindered => Mark::Storm,
                Outcome::Failed => Mark::Mishap,
            },
        })
    }
    /// A plain plural word for this kind of moment, for search.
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
            Mark::Find => "finds",
            Mark::Tale => "tales",
            Mark::Kindness => "kindnesses",
        }
    }
    /// How a moment of this mark is worded when its event has no sentence of
    /// its own; `{a}`, `{b}` and `{at}` are filled in.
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
            Mark::Find => "{a} found something at {at}",
            Mark::Tale => "{a} told {b} a tale at {at}",
            Mark::Kindness => "{a} did {b} a kindness at {at}",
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
/// What a place has seen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlaceMemory {
    /// When each kind of thing last became a moment here.
    #[serde(default)]
    pub seen: BTreeMap<String, Minute>,
    /// The latest moments here, oldest first.
    #[serde(default)]
    pub moments: VecDeque<Moment>,
}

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
/// One island day's kept cause chains.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DayRecord {
    pub day: u64,
    /// In time order, at most [`DAY_CHAINS`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chains: Vec<Chain>,
}
impl DayRecord {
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
    /// Moments ever recorded, including those the cap has dropped.
    #[serde(default)]
    pub total: u64,
    /// Days that kept a cause chain, oldest first, the latest [`DAYS_KEEP`].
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
    fn remembered_object(&self) -> Option<u32> {
        match &self.payload {
            Payload::Workshop { thing, .. }
            | Payload::ToolCheckout { thing, .. }
            | Payload::Voyage { thing, .. }
            | Payload::Fault { thing, .. }
            | Payload::Mend { thing, .. }
            | Payload::RepairAsk { thing, .. } => Some(*thing),
            Payload::HarborAccount { boat, .. } => Some(*boat),
            Payload::Legend { thing } => Some(*thing),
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
        self.total == 0 && self.objects.is_empty()
    }
    /// Weigh one freshly logged event and remember it if it matters.
    pub fn note(&mut self, e: &Event) {
        let what = format!("{}/{}", e.system, e.kind);
        let mark = Mark::of(e);
        let moment = |mark| Moment {
            time: e.time,
            event: e.id,
            mark,
            room: e.room,
            actor: e.actor,
            peer: e.peer,
            what: what.clone(),
            detail: e.detail.clone(),
        };
        if let Some(serial) = e.remembered_object() {
            // A bench piece is remembered for its making, not each handling.
            if mark.is_some()
                || !matches!(e.payload, Payload::Workshop { .. })
                || !self.objects.contains_key(&serial)
            {
                self.note_object(serial, moment(mark.unwrap_or(Mark::First)));
            }
        }
        let Some(mark) = mark else { return };
        let place = self.places.entry(e.room).or_default();
        let echo = place.seen.get(&what).is_some_and(|&t| e.time < t + ECHO);
        place.seen.insert(what.clone(), e.time);
        if echo {
            return;
        }
        let m = moment(mark);
        keep(&mut place.moments, m.clone());
        keep(self.people.entry(e.actor).or_default(), m.clone());
        if let Some(p) = e.peer {
            keep(self.people.entry(p).or_default(), m.clone());
        }
        self.total += 1;
        self.chronicle.push_back(m);
        if self.chronicle.len() > CHRONICLE_CAP {
            self.chronicle.pop_front();
        }
    }
    pub fn day(&self, day: u64) -> Option<&DayRecord> {
        self.days.iter().rev().find(|d| d.day == day)
    }
    /// The day's record, opened if `day` is the newest yet.
    fn day_mut(&mut self, day: u64) -> Option<&mut DayRecord> {
        if self.days.back().is_none_or(|d| d.day < day) {
            self.days.push_back(DayRecord { day, chains: vec![] });
            if self.days.len() > DAYS_KEEP {
                self.days.pop_front();
            }
        }
        self.days.iter_mut().rev().find(|d| d.day == day)
    }
    pub fn of_object(&self, serial: u32) -> impl Iterator<Item = &Moment> {
        self.objects.get(&serial).into_iter().flatten()
    }
    /// Remember a moment against a made thing (its first mending, the day it broke).
    fn note_object(&mut self, serial: u32, m: Moment) {
        keep(self.objects.entry(serial).or_default(), m);
    }
    pub fn of_person(&self, who: Id) -> impl Iterator<Item = &Moment> {
        self.people.get(&who).into_iter().flatten()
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
    }    /// One moment as a plain sentence, without its time: "Eva Holt and Ari
    /// Sand became friends at the Harbor Inn".
    pub fn sentence(&self, m: &Moment) -> String {
        let d = &self.s.data;
        let who = |i: Id| d.people.get(i).map_or("someone", |p| p.name.as_str());
        let line = m
            .mark
            .phrase()
            .replace("{a}", who(m.actor))
            .replace("{b}", m.peer.map_or("a neighbour", who))
            .replace("{at}", d.rooms.get(m.room).map_or("somewhere", |r| r.name.as_str()));
        let mut c = line.chars();
        c.next()
            .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
    }
    /// One moment as a dated line, for the text reports.
    pub fn tell(&self, m: &Moment) -> String {
        format!(
            "day {} {:02}:{:02} — {} [{}]",
            m.time / 1440,
            m.time % 1440 / 60,
            m.time % 60,
            self.sentence(m),
            m.what
        )
    }
    pub fn history(&self) -> &History {
        &self.s.history
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_favor_does_not_crowd_out_an_apology_at_the_same_place() {
        let mut sim = Sim::new(4, VILLAGE);
        let favor = sim.owe_favour(0, 1, "repairing a knife", 0);
        let apology = sim.log(
            0,
            "social",
            "accepted",
            Some(1),
            "apologize".into(),
            Payload::Exchange {
                intent: "apologize".into(),
                trust_delta: [1, 1],
                aid: None,
            },
            vec![],
        );
        assert!(sim.state().event(favor).is_some());
        let history = sim.history();
        assert!(!history.chronicle.iter().any(|m| m.event == favor));
        let last = history.chronicle.back().unwrap();
        assert_eq!((last.event, last.mark), (apology, Mark::Mended));
    }

    #[test]
    #[ignore = "reading aid, 50 s: what a week of seed 42 logs and what of it is remembered"]
    /// `TALLY_DAYS` sets how many days to run (default 7), `TALLY_SEED` the seed (default 42).
    fn tally_marks() {
        let seed = std::env::var("TALLY_SEED").ok().and_then(|d| d.parse().ok()).unwrap_or(42);
        let mut sim = Sim::new(seed, crate::ISLAND);
        let mut seen = 0u64;
        let mut made: BTreeMap<String, u32> = BTreeMap::new();
        let mut t: BTreeMap<(String, String), (u32, String)> = BTreeMap::new();
        let days = std::env::var("TALLY_DAYS").ok().and_then(|d| d.parse().ok()).unwrap_or(7);
        for hour in 1..=days * 24 {
            sim.advance(hour * 60);
            for e in sim.state().events.iter().filter(|e| e.id > seen) {
                let m = Mark::of(e);
                let k = (format!("{}/{}", e.system, e.kind), format!("{m:?}/{:?}", e.outcome));
                let s = t.entry(k).or_insert((0, e.detail.chars().take(110).collect()));
                s.0 += 1;
                if e.system == "production" && e.kind == "crafted" {
                    let recipe = e.detail.split(':').next().unwrap_or_default().to_string();
                    *made.entry(recipe).or_insert(0u32) += 1;
                }
            }
            seen = sim.state().events.back().map_or(seen, |e| e.id);
        }
        for ((w, m), (n, d)) in t {
            println!("{n:5} {w:34} {m:18} {d}");
        }
        // What the benches made, and what the island's stores hold at the end.
        for (recipe, n) in made {
            println!("made {n:4} {recipe}");
        }
        let s = sim.state();
        for (r, stock) in s.data.resources.iter().zip(&s.resources) {
            println!("stock {:24} at source {:5} kg, stored {:5} kg", r.name, stock.source, stock.stored);
        }
        println!("{} moments kept", sim.history().total);
    }
}
