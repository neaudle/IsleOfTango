//! Search the event stream and trace causes beyond the simulation ring.
use crate::Result;
use sim_core::*;
use std::collections::{HashMap, VecDeque};

#[derive(Default)]
pub(super) struct Request<'a> {
    pub search: Option<&'a str>,
    pub trace: Option<u64>,
    pub limit: usize,
}
impl Request<'_> {
    pub(super) fn wanted(&self) -> bool {
        self.search.is_some() || self.trace.is_some()
    }
}

/// Only retain the printed line and the evidence needed to trace its causes.
pub(super) struct Record {
    id: u64,
    time: Minute,
    line: String,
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

pub(super) struct EventLog<'a> {
    req: Request<'a>,
    // Only tracing needs random access to every event.
    index: HashMap<u64, Record>,
    hits: VecDeque<String>,
    hit_total: u64,
}

fn clock(t: Minute) -> String {
    format!("day {} {:02}:{:02}", t / 1440 + 1, t % 1440 / 60, t % 60)
}

impl<'a> EventLog<'a> {
    pub(super) fn new(req: Request<'a>) -> Self {
        Self {
            req,
            index: HashMap::new(),
            hits: VecDeque::new(),
            hit_total: 0,
        }
    }

    fn name(sim: &Sim, id: Id) -> &str {
        sim.state()
            .data
            .people
            .get(id)
            .map_or("(nobody)", |p| p.name.as_str())
    }

    fn line(sim: &Sim, e: &Event) -> String {
        let with = e.peer
            .map_or(String::new(), |p| format!(" with {}", Self::name(sim, p)));
        format!(
            "#{} {} {}{with} [{}/{}] {}",
            e.id, clock(e.time), Self::name(sim, e.actor), e.system, e.kind, e.detail
        )
    }

    pub(super) fn absorb(&mut self, sim: &Sim, prior: u64) -> Result<()> {
        let fresh = sim.state().stats.events - prior;
        if fresh > sim.state().events.len() as u64 {
            return Err("history buffer exceeded".into());
        }
        let needle = self.req.search.map(str::to_lowercase);
        for e in sim.state().events.iter().rev().take(fresh as usize).rev() {
            if let Some(n) = &needle {
                let data = &sim.state().data;
                let hay = format!(
                    "{} {} {} {} {} {} {}",
                    e.system, e.kind, e.detail, Self::name(sim, e.actor),
                    e.peer.map_or("", |i| Self::name(sim, i)),
                    data.rooms[e.room].name,
                    data.settlements[data.district(e.room)].name
                ).to_lowercase();
                if hay.contains(n) {
                    self.hit_total += 1;
                    self.hits.push_back(Self::line(sim, e));
                    if self.hits.len() > self.req.limit {
                        self.hits.pop_front();
                    }
                }
            }
            if self.req.trace.is_some() {
                self.index.insert(e.id, Record {
                    id: e.id,
                    time: e.time,
                    line: Self::line(sim, e),
                    parents: e.parents.clone(),
                    links: e.links.clone(),
                });
            }
        }
        Ok(())
    }

    pub(super) fn report(&self) {
        if let Some(n) = self.req.search {
            println!(
                "search {n:?}: {} matches, showing the last {}",
                self.hit_total,
                self.hits.len()
            );
            for line in &self.hits {
                println!("  {line}");
            }
        }
        if let Some(id) = self.req.trace {
            self.trace(id)
        }
    }

    fn trace(&self, id: u64) {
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
            println!("  {}{}{why}", "  ".repeat(depth), r.line);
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
            println!("  caused -> {}{why}", self.index[&c].line);
        }
    }
}

/// The run's retained records answer the kernel's one cause lookup.
impl Lookup for EventLog<'_> {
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
