// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's tail hook and the wagon on it (`wagon.rs`).

use super::{Event, Game};
use crate::game::events::HitchEvent;
use crate::wagon::{Change, Hitch, rides};

impl Game {
    /// The wagon on the tail hook, if there is one.
    pub fn towing(&self) -> Option<usize> {
        self.hitch.item()
    }

    /// Is this in the bed of the wagon the rover is towing?
    pub fn in_tow(&self, item: usize) -> bool {
        self.towing().is_some_and(|w| rides(&self.items[item], &self.items[w])) && self.arm.held.is_none_or(|h| h.item != item)
    }

    /// The loose things in a wagon's bed.
    pub fn wagon_load(&self, wagon: usize) -> Vec<usize> {
        let held = self.arm.held.map(|h| h.item);
        (0..self.items.len()).filter(|&i| held != Some(i) && rides(&self.items[i], &self.items[wagon])).collect()
    }

    /// Weight on the hook: the wagon and what is in it, kg.
    pub fn towed_kg(&self) -> f32 {
        self.towing().map_or(0.0, |w| self.items[w].mass + self.wagon_load(w).iter().map(|&i| self.items[i].mass).sum::<f32>())
    }

    /// The pin: let the wagon go, or take one that stands where its bar
    /// reaches the hook. False if there is neither.
    pub fn work_hitch(&mut self) -> bool {
        if let Some(i) = self.hitch.let_go() {
            self.record(Event::Hitch(HitchEvent::Unhitched(i)));
        } else if let Some(i) = Hitch::in_reach(&self.rover, &self.items) {
            self.hitch.take(&self.rover, &self.items, i);
            self.record(Event::Hitch(HitchEvent::Hitched(i)));
        } else {
            return false;
        }
        // Its load comes and goes with it. Nothing was dropped.
        self.take_stock(true);
        true
    }

    pub(super) fn pull_wagon(&mut self) {
        let event = match self.hitch.step(&mut self.rover, &mut self.items) {
            Some(Change::Hitched(i)) => HitchEvent::Hitched(i),
            Some(Change::Jumped(i)) => HitchEvent::Jumped(i),
            None => return,
        };
        self.events.push(Event::Hitch(event));
        self.take_stock(true);
    }
}
