//! What walkers have made of each open-ground line: how worn it is now, and
//! the latest resident who struck out across it or kept to the route instead.
//!
//! The sim records each choice as a `route` event (`open-ground` or
//! `kept-to-route`) with a `Payload::Crossing`. The Frame only carries the
//! newest few hundred events, and a quiet line's last walker scrolls out of
//! that window long before its tread fades, so the tally here is read
//! incrementally from the full event list and kept in the bridge cache.
use sim_core::{Event, Id, Payload, Sim, Surface};

/// Tread at which the sim calls a line a desire path (`TREAD_MAX` in
/// `sim_core::walk::roads`; every pass adds 3, daily fading takes it back).
pub(crate) const DESIRE_TREAD: u8 = 100;

/// How worn an open-ground line looks, read from the tread on its sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Wear {
    /// No live tread: never walked, or faded back into the grass.
    Unworn,
    /// Feet have pressed a line into the grass, not yet a settled path.
    Faint,
    /// Tread at its maximum: a desire path.
    Desire,
}

impl Wear {
    pub(crate) fn of(tread: u8) -> Self {
        match tread {
            0 => Self::Unworn,
            t if t >= DESIRE_TREAD => Self::Desire,
            _ => Self::Faint,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Unworn => "unworn",
            Self::Faint => "faint path",
            Self::Desire => "desire path",
        }
    }
}

/// The surface a whole line shows: its least-trodden section, since a line
/// is only a path where every stretch of it is.
pub(crate) fn line_surface(d: &sim_core::Content, surfaces: &[Surface], c: Id) -> Surface {
    let segments = &d.crossings()[c].segments;
    let mut out = segments
        .first()
        .and_then(|&id| surfaces.get(id).copied())
        .unwrap_or_default();
    for &id in segments {
        if let Some(s) = surfaces.get(id) {
            out.tread = out.tread.min(s.tread);
            out.passes = out.passes.max(s.passes);
        }
    }
    out
}

/// Everyone's choices at one line so far in this run.
#[derive(Clone, Debug, Default)]
pub(crate) struct Choices {
    pub(crate) taken: u32,
    pub(crate) kept: u32,
    pub(crate) last_taken: Option<Event>,
    pub(crate) last_kept: Option<Event>,
}

/// Incremental reader kept across frames in `FrameCache`.
#[derive(Default)]
pub(crate) struct Tally {
    seen: u64,
    lines: Vec<Choices>,
}

impl Tally {
    pub(crate) fn read(&mut self, s: &Sim) -> Vec<Choices> {
        let events = &s.state().events;
        let count = s.state().data.crossings().len();
        // A reload or a fresh run starts the event ids again: start over.
        if self.lines.len() != count || events.back().is_some_and(|e| e.id < self.seen) {
            *self = Self {
                seen: 0,
                lines: vec![Choices::default(); count],
            };
        }
        let start = events.partition_point(|e| e.id <= self.seen);
        for e in events.range(start..) {
            if let Payload::Crossing {
                crossing, taken, ..
            } = e.payload
                && e.system == "route"
                && let Some(line) = self.lines.get_mut(crossing)
            {
                if taken {
                    line.taken += 1;
                    line.last_taken = Some(e.clone());
                } else {
                    line.kept += 1;
                    line.last_kept = Some(e.clone());
                }
            }
        }
        if let Some(e) = events.back() {
            self.seen = self.seen.max(e.id);
        }
        self.lines.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wear_bands_follow_the_tread_the_sim_reports() {
        assert_eq!(Wear::of(0), Wear::Unworn);
        assert_eq!(Wear::of(3), Wear::Faint);
        assert_eq!(Wear::of(99), Wear::Faint);
        assert_eq!(Wear::of(DESIRE_TREAD), Wear::Desire);
    }

    /// Read hour by hour over ordinary days, the tally matches an independent
    /// count of every route choice taken from the event ring each hour, even
    /// once the earliest choices have scrolled out of the ring, and the
    /// summary printed is what the overview lists: each line's wear and the
    /// walkers who took or refused it.
    #[test]
    fn hourly_tally_matches_a_fresh_read_over_ordinary_days() {
        let mut s = Sim::new(42, sim_core::VILLAGE);
        let mut live = Tally::default();
        let lines = s.state().data.crossings().len();
        // Each choice counted once, by event id, as the hours go by.
        let mut counted = vec![(0u32, 0u32); lines];
        let mut seen = 0u64;
        let mut route = 0u32;
        for hour in 1..=24 * 6 {
            s.advance(hour * 60);
            live.read(&s);
            for e in s.state().events.iter().filter(|e| e.id > seen) {
                if let Payload::Crossing {
                    crossing, taken, ..
                } = e.payload
                    && e.system == "route"
                {
                    route += 1;
                    if taken {
                        counted[crossing].0 += 1;
                    } else {
                        counted[crossing].1 += 1;
                    }
                }
            }
            if let Some(e) = s.state().events.back() {
                seen = seen.max(e.id);
            }
        }
        let incremental = live.read(&s);
        assert_eq!(incremental.len(), lines);
        // A fresh read sees only what the ring still holds: never more.
        let fresh = Tally::default().read(&s);
        let d = &s.state().data;
        let mut total = 0;
        for (c, ((a, b), &want)) in incremental.iter().zip(&fresh).zip(&counted).enumerate() {
            assert_eq!((a.taken, a.kept), want, "line {c}");
            assert!(b.taken <= a.taken && b.kept <= a.kept, "line {c}");
            total += a.taken + a.kept;
            let surface = line_surface(d, &s.state().surfaces, c);
            let x = &d.crossings()[c];
            eprintln!(
                "{} <-> {}: {} tread {} passes {}, taken {} kept {}; last kept: {:?}",
                d.rooms[x.a].name,
                d.rooms[x.b].name,
                Wear::of(surface.tread).label(),
                surface.tread,
                surface.passes,
                a.taken,
                a.kept,
                a.last_kept.as_ref().map(|e| &e.detail)
            );
        }
        assert_eq!(total, route, "every route choice is counted once");
    }
}
