//! Daily and weekly village summaries, searchable event history and cause chains.
//!
//! Everything here is folded from the kernel's own event stream while it is
//! still in the bounded ring. Nothing is invented: a line in the chronicle is a
//! count or an account drawn from recorded events, with parent IDs for tracing.
use crate::Result;
use sim_core::*;
use std::collections::{BTreeMap, HashMap};

/// What the observer asked the chronicle to do.
#[derive(Default, Clone)]
pub(super) struct Request<'a> {
    pub summary: bool,
    pub stories: bool,
    pub logbook: bool,
    pub social: bool,
    pub follow: Option<&'a str>,
    /// Tell the followed resident's days as a narrative.
    pub narrate: bool,
    pub search: Option<&'a str>,
    pub trace: Option<u64>,
    pub limit: usize,
}
impl Request<'_> {
    pub(super) fn wanted(&self) -> bool {
        self.stories
            || self.narrate
            || self.logbook
            || self.social
            || self.summary
            || self.search.is_some()
            || self.trace.is_some()
    }
}

#[derive(Default, PartialEq, Debug)]
struct Day {
    kinds: BTreeMap<String, u64>,
    acts: BTreeMap<String, u64>,
    people: BTreeMap<Id, u64>,
    kg: u64,
    failures: u64,
    cold: Option<i32>,
    warm: Option<i32>,
    wind: u64,
    wet: bool,
    fog: bool,
}
impl Day {
    fn total(&self) -> u64 {
        self.kinds.values().sum()
    }
    fn fold(&mut self, other: &Day) {
        for (k, v) in &other.kinds {
            *self.kinds.entry(k.clone()).or_default() += v
        }
        for (k, v) in &other.acts {
            *self.acts.entry(k.clone()).or_default() += v
        }
        for (k, v) in &other.people {
            *self.people.entry(*k).or_default() += v
        }
        self.kg += other.kg;
        self.failures += other.failures;
        self.cold = match (self.cold, other.cold) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        self.warm = match (self.warm, other.warm) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        self.wind = self.wind.max(other.wind);
        self.wet |= other.wet;
        self.fog |= other.fog;
    }
}

/// A recorded event kept for search and cause tracing.
pub(super) struct Record {
    id: u64,
    time: Minute,
    actor: Id,
    peer: Option<Id>,
    system: String,
    kind: String,
    detail: String,
    parents: Vec<u64>,
    links: Vec<Cause>,
}
impl Causal for Record {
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

pub(super) struct Chronicle<'a> {
    req: Request<'a>,
    days: BTreeMap<u64, Day>,
    seen: u64,
    /// Only kept when a search or trace needs to look backwards.
    index: HashMap<u64, Record>,
    hits: Vec<u64>,
    hit_total: u64,
    stories: sim_core::stories::Stories,
    logbook: Option<crate::logbook::Logbook>,
    life: Option<narrative::Follow>,
    social: Option<crate::social::Social>,
}

fn clock(t: Minute) -> String {
    format!("day {} {:02}:{:02}", t / 1440 + 1, t % 1440 / 60, t % 60)
}
fn top(map: &BTreeMap<String, u64>, n: usize) -> String {
    let mut v: Vec<_> = map.iter().collect();
    v.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    let text: Vec<_> = v.iter().take(n).map(|(k, c)| format!("{k}={c}")).collect();
    if text.is_empty() {
        "-".into()
    } else {
        text.join(" ")
    }
}

impl<'a> Chronicle<'a> {
    pub(super) fn new(req: Request<'a>) -> Self {
        let logbook = req
            .logbook
            .then(|| crate::logbook::Logbook::new(req.follow, req.limit));
        Self {
            life: req
                .narrate
                .then(|| narrative::Follow::new(req.follow.unwrap_or_default())),
            social: req.social.then(Default::default),
            req,
            logbook,
            days: BTreeMap::new(),
            seen: 0,
            index: HashMap::new(),
            hits: Vec::new(),
            hit_total: 0,
            stories: Default::default(),
        }
    }

    fn name(sim: &Sim, id: Id) -> &str {
        sim.state()
            .data
            .people
            .get(id)
            .map_or("(nobody)", |p| p.name.as_str())
    }

