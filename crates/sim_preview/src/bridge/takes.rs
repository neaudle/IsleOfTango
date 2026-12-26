//! Takes: the island as it stood at the minute something was said.
//!
//! The simulation thread keeps the whole published frame of a spoken
//! moment, so a story the Chronicle tells later can be shown again where it
//! happened, with everyone who was there, in that hour's light and weather.
//! Nothing here feeds back into the simulation.
use super::Frame;
use sim_core::{Content, Event, Sim};
use std::{
    collections::{BTreeSet, VecDeque},
    sync::{Arc, Mutex},
};

/// One spoken moment: what was said and the island around it.
#[derive(Clone)]
pub struct Take {
    pub event: Event,
    pub frame: Arc<Frame>,
    pub data: Arc<Content>,
    /// The island a little later, at the minute one of them turned to
    /// something else: who walked off and who stayed. None when the two
    /// were still at it a quarter of an hour on, or it was never filmed.
    pub after: Option<Arc<Frame>>,
}

/// How long a spoken moment waits for its people to part.
pub(super) const PARTING_WAIT: u64 = 15;
/// Moments waiting at once for their parting.
const WAITING: usize = 12;

/// A take whose people have not yet turned to anything else.
struct Parting {
    events: Vec<u64>,
    cast: Vec<sim_core::Id>,
    made: u64,
}

/// Everyday asking and thanking is kept this long.
const ROUTINE: usize = 24;
/// Rarer scenes wait this long for a story to claim them.
const SCENES: usize = 48;
/// Takes a told story stands on.
const KEPT: usize = 72;
/// A falling-out and each telling of it wait this long: word takes days
/// to get round before there is an account of it (`stories/word.rs`).
const WORD: usize = 40;
/// A fast run takes at most one scene in this many island minutes.
pub(super) const FAST_GAP: u64 = 30;
/// Given as the gap: film nothing but a falling-out and the tellings of it.
/// Those are a handful a day, and an account of them needs days of them.
pub(super) const WORD_ONLY: u64 = u64::MAX;
/// The game opens with this much of the island's past on film, taken
/// this many island minutes apart at the closest.
pub(super) const OPENING_REACH: u64 = 1440;
pub(super) const OPENING_GAP: u64 = 3;
/// A long skip is filmed only this close to its end.
pub(super) const FAST_REACH: u64 = 2 * 1440;
/// And for word going round, this close.
pub(super) const WORD_REACH: u64 = 7 * 1440;

#[derive(Default)]
pub struct Takes {
    routine: VecDeque<Take>,
    scenes: VecDeque<Take>,
    kept: VecDeque<Take>,
    word: VecDeque<Take>,
}

/// Whether an event is a moment to keep, and if so whether it is the
/// everyday kind (`true`): a favour asked, a cook thanked, a bot let past.
pub(crate) fn take_worthy(e: &Event) -> Option<bool> {
    if e.said.is_empty() {
        // Stories also stand on a few kinds of moment nobody spoke in: the
        // film tells those over the picture of whoever it happened to.
        return match (e.system.as_str(), e.kind.as_str()) {
            ("pastime", "adopted" | "practised")
            | ("romance", _)
            | ("social", "care")
            | ("street", "decorated the bot")
            | ("weather", "damage" | "mutual_aid" | "shelter" | "aftermath")
            | ("welcome", _) => Some(false),
            _ => None,
        };
    }
    Some(match (e.system.as_str(), e.kind.as_str()) {
        ("social", "accepted" | "declined") | ("street", _) => true,
        ("kitchen", "thanked the cook" | "took a bowl" | "carried a bowl" | "bot brought a bowl") => true,
        ("dice cups", "called right") => true,
        _ => false,
    })
}

/// Where a take waits for a story to claim it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ring {
    Routine,
    Scenes,
    Word,
}

/// What the simulation thread remembers between minutes of filming.
#[derive(Default)]
pub(super) struct Filming {
    /// The last event looked at.
    pub seen: u64,
    /// When the last take of a fast run was made.
    last: u64,
    /// Takes still waiting to see how their people parted.
    partings: Vec<Parting>,
}

impl Filming {
    pub(super) fn from(sim: &Sim) -> Self {
        Self { seen: sim.state().events.back().map_or(0, |e| e.id), last: 0, partings: vec![] }
    }

