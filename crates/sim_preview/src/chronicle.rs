//! The island chronicle as the observer browses it: the kernel's remembered
//! moments and day ledger, day by day.
//!
//! The [`Book`] is read on the simulation thread from `sim_core::History`
//! and shared with the UI behind an `Arc`, so a rendered frame never rebuilds
//! it. [`BookCache`] rebuilds it only when the history has grown, and at most
//! once per simulated hour while the island runs. Everything it holds is
//! bounded by the kernel's own caps (moments, day ledger, namings).
use sim_core::{DayRecord, Id, Mark, Minute, Moment, Sim};
// The preview has no weeks or seasons: the Chronicle is stories, then days.
use std::sync::Arc;

pub mod search;
pub(crate) mod social;
pub(crate) mod storied;
pub mod stories;

pub const DAY: Minute = 1440;

/// One remembered moment, with the ids its links lead to.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub time: Minute,
    /// The original event. It may since have left the log; the entry keeps
    /// what the chronicle remembered of it.
    pub event: u64,
    pub mark: Mark,
    pub what: String,
    pub actor: Id,
    pub peer: Option<Id>,
    pub room: Id,
    /// What happened, in one sentence with names: the event's own wording
    /// when it reads as a sentence, the chronicle's general one otherwise.
    pub sentence: String,
    /// The original event's wording.
    pub detail: String,
    /// Everyday life the kernel remembers for its own bookkeeping (a pot
    /// cooked, a chat accepted, a fact passed on). Kept for search and cause
    /// tracing, left out of the pages of days, people and places.
    pub routine: bool,
}

/// Whether a remembered moment is everyday life rather than something to tell.
fn routine(what: &str, detail: &str) -> bool {
    match what {
        "chore/begin" | "chore/done" | "chore/resume" | "chore/broken" | "chore/failed"
        | "errand/done" | "errand/thin" | "road/refueled" | "roads/worn" | "work/dark"
        | "wash house/soak postponed" | "activity/failed" | "weather/check_on"
        | "social/share" | "social/told" | "social/revisit" => true,
        // A chat taken up or waved off is not news; help and apologies are.
        "social/accepted" | "social/declined" => !["request help", "offer help", "make amends", "apologize"]
            .iter()
            .any(|kind| detail.starts_with(kind)),
        _ => false,
    }
}

/// The event's own wording as the moment's sentence, where it has one.
fn worded(what: &str, detail: &str, actor: &str, peer: &str) -> Option<String> {
    // A long account is cut to its first sentence.
    let first = |s: &str| {
        let s = if s.len() > 140 { s.split(". ").next().unwrap_or(s) } else { s };
        s.trim_end_matches('.').to_string()
    };
    // "Puffin: leaking seams (8826 wear left)", "Eider: a cracked oarlock put right (...)".
    if let "vessel/fault" | "vessel/mend" = what {
        let (vessel, rest) = detail.split_once(": ")?;
        let fault = rest.split(" (").next()?.trim_end_matches(" put right");
        return Some(if what == "vessel/fault" {
            format!("{actor} found {fault} on {vessel}")
        } else {
            format!("{actor} put right {fault} on {vessel}")
        });
    }
    // "Alma Roy called off the sea salt haul: N wind 55 km/h over 2500 m of open water."
    if what == "resources/rough_seas" && detail.starts_with(actor) {
        return Some(first(detail.split(": ").next().unwrap_or(detail)));
    }
    // "request help about splice rope": the actor is the one who spoke first.
    if let "social/accepted" | "social/declined" = what {
        let (intent, about) = detail.split_once(" about ").unwrap_or((detail, ""));
        let task = if about.is_empty() { "out".to_string() } else { about.to_string() };
        return Some(match (what, intent) {
            ("social/accepted", "request help") => format!("{peer} helped {actor} {task}"),
            ("social/accepted", "offer help") => format!("{actor} helped {peer} {task}"),
            (_, "request help") => format!("{peer} would not help {actor}"),
            (_, "offer help") => format!("{peer} turned down {actor}'s offer of help"),
            (_, "make amends" | "apologize") => format!("{peer} would not hear {actor}'s apology"),
            _ => return None,
        });
    }
    if what.starts_with("social/") && !detail.starts_with(actor) {
        return None;
    }
    // A sentence of its own: it names the resident, or tells of the island.
    let sentence = detail.split_whitespace().count() >= 4
        && detail.chars().next().is_some_and(|c| !c.is_lowercase());
    sentence.then(|| first(detail))
}

