// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The stores book. Work off the job boards is paid into it as credit, more
//! for a long haul, a climb, the ferry or the sands. Nothing is for sale yet:
//! what a rover can be made into is spent here when there is something.

use crate::board::Job;
use crate::game::events::StoresEvent::Paid;
use crate::game::{Event, Game, TIME_RATE};
use glam::Vec3Swizzles;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stores {
    pub credit: u32,
    /// Tags of what errands were about, once they have been paid.
    settled: Vec<String>,
    /// Who is telling the rover what they put in the book, since when
    /// (island seconds), and how much.
    #[serde(skip)]
    told: Option<(usize, f64, u32)>,
}

/// How long they take to say it, s.
const SAYS: f32 = 4.5;
/// How far off somebody still says it, m.
const NEAR: f32 = 20.0;

impl Game {
    /// What a posted job is worth. Known before it is taken on.
    pub fn pay(&self, job: Job) -> u32 {
        let trip = self.trip(job);
        let extra = if trip.ferry { 3.0 } else { 0.0 } + if trip.tide { 2.0 } else { 0.0 };
        (1.0 + trip.metres / 700.0 + trip.climb / 60.0 + extra).round() as u32
    }

    /// Somebody the rover brought a posted load puts it in the book.
    pub(crate) fn settle_up(&mut self, job: Job, who: usize) {
        self.put_in_book(who, self.pay(job));
    }

    /// Somebody the rover did a good turn puts that much in the book.
    pub(crate) fn put_in_book(&mut self, who: usize, pay: u32) {
        self.stores.credit = self.stores.credit.saturating_add(pay);
        if self.people[who].at().distance(self.rover.pos.xz()) < NEAR {
            self.stores.told = Some((who, self.clock, pay));
        }
        self.events.push(Event::Stores(Paid(who, pay)));
    }

    /// Once a second: errands that have been seen to are paid.
    pub(super) fn mind_stores(&mut self) {
        for k in 0..self.errands.len() {
            let e = &self.errands[k];
            let tag = self.items[e.item].tag;
            if e.sign.is_some() && e.delivered.is_some() && !self.stores.settled.iter().any(|t| t == tag) {
                let who = e.who;
                self.stores.settled.push(tag.to_string());
                self.settle_up(Job::Errand(k), who);
            }
        }
    }

    /// How much somebody is telling the rover they put in the book, how long
    /// they have been saying it and how long it takes, s.
    pub(crate) fn telling(&self, who: usize) -> Option<(u32, f32, f32)> {
        let (p, since, pay) = self.stores.told?;
        let t = ((self.clock - since) / TIME_RATE) as f32;
        (p == who && (0.0..SAYS).contains(&t)).then_some((pay, t, SAYS))
    }
}
