// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The workshops' stores. Every workshop draws on the one stock: a part put
//! by in one can be fitted in the other. A part in the stores is nowhere in
//! the world. It becomes a thing again when it goes on the rover.
//!
//! Work off the job boards is paid into the stores book as credit, more for
//! a long haul, a climb, the ferry or the sands, and the credit buys the
//! parts that came over from the mainland. A part is chosen by bolting it on
//! (`game/bench.rs`): that is when it is paid for, once. Everything else that
//! bolts on is found or lent, and free.
//!
//! Cutting the frame to another size is paid for the same way (`weld.rs`).
//!
//! To sell another part, list it in `island/stock/sales.rs` and give its tag
//! a price here.

use crate::board::Job;
use crate::cargo::Item;
use crate::drift::AWAY;
use crate::frame::Cut;
use crate::game::events::StoresEvent::{Bought, Paid};
use crate::game::{Event, Game, TIME_RATE};
use crate::kit::Fitting;
use glam::Vec3Swizzles;
use serde::{Deserialize, Serialize};

/// What the depot asks for a part, by its tag.
pub fn price(tag: &str) -> Option<u32> {
    match tag {
        "kit-pump" => Some(5),
        "kit-gauge" => Some(2),
        "kit-survey" => Some(4),
        "kit-rear" => Some(12),
        "kit-motors" => Some(20),
        "kit-manual" => Some(10),
        "kit-auto" => Some(16),
        "kit-field" => Some(12),
        "kit-race" => Some(9),
        "kit-generator" => Some(14),
        "kit-washer" => Some(6),
        "kit-bin" => Some(2),
        _ => None,
    }
}

/// Parts for hauling are only sold at the works across the water.
fn heavy(tag: &str) -> bool {
    matches!(tag, "kit-motors" | "kit-field" | "kit-generator")
}

/// Into the stores, and out of the world.
pub(crate) fn put_away(it: &mut Item) {
    it.stand(AWAY, it.home.1);
    it.carried = true;
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stores {
    pub credit: u32,
    /// Tags of the parts that have been paid for.
    pub bought: Vec<String>,
    /// What a save from when there was a rack to stand parts on has there.
    #[serde(skip_serializing)]
    shelved: Vec<String>,
    /// Nothing is charged for, and the stores are open anywhere: a playtest.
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

    /// Whether this part is in the stores, the driver's own or for sale.
    pub fn in_store(&self, i: usize) -> bool {
        let it = &self.items[i];
        Fitting::of(it.kind).is_some() && it.pos.distance(AWAY) < 1.0
    }

    /// Whether the rover is where the stores can be drawn on.
    pub fn at_stores(&self) -> bool {
        self.stores.on_the_house || self.world.hall_at(self.rover.pos.xz()).is_some()
    }

    /// Whether a part in the stores can be had where the rover is.
    pub(super) fn in_stock(&self, i: usize) -> bool {
        let works = || self.world.hall_at(self.rover.pos.xz()).is_some_and(|h| h.most == Cut::MOST);
        self.in_store(i) && self.at_stores() && (self.owing(i).is_none() || heavy(self.items[i].tag) == works())
    }

    /// Put a part that is off the rover into the stores. False if there are
    /// none here.
    pub(super) fn store(&mut self, i: usize) -> bool {
        let here = self.at_stores();
        if here {
            put_away(&mut self.items[i]);
        }
        here
    }

    /// Every part that is off the rover into the stores (a playtest).
    pub fn store_all(&mut self) {
        for it in self.items.iter_mut().filter(|it| Fitting::of(it.kind).is_some() && !self.kit.wears(it.tag)) {
            put_away(it);
        }
    }

    /// After a load: what is not paid for is in the stores and nowhere else.
    pub(super) fn restock(&mut self) {
        let racked = std::mem::take(&mut self.stores.shelved);
        for i in 0..self.items.len() {
            let tag = self.items[i].tag;
            if Fitting::of(self.items[i].kind).is_none() || self.kit.wears(tag) {
                continue;
            }
            if self.owing(i).is_some() || self.in_store(i) || racked.iter().any(|t| t == tag) {
                put_away(&mut self.items[i]);
            } else {
                self.items[i].carried = false;
            }
        }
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
