// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Street lamps. They burn whenever it is dark, in a storm at noon as much as
//! at night. `near` says whether one is light enough to do something by.

use crate::game::{DUSK, Game};
use crate::world::Look;
use glam::{Vec2, Vec3Swizzles};

/// How far a lamp is light enough to do anything by, m.
const LIGHTS: f32 = 18.0;

impl Game {
    /// Which lamps are burning just now.
    pub(crate) fn see_lamps(&mut self) {
        if self.light() >= DUSK {
            self.lamplight.clear();
        } else if self.lamplight.is_empty() {
            let poles = self.world.obstacles.iter().filter(|o| o.look == Look::StreetLamp);
            self.lamplight.extend(poles.map(|o| o.centre.xz()));
        }
    }
}

/// Whether one of these is close enough to see by.
pub(crate) fn near(burning: &[Vec2], at: Vec2) -> bool {
    burning.iter().any(|l| l.distance(at) < LIGHTS)
}
