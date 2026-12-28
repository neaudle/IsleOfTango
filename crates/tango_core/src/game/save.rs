// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Saving, and returning to a saved moment.
//!
//! Each part of the game has a file of its own under `save/`: a `Saved`,
//! how to write one and how to take one back, with whatever older saves
//! need done to them. This file only puts the parts side by side in one
//! save and takes them back in an order that works: the machine, then the
//! things on the island, then the people who handle them, then the walls
//! and the book that point at all of those.
//!
//! To save something new in a part that already saves, add a field with
//! `#[serde(default)]` to that part's `Saved`: older saves read as if it
//! had never happened. A part that has never saved anything gets a file of
//! its own and three lines here. The sections share one flat list of
//! keys in the file, so a key belongs to one part only and a retired key is
//! never used again for something else. `tests/saves.rs` reads a save
//! written by every format the game has ever had.

mod cargo;
mod community;
mod exploration;
mod history;
mod machine;
mod walls;

use super::Game;
use crate::face::Face;
use crate::ferry::Ferry;
use crate::cargo::Item;
use crate::island;
use crate::roster::{self, Map, Remap};
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// 5: everything is named, so the island's lists can change under a save
/// (see `roster`).
const VERSION: u32 = 5;

#[derive(Serialize, Deserialize)]
struct Save {
    version: u32,
    seed: u32,
    clock: f64,
    #[serde(flatten)]
    exploration: exploration::Saved,
    #[serde(flatten)]
    machine: machine::Saved,
    #[serde(flatten)]
    cargo: cargo::Saved,
    #[serde(flatten)]
    community: community::Saved,
    #[serde(flatten)]
    walls: walls::Saved,
    #[serde(flatten)]
    history: history::Saved,
}

impl Game {
    pub fn save(&self) -> String {
        let save = Save {
            version: VERSION,
            seed: self.world.seed,
            clock: self.clock,
            exploration: self.save_exploration(),
            machine: self.save_machine(),
            cargo: self.save_cargo(),
            community: self.save_community(),
            walls: self.save_walls(),
            history: self.save_history(),
        };
        serde_json::to_string_pretty(&save).unwrap()
    }

    /// Returns to a saved moment. Fails, changing nothing, if the text is not
    /// a save of this island.
    pub fn load(&mut self, text: &str) -> Result<(), String> {
        let save: Save = serde_json::from_str(text).map_err(|e| format!("not a Tango save: {e}"))?;
        if !matches!(save.version, 1..=VERSION) || save.seed != self.world.seed {
            return Err("this save is from a different island".into());
        }
        if !Vec3::from(save.machine.rover.pos).is_finite() {
            return Err("the save is damaged".into());
        }
        let fresh = island::stock(&self.world);
        let mut now = self.remap(&save, &fresh);
        self.clock = save.clock;
        // The ferry is wherever that hour has it; a rover saved on its deck
        // is already standing there.
        self.ferry = Ferry::at(self.minute_of_day());
        if let Some(deck) = &self.world.deck {
            self.ferry.moor(deck);
        }
        self.load_exploration(&save.exploration);
        self.load_machine(save.machine);
        self.load_cargo(fresh, &save.cargo, save.version, &now);
        self.load_community(&save.community, &now);
        self.lift_off_the_old_jetty(save.version);
        self.over = 0.0;
        self.charging = false;
        self.face = Face::default();
        self.events.clear();
        self.was_over = self.rover.tipped();
        now.holes = self.load_walls(save.walls, &now);
        self.load_history(save.history, &now);
        self.owe();
        self.take_stock(true);
        self.look_up();
        Ok(())
    }

    /// Where everything the save counted is in today's lists. Saves from
    /// before they named things are read against the island as it was.
    fn remap(&self, save: &Save, fresh: &[Item]) -> Remap {
        let old = save.version < 5;
        let names = |named: Vec<String>, was: &[&str]| if old && named.is_empty() { was.iter().map(|s| s.to_string()).collect() } else { named };
        let people = names(save.community.people.iter().map(|p| p.name.clone()).collect(), &roster::v4::PEOPLE);
        let items = names(save.cargo.items.iter().map(|i| i.tag.clone()).filter(|_| !old).collect(), &roster::v4::ITEMS);
        let errands = names(save.community.errands.iter().map(|e| e.key.clone()).filter(|_| !old).collect(), &roster::v4::ERRANDS);
        let places = &save.exploration.places;
        Remap {
            people: Map::named(&people, self.people.len(), |name| self.people.iter().position(|p| p.name == name)),
            errands: Map::named(&errands, self.errands.len(), |key| self.errands.iter().position(|e| fresh.get(e.item).is_some_and(|i| i.tag == key))),
            places: if places.is_empty() { Map::same(self.world.places.len()) } else { Map::named(places, self.world.places.len(), |name| self.world.place_named(name)) },
            items: Map::named(&items, fresh.len(), |tag| island::tagged(fresh, tag)),
            holes: Map::same(0),
        }
    }
}
