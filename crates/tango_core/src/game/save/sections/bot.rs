// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::bot::Bot;
use crate::game::DAY;
use crate::world::World;

pub type State = Option<Bot>;
pub(super) type Saved = Option<crate::bot::BotSave>;

pub(in crate::game) fn new(world: &World, _: f64) -> State {
    (!world.places.is_empty()).then(|| Bot::parked(world))
}

pub(super) fn save(bot: &State) -> Saved {
    bot.as_ref().map(Bot::save)
}

pub(super) fn load(world: &World, clock: f64, saved: Saved, _: &Remap) -> State {
    new(world, clock).map(|mut bot| {
        match saved {
            Some(was) => bot.restore(world, &was),
            // Before the cooler existed, today's run had already gone.
            None => bot.run_day = Some((clock / DAY) as u32),
        }
        bot
    })
}
