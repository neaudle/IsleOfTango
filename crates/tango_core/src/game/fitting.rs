// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Parts going on the rover and coming off it (`rover/parts.rs`).

use super::Game;
use crate::chompy::Task;
use crate::rover::RoverSpec;
use crate::rover::parts::{self, Slot};
use glam::{Quat, Vec3};

impl Game {
    /// Whether this part could go on the rover here and now: anywhere it
    /// stands still on its wheels, however steep.
    pub fn could_fit(&self, item: usize) -> bool {
        let r = &self.rover;
        self.items[item].kind.slot().is_some() && !r.tipped() && r.grounded_wheels() >= 3 && r.vel.length() < 0.3
    }

    /// Put on what is in the claw. What was there before is in the claw instead.
    pub(super) fn fit_held(&mut self) {
        let Some(item) = self.arm.held.map(|h| h.item) else { return };
        if !self.could_fit(item) {
            return self.arm.chompy.start(Task::Draw);
        }
        self.arm.open();
        let Some(old) = self.fit(item) else { return self.arm.chompy.start(Task::Rest) };
        let (at, turn) = (self.arm.grip(&self.rover), self.arm.claw_rot(&self.rover));
        self.items[old].stand(at, turn);
        self.arm.take(&self.items[old], old, &self.rover);
        self.arm.chompy.start(Task::Draw);
        self.arm.chompy.took_off = true;
    }

    /// Put this part on, and give back what was in its place, which has yet to
    /// be set down somewhere. The rover rises or settles on what it has now.
    pub fn fit(&mut self, item: usize) -> Option<usize> {
        let old = parts::in_slot(&self.items, self.items[item].kind.slot()?).filter(|&old| old != item);
        if let Some(old) = old {
            (self.items[old].fitted, self.items[old].carried) = (false, false);
        }
        (self.items[item].fitted, self.items[item].carried) = (true, true);
        self.rover.spec = RoverSpec::with(parts::fitted(&self.items).map(|(_, kind)| kind));
        // The spring stays as it is unless it was that which came off.
        self.rover.wound = self.rover.wound.min(self.rover.spec.winds);
        self.rover.stir();
        old
    }

    /// A hat stays on as long as the head it is on stays up and dry.
    pub(super) fn mind_the_hat(&mut self) {
        if !(self.rover.tipped() || self.rover.swimming()) {
            return;
        }
        let Some(hat) = parts::in_slot(&self.items, Slot::Hat) else { return };
        let r = &self.rover;
        let it = &mut self.items[hat];
        (it.fitted, it.carried) = (false, false);
        // Clear of the machine it came off, whichever way up that is.
        it.stand(r.pos + r.forward() * 0.45 + Vec3::Y * 0.4, Quat::from_rotation_y(-r.heading()));
        it.vel = r.vel * 0.7 + Vec3::Y * 1.2;
    }
}
