// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the driver has written on the map. The land and the roads come printed
//! on it. The names of places go in as they are learned, from a signpost read in
//! passing or by going there. The stops of a journey are theirs to put in, and
//! each is rubbed out on arrival. What there is to find out there, and how to
//! get to it, is for them to work out: nothing they have only seen writes
//! itself down.

use crate::rover::Rover;
use crate::world::World;
use glam::{Vec2, Vec3Swizzles};
use std::collections::BTreeSet;

/// From how far a signpost can be read, m.
const READS: f32 = 9.0;
/// How far outside a place still counts as having seen what it is, m.
const NEARBY: f32 = 12.0;
/// Near enough to a stop to have arrived, m.
const ARRIVED: f32 = 12.0;
/// The most stops in one journey.
pub const STOPS: usize = 8;

#[derive(Clone, Debug, Default, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Atlas {
    /// Places by name.
    known: BTreeSet<String>,
    /// Where to, in the order they were marked.
    pub stops: Vec<Vec2>,
}

impl Atlas {
    pub fn knows(&self, place: &str) -> bool {
        self.known.contains(place)
    }

    /// How much there is on it: it only ever goes up.
    pub fn learned(&self) -> usize {
        self.known.len()
    }

    /// Look about from the rover. Once a second is plenty.
    pub fn look(&mut self, world: &World, rover: &Rover) {
        let here = rover.pos.xz();
        for place in world.places.iter().filter(|p| p.pos.distance(here) < p.radius + NEARBY) {
            self.learn(place.name);
        }
        for sign in world.signs.iter().filter(|s| s.pos.distance(here) < READS) {
            for finger in &sign.fingers {
                self.learn(world.places[finger.place].name);
            }
        }
        self.stops.retain(|s| s.distance(here) >= ARRIVED);
    }

    /// Somebody has put a stop on it for the driver.
    pub(crate) fn mark(&mut self, at: Vec2) {
        if self.stops.len() < STOPS && !self.stops.iter().any(|s| s.distance(at) < ARRIVED) {
            self.stops.push(at);
        }
    }

    fn learn(&mut self, name: &str) {
        if !self.known.contains(name) {
            self.known.insert(name.to_owned());
        }
    }
}
