// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Game;
use crate::cargo::{self, Item};
use crate::chompy::{self, Task};
use crate::people::{Bearing, Resident};
use crate::rover::{Controls, STEP};
use glam::{Quat, Vec3};

impl Game {
    /// Real seconds that have gone by since the last physics step. Frames
    /// rarely land on a step, and something drawn where the step left it
    /// covers an uneven distance from one frame to the next.
    pub fn lead(&self) -> f32 {
        self.carry
    }

    /// Where to draw something this frame: carried on from the last step by
    /// its own velocity.
    pub fn shown(&self, pos: Vec3, vel: Vec3) -> Vec3 {
        pos + vel * self.carry
    }

    /// Somebody as drawn this frame, wherever in their turn it falls.
    pub fn shown_person(&self, p: &Resident) -> Bearing {
        let now = p.now(self.carry);
        Bearing { pos: self.shown(now.pos, Vec3::ZERO), ..now }
    }

    /// The same for something that turns as well.
    pub fn shown_pose(&self, pos: Vec3, rot: Quat, vel: Vec3, ang: Vec3) -> (Vec3, Quat) {
        (self.shown(pos, vel), (Quat::from_scaled_axis(ang * self.carry) * rot).normalize())
    }

    /// The player's rover as drawn this frame.
    pub fn shown_rover(&self) -> (Vec3, Quat) {
        let r = &self.rover;
        self.shown_pose(r.pos, r.rot, r.vel, r.ang)
    }

    /// Set Chompy to getting the rover back on its wheels, if it is off them.
    pub fn brace(&mut self) {
        if self.rover.toppled() && self.arm.chompy.task != Task::Brace {
            // With the pair of them over, one at a time.
            if let Some(t) = self.trailer.as_mut().filter(|t| t.body.tipped()) {
                t.let_go();
            }
            // It takes the whole of the claw.
            self.claw_open();
            self.arm.chompy.start(Task::Brace);
        }
    }

    pub(super) fn drive_arm(&mut self) {
        self.arm.chompy.eager = self.arm.held.is_some_and(|h| !self.arm.chompy.took_off && self.could_fit(h.item) && self.place_near(self.items[h.item].kind).is_none());
        self.arm.chompy.bed = match (self.arm.chompy.task, &self.trailer) {
            (Task::Lay(at), Some(t)) if t.holds(at) => -t.folded(&self.rover).0,
            _ => 0.0,
        };
        self.arm.chompy.rise = match (self.arm.held, &self.trailer) {
            (Some(held), Some(t)) => t.boxes_in(&self.items[held.item]),
            _ => 0.0,
        };
        match chompy::step(&mut self.arm, &self.world, &self.rover, &self.items, STEP) {
            chompy::Does::Close => {
                let after = self.arm.chompy.task;
                if self.arm.close(&mut self.items, &self.rover).is_some() {
                    self.arm.chompy.start(Task::Draw);
                } else {
                    // It got there, and there was nothing to close on.
                    self.arm.open();
                    let at = if let Task::Fetch(i) = after { self.items[i].pos } else { self.arm.grip(&self.rover) };
                    self.arm.chompy.start(Task::Miss(at));
                    self.arm.chompy.balked = true;
                }
            }
            chompy::Does::Open => _ = self.claw_open(),
            chompy::Does::Fit => self.fit_held(),
            chompy::Does::Nothing => {}
        }
        let load = self.arm.held.and_then(|h| self.items.get(h.item)).map_or(0.0, Item::unwieldy);
        self.arm.drive(&self.world, &self.rover, load, STEP);
    }

    pub(super) fn move_rover_and_cargo(&mut self, input: &Controls) {
        match &mut self.trailer {
            Some(t) => cargo::forces(&mut self.items, &self.world, &mut [&mut self.rover, &mut t.body], STEP),
            None => cargo::forces(&mut self.items, &self.world, &mut [&mut self.rover], STEP),
        }
        self.arm.hold(&self.world, &mut self.rover, &mut self.items, STEP);
        if let Some(t) = &mut self.trailer {
            t.step(&self.world, &mut self.rover, input, self.sky.wet, STEP);
            if t.lost(&self.world) {
                let (at, heading) = crate::island::TRAILER;
                *t = crate::trailer::Trailer::parked(&self.world, at, heading);
            }
        } else {
            self.rover.step(&self.world, input, STEP, self.sky.wet);
        }
        cargo::integrate(&mut self.items, STEP);
    }

    pub(super) fn track_tip(&mut self) {
        self.over = if self.rover.tipped() && self.rover.vel.length() < 1.0 { self.over + STEP } else { 0.0 };
    }

    pub(super) fn recover_lost_items(&mut self) {
        for i in 0..self.items.len() {
            let it = &mut self.items[i];
            if it.carried {
                continue;
            }
            let lost = !it.pos.is_finite() || !it.vel.is_finite() || !it.rot.is_finite();
            let deep = self.world.water_level(it.pos.x, it.pos.z) > it.pos.y + 0.3;
            it.sunk = if deep { it.sunk + STEP } else { 0.0 };
            // Somebody with a boat hook brings it back, eventually.
            if lost || it.sunk > 8.0 {
                self.items[i].send_home();
                if self.arm.held.is_some_and(|h| h.item == i) {
                    self.arm.open();
                }
            }
        }
    }
}
