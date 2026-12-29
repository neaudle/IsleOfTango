// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::TruckEvent;

/// Being on somebody else's rope wants saying, and so does how to get off it.
pub(super) fn announce(play: &mut Play, event: TruckEvent) {
    play.say(match event {
        TruckEvent::Roped(_) => "ON THE TRUCK'S ROPE  \u{00b7}  hold the brake to let go",
        TruckEvent::Unroped(_) => "OFF THE ROPE",
        TruckEvent::LetGo => "THE KNOT LET GO",
        TruckEvent::Met | TruckEvent::Stopping => return,
    });
}
