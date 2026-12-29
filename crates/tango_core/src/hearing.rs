// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What can be heard of a rover, and from where. It is a quiet thing on its
//! own: the motor when it is working, the tyres when it is rolling. A
//! generator (`engine.rs`) is another matter, and carries over half a
//! village. Walls and hills stand in the way of it.
//!
//! Everything with ears asks here: people in the road (`people/notice.rs`),
//! people in bed (`people/racket.rs`), the flock and the otters. For
//! something else loud on the rover, add it to `drones`.

use crate::rover::Rover;
use crate::world::{Look, World};
use glam::{Vec3, Vec3Swizzles};

/// How much of its reach is left through the walls of a house, from inside a
/// workshop, and past a hill or a building.
const HOUSE: f32 = 0.5;
const HALL: f32 = 0.5;
const ROUND: f32 = 0.6;

/// How far off the motor and the tyres can be heard, m.
pub fn rolls(rover: &Rover) -> f32 {
    let pace = rover.vel.length();
    if pace < 0.3 && rover.throttle.abs() < 0.1 { 0.0 } else { 0.2 + 0.7 * pace + 2.0 * rover.throttle.abs() }
}

/// How far off its engine can be heard from where it stands, m.
pub fn drones(world: &World, rover: &Rover) -> f32 {
    let far = rover.engine.carries();
    if far > 0.0 && world.hall_at(rover.pos.xz()).is_some() { far * HALL } else { far }
}

/// Whether the engine can be heard at `ear`, out of doors.
pub fn outside(world: &World, rover: &Rover, ear: Vec3) -> bool {
    let (reach, far) = (drones(world, rover), rover.pos.distance(ear));
    far < reach && (far < reach * ROUND || !hidden(world, ear, rover.pos + Vec3::Y * 0.3))
}

/// And in a house with the windows shut.
pub fn within(world: &World, rover: &Rover, bed: Vec3) -> bool {
    rover.pos.distance(bed) < drones(world, rover) * HOUSE
}

/// Something solid, or the ground itself, between an eye or an ear and a rover.
pub(crate) fn hidden(world: &World, eye: Vec3, at: Vec3) -> bool {
    let steps = (eye.xz().distance(at.xz()) / 0.7).ceil() as usize;
    (1..steps).any(|k| {
        let p = eye.lerp(at, k as f32 / steps as f32);
        world.land_height(p.x, p.z) > p.y
            || world.obstacles_near(p.x, p.z).filter(|ob| !matches!(ob.look, Look::Fence | Look::Porch)).any(|ob| ob.to_local(p).abs().cmplt(ob.half).all())
    })
}
