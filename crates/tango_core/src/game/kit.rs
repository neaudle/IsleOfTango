// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Keeping the rover and its kit agreed: what is fitted is part of the
//! machine. Parts go on and come off by hand (`bench.rs`). To the claw a
//! loose one is a load like any other, and a fitted one stays put.

use super::{Event, Game};
use crate::game::events::KitEvent;
use crate::frame::Frame;
use crate::kit::{BASICS, Fitting, Layout, MOVABLE, Mount, RUNNING, Spot};
use crate::people::heading_to;
use glam::{Vec2, Vec3};

impl Game {
    /// How a new driver finds it: a bare frame on blocks in the depot's
    /// workshop, facing the door, and all that goes on it laid out round it.
    pub fn begin_in_workshop(&mut self) {
        self.strip_kit();
        self.kit.fitted.clear();
        self.kit.layout.crane = None;
        for it in self.items.iter_mut().filter(|it| Fitting::of(it.kind).is_some()) {
            it.carried = false;
            it.send_home();
        }
        self.keep_kit();
        if let Some((at, door)) = self.world.plots.halls.first().map(|h| (h.centre, h.out(Vec2::Y))) {
            self.place_rover(at, heading_to(door - at));
        }
        self.take_stock(true);
    }

    /// Take off all it can be driven without and lay it out where the
    /// island keeps it (tools and tests).
    pub fn strip_kit(&mut self) {
        // The crane stays on, to fetch and carry with.
        self.kit.fitted = RUNNING.map(String::from).into();
        self.kit.layout = Layout::default().carried(Frame::STOCK, self.setup.frame);
        self.arm.stand(&self.rover, self.kit.layout.crane);
        self.arm.stow();
        for it in self.items.iter_mut().filter(|it| Fitting::of(it.kind).is_some_and(|f| f != Fitting::Crane && !BASICS.contains(&f))) {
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

    /// The same for one particular thing. False if there is no such thing.
    pub fn fit_tagged(&mut self, tag: &str) -> bool {
        let Some(i) = crate::island::tagged(&self.items, tag) else { return false };
        if !self.kit.wears(tag) {
            let start = self.events.len();
            self.seat(i);
            self.keep_kit();
            self.note_since(start);
        }
        true
    }

    pub(super) fn seat(&mut self, i: usize) {
        let Some(fitting) = Fitting::of(self.items[i].kind) else { return };
        if fitting == Fitting::Crane {
            self.kit.layout.crane.get_or_insert(self.rover.spec.crane_home());
            self.shuffle();
            self.events.push(Event::Kit(KitEvent::Fitted(i)));
            return;
        }
        // One pennant at a time: the old one goes on the rack, or drops off
        // beside the rover where there is none.
        if let Some(old) = self.kit.tag(fitting).map(str::to_string) {
            self.kit.fitted.retain(|t| *t != old);
            if let Some(o) = self.items.iter().position(|it| it.tag == old) {
                let r = &self.rover;
                let h = r.spec.body_half;
                let (at, vel) = (r.pos + r.rot * Vec3::new(-(h.x + 0.16), 0.05, h.z - 0.04), r.vel);
                if !self.shelve(o) {
                    let it = &mut self.items[o];
                    it.carried = false;
                    it.pos = at;
                    it.vel = vel;
                    it.ang = Vec3::ZERO;
                    it.wake();
                }
                self.events.push(Event::Kit(KitEvent::Shed(o)));
            }
        }
        self.kit.fitted.push(self.items[i].tag.to_string());
        self.shuffle();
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

    /// Each step: a fitted thing rides in the machine.
    pub(super) fn keep_kit(&mut self) {
        let had = self.rover.spec.packs();
        self.rover.fit_kit(&self.kit);
        // A battery brings what is in it, and leaves with its share.
        let has = self.rover.spec.packs();
        if had != has {
            let share = self.rover.battery_wh / had.iter().sum::<f32>().max(1.0);
            for (k, inside) in [&mut self.kit.own_wh, &mut self.kit.pack_wh].into_iter().enumerate() {
                if has[k] > had[k] {
                    self.rover.battery_wh += std::mem::take(inside);
                } else if had[k] > has[k] {
                    *inside = had[k] * share;
                    self.rover.battery_wh = (self.rover.battery_wh - *inside).max(0.0);
                }
            }
        }
        self.rover.apart_wh = if self.rover.spec.pack_apart() { self.kit.pack_wh } else { 0.0 };
        self.rover.engine.fuel_ml = self.kit.fuel_ml;
        if !self.rover.spec.generator {
            self.rover.engine = Default::default();
            self.rover.engine.fuel_ml = self.kit.fuel_ml;
        }
        self.panel.fit(self.kit.has(Fitting::Meters));
        self.panel.fit_relays(self.kit.has(Fitting::Relays));
        for it in &mut self.items {
            let Some(fitting) = Fitting::of(it.kind) else { continue };
            if !self.kit.wears(it.tag) { continue; }
            let mount = fitting.mount(&self.rover.spec).unwrap_or(Vec3::ZERO);
            let faces = self.kit.layout.mount(fitting).unwrap_or_default().turn;
            it.carried = true;
            it.pos = self.rover.pos + self.rover.rot * mount;
            it.rot = self.rover.rot * faces.rot() * fitting.lies();
            it.vel = Vec3::ZERO;
            it.ang = Vec3::ZERO;
            if fitting == Fitting::Drone && self.drone.out() {
                (it.pos, it.rot) = (self.drone.pos, self.drone.rot());
            }
        }
        self.arm.stand(&self.rover, self.kit.layout.crane);
        self.rover.spec.matting = self.wear.has(crate::wear::Keepsake::DeckMat);
        if !self.kit.has(Fitting::Screen) {
            self.face.set(crate::face::Sign::Eyes);
        }
    }
}