    fn line(sim: &Sim, id: u64, r: &Record) -> String {
        let with = r
            .peer
            .map_or(String::new(), |p| format!(" with {}", Self::name(sim, p)));
        format!(
            "#{id} {} {}{with} [{}/{}] {}",
            clock(r.time),
            Self::name(sim, r.actor),
            r.system,
            r.kind,
            r.detail
        )
    }

    /// Fold every event appended since the previous call. Weather is sampled at
    /// the end of each chunk, so it is a coarse reading, not a daily record.
    pub(super) fn absorb(&mut self, sim: &Sim, prior: u64) -> Result<()> {
        let fresh = sim.state().stats.events - prior;
        if fresh > sim.state().events.len() as u64 {
            return Err("history buffer exceeded".into());
        }
        let needle = self.req.search.map(str::to_lowercase);
        let keep = self.req.trace.is_some() || needle.is_some();
        for e in sim.state().events.iter().rev().take(fresh as usize).rev() {
            if self.req.stories {
                self.stories.observe(sim, e);
            }
            if let Some(logbook) = &mut self.logbook {
                logbook.observe(sim, e);
            }
            if let Some(life) = &mut self.life {
                life.observe(sim, e);
            }
            if let Some(social) = &mut self.social {
                social.observe(e);
            }
            let day = self.days.entry(e.time / 1440).or_default();
            *day.kinds
                .entry(format!("{}/{}", e.system, e.kind))
                .or_default() += 1;
            *day.people.entry(e.actor).or_default() += 1;
            match (e.system.as_str(), e.kind.as_str(), &e.payload) {
                ("activity", "complete", _) => *day.acts.entry(e.detail.clone()).or_default() += 1,
                ("activity", "failed", _) => day.failures += 1,
                ("resources", "harvest", Payload::Harvest { kg, .. }) => day.kg += *kg as u64,
                _ => {}
            }
            if keep {
                let r = Record {
                    id: e.id,
                    time: e.time,
                    actor: e.actor,
                    peer: e.peer,
                    system: e.system.clone(),
                    kind: e.kind.clone(),
                    detail: e.detail.clone(),
                    parents: e.parents.clone(),
                    links: e.links.clone(),
                };
                if let Some(n) = &needle {
                    let hay = format!(
                        "{} {} {} {} {} {} {}",
                        r.system,
                        r.kind,
                        r.detail,
                        Self::name(sim, r.actor),
                        r.peer.map_or("", |i| Self::name(sim, i)),
                        sim.state().data.rooms[e.room].name,
                        sim.state().data.settlements[sim.state().data.district(e.room)].name
                    )
                    .to_lowercase();
                    if hay.contains(n.as_str()) {
                        self.hit_total += 1;
                        // Keep the most recent matches; the count stays exact.
                        self.hits.push(e.id);
                        if self.hits.len() > self.req.limit.max(1) {
                            self.hits.remove(0);
                        }
                    }
                }
                self.index.insert(e.id, r);
            }
        }
        self.seen += fresh;
        let w = sim.weather();
        let day = self
            .days
            .entry(sim.state().clock.now.saturating_sub(1) / 1440)
            .or_default();
        day.cold = Some(day.cold.map_or(w.celsius, |c| c.min(w.celsius)));
        day.warm = Some(day.warm.map_or(w.celsius, |c| c.max(w.celsius)));
        day.wind = day.wind.max(w.wind_kmh);
        day.wet |= w.precip;
        day.fog |= w.fog;
        Ok(())
    }

    fn describe(sim: &Sim, label: &str, d: &Day) {
        let busiest = d
            .people
            .iter()
            .max_by_key(|(id, n)| (**n, std::cmp::Reverse(**id)))
            .map_or("-".to_string(), |(id, n)| {
                format!("{} ({n} events)", Self::name(sim, *id))
            });
        let sky = match (d.cold, d.warm) {
            (Some(c), Some(w)) => format!(
                "{c}..{w}C wind<={}km/h{}{}",
                d.wind,
                if d.wet { " precipitation" } else { " dry" },
                if d.fog { " fog" } else { "" }
            ),
            _ => "unsampled".into(),
        };
        println!(
            "{label}: {} events, {} activities completed, {} failed, {} kg harvested | sky {sky}",
            d.total(),
            d.acts.values().sum::<u64>(),
            d.failures,
            d.kg
        );
        println!("    activities {}", top(&d.acts, 6));
        println!("    busiest {busiest}");
    }

