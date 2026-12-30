// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Who has a part of their own to play.
//!
//! Every file in `residents/` is one person and is found by the build;
//! there is no list to add them to. The `resident` in it says
//! who they are and where they live.
//!
//! The file's name in capitals (`MARO`) is their place in the game's list
//! of people, for the things only they do. People stand in the list in
//! name order, so that place moves when somebody new arrives: use the
//! name, never the number.

use super::{build, door_of};
use crate::people::{Cut, Extra, Features, Hair, Kind, Marking, Resident};
use crate::world::World;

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

