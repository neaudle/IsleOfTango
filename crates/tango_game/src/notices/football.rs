// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::FootballEvent;

/// Whoever put it in is facing the wrong way to see anybody jump about.
/// Goals of their own they can shout about themselves.
pub(super) fn announce(play: &mut Play, event: FootballEvent) {
    match event {
        FootballEvent::Scored(k, true, _) => {
            let Some(m) = play.game.kickabouts.all.get(k) else { return };
            play.say(format!("GOAL, IN OFF THE ROVER  \u{00b7}  {}\u{2013}{} today", m.score[0], m.score[1]));
        }
        FootballEvent::Scored(..) => {}
        FootballEvent::Taken(_) => play.say("THAT WAS THEIR BALL  \u{00b7}  they were using it"),
        FootballEvent::Returned(_) => play.say("THEY HAVE THEIR BALL BACK"),
    }
}
