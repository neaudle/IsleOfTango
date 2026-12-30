// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Isle of Tango's game core: the ground, the rover and the rules, with no
//! renderer. The windowed game draws this; tests and tools drive it directly.

pub mod arm;
pub mod belts;
pub mod board;
pub mod bot;
pub mod cargo;
pub mod chompy;
pub mod drift;
pub mod drone;
pub mod engine;
pub mod ferry;
pub mod flock;
pub mod frame;
pub mod game;
pub mod gearing;
pub mod gesture;
pub mod glass;
pub mod gossip;
pub mod grime;
pub mod hearing;
pub mod hearth;
pub mod homes;
pub mod icon;
pub mod inspect;
pub mod island;
pub mod kit;
pub mod ledger;
pub mod light;
pub mod loom;
pub mod marks;
mod net;
pub mod noise;
pub mod otters;
pub mod people;
pub mod power;
pub mod roster;
pub mod rover;
pub mod runs;
pub mod scree;
pub mod sense;
pub mod setup;
pub mod skiff;
pub mod spring;
pub mod telly;
pub mod tide;
pub mod touch;
pub mod truck;
pub mod cinema;
pub mod wagon;
pub mod walls;
pub mod wear;
pub mod weather;
pub mod winch;
pub mod works;
pub mod world;

pub use glam;
