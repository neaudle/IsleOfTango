// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::ExplorationEvent;

pub(super) fn announce(play: &mut Play, event: ExplorationEvent) {
    match event {
        ExplorationEvent::Found(i) => {
            let name = play.game.world.places[i].name;
            play.say(format!("LOGGED  \u{00b7}  {name}"));
        }
        // The card over their heads says so (`hud/speech.rs`).
        ExplorationEvent::Overheard(..) => {}
        ExplorationEvent::Signpost(i) => {
            let world = play.game.world.clone();
            let boards: Vec<&str> = world.signs[i].fingers.iter().map(|f| world.places[f.place].name).collect();
            play.say(format!("SIGNPOST  \u{00b7}  {}  \u{00b7}  now on the map", boards.join(", ")));
        }
    }
}
