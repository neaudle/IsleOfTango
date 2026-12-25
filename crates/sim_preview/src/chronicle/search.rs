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
use sim_core::causes::Lookup;
pub use sim_core::causes::{Cause, Status};
use sim_core::{Content, Event, Id, Minute};

/// The newest matches a search shows; the count stays exact.
pub const SHOWN: usize = 60;

/// One recorded event as search and cause pages read it: the kernel's own
/// read-only projection (`sim_core::causes::Node`), without the payload.
pub type Logged = sim_core::causes::Node;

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
    pub(crate) fn in_time(&self, t: Minute) -> bool {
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


    pub fn hit(&self, id: u64) -> Option<Hit> {
        let moment = self.moments.get(&id).copied().or_else(|| self.book.moment(id));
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

    /// Full names match together. Other text can match across event fields,
    /// and "#123" finds an event by its id.
    pub fn search(&self, d: &Content, q: &Query) -> Found {
        let words: Vec<String> = q.text.split_whitespace().map(str::to_lowercase).collect();
        let phrase = words.join(" ");
        let full_name = words.len() > 1
            && (d.people.iter().any(|p| p.name.to_lowercase() == phrase)
                || d.rooms.iter().any(|r| r.name.to_lowercase() == phrase)
                || d.settlements
                    .iter()
                    .any(|s| s.name.to_lowercase() == phrase));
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
                        if full_name {
                            hay.contains(&phrase)
                        } else {
                            words.iter().all(|w| hay.contains(w.as_str()))
                        }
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
    /// moment, or gone (and why). The kernel's shared lookup decides.
    pub fn status(&self, id: u64) -> Status {
        Lookup::status(self, id)
    }

    /// The recorded causes of an event, each kept or gone, with the kind of
    /// evidence each is. `None` when the event's own causes are no longer known.
    pub fn causes(&self, id: u64) -> Option<Vec<Link>> {
        Some(
            Lookup::causes(self, id)?
                .into_iter()
                .map(|(c, st)| match self.hit(c.event) {
                    Some(h) => Link::Kept(h, c),
                    None => Link::Gone(c, st),
                })
                .collect(),
        )
    }

    /// The kept events this one led to, oldest first.
    pub fn effects(&self, id: u64) -> Vec<Hit> {
        Lookup::effects(self, id)
            .into_iter()
            .filter_map(|(event, _)| self.hit(event))
            .collect()
    }

    /// The nearest events that led to this one and read as something that
    /// happened, oldest first. The simulation's own bookkeeping between them
    /// (a scored choice, a finished action) is looked through, not listed.
    pub fn told_causes(&self, id: u64) -> Vec<Hit> {
        self.nearest(id, |id| {
            let links = self.causes(id).unwrap_or_default().into_iter();
            links.filter_map(|l| match l {
                Link::Kept(h, _) => Some(h),
                Link::Gone(..) => None,
            }).collect()
        })
    }

    /// The nearest readable events this one led to, oldest first.
    pub fn told_effects(&self, id: u64) -> Vec<Hit> {
        self.nearest(id, |id| self.effects(id))
    }

    fn nearest(&self, id: u64, next: impl Fn(u64) -> Vec<Hit>) -> Vec<Hit> {
        /// Bookkeeping steps looked through, and rows shown, at most.
        const REACH: usize = 48;
        const SHOWN: usize = 6;
        let mut seen = std::collections::HashSet::from([id]);
        let mut open = std::collections::VecDeque::from(next(id));
        let mut out = Vec::new();
        let mut looked = 0;
        while let Some(h) = open.pop_front() {
            if !seen.insert(h.event) {
                continue;
            }
            if readable(&h) {
                out.push(h);
            } else if looked < REACH {
                looked += 1;
                open.extend(next(h.event));
            }
            if out.len() == SHOWN {
                break;
            }
        }
        out.sort_by_key(|h| h.event);
        out
    }
}

/// Whether a found event reads as something that happened on the island,
/// rather than the simulation's own bookkeeping.
pub fn readable(h: &Hit) -> bool {
    const BOOKKEEPING: [&str; 4] = ["activity/", "utility/", "perception/", "route/"];
    h.moment
        || (worded(&h.text)
            && !h.what.as_deref().is_some_and(|w| BOOKKEEPING.iter().any(|s| w.starts_with(s))))
}

/// Whether a recorded line is a sentence of sorts ("parked the shared ATV at
/// Pier walk") and not a bare record ("Wait", "Work -> 42", "request help").
pub fn worded(text: &str) -> bool {
    text.split_whitespace().count() > 2 && !text.contains(" -> ") && !text.contains(" = ")
}

/// The preview's record answers the kernel's one cause lookup, so a cause is
/// kept, remembered or gone by the same rules in every view.
impl Lookup for Record<'_> {
    type Item = Logged;
    fn find(&self, id: u64) -> Option<&Logged> {
        self.logged(id)
    }
    fn kept(&self) -> impl Iterator<Item = &Logged> {
        self.all_logged()
    }
    fn remembered(&self, id: u64) -> bool {
        self.moments.contains_key(&id)
    }
}

/// A cause: a kept event or a gap in the record, with the kind of evidence it is.
#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    Kept(Hit, Cause),
    Gone(Cause, Status),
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
    use super::worded;

    #[test]
    fn bare_records_are_not_sentences() {
        for raw in ["Wait", "Work -> 42", "request help", "Cafe closed = false confidence 71"] {
            assert!(!worded(raw), "{raw}");
        }
        assert!(worded("parked the shared ATV at Pier walk"));
    }
}
