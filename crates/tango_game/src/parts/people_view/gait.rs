// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How somebody walks, so that you know them by it before you can see who it
//! is. All of it comes from the body and the face they have: a bear rolls
//! from foot to foot, a hare goes up on every step, and whoever is half
//! asleep hardly lifts their arms. `pose` does the walking.

use bevy::prelude::Vec2;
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
    (x - 0.18 * x.sin()).cos()
}


/// Ground contact in world axes, relative to the moving root. Keeping the
/// small offset avoids rounding a world coordinate on every frame.
#[derive(Default)]
pub struct Plant {
    contact: Option<(Vec2, f32)>,
}

impl Plant {
    pub fn travel(&mut self, by: Vec2) {
        if let Some((at, _)) = &mut self.contact {
            *at -= by;
        }
    }

    /// Keep the pad and its heading still through a bend. When turning very
    /// sharply let it pivot and skid before the legs cross. Carry the error
    /// into the swing so the ankle doesn't jump at release.
    pub fn place(&mut self, want: Vec2, heading: f32, swing: f32, strength: f32, h: f32) -> (Vec2, f32) {
        let axis = Vec2::from_angle(heading);
        if strength <= 0.0 || swing >= 0.55 {
            self.contact = None;
            return (want, 0.0);
        }
        let (at, facing) = self.contact.get_or_insert((axis.rotate(want), heading));
        let delta = Vec2::new(axis.x, -axis.y).rotate(*at) - want;
        // A fast clock can skip the entire airborne part of a stride.
        if delta.length_squared() > (0.28 * h).powi(2) {
            self.contact = Some((axis.rotate(want), heading));
            return (want, 0.0);
        }
        let yaw = (heading - *facing).sin().atan2((heading - *facing).cos());
        let hold = strength * (1.0 - smooth(swing / 0.55));
        let offset = delta.clamp_length_max(0.071 * h) * hold;
        (want + offset, yaw.clamp(-0.52, 0.52) * hold)
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Back to front in a moving frame. At both ends the pad travels
/// backwards at exactly ground speed. The knee leads the toes through.
pub fn swing(v: f32, duty: f32) -> f32 {
    let back = 2.0 * (1.0 - duty) / duty;
    1.0 - 2.0 * smooth(v) + back * v * (1.0 - v) * (1.0 - 2.0 * v)
}

/// The paw folds under the hock on departure, passes low beside the
/// planted ankle, then opens before it takes weight. Heights in body units.
pub fn recovery(v: f32, lift: f32) -> (f32, f32) {
    let peel = smooth(v / 0.29) * (1.0 - smooth((v - 0.29) / 0.42));
    let open = smooth((v - 0.52) / 0.31) * (1.0 - smooth((v - 0.83) / 0.17));
    let angle = -0.62 * peel + 0.21 * open;
    let clear = (std::f32::consts::PI * v).sin() * (0.023 + 0.016 * lift);
    // The longest toes reach about a seventh of a height past the ankle.
    (clear + 0.14 * (-angle).max(0.0).sin(), angle)
}
