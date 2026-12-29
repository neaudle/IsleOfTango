// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::TriesEvent;
use tango_core::tries::called;

/// The slate is out of sight from most of the yard, so a new tick on it is
/// said once.
pub(super) fn announce(play: &mut Play, event: TriesEvent) {
    let TriesEvent::Cleared(k) = event;
    let Some(t) = play.game.world.trials.all.get(k) else { return };
    play.say(format!("{} DONE  \u{00b7}  chalked on the slate", called(t.tag).trim_start_matches("the ").to_uppercase()));
}
