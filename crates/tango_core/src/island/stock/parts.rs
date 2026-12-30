// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the parts for the rover lie (`kit.rs`). What was in the depot all
//! along stands by the wall there. The rest is where somebody left it, and
//! each is somewhere worth the drive with or without it.

use super::*;
use crate::kit::{self, PARTS};
use glam::{Quat, Vec3};

/// By key: across, along, and which way round.
const LEFT: &[(&str, f32, f32, f32)] = &[
    // Below the houses at Crag Foot, where the track gets too steep for two
    // wheels.
    ("front-shafts", 2375.5, 1863.5, 0.7),
    // By the lake in the Kettle, where the last machine that got up there gave
    // out.
    ("hot-motor", 2286.2, 1553.2, 2.1),
    // By the post at the Halfway Hut.
    ("winch-motor", 2800.0, 2068.2, 0.3),
    // Shaken off somebody under the steep bit of the Goat Track.
    ("long-legs", 2722.4, 1967.6, 1.2),
    // On the black sand at Cinder Strand.
    ("balloon-tyres", 2636.0, 600.0, 0.0),
    // Out of the light on Tern Holm. The sand is only bare at low water.
    ("big-pack", 3136.2, 3205.0, 0.9),
];

pub(super) fn things(world: &World) -> Vec<Item> {
    let mut all = Vec::new();
    for part in PARTS {
        let mut it = if let Some(&(_, x, z, yaw)) = LEFT.iter().find(|l| l.0 == part.key) {
            on(world, part.kind, x, z, yaw)
        } else {
            let Some(hall) = world.plots.halls.first() else { continue };
            let (at, yaw) = kit::stand(hall, part);
            let mut it = Item::at(part.kind, Vec3::ZERO, Quat::IDENTITY);
            it.stand(Vec3::new(at.x, hall.floor + it.half.y + 0.002, at.y), Quat::from_rotation_y(yaw));
            it
        };
        it.asleep = true;
        all.push(it.tagged(part.tag));
    }
    all
}
