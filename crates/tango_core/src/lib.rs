// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Isle of Tango's game core: the ground, the rover and the rules, with no
//! renderer. The windowed game draws this; tests and tools drive it directly.

#[cfg(test)]
extern crate self as tango_core;
#[cfg(test)]
#[path = "../../test_island.rs"]
mod test_island;

pub mod arm;
pub mod asking;
pub mod boats;
pub mod atlas;
pub mod berries;
pub mod canopy;
pub mod crossing;
pub mod cargo;
pub mod chase;
pub mod chompy;
mod errand;
pub mod feast;
pub mod fires;
pub mod fishing;
pub mod fling;
pub mod flock;
pub mod game;
pub mod gesture;
pub mod hearing;
pub mod hold;
pub mod lamps;
pub mod leaps;
pub mod homes;
pub mod island;
pub mod makings;
pub mod marks;
mod net;
pub mod paint;
pub mod noise;
pub mod otters;
pub mod outings;
pub mod pasts;
pub mod people;
pub mod rover;
mod showing;
pub mod siding;
pub mod sitting;
pub mod supper;
pub mod swing;
pub mod talk;
pub mod tide;
pub mod touch;
pub mod trailer;
pub mod cinema;
pub mod weather;
pub mod works;
pub mod world;
pub mod wrack;

pub use glam;

/// Signed angle in radians, in the range [-π, π).
pub fn wrap_angle(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}
