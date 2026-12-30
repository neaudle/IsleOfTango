// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The island's places by name, so what is saved about one keeps to it.

use crate::game::Game;
use crate::roster::Map;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(super) struct Saved {
    /// Every place by name, in the order the rest of the save counts them.
    #[serde(default)]
    places: Vec<String>,
}

impl Game {
    pub(super) fn save_places(&self) -> Saved {
        Saved { places: self.world.places.iter().map(|p| p.name.to_string()).collect() }
    }

    pub(super) fn match_places(&self, saved: &Saved) -> Map {
        if saved.places.is_empty() {
            return Map::same(self.world.places.len());
        }
        let places = super::index(self.world.places.iter().map(|p| p.name.to_lowercase()));
        Map::named(&saved.places, self.world.places.len(), |name: &str| places.get(&name.trim().to_lowercase()).copied())
    }
}
