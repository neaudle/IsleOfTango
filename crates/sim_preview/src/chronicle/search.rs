//! Searching the island's history and following what caused an event.
//!
//! The observer's side of the CLI's `--search` and `--trace`. Two records
//! are searched together: the chronicle's remembered moments (kept for many
//! days, but without their causes) and the kernel's recent event ring (the
//! last few thousand events, each with the ids of the events that led to it).
//! The preview's own recent log is folded in too, so an event that happened
//! since the book was last read is still found. Nothing is invented: a link
//! leads to a recorded event or says plainly that it is no longer kept.
use super::{Book, DAY, Entry, clock};
use sim_core::{Content, Event, Id, Minute};

/// The newest matches a search shows; the count stays exact.
pub const SHOWN: usize = 60;
/// Effects listed under one event.
pub const EFFECTS: usize = 12;
/// How far a cause chain is walked back.
pub const CHAIN: usize = 24;

/// One recorded event as search and cause pages read it: the kernel's event
/// without its payload.
#[derive(Clone, Debug, PartialEq)]
pub struct Logged {
    pub id: u64,
    pub time: Minute,
    pub actor: Id,
    pub peer: Option<Id>,
    pub room: Id,
    pub system: String,
    pub kind: String,
    /// The event's own wording, first clause only.
    pub detail: String,
    pub parents: Vec<u64>,
}
impl Logged {
    pub fn of(e: &Event) -> Self {
        Self {
            id: e.id,
            time: e.time,
            actor: e.actor,
            peer: e.peer,
            room: e.room,
            system: e.system.clone(),
            kind: e.kind.clone(),
            detail: first_clause(&e.detail),
            parents: e.parents.clone(),
        }
    }
}

fn first_clause(s: &str) -> String {
    s.split('|').next().unwrap_or("").trim().to_string()
}

/// What the observer is looking for. Days are 0-based, inclusive.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub text: String,
    pub from_day: Option<u64>,
    pub to_day: Option<u64>,
}
impl Query {
    pub fn is_blank(&self) -> bool {
        self.text.trim().is_empty() && !self.timed()
    }
    pub fn timed(&self) -> bool {
        self.from_day.is_some() || self.to_day.is_some()
    }
    pub fn reset(&mut self) {
        *self = Query::default();
    }
    pub fn reset_time(&mut self) {
        self.from_day = None;
        self.to_day = None;
    }
    fn in_time(&self, t: Minute) -> bool {
        let d = t / DAY;
        self.from_day.is_none_or(|f| d >= f) && self.to_day.is_none_or(|l| d <= l)
    }
    /// "between day 3 and day 5", for the result line. 1-based like the clock.
    pub fn span(&self) -> Option<String> {
        Some(match (self.from_day, self.to_day) {
            (None, None) => return None,
            (Some(f), Some(l)) if f == l => format!("on day {}", f + 1),
            (Some(f), Some(l)) => format!("between day {} and day {}", f + 1, l + 1),
            (Some(f), None) => format!("from day {} on", f + 1),
            (None, Some(l)) => format!("up to day {}", l + 1),
        })
    }
}

/// One found event, with everything a row needs.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub event: u64,
    pub time: Minute,
    pub actor: Id,
    pub peer: Option<Id>,
    pub room: Id,
    /// The chronicle's sentence when it remembered this, else the event's wording.
    pub text: String,
    /// The recorded system and kind, e.g. "harbor-help/asked".
    pub what: Option<String>,
    /// Whether the chronicle remembered it as a moment.
    pub moment: bool,
    /// Whether its causes and effects are still in the record.
    pub traced: bool,
}
impl Hit {
    fn of_log(l: &Logged) -> Self {
        Self {
            event: l.id,
            time: l.time,
            actor: l.actor,
            peer: l.peer,
            room: l.room,
            text: if l.detail.is_empty() {
                plain(&l.system, &l.kind)
            } else {
                l.detail.clone()
            },
            what: Some(format!("{}/{}", l.system, l.kind)),
            moment: false,
            traced: true,
        }
    }
    fn of_moment(e: &Entry) -> Self {
        Self {
            event: e.event,
            time: e.time,
            actor: e.actor,
            peer: e.peer,
            room: e.room,
            text: e.sentence.clone(),
            what: None,
            moment: true,
            traced: false,
        }
    }
}

