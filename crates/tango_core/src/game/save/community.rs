// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Residents and their errands.

use crate::game::Game;
use crate::people::{self, ErrandSave, PersonSave, Resident, Stage};
use crate::roster::Remap;
use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize)]
pub(super) struct Saved {
    #[serde(default)]
    pub(super) people: Vec<PersonSave>,
    #[serde(default)]
    pub(super) errands: Vec<ErrandSave>,
}

impl Game {
    pub(super) fn save_community(&self) -> Saved {
        Saved {
            people: self.people.iter().map(Resident::save).collect(),
            errands: self
                .errands
                .iter()
                .map(|e| ErrandSave {
                    key: self.items[e.item].tag.to_string(),
                    stage: e.stage,
                    progress: e.progress,
                    delivered: e.delivered,
                    finished: e.finished,
                    known: e.known,
                    told: e.told.map(|(who, at)| (self.people[who].name.to_string(), at.to_array())),
                })
                .collect(),
        }
    }

    /// The clock, the ferry and every loose thing are already back.
    pub(super) fn load_community(&mut self, saved: &Saved, now: &Remap, residents: &HashMap<&str, usize>) {
        // The ferry is already where this hour has it, and its hand on it.
        for p in &mut self.people {
            p.man_station(&self.world);
        }
        for (was, saved) in saved.errands.iter().enumerate() {
            let Some(errand) = now.errands.get(was).map(|e| &mut self.errands[e]) else {
                continue;
            };
            errand.stage = saved.stage;
            errand.progress = saved.progress.clamp(0.0, 1.0);
            errand.delivered = saved.delivered;
            errand.finished = saved.finished;
            errand.known |= saved.known;
            errand.told = saved.told.as_ref().and_then(|(name, at)| Some((*residents.get(name.as_str())?, Vec2::from(*at))));
            if errand.stage != Stage::Waiting
                && let Some(item) = self.items.get_mut(errand.item)
            {
                item.pos = errand.bench;
                item.rot = Quat::from_rotation_y(-errand.bench_yaw);
                item.vel = Vec3::ZERO;
                item.ang = Vec3::ZERO;
                item.carried = true;
            }
        }
        people::settle(&mut self.people, &self.errands, &self.world, self.clock);
        let population = self.people.len();
        for (was, person) in saved.people.iter().enumerate() {
            if let Some(i) = now.people.get(was) {
                self.people[i].restore(&self.world, &self.ferry, population, person);
            }
        }
    }
}
