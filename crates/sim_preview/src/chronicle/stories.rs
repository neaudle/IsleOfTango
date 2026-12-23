//! The Chronicle's Stories and a resident's own days, read on the simulation
//! thread from the same folds the CLI uses: `sim_core::stories::Stories`
//! (`--stories`) and `sim_core::narrative::Lives` (`--follow`).
//!
//! [`TaleCache`] reads every new event once, as the island runs, so a story
//! or a day survives the kernel's event ring moving on. It publishes a shared
//! [`Tales`] at most once per simulated hour while the island runs (always
//! when paused, or when the observer asks for another resident's days), so a
//! rendered frame never re-tells anything.
use super::social;
use sim_core::narrative::{Day, Lives};
use sim_core::stories::{Stories, Told};
use sim_core::{Id, Minute, Sim};
use std::sync::Arc;

/// How many island stories, and how many stories in all, are published.
pub const ISLAND_LIMIT: usize = 80;
pub const EVERY_LIMIT: usize = 600;

/// One resident's kept days, oldest first.
#[derive(Clone, Debug, PartialEq)]
pub struct Life {
    pub who: Id,
    pub days: Vec<Day>,
}
impl Life {
    pub fn day(&self, index: u64) -> Option<&Day> {
        self.days.iter().find(|d| d.index == index)
    }
}

/// The Chronicle’s Stories, resident days and People snapshot.
#[derive(Clone, Debug, Default)]
pub struct Tales {
    pub(crate) logbook: Arc<super::logbook::Logbook>,
    /// The fullest story of each kind in each week, as `--stories` prints
    /// them, oldest first.
    pub island: Vec<Told>,
    /// Every story told, oldest first, so a resident's own can be found.
    pub every: Vec<Told>,
    /// The resident whose days were asked for.
    pub life: Option<Life>,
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

