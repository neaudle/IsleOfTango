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

    /// The clock, the ferry and every loose thing are already back.
    pub(super) fn load_community(&mut self, saved: &Saved, now: &Remap) {
        // The ferry is already where this hour has it, and its hand on it.
        for p in &mut self.people {
            p.man_station(&self.world);
        }
        people::settle(&mut self.people, &self.world, self.clock);
        let population = self.people.len();
        for (was, person) in saved.people.iter().enumerate() {
            if let Some(i) = now.people.get(was) {
                self.people[i].restore(&self.world, &self.ferry, population, person);
            }
        }
    }
}
