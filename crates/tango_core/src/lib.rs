// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Isle of Tango's game core: the ground, the rover and the rules, with no
//! renderer. The windowed game draws this; tests and tools drive it directly.

pub mod arm;
pub mod cargo;
pub mod chompy;
pub mod drift;
pub mod game;
pub mod gesture;
pub mod gossip;
pub mod hearing;
pub mod hearth;
pub mod homes;
pub mod icon;
pub mod island;
pub mod marks;
mod net;
pub mod noise;
pub mod otters;
pub mod people;
pub mod roster;
pub mod rover;
pub mod skiff;
pub mod tide;
pub mod touch;
pub mod cinema;
pub mod wagon;
pub mod walls;
pub mod weather;
pub mod world;

pub use glam;
