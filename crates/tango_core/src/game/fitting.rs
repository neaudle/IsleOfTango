// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Parts going on the rover and coming off it (`rover/parts.rs`).

use super::Game;
use crate::cargo::ItemKind;
use crate::chompy::Task;
use crate::island;
use crate::rover::RoverSpec;
use crate::rover::parts::{self, Slot};
use glam::{Quat, Vec3, Vec3Swizzles};

/// This near the middle of the depot yard there are the tools to do it, m.
const WORKSHOP: f32 = 13.0;

impl Game {
    /// Whether this part could go on the rover here and now. A hat or a cell
    /// goes on anywhere. The rest wants the depot. All of them want the rover standing still.
    pub fn could_fit(&self, item: usize) -> bool {
        let Some(slot) = self.items[item].kind.slot() else { return false };
        let room = parts::fitted(&self.items).filter(|(_, kind)| kind.slot() == Some(slot)).count() < slot.room();
        // Cells clip on, and there is nothing to be had by changing one for another.
        let anywhere = slot == Slot::Hat || slot == Slot::Cells;
        self.parked() && (room || slot != Slot::Cells) && (anywhere || self.rover.pos.xz().distance(island::START) < WORKSHOP)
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
        let slot = self.items[item].kind.slot()?;
        let there = parts::fitted(&self.items).filter(|(i, kind)| *i != item && kind.slot() == Some(slot)).count();
        let old = parts::in_slot(&self.items, slot).filter(|&old| old != item && there >= slot.room());
        if let Some(old) = old {
            (self.items[old].fitted, self.items[old].carried) = (false, false);
        }
        (self.items[item].fitted, self.items[item].carried) = (true, true);
        self.made_of();
        old
    }

    /// Work the rover out again from what is on it now.
    fn made_of(&mut self) {
        let r = &mut self.rover;
        let had = r.spec.cells;
        r.spec = RoverSpec::with(parts::fitted(&self.items).map(|(_, kind)| kind));
        // One comes full, and takes what is in it when it goes.
        r.charge = (r.charge + (r.spec.cells - had).max(0.0)).min(r.spec.cells);
        r.surging = 0.0;
        r.stir();
    }

    /// Beside a lamp with no cell in it, Chompy takes one of the rover's own
    /// off to give it. True if there was one to give.
    pub fn spare_a_cell(&mut self) -> bool {
        if self.arm.held.is_some() || !self.parked() || self.place_near(ItemKind::Cell).is_none() {
            return false;
        }
        let Some(cell) = parts::in_slot(&self.items, Slot::Cells) else { return false };
        (self.items[cell].fitted, self.items[cell].carried) = (false, false);
        self.made_of();
        let (at, turn) = (self.arm.grip(&self.rover), self.arm.claw_rot(&self.rover));
        self.items[cell].stand(at, turn);
        self.arm.take(&self.items[cell], cell, &self.rover);
        self.arm.chompy.start(Task::Draw);
        self.arm.chompy.took_off = true;
        true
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
