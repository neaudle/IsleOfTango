// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::MotionEvent;

pub(super) fn announce(play: &mut Play, event: MotionEvent) {
    match event {
        MotionEvent::Flooded if play.game.arm.foot.is_some() => play.say("WATER IN THE DRIVE  ·  the claw still works"),
        MotionEvent::Flooded => play.say("WATER IN THE DRIVE  ·  call for a tow"),
        MotionEvent::Woke => play.say("DRIVE RUNNING AGAIN  \u{00b7}  rough until it dries"),
        // The lamps stop flickering and the vent stops steaming.
        MotionEvent::Dried => {}
        MotionEvent::Recovered => play.say("CARRIED BACK TO DRY GROUND  \u{00b7}  half an hour gone"),
        // A scrape is there to be seen on the paint.
        MotionEvent::Scuffed => {}
        MotionEvent::Knock(_) => {}
    }
}
