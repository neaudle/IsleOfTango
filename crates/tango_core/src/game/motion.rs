// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::events::CargoEvent::{FishedOut, Slipped};
use crate::game::events::MotionEvent::Knock;
use super::{Event, Game};
use crate::arm::ClawEvent;
use crate::cargo;
use crate::chompy::{self, Task};
use crate::gossip::news::Deed;
use crate::people::{Bearing, Resident};
use crate::rover::{Controls, STEP};
use glam::{Quat, Vec3, Vec3Swizzles};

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

    pub(super) fn drive_arm(&mut self, input: &Controls) {
        self.arm.chompy.turned |= input.wrist != 0.0;
        match chompy::step(&mut self.arm, &self.world, &self.rover, &self.items, STEP) {
            chompy::Does::Close => {
                let after = self.arm.chompy.task;
                if let Some(i) = self.arm.close(&mut self.items, &self.rover) {
                    self.took(i);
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
            chompy::Does::Nothing => {}
        }
        let load = self.arm.held.and_then(|h| self.items.get(h.item)).map_or(0.0, |it| it.mass);
        self.arm.drive(&self.world, &self.rover, input, load, STEP);
    }

    pub(super) fn move_rover_and_cargo(&mut self, input: &Controls) {
        if self.beat > STEP {
            self.rest_rover_and_cargo();
        } else {
            self.push_rover_and_cargo(input);
        }
    }

    fn push_rover_and_cargo(&mut self, input: &Controls) {
        cargo::forces(&mut self.items, &self.world, &mut [&mut self.rover], STEP);
        self.pull_wagon();
        match self.arm.hold(&self.world, &mut self.rover, &mut self.items, STEP) {
            Some(ClawEvent::Slipped(i)) => self.events.push(Event::Cargo(Slipped(i))),
            Some(ClawEvent::Took(_) | ClawEvent::Tore) | None => {}
        }
        self.rover.hauling = self.arm.bite.filter(|_| input.reach != 0.0).map(|b| {
            let ahead = (Vec3::from(b.at) - self.rover.pos).dot(self.rover.forward());
            (-ahead * input.reach).signum()
        });
        self.rover.step(&self.world, input, STEP, self.sky.wet);
        self.strike();
        cargo::integrate(&mut self.items, STEP);
        self.hitch.trundle(&self.items, &self.world);
    }

    pub(super) fn track_tip(&mut self) {
        self.over = if self.rover.tipped() && self.rover.vel.length() < 1.0 { self.over + self.beat } else { 0.0 };
        let over = self.over > 1.0;
        if over && !self.was_over {
            self.witness(self.rover.pos.xz(), Deed::Tipped);
        }
        self.was_over = over;
    }

    pub(super) fn recover_lost_items(&mut self) {
        let dt = self.beat;
        for i in 0..self.items.len() {
            let it = &mut self.items[i];
            if it.carried {
                continue;
            }
            let lost = !it.pos.is_finite() || !it.vel.is_finite() || !it.rot.is_finite();
            let deep = self.world.tide() > it.pos.y + 0.3;
            it.sunk = if deep { it.sunk + dt } else { 0.0 };
            // Somebody with a boat hook brings it back, eventually, unless
            // it was the sea's to begin with.
            if lost || it.sunk > 8.0 {
                if self.lost_at_sea(i) {
                    continue;
                }
                self.items[i].send_home();
                if self.arm.held.is_some_and(|h| h.item == i) {
                    self.arm.open();
                }
                self.events.push(Event::Cargo(FishedOut(i)));
            }
        }
    }

    pub(super) fn record_knocks(&mut self) {
        let knock = self.rover.knock;
        self.knock_quiet -= self.beat;
        if knock > 1.8 && self.knock_quiet <= 0.0 {
            self.events.push(Event::Motion(Knock(knock)));
            self.knock_quiet = 0.4;
        }
    }
}
