// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::{Game, Remap};
pub(super) use crate::ledger::Ledger as Saved;

pub(super) fn save(game: &Game) -> Saved {
    game.ledger.clone()
}

pub(super) fn load(game: &mut Game, saved: Saved, now: &Remap) {
    game.ledger = saved;
    game.ledger.fit(now);
}