#[cfg(test)]
mod tests {
    use super::{routine, worded};

    #[test]
    fn moments_are_told_in_their_own_words_and_everyday_life_is_left_out() {
        let w = |what, detail| worded(what, detail, "Sky Jain", "Yuri Li");
        assert_eq!(
            w("social/accepted", "request help about splice rope").as_deref(),
            Some("Yuri Li helped Sky Jain splice rope")
        );
        assert_eq!(
            w("social/declined", "offer help").as_deref(),
            Some("Yuri Li turned down Sky Jain's offer of help")
        );
        assert_eq!(
            w("vessel/fault", "Puffin: leaking seams (8826 wear left)").as_deref(),
            Some("Sky Jain found leaking seams on Puffin")
        );
        assert_eq!(
            w("resources/rough_seas", "Sky Jain called off the kelp haul: W wind 48 km/h.").as_deref(),
            Some("Sky Jain called off the kelp haul")
        );
        assert_eq!(w("health/ill", "Sky Jain is ill").as_deref(), Some("Sky Jain is ill"));
        // No sentence of its own: the chronicle's general wording stands.
        assert_eq!(w("vessel/voyage", "put out from the Harbor in Plover (32 min)"), None);
        assert_eq!(w("social/stranded", "turned back by 43 km/h wind with #11"), None);
        assert!(routine("social/accepted", "greet about trim the wick gear"));
        assert!(routine("social/share", "Cafe closed = false confidence 90"));
        assert!(routine("chore/done", "Sky Jain simmered dried kelp into a pot of kelp pottage"));
        assert!(!routine("social/accepted", "request help about splice rope"));
        assert!(!routine("social/declined", "apologize"));
        assert!(!routine("social/friends", "Sky Jain and Yuri Li became friends"));
    }
}

impl Entry {
    fn of(sim: &Sim, m: &Moment) -> Self {
        let detail = m.detail.split('|').next().unwrap_or("").trim().to_string();
        let name = |who: Id| sim.state().data.people.get(who).map_or("someone", |p| p.name.as_str());
        let (actor, peer) = (name(m.actor), m.peer.map_or("a neighbour", name));
        Self {
            time: m.time,
            event: m.event,
            mark: m.mark,
            sentence: worded(&m.what, &detail, actor, peer).unwrap_or_else(|| sim.sentence(m)),
            routine: routine(&m.what, &detail),
            what: m.what.clone(),
            actor: m.actor,
            peer: m.peer,
            room: m.room,
            detail,
        }
    }
    pub fn good(&self) -> bool {
        self.mark.weight() > 0
    }
    /// Where its links lead: the people in it, the place, the event itself.
    pub fn page(&self) -> Page {
        Page::Moment {
            day: self.time / DAY,
            event: self.event,
        }
    }
    pub fn targets(&self) -> Vec<Target> {
        let mut v = vec![Target::Resident(self.actor)];
        v.extend(self.peer.filter(|p| *p != self.actor).map(Target::Resident));
        v.push(Target::Place(self.room));
        v.push(Target::Event(self.event));
        v
    }
    pub fn involves(&self, who: Id) -> bool {
        self.actor == who || self.peer == Some(who)
    }
}

/// Something a chronicle link opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Resident(Id),
    Place(Id),
    Event(u64),
}

