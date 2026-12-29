// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::TowEvent;

/// The hook taking a ring is easy to miss from the driving seat, and so is
/// the way to let it go again.
pub(super) fn announce(play: &mut Play, event: TowEvent) {
    play.say(match event {
        TowEvent::Hitched(_) => "SLED HITCHED  \u{00b7}  <ENTER> lets it go",
        TowEvent::CastOff(_) => "SLED CAST OFF",
        TowEvent::Slipped(_) => "THE ROPE CAME OFF YOUR HOOK",
    });
}
