//! Simulation entry point and deterministic batch scheduler.
mod access;
mod actions;
mod bootstrap;
mod conditions;
mod content;
mod forecast;
pub mod geography;
mod inventory;
mod knowledge;
mod layout;
mod lod;
mod persistence;
mod planning;
mod production;
mod skills;
mod sky;
mod social;
mod state;
mod tides;
mod walk;
mod weather;
mod wind;

#[cfg(test)]
mod tests;

pub use access::Entry;
pub use conditions::{Precip, Visibility};
pub use content::*;
pub use lod::{ANNEX_M, Detail, Site, SiteKind};
pub use forecast::Forecast;
use layout::Index;
pub use skills::*;
pub use sky::{Daylight, Light, MoonPhase};
pub use state::*;
pub use tides::{SeaState, TideState};
pub use walk::{Leg, Position, Street, Surface, Waypoint};

use Act::*;
use bevy_ecs::prelude::{Component, Entity, Mut, World};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const VILLAGE: usize = 74;
pub type Minute = u64;
pub type Id = usize;
pub fn draw(seed: u64, id: Id, t: Minute) -> u64 {
    let mut x = seed ^ (id as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ t.rotate_left(23);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
#[derive(Default, Clone, Serialize, Deserialize, Debug)]
pub struct Clock {
    pub now: Minute,
    pub queue: BTreeSet<(Minute, Id)>,
}
impl Clock {
    pub fn schedule(&mut self, time: Minute, id: Id) {
        assert!(time > self.now && self.queue.insert((time, id)))
    }
    pub fn next_batch(&mut self, end: Minute) -> Vec<Id> {
        assert!(end >= self.now);
        let mut due = vec![];
        if let Some(&(t, _)) = self.queue.first().filter(|x| x.0 <= end) {
            self.now = t;
            while self.queue.first().is_some_and(|x| x.0 == t) {
                due.push(self.queue.pop_first().unwrap().1)
            }
        } else {
            self.now = end
        }
        due
    }
}
pub struct Sim {
    pub s: State,
    pub drainage: std::sync::Arc<geography::Drainage>,
    /// Regional roads derived from relief; rebuilt on restore, never saved.
    pub network: std::sync::Arc<geography::network::RoadNetwork>,
    fetch: Vec<Option<[u32; 8]>>,
    world: World,
    ids: Vec<Entity>,
    pub present: Vec<BTreeSet<Id>>,
    pub reserved: Vec<usize>,
    ferry_reserved: Vec<usize>,
    pub seats: Vec<usize>,
    pub parallel: bool,
    pub eval_ns: u128,
    pub commit_ns: u128,
}
impl Sim {
    pub fn get(&self, i: Id) -> &Agent {
        self.world.get(self.ids[i]).unwrap()
    }
    fn edit(&mut self, i: Id) -> Mut<'_, Agent> {
        self.world.get_mut(self.ids[i]).unwrap()
    }
    fn log(
        &mut self,
        i: Id,
        system: &str,
        kind: &str,
        peer: Option<Id>,
        detail: String,
        mut parents: Vec<u64>,
    ) -> u64 {
        let room = self.get(i).room;
        let cause = self.get(i).cause;
        let act = self.get(i).act;
        let hobby = self.get(i).hobby;
        let payload = if kind == "complete" {
            Payload::Activity {
                act,
                object: (act == Eat)
                    .then(|| self.s.data.index.counters[room])
                    .flatten(),
                hobby: (act == Personal).then_some(hobby).flatten(),
                precip: self.weather().precip,
            }
        } else {
            Payload::Failure
        };
        if cause > 0 && !parents.contains(&cause) {
            parents.push(cause)
        }
        let s = &mut self.s;
        s.stats.events += 1;
        let id = s.stats.events;
        s.events.push_back(Event {
            payload,
            id,
            time: s.clock.now,
            actor: i,
            room,
            peer,
            kind: kind.into(),
            system: system.into(),
            detail,
            parents,
        });
        if s.events.len() > 4096 {
            s.events.pop_front();
        }
        self.edit(i).cause = id;
        id
    }
    pub fn advance(&mut self, end: u64) {
        while self.s.clock.now < end {
            let batch = self.s.clock.next_batch(end);
            let now = self.s.clock.now;
            self.refresh_supplies(now);
            if batch.is_empty() {
                break;
            }
            for &i in &batch {
                self.finish(i)
            }
            // A day the island slept through settles on the way in: a trade
            // the resident never touched rusters, and the belief in it thins.
            if self.s.clock.now / 1440 > now / 1440 {
                for i in 0..self.s.data.people.len() {
                    for (domain, idle) in self.get(i).idle.into_iter().enumerate() {
                        self.settle(i, domain, idle);
                    }
                }
            }
            let t = std::time::Instant::now();
            let evaluate = |&i: &Id| {
                if let Some(p) = &self.get(i).plan {
                    (p.clone(), String::new())
                } else {
                    self.choose(i)
                }
            };
            let plans: Vec<_> = if self.parallel && batch.len() > 1 {
                batch.par_iter().map(evaluate).collect()
            } else {
                batch.iter().map(evaluate).collect()
            };
            self.eval_ns += t.elapsed().as_nanos();
            let t = std::time::Instant::now();
            for (i, (plan, trace)) in batch.into_iter().zip(plans) {
                self.edit(i).plan = None;
                if !trace.is_empty() {
                    self.s.stats.decisions += 1;
                    self.edit(i).scores = trace;
                    let parents = self.reason(i, &plan);
                    self.log(
                        i,
                        "utility",
                        "choose",
                        plan.peer,
                        format!("{:?} -> {} | {}", plan.act, plan.to, self.get(i).scores),
                        parents,
                    );
                    self.s.events.back_mut().unwrap().payload = Payload::Decision(plan.clone());
                }
                self.run_plan(i, plan)
            }
            self.commit_ns += t.elapsed().as_nanos();
        }
    }
}
