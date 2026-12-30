// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Residents.

use crate::game::Game;
use crate::people::{self, PersonSave, Resident};
use crate::roster::Remap;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(super) struct Saved {
    #[serde(default)]
    pub(super) people: Vec<PersonSave>,
}

impl Game {
    pub(super) fn save_community(&self) -> Saved {
        Saved {
            people: self.people.iter().map(Resident::save).collect(),
        }
    }

    /// The clock and every loose thing are already back.
    pub(super) fn load_community(&mut self, saved: &Saved, now: &Remap) {
        people::settle(&mut self.people, &self.world, self.clock);
        for (was, person) in saved.people.iter().enumerate() {
            if let Some(i) = now.people.get(was) {
                self.people[i].restore(&self.world, person);
            }
        }
    }
}
