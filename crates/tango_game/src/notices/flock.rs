// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::FlockEvent;

pub(super) fn announce(play: &mut Play, event: FlockEvent) {
    match event {
        FlockEvent::MetFlock => play.say("SORREL'S FLOCK  \u{00b7}  eight ewes and two lambs"),
        FlockEvent::Followed => play.say("THE DARK EWE IS FOLLOWING YOU"),
        FlockEvent::Herded(_) => play.say("BACK WITH THE FLOCK"),
    }
}