/// A page of the chronicle. The browser keeps a trail of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Overview,
    Day(u64),
    /// One moment, by the day it fell on and its event id.
    Moment {
        day: u64,
        event: u64,
    },
    /// Everything remembered about one resident.
    Person(Id),
    /// What two residents have been through together.
    Pair(Id, Id),
    Place(Id),
    Object(u32),
    /// Search the island's history by resident, place, activity or phrase.
    Search,
    /// One recorded event with its causes and consequences, by id.
    Event(u64),
    /// The island's longer stories (gifts, favours, feuds, storms...), or
    /// only those one resident is part of.
    Stories(Option<Id>),
    Story {
        category: &'static str,
        opening: u64,
    },
    LifeAt {
        who: Id,
        time: Minute,
        event: u64,
    },
    /// One resident's own days, stretch by stretch: a chosen day, or the
    /// latest kept.
    Life {
        who: Id,
        day: Option<u64>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct DayPage {
    pub index: u64,
    /// The ledger's record, if the day is still in it: it keeps the chains
    /// of cause and effect in words.
    pub record: Option<DayRecord>,
    /// The moments still kept, oldest first.
    pub entries: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NamingLine {
    pub time: Minute,
    pub room: Id,
    pub was: Option<String>,
    pub now: Option<String>,
}

/// Everything the chronicle window shows, read once from the kernel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pub now: Minute,
    /// Every day the ledger kept or a kept moment fell on, oldest first.
    pub days: Vec<DayPage>,
    pub(crate) accounts: storied::Accounts,
    pub namings: Vec<NamingLine>,
    /// The kernel's recent event ring, oldest first, without payloads: what
    /// search and cause tracing read. Bounded by the ring.
    pub log: Vec<search::Logged>,
}

impl Book {
    pub fn read(sim: &Sim) -> Self {
        let h = sim.history();
        let now = sim.state().clock.now;
        let mut days: std::collections::BTreeMap<u64, DayPage> = Default::default();
        for r in &h.days {
            days.insert(
                r.day,
                DayPage {
                    index: r.day,
                    record: Some(r.clone()),
                    entries: vec![],
                },
            );
        }
        for m in &h.chronicle {
            let d = m.time / DAY;
            days.entry(d)
                .or_insert_with(|| DayPage {
                    index: d,
                    record: None,
                    entries: vec![],
                })
                .entries
                .push(Entry::of(sim, m));
        }
        Book {
            now,
            days: days.into_values().collect(),
            accounts: storied::Accounts::read(sim),
            namings: h
                .namings
                .iter()
                .map(|n| NamingLine {
                    time: n.time,
                    room: n.room,
                    was: n.was.clone(),
                    now: n.now.clone(),
                })
                .collect(),
            log: sim.state().events.iter().map(search::Logged::of).collect(),
        }
    }

    /// A recorded event from the ring, by id.
    pub fn logged(&self, id: u64) -> Option<&search::Logged> {
        self.log
            .binary_search_by_key(&id, |l| l.id)
            .ok()
            .map(|i| &self.log[i])
    }
    pub fn day(&self, d: u64) -> Option<&DayPage> {
        self.days
            .binary_search_by_key(&d, |p| p.index)
            .ok()
            .map(|i| &self.days[i])
    }
    /// Every kept moment, oldest first.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.days.iter().flat_map(|d| &d.entries)
    }
    /// What led to a moment and what came of it, as the day ledger kept it
    /// when the events were still in the ring.
    pub fn chain(&self, event: u64, time: Minute) -> Option<&sim_core::history::Chain> {
        self.day(time / DAY)?.record.as_ref()?.chain(event)
    }
    /// A kept moment by its event id.
    pub fn moment(&self, event: u64) -> Option<&Entry> {
        self.entries().find(|e| e.event == event)
    }
    /// The moments worth telling that a resident was part of, oldest first.
    pub fn of_person(&self, who: Id) -> Vec<&Entry> {
        self.entries()
            .filter(|e| !e.routine && e.involves(who))
            .collect()
    }
    /// The page before and after this one in time, for Previous / Next.
    pub fn neighbours(&self, page: Page) -> (Option<Page>, Option<Page>) {
        let Page::Day(d) = page else {
            return (None, None);
        };
        let at = |i: usize| self.days.get(i).map(|p| Page::Day(p.index));
        match self.days.binary_search_by_key(&d, |p| p.index) {
            Ok(i) => (i.checked_sub(1).and_then(at), at(i + 1)),
            Err(_) => (None, None),
        }
    }
    /// The page that holds this one, for the trail's crumbs.
    pub fn parent(page: Page) -> Option<Page> {
        match page {
            Page::Overview => None,
            Page::Person(_)
            | Page::Search
            | Page::Stories(None)
            | Page::Day(_)
            | Page::Place(_)
            | Page::Object(_) => Some(Page::Overview),
            Page::Pair(a, _) => Some(Page::Person(a)),
            Page::Stories(Some(who)) | Page::Life { who, .. } => Some(Page::Person(who)),
            Page::Story { .. } => Some(Page::Stories(None)),
            Page::LifeAt { who, time, .. } => Some(Page::Life {
                who,
                day: Some(time / DAY),
            }),
            Page::Event(_) => Some(Page::Search),
            Page::Moment { day, .. } => Some(Page::Day(day)),
        }
    }
}