    pub(super) fn report(&self, sim: &Sim) {
        println!(
            "chronicle seed={} events={} days={}",
            sim.state().seed,
            self.seen,
            self.days.len()
        );
        if self.req.stories {
            print!(
                "{}",
                self.stories.render(sim, self.req.follow, self.req.limit)
            );
        }
        if let Some(logbook) = &self.logbook {
            print!("{}", logbook.render());
        }
        if let Some(life) = &self.life {
            print!("{}", life.render(sim));
        }
        if let Some(social) = &self.social {
            print!("{}", social.render(sim, self.req.follow, self.req.limit));
        }
        if self.req.summary || self.req.stories {
            print!("{}", sim.island_chronicle(5));
        }
        if self.req.summary {
            let mut week = Day::default();
            let mut start = None;
            for (d, day) in &self.days {
                Self::describe(sim, &format!("day {}", d + 1), day);
                week.fold(day);
                let first = *start.get_or_insert(*d);
                if (d - first) % 7 == 6 {
                    Self::describe(sim, &format!("week of day {}-{}", first + 1, d + 1), &week);
                    week = Day::default();
                    start = None;
                }
            }
            if let Some(first) = start {
                let last = self.days.keys().next_back().copied().unwrap_or(first);
                Self::describe(
                    sim,
                    &format!("partial week, days {}-{}", first + 1, last + 1),
                    &week,
                );
            }
        }
        if let Some(n) = self.req.search {
            println!(
                "search {n:?}: {} matches, showing the last {}",
                self.hit_total,
                self.hits.len()
            );
            for id in &self.hits {
                println!("  {}", Self::line(sim, *id, &self.index[id]));
            }
        }
        if let Some(id) = self.req.trace {
            self.trace(sim, id)
        }
    }

    /// Follow recorded causes back to the earliest retained one, typed
    /// evidence first, through the kernel's shared lookup.
    fn trace(&self, sim: &Sim, id: u64) {
        if !self.index.contains_key(&id) {
            println!("trace #{id}: no such event in this run");
            return;
        }
        println!("trace #{id}");
        let (chain, lost) = Lookup::chain(self, id);
        for (depth, step) in chain.iter().enumerate() {
            let r = &self.index[step];
            let why = chain
                .get(depth + 1)
                .map(|next| self.index[next].cause(*step).why)
                .filter(|w| w.typed())
                .map_or(String::new(), |w| format!(" [{w:?}]"));
            println!("  {}{}{why}", "  ".repeat(depth), Self::line(sim, *step, r));
        }
        if lost {
            let earliest = &self.index[&chain[0]];
            let gone: Vec<_> = earliest
                .parents
                .iter()
                .filter(|p| !self.index.contains_key(p))
                .collect();
            println!("  (earlier causes {gone:?} predate this run's window)");
        }
        for (c, cause) in Lookup::effects(self, id).into_iter().take(10) {
            let why = if cause.why.typed() {
                format!(" [{:?}]", cause.why)
            } else {
                String::new()
            };
            println!("  caused -> {}{why}", Self::line(sim, c, &self.index[&c]));
        }
    }
}

