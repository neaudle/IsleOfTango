// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::FerryEvent;

pub(super) fn announce(play: &mut Play, event: FerryEvent) {
    match event {
        FerryEvent::Boarded => {
            let ferry = play.game.ferry;
            if ferry.berth.is_some() {
                play.say(format!("ABOARD THE FERRY  \u{00b7}  sails {}  \u{00b7}  <TAB> passes the time", tango_core::ferry::hhmm(ferry.next.1)));
            }
        }
        FerryEvent::Sailed(east) => {
            let to = if east { tango_core::island::EAST_SLIP } else { tango_core::island::WEST_SLIP };
            play.say(format!("UNDER WAY  \u{00b7}  for {to}"));
        }
        FerryEvent::Landed(east) => {
            let at = if east { tango_core::island::EAST_SLIP } else { tango_core::island::WEST_SLIP };
            play.say(format!("RAMP DOWN  \u{00b7}  {at}"));
        }
    }
}
