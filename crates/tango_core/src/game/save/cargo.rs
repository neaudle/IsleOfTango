// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Every loose thing on the island, what the claw has hold of, and the
//! dinner tins.

use crate::arm::{Arm, ArmSave, Held};
use crate::cargo::{Item, ItemSave};
use crate::game::Game;
use crate::roster::Remap;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(super) struct Saved {
    #[serde(default)]
    pub(super) items: Vec<ItemSave>,
    #[serde(default)]
    arm: Option<ArmSave>,
    /// For each tin: is dinner in it, and when that next changes.
    #[serde(default)]
    tins: Vec<(bool, Option<f64>)>,
}

impl Game {
    pub(super) fn save_cargo(&self) -> Saved {
        Saved {
            items: self.items.iter().map(Item::save).collect(),
            arm: Some(self.arm.save()),
            tins: self.tins.iter().map(|t| (t.full, t.turns)).collect(),
        }
    }

    /// Start from the island's own stock (`fresh`) and put back whatever
    /// the save knew about each thing. The rover is already where it was.
    pub(super) fn load_cargo(&mut self, fresh: Vec<Item>, saved: &Saved, now: &Remap) {
        self.items = fresh;
        self.arm = Arm::stock(&self.rover);
        for (was, saved) in saved.items.iter().enumerate() {
            if let Some(item) = now.items.get(was).map(|i| &mut self.items[i])
                && Some(item.kind) == saved.kind
            {
                item.restore(saved);
            }
        }
        if let Some(arm) = &saved.arm {
            // The claw lets go of a thing the island no longer has.
            let held = arm.held.and_then(|h| Some(Held { item: now.items.get(h.item)?, ..h }));
            self.arm.restore(&ArmSave { held, ..*arm }, &self.items);
        }
        self.jetty_power = self.battery_in_cradle();
        for t in 0..self.tins.len() {
            let (full, turns) = saved.tins.get(t).copied().unwrap_or((t == 0, None));
            self.tins[t].full = full;
            self.tins[t].turns = turns;
            let it = &mut self.items[self.tins[t].item];
            it.carried = self.shelves.iter().any(|shelf| shelf[t].0.distance(it.pos) < 0.05);
        }
    }
}
