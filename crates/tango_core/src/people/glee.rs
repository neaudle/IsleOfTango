// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How somebody celebrates. It goes by the body they have to do it with: a
//! hare goes head over heels, a fish goes along the grass on its knees. Here
//! is who does what and where their feet take them; the window has the rest.

use super::*;

/// Seconds of it after a goal, and of being sorry about one.
pub const LONG: f32 = 2.4;
pub const SULK: f32 = 2.6;
/// Seconds from the start of a run-up to going down on their knees.
pub const SKID: f32 = 0.42;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glee {
    /// Up and down on the spot.
    Hop,
    /// Backwards, right over, and stood there as if it was nothing.
    Flip,
    /// Round and round with their arms out.
    Plane,
    /// Along the grass on their knees.
    Skid,
    /// Wound up, and one fist to the sky.
    Fist,
    /// Down low with everything clenched, until it will not stay in.
    Roar,
}

impl Resident {
    pub fn glee(&self) -> Glee {
        if self.carrying.is_some() || self.brolly.is_some() || self.rod.is_some() {
            return Glee::Hop;
        }
        match self.build.kind {
            Kind::Hare => Glee::Flip,
            Kind::Dragon => Glee::Fist,
            Kind::Bear => Glee::Roar,
            // These two want a pitch to do it on.
            Kind::Canine if self.game.is_some() => Glee::Plane,
            Kind::Fish if self.game.is_some() => Glee::Skid,
            Kind::Canine | Kind::Fish => Glee::Hop,
        }
    }

    /// Seconds it takes them to believe it. No two take the same.
    pub fn slow_to_believe(&self) -> f32 {
        0.22 * (self.door.x * 0.37 + self.door.y * 0.61).rem_euclid(1.0)
    }
}

/// Where a celebration takes them this step, `t` seconds in. True if they stay where they are.
pub(super) fn carry_on(p: &mut Resident, world: &World, t: f32, dt: f32) -> bool {
    let t = t - p.slow_to_believe();
    let quick = 0.66 * p.build.height * 2.9;
    let glee = p.glee();
    let (want, change) = match glee {
        Glee::Plane if t > 0.0 && t < LONG - 0.5 => {
            let round = if p.door.x.rem_euclid(2.0) < 1.0 { 1.0 } else { -1.0 };
            p.heading = wrap(p.heading + round * 2.7 * (t / 0.3).min(1.0) * dt);
            (quick, 9.0)
        }
        Glee::Skid if t > 0.0 && t < SKID => (quick * 1.15, 11.0),
        // Grass is slippery, up to a point.
        Glee::Skid if t >= SKID => (0.0, 2.8),
        _ => (0.0, 5.0),
    };
    p.speed += (want - p.speed).clamp(-change * dt, change * dt);
    // Round whoever else is making something of it (see `room`).
    let aside = p.gives * (p.speed / quick).min(1.0);
    p.shift(world, (dir(p.heading) * p.speed + aside) * dt);
    !matches!(glee, Glee::Plane | Glee::Skid)
}
