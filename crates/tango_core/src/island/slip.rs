// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where boats are kept: level ground over the beach, with the water straight
//! down the hill from it. What happens to them is in `boats.rs`. Another boat is
//! another [`Berth`], with a `RoadPlan` for it to stand on.

use crate::boats::{BEAM, LONG};
use crate::people::heading_to;
use crate::world::{Look, Obstacle, RoadPlan, Surface, World};
use glam::{Vec2, Vec3, Vec3Swizzles};

/// A boat's own piece of the shore.
pub struct Berth {
    /// The house of whoever's it is.
    pub house: &'static str,
    /// Where it stands when it is ashore.
    pub pad: Vec2,
    /// The way down to the water from there. It lies with its stern that way.
    pub out: Vec2,
    /// Where they take it to fish, straight out over deep water all the way.
    pub ground: Vec2,
}

pub const BERTHS: [Berth; 1] = [
    // Eskil's, just along from the Jetty.
    Berth { house: "Green Boat", pad: Vec2::new(2660.0, 2522.5), out: Vec2::Y, ground: Vec2::new(2712.0, 2612.0) },
];

/// Only as much as it stands on: any wider or longer and its banks reach the heap by
/// the Jetty (`saltgrass::HEAP`), and take that down with them.
pub(super) fn roads() -> Vec<RoadPlan> {
    vec![RoadPlan { name: "Boat Yard", kind: Surface::Gravel, half_width: 2.7, max_grade: 0.02, through: vec![(2657.0, 2522.5), (2665.0, 2522.5)] }]
}

/// The house this belongs to, if it is on this island.
pub fn house(world: &World, berth: &Berth) -> Option<usize> {
    let plot = world.plots.all.iter().find(|p| p.name == berth.house)?;
    world.obstacles.iter().position(|o| o.look == Look::House && o.centre.xz().distance(plot.centre) < 0.5)
}

/// What there is to walk into while each of them is ashore. `tint` is whose.
pub(super) fn built(world: &World) -> Vec<Obstacle> {
    if world.plots.all.is_empty() {
        return Vec::new();
    }
    let hull = |(k, b): (usize, &Berth)| {
        let floor = world.height(b.pad.x, b.pad.y);
        Obstacle { look: Look::Hull, centre: b.pad.extend(floor + 0.35).xzy(), half: Vec3::new(BEAM - 0.08, 0.45, LONG - 0.1), yaw: -heading_to(-b.out), tint: k as u8 }
    };
    BERTHS.iter().enumerate().map(hull).collect()
}