/// "harbor help · asked": a recorded kind in words.
pub fn plain(system: &str, kind: &str) -> String {
    format!(
        "{} · {}",
        system.replace(['-', '_'], " "),
        kind.replace(['-', '_'], " ")
    )
}

/// The result of a search.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// Newest first, at most [`SHOWN`].
    pub hits: Vec<Hit>,
    /// Every match, before the cap.
    pub total: usize,
    /// The earliest minute anything searched was recorded at.
    pub since: Option<Minute>,
}

/// Every kept record, read together: the book's copy of the event ring, any
/// newer event in the preview's recent log, and the chronicle's moments. The
/// ring and log carry causes; a moment adds the chronicle's sentence.
pub struct Record<'a> {
    book: &'a Book,
    /// Recent-log events the book does not hold yet, by id.
    extra: Vec<Logged>,
    moments: std::collections::HashMap<u64, &'a Entry>,
}

impl<'a> Record<'a> {
    pub fn new(book: &'a Book, recent: &[Event]) -> Self {
        let mut extra: Vec<Logged> = recent
            .iter()
            .filter(|e| book.logged(e.id).is_none())
            .map(Logged::of)
            .collect();
        extra.sort_by_key(|l| l.id);
        extra.dedup_by_key(|l| l.id);
        Self {
            book,
            extra,
            moments: book.entries().map(|m| (m.event, m)).collect(),
        }
    }

    fn logged(&self, id: u64) -> Option<&Logged> {
        self.book.logged(id).or_else(|| {
            self.extra
                .binary_search_by_key(&id, |l| l.id)
                .ok()
                .map(|i| &self.extra[i])
        })
    }

    fn all_logged(&self) -> impl Iterator<Item = &Logged> {
        self.book.log.iter().chain(&self.extra)
    }

    /// The oldest event id whose causes are still kept.
    pub fn oldest_traced(&self) -> Option<u64> {
        self.all_logged().map(|l| l.id).min()
    }

    pub fn hit(&self, id: u64) -> Option<Hit> {
        let moment = self.moments.get(&id);
        match (self.logged(id), moment) {
            (Some(l), m) => {
                let mut h = Hit::of_log(l);
                if let Some(m) = m {
                    h.text = m.sentence.clone();
                    h.moment = true;
                }
                Some(h)
            }
            (None, Some(m)) => Some(Hit::of_moment(m)),
            (None, None) => None,
        }
    }

    /// Search by resident, place, settlement, activity or phrase. Every word
    /// must appear somewhere in the event; "#123" finds an event by its id.
    pub fn search(&self, d: &Content, q: &Query) -> Found {
        let words: Vec<String> = q.text.split_whitespace().map(str::to_lowercase).collect();
        let id = q
            .text
            .trim()
            .strip_prefix('#')
            .and_then(|n| n.parse::<u64>().ok());
        let since = self
            .all_logged()
            .map(|l| l.time)
            .chain(self.moments.values().map(|m| m.time))
            .min();
        let mut found = Found {
            since,
            ..Found::default()
        };
        if q.is_blank() {
            return found;
        }
        let keep = |event: u64, time: Minute, hay: &dyn Fn() -> String| {
            q.in_time(time)
                && match id {
                    Some(id) => event == id,
                    None => {
                        let hay = hay();
                        words.iter().all(|w| hay.contains(w.as_str()))
                    }
                }
        };
        let mut ids: Vec<u64> = Vec::new();
        for l in self.all_logged() {
            if keep(l.id, l.time, &|| self.haystack(d, l.id)) {
                ids.push(l.id);
            }
        }
        for m in self.moments.values() {
            if self.logged(m.event).is_none()
                && keep(m.event, m.time, &|| self.haystack(d, m.event))
            {
                ids.push(m.event);
            }
        }
        ids.sort_unstable_by(|a, b| b.cmp(a));
        ids.dedup();
        found.total = ids.len();
        found.hits = ids
            .iter()
            .take(SHOWN)
            .filter_map(|i| self.hit(*i))
            .collect();
        found
    }

