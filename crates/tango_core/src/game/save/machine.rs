// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The player's rover: where it stands and how it is moving.

use crate::game::Game;
use crate::rover::RoverSave;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(super) struct Saved {
    pub(super) rover: RoverSave,
}

impl Game {
    pub(super) fn save_machine(&self) -> Saved {
        Saved { rover: self.rover.save() }
    }

    pub(super) fn load_machine(&mut self, saved: Saved) {
        self.rover.restore(&saved.rover);
    }
}
