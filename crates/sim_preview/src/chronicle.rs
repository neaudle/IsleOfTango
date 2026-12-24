//! The island chronicle as the observer browses it: the kernel's remembered
//! moments, named eras and day ledger grouped into seasons, weeks and days.
//!
//! The [`Book`] is read on the simulation thread from `sim_core::History`
//! and shared with the UI behind an `Arc`, so a rendered frame never rebuilds
//! it. [`BookCache`] rebuilds it only when the history has grown, and at most
//! once per simulated hour while the island runs. Everything it holds is
//! bounded by the kernel's own caps (moments, day ledger, namings).
use sim_core::{DayRecord, Id, Mark, Minute, Moment, Sim};
use std::sync::Arc;

pub(crate) mod logbook;
pub mod search;
pub(crate) mod social;
pub(crate) mod storied;
pub mod stories;

pub const DAY: Minute = 1440;
pub const WEEK_DAYS: u64 = sim_core::history::WEEK / DAY;
pub const SEASON_WEEKS: u64 = sim_core::history::SEASON / sim_core::history::WEEK;
/// Notable moments the overview and each week show.
pub const NOTABLE: usize = 5;

/// How much of a period the record covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coverage {
    /// Recorded from start to end.
    Whole,
    /// Still under way: the period includes today.
    Ongoing,
    /// The record began part way through, at this minute (a resumed save).
    BeganMidway(Minute),
    /// Only some of its days are still in the ledger (or were ever recorded).
    Partial { recorded: u64, of: u64 },
    /// No daily summary was kept: only remembered moments, if any.
    Unrecorded,
}
impl Coverage {
    /// A short plain note for an incomplete period; `None` when whole.
    pub fn note(self) -> Option<String> {
        match self {
            Coverage::Whole => None,
            Coverage::Ongoing => {
                Some("This period is still in progress. Totals are provisional.".into())
            }
            Coverage::BeganMidway(t) => Some(format!(
                "Recorded only from {}: the earlier hours were not kept.",
                clock(t)
            )),
            Coverage::Partial { recorded, of } => Some(format!(
                "Only {recorded} of {of} days are in the record; the totals cover those."
            )),
            Coverage::Unrecorded => Some(
                "Daily totals are unavailable. Any surviving moments are listed separately.".into(),
            ),
        }
    }
}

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
    /// The chronicle's own sentence, with names.
    pub sentence: String,
    /// The original event's wording.
    pub detail: String,
}
impl Entry {
    fn of(sim: &Sim, m: &Moment) -> Self {
        Self {
            time: m.time,
            event: m.event,
            mark: m.mark,
            what: m.what.clone(),
            actor: m.actor,
            peer: m.peer,
            room: m.room,
            sentence: sim.sentence(m),
            detail: m.detail.split('|').next().unwrap_or("").trim().to_string(),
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
    Season(u64),
    Week(u64),
    Day(u64),
    /// One moment, by the day it fell on and its event id.
    Moment {
        day: u64,
        event: u64,
    },
    /// Everything remembered about one resident.
    Person(Id),
    People,
    Relationships(Id),
    Pair(Id, Id),
    News(u64),
    /// Places and their names.
    Places,
    Place(Id),
    Object(u32),
    /// Incidents told whole (Lantern Bay surges), with a search.
    Incidents,
    /// One incident, by its first event's id.
    Incident(u64),
    /// Search the island's history by resident, place, activity or phrase.
    Search,
    Logbook,
    LogbookStory(logbook::Story),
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
    pub coverage: Coverage,
    /// The ledger's counts, if the day is still in it.
    pub record: Option<DayRecord>,
    /// The moments still kept, oldest first.
    pub entries: Vec<Entry>,
}
impl DayPage {
    /// Moments the ledger counted that the capped chronicle no longer keeps.
    pub fn lost(&self) -> u32 {
        self.record
            .as_ref()
            .map_or(0, |r| r.moments().saturating_sub(self.entries.len() as u32))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WeekPage {
    pub index: u64,
    pub coverage: Coverage,
    pub totals: DayRecord,
    pub notable: Vec<Entry>,
    pub days: Vec<DayPage>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SeasonPage {
    pub index: u64,
    /// The name the season earned when it ended; `None` while it runs.
    pub era: Option<String>,
    pub coverage: Coverage,
    pub totals: DayRecord,
    pub weeks: Vec<WeekPage>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlaceLine {
    pub room: Id,
    pub nickname: Option<String>,
    pub reputation: &'static str,
    pub known_for: Option<(Mark, u32)>,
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
    /// Moments ever remembered, and how many the chronicle still keeps.
    pub total: u64,
    pub kept: usize,
    pub seasons: Vec<SeasonPage>,
    pub places: Vec<PlaceLine>,
    pub(crate) accounts: storied::Accounts,
    pub namings: Vec<NamingLine>,
    /// Incidents told whole, oldest first; kept by the kernel past the log.
    pub incidents: Vec<sim_core::SurgeIncident>,
    /// The kernel's recent event ring, oldest first, without payloads: what
    /// search and cause tracing read. Bounded by the ring.
    pub log: Vec<search::Logged>,
}

fn fold<'a>(records: impl Iterator<Item = &'a DayRecord>) -> DayRecord {
    let mut t = DayRecord::default();
    for r in records {
        t.fold(r);
    }
    t
}

fn coverage_of(parts: &[Coverage], of: u64, ongoing: bool) -> Coverage {
    if ongoing {
        return Coverage::Ongoing;
    }
    let recorded = parts
        .iter()
        .filter(|c| !matches!(c, Coverage::Unrecorded))
        .count() as u64;
    if recorded == of && parts.iter().all(|c| *c == Coverage::Whole) {
        Coverage::Whole
    } else if recorded == 0 {
        Coverage::Unrecorded
    } else {
        Coverage::Partial { recorded, of }
    }
}

impl Book {
    pub fn read(sim: &Sim) -> Self {
        let h = sim.history();
        let now = sim.state().clock.now;
        let today = now / DAY;
        // Every day the ledger kept or a kept moment fell on, in order.
        let mut days: std::collections::BTreeMap<u64, DayPage> = Default::default();
        for r in &h.days {
            days.insert(
                r.day,
                DayPage {
                    index: r.day,
                    coverage: if r.day >= today {
                        Coverage::Ongoing
                    } else if !r.whole {
                        Coverage::BeganMidway(r.first)
                    } else {
                        Coverage::Whole
                    },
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
                    coverage: if d >= today {
                        Coverage::Ongoing
                    } else {
                        Coverage::Unrecorded
                    },
                    record: None,
                    entries: vec![],
                })
                .entries
                .push(Entry::of(sim, m));
        }
        let mut seasons: Vec<SeasonPage> = Vec::new();
        for (_, page) in days {
            let week = page.index / WEEK_DAYS;
            let season = week / SEASON_WEEKS;
            if seasons.last().is_none_or(|s| s.index != season) {
                seasons.push(SeasonPage {
                    index: season,
                    era: h.era(season).map(str::to_string),
                    coverage: Coverage::Whole,
                    totals: DayRecord::default(),
                    weeks: vec![],
                });
            }
            let s = seasons.last_mut().expect("pushed above");
            if s.weeks.last().is_none_or(|w| w.index != week) {
                s.weeks.push(WeekPage {
                    index: week,
                    coverage: Coverage::Whole,
                    totals: DayRecord::default(),
                    notable: h
                        .notable(week, NOTABLE)
                        .into_iter()
                        .map(|m| Entry::of(sim, m))
                        .collect(),
                    days: vec![],
                });
            }
            s.weeks.last_mut().expect("pushed above").days.push(page);
        }
        for s in &mut seasons {
            for w in &mut s.weeks {
                w.totals = fold(w.days.iter().filter_map(|d| d.record.as_ref()));
                let parts: Vec<Coverage> = w.days.iter().map(|d| d.coverage).collect();
                w.coverage = coverage_of(&parts, WEEK_DAYS, (w.index + 1) * WEEK_DAYS > today);
            }
            s.totals = fold(s.weeks.iter().map(|w| &w.totals));
            let parts: Vec<Coverage> = s
                .weeks
                .iter()
                .flat_map(|w| w.days.iter().map(|d| d.coverage))
                .collect();
            s.coverage = coverage_of(
                &parts,
                WEEK_DAYS * SEASON_WEEKS,
                (s.index + 1) * WEEK_DAYS * SEASON_WEEKS > today,
            );
        }
        Book {
            now,
            total: h.total,
            kept: h.chronicle.len(),
            seasons,
            places: h
                .storied_places(now)
                .into_iter()
                .filter(|(room, _)| *room < sim.state().data.rooms.len())
                .map(|(room, p)| PlaceLine {
                    room,
                    nickname: p.nickname.clone(),
                    reputation: p.reputation(now),
                    known_for: p.known_for().map(|k| (k, p.tally[&k])),
                })
                .collect(),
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
            incidents: sim.surge_incidents().cloned().collect(),
            log: sim.state().events.iter().map(search::Logged::of).collect(),
        }
    }
    pub(crate) fn places_by_settlement(
        &self,
        data: &sim_core::Content,
    ) -> std::collections::BTreeMap<Id, Vec<&PlaceLine>> {
        let mut groups = std::collections::BTreeMap::<_, Vec<_>>::new();
        for place in &self.places {
            groups
                .entry(data.district(place.room))
                .or_default()
                .push(place);
        }
        groups
    }

    pub fn is_empty(&self) -> bool {
        self.seasons.is_empty() && self.total == 0 && self.incidents.is_empty()
    }
    /// A recorded event from the ring, by id.
    pub fn logged(&self, id: u64) -> Option<&search::Logged> {
        self.log
            .binary_search_by_key(&id, |l| l.id)
            .ok()
            .map(|i| &self.log[i])
    }
    pub fn incident(&self, id: u64) -> Option<&sim_core::SurgeIncident> {
        self.incidents.iter().find(|i| i.id == id)
    }
    pub fn season(&self, s: u64) -> Option<&SeasonPage> {
        self.seasons.iter().find(|p| p.index == s)
    }
    pub fn week(&self, w: u64) -> Option<&WeekPage> {
        self.season(w / SEASON_WEEKS)?
            .weeks
            .iter()
            .find(|p| p.index == w)
    }
    pub fn day(&self, d: u64) -> Option<&DayPage> {
        self.week(d / WEEK_DAYS)?.days.iter().find(|p| p.index == d)
    }
    /// Every kept moment, oldest first.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.seasons
            .iter()
            .flat_map(|s| &s.weeks)
            .flat_map(|w| &w.days)
            .flat_map(|d| &d.entries)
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
    /// The kept moments a resident was part of, oldest first.
    pub fn of_person(&self, who: Id) -> Vec<&Entry> {
        self.entries().filter(|e| e.involves(who)).collect()
    }
    /// The page before and after this one in time, for Previous / Next.
    pub fn neighbours(&self, page: Page) -> (Option<Page>, Option<Page>) {
        let list: Vec<Page> = match page {
            Page::Season(_) => self.seasons.iter().map(|s| Page::Season(s.index)).collect(),
            Page::Week(_) => self
                .seasons
                .iter()
                .flat_map(|s| &s.weeks)
                .map(|w| Page::Week(w.index))
                .collect(),
            Page::Day(_) => self
                .seasons
                .iter()
                .flat_map(|s| &s.weeks)
                .flat_map(|w| &w.days)
                .map(|d| Page::Day(d.index))
                .collect(),
            Page::Incident(_) => self
                .incidents
                .iter()
                .map(|i| Page::Incident(i.id))
                .collect(),
            _ => return (None, None),
        };
        match list.iter().position(|p| *p == page) {
            Some(i) => (i.checked_sub(1).map(|j| list[j]), list.get(i + 1).copied()),
            None => (None, None),
        }
    }
    /// The page that holds this one, for the trail's crumbs.
    pub fn parent(page: Page) -> Option<Page> {
        match page {
            Page::Overview => None,
            Page::Season(_) | Page::Places | Page::Person(_) | Page::Incidents => {
                Some(Page::Overview)
            }
            Page::Incident(_) => Some(Page::Incidents),
            Page::Search | Page::Stories(None) | Page::People | Page::Logbook => {
                Some(Page::Overview)
            }
            Page::Place(_) => Some(Page::Places),
            Page::LogbookStory(_) | Page::Object(_) => Some(Page::Logbook),
            Page::Relationships(_) | Page::Pair(_, _) | Page::News(_) => Some(Page::People),
            Page::Stories(Some(who)) | Page::Life { who, .. } => Some(Page::Person(who)),
            Page::Story { .. } => Some(Page::Stories(None)),
            Page::LifeAt { who, time, .. } => Some(Page::Life {
                who,
                day: Some(time / DAY),
            }),
            Page::Event(_) => Some(Page::Search),
            Page::Week(w) => Some(Page::Season(w / SEASON_WEEKS)),
            Page::Day(d) => Some(Page::Week(d / WEEK_DAYS)),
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
        Page::Season(s) => match book.season(s).and_then(|p| p.era.as_deref()) {
            Some(era) => format!("Season {} · {}", s + 1, capital(era)),
            None => format!("Season {}", s + 1),
        },
        Page::Week(w) => {
            let first = day_number(w * WEEK_DAYS);
            format!("Week {} · days {first}–{}", w + 1, first + WEEK_DAYS - 1)
        }
        Page::Day(d) => format!("Day {}", day_number(d)),
        Page::Moment { event, .. } => match book.moment(event) {
            Some(e) => format!("Moment at {}", short(e.time)),
            None => "Moment".into(),
        },
        Page::Person(p) => name(p),
        Page::People => "People".into(),
        Page::Relationships(p) => format!("{}’s relationships", name(p)),
        Page::Pair(a, b) => format!("{} and {}", name(a), name(b)),
        Page::News(_) => "News trail".into(),
        Page::Places => "Places".into(),
        Page::Place(_) => "Place history".into(),
        Page::Object(_) => "Object history".into(),
        Page::Incidents => "Incidents".into(),
        Page::Incident(id) => match book.incident(id) {
            Some(i) => format!("Lantern Bay surge · day {}", day_number(i.starts / DAY)),
            None => "Incident".into(),
        },
        Page::Search => "Search".into(),
        Page::Logbook => "Recent island episodes".into(),
        Page::LogbookStory(_) => "Related stages".into(),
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

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

fn act_word(act: &str) -> Option<&'static str> {
    Some(match act {
        "Eat" => "meals",
        "Work" => "work shifts",
        "Assist" => "helping hands",
        "Talk" => "conversations",
        "Personal" => "pastimes",
        "Rest" => "rests",
        "Travel" => "journeys",
        "Fetch" => "fetches",
        "Supply" => "supply runs",
        "MendBoat" => "boat repairs",
        "Service" => "errands",
        _ => return None,
    })
}

/// The plain facts of a day, week or season ledger, each a short line.
/// Only recorded counts; nothing is estimated.
pub fn facts(r: &DayRecord) -> Vec<String> {
    let mut out = vec![format!(
        "{} things recorded · {} notable moment{} · {} setback{}",
        r.events,
        r.moments(),
        if r.moments() == 1 { "" } else { "s" },
        r.setbacks,
        if r.setbacks == 1 { "" } else { "s" }
    )];
    let mut acts: Vec<(&'static str, u32)> = r
        .acts
        .iter()
        .filter_map(|(k, n)| act_word(k).map(|w| (w, *n)))
        .collect();
    acts.sort_by_key(|&(w, n)| (std::cmp::Reverse(n), w));
    if !acts.is_empty() {
        let list: Vec<String> = acts
            .iter()
            .take(5)
            .map(|(w, n)| format!("{n} {w}"))
            .collect();
        out.push(format!("Done: {}", list.join(", ")));
    }
    if r.kg > 0 {
        out.push(format!("Gathered {} kg from the land and sea", r.kg));
    }
    let mut marks: Vec<(Mark, u32)> = r.marks.iter().map(|(m, n)| (*m, *n)).collect();
    marks.sort_by_key(|&(m, n)| (std::cmp::Reverse(n), m));
    if !marks.is_empty() {
        let list: Vec<String> = marks
            .iter()
            .take(5)
            .map(|(m, n)| format!("{n} {}", m.word()))
            .collect();
        out.push(format!("Moments: {}", list.join(", ")));
    }
    out
}

/// Rebuilds the shared [`Book`] only when the history has changed: a new
/// moment or a new simulated hour (so the open day's figures move on). While
/// the island runs fast it is rebuilt at most every [`BookCache::PACE`] of
/// wall time; a paused island always gets the latest.
#[derive(Default)]
pub(crate) struct BookCache {
    key: Option<(u64, u64, u64, Option<u64>)>,
    at: Option<std::time::Instant>,
    book: Arc<Book>,
    pub(crate) built: usize,
}
impl BookCache {
    pub(crate) const PACE: std::time::Duration = std::time::Duration::from_millis(500);
    pub(crate) fn get(&mut self, s: &Sim, running: bool) -> Arc<Book> {
        let last_incident_event = s
            .surge_incidents()
            .next_back()
            .and_then(|incident| incident.steps.last())
            .map_or(0, |step| step.event);
        let key = (
            s.state().clock.now / 60,
            s.history().total,
            last_incident_event,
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
