// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the rover has been and what it has been told about.

use crate::game::Game;
use crate::roster::Map;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(super) struct Saved {
    /// Each place reached, by name, and the island time it was first reached.
    found: Vec<(String, f64)>,
    #[serde(default)]
    heard: Vec<String>,
    /// Every place by name, in the order the ledger counts them.
    #[serde(default)]
    pub(super) places: Vec<String>,
}

impl Game {
    pub(super) fn save_exploration(&self) -> Saved {
        let name = |i: usize| self.world.places[i].name.to_string();
        Saved {
            found: self.found.iter().enumerate().filter_map(|(i, t)| t.map(|t| (name(i), t))).collect(),
            heard: self.heard.iter().enumerate().filter(|(_, h)| **h).map(|(i, _)| name(i)).collect(),
            places: (0..self.world.places.len()).map(name).collect(),
        }
    }

    pub(super) fn load_exploration(&mut self, saved: &Saved) -> Map {
        let places = super::index(self.world.places.iter().map(|p| p.name.to_lowercase()));
        let find = |name: &str| places.get(&name.trim().to_lowercase()).copied();
        self.found = vec![None; self.world.places.len()];
        for (name, t) in &saved.found {
            if let Some(i) = find(name) {
                self.found[i] = Some(*t);
            }
        }
        self.heard = vec![false; self.world.places.len()];
        for name in &saved.heard {
            if let Some(i) = find(name) {
                self.heard[i] = true;
            }
        }
        if saved.places.is_empty() {
            Map::same(self.world.places.len())
        } else {
            Map::named(&saved.places, self.world.places.len(), find)
        }
    }
}