    fn haystack(&self, d: &Content, id: u64) -> String {
        let name = |i: Id| d.people.get(i).map_or("", |p| p.name.as_str());
        let mut hay = String::new();
        let place = |hay: &mut String, actor: Id, peer: Option<Id>, room: Id| {
            hay.push_str(name(actor));
            hay.push(' ');
            hay.push_str(peer.map_or("", name));
            if let Some(r) = d.rooms.get(room) {
                hay.push(' ');
                hay.push_str(&r.name);
                if let Some(s) = d.settlements.get(d.district(room)) {
                    hay.push(' ');
                    hay.push_str(&s.name);
                }
            }
        };
        if let Some(l) = self.logged(id) {
            place(&mut hay, l.actor, l.peer, l.room);
            hay.push(' ');
            hay.push_str(&plain(&l.system, &l.kind));
            hay.push(' ');
            hay.push_str(&l.detail);
        }
        if let Some(m) = self.moments.get(&id) {
            if hay.is_empty() {
                place(&mut hay, m.actor, m.peer, m.room);
            }
            hay.push(' ');
            hay.push_str(&m.sentence);
            hay.push(' ');
            hay.push_str(&m.detail);
            hay.push(' ');
            hay.push_str(m.mark.word());
        }
        hay.to_lowercase()
    }

    /// What happened to one id: kept with its causes, remembered only as a
    /// moment, or gone (and why).
    pub fn status(&self, id: u64) -> Status {
        if self.logged(id).is_some() {
            Status::Traced
        } else if self.moments.contains_key(&id) {
            Status::MomentOnly
        } else if self.oldest_traced().is_some_and(|o| id < o) {
            Status::Expired
        } else {
            Status::Unknown
        }
    }

    /// The recorded causes of an event, each kept or gone. `None` when the
    /// event's own causes are no longer known.
    pub fn causes(&self, id: u64) -> Option<Vec<Link>> {
        let l = self.logged(id)?;
        Some(l.parents.iter().map(|&p| self.link(p)).collect())
    }

    /// The kept events this one led to, oldest first, at most [`EFFECTS`],
    /// with the full count.
    pub fn effects(&self, id: u64) -> (Vec<Hit>, usize) {
        let mut all: Vec<u64> = self
            .all_logged()
            .filter(|l| l.id > id && l.parents.contains(&id))
            .map(|l| l.id)
            .collect();
        all.sort_unstable();
        all.dedup();
        let shown = all
            .iter()
            .take(EFFECTS)
            .filter_map(|c| self.hit(*c))
            .collect();
        (shown, all.len())
    }

    /// Follow the first kept cause back, as the CLI's trace does: the chain
    /// from the earliest kept cause to this event, and whether that earliest
    /// one had a cause that has since left the record.
    pub fn chain(&self, id: u64) -> (Vec<u64>, bool) {
        let mut chain = vec![id];
        let mut lost = false;
        let mut cursor = id;
        while chain.len() < CHAIN {
            let Some(l) = self.logged(cursor) else {
                break;
            };
            let next = l
                .parents
                .iter()
                .copied()
                .find(|p| self.logged(*p).is_some() && !chain.contains(p));
            lost = next.is_none() && l.parents.iter().any(|p| self.logged(*p).is_none());
            match next {
                Some(p) => {
                    chain.push(p);
                    cursor = p;
                }
                None => break,
            }
        }
        chain.reverse();
        (chain, lost)
    }

    fn link(&self, id: u64) -> Link {
        match self.hit(id) {
            Some(h) => Link::Kept(h),
            None => Link::Gone(id, self.status(id)),
        }
    }
}

/// Where an event stands in the record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// In the event record, with its causes.
    Traced,
    /// Remembered by the chronicle, but its causes have left the record.
    MomentOnly,
    /// Older than anything still kept.
    Expired,
    /// Not in anything this window can read.
    Unknown,
}
impl Status {
    /// A plain sentence for an event that cannot be opened in full.
    pub fn explain(self, oldest: Option<Minute>) -> String {
        let since = oldest.map_or(String::new(), |t| {
            format!(" The record now starts at {}.", clock(t))
        });
        match self {
            Status::Traced => "Its causes and effects are in the record.".into(),
            Status::MomentOnly => format!(
                "The chronicle remembers this moment, but the events around it have \
                 left the record, so its causes can no longer be followed.{since}"
            ),
            Status::Expired => format!(
                "This happened before the oldest event the island still keeps in \
                 detail.{since}"
            ),
            Status::Unknown => "This event is not in the record this window can read.".into(),
        }
    }
}

