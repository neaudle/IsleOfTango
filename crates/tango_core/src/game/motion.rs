// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Game;
use crate::cargo::{self, Item};
use crate::chompy::{self, Task};
use crate::line::{self, Around, End, Line, Stage};
use crate::people::{Bearing, Doing, Resident};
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
        // Sat on something that is moving, they go with it.
        let vel = p.body.as_ref().filter(|_| p.doing == Doing::Riding).map_or(Vec3::ZERO, |b| b.pace());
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

    /// All that Chompy's grapnel or its cable could meet.
    pub fn around(&self) -> Around<'_> {
        Around { world: &self.world, rover: &self.rover, items: &self.items, trailer: self.trailer.as_ref(), people: &self.people }
    }

    /// Have Chompy spit his grapnel at a place. His jaws need to be empty, and it home.
    pub fn cast(&mut self, to: Vec3) -> bool {
        let free = self.arm.held.is_none() && self.arm.line.is_none() && matches!(self.arm.chompy.task, Task::Rest | Task::Miss(_));
        if free {
            self.arm.line = Some(Line::aimed(to));
            self.arm.chompy.start(Task::Line);
        }
        free
    }

    /// What the grapnel has caught in.
    pub fn on_line(&self) -> Option<End> {
        self.arm.line.as_ref()?.fast()
    }

    /// Have it let go of that and come home.
    pub fn uncast(&mut self) {
        let Some(end) = self.on_line() else { return };
        let at = self.around().end(end);
        if let Some(line) = &mut self.arm.line {
            line.let_go(at);
        }
    }

    /// The cable as drawn this frame, from the root of the boom out by every
    /// corner to the grapnel, and the way that points. None while it is in his mouth.
    pub fn shown_line(&self) -> Option<(Vec<Vec3>, Vec3)> {
        let line = self.arm.line.as_ref()?;
        let (pos, rot) = self.shown_rover();
        let from = pos + rot * self.arm.spec.base;
        let end = match line.stage {
            Stage::Out { at, going, .. } => self.shown(at, going),
            Stage::Home { at } => at,
            Stage::Aim { .. } => return None,
            Stage::Fast(End::Item { i, on }) => {
                let it = &self.items[i];
                let (pos, rot) = self.shown_pose(it.pos, it.rot, it.vel, it.ang);
                pos + rot * on
            }
            Stage::Fast(end) => self.around().end(end),
        };
        let last = line.bends.last().copied().unwrap_or(from);
        let path = [from].into_iter().chain(line.bends.iter().copied()).chain([end]).collect();
        Some((path, (end - last).normalize_or(rot * Vec3::NEG_Z)))
    }

    pub(super) fn drive_arm(&mut self) {
        self.arm.chompy.eager = self.arm.held.is_some_and(|h| !self.arm.chompy.took_off && self.could_fit(h.item));
        self.arm.chompy.bed = match (self.arm.chompy.task, &self.trailer) {
            (Task::Lay(at), Some(t)) if t.holds(at) => -t.folded(&self.rover).0,
            _ => 0.0,
        };
        self.arm.chompy.rise = match (self.arm.held, &self.trailer) {
            (Some(held), Some(t)) => t.boxes_in(&self.items[held.item]),
            _ => 0.0,
        };
        let around = Around { world: &self.world, rover: &self.rover, items: &self.items, trailer: self.trailer.as_ref(), people: &self.people };
        match chompy::step(&mut self.arm, &around, &self.rover, STEP) {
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
        let mut all = vec![&mut self.rover];
        all.extend(self.trailer.as_mut().map(|t| &mut t.body));
        all.extend(self.drays.iter_mut().map(|d| &mut d.body));
        cargo::forces(&mut self.items, &self.world, &mut all, STEP);
        if line::step(&mut self.arm, &self.world, &mut self.rover, &mut self.items, self.trailer.as_mut(), &self.people, STEP) {
            self.arm.chompy.start(Task::Draw);
        }
        self.arm.hold(&self.world, &mut self.rover, &mut self.items, STEP);
        let braked = Controls { handbrake: input.handbrake || self.arm.line.as_ref().is_some_and(|l| l.brakes), ..*input };
        let input = &braked;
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
        self.move_drays();
        cargo::integrate(&mut self.items, STEP);
    }

    pub(super) fn track_tip(&mut self) {
        self.over = if self.rover.tipped() && self.rover.vel.length() < 1.0 { self.over + STEP } else { 0.0 };
    }
}
