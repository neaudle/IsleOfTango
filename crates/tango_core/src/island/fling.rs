// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Fling, where Loft Row runs out: something off the old airfield for throwing
//! things, on a round rail so that it can be pointed at any of the village below. What it
//! does is in `fling.rs`.
//!
//! The middle of it is the platform, level with the ground, to put a load on or drive on to.
//! The frame goes round that on the rail, always on the side things are thrown to.

use crate::world::{Look, Obstacle, Place, RoadPlan, Surface, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

pub const FLING: &str = "The Fling";
/// The middle of the platform.
pub const MIDDLE: Vec2 = Vec2::new(2474.0, 2323.0);
/// Which way it faces when it is left alone, clockwise from north, and how far it goes to either side.
pub const FACES: f32 = 2.55;
pub const TURNS: f32 = 1.3;
/// Half the platform, across and along, m.
pub const DECK: Vec2 = Vec2::new(0.72, 0.95);
/// The middle of the chock across the front of it, and half its size.
pub const CHOCK: Vec3 = Vec3::new(0.0, 0.09, -0.6);
pub const KERB: Vec3 = Vec3::new(0.62, 0.09, 0.045);
/// The arms: from the axle to the front of the platform, and one over the other so far. That
/// keeps the platform level all the way up.
pub const ARM: f32 = 4.4;
pub const APART: f32 = 0.42;
/// How high the axle is, and the end of the arm with the platform down, m.
pub const AXLE: f32 = 2.0;
pub const HITCH: f32 = 0.34;
/// How far up the arm is when it lets go of what is on it, from level, radians.
pub const LETS_GO: f32 = 0.8;
/// The lever on its post, from the middle: to the right of the way it faces, and behind. It
/// is on the side the road comes from, and stays there however the rest is turned.
const POST: Vec2 = Vec2::new(-2.0, -0.35);
/// How high the knob on it is, and how far that goes down at each stroke, m.
const KNOB: f32 = 0.5;
pub const STROKE: f32 = 0.13;

pub(super) fn roads() -> Vec<RoadPlan> {
    vec![RoadPlan { name: "Fling Yard", kind: Surface::Gravel, half_width: 6.5, max_grade: 0.001, through: vec![(2475.2, 2322.8), MIDDLE.into(), (2472.8, 2323.2)] }]
}

pub(super) fn places() -> Vec<Place> {
    vec![Place { name: FLING, pos: MIDDLE, radius: 9.0 }]
}

/// Where the parts of it are. `yaw` is how far it is turned from the way it is left.
#[derive(Clone, Copy, Debug)]
pub struct Rig {
    pub floor: Vec3,
}

impl Rig {
    pub fn of(world: &World) -> Option<Rig> {
        world.place_named(FLING)?;
        Some(Rig { floor: MIDDLE.extend(world.height(MIDDLE.x, MIDDLE.y)).xzy() })
    }

    pub fn turn(yaw: f32) -> Quat {
        Quat::from_rotation_y(-FACES - yaw)
    }

    /// How far below level the arm is with the platform on the ground, radians.
    pub fn down() -> f32 {
        -((AXLE - HITCH) / ARM).asin()
    }

    /// The axle, from the middle of the platform as it lies, with the way it throws along -z.
    pub fn axle() -> Vec3 {
        Vec3::new(0.0, AXLE, -DECK.y - ARM * Self::down().cos())
    }

    /// How far the platform has come from where it lies, with the arm at `angle`.
    pub fn risen(angle: f32) -> Vec3 {
        let down = Self::down();
        Vec3::new(0.0, ARM * (angle.sin() - down.sin()), ARM * (angle.cos() - down.cos()))
    }

    /// Which way it is going from there, at one radian a second.
    pub fn going(angle: f32) -> Vec3 {
        Vec3::new(0.0, ARM * angle.cos(), -ARM * angle.sin())
    }

    pub fn post(&self) -> Vec3 {
        self.floor + Self::turn(0.0) * Vec3::new(POST.x, 0.0, POST.y)
    }

    /// The knob of the lever, from up (0) to all the way down (1).
    pub fn knob(&self, down: f32) -> Vec3 {
        self.post() + Vec3::Y * (KNOB - STROKE * down)
    }

    /// The bar across the front of the platform, for a rover that is stood on it.
    pub fn bar(&self, yaw: f32, down: f32) -> Vec3 {
        self.floor + Self::turn(yaw) * Vec3::new(0.0, 0.42 - STROKE * 0.6 * down, 0.06 - DECK.y)
    }
}

/// The post is the only part that never moves.
pub(super) fn built(world: &World) -> Vec<Obstacle> {
    let Some(rig) = Rig::of(world) else { return Vec::new() };
    let half = Vec3::new(0.07, 0.17, 0.07);
    vec![Obstacle { building: None, look: Look::Fling, centre: rig.post() + Vec3::Y * half.y, half, yaw: -FACES, tint: 0 }]
}
