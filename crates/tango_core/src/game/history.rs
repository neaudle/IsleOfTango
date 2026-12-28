// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::{Event, Game};
use crate::ledger::{Deed, Whereabouts};
use glam::Vec3Swizzles;

impl Game {
    /// A player action between simulation steps has its own history.
    pub(super) fn record(&mut self, event: Event) {
        let start = self.events.len();
        self.events.push(event);
        self.note_since(start);
    }

    /// Only use a cursor within one action or step. The display can drain
    /// notifications between any two calls, even without advancing time.
    pub(super) fn note_since(&mut self, start: usize) {
        for i in start..self.events.len() {
            let entry = match self.events[i] {
                Event::Exploration(event) => event.history(self),
                Event::Motion(event) => event.history(self),
                Event::Service(event) => event.history(self),
                Event::Cargo(event) => event.history(self),
                Event::People(event) => event.history(self),
                Event::Bot(event) => event.history(self),
                Event::Ferry(event) => event.history(self),
                Event::Flock(event) => event.history(self),
                // Wall repairs and damage are recorded at the wall itself.
                Event::Wall(_) => None,
            };
            if let Some((deed, at)) = entry {
                self.ledger.write(self.clock, at, deed);
            }
        }
    }

    /// See where every loose thing has got to since the last look, and
    /// write down the ones that changed hands. `quietly` only takes note
    /// of where things are (a new game, a load, a rover set down by hand).
    pub(super) fn take_stock(&mut self, quietly: bool) {
        let n = self.items.len();
        self.ledger.rides.resize(n, 0.0);
        self.ledger.last.resize(n, Whereabouts::Loose);
        let moved = if quietly { 0.0 } else { (self.rover.odometer - self.ledger.odometer).clamp(0.0, 60.0) };
        self.ledger.odometer = self.rover.odometer;
        let h = self.rover.spec.body_half;
        for i in 0..n {
            let it = &self.items[i];
            let was = self.ledger.last[i];
            let local = self.rover.rot.inverse() * (it.pos - self.rover.pos);
            // A bounce on a rough road is not a fall.
            let over_rack = !it.carried && local.x.abs() < h.x + 0.05 && local.z.abs() < h.z + 0.05 && local.y > 0.0 && local.y < h.y + 0.5;
            let now = if self.arm.held.is_some_and(|held| held.item == i) {
                Whereabouts::Held
            } else if it.carried {
                Whereabouts::Kept
            } else if self.aboard(i) || (was == Whereabouts::Rack && over_rack) {
                Whereabouts::Rack
            } else {
                Whereabouts::Loose
            };
            self.ledger.last[i] = now;
            if quietly {
                continue;
            }
            // It rode this far whether it is still aboard or has just left.
            if matches!(was, Whereabouts::Held | Whereabouts::Rack) {
                self.ledger.rides[i] += moved;
            }
            let deed = match (was, now) {
                _ if was == now => None,
                (_, Whereabouts::Kept) => self.people.iter().position(|p| p.carrying == Some(i)).map(|p| Deed::Handed(p, i)),
                (Whereabouts::Held | Whereabouts::Loose, Whereabouts::Rack) => Some(Deed::Stowed(i)),
                (Whereabouts::Held, Whereabouts::Loose) => Some(Deed::SetDown(i)),
                (Whereabouts::Rack, Whereabouts::Loose) => Some(Deed::Fell(i, self.rover.vel.length() * 3.6)),
                _ => None,
            };
            if let Some(deed) = deed {
                self.ledger.write(self.clock, self.items[i].pos.xz(), deed);
            }
        }
    }
}
