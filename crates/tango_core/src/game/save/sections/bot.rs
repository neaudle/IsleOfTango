// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::{Game, Remap};
use crate::bot::Bot;

pub(super) type Saved = Option<crate::bot::BotSave>;

pub(super) fn save(game: &Game) -> Saved {
    game.bot.as_ref().map(Bot::save)
}

pub(super) fn load(game: &mut Game, saved: Saved, _: &Remap) {
    if game.bot.is_some() {
        let mut bot = Bot::parked(&game.world);
        match saved {
            Some(was) => bot.restore(&game.world, &was),
            // Before the cooler existed, today's run had already gone.
            None => bot.run_day = Some(game.day()),
        }
        game.bot = Some(bot);
    }
}
