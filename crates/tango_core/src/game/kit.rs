// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Keeping the rover and its kit agreed: what is fitted is part of the
//! machine, and a fitting set down on the lid seats there.

use super::{Event, Game};
use crate::game::events::KitEvent;
use crate::cargo::ItemKind;
use crate::kit::{End, Fitting, INSET, Layout, SEAT};
use crate::rover::{GRAVITY, STEP};
use glam::Vec3;

impl Game {
    /// Take every fitting off and lay it out where the island keeps it:
    /// how a new driver finds the depot's old cooler.
    pub fn strip_kit(&mut self) {
        // The crane stays on: something has to pick up the rest.
        self.kit.fitted.clear();
        self.kit.layout = Layout::default();
        self.arm.stand(&self.rover, self.kit.layout.crane);
        self.arm.stow();
        self.kit.seating = None;
        for it in self.items.iter_mut().filter(|it| Fitting::of(it.kind).is_some_and(|f| f != Fitting::Crane)) {
            it.carried = false;
            it.send_home();
        }
        self.keep_kit();
        self.take_stock(true);
    }

    /// Put a fitting on by hand (tools and tests): the first thing of its sort.
    pub fn fit(&mut self, fitting: Fitting) {
        if !self.kit.has(fitting)
            && let Some(i) = self.items.iter().position(|it| Fitting::of(it.kind) == Some(fitting))
        {
            let start = self.events.len();
            self.seat(i);
            self.keep_kit();
            self.note_since(start);
        }
    }

    /// The fitting that is settling on the lid, and how nearly it has seated (0..1).
    pub fn seating(&self) -> Option<(usize, f32)> {
        self.kit.seating.map(|(i, t)| (i, (t / SEAT).clamp(0.0, 1.0)))
    }

    /// Close the claw, on a loose thing or on a fitting it can lift off its
    /// mount (`Fitting::mount`): that one comes away in the claw.
    pub(super) fn claw_takes(&mut self) -> Option<usize> {
        let liftable: Vec<usize> = (0..self.items.len())
            .filter(|&i| self.kit.wears(self.items[i].tag) && Fitting::of(self.items[i].kind).is_some_and(|f| f.mount(&self.rover.spec).is_some()))
            .collect();
        for &i in &liftable {
            self.items[i].carried = false;
        }
        let took = self.arm.close(&mut self.items, &self.rover);
        for &i in &liftable {
            if took == Some(i) {
                let tag = self.items[i].tag;
                self.kit.fitted.retain(|t| t != tag);
                self.items[i].vel = self.rover.point_vel(self.items[i].pos);
                self.events.push(Event::Kit(KitEvent::Unfitted(i)));
            } else {
                self.items[i].carried = true;
            }
        }
        if took.is_some_and(|i| liftable.contains(&i)) {
            self.keep_kit();
        }
        took
    }

    pub(super) fn seat(&mut self, i: usize) {
        let Some(fitting) = Fitting::of(self.items[i].kind) else { return };
        if fitting == Fitting::Crane {
            self.kit.layout.crane.get_or_insert(End::Nose);
            self.events.push(Event::Kit(KitEvent::Fitted(i)));
            return;
        }
        // One pennant at a time: the old one drops off beside the rover.
        if let Some(old) = self.kit.tag(fitting).map(str::to_string) {
            self.kit.fitted.retain(|t| *t != old);
            if let Some(o) = self.items.iter().position(|it| it.tag == old) {
                let r = &self.rover;
                let h = r.spec.body_half;
                let (at, vel) = (r.pos + r.rot * Vec3::new(-(h.x + 0.16), 0.05, h.z - 0.04), r.vel);
                let it = &mut self.items[o];
                it.carried = false;
                it.pos = at;
                it.vel = vel;
                it.ang = Vec3::ZERO;
                it.wake();
                self.events.push(Event::Kit(KitEvent::Shed(o)));
            }
        }
        self.kit.fitted.push(self.items[i].tag.to_string());
        if self.arm.held.is_some_and(|h| h.item == i) {
            self.arm.open();
        }
        self.events.push(Event::Kit(KitEvent::Fitted(i)));
    }

    /// Each step: a fitted thing rides in the machine, and a loose one that
    /// has come to rest on the lid seats.
    pub(super) fn keep_kit(&mut self) {
        let mut resting = None;
        for i in 0..self.items.len() {
            if Fitting::of(self.items[i].kind).is_none() {
                continue;
            }
            if self.kit.wears(self.items[i].tag) {
                // What the claw can lift off rides where it is mounted, and
                // its weight bears on the machine there.
                let mount = Fitting::of(self.items[i].kind).and_then(|f| f.mount(&self.rover.spec)).map(|at| self.rover.pos + self.rover.rot * at);
                if let Some(at) = mount {
                    self.rover.shove(at, Vec3::NEG_Y * self.items[i].mass * GRAVITY);
                }
                let faces = if self.items[i].kind == ItemKind::Winch { self.kit.layout.winch } else { End::Nose };
                let it = &mut self.items[i];
                it.carried = true;
                it.pos = mount.unwrap_or(self.rover.pos);
                it.rot = self.rover.rot * faces.facing();
                it.vel = Vec3::ZERO;
                it.ang = Vec3::ZERO;
            } else if resting.is_none()
                && self.arm.held.is_none_or(|h| h.item != i)
                && self.aboard(i)
                && self.items[i].vel.distance(self.rover.point_vel(self.items[i].pos)) < 0.12
            {
                resting = Some(i);
            }
        }
        self.kit.seating = match (resting, self.kit.seating) {
            (Some(i), Some((was, t))) if was == i => Some((i, t + STEP)),
            (Some(i), _) => Some((i, 0.0)),
            (None, _) => None,
        };
        if let Some((i, t)) = self.kit.seating
            && t >= SEAT
        {
            self.kit.seating = None;
            // Set down by the claw, a winch goes in beside the crane, where
            // the rack has already left room.
            if self.items[i].kind == ItemKind::Winch {
                self.kit.layout.winch = self.kit.layout.crane.unwrap_or_default();
            }
            self.seat(i);
            let it = &mut self.items[i];
            it.carried = true;
            it.pos = self.rover.pos;
        }
        // The machine's own weight counts the crane on the nose. Off it, that
        // much comes off there and bears down wherever it stands instead.
        let crane = self.kit.layout.crane;
        if crane != Some(End::Nose) {
            let (h, o) = (self.rover.spec.body_half, self.rover.spec.body_offset);
            let foot = |end: End| self.rover.pos + self.rover.rot * (o + Vec3::new(0.0, h.y, end.sign() * (h.z - INSET)));
            let weight = Vec3::Y * ItemKind::Crane.build().1 * GRAVITY;
            let (nose, tail) = (foot(End::Nose), foot(End::Tail));
            self.rover.shove(nose, weight);
            if crane.is_some() {
                self.rover.shove(tail, -weight);
            }
        }
        self.arm.stand(&self.rover, crane);
        let spec = &mut self.rover.spec;
        spec.layout = self.kit.layout;
        spec.matting = self.wear.has(crate::wear::Keepsake::DeckMat);
        spec.winch = self.kit.has(Fitting::Winch);
        spec.blower = self.kit.has(Fitting::Blower);
        spec.rails = self.kit.has(Fitting::Rack);
        spec.headlamps = self.kit.has(Fitting::Lamps);
        if !self.kit.has(Fitting::Screen) {
            self.face.set(crate::face::Sign::Eyes);
        }
    }
}
