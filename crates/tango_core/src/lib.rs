// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Isle of Tango's game core: the ground, the rover and the rules, with no
//! renderer. The windowed game draws this; tests and tools drive it directly.

pub mod arm;
pub mod atlas;
pub mod berries;
pub mod cargo;
pub mod chase;
pub mod chompy;
pub mod dray;
mod errand;
pub mod fires;
pub mod fishing;
pub mod flotsam;
pub mod game;
pub mod gesture;
pub mod gleaning;
pub mod hearing;
pub mod hold;
pub mod lamps;
pub mod leaps;
pub mod homes;
pub mod island;
pub mod marks;
mod net;
pub mod noise;
pub mod otters;
pub mod pasts;
pub mod peat;
pub mod people;
pub mod rover;
pub mod siding;
pub mod slates;
pub mod supper;
pub mod tide;
pub mod touch;
pub mod trailer;
pub mod cinema;
pub mod weather;
pub mod woodpiles;
pub mod works;
pub mod world;

pub use glam;
