// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Who lives on the islands.
//!
//! Every file in `residents/` is one person and is found by the build;
//! there is no list to add them to. `maro.rs` gives:
//!
//! - `resident`, who they are, where they live and how their day goes;
//! - `OUTINGS`, the places they like to walk out to, favourite first;
//! - `work_line`, what a neighbour would say they are doing at their work.
//!
//! The file's name in capitals (`MARO`) is their place in the game's list
//! of people, for the things only they do. People stand in the list in
//! name order, so that place moves when somebody new arrives: use the
//! name, never the number. Saves go by the name inside `resident`.

use super::{EAST_SLIP, FOLD_ALONG, FOLD_SOUTH, HUT, JETTY, LAMP_ROOMS, PEN, PEN_HALF, RAMSFOLD, RELAY, SKIFF, SOUND, SLIP_EAST, SLIP_WEST, WEST_SLIP, build, crate_top, door, on_slip};
use crate::people::{Act, Cut, Extra, Features, Hair, Kind, Marking, Plan, Resident, Spot, heading_to};
use crate::world::{Look, Obstacle, World};
use glam::{Vec2, Vec3, Vec3Swizzles};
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

        /// Favourite outings, in order. The old mast, boat skids and fishing
        /// grounds have personal connections, even before anything turns up there.
        pub fn outings(who: usize) -> &'static [&'static str] {
            match who {
                $($NAME => $name::OUTINGS,)*
                _ => &[],
            }
        }

        /// What a neighbour would say somebody is doing at their work, for a
        /// viewer who has not met them. `under_way` is whether the ferry is.
        pub fn work_line(who: usize, act: Act, at: Vec2, under_way: bool) -> Option<&'static str> {
            match who {
                $($NAME => $name::work_line(act, at, under_way),)*
                _ => None,
            }
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/residents.rs"));

/// Tove's and Maro's days turn on whether her skiff is in the water yet.
pub fn tove_day(world: &World, afloat: bool) -> Vec<(f32, Plan)> {
    tove::day(world, afloat)
}

pub fn maro_day(world: &World, afloat: bool) -> Vec<(f32, Plan)> {
    maro::day(world, afloat)
}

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
