//! Why one recorded event led to another, and one way for every view to look
//! that up.
//!
//! The kernel's event ring (`State::events`) is the only event log. Each
//! event lists its causes in `parents`; a [`Cause`] in `Event::links` says
//! what kind of evidence a parent is (a witness, an object's custody, a
//! service that stopped, the earlier stage of the same story) and carries the
//! actor, place, thing and minute it stands on. A parent without a link is
//! [`Why::Recorded`]: written before links had kinds, or the actor's own
//! previous step that `Sim::log` adds. Nothing here is inferred from time or
//! category; a link exists only where the writer had the cause's id in hand.
//!
//! [`Lookup`] is the one way to read the record: the kernel answers it from
//! its ring and chronicle (`impl Lookup for Sim`), and Preview answers it from
//! its read-only copy ([`Node`]s), so both say the same thing about a cause
//! that is kept, remembered only as a moment, or gone.
use super::*;

/// The most events the ring keeps; older ones leave it oldest first.
pub const RING: usize = 4096;
/// How far a cause chain is walked back.
pub const CHAIN: usize = 24;

/// What kind of evidence a cause is.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Why {
    /// A recorded parent of no stated kind: older saves, and the actor's own
    /// previous step.
    #[default]
    Recorded,
    /// The previous stage of the same story (a lost thing, a repair).
    Follows,
    /// Someone who saw it gave the evidence (`who`).
    Witnessed,
    /// The move of the thing this stands on (`thing`).
    Custody,
    /// A service stopped at `place`, and this was done because of it.
    Disrupted,
    /// The earlier event this one answers (a thank-you for a hand-back).
    Answers,
    /// The conversation in which it happened.
    Talk,
}
impl Why {
    /// Whether the writer said what the cause is, rather than only that it is one.
    pub fn typed(self) -> bool {
        self != Why::Recorded
    }
    /// How a view introduces the cause: "because someone saw it".
    pub fn phrase(self) -> &'static str {
        match self {
            Why::Recorded => "earlier",
            Why::Follows => "the step before",
            Why::Witnessed => "a witness",
            Why::Custody => "the thing changed hands",
            Why::Disrupted => "a service stopped",
            Why::Answers => "in answer to",
            Why::Talk => "in conversation",
        }
    }
}

/// One cause of an event, as the event's writer knew it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cause {
    pub event: u64,
    pub why: Why,
    /// The resident the evidence stands on (the witness, the operator).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub who: Option<Id>,
    /// The room it stands on (the venue, the dark workshop).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Id>,
    /// The made thing it stands on, by serial.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thing: Option<u32>,
    /// The cause's own minute, filled from the ring when the writer leaves it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Minute>,
}
impl Cause {
    pub fn new(event: u64, why: Why) -> Self {
        Self {
            event,
            why,
            who: None,
            place: None,
            thing: None,
            at: None,
        }
    }
    /// A parent with no link: what the event's `parents` alone say.
    pub fn recorded(event: u64) -> Self {
        Self::new(event, Why::Recorded)
    }
    pub fn who(mut self, who: impl Into<Option<Id>>) -> Self {
        self.who = who.into();
        self
    }
    pub fn place(mut self, place: impl Into<Option<Id>>) -> Self {
        self.place = place.into();
        self
    }
    pub fn thing(mut self, thing: impl Into<Option<u32>>) -> Self {
        self.thing = thing.into();
        self
    }
}

/// Anything that records an event's causes: the kernel's [`Event`] or a
/// view's [`Node`].
pub trait Causal {
    fn id(&self) -> u64;
    fn time(&self) -> Minute;
    fn parents(&self) -> &[u64];
    fn links(&self) -> &[Cause];
    /// The cause `parent` is, typed when the writer said so.
    fn cause(&self, parent: u64) -> Cause {
        self.links()
            .iter()
            .find(|c| c.event == parent)
            .copied()
            .unwrap_or_else(|| Cause::recorded(parent))
    }
    /// Every cause, in the order the parents were written.
    fn causes(&self) -> Vec<Cause> {
        self.parents().iter().map(|&p| self.cause(p)).collect()
    }
}
impl Causal for Event {
    fn id(&self) -> u64 {
        self.id
    }
    fn time(&self) -> Minute {
        self.time
    }
    fn parents(&self) -> &[u64] {
        &self.parents
    }
    fn links(&self) -> &[Cause] {
        &self.links
    }
}

