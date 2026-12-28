// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::{Game, Remap};
use crate::flock::Flock;

pub(super) type Saved = Option<crate::flock::FlockSave>;

pub(super) fn save(game: &Game) -> Saved {
    game.flock.as_ref().map(Flock::save)
}

pub(super) fn load(game: &mut Game, saved: Saved, _: &Remap) {
    if game.flock.is_some() {
        // Settling the current flock would carry meetings and motion over
        // from the session we just left.
        let mut flock = Flock::new(&game.world, game.minute_of_day());
        if let Some(was) = saved {
            flock.restore(&game.world, &was);
        }
        game.flock = Some(flock);
    }
}
