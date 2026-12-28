// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Every board wall that has been gone through, mended or not.

use crate::game::Game;
use crate::roster::{Map, Remap};
use crate::walls::Hole;
use glam::Vec3Swizzles;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(super) struct Saved {
    #[serde(default)]
    holes: Vec<Hole>,
    /// For each hole, where the middle of its building stands.
    #[serde(default)]
    hole_sites: Vec<[f32; 2]>,
}

impl Game {
    pub(super) fn save_walls(&self) -> Saved {
        Saved { holes: self.holes.clone(), hole_sites: self.holes.iter().map(|h| self.world.obstacles[h.ob].centre.xz().to_array()).collect() }
    }

    /// The people and the loose things are already back. Says where each
    /// saved hole now is.
    pub(super) fn load_walls(&mut self, saved: Saved, now: &Remap) -> Map {
        self.fit_walls(saved.holes, &saved.hole_sites, now)
    }
}
