// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's tail hook and whatever is on it (`tow.rs`).

use super::{Event, Game};
use crate::game::events::TowEvent;
use crate::tow::Change;

impl Game {
    /// The thing on the tail hook, if anything is.
    pub fn towing(&self) -> Option<usize> {
        self.tow.item()
    }

    /// Let the sled go where it stands.
    pub fn cast_off(&mut self) -> bool {
        match self.tow.let_go() {
            Some(i) => {
                self.record(Event::Tow(TowEvent::CastOff(i)));
                true
            }
            None => false,
        }
    }

    /// The loose things riding on a sled: resting on its deck and going
    /// where it goes.
    pub fn sled_load(&self, sled: usize) -> Vec<usize> {
        let s = &self.items[sled];
        (0..self.items.len())
            .filter(|&i| {
                let it = &self.items[i];
                let local = s.rot.inverse() * (it.pos - s.pos);
                i != sled && !it.carried && self.arm.held.is_none_or(|h| h.item != i) && local.x.abs() < s.half.x + 0.04 && local.z.abs() < s.half.z + 0.04 && local.y > 0.0 && local.y < s.half.y + 0.45 && it.vel.distance(s.vel) < 1.0
            })
            .collect()
    }

    /// Weight on the hook: the sled and what it carries, kg.
    pub fn towed_kg(&self) -> f32 {
        self.towing().map_or(0.0, |s| self.items[s].mass + self.sled_load(s).iter().map(|&i| self.items[i].mass).sum::<f32>())
    }

    pub(super) fn pull_tow(&mut self) {
        let held = self.arm.held.map(|h| h.item);
        match self.tow.step(&mut self.rover, &mut self.items, held) {
            Some(Change::Hitched(i)) => self.events.push(Event::Tow(TowEvent::Hitched(i))),
            Some(Change::Slipped(i)) => self.events.push(Event::Tow(TowEvent::Slipped(i))),
            None => {}
        }
    }
}
