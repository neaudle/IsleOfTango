// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A single ordered stream, including events raised between simulation steps.
//! These are transient. What people make of them is up to `gossip/news.rs`.
//!
//! Every file in `events/` is one feature's events and is found by the build;
//! there is no list to add it to. `wall.rs` holds `WallEvent`, reached as
//! `Event::Wall(..)`.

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
    };
}

include!(concat!(env!("OUT_DIR"), "/events.rs"));
