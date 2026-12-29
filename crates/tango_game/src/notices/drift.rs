// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::DriftEvent;

pub(super) fn announce(play: &mut Play, event: DriftEvent) {
    match event {
        DriftEvent::Placed(_, _, true) => play.say("ONE MORE BONE IN THE WHALE"),
        // Everything else the sea and Edda do is there to be come across.
        DriftEvent::Placed(..) | DriftEvent::Whole(_) | DriftEvent::Beached(_) | DriftEvent::Taken(_) | DriftEvent::Dislodged(_) => {}
    }
}
