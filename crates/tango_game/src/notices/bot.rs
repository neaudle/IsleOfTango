// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::BotEvent;

pub(super) fn announce(play: &mut Play, event: BotEvent) {
    match event {
        BotEvent::MetBot => play.say(format!("{}  \u{00b7}  a cooler with a round of its own", tango_core::bot::NAME.to_uppercase())),
        // What the islanders and the other cooler do with each other is there to be seen.
        BotEvent::Loaded(..) | BotEvent::SetUp(_) | BotEvent::BotAnswered => {}
    }
}