/// A read-only projection of one event for views: the event without its
/// payload, its wording cut to the first clause.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: u64,
    pub time: Minute,
    pub actor: Id,
    pub peer: Option<Id>,
    pub room: Id,
    pub system: String,
    pub kind: String,
    pub detail: String,
    pub parents: Vec<u64>,
    pub links: Vec<Cause>,
}
impl Node {
    pub fn of(e: &Event) -> Self {
        Self {
            id: e.id,
            time: e.time,
            actor: e.actor,
            peer: e.peer,
            room: e.room,
            system: e.system.clone(),
            kind: e.kind.clone(),
            detail: e.detail.split('|').next().unwrap_or("").trim().to_string(),
            parents: e.parents.clone(),
            links: e.links.clone(),
        }
    }
}
impl Causal for Node {
    fn id(&self) -> u64 {
        self.id
    }
    fn time(&self) -> Minute {
        self.time
    }
    fn parents(&self) -> &[u64] {
        &self.parents
    }
    fn links(&self) -> &[Cause] {
        &self.links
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
    /// Not in anything this record holds.
    Unknown,
}
impl Status {
    /// A plain sentence for an event that cannot be opened in full; `oldest`
    /// is the minute the kept record starts at.
    pub fn explain(self, oldest: Option<Minute>) -> String {
        let since = oldest.map_or(String::new(), |t| {
            format!(
                " The record now starts at day {}, {:02}:{:02}.",
                t / 1440 + 1,
                t % 1440 / 60,
                t % 60
            )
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

/// The one lookup every view of causes uses. An implementor says which
/// events it holds in full, which it remembers only as moments, and where its
/// record starts; the walks are shared.
pub trait Lookup {
    type Item: Causal;
    /// A kept event, by id.
    fn find(&self, id: u64) -> Option<&Self::Item>;
    /// Every kept event, in any order.
    fn kept(&self) -> impl Iterator<Item = &Self::Item>;
    /// Whether the chronicle remembers this event as a moment.
    fn remembered(&self, id: u64) -> bool;
    /// The oldest event id still kept in full.
    fn oldest(&self) -> Option<u64> {
        self.kept().map(Causal::id).min()
    }
    fn status(&self, id: u64) -> Status {
        if self.find(id).is_some() {
            Status::Traced
        } else if self.remembered(id) {
            Status::MomentOnly
        } else if self.oldest().is_some_and(|o| id < o) {
            Status::Expired
        } else {
            Status::Unknown
        }
    }
    /// An event's causes and where each stands; `None` when the event's own
    /// causes are no longer known.
    fn causes(&self, id: u64) -> Option<Vec<(Cause, Status)>> {
        let e = self.find(id)?;
        Some(
            e.causes()
                .into_iter()
                .map(|c| (c, self.status(c.event)))
                .collect(),
        )
    }
    /// The kept events that name this one as a cause, oldest first, each
    /// with the cause as it names it.
    fn effects(&self, id: u64) -> Vec<(u64, Cause)> {
        let mut all: Vec<(u64, Cause)> = self
            .kept()
            .filter(|e| e.id() > id && e.parents().contains(&id))
            .map(|e| (e.id(), e.cause(id)))
            .collect();
        all.sort_unstable_by_key(|e| e.0);
        all.dedup_by_key(|e| e.0);
        all
    }
    /// Follow causes back from `id`, preferring typed evidence over a bare
    /// recorded parent: the chain from the earliest kept cause to this event,
    /// and whether that earliest one had a cause that has left the record.
    fn chain(&self, id: u64) -> (Vec<u64>, bool) {
        let mut chain = vec![id];
        let mut lost = false;
        let mut cursor = id;
        while chain.len() < CHAIN {
            let Some(e) = self.find(cursor) else {
                break;
            };
            let open: Vec<Cause> = e
                .causes()
                .into_iter()
                .filter(|c| self.find(c.event).is_some() && !chain.contains(&c.event))
                .collect();
            let next = open
                .iter()
                .find(|c| c.why.typed())
                .or(open.first())
                .map(|c| c.event);
            lost = next.is_none() && e.parents().iter().any(|p| self.find(*p).is_none());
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
}

impl State {
    /// A kept event by id. The ring is in id order, so this is a binary search.
    pub fn event(&self, id: u64) -> Option<&Event> {
        self.events
            .binary_search_by_key(&id, |e| e.id)
            .ok()
            .map(|i| &self.events[i])
    }
}

impl Lookup for Sim {
    type Item = Event;
    fn find(&self, id: u64) -> Option<&Event> {
        self.s.event(id)
    }
    fn kept(&self) -> impl Iterator<Item = &Event> {
        self.s.events.iter()
    }
    fn remembered(&self, id: u64) -> bool {
        self.s
            .history
            .chronicle
            .binary_search_by_key(&id, |m| m.event)
            .is_ok()
    }
    fn oldest(&self) -> Option<u64> {
        self.s.events.front().map(|e| e.id)
    }
}

/// How far back each kept record reaches, and its bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    /// Events in the ring, and the most it keeps.
    pub events: usize,
    pub events_cap: usize,
    /// The oldest event kept in full, and its minute.
    pub oldest_event: Option<(u64, Minute)>,
    /// Moments in the chronicle, and the most it keeps.
    pub moments: usize,
    pub moments_cap: usize,
    /// The oldest remembered moment's minute.
    pub oldest_moment: Option<Minute>,
    /// Events ever logged.
    pub logged: u64,
}
impl Sim {
    /// How much history is kept: what a cause lookup can still answer.
    pub fn reach(&self) -> Reach {
        let h = &self.s.history;
        Reach {
            events: self.s.events.len(),
            events_cap: RING,
            oldest_event: self.s.events.front().map(|e| (e.id, e.time)),
            moments: h.chronicle.len(),
            moments_cap: history::CHRONICLE_CAP,
            oldest_moment: h.chronicle.front().map(|m| m.time),
            logged: self.s.stats.events,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parent_without_a_link_reads_as_recorded_and_a_link_keeps_its_subjects() {
        let c = Cause::new(7, Why::Witnessed).who(3).place(2).thing(11);
        let mut e = shift();
        assert_eq!(e.causes(), vec![Cause::recorded(5)]);
        e.parents.push(7);
        e.links.push(c);
        assert_eq!(e.causes(), vec![Cause::recorded(5), c]);
        assert_eq!(e.cause(7).who, Some(3));
        assert_eq!(Node::of(&e).causes(), e.causes());
    }

    fn shift() -> Event {
        Event {
            payload: Payload::Wage { amount: 0 },
            id: 9,
            time: 100,
            actor: 0,
            room: 0,
            peer: None,
            kind: "shift".into(),
            detail: String::new(),
            parents: vec![5],
            system: "work".into(),
            outcome: Outcome::Fine,
            links: vec![],
        }
    }

    #[test]
    fn the_kernel_lookup_bounds_its_record_and_explains_what_left_it() {
        let mut sim = Sim::new(42, VILLAGE);
        while sim.s.stats.events < RING as u64 + 1500 {
            sim.advance(sim.s.clock.now + 360);
        }
        let r = sim.reach();
        assert_eq!(r.events, RING, "the ring is full and no larger");
        assert!(r.moments <= r.moments_cap);
        let (oldest, oldest_at) = r.oldest_event.unwrap();
        assert_eq!(oldest, r.logged + 1 - RING as u64, "the ring is contiguous");
        assert!(oldest_at <= sim.s.clock.now);
        assert_eq!(sim.status(oldest), Status::Traced);
        assert_eq!(sim.status(oldest - 1), Status::Expired);
        assert_eq!(sim.status(u64::MAX), Status::Unknown);
        assert!(sim.causes(oldest - 1).is_none());
        // Every kept cause and effect agree with each other.
        let newest = sim.s.events.back().unwrap().id;
        for e in sim.s.events.iter().rev().take(400) {
            for (c, st) in sim.causes(e.id).unwrap() {
                assert!(c.event < e.id && c.event <= newest);
                if st == Status::Traced {
                    assert!(sim.effects(c.event).iter().any(|(id, _)| *id == e.id));
                }
            }
            let (chain, _) = sim.chain(e.id);
            assert!(chain.len() <= CHAIN && chain.windows(2).all(|w| w[0] < w[1]));
        }
    }
}
