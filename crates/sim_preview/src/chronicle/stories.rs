//! The Chronicle's stories and social history, read on the simulation thread.
use super::social;
use sim_core::stories::{Stories, Told};
use sim_core::{Id, Minute, Sim};
use std::sync::Arc;

/// How many island stories, and how many stories in all, are published.
pub const ISLAND_LIMIT: usize = 80;
pub const EVERY_LIMIT: usize = 600;

#[derive(Clone, Debug, Default)]
pub struct Tales {
    /// The fullest story of each kind in each week, oldest first.
    pub island: Vec<Told>,
    /// Every story told, oldest first, so a resident's own can be found.
    pub every: Vec<Told>,
    /// The minute reading began: nothing earlier was told.
    pub began: Option<Minute>,
    /// Events the kernel wrote and dropped before they could be read.
    pub missed: u64,
    /// Typed exchange history, kept as the event ring moves on.
    pub(crate) social: Arc<social::Record>,
    /// Current bonds and private knowledge at publication time.
    pub(crate) people: social::People,
}
impl Tales {
    pub fn published(&self) -> impl Iterator<Item = &Told> {
        self.every.iter().rev().chain(self.island.iter().rev())
    }

    /// The stories a resident is part of, oldest first.
    pub fn of_person(&self, who: Id) -> Vec<&Told> {
        self.every.iter().filter(|t| t.involves(who)).collect()
    }
    /// The residents named in any story, most stories first, then by id.
    pub fn storied(&self) -> Vec<(Id, usize)> {
        let mut n = std::collections::BTreeMap::<Id, usize>::new();
        for t in &self.every {
            for &who in &t.people {
                *n.entry(who).or_default() += 1;
            }
        }
        let mut v: Vec<(Id, usize)> = n.into_iter().collect();
        v.sort_by_key(|&(who, n)| (std::cmp::Reverse(n), who));
        v
    }
    /// A note for the day `index` when its record is incomplete.
    pub fn coverage(&self, index: u64) -> Option<String> {
        let mut notes = vec![];
        if let Some(t) = self
            .began
            .filter(|t| t / super::DAY == index && t % super::DAY > 0)
        {
            notes.push(format!(
                "Told only from {}: the earlier hours were not read.",
                super::short(t)
            ));
        }
        if self.missed > 0 {
            notes.push(format!(
                "{} events went by too fast to be read; this account may skip some.",
                self.missed
            ));
        }
        (!notes.is_empty()).then(|| notes.join(" "))
    }
}

pub(crate) struct TaleCache {
    stories: Stories,
    social: Arc<social::Record>,
    seen: u64,
    began: Option<Minute>,
    missed: u64,
    key: Option<(u64, u64)>,
    at: Option<std::time::Instant>,
    tales: Arc<Tales>,
}
impl TaleCache {
    pub(crate) const PACE: std::time::Duration = std::time::Duration::from_millis(500);

    /// Start reading at whatever the event ring still holds.
    pub(crate) fn new(sim: &Sim) -> Self {
        let mut c = Self {
            stories: Stories::default(),
            social: Arc::default(),
            seen: sim.state().stats.events - sim.state().events.len() as u64,
            began: None,
            missed: 0,
            key: None,
            at: None,
            tales: Arc::default(),
        };
        c.absorb(sim);
        c
    }

    pub(crate) fn absorb(&mut self, sim: &Sim) {
        let st = sim.state();
        let fresh = st.stats.events.saturating_sub(self.seen);
        let held = (st.events.len() as u64).min(fresh) as usize;
        self.missed += fresh - held as u64;
        self.seen = st.stats.events;
        for e in st.events.iter().skip(st.events.len() - held) {
            self.began.get_or_insert(e.time);
            self.stories.observe(e);
            social::Record::observe(&mut self.social, e);
        }
    }

    pub(crate) fn get(&mut self, sim: &Sim, running: bool) -> Arc<Tales> {
        // Running, a new simulated hour is news; paused, any new event is.
        let key = (
            sim.state().clock.now / 60,
            if running { 0 } else { sim.state().stats.events },
        );
        let due = !running || self.at.is_none_or(|t| t.elapsed() >= Self::PACE);
        if self.key != Some(key) && due {
            self.tales = Arc::new(self.read(sim));
            self.key = Some(key);
            self.at = Some(std::time::Instant::now());
        }
        self.tales.clone()
    }

    fn read(&self, sim: &Sim) -> Tales {
        Tales {
            island: self.stories.told(sim, None, ISLAND_LIMIT),
            every: self.stories.told(sim, Some(""), EVERY_LIMIT),
            began: self.began,
            missed: self.missed,
            social: self.social.clone(),
            people: social::People::read(sim),
        }
    }
}