/// The displayed day number for a zero-based day key.
pub(crate) fn day_number(day: u64) -> u64 {
    day + 1
}

/// "day 9, 14:05": the same day numbering as the HUD.
pub fn clock(t: Minute) -> String {
    format!("day {}, {}", day_number(t / DAY), short(t))
}

/// "14:05" within a day.
pub fn short(t: Minute) -> String {
    format!("{:02}:{:02}", t % DAY / 60, t % 60)
}

/// A page's title.
pub fn title(book: &Book, page: Page, name: impl Fn(Id) -> String) -> String {
    match page {
        Page::Overview => "Chronicle".into(),
        Page::Day(d) => format!("Day {}", day_number(d)),
        Page::Moment { event, .. } => match book.moment(event) {
            Some(e) => format!("Moment at {}", short(e.time)),
            None => "Moment".into(),
        },
        Page::Person(p) => name(p),
        Page::Pair(a, b) => format!("{} and {}", name(a), name(b)),
        Page::Place(_) => "Place history".into(),
        Page::Object(_) => "Object history".into(),
        Page::Search => "Search".into(),
        Page::Stories(None) => "Stories".into(),
        Page::Story { category, .. } => category.into(),
        Page::LifeAt { who, time, .. } => format!("{} · {}", name(who), clock(time)),
        Page::Stories(Some(who)) => format!("Stories with {}", name(who)),
        Page::Life { who, day: None } => format!("{}'s days", name(who)),
        Page::Life { who, day: Some(d) } => format!("{} · day {}", name(who), day_number(d)),
        Page::Event(id) => match book
            .logged(id)
            .map(|l| l.time)
            .or(book.moment(id).map(|e| e.time))
        {
            Some(t) => format!("Event at {}", clock(t)),
            None => "Event".into(),
        },
    }
}


/// Rebuilds the shared [`Book`] only when the history has changed: a new
/// moment or a new simulated hour (so the open day's figures move on). While
/// the island runs fast it is rebuilt at most every [`BookCache::PACE`] of
/// wall time; a paused island always gets the latest.
#[derive(Default)]
pub(crate) struct BookCache {
    key: Option<(u64, u64, Option<u64>)>,
    at: Option<std::time::Instant>,
    book: Arc<Book>,
    pub(crate) built: usize,
}
impl BookCache {
    pub(crate) const PACE: std::time::Duration = std::time::Duration::from_millis(500);
    pub(crate) fn get(&mut self, s: &Sim, running: bool) -> Arc<Book> {
        let key = (
            s.state().clock.now / 60,
            s.history().total,
            s.state().events.back().map(|event| event.id),
        );
        let due = !running || self.at.is_none_or(|t| t.elapsed() >= Self::PACE);
        if self.key != Some(key) && due {
            self.book = Arc::new(Book::read(s));
            self.key = Some(key);
            self.at = Some(std::time::Instant::now());
            self.built += 1;
        }
        self.book.clone()
    }
}
