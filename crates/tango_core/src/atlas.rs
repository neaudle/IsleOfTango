// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the driver has written on the map. The land and the roads come printed
//! on it. The names of places go in as they are learned, from a signpost read in
//! passing or by going there, a pennant once it has been seen, from however
//! far away, and what a slate by the road asks for once it has been read. The stops of a journey are theirs to put in, and each is rubbed
//! out on arrival. How to get there is for them to work out.

use crate::hearing::hidden;
use crate::rover::Rover;
use crate::world::{Look, World};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::{BTreeMap, BTreeSet};

/// From how far a signpost can be read, m.
const READS: f32 = 9.0;
/// How far outside a place still counts as having seen what it is, m.
const NEARBY: f32 = 12.0;
/// From how far a pennant is made out against the hill, m, and how close is there.
const SPOTS: f32 = 320.0;
const REACHED: f32 = 9.0;
/// From how far chalk on a slate can be read, m.
const LEGIBLE: f32 = 26.0;
/// Near enough to a stop to have arrived, m.
const ARRIVED: f32 = 12.0;
/// The most stops in one journey.
pub const STOPS: usize = 8;

#[derive(Clone, Debug, Default, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Atlas {
    /// Places by name.
    known: BTreeSet<String>,
    /// Pennants seen, by their order on the island, and whether the rover has
    /// been up to them.
    pennants: BTreeMap<usize, bool>,
    /// Slates seen, by which swap it is (`swaps`).
    slates: BTreeSet<usize>,
    /// Which pennant to look for next.
    next: usize,
    /// Where to, in the order they were marked.
    pub stops: Vec<Vec2>,
}

/// The top of every pennant on the island, always in the same order.
pub fn pennants(world: &World) -> impl Iterator<Item = Vec3> {
    world.obstacles.iter().filter(|o| o.look == Look::Pennant).map(|o| o.centre + Vec3::Y * o.half.y)
}

impl Atlas {
    pub fn knows(&self, place: &str) -> bool {
        self.known.contains(place)
    }

    /// How much there is on it: it only ever goes up.
    pub fn learned(&self) -> usize {
        self.known.len() + self.slates.len() + self.pennants.len() + self.pennants.values().filter(|&&been| been).count()
    }

    /// The pennants on it, and whether each has been reached.
    pub fn sighted(&self, world: &World) -> Vec<(Vec3, bool)> {
        pennants(world).enumerate().filter_map(|(k, at)| Some((at, *self.pennants.get(&k)?))).collect()
    }

    /// Whether it says where this swap is, by its place in `swaps::SWAPS`.
    pub fn read(&self, swap: usize) -> bool {
        self.slates.contains(&swap)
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
        for ob in world.obstacles.iter().filter(|o| o.look == Look::Swap) {
            let slate = ob.centre + Vec3::Y;
            if slate.xz().distance(here) < LEGIBLE && !self.read(ob.tint as usize) && !hidden(world, rover.pos + Vec3::Y * 0.8, slate) {
                self.slates.insert(ob.tint as usize);
            }
        }
        // A line of sight over the hills costs something, so one at a time.
        let count = pennants(world).count();
        if count > 0 {
            self.next = (self.next + 1) % count;
        }
        for (k, top) in pennants(world).enumerate() {
            let far = top.xz().distance(here);
            if far < REACHED {
                self.pennants.insert(k, true);
            } else if k == self.next && far < SPOTS && !self.pennants.contains_key(&k) && !hidden(world, rover.pos + Vec3::Y * 0.8, top) {
                self.pennants.insert(k, false);
            }
        }
        self.stops.retain(|s| s.distance(here) >= ARRIVED);
    }

    fn learn(&mut self, name: &str) {
        if !self.known.contains(name) {
            self.known.insert(name.to_owned());
        }
    }
}
