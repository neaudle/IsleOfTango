// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sea otters that raft in the crook of the bay.
//!
//! They lie on their backs in the kelp, asleep or seeing to their fur, and
//! go down for something to eat and bring it up to eat off their chests.
//! Anything that comes at them fast or goes in the water after them sends the
//! lot under, to come up further out with their heads high.
//!
//! They are wild. Nobody keeps them, and nothing they do is for the driver.

use crate::people::heading_to;
use crate::rover::Rover;
use crate::world::World;
use glam::{Vec2, Vec3, Vec3Swizzles};

pub const COVE: &str = "Raft Cove";
/// The sand above the raft, and the way down the beach from it is south.
pub const BEACH: Vec2 = Vec2::new(2744.0, 2497.0);
/// How far out from the edge of high water the middle of the raft lies, m.
/// The lowest tide still leaves them a metre to dive in.
const OUT: f32 = 12.0;
/// Closing on them faster than this, m/s, from nearer than this, m, is alarming.
const FAST: f32 = 2.6;
const HEARD: f32 = 24.0;

/// The water they use.
#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Cove {
    /// The water's edge, straight down the beach.
    pub shore: Vec2,
    pub middle: Vec2,
    pub level: f32,
    /// Mats of kelp on the surface: middle and radius.
    pub kelp: Vec<(Vec2, f32)>,
}

