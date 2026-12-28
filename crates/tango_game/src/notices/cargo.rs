// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::CargoEvent;

pub(super) fn announce(play: &mut Play, event: CargoEvent) {
    match event {
        CargoEvent::Slipped(i) => {
            let name = play.game.items[i].kind.name();
            play.say(format!("LOST GRIP  \u{00b7}  {name}"));
        }
        CargoEvent::FishedOut(i) => {
            let name = play.game.items[i].kind.name();
            play.say(format!("{name} FISHED OUT OF THE WATER  \u{00b7}  put back where it came from"));
        }
        CargoEvent::PickedUp(e) => {
            let what = play.game.errands[e].what.to_uppercase();
            if play.game.errands[e].find {
                play.say(format!("FOUND  \u{00b7}  {what}"));
            } else {
                let name = play.game.people[play.game.errands[e].who].name.to_uppercase();
                play.say(format!("ABOARD  \u{00b7}  {what} for {name}"));
            }
        }
        CargoEvent::Took(_) | CargoEvent::Released(_) => {}
    }
}
