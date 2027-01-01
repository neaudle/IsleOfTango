// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What people are making out of doors, and where (`makings.rs` is how they get on with it).
//! A plan is only numbers: what stands there from the start, where each piece goes and, if it is
//! somewhere to sit, the seats. Another is another [`Plan`] in `PLANS`, on level ground
//! near the house of whoever's it is, with enough of what it wants lying about in `stock/`.
//!
//! Everything in one is in its own frame: x along it, y up from the ground in the middle.

use super::SEAT;
use crate::cargo::ItemKind;
use crate::people::Put;
use crate::world::{Look, Obstacle, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::FRAC_PI_2;

pub struct Plan {
    /// What it is called. A save finds it by this.
    pub name: &'static str,
    /// The house of whoever's idea it was.
    pub house: &'static str,
    pub at: Vec2,
    /// Radians, as for an obstacle.
    pub yaw: f32,
    pub wants: ItemKind,
    /// Tags of pieces already in place at the start.
    pub(crate) started: &'static [&'static str],
    /// In the order they go on.
    pub pieces: &'static [Piece],
    /// What was there to begin with, for the pieces to lie on: the top of each and its half size.
    pub feet: &'static [(Vec3, Vec3)],
    pub seats: &'static [Seat],
}

pub struct Piece {
    /// The middle of the top of it.
    pub top: Vec3,
    /// Where to stand to nail it down.
    pub from: Vec2,
}

pub struct Seat {
    /// On top of whatever they sit on, and where to stand before stepping over it.
    pub top: Vec3,
    pub from: Vec2,
}

/// The top of the table, and how far out the benches are, m. There has to be room for a tail
/// behind and for knees in front.
pub const TABLE: f32 = SEAT + 0.4;
const OUT: f32 = 0.92;
const BEHIND: f32 = OUT + 0.62;

const fn laid(y: f32, z: f32, from: f32) -> Piece {
    Piece { top: Vec3::new(0.0, y, z), from: Vec2::new(0.0, from) }
}

const fn seat(x: f32, side: f32) -> Seat {
    Seat { top: Vec3::new(x, SEAT, OUT * side), from: Vec2::new(x, BEHIND * side) }
}

const fn picnic_table(name: &'static str, house: &'static str, at: Vec2, started: &'static [&'static str]) -> Plan {
    Plan {
        name, house, at, started,
        yaw: 0.0,
        wants: ItemKind::Timber,
        // The top first, while there is nothing round it to climb over.
        pieces: const { &[laid(TABLE, 0.0, 0.86), laid(TABLE, 0.285, 0.95), laid(TABLE, -0.285, -0.95), laid(SEAT, OUT, OUT + 0.72), laid(SEAT, -OUT, -OUT - 0.72)] },
        feet: &TABLE_FEET,
        seats: const { &[seat(-0.45, -1.0), seat(0.45, 1.0), seat(0.45, -1.0), seat(-0.45, 1.0)] },
    }
}

pub const PLANS: [Plan; 2] = [
    // Somewhere to put a pot down for more than two. One side looks at the bay and the other at
    // whoever is coming along the Quay.
    picnic_table("The Long Table", "Line House", Vec2::new(2541.0, 2498.0), &[]),
    // Tormod is one bench short. Leave the open end facing the pitch.
    picnic_table("Touchline Table", "Lintel House", super::moor::TABLE,
        &["touchline-top", "touchline-edge", "touchline-rim", "touchline-seat"]),
];

const TABLE_FEET: [(Vec3, Vec3); 6] = [
    (Vec3::new(-0.62, TABLE - 0.06, 0.0), Vec3::new(0.05, 0.0, 0.38)),
    (Vec3::new(0.62, TABLE - 0.06, 0.0), Vec3::new(0.05, 0.0, 0.38)),
    (Vec3::new(-0.66, SEAT - 0.06, OUT), Vec3::new(0.12, 0.0, 0.12)),
    (Vec3::new(0.66, SEAT - 0.06, OUT), Vec3::new(0.12, 0.0, 0.12)),
    (Vec3::new(-0.66, SEAT - 0.06, -OUT), Vec3::new(0.12, 0.0, 0.12)),
    (Vec3::new(0.66, SEAT - 0.06, -OUT), Vec3::new(0.12, 0.0, 0.12)),
];

impl Plan {
    /// How everything in it is turned.
    pub fn rot(&self) -> Quat {
        Quat::from_rotation_y(self.yaw)
    }

    /// Where this part of it is on the island.
    pub fn place(&self, world: &World, local: Vec3) -> Vec3 {
        self.at.extend(world.height(self.at.x, self.at.y)).xzy() + self.rot() * local
    }

    pub fn spot(&self, local: Vec2) -> Vec2 {
        self.at + (self.rot() * Vec3::new(local.x, 0.0, local.y)).xz()
    }

    /// Where a piece ends up, and how somebody gets it there.
    pub fn put(&self, world: &World, piece: usize, nails: f32) -> Put {
        let (half, p) = (self.wants.build().0, &self.pieces[piece]);
        let at = self.place(world, p.top - Vec3::Y * half.y);
        Put { at, stand: self.spot(p.from), lie: self.rot() * Quat::from_rotation_y(FRAC_PI_2), fix: nails }
    }

    /// Whose it is, if they are on this island.
    pub fn home(&self, world: &World) -> Option<usize> {
        let plot = world.plots.all.iter().find(|p| p.name == self.house)?;
        world.obstacles.iter().position(|o| o.look == Look::House && o.centre.xz().distance(plot.centre) < 0.5)
    }
}

/// The first bit of `World::made` that is this plan's. Each piece has one.
pub(crate) fn bit(plan: usize) -> usize {
    PLANS[..plan].iter().map(|p| p.pieces.len()).sum()
}

/// What there is of them to walk into: the feet from the start, and each piece once it is on.
pub(super) fn built(world: &World) -> Vec<Obstacle> {
    let mut all = Vec::new();
    for (n, plan) in PLANS.iter().enumerate().filter(|(_, p)| world.plots.all.iter().any(|h| h.name == p.house)) {
        for &(top, half) in plan.feet {
            let top = plan.place(world, top);
            // Down into the ground, whichever way that slopes.
            let deep = (top.y - world.height(top.x, top.z)) * 0.5 + 0.1;
            all.push(Obstacle { look: Look::Making, centre: top - Vec3::Y * deep, half: half.with_y(deep), yaw: plan.yaw, tint: 0 });
        }
        for k in 0..plan.pieces.len() {
            let put = plan.put(world, k, 0.0);
            all.push(Obstacle { look: Look::Making, centre: put.at, half: plan.wants.build().0, yaw: plan.yaw + FRAC_PI_2, tint: (bit(n) + k + 1) as u8 });
        }
    }
    all
}
