// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::SpringEvent;

pub(super) fn announce(play: &mut Play, event: SpringEvent) {
    match event {
        SpringEvent::Ran(true) => play.say("THE HOT WATER IS RUNNING"),
        SpringEvent::Stopped(true) => play.say("THE HOT WATER HAS STOPPED"),
        // The steam says so.
        SpringEvent::Ran(false) | SpringEvent::Stopped(false) | SpringEvent::Warmed => {}
    }
}
