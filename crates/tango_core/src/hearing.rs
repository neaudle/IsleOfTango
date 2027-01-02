// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What can be heard of a rover, and from where. It is a quiet thing: the
//! motor when it is working, the tyres when it is rolling. Unless it has
//! pulsejets on, and they are lit, or a spring leg has just let go.

use crate::rover::Rover;
use crate::world::{Look, Obstacle, World};
use glam::{Vec3, Vec3Swizzles};

/// How far off the motor and the tyres can be heard, m.
pub fn rolls(rover: &Rover) -> f32 {
    let pace = rover.vel.length();
    // A big spring clicks as it is wound and whirrs as it runs down.
    let spring = if rover.whirrs() { 6.0 } else { 0.0 };
    let jets = 60.0 * rover.alight();
    // A leg letting go is a clang with a boing in it.
    let kicks = if rover.kicks() { 20.0 } else { 0.0 };
    jets + kicks + if pace < 0.3 && rover.throttle.abs() < 0.1 { 0.0 } else { 0.2 + 0.7 * pace + 2.0 * rover.throttle.abs() + spring }
}

/// Something solid, or the ground itself, between an eye or an ear and a rover.
pub fn hidden(world: &World, eye: Vec3, at: Vec3) -> bool {
    let steps = (eye.xz().distance(at.xz()) / 0.7).ceil() as usize;
    (1..steps).any(|k| {
        let (was, p) = (eye.lerp(at, (k - 1) as f32 / steps as f32), eye.lerp(at, k as f32 / steps as f32));
        world.height(p.x, p.z) > p.y
            || world.obstacles_near(p.x, p.z).filter(|ob| ob.look != Look::Porch).any(|ob| {
                // A wall no thicker than a board could be stepped over between one look and the next.
                ob.to_local(p).abs().cmplt(ob.half).all() || ob.half.x.min(ob.half.z) < 0.35 && crosses(ob, was, p)
            })
    })
}

/// Whether the straight line between these goes through the box.
fn crosses(ob: &Obstacle, a: Vec3, b: Vec3) -> bool {
    let (a, b) = (ob.to_local(a), ob.to_local(b));
    let d = b - a;
    let (mut near, mut far) = (0.0f32, 1.0f32);
    for i in 0..3 {
        if d[i].abs() < 1e-6 {
            if a[i].abs() >= ob.half[i] {
                return false;
            }
            continue;
        }
        let (t0, t1) = ((-ob.half[i] - a[i]) / d[i], (ob.half[i] - a[i]) / d[i]);
        near = near.max(t0.min(t1));
        far = far.min(t0.max(t1));
        if near > far {
            return false;
        }
    }
    true
}
