// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A single ordered stream, including events raised between simulation steps.
//! Each feature defines its own variants and decides what goes in the ledger.
//! These are transient. Only the resulting deeds are saved.
//!
//! Every file in `events/` is one feature's events and is found by the build;
//! there is no list to add it to. `wall.rs` holds `WallEvent`, reached as
//! `Event::Wall(..)`, with a `history` that says what the ledger keeps of it.

use super::Game;
use crate::ledger::Deed;
use glam::Vec2;

macro_rules! events {
    ($($name:ident $Feature:ident $Kind:ident $file:literal,)*) => {
        $(
            #[path = $file]
            mod $name;
            pub use $name::$Kind;
        )*

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub enum Event {
            $($Feature($Kind),)*
        }

        impl Event {
            /// The line this leaves in the ledger, if any, and where.
            pub(super) fn history(self, game: &mut Game) -> Option<(Deed, Vec2)> {
                match self {
                    $(Event::$Feature(event) => event.history(game),)*
                }
            }
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/events.rs"));
