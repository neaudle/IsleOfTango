// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::events::ExplorationEvent::{Found, Signpost};
use super::{Event, Game, SIGN_READ};
use glam::Vec3Swizzles;

impl Game {
    pub(super) fn survey(&mut self) {
        let here = self.rover.pos.xz();
        // Remember good footing every so often, for a recovery to return to.
        let r = &self.rover;
        let dry = self.world.ground(here.x, here.y).water.is_none();
        if dry && r.grounded_wheels() == 4 && r.up().y > 0.85 && !r.flooded && r.vel.length() < 9.0 && !self.on_ferry() {
            self.safe = (here, r.heading());
        }
        if let Some(i) = self.world.place_at(here)
            && self.found[i].is_none()
        {
            self.found[i] = Some(self.clock);
            self.events.push(Event::Exploration(Found(i)));
        }
        // Close enough to a signpost to read it.
        for (i, sign) in self.world.signs.iter().enumerate() {
            if sign.pos.distance(here) < SIGN_READ {
                let mut news = false;
                for f in &sign.fingers {
                    news |= !self.heard[f.place] && self.found[f.place].is_none();
                    self.heard[f.place] = true;
                }
                if news {
                    self.events.push(Event::Exploration(Signpost(i)));
                }
            }
        }
    }
}