    /// Live the island on to `end` a minute at a time and keep a take of
    /// each minute something worth it was said in. A fast run gives the
    /// `gap` in island minutes it leaves between takes, and keeps only the
    /// rarer scenes, since a take costs as much as several minutes of island.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn advance(
        &mut self,
        sim: &mut Sim,
        end: u64,
        gap: Option<u64>,
        selected: sim_core::Id,
        cache: &mut super::FrameCache,
        claims: &mut crate::occupancy::Claims,
        data: &mut Arc<Content>,
        store: &Mutex<Takes>,
    ) {
        while sim.state().clock.now < end {
            sim.advance(sim.state().clock.now + 1);
            self.part(sim, selected, cache, claims, store);
            let newest = sim.state().events.back().map_or(self.seen, |e| e.id);
            if newest == self.seen {
                continue;
            }
            let now = sim.state().clock.now;
            // The talks in which news of a falling-out was passed on.
            let carried: BTreeSet<u64> = sim
                .state()
                .events
                .iter()
                .rev()
                .take_while(|e| e.id > self.seen)
                .filter(|e| matches!(e.payload, sim_core::Payload::Tell { tale: sim_core::Tale::Quarrel, .. }))
                .filter_map(|e| e.parents.get(1).copied())
                .collect();
            let word = |e: &Event| carried.contains(&e.id) || (e.system == "social" && e.kind == "quarrel");
            let spoken: Vec<(Event, Ring)> = sim
                .state()
                .events
                .iter()
                .rev()
                .take_while(|e| e.id > self.seen)
                .filter_map(|e| {
                    let routine = take_worthy(e)?;
                    Some((e, if word(e) { Ring::Word } else if routine { Ring::Routine } else { Ring::Scenes }))
                })
                .filter(|(_, ring)| {
                    *ring == Ring::Word
                        || gap.is_none_or(|gap| gap != WORD_ONLY && *ring != Ring::Routine && now >= self.last + gap)
                })
                .map(|(e, ring)| (e.clone(), ring))
                .collect();
            self.seen = newest;
            if spoken.is_empty() {
                continue;
            }
            self.last = now;
            let mut f = Frame::read_cached(sim, selected, cache);
            claims.assign(&sim.state().data, &mut f.poses);
            (f.speed, f.resume_speed) = (1, 1);
            f.take_clock = Some(Mutex::new(std::time::Instant::now()));
            f.events.retain(|e| e.time + 30 >= now);
            if data.people.len() != sim.state().data.people.len() {
                *data = Arc::new(sim.state().data.clone());
            }
            let frame = Arc::new(f);
            // Each pair parts in its own time.
            for (event, _) in &spoken {
                let mut cast = vec![event.actor];
                cast.extend(event.peer.filter(|&peer| peer != event.actor));
                match self.partings.iter_mut().find(|p| p.made == now && p.cast == cast) {
                    Some(waiting) => waiting.events.push(event.id),
                    None => self.partings.push(Parting { events: vec![event.id], cast, made: now }),
                }
            }
            if self.partings.len() > WAITING {
                let extra = self.partings.len() - WAITING;
                self.partings.drain(..extra);
            }
            if let Ok(mut store) = store.lock() {
                for (event, ring) in spoken {
                    store.add(Take { event, frame: frame.clone(), data: data.clone(), after: None }, ring);
                }
            }
        }
    }

    /// Film the minute the people of a waiting take part: the first of
    /// them to set off somewhere, or failing that to turn to other work.
    fn part(
        &mut self,
        sim: &Sim,
        selected: sim_core::Id,
        cache: &mut super::FrameCache,
        claims: &mut crate::occupancy::Claims,
        store: &Mutex<Takes>,
    ) {
        if self.partings.is_empty() {
            return;
        }
        let now = sim.state().clock.now;
        let people = sim.state().data.people.len();
        let turned = |p: &Parting, walking: bool| {
            p.cast.iter().any(|&who| {
                who < people && {
                    let a = sim.get(who);
                    a.start > p.made
                        && a.act != sim_core::Act::Talk
                        && (!walking || a.act == sim_core::Act::Travel)
                }
            })
        };
        let mut due = vec![];
        self.partings.retain(|p| {
            let last = now >= p.made + PARTING_WAIT;
            if now > p.made && (turned(p, true) || (last && turned(p, false))) {
                due.extend(p.events.iter().copied());
                false
            } else {
                !last
            }
        });
        if due.is_empty() {
            return;
        }
        let mut f = Frame::read_cached(sim, selected, cache);
        claims.assign(&sim.state().data, &mut f.poses);
        (f.speed, f.resume_speed) = (1, 1);
        f.take_clock = Some(Mutex::new(std::time::Instant::now()));
        f.events.retain(|e| e.time + 30 >= now);
        let frame = Arc::new(f);
        if let Ok(mut store) = store.lock() {
            store.parted(&due, &frame);
        }
    }

    /// The island moved on without being filmed.
    pub(super) fn skipped(&mut self, sim: &Sim) {
        self.seen = sim.state().events.back().map_or(self.seen, |e| e.id);
    }
}

