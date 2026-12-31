// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How somebody walks, so that you know them by it before you can see who it
//! is. All of it comes from the body and the face they have: a bear rolls
//! from foot to foot, a hare goes up on every step, and whoever is half
//! asleep hardly lifts their arms. `pose` does the walking.

use tango_core::people::{Build, Kind, Resident};

/// 1 is an ordinary amount of each.
#[derive(Clone, Copy, Debug)]
pub struct Gait {
    /// How far they get for their size before the same foot comes down again.
    pub stride: f32,
    /// Up over the leg they are on, and down on to the next.
    pub bounce: f32,
    /// Hips and shoulders over to the side of the foot that is down.
    pub sway: f32,
    pub arms: f32,
    /// How high the feet are picked up.
    pub lift: f32,
    pub tail: f32,
    /// Bent forwards, or with the chest out, radians.
    pub stoop: f32,
    /// Toes out, or in, radians.
    pub toes: f32,
    /// How far the hands hang out from their sides, in heights.
    pub wide: f32,
}

impl Gait {
    pub fn of(p: &Resident) -> Gait {
        Gait::new(&p.build, p.young)
    }

    fn new(b: &Build, young: bool) -> Gait {
        let g = |stride, bounce, sway, arms, lift, tail, stoop, toes, wide| Gait { stride, bounce, sway, arms, lift, tail, stoop, toes, wide };
        let mut g = match b.kind {
            // Upright, unhurried, and the tail goes the other way from the hips.
            Kind::Dragon => g(1.04, 0.85, 1.25, 0.85, 0.85, 1.7, -0.05, 0.12, 0.0),
            Kind::Canine => g(1.0, 1.1, 0.8, 1.3, 1.0, 1.0, 0.02, 0.0, 0.0),
            // From one foot on to the other, toes in, arms clear of the sides.
            Kind::Bear => g(1.02, 0.6, 2.1, 0.75, 0.75, 1.0, 0.03, -0.2, 0.035),
            Kind::Hare => g(0.9, 1.7, 0.6, 0.9, 1.35, 1.0, -0.02, 0.04, 0.0),
            // Most of the walking is done by the tail.
            Kind::Fish => g(0.92, 0.7, 1.5, 0.6, 0.9, 1.5, -0.03, 0.28, 0.045),
        };
        // Broad people roll, slight ones do not.
        g.sway *= (1.0 + 0.8 * (b.bulk - 1.08)).clamp(0.75, 1.3);
        g.bounce *= 1.0 + 0.3 * b.face.rest - 0.45 * b.lids;
        g.arms *= 1.0 + 0.25 * b.face.rest - 0.5 * b.lids;
        g.stoop += 0.1 * b.lids;
        if young {
            g.stride *= 0.9;
            g.bounce *= 1.25;
            g.arms *= 1.3;
            g.lift *= 1.2;
        }
        g.bounce = g.bounce.clamp(0.3, 2.0);
        g
    }

    /// How far they get in one stride, m.
    pub fn cycle(&self, h: f32, run: f32) -> f32 {
        // Any longer at a walk and both feet only reach the ground from a crouch.
        h * (0.68 * self.stride * (1.0 - run) + 1.4 * run)
    }
}

/// Where the hips are between down on both feet, -1, and up over one, 1, with
/// that leg upright at `under` 0. They hang at the top and drop into the next step.
pub fn vault(under: f32) -> f32 {
    let x = 2.0 * under;
    (x - 0.45 * x.sin()).cos()
}
