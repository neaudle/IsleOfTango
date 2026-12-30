// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Every loose thing on the island, and what the claw has hold of.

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
}

impl Game {
    pub(super) fn save_cargo(&self) -> Saved {
        Saved {
            items: self.items.iter().map(Item::save).collect(),
            arm: Some(self.arm.save()),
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
    }
}
