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
    /// Where it goes with an engine on it, if there is anywhere.
    pub over: Option<Landfall>,
    /// Boards already nailed on and how much of the hull has its paint.
    pub(crate) boards: &'static [&'static str],
    pub(crate) paint: f32,
}

/// A place to land on the other side of the sound.
pub struct Landfall {
    pub pad: Vec2,
    pub out: Vec2,
    /// The turns on the way there, clear of rocks and shoals.
    pub by: &'static [Vec2],
}

pub const BERTHS: [Berth; 2] = [
    // Eskil's, just along from the Jetty. Over the sound it is the beach at the foot of the
    // Landing Slip, and west about the skerries.
    Berth {
        house: "Green Boat",
        boards: &[],
        paint: 0.0,
        pad: Vec2::new(2660.0, 2522.5),
        out: Vec2::Y,
        ground: Vec2::new(2712.0, 2612.0),
        over: Some(Landfall { pad: Vec2::new(2959.0, 3569.0), out: Vec2::NEG_Y, by: &[Vec2::new(2700.0, 2600.0), Vec2::new(2800.0, 3000.0), Vec2::new(2885.0, 3430.0), Vec2::new(2945.0, 3500.0)] }),
    },
    // A fishing punt, one short board and the last coat to go.
    Berth {
        house: "Creel House",
        pad: super::moor::BOAT,
        out: Vec2::NEG_Y,
        ground: Vec2::new(2860.0, 3523.0),
        over: None,
        boards: &["creel-port", "creel-bow"],
        paint: 0.84,
    },
];
/// The `tint` of the first of them where it lies on the far side.
pub(crate) const ABROAD: u8 = 8;

/// The engine that came off Eskil's boat: above the sand at the far end of the Strand, where
/// only a machine is going to carry it back from.
pub const ENGINE: &str = "eskils-engine";
pub const ENGINE_AT: Vec2 = Vec2::new(2113.4, 3178.4);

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
    let hull = |pad: Vec2, out: Vec2, tint: u8| {
        let floor = world.height(pad.x, pad.y);
        Obstacle { look: Look::Hull, centre: pad.extend(floor + 0.35).xzy(), half: Vec3::new(BEAM - 0.08, 0.45, LONG - 0.1), yaw: -heading_to(-out), tint }
    };
    let here = BERTHS.iter().zip(0..).map(|(b, k)| hull(b.pad, b.out, k));
    let there = BERTHS.iter().zip(ABROAD..).filter_map(|(b, k)| b.over.as_ref().map(|o| hull(o.pad, o.out, k)));
    here.chain(there).collect()
}
