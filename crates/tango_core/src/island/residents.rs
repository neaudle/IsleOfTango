// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Who has a part of their own to play.
//!
//! Every file in `residents/` is one person and is found by the build;
//! there is no list to add them to. The `resident` in it says
//! who they are, where they live and how their day goes.
//!
//! The file's name in capitals (`MARO`) is their place in the game's list
//! of people, for the things only they do. People stand in the list in
//! name order, so that place moves when somebody new arrives: use the
//! name, never the number. Saves go by the name inside `resident`.

use super::{build, door_of};
use crate::people::{Act, Cut, Extra, Features, Hair, Kind, Marking, Plan, Resident, Spot, heading_to};
use crate::world::World;
use glam::Vec2;
use std::f32::consts::{FRAC_PI_2, PI};

macro_rules! residents {
    ($($name:ident $NAME:ident $file:literal,)*) => {
        $(
            #[path = $file]
            pub(super) mod $name;
        )*

        #[allow(non_camel_case_types)]
        enum Order { $($name,)* }
        $(pub const $NAME: usize = Order::$name as usize;)*

        /// Everybody, at home, before the day has been settled.
        pub(super) fn residents(world: &World) -> Vec<Resident> {
            vec![$($name::resident(world),)*]
        }

    };
}

include!(concat!(env!("OUT_DIR"), "/residents.rs"));

fn spot(x: f32, z: f32, face: f32, act: Act) -> Spot {
    Spot { at: Vec2::new(x, z), face, act }
}

/// At the Slack Tide from one time to another, on an island that has it.
fn evening(world: &World, from: f32, to: f32) -> Vec<(f32, Plan)> {
    super::inn_step(world).map(|step| vec![(from, round(vec![step], 600.0)), (to, Plan::Home)]).unwrap_or_default()
}

/// Go round these spots in turn, so many island minutes at each.
fn round(spots: Vec<Spot>, dwell: f32) -> Plan {
    Plan::Round { spots, dwell }
}

/// A time of day as the minute it falls on.
fn hm(h: f32, m: f32) -> f32 {
    h * 60.0 + m
}
