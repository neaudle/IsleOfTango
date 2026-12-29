// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Places somebody keeps to themselves until a rover has done right by
//! them. No signpost names one and nobody points it out from afar: they
//! walk there and the rover comes along (`people/lead.rs`), or it finds
//! its own way.
//!
//! Every file in `sights/` is one of them and is found by the build; there
//! is no list to add it to. Each gives `place`, what the logbook calls it,
//! and `sight`, whose it is, what earns it and where they stop to look.

use super::*;
use crate::people::Sight;

macro_rules! sights {
    ($($name:ident $file:literal,)*) => {
        $(
            #[path = $file]
            mod $name;
        )*

        /// The places, for the island's plan.
        pub(super) fn places() -> Vec<Place> {
            vec![$($name::place(),)*]
        }

        /// Everything anybody here has to show, on the finished ground.
        pub fn sights(world: &World) -> Vec<Sight> {
            [$($name::sight(world),)*].into_iter().flatten().collect()
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/sights.rs"));
