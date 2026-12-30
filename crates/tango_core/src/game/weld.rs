// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Cutting the rover's frame to another size (`frame.rs`). It takes a floor
//! to set the rails up on, a welder and somebody to pay for the steel, so
//! only a workshop does it: a charging post has nothing but spanners.

use super::Game;
use crate::frame::Frame;
use glam::{Vec3, Vec3Swizzles};

/// Room left round the new frame to get at it, m.
const ROOM: f32 = 0.04;

impl Game {
    /// Standing where there is a welder.
    pub fn at_welder(&self) -> bool {
        self.at_post() && (self.world.hall_at(self.rover.pos.xz()).is_some() || self.stores.on_the_house)
    }

    /// Whether making the frame this size wants a longer bed than there is
    /// here. One that is too big already can still be cut down.
    pub fn beyond_bed(&self, to: Frame) -> bool {
        let most = self.world.hall_at(self.rover.pos.xz()).map_or(i8::MAX, |h| h.most);
        let from = self.setup.frame;
        !self.stores.on_the_house && ((to.long > most && to.long > from.long) || (to.wide > most && to.wide > from.wide))
    }

    /// What the workshop asks to make the frame this size.
    pub fn weld_price(&self, to: Frame) -> u32 {
        if self.stores.on_the_house { 0 } else { self.setup.frame.work(to) }
    }

    /// Cut the frame and weld it up this size. What is bolted to the lid
    /// keeps its distance from the end it was nearer. Says what is in the
    /// way if it cannot be done.
    pub fn weld(&mut self, to: Frame) -> Result<(), &'static str> {
        let (from, to) = (self.setup.frame, to.sound());
        if from == to {
            return Ok(());
        }
        if !self.at_welder() {
            return Err("NO WELDER HERE  the depot workshop and Ramsfold Works have one");
        }
        if self.arm.held.is_some() {
            return Err("THE CLAW IS FULL  put that down first");
        }
        if !self.winch.stowed() {
            return Err("THE HOOK IS OUT  wind it home first");
        }
        if self.towing().is_some() {
            return Err("THE WAGON IS ON THE HOOK  let it go first");
        }
        if (0..self.items.len()).any(|k| self.aboard(k) && !self.binned(k)) {
            return Err("THERE IS A LOAD ON THE LID  take it off first");
        }
        if self.beyond_bed(to) {
            return Err("TOO BIG FOR THE WELDING BED HERE  Ramsfold Works takes any size");
        }
        let price = self.weld_price(to);
        if self.stores.credit < price {
            return Err("NOT ENOUGH IN THE STORES BOOK  jobs off the boards pay into it");
        }
        let (setup, spec, layout) = (self.setup, self.rover.spec.clone(), self.kit.layout);
        self.setup.frame = to;
        self.rover.spec = self.setup.spec();
        // Struts and tyres somebody is still winding out carry on from there.
        self.rover.spec.strut = spec.strut;
        self.rover.spec.travel = spec.travel;
        self.rover.spec.wheel_radius = spec.wheel_radius;
        self.kit.layout = layout.carried(from, to);
        let done = if self.shuffle() {
            self.keep_kit();
            if self.hemmed_in() { Err("NOT ENOUGH ROOM ROUND IT  move it clear first") } else { Ok(()) }
        } else {
            Err("NO ROOM FOR WHAT IS ON THE LID  take something off first")
        };
        if done.is_err() {
            (self.setup, self.rover.spec, self.kit.layout) = (setup, spec, layout);
            self.keep_kit();
            return done;
        }
        self.stores.credit -= price;
        self.bench_from.get_or_insert(setup);
        self.fitting = true;
        self.arm.stow();
        // Old scrapes stay on the panels they are on.
        let ratio = self.rover.spec.body_half / spec.body_half;
        for s in &mut self.wear.scuffs {
            s.at = (Vec3::from(s.at) * ratio).to_array();
        }
        Ok(())
    }

    /// Something stands or lies where the rover now is.
    fn hemmed_in(&self) -> bool {
        let r = &self.rover;
        let (o, h) = r.spec.hull();
        let half = Vec3::new(r.spec.wheels[0].attach.x.abs() + r.spec.tyre_half() + ROOM, h.y, h.z + ROOM);
        let (middle, back) = (r.pos + r.rot * o, r.rot.inverse());
        // Round the edge of it, near enough together to miss nothing built.
        let built = (0..24).any(|k| {
            let t = (k % 6) as f32 / 3.0 - 1.0;
            let side = match k / 6 {
                0 => Vec3::new(t, 0.0, -1.0),
                1 => Vec3::new(1.0, 0.0, t),
                2 => Vec3::new(-t, 0.0, 1.0),
                _ => Vec3::new(-1.0, 0.0, -t),
            };
            let p = middle + r.rot * (side * half);
            self.world.obstacles_near(p.x, p.z).any(|ob| ob.to_local(p).abs().cmplt(ob.half).all())
        });
        built
            || self.items.iter().any(|it| {
                let q = back * (it.pos - middle);
                !it.carried && q.xz().abs().cmplt(half.xz() + it.half.min_element()).all() && q.y.abs() < 0.6
            })
    }
}
