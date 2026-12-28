// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which of the things that happen are worth a line across the top of the
//! screen, and what the line says. Most are left to be seen.
//!
//! Every file in `notices/` speaks for the events of the same name in
//! `tango_core` (`wall.rs` for `Event::Wall`) and is found by the build;
//! there is no list to add it to. Events with no file here say nothing.

use crate::Play;
use tango_core::game::Event;

macro_rules! notices {
    ($($name:ident $Feature:ident $file:literal,)*) => {
        $(
            #[path = $file]
            mod $name;
        )*

        pub fn announce(play: &mut Play, event: Event) {
            #[allow(unreachable_patterns)]
            match event {
                $(Event::$Feature(event) => $name::announce(play, event),)*
                _ => {}
            }
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/notices.rs"));