/// The run's retained records answer the kernel's one cause lookup.
impl Lookup for Chronicle<'_> {
    type Item = Record;
    fn find(&self, id: u64) -> Option<&Record> {
        self.index.get(&id)
    }
    fn kept(&self) -> impl Iterator<Item = &Record> {
        self.index.values()
    }
    fn remembered(&self, _: u64) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::audit_chunk;

    fn chronicle<'a>(seed: u64, minutes: u64, chunk: u64, req: Request<'a>) -> Chronicle<'a> {
        let mut sim = Sim::new(seed, 15);
        let mut c = Chronicle::new(req);
        let mut prior = 0;
        while sim.state().clock.now < minutes {
            sim.advance(minutes.min(sim.state().clock.now + chunk));
            c.absorb(&sim, prior).unwrap();
            prior = sim.state().stats.events;
        }
        assert_eq!(c.seen, sim.state().stats.events);
        c
    }

    #[test]
    fn clock_uses_the_day_number_people_count_from_one() {
        assert_eq!(clock(0), "day 1 00:00");
        assert_eq!(clock(1440), "day 2 00:00");
    }

    #[test]
    fn every_event_lands_in_exactly_one_day() {
        let c = chronicle(
            42,
            3 * 1440,
            audit_chunk(15),
            Request {
                summary: true,
                ..Request::default()
            },
        );
        let total: u64 = c.days.values().map(Day::total).sum();
        assert_eq!(total, c.seen);
        assert!(c.days.len() >= 3);
        let meals: u64 = c
            .days
            .values()
            .map(|d| d.acts.get("Eat").copied().unwrap_or(0))
            .sum();
        assert!(meals > 0);
    }

    #[test]
    fn day_counts_ignore_chunk_size() {
        let r = Request {
            summary: true,
            ..Request::default()
        };
        let a = chronicle(7, 2 * 1440, 1440, r.clone());
        let b = chronicle(7, 2 * 1440, 360, r);
        for (d, day) in &a.days {
            assert_eq!(day.kinds, b.days[d].kinds);
            assert_eq!(day.acts, b.days[d].acts);
            assert_eq!(day.kg, b.days[d].kg);
        }
    }

    #[test]
    fn search_counts_every_match_and_keeps_the_latest() {
        let c = chronicle(
            42,
            2 * 1440,
            audit_chunk(15),
            Request {
                search: Some("eat"),
                limit: 5,
                ..Request::default()
            },
        );
        assert!(c.hit_total > 5);
        assert_eq!(c.hits.len(), 5);
        assert!(c.hits.windows(2).all(|w| w[0] < w[1]));
        let none = chronicle(
            42,
            1440,
            audit_chunk(15),
            Request {
                search: Some("zzzz-not-an-event"),
                limit: 5,
                ..Request::default()
            },
        );
        assert_eq!(none.hit_total, 0);
    }

    #[test]
    fn a_rerouted_meal_traces_to_the_closed_counter_sign() {
        use sim_core::Why;

        let mut sim = Sim::new(42, sim_core::ISLAND);
        let mut report = Chronicle::new(Request {
            trace: Some(0),
            ..Request::default()
        });
        let mut prior = 0;
        while sim.state().clock.now < 3 * 1440 {
            sim.advance((sim.state().clock.now + 15).min(3 * 1440));
            report.absorb(&sim, prior).unwrap();
            prior = sim.state().stats.events;
        }

        let evidence = report.index.iter().any(|(&id, choice)| {
            choice.kind == "choose"
                && choice.detail.starts_with("Eat ->")
                && Lookup::chain(&report, id).0.windows(3).any(|steps| {
                    let [sign, shared, decision] = steps else {
                        return false;
                    };
                    let source = &report.index[sign];
                    let account = &report.index[shared];
                    *decision == id
                        && source.kind == "read sign"
                        && source.detail.contains("the cafe was shut")
                        && account.kind == "share"
                        && account.cause(*sign).why == Why::Witnessed
                        && choice.cause(*shared).why == Why::Talk
                })
        });
        assert!(
            evidence,
            "a meal reroute should trace through a report to the sign"
        );
    }

    #[test]
    fn a_trace_ends_at_an_event_with_no_retained_cause() {
        let probe = chronicle(
            42,
            2 * 1440,
            audit_chunk(15),
            Request {
                trace: Some(0),
                ..Request::default()
            },
        );
        let (&child, rec) = probe
            .index
            .iter()
            .filter(|(_, r)| r.parents.iter().any(|p| probe.index.contains_key(p)))
            .max_by_key(|(id, _)| **id)
            .expect("some event has a recorded cause");
        let parent = rec
            .parents
            .iter()
            .find(|p| probe.index.contains_key(p))
            .unwrap();
        assert!(*parent < child, "a cause precedes its effect");
        assert!(probe.index[parent].time <= rec.time);
    }
}
