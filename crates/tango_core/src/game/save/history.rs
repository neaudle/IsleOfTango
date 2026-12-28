// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What has happened, written down as it happened.

use crate::game::Game;
use crate::ledger::Ledger;
use crate::roster::Remap;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(super) struct Saved {
    #[serde(default)]
    ledger: Ledger,
}

impl Game {
    pub(super) fn save_history(&self) -> Saved {
        Saved { ledger: self.ledger.clone() }
    }

    /// Everything the book can point at is already back, and `now` says
    /// where each has got to.
    pub(super) fn load_history(&mut self, saved: Saved, now: &Remap) {
        self.ledger = saved.ledger;
        self.ledger.fit(now);
    }
}