impl Takes {
    pub(super) fn add(&mut self, take: Take, ring: Ring) {
        let (ring, room) = match ring {
            Ring::Routine => (&mut self.routine, ROUTINE),
            Ring::Scenes => (&mut self.scenes, SCENES),
            Ring::Word => (&mut self.word, WORD),
        };
        ring.push_back(take);
        while ring.len() > room {
            ring.pop_front();
        }
    }

    /// Hold on to every take a told story cites.
    pub(super) fn keep(&mut self, cited: &BTreeSet<u64>) {
        for ring in [&mut self.routine, &mut self.scenes, &mut self.word] {
            let mut at = 0;
            while at < ring.len() {
                if cited.contains(&ring[at].event.id) {
                    self.kept.extend(ring.remove(at));
                } else {
                    at += 1;
                }
            }
        }
        self.kept.make_contiguous().sort_by_key(|take| take.event.id);
        while self.kept.len() > KEPT {
            self.kept.pop_front();
        }
    }

    /// The takes of these events have their parting.
    fn parted(&mut self, events: &[u64], after: &Arc<Frame>) {
        for ring in [&mut self.routine, &mut self.scenes, &mut self.word, &mut self.kept] {
            for take in ring.iter_mut().filter(|take| events.contains(&take.event.id)) {
                take.after = Some(after.clone());
            }
        }
    }

    pub fn get(&self, event: u64) -> Option<Take> {
        self.all().find(|take| take.event.id == event).cloned()
    }

    /// The events that can be shown again.
    pub fn filmed(&self) -> BTreeSet<u64> {
        self.all().map(|take| take.event.id).collect()
    }

    fn all(&self) -> impl Iterator<Item = &Take> {
        self.kept.iter().chain(&self.scenes).chain(&self.word).chain(&self.routine)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::Line;

    fn said(base: &Event, id: u64, system: &str, kind: &str) -> Event {
        let mut e = base.clone();
        e.id = id;
        e.system = system.into();
        e.kind = kind.into();
        e.said = vec![Line { who: 0, text: "Well.".into() }];
        e
    }

    #[test]
    fn a_cited_take_outlasts_the_everyday_ones() {
        let feed = crate::bridge::Feed::at(1, 600);
        let base = feed.view.events.first().expect("something has happened").clone();
        let said = |id, system, kind| said(&base, id, system, kind);
        let take = |id, system, kind| Take {
            event: said(id, system, kind),
            frame: feed.view.clone(),
            data: feed.data.clone(),
            after: None,
        };
        let quarrel = said(3, "social", "quarrel");
        assert_eq!(take_worthy(&quarrel), Some(false));
        assert_eq!(take_worthy(&said(4, "social", "accepted")), Some(true));
        let mut quiet = quarrel.clone();
        quiet.said.clear();
        assert_eq!(take_worthy(&quiet), None);

        let mut takes = Takes::default();
        takes.add(take(3, "social", "quarrel"), Ring::Scenes);
        takes.add(take(5, "social", "accepted"), Ring::Routine);
        takes.keep(&BTreeSet::from([5]));
        for id in 10..10 + ROUTINE as u64 + 5 {
            takes.add(take(id, "social", "accepted"), Ring::Routine);
        }
        // The favour a story stands on is still there; the first of the
        // uncited ones has gone, and the quarrel waits in its own ring.
        assert!(takes.get(5).is_some() && takes.get(3).is_some());
        assert!(takes.get(10).is_none());
        assert_eq!(takes.filmed().len(), 2 + ROUTINE);
    }
}
