// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::MotionEvent;

pub(super) fn announce(play: &mut Play, event: MotionEvent) {
    match event {
        MotionEvent::Flooded => play.say("WATER IN THE ELECTRICS  \u{00b7}  hold BACKSPACE to call for recovery"),
        MotionEvent::Recovered => play.say("CARRIED BACK TO DRY GROUND  \u{00b7}  half an hour gone"),
        // A scrape is there to be seen on the paint.
        MotionEvent::Scuffed => {}
        MotionEvent::Knock(_) => {}
    }
}