/// A cause: a kept event or a gap in the record.
#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    Kept(Hit),
    Gone(u64, Status),
}

/// Who and where, in words, for a result row.
pub fn who_and_where(d: &Content, h: &Hit) -> String {
    let name = |i: Id| d.people.get(i).map(|p| p.name.as_str());
    let mut who = name(h.actor).unwrap_or("someone").to_string();
    if let Some(p) = h.peer.filter(|p| *p != h.actor).and_then(name) {
        who = format!("{who} with {p}");
    }
    match d.rooms.get(h.room) {
        Some(r) => format!("{who} · {}", r.name),
        None => who,
    }
}

/// The time a search reaches back to, said plainly.
pub fn reach(found: &Found) -> String {
    match found.since {
        Some(t) => format!("The island's kept history reaches back to {}.", clock(t)),
        None => "Nothing has been recorded yet.".into(),
    }
}

/// An honest line for a search with no matches.
pub fn nothing(q: &Query, found: &Found) -> String {
    let what = q.text.trim();
    let mut s = if what.is_empty() {
        "Nothing was recorded".to_string()
    } else {
        format!("Nothing in the kept history mentions “{what}”")
    };
    if let Some(span) = q.span() {
        s.push(' ');
        s.push_str(&span);
    }
    s.push('.');
    s.push(' ');
    s.push_str(&reach(found));
    if q.timed() {
        s.push_str(" Try a wider time range, or reset it.");
    } else if !what.is_empty() {
        s.push_str(" Try a resident's or place's name, or a single word.");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{Sim, VILLAGE};

    fn island(days: u64) -> Sim {
        let mut s = Sim::new(42, VILLAGE);
        s.advance(days * DAY + 600);
        s
    }
    fn recent(s: &Sim) -> Vec<Event> {
        s.state().events.iter().rev().take(384).cloned().collect()
    }

    #[test]
    fn chronicle_search_matches_names_places_and_wording() {
        let s = island(2);
        let book = Book::read(&s);
        let ev = recent(&s);
        let rec = Record::new(&book, &ev);
        let d = &s.state().data;
        // A resident's name, in any case, finds the events they were part of.
        let who = ev[0].actor;
        let name = d.people[who].name.clone();
        let found = rec.search(
            d,
            &Query {
                text: name.to_uppercase(),
                ..Query::default()
            },
        );
        assert!(found.total > 0);
        assert!(found.hits.len() <= SHOWN && found.hits.len() <= found.total);
        assert!(found.hits.iter().any(|h| h.event == ev[0].id) || found.total > SHOWN);
        for h in &found.hits {
            assert!(
                rec.haystack(d, h.event).contains(&name.to_lowercase()),
                "{h:?}"
            );
        }
        let theirs = book
            .log
            .iter()
            .filter(|l| l.actor == who || l.peer == Some(who))
            .count();
        assert!(
            found.total >= theirs,
            "every event they were part of is found"
        );
        assert!(
            found.hits.windows(2).all(|w| w[0].event > w[1].event),
            "newest first"
        );
        // A place's name finds events there.
        let room = d.rooms[ev[0].room].name.clone();
        let at = rec.search(
            d,
            &Query {
                text: room.clone(),
                ..Query::default()
            },
        );
        assert!(at.hits.iter().any(|h| h.room == ev[0].room));
        // Wording of a remembered moment finds it.
        let m = book.entries().last().expect("a moment after two days");
        let word = m
            .sentence
            .split_whitespace()
            .max_by_key(|w| w.len())
            .unwrap()
            .to_string();
        let said = rec.search(
            d,
            &Query {
                text: word,
                ..Query::default()
            },
        );
        assert!(said.hits.iter().any(|h| h.moment) || said.total > SHOWN);
        // An id still works for those who know it.
        let by_id = rec.search(
            d,
            &Query {
                text: format!("#{}", ev[3].id),
                ..Query::default()
            },
        );
        assert_eq!(by_id.total, 1);
        assert_eq!(by_id.hits[0].event, ev[3].id);
        // A blank query lists nothing; nonsense matches nothing, honestly.
        assert_eq!(rec.search(d, &Query::default()).total, 0);
        let q = Query {
            text: "zzzz-not-an-event".into(),
            ..Query::default()
        };
        let none = rec.search(d, &q);
        assert_eq!(none.total, 0);
        let note = nothing(&q, &none);
        assert!(
            note.contains("zzzz-not-an-event") && note.contains("reaches back"),
            "{note}"
        );
    }

    #[test]
    fn chronicle_search_narrows_by_day_and_resets() {
        let s = island(3);
        let book = Book::read(&s);
        let ev = recent(&s);
        let rec = Record::new(&book, &ev);
        let d = &s.state().data;
        let name = d.people[ev[0].actor].name.clone();
        let mut q = Query {
            text: name,
            ..Query::default()
        };
        let all = rec.search(d, &q);
        q.from_day = Some(2);
        q.to_day = Some(2);
        let day2 = rec.search(d, &q);
        assert!(day2.total > 0 && day2.total < all.total);
        assert!(day2.hits.iter().all(|h| h.time / DAY == 2));
        assert_eq!(q.span().as_deref(), Some("on day 3"));
        // An empty phrase with a time range lists that time.
        let only_day = rec.search(
            d,
            &Query {
                from_day: Some(3),
                ..Query::default()
            },
        );
        assert!(only_day.total > 0 && only_day.hits.iter().all(|h| h.time / DAY >= 3));
        // A range before anything was recorded is explained, not blank.
        q.from_day = Some(90);
        q.to_day = None;
        let late = rec.search(d, &q);
        assert_eq!(late.total, 0);
        assert!(nothing(&q, &late).contains("wider time range"));
        q.reset_time();
        assert_eq!(rec.search(d, &q).total, all.total);
        q.reset();
        assert!(q.is_blank());
    }

    #[test]
    fn chronicle_search_follows_causes_and_effects() {
        let s = island(2);
        let book = Book::read(&s);
        assert!(book.log.len() > 384, "the book reads the whole ring");
        let rec = Record::new(&book, &recent(&s));
        // The newest event with a kept cause.
        let child = book
            .log
            .iter()
            .rev()
            .find(|l| l.parents.iter().any(|p| rec.status(*p) == Status::Traced))
            .expect("some event has a kept cause");
        let causes = rec.causes(child.id).unwrap();
        let parent = causes
            .iter()
            .find_map(|c| match c {
                Link::Kept(h) => Some(h.clone()),
                Link::Gone(..) => None,
            })
            .unwrap();
        assert!(parent.event < child.id && parent.time <= child.time);
        // The parent lists the child among its effects.
        let (effects, n) = rec.effects(parent.event);
        assert!(n >= effects.len());
        assert!(
            effects.iter().any(|h| h.event == child.id) || n > EFFECTS,
            "the effect is listed"
        );
        // The chain ends at the child and runs forward in time.
        let (chain, _) = rec.chain(child.id);
        assert_eq!(chain.last(), Some(&child.id));
        assert!(chain.len() >= 2 && chain.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn chronicle_search_explains_missing_and_expired_events() {
        let mut s = Sim::new(42, VILLAGE);
        // Long enough for the 4096-event ring to roll over.
        while s.state().stats.events < 6000 {
            s.advance(s.state().clock.now + 360);
        }
        let book = Book::read(&s);
        let rec = Record::new(&book, &[]);
        let oldest = rec.oldest_traced().unwrap();
        assert!(oldest > 0);
        assert_eq!(rec.status(0), Status::Expired);
        assert_eq!(rec.status(oldest), Status::Traced);
        assert_eq!(rec.status(u64::MAX), Status::Unknown);
        assert!(rec.causes(0).is_none());
        assert!(
            Status::Expired
                .explain(Some(5))
                .contains("record now starts")
        );
        // An early remembered moment outlives its events: no causes, said so.
        if let Some(m) = book.entries().find(|m| m.event < oldest) {
            assert_eq!(rec.status(m.event), Status::MomentOnly);
            assert!(rec.hit(m.event).is_some_and(|h| h.moment && !h.traced));
        }
        // A cause that left the ring is a gap, not a dead link.
        if let Some(l) = book
            .log
            .iter()
            .find(|l| l.parents.iter().any(|p| *p < oldest))
        {
            let causes = rec.causes(l.id).unwrap();
            assert!(causes.iter().any(|c| matches!(
                c,
                Link::Gone(_, Status::Expired) | Link::Kept(Hit { traced: false, .. })
            )));
        }
    }
}
