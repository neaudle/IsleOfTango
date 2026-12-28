// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::events::ExplorationEvent::{Found, Signpost};
use super::{Event, Game, SIGN_READ};
use glam::Vec3Swizzles;

impl Game {
    /// A tow back up is available even after stopping to try another way out.
    pub fn uphill_recovery(&self) -> bool {
        self.landing.is_some()
    }

    pub(super) fn survey(&mut self) {
        let here = self.rover.pos.xz();
        // Remember good footing every so often, for a recovery to return to.
        let r = &self.rover;
        let ground = self.world.ground(here.x, here.y);
        if ground.water.is_none() && r.grounded_wheels() == 4 && r.up().y > 0.85 && !r.flooded && r.vel.length() < 9.0 && !self.on_ferry() {
            // A steep loss of height between good footholds can end in a
            // perfectly level pocket. Give the driver room to manoeuvre there.
            let last = self.safe.0;
            let drop = self.world.height(last.x, last.y) - ground.height;
            let keep = match self.landing {
                Some(bottom) => drop > 1.0 && here.distance(bottom) < 30.0,
                None => drop > 3.0 && drop > 0.45 * here.distance(last),
            };
            if keep {
                self.landing.get_or_insert(here);
            } else {
                self.landing = None;
                self.safe = (here, r.heading());
            }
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
