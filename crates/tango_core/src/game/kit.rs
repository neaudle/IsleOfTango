// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Keeping the rover and its kit agreed: what is fitted is part of the
//! machine, and a fitting set down on the lid seats there.

use super::{Event, Game};
use crate::game::events::KitEvent;
use crate::kit::{CRANE_HOME, Fitting, Layout, MOVABLE, Mount, SEAT, Spot, Turn};
use crate::power::{OWN_WH, PACK_WH};
use crate::rover::STEP;
use glam::{Mat3, Quat, Vec3};

/// How far a fitting set down on the lid will slide over to a place that
/// has room for it, m.
const SLIDE: f32 = 0.16;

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
            self.kit.layout.crane.get_or_insert(CRANE_HOME);
            self.shuffle();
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
        self.shuffle();
        if self.arm.held.is_some_and(|h| h.item == i) {
            self.arm.open();
        }
        self.events.push(Event::Kit(KitEvent::Fitted(i)));
    }

    /// Whatever stands on the lid where it no longer can, since something
    /// else went on or the lid got longer or shorter, moves over to the
    /// nearest place that will have it, turned to another side if it must
    /// be. False if there is none.
    pub(super) fn shuffle(&mut self) -> bool {
        let mut spec = self.rover.spec.clone();
        spec.fit_kit(&self.kit);
        for f in MOVABLE {
            if !spec.stands(f) {
                continue;
            }
            let was = spec.layout.mount(f).unwrap_or_default();
            let Some(to) = (0..4).find_map(|q| f.nearest(Mount { turn: was.turn.by(q), ..was }, &spec)) else { return false };
            spec.layout = spec.layout.with(f, Spot::At(to));
        }
        self.kit.layout = spec.layout;
        true
    }

    /// Where a winch or a blower set down on the lid would seat: over the
    /// nearest holes that will have it, squared up to the nearest side.
    /// `at` and `rot` are in the rover's own frame. `None` if equipment or
    /// a load leaves no room for it near there.
    pub fn seat_for(&self, i: usize, at: Vec3, rot: Quat) -> Option<Mount> {
        let r = &self.rover;
        let fitting = Fitting::of(self.items[i].kind).filter(|f| f.mount(&r.spec).is_some())?;
        let to = fitting.nearest(Mount::near(at - r.spec.body_offset, Turn::nearest(rot)), &r.spec)?;
        if (to.at(&r.spec) - at).with_y(0.0).length() > SLIDE {
            return None;
        }
        let spec = fitting.tried(to, &r.spec);
        let (middle, half) = fitting.room(&spec);
        let rails_move = spec.rack() != r.spec.rack();
        let inv = r.rot.inverse();
        let held = self.arm.held.map(|h| h.item);
        let in_the_way = (0..self.items.len()).any(|k| {
            let it = &self.items[k];
            if k == i || it.carried || held == Some(k) || !self.aboard(k) {
                return false;
            }
            let delta = inv * (it.pos - r.pos) - middle;
            let span = Mat3::from_quat(inv * it.rot).abs() * it.half;
            rails_move || delta.abs().cmplt(half + span - Vec3::splat(0.001)).all()
        });
        (!in_the_way).then_some(to)
    }

    /// Where the thing resting on the lid would seat as it lies.
    fn seat_here(&self, i: usize) -> Option<Mount> {
        let (it, inv) = (&self.items[i], self.rover.rot.inverse());
        self.seat_for(i, inv * (it.pos - self.rover.pos), inv * it.rot)
    }

    /// Each step: a fitted thing rides in the machine, and a loose one that
    /// has come to rest on the lid seats.
    pub(super) fn keep_kit(&mut self) {
        let resting = (0..self.items.len()).find(|&i| {
            let it = &self.items[i];
            // An axle on the lid is only a load: it wants spanners.
            let Some(fitting) = Fitting::of(it.kind).filter(|f| *f != Fitting::Axle) else { return false };
            !self.kit.wears(it.tag)
                && self.arm.held.is_none_or(|h| h.item != i)
                && self.aboard(i)
                && it.vel.distance(self.rover.point_vel(it.pos)) < 0.12
                && (fitting.mount(&self.rover.spec).is_none() || self.seat_here(i).is_some())
        });
        self.kit.seating = match (resting, self.kit.seating) {
            (Some(i), Some((was, t))) if was == i => Some((i, t + STEP)),
            (Some(i), _) => Some((i, 0.0)),
            (None, _) => None,
        };
        if let Some((i, t)) = self.kit.seating
            && t >= SEAT
        {
            self.kit.seating = None;
            if let (Some(fitting), Some(to)) = (Fitting::of(self.items[i].kind), self.seat_here(i)) {
                self.kit.layout = self.kit.layout.with(fitting, Spot::At(to));
            }
            self.seat(i);
        }
        // Seating can shorten the rack and move another fitting too.
        let had = self.rover.spec.pack;
        self.rover.fit_kit(&self.kit);
        // The second pack brings what is in it, and leaves with its share.
        let has = self.rover.spec.pack;
        if has && !had {
            self.rover.battery_wh += std::mem::take(&mut self.kit.pack_wh);
        } else if had && !has {
            self.kit.pack_wh = self.rover.battery_wh * PACK_WH / (OWN_WH + PACK_WH);
            self.rover.battery_wh -= self.kit.pack_wh;
        }
        for it in &mut self.items {
            let Some(fitting) = Fitting::of(it.kind) else { continue };
            if !self.kit.wears(it.tag) { continue; }
            let mount = fitting.mount(&self.rover.spec).unwrap_or(Vec3::ZERO);
            let faces = self.kit.layout.mount(fitting).unwrap_or_default().turn;
            it.carried = true;
            it.pos = self.rover.pos + self.rover.rot * mount;
            it.rot = self.rover.rot * faces.rot();
            it.vel = Vec3::ZERO;
            it.ang = Vec3::ZERO;
        }
        self.arm.stand(&self.rover, self.kit.layout.crane);
        self.rover.spec.matting = self.wear.has(crate::wear::Keepsake::DeckMat);
        if !self.kit.has(Fitting::Screen) {
            self.face.set(crate::face::Sign::Eyes);
        }
    }
}
