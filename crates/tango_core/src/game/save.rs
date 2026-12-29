// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Saving, and returning to a saved moment.
//!
//! Restore the island and its named lists first. Independent sections
//! load once the rover, people, cargo and buildings are in place.
//! Every file in `save/sections/` is one of them and is found by the build;
//! there is no list to add it to. Each owns one permanent JSON key, its
//! file name, and they load in name order.
//! Add fields with serde defaults and handle a missing section in load.
//! The original flat fields remain reserved for saves going back to v1.

mod cargo;
mod community;
mod exploration;
mod machine;
mod walls;

use super::Game;
use crate::face::Face;
use crate::ferry::Ferry;
use crate::island;
use crate::roster::{self, Map, Remap};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Carry sections from other builds through a session without interpreting
/// them. Read this map last, after serde has consumed the known flat fields.
pub(super) type Unrecognized = std::collections::BTreeMap<String, serde_json::Value>;

macro_rules! sections {
    ($($name:ident $file:literal,)*) => {
        $(
            #[path = $file]
            pub(super) mod $name;
        )*

        #[derive(Serialize, Deserialize)]
        struct Sections {
            $(#[serde(default)] $name: $name::Saved,)*
            #[serde(flatten)]
            unrecognized: Unrecognized,
        }

        impl Sections {
            fn save(game: &Game) -> Self {
                Self {
                    $($name: $name::save(&game.$name),)*
                    unrecognized: game.unrecognized_sections.clone(),
                }
            }

            fn load(self, game: &mut Game, now: &Remap) {
                $(game.$name = $name::load(&game.world, game.clock, self.$name, now);)*
                game.unrecognized_sections = self.unrecognized;
            }
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/sections.rs"));

/// 5: everything is named, so the island's lists can change under a save
/// (see `roster`).
const VERSION: u32 = 5;

#[derive(Serialize, Deserialize)]
struct Save {
    version: u32,
    seed: u32,
    clock: f64,
    #[serde(default)]
    carry: f32,
    // Time since the ledger last sampled cargo and the rover odometer.
    #[serde(default)]
    survey_timer: f32,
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
    sections: Sections,
}

impl Game {
    pub fn save(&self) -> String {
        let encode = self.deferred_save();
        encode()
    }

    /// Capture one simulation instant. The returned encoder owns its data,
    /// so formatting a large island can run alongside the next frame.
    pub fn deferred_save(&self) -> impl FnOnce() -> String + Send + use<> {
        let save = Save {
            version: VERSION,
            seed: self.world.seed,
            clock: self.clock,
            carry: self.carry,
            survey_timer: self.survey_timer,
            exploration: self.save_exploration(),
            machine: self.save_machine(),
            cargo: self.save_cargo(),
            community: self.save_community(),
            walls: self.save_walls(),
            sections: Sections::save(self),
        };
        move || serde_json::to_string_pretty(&save).unwrap()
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
        self.clock = save.clock;
        self.world.set_tide(crate::tide::level(self.clock));
        self.carry = save.carry.clamp(0.0, super::STEP);
        // The ferry is wherever that hour has it; a rover saved on its deck
        // is already standing there.
        self.ferry = Ferry::at(self.minute_of_day());
        if let Some(deck) = &self.world.deck {
            self.ferry.moor(deck);
        }
        // Resolve every reference against the rosters we are about to
        // populate, never those of the session being replaced.
        let fresh = island::stock(&self.world);
        (self.people, self.errands) = island::people(&self.world);
        let residents = index(self.people.iter().map(|p| p.name));
        let jobs = index(self.errands.iter().map(|e| fresh[e.item].tag));
        let stock = index(fresh.iter().map(|i| i.tag));
        let old = save.version < 5;
        let unnamed_people = old && save.community.people.is_empty();
        let mut now = Remap {
            people: remap(&residents, self.people.len(), &save.community.people, |p| &p.name, unnamed_people.then_some(&roster::v4::PEOPLE)),
            errands: remap(&jobs, self.errands.len(), &save.community.errands, |e| &e.key, old.then_some(&roster::v4::ERRANDS)),
            items: remap(&stock, fresh.len(), &save.cargo.items, |i| &i.tag, old.then_some(&roster::v4::ITEMS)),
            places: self.load_exploration(&save.exploration),
            holes: Map::same(0),
        };
        self.load_machine(save.machine);
        self.load_cargo(fresh, &save.cargo, save.version, &now);
        self.load_community(&save.community, &now, &residents);
        self.lift_off_the_old_jetty(save.version);
        self.over = 0.0;
        self.charging = false;
        self.face = Face::default();
        self.events.clear();
        self.was_over = self.rover.tipped();
        now.holes = self.load_walls(save.walls, &now);
        let surveyed = !save.sections.ledger.last.is_empty();
        save.sections.load(self, &now);
        self.hitch.restore(&self.items);
        self.own_what_is_fitted();
        self.owe();
        // The saved charge already counts what is in a fitted pack, so it
        // must not be added again as if the pack had just gone on.
        self.rover.fit_kit(&self.kit);
        self.keep_kit();
        // Keep the last observation until the next survey. Taking a new
        // one here silently discards distance and changes of custody since
        // that observation. Saves without a survey need a baseline.
        self.survey_timer = save.survey_timer.clamp(0.0, 1.0);
        if !surveyed {
            self.take_stock(true);
        }
        self.look_up();
        Ok(())
    }
}

/// Names are unique on the island. Keep the first match as in a linear search.
fn index<K: Eq + std::hash::Hash>(names: impl Iterator<Item = K>) -> HashMap<K, usize> {
    let mut by_name = HashMap::with_capacity(names.size_hint().0);
    for (i, name) in names.enumerate() {
        by_name.entry(name).or_insert(i);
    }
    by_name
}

/// Early saves counted some lists without recording their names.
fn remap<T>(
    current: &HashMap<&str, usize>,
    len: usize,
    saved: &[T],
    name: impl Fn(&T) -> &str,
    legacy: Option<&[&str]>,
) -> Map {
    let find = |key: &str| current.get(key).copied();
    match legacy {
        Some(names) => Map::named(names, len, find),
        None => Map::named(saved.iter().map(name), len, find),
    }
}
