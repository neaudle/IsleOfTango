// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Lid, once it is off the Kettle. It goes down as any ball would
//! (`cargo/round.rs`) and lies where it stops. All there is to keep is that it
//! went, so that people have the one story to tell about it.

use crate::game::events::LidEvent::Landed;
use crate::game::{Event, Game};
use crate::island::{self, kettle};
use glam::{Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};

/// Further than this from its seat and it has gone, m.
const GONE: f32 = 40.0;

#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize)]
pub struct Lid {
    /// It has come down, and lain still.
    pub down: bool,
    /// Where it was at the last look. A rover under it never lets it sleep,
    /// so lying still is judged by where it has got to.
    #[serde(skip)]
    seen: Vec3,
}

impl Game {
    /// Once a real second.
    pub(crate) fn step_lid(&mut self) {
        let Some(i) = island::tagged(&self.items, "kettle-lid").filter(|_| !self.lid.down) else { return };
        let it = &self.items[i];
        let still = it.pos.distance(std::mem::replace(&mut self.lid.seen, it.pos)) < 0.05;
        if still && it.pos.xz().distance(kettle::LID) > GONE {
            self.lid.down = true;
            self.events.push(Event::Lid(Landed(i)));
        }
    }
}
