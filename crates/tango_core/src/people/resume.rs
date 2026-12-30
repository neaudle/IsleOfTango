// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Everybody back where they were when the island was put away (`save.rs`).
//! What they are doing there comes from their day, as it always does, so
//! this is only how far they had got with it.

use super::*;
use serde::{Deserialize, Serialize};

/// This near to where their day has them, they are there, m.
const THERE: f32 = 0.5;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Kept {
    name: String,
    at: Vec3,
    heading: f32,
    outdoors: bool,
    /// Indoors, but not at home.
    visiting: bool,
}

impl Kept {
    pub(crate) fn of(p: &Resident) -> Kept {
        Kept { name: p.name.into(), at: p.pos, heading: p.heading, outdoors: p.outdoors(), visiting: p.visiting.is_some() }
    }
}

pub(crate) fn resume(people: &mut [Resident], world: &World, clock: f64, kept: &[Kept]) {
    settle(people, world, clock);
    for p in people.iter_mut() {
        let Some(k) = kept.iter().find(|k| k.name == p.name) else { continue };
        if k.outdoors {
            let at = k.at.xz();
            // They were stood there, however close to a rail or the water,
            // unless somebody has built on it.
            let known = k.at.is_finite() && k.heading.is_finite() && way::free(world, at, 0.0);
            if !known || p.outdoors() && p.at().distance(at) < THERE {
                continue;
            }
            // On the way to it, and the rest of the way is still to walk.
            p.take_leave();
            p.pos = Vec3::new(at.x, world.height(at.x, at.y), at.y);
            p.heading = k.heading;
            p.doing = Doing::Walking;
        } else if p.outdoors() || p.visiting.is_some() && !k.visiting {
            // They had yet to go out.
            p.take_leave();
            p.pos = Vec3::new(p.door.x, world.height(p.door.x, p.door.y), p.door.y);
            p.doing = Doing::Indoors;
        } else {
            continue;
        }
        (p.target, p.seat, p.crouch) = (None, 0.0, 0.0);
    }
    // Whoever is in now has a place in there.
    rooms::settle(people, world, clock);
}
