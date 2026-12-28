// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::WallEvent;

pub(super) fn announce(play: &mut Play, event: WallEvent) {
    match event {
        WallEvent::Broke(h) => {
            let hole = play.game.holes[h];
            if !hole.by_bot {
                let what = tango_core::walls::name(&play.game, hole.ob).to_uppercase();
                play.say(format!("THROUGH THE BOARDS  \u{00b7}  {what}"));
            }
        }
        // Who found out and who mended it are there to be seen, and on the wall's card.
        WallEvent::Noticed(_) | WallEvent::Mended(_) => {}
    }
}