    pub fn about_event(&self, event: &sim_core::Event) -> Option<&Told> {
        let category = match (&event.payload, event.system.as_str(), event.kind.as_str()) {
            (sim_core::Payload::Weather { .. }, _, _) => Some("Storms"),
            (_, "social", "feud" | "mend") => Some("Feuds"),
            _ => None,
        };
        self.published()
            .filter(|t| {
                category.is_none_or(|kind| kind == t.category) && t.cited.contains(&event.id)
            })
            .max_by_key(|t| (t.opening == event.id, t.last == event.id, t.last))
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

/// The CLI counts days from 0 and the Chronicle from 1: renumber each whole
/// "day N" in a told story so it matches the pages around it. Display only.
pub fn one_based(story: &str) -> String {
    let mut out = String::with_capacity(story.len());
    let mut rest = story;
    while let Some(i) = [rest.find("day "), rest.find("Day ")]
        .into_iter()
        .flatten()
        .min()
    {
        let word = !rest[..i]
            .chars()
            .next_back()
            .is_some_and(char::is_alphabetic);
        let (head, tail) = rest.split_at(i + 4);
        out.push_str(head);
        let digits = tail.chars().take_while(char::is_ascii_digit).count();
        match tail[..digits].parse::<u64>() {
            Ok(n) if word => {
                out.push_str(&(n + 1).to_string());
                rest = &tail[digits..];
            }
            _ => rest = tail,
        }
    }
    out.push_str(rest);
    out
}

/// Folds every event into the stories and residents' days, and rebuilds the
/// published [`Tales`] only when something can have changed.
pub(crate) struct TaleCache {
    stories: Stories,
    logbook: Arc<super::logbook::Logbook>,
    physical: super::logbook::Reader,
    social: Arc<social::Record>,
    seen: u64,
    lives: Lives,
    /// Whose days to publish.
    pub(crate) life_of: Option<Id>,
    key: Option<(u64, u64, Option<Id>)>,
    at: Option<std::time::Instant>,
    tales: Arc<Tales>,
}
impl TaleCache {
    pub(crate) const PACE: std::time::Duration = std::time::Duration::from_millis(500);

    /// Start reading at whatever the event ring still holds.
    pub(crate) fn new(sim: &Sim) -> Self {
        let mut c = Self {
            stories: Stories::default(),
            logbook: Arc::default(),
            physical: super::logbook::Reader::default(),
            social: Arc::default(),
            seen: sim.state().stats.events - sim.state().events.len() as u64,
            lives: Lives::new(sim),
            life_of: None,
            key: None,
            at: None,
            tales: Arc::default(),
        };
        c.absorb_stories(sim);
        c
    }

    fn absorb_stories(&mut self, sim: &Sim) {
        let st = sim.state();
        let fresh = st.stats.events.saturating_sub(self.seen);
        let held = (st.events.len() as u64).min(fresh) as usize;
        self.seen = st.stats.events;
        for e in st.events.iter().skip(st.events.len() - held) {
            self.stories.observe(sim, e);
            self.physical.observe(&mut self.logbook, sim, e);
            social::Record::observe(&mut self.social, e);
        }
    }

    /// Read every event written since the last call. Call after each advance.
    pub(crate) fn absorb(&mut self, sim: &Sim) {
        self.absorb_stories(sim);
        self.lives.absorb(sim);
    }

    pub(crate) fn get(&mut self, sim: &Sim, running: bool) -> Arc<Tales> {
        // Running, a new simulated hour is news; paused, any new event is.
        let key = (
            sim.state().clock.now / 60,
            if running { 0 } else { sim.state().stats.events },
            self.life_of,
        );
        let asked = self.key.map(|k| k.2) != Some(self.life_of);
        let due = !running || asked || self.at.is_none_or(|t| t.elapsed() >= Self::PACE);
        if self.key != Some(key) && due {
            self.tales = Arc::new(self.read(sim));
            self.key = Some(key);
            self.at = Some(std::time::Instant::now());
        }
        self.tales.clone()
    }

    fn read(&self, sim: &Sim) -> Tales {
        Tales {
            logbook: self.logbook.clone(),
            island: self.stories.told(sim, None, ISLAND_LIMIT),
            every: self.stories.told(sim, Some(""), EVERY_LIMIT),
            life: self.life_of.map(|who| Life {
                who,
                days: self.lives.account(sim, who),
            }),
            began: self.lives.began,
            missed: self.lives.missed,
            social: self.social.clone(),
            people: social::People::read(sim),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::VILLAGE;

    #[test]
    fn news_links_follow_the_recorded_gift() {
        let sim = Sim::new(42, VILLAGE);
        let gift = sim_core::Event {
            outcome: Default::default(),
            payload: sim_core::Payload::Gift {
                giver: 0,
                receiver: 1,
                item: 0,
                found: None,
            },
            id: 100,
            time: 3 * super::super::DAY + 600,
            actor: 0,
            room: 0,
            peer: Some(1),
            kind: "gift".into(),
            detail: String::new(),
            parents: vec![],
            links: vec![],
            system: "social".into(),
        };
        let mut fold = Stories::default();
        fold.observe(&sim, &gift);
        let tales = Tales {
            every: fold.told(&sim, Some(""), EVERY_LIMIT),
            ..Tales::default()
        };
        let account = tales.about_event(&gift).expect("the published gift");
        assert_eq!(account.category, "Keepsakes");
        assert!(account.involves(0) && account.involves(1));
        assert!(
            tales
                .about_event(&sim_core::Event { id: 101, ..gift })
                .is_none()
        );
    }

    #[test]
    fn resident_life_story_days_are_numbered_as_the_chronicle_numbers_them() {
        assert_eq!(
            one_based("On day 0 at X, a birthday 3. By day 12, Day 9 and 2 days."),
            "On day 1 at X, a birthday 3. By day 13, Day 10 and 2 days."
        );
        assert_eq!(one_based("Today, day x"), "Today, day x");
    }

    #[test]
    fn resident_life_story_preview_matches_the_cli_follow_and_links_real_ids() {
        let mut sim = Sim::new(42, VILLAGE);
        let mut c = TaleCache::new(&sim);
        let mut cli = sim_core::narrative::Follow::of(5);
        let mut seen = 0;
        while sim.state().clock.now < 3 * super::super::DAY {
            sim.advance(sim.state().clock.now + 60);
            let fresh = (sim.state().stats.events - seen) as usize;
            for e in sim.state().events.iter().rev().take(fresh).rev() {
                cli.observe(&sim, e);
            }
            seen = sim.state().stats.events;
            c.absorb(&sim);
        }
        c.life_of = Some(5);
        let t = c.get(&sim, false);
        let life = t.life.as_ref().expect("the asked-for days");
        assert_eq!(life.who, 5);
        assert_eq!(life.days, cli.account(&sim));
        assert_eq!(t.missed, 0);
        let d = &sim.state().data;
        for told in t.island.iter().chain(&t.every) {
            assert!(told.people.iter().all(|&p| p < d.people.len()));
            assert!(told.rooms.iter().all(|&r| r < d.rooms.len()));
            assert!(told.cited.iter().all(|&e| e <= sim.state().stats.events));
            assert!(told.cited.contains(&told.last) || told.category == "Storms");
        }
        // Island stories are among every story told (a debt still owed is
        // told differently when a reader follows one resident).
        assert!(
            t.island
                .iter()
                .filter(|i| i.category != "Still owed")
                .all(|i| t.every.contains(i))
        );
        for (who, n) in t.storied() {
            assert_eq!(t.of_person(who).len(), n);
        }
        // Paused, nothing new: the same published tales.
        assert!(Arc::ptr_eq(&t, &c.get(&sim, false)));
        // Asking for someone else rebuilds at once, even while running.
        c.life_of = Some(6);
        assert_eq!(c.get(&sim, true).life.as_ref().map(|l| l.who), Some(6));
    }
}
