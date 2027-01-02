// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Game;
use crate::cargo::{self, Item};
use crate::chompy::{self, Task};
use crate::people::{Bearing, Doing, Resident};
use crate::rover::{Controls, STEP};
use glam::{Quat, Vec3};

/// Once the wheels have dug for this long, Chompy lets on that he could help, s.
const ITCHES: f32 = 0.7;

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

    /// Seconds since the last step, for what works out its own place from that.
    pub fn carried_over(&self) -> f32 {
        self.carry
    }

    /// Somebody as drawn this frame, wherever in their turn it falls.
    pub fn shown_person(&self, p: &Resident) -> Bearing {
        let now = p.now(self.carry);
        // Sat on something that is moving, they go with it.
        let vel = p.body.as_ref().filter(|_| matches!(p.doing, Doing::Riding | Doing::Boating | Doing::Swinging)).map_or(Vec3::ZERO, |b| b.pace());
        Bearing { pos: self.shown(now.pos, vel), ..now }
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

    /// Set Chompy to hauling the rover along this way, bite after bite, or to
    /// finishing the one he is on if not `again`. Not with his mouth full.
    pub fn haul(&mut self, way: Vec3, again: bool) {
        let way = way.with_y(0.0).normalize_or(self.rover.forward());
        if let Task::Haul(..) = self.arm.chompy.task {
            self.arm.chompy.task = Task::Haul(way, again);
        } else if self.arm.held.is_none() && !self.rover.tipped() {
            self.arm.plant = None;
            self.arm.chompy.start(Task::Haul(way, again));
        }
    }

    pub(super) fn drive_arm(&mut self) {
        self.pickup_seconds = (self.pickup_seconds - STEP).max(0.0);
        let bracing_rider = self.arm.chompy.task == Task::Rest && self.bed_passenger();
        let digs = !bracing_rider && self.bogged > ITCHES && self.rover.throttle.abs() > 0.4;
        self.arm.chompy.itches = digs.then(|| self.rover.forward() * self.rover.throttle.signum());
        if bracing_rider {
            // Looking back up at the passenger folds the head into their hands.
            self.arm.chompy.notice = None;
            self.arm.chompy.spotted_coin = false;
        }
        self.arm.chompy.eager = self.arm.held.is_some_and(|h| (!self.arm.chompy.took_off || self.room_for(h.item)) && self.could_fit(h.item));
        self.arm.chompy.bed = match (self.arm.chompy.task, &self.trailer) {
            (Task::Lay(at), Some(t)) if t.holds(at) => -t.folded(&self.rover).0,
            _ => 0.0,
        };
        self.arm.chompy.rise = self.arm.held.map_or(0.0, |held| {
            let it = &self.items[held.item];
            self.trailer.as_ref().map_or(0.0, |t| t.boxes_in(it)).max(crate::chompy::hangs_behind(&self.rover, it))
        });
        if self.near_enough() {
            self.claw_open();
        }
        match chompy::step(&mut self.arm, &self.world, &self.rover, &self.items, STEP) {
            chompy::Does::Close => {
                let after = self.arm.chompy.task;
                if let Some(i) = self.arm.close(&mut self.items, &self.rover) {
                    let item = &mut self.items[i];
                    if item.kind == cargo::ItemKind::Kolikko && self.wallet.credit(1) {
                        self.arm.open();
                        // Retain its stock tag and index for checkpoints and older islands.
                        item.carried = true;
                        item.pos = cargo::ADRIFT;
                        item.vel = Vec3::ZERO;
                        item.ang = Vec3::ZERO;
                        self.pickup_seconds = 1.6;
                    }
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
            chompy::Does::Fit(slot) => self.fit_held(slot),
            chompy::Does::Strip(item) => self.strip(item),
            chompy::Does::Plucked => self.pluck(),
            chompy::Does::Poured => self.pour(),
            chompy::Does::Nothing => {}
        }
        if bracing_rider {
            // Offer the upper link as a steady brace, with room for the wrist
            // and jaws ahead of the passenger's hands.
            self.arm.aim(0.0, 0.73);
            self.arm.want_len = (self.arm.spec.min_len + 0.18).min(self.arm.spec.max_len);
            self.arm.want_bow = [0.0; 2];
        }
        let load = self.arm.held.and_then(|h| self.items.get(h.item)).map_or(0.0, Item::unwieldy);
        self.arm.drive(&self.world, &self.rover, load, STEP);
    }

    pub(super) fn move_rover_and_cargo(&mut self, input: &Controls) {
        let bare = (self.rover.spec.mass, self.rover.spec.balance);
        crate::people::lift::load_rack(&self.people, &self.items, &mut self.rover);
        match &mut self.trailer {
            Some(t) => cargo::forces(&mut self.items, &self.world, &mut [&mut self.rover, &mut t.body], STEP),
            None => cargo::forces(&mut self.items, &self.world, &mut [&mut self.rover], STEP),
        }
        self.arm.hold(&self.world, &mut self.rover, &mut self.items, STEP);
        if let Some(t) = &mut self.trailer {
            t.step(&self.world, &mut self.rover, input, self.sky.wet, STEP);
            let b = &t.body;
            if !b.pos.is_finite() || !b.vel.is_finite() || !b.rot.is_finite() {
                let (at, heading) = crate::island::TRAILER;
                *t = crate::trailer::Trailer::parked(&self.world, at, heading);
            }
        } else {
            self.rover.step(&self.world, input, STEP, self.sky.wet);
        }
        (self.rover.spec.mass, self.rover.spec.balance) = bare;
        cargo::integrate(&mut self.items, STEP);
    }

    pub(super) fn track_tip(&mut self) {
        self.over = if self.rover.tipped() && self.rover.vel.length() < 1.0 { self.over + STEP } else { 0.0 };
    }
}
