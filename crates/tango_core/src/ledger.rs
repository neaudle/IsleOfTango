// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What has happened on the island, written down as it happens: who lifted
//! what and where, what fell off on which hill, who set the rover back on
//! its wheels. Nothing is written for the player's benefit and nothing is
//! made up afterwards; looking closely at a person or a thing reads back
//! the lines that concern it.

use crate::roster::Remap;
use serde::{Deserialize, Serialize};

/// One thing that happened. People, things, places and sheep are named by
/// their place in the game's own lists.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Deed {
    /// The rover's claw took hold of a thing.
    Lifted(usize),
    /// A thing came to rest on the rover's rack.
    Stowed(usize),
    /// The claw set a thing down on the ground.
    SetDown(usize),
    /// A thing came off the rack on its own, at this speed in km/h.
    Fell(usize, f32),
    /// A thing was torn out of the claw.
    Slipped(usize),
    /// A thing went into the water and was fished out and put back.
    Fished(usize),
    /// Somebody took a thing into their own hands: who, what.
    Handed(usize, usize),
    /// Somebody set a thing on the depot cooler's rack: who, what.
    Loaded(usize, usize),
    /// The jetty charger gained or lost its battery.
    Cradle(bool),
    /// The work a thing was wanted for is finished: which errand.
    Finished(usize),
    Met(usize),
    /// The rover ran into somebody.
    Bumped(usize),
    /// Somebody set the rover back on its wheels.
    Righted(usize),
    /// Somebody set the depot's cooler back on its wheels.
    SetUp(usize),
    /// Somebody pointed out where a thing belongs: who, what.
    Pointed(usize, usize),
    /// Somebody pointed the way to a place: who, where.
    Directed(usize, usize),
    /// The rover reached a place for the first time.
    Found(usize),
    /// The rover went over.
    Tipped,
    /// A hard knock, km/h.
    Knock(f32),
    Flooded,
    /// Carried back to safe ground.
    Recovered,
    /// The rover crossed on the ferry: landed at the east slip?
    Crossed(bool),
    MetBot,
    MetFlock,
    /// The dark ewe took to following the rover.
    Followed,
    /// The rover walked a strayed sheep back to the others.
    Herded(usize),
    /// Somebody fixed a keepsake to the rover: who.
    Gifted(usize),
    /// The rover went through a board wall: which hole, km/h.
    Broke(usize, f32),
    /// The depot's cooler went through one.
    BotBroke(usize, f32),
    /// Its keeper found out about a hole: who, which.
    Noticed(usize, usize),
    /// Somebody boarded a hole over: who, which.
    Mended(usize, usize),
    /// The rover left a charging post set up like this.
    Tuned(crate::setup::Setup),
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Entry {
    /// Island time, seconds.
    pub t: f64,
    /// Where it happened.
    pub at: [f32; 2],
    pub deed: Deed,
}

/// Where a loose thing was when it was last looked at.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Whereabouts {
    #[default]
    Loose,
    /// In the rover's claw.
    Held,
    /// On the rover's rack.
    Rack,
    /// In somebody's hands, or set down where they wanted it.
    Kept,
}

/// The most the book holds; the oldest lines go first.
const ROOM: usize = 1200;

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Ledger {
    pub entries: Vec<Entry>,
    /// Metres each thing has ridden on the rover.
    #[serde(default)]
    pub rides: Vec<f32>,
    #[serde(default)]
    pub(crate) last: Vec<Whereabouts>,
    /// The rover's odometer when the rides were last brought up to date.
    #[serde(default)]
    pub(crate) odometer: f32,
}

impl Ledger {
    pub fn write(&mut self, t: f64, at: glam::Vec2, deed: Deed) {
        if self.entries.len() >= ROOM {
            self.entries.remove(0);
        }
        self.entries.push(Entry { t, at: at.to_array(), deed });
    }

    /// How many lines of one sort there are.
    pub fn count(&self, which: impl Fn(&Deed) -> bool) -> usize {
        self.entries.iter().filter(|e| which(&e.deed)).count()
    }

    /// After a load: everything the book names, found again where it is
    /// today. A line about somebody or something this island no longer has
    /// is dropped.
    pub(crate) fn fit(&mut self, now: &Remap) {
        self.entries = self.entries.iter().filter_map(|e| Some(Entry { deed: e.deed.moved(now)?, ..*e })).collect();
        self.rides = now.items.carry(&self.rides, 0.0);
        self.last = now.items.carry(&self.last, Whereabouts::Loose);
    }
}

impl Deed {
    /// The same deed, naming everybody and everything by where they are in
    /// today's lists. A new kind of deed that names something is added here.
    fn moved(self, now: &Remap) -> Option<Deed> {
        let person = |i| now.people.get(i);
        let item = |i| now.items.get(i);
        let place = |i| now.places.get(i);
        let hole = |i| now.holes.get(i);
        Some(match self {
            Deed::Lifted(i) => Deed::Lifted(item(i)?),
            Deed::Stowed(i) => Deed::Stowed(item(i)?),
            Deed::SetDown(i) => Deed::SetDown(item(i)?),
            Deed::Fell(i, kmh) => Deed::Fell(item(i)?, kmh),
            Deed::Slipped(i) => Deed::Slipped(item(i)?),
            Deed::Fished(i) => Deed::Fished(item(i)?),
            Deed::Handed(p, i) => Deed::Handed(person(p)?, item(i)?),
            Deed::Loaded(p, i) => Deed::Loaded(person(p)?, item(i)?),
            Deed::Pointed(p, i) => Deed::Pointed(person(p)?, item(i)?),
            Deed::Finished(e) => Deed::Finished(now.errands.get(e)?),
            Deed::Met(p) => Deed::Met(person(p)?),
            Deed::Bumped(p) => Deed::Bumped(person(p)?),
            Deed::Righted(p) => Deed::Righted(person(p)?),
            Deed::SetUp(p) => Deed::SetUp(person(p)?),
            Deed::Gifted(p) => Deed::Gifted(person(p)?),
            Deed::Directed(p, at) => Deed::Directed(person(p)?, place(at)?),
            Deed::Found(at) => Deed::Found(place(at)?),
            Deed::Broke(h, kmh) => Deed::Broke(hole(h)?, kmh),
            Deed::BotBroke(h, kmh) => Deed::BotBroke(hole(h)?, kmh),
            Deed::Noticed(p, h) => Deed::Noticed(person(p)?, hole(h)?),
            Deed::Mended(p, h) => Deed::Mended(person(p)?, hole(h)?),
            // Sheep have no names: a strayed one is counted, not known.
            Deed::Cradle(_)
            | Deed::Tipped
            | Deed::Knock(_)
            | Deed::Flooded
            | Deed::Recovered
            | Deed::Crossed(_)
            | Deed::MetBot
            | Deed::MetFlock
            | Deed::Followed
            | Deed::Herded(_)
            | Deed::Tuned(_) => self,
        })
    }
}