impl Cove {
    /// Where it is, if this is the island that has one.
    pub fn find(world: &World) -> Option<Cove> {
        world.place_named(COVE)?;
        let depth = |p: Vec2| -world.height(p.x, p.y);
        let shore = (0..400).map(|k| BEACH + Vec2::Y * (k as f32 * 0.1 - 10.0)).find(|p| depth(*p) > 0.0)?;
        let middle = shore + Vec2::Y * OUT;
        let kelp = [(0.0, 0.0, 2.6), (-3.6, 1.4, 1.9), (3.4, -0.6, 2.1), (1.4, 3.4, 2.4), (-2.2, 4.8, 1.7), (6.6, 2.6, 1.6), (-6.8, 0.2, 1.4), (5.2, 6.0, 1.9)]
            .into_iter()
            .map(|(x, z, r)| (middle + Vec2::new(x, z), r))
            .collect();
        Some(Cove { shore, middle, level: world.tide(), kelp })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Doing {
    /// On its back in the weed, paws up out of the cold.
    Resting,
    /// Rolling over and over, seeing to its fur.
    Rolling,
    /// Under, after something to eat or away from something.
    Diving,
    /// On its back with a sea urchin on its chest.
    Eating,
    /// On its way home along the top.
    Swimming,
    /// Upright in the water, head and shoulders out, staring.
    Watching,
}

#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Otter {
    pub pos: Vec2,
    /// Radians clockwise from north, like everything else.
    pub heading: f32,
    pub doing: Doing,
    /// Seconds left of that.
    left: f32,
    /// 1 is a full-grown one.
    pub size: f32,
    /// A pup lies along her chest.
    pub pup: bool,
    home: Vec2,
    to: Vec2,
    /// It was frightened under: it comes up looking for whatever did it.
    wary: bool,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[derive(Clone)]
pub struct Otters {
    pub cove: Cove,
    pub all: Vec<Otter>,
    seed: u32,
}

impl Otters {
    pub fn new(world: &World) -> Option<Otters> {
        let cove = Cove::find(world)?;
        // Two and two side by side, a mother by herself, and the young one
        // on the near edge.
        let lie = [(-0.35, 0.2, 0.2, 1.0), (0.4, 0.15, 0.25, 0.94), (3.2, -0.4, 1.3, 0.9), (1.2, 3.6, -0.6, 1.0), (1.95, 3.3, -0.55, 0.92), (-3.4, 0.6, 2.2, 0.78)];
        let all = lie
            .into_iter()
            .enumerate()
            .map(|(i, (x, z, heading, size))| {
                let at = cove.middle + Vec2::new(x, z);
                Otter { pos: at, heading, doing: Doing::Resting, left: 4.0 + 5.0 * i as f32, size, pup: i == 2, home: at, to: at, wary: false }
            })
            .collect();
        Some(Otters { cove, all, seed: 77 })
    }

    pub fn at(&self, i: usize) -> Vec3 {
        let p = self.all[i].pos;
        Vec3::new(p.x, self.cove.level, p.y)
    }

    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.0
    }

    pub fn step(&mut self, world: &World, rover: &Rover, night: bool, dt: f32) {
        self.cove.level = world.tide();
        let rover_at = rover.pos.xz();
        let gap = rover_at.distance(self.cove.middle);
        let pace = rover.vel.xz().length();
        let coming = pace > FAST && gap < HEARD && rover.vel.xz().dot(self.cove.middle - rover_at) > 0.0;
        // In the water with them, not just wet to the hubs.
        let wading = gap < 14.0 && world.tide() > rover.pos.y - 0.05 && pace > 0.3;
        if coming || wading {
            self.scare(rover_at);
        }
        for i in 0..self.all.len() {
            let roll = self.random();
            let long = self.random();
            let o = &mut self.all[i];
            o.left -= dt;
            match o.doing {
                Doing::Resting | Doing::Rolling | Doing::Eating => {
                    if o.left <= 0.0 {
                        (o.doing, o.left) = match o.doing {
                            // Eating leaves crumbs: roll them off.
                            Doing::Eating => (Doing::Rolling, 3.0 + 2.0 * long),
                            Doing::Resting if !night && roll < 0.4 && !o.pup => (Doing::Diving, 5.0 + 4.0 * long),
                            Doing::Resting if !night && roll < 0.75 => (Doing::Rolling, 4.0 + 3.0 * long),
                            _ => (Doing::Resting, 8.0 + 14.0 * long),
                        };
                    }
                }
                Doing::Diving => {
                    o.go(1.6, dt);
                    if o.left <= 0.0 {
                        (o.doing, o.left) = if o.wary { (Doing::Watching, 7.0 + 4.0 * long) } else if o.pos.distance(o.home) > 1.0 { (Doing::Swimming, 40.0) } else { (Doing::Eating, 11.0 + 7.0 * long) };
                    }
                }
                Doing::Swimming => {
                    if o.go(0.9, dt) || o.left <= 0.0 {
                        (o.doing, o.left) = (Doing::Resting, 6.0 + 8.0 * long);
                    }
                }
                Doing::Watching => {
                    o.turn(heading_to(rover_at - o.pos), dt);
                    if o.left <= 0.0 {
                        o.wary = false;
                        o.to = o.home;
                        (o.doing, o.left) = (Doing::Swimming, 40.0);
                    }
                }
            }
        }
    }

    /// Everybody under, and up again further from it.
    fn scare(&mut self, from: Vec2) {
        for i in 0..self.all.len() {
            let (far, turn) = (7.0 + 6.0 * self.random(), self.random() - 0.5);
            let o = &mut self.all[i];
            if o.wary && o.doing == Doing::Diving {
                continue;
            }
            let away = Vec2::from_angle(turn).rotate((o.pos - from).normalize_or(Vec2::Y));
            // Out to sea, never up the beach.
            let away = Vec2::new(away.x, away.y.max(0.35)).normalize();
            o.wary = true;
            // No further out than they can find the way home from.
            let to = o.pos + away * far;
            o.to = o.home + (to - o.home).clamp_length_max(16.0);
            (o.doing, o.left) = (Doing::Diving, 4.0 + 3.0 * turn.abs());
        }
    }
}

impl Otter {
    fn turn(&mut self, to: f32, dt: f32) {
        let off = (to - self.heading + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        self.heading += off.clamp(-3.0 * dt, 3.0 * dt);
    }

    /// Swim for where it is going. True once it is there.
    fn go(&mut self, pace: f32, dt: f32) -> bool {
        let gap = self.to - self.pos;
        if gap.length() < 0.15 {
            return true;
        }
        self.turn(heading_to(gap), dt);
        self.pos += gap.clamp_length_max(pace * dt);
        false
    }
}
