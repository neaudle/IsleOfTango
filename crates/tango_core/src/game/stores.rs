// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The stores book at the depot. Work off the job boards is paid into it as
//! credit, more for a long haul, a climb, the ferry or the sands, and the
//! credit buys the parts on the counters of the two workshops that came over
//! from the mainland. Everything else that bolts on is found or lent, and free.
//!
//! A part is chosen by bolting it on (`game/bench.rs`): that is when it is
//! paid for, once, and from then on it is the rover's like any other. Until
//! then it can be looked at and carried about, but the spanners will not
//! fit it, and one left lying somewhere goes back overnight.
//!
//! Cutting the frame to another size is paid for the same way (`weld.rs`).
//!
//! To sell another part, give its tag a price here.

use crate::board::Job;
use crate::game::events::StoresEvent::{Bought, Paid};
use crate::game::{DAY, Event, Game, TIME_RATE};
use glam::Vec3Swizzles;
use serde::{Deserialize, Serialize};

/// What the depot asks for a part, by its tag.
pub fn price(tag: &str) -> Option<u32> {
    match tag {
        "kit-pump" => Some(5),
        "kit-gauge" => Some(2),
        "kit-drone" => Some(4),
        "kit-meters" => Some(8),
        "kit-relays" => Some(6),
        "kit-rear" => Some(12),
        "kit-motors" => Some(20),
        "kit-manual" => Some(10),
        "kit-auto" => Some(16),
        "kit-field" => Some(12),
        "kit-race" => Some(9),
        "kit-generator" => Some(14),
        _ => None,
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stores {
    pub credit: u32,
    /// Tags of the parts that have been paid for.
    pub bought: Vec<String>,
    /// Tags of the driver's own parts put by on the rack (`shelves.rs`).
    pub shelved: Vec<String>,
    /// Nothing is charged for: a playtest.
    pub on_the_house: bool,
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
/// An unpaid part this far from where it is sold has been left somewhere, m.
const STRAYED: f32 = 6.0;
const UNSEEN: f32 = 70.0;
/// When it is fetched back, hours of the day.
const NIGHT: std::ops::Range<f64> = 2.0..5.0;

impl Game {
    /// What a posted job is worth. Known before it is taken on.
    pub fn pay(&self, job: Job) -> u32 {
        let trip = self.trip(job);
        let extra = if trip.ferry { 3.0 } else { 0.0 } + if trip.tide { 2.0 } else { 0.0 };
        (1.0 + trip.metres / 700.0 + trip.climb / 60.0 + extra).round() as u32
    }

    /// What has to be paid before this thing can be bolted on.
    pub fn owing(&self, item: usize) -> Option<u32> {
        let tag = self.items[item].tag;
        price(tag).filter(|_| !self.stores.bought.iter().any(|t| t == tag))
    }

    pub(super) fn buy(&mut self, item: usize) {
        let Some(price) = self.owing(item) else { return };
        self.stores.credit = self.stores.credit.saturating_sub(price);
        self.stores.bought.push(self.items[item].tag.to_string());
        self.record(Event::Stores(Bought(item, price)));
    }

    /// Whatever is on the rover has been paid for, or came with it.
    pub(super) fn own_what_is_fitted(&mut self) {
        for tag in &self.kit.fitted {
            if price(tag).is_some() && !self.stores.bought.contains(tag) {
                self.stores.bought.push(tag.clone());
            }
        }
    }

    /// Everything the depot sells is the rover's (tools and tests).
    pub fn own_all(&mut self) {
        let tags = self.items.iter().map(|it| it.tag).filter(|t| price(t).is_some());
        self.stores.bought = tags.map(str::to_string).collect();
        self.stores.on_the_house = true;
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

    /// Once a second: errands that have been seen to are paid, and unpaid
    /// parts left about go home.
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
        if !NIGHT.contains(&(self.clock.rem_euclid(DAY) / 3600.0)) {
            return;
        }
        for i in 0..self.items.len() {
            if self.owing(i).is_none() || self.aboard(i) || self.arm.held.is_some_and(|h| h.item == i) {
                continue;
            }
            let (at, home) = (self.items[i].pos.xz(), self.items[i].home.0.xz());
            let rover = self.rover.pos.xz();
            if at.distance(home) > STRAYED && at.distance(rover) > UNSEEN && home.distance(rover) > UNSEEN {
                self.items[i].send_home();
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
