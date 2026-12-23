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

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{VILLAGE, history::DAYS_KEEP};

    /// The same island with its history edited, as an older or longer save would hold it.
    fn edited(s: &Sim, f: impl FnOnce(&mut sim_core::History)) -> Sim {
        let (st, agents) = s.save_view();
        let mut st = st.clone();
        f(&mut st.history);
        Sim::restore(st, agents.to_vec()).unwrap()
    }

    fn island(days: u64) -> Sim {
        let mut s = Sim::new(42, VILLAGE);
        s.advance(days * DAY + 600);
        s
    }

    #[test]
    fn island_chronicle_labels_day_and_incident_across_midnight() {
        let mut book = Book::default();
        book.incidents.push(sim_core::SurgeIncident {
            id: 7,
            starts: DAY,
            ends: DAY + 60,
            apron: 0,
            yard: 0,
            crew: vec![],
            steps: vec![],
        });
        let label = |page| title(&book, page, |_| String::new());
        assert_eq!(label(Page::Day(0)), "Day 1");
        assert_eq!(label(Page::Day(1)), "Day 2");
        assert_eq!(label(Page::Incident(7)), "Lantern Bay surge · day 2");
        for (minute, expected) in [(DAY - 1, "day 1, 23:59"), (DAY, "day 2, 00:00")] {
            assert_eq!(clock(minute), expected);
            let (day, _) = expected.split_once(',').unwrap();
            assert!(crate::panel::calendar(minute).contains(&format!(" · {day} · ")));
        }
    }

    #[test]
    fn island_chronicle_groups_days_into_weeks_and_seasons_in_order() {
        let s = island(9);
        let book = Book::read(&s);
        assert!(!book.is_empty());
        let mut last = None;
        for season in &book.seasons {
            for week in &season.weeks {
                assert_eq!(week.index / SEASON_WEEKS, season.index);
                for day in &week.days {
                    assert_eq!(day.index / WEEK_DAYS, week.index);
                    assert!(last < Some(day.index), "days in order");
                    last = Some(day.index);
                    let mut t = 0;
                    for e in &day.entries {
                        assert_eq!(e.time / DAY, day.index);
                        assert!(e.time >= t, "moments in time order");
                        t = e.time;
                    }
                }
            }
        }
        // Nine days in: days 0..=9, weeks 0 and 1, all in season 0.
        assert_eq!(last, Some(9));
        assert_eq!(book.seasons.len(), 1);
        let weeks: Vec<u64> = book.seasons[0].weeks.iter().map(|w| w.index).collect();
        assert_eq!(weeks, [0, 1]);
        assert_eq!(book.week(0).unwrap().coverage, Coverage::Whole);
        assert_eq!(book.week(1).unwrap().coverage, Coverage::Ongoing);
        assert_eq!(book.day(9).unwrap().coverage, Coverage::Ongoing);
        assert_eq!(book.seasons[0].era, None, "the season is still unfolding");
        assert_eq!(book.seasons[0].coverage, Coverage::Ongoing);
        // Week notables are the kernel's own choice, in time order.
        let n = &book.week(0).unwrap().notable;
        assert!(!n.is_empty() && n.len() <= NOTABLE);
        assert!(
            n.windows(2)
                .all(|w| (w[0].time, w[0].event) <= (w[1].time, w[1].event))
        );
    }

    #[test]
    fn island_chronicle_summaries_match_the_recorded_events() {
        let mut s = Sim::new(42, VILLAGE);
        s.advance(DAY + 9 * 60);
        // Day 1 so far is still in the event ring: count it directly.
        let day = 1;
        assert!(
            s.state().events.front().unwrap().time < day * DAY,
            "the whole day is in the ring"
        );
        let evs: Vec<_> = s
            .state()
            .events
            .iter()
            .filter(|e| e.time / DAY == day)
            .collect();
        let book = Book::read(&s);
        let page = book.day(day).unwrap();
        let r = page.record.as_ref().unwrap();
        assert_eq!(r.events as usize, evs.len());
        let eat = evs
            .iter()
            .filter(|e| {
                e.system == "activity"
                    && e.kind == "complete"
                    && matches!(
                        e.payload,
                        sim_core::Payload::Activity {
                            act: sim_core::Act::Eat,
                            ..
                        }
                    )
            })
            .count();
        assert_eq!(r.acts.get("Eat").copied().unwrap_or(0) as usize, eat);
        let fails = evs
            .iter()
            .filter(|e| e.outcome != sim_core::Outcome::Fine)
            .count();
        assert_eq!(r.setbacks as usize, fails);
        assert_eq!(
            r.moments() as usize,
            page.entries.len(),
            "nothing dropped yet"
        );
        let lines = facts(r);
        assert!(lines[0].starts_with(&format!("{} things recorded", evs.len())));
        if eat > 0 {
            assert!(
                lines.iter().any(|l| l.contains(&format!("{eat} meals"))),
                "{lines:?}"
            );
        }
        // Week totals are the sum of their days.
        let w = book.week(0).unwrap();
        let sum: u32 = w
            .days
            .iter()
            .filter_map(|d| d.record.as_ref())
            .map(|r| r.events)
            .sum();
        assert_eq!(w.totals.events, sum);
    }

    #[test]
    fn island_chronicle_marks_empty_unrecorded_and_expired_history() {
        let fresh = Sim::new(42, VILLAGE);
        let book = Book::read(&fresh);
        assert!(book.is_empty());

        // Moments with no ledger (an older save) are unrecorded, not quiet.
        let s = edited(&island(3), |h| h.days.clear());
        let book = Book::read(&s);
        let d0 = book.day(0).unwrap();
        assert_eq!(d0.coverage, Coverage::Unrecorded);
        assert!(d0.coverage.note().is_some());
        assert!(!d0.entries.is_empty());

        // Moments the capped chronicle dropped are counted, not hidden.
        let mut gone = 0;
        let s = edited(&island(3), |h| {
            gone = h.chronicle.iter().filter(|m| m.time / DAY == 0).count();
            h.chronicle.retain(|m| m.time / DAY != 0);
        });
        let book = Book::read(&s);
        assert_eq!(book.day(0).unwrap().lost() as usize, gone);
        assert_eq!(book.day(0).unwrap().coverage, Coverage::Whole);
    }

    #[test]
    fn island_chronicle_retention_is_bounded() {
        // A full year's ledger: nothing grows past the kernel's caps.
        let s = edited(&island(2), |h| {
            let template = h.days.back().unwrap().clone();
            h.days.clear();
            for d in 0..DAYS_KEEP as u64 {
                h.days.push_back(DayRecord {
                    day: d,
                    ..template.clone()
                });
            }
        });
        let book = Book::read(&s);
        let days = book
            .seasons
            .iter()
            .flat_map(|s| &s.weeks)
            .flat_map(|w| &w.days)
            .count();
        assert!(days <= DAYS_KEEP + book.kept, "{days}");
        assert!(book.entries().count() <= book.kept);
        assert!(
            book.seasons
                .iter()
                .all(|s| s.weeks.len() as u64 <= SEASON_WEEKS)
        );
        assert!(
            book.seasons
                .iter()
                .flat_map(|s| &s.weeks)
                .all(|w| w.notable.len() <= NOTABLE && w.days.len() as u64 <= WEEK_DAYS)
        );
    }

    #[test]
    fn island_chronicle_rebuilds_only_when_history_moves() {
        let s = island(1);
        let mut later = Sim::new(42, VILLAGE);
        later.advance(s.state().clock.now + 120);
        let mut c = BookCache::default();
        let a = c.get(&s, false);
        for _ in 0..5 {
            assert!(Arc::ptr_eq(&a, &c.get(&s, false)), "same frame, same book");
        }
        assert_eq!(c.built, 1);
        // Running fast: a newer island waits until the pace allows.
        assert!(Arc::ptr_eq(&a, &c.get(&later, true)));
        assert_eq!(c.built, 1);
        // Paused (or stepped): always current.
        let b = c.get(&later, false);
        assert_eq!(c.built, 2);
        assert_eq!(b.now, later.state().clock.now);
    }

    #[test]
    fn island_chronicle_links_lead_to_real_people_places_and_pages() {
        let s = island(8);
        let book = Book::read(&s);
        let d = &s.state().data;
        let mut seen = 0;
        for e in book.entries() {
            for t in e.targets() {
                match t {
                    Target::Resident(i) => assert!(i < d.people.len()),
                    Target::Place(r) => assert!(r < d.rooms.len()),
                    Target::Event(id) => {
                        assert_eq!(id, e.event);
                        assert!(id <= s.state().stats.events);
                    }
                }
            }
            assert!(
                e.sentence.contains(&d.people[e.actor].name),
                "{}",
                e.sentence
            );
            assert!(e.sentence.contains(&d.rooms[e.room].name), "{}", e.sentence);
            assert_eq!(book.moment(e.event), Some(e));
            seen += 1;
        }
        assert!(seen > 0);
        // Trail parents and neighbours stay inside the book.
        assert_eq!(Book::parent(Page::Day(9)), Some(Page::Week(1)));
        assert_eq!(Book::parent(Page::Week(5)), Some(Page::Season(1)));
        assert_eq!(Book::parent(Page::Season(0)), Some(Page::Overview));
        let first = book.entries().next().unwrap();
        assert_eq!(
            Book::parent(first.page()),
            Some(Page::Day(first.time / DAY))
        );
        assert!(book.day(first.time / DAY).unwrap().entries.contains(first));
        assert_eq!(book.neighbours(Page::Day(0)), (None, Some(Page::Day(1))));
        assert_eq!(book.neighbours(Page::Week(1)), (Some(Page::Week(0)), None));
        let who = book.entries().next().unwrap().actor;
        let mine = book.of_person(who);
        assert!(!mine.is_empty() && mine.iter().all(|e| e.involves(who)));
        assert!(mine.windows(2).all(|w| w[0].time <= w[1].time));
    }
}
