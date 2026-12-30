// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a rover can be made into. A part changes the `Frame` the rover is
//! built on, and nothing else: how it drives, what it weighs and how it looks
//! all follow from that. No part has a rule of its own anywhere.
//!
//! The depot signs parts out against the credit in its stores book, and takes
//! them back for the same. So a build is as big as the work done so far, and
//! trying something out never costs anything.
//!
//! For another part add a row to `PARTS`. If the frame cannot say what it does
//! yet, teach `Frame` and `RoverSpec::on` first.

use crate::arm::Arm;
use crate::game::Game;
use crate::rover::{Frame, RoverSpec};
use glam::{Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Where on the rover a part goes. There is room for one in each.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    FrontAxle,
    Tyres,
    Rails,
    Motor,
}

pub struct Part {
    /// What it is called in saves: never changed, never used again.
    pub key: &'static str,
    pub name: &'static str,
    pub slot: Slot,
    pub price: u32,
    /// What it is good for, and what it costs you on the road.
    pub gives: &'static str,
    pub takes: &'static str,
    build: fn(&mut Frame),
}

pub const PARTS: &[Part] = &[
    Part {
        key: "front-shafts",
        name: "FRONT SHAFTS",
        slot: Slot::FrontAxle,
        price: 6,
        gives: "All four wheels pull. Climbs wet grass and scree.",
        takes: "Heavier, with more to turn.",
        build: |f| f.driven = [true, true],
    },
    Part {
        key: "balloon-tyres",
        name: "BALLOON TYRES",
        slot: Slot::Tyres,
        price: 5,
        gives: "Rolls easily over mud and sand, and clears more.",
        takes: "Heavy, and it stands higher off the road.",
        build: |f| (f.tyre, f.track) = ([0.155, 0.08], f.track + 0.05),
    },
    Part {
        key: "long-rails",
        name: "LONG RAILS",
        slot: Slot::Rails,
        price: 4,
        gives: "A longer deck and a steadier ride.",
        takes: "Turns wide, and can ground its belly on a crest.",
        build: |f| (f.length, f.wheelbase) = (0.92, 0.64),
    },
    Part {
        key: "hot-motor",
        name: "HOT MOTOR",
        slot: Slot::Motor,
        price: 9,
        gives: "Half as much pull again, and a third more speed.",
        takes: "Thirsty, and more than two wheels can put down.",
        build: |f| (f.pull, f.speed) = (1.5, 1.33),
    },
];

/// The part that saves call this.
pub fn part(key: &str) -> Option<&'static Part> {
    PARTS.iter().find(|p| p.key == key)
}

/// What is on the rover, and how much each part was signed out for.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Kit(BTreeMap<String, u32>);

impl Kit {
    pub fn has(&self, part: &Part) -> bool {
        self.0.contains_key(part.key)
    }

    /// What is on, for reading out.
    pub fn names(&self) -> Vec<String> {
        PARTS.iter().filter(|p| self.has(p)).map(|p| p.name.to_lowercase()).collect()
    }

    /// The frame all of it comes to.
    pub fn frame(&self) -> Frame {
        let mut frame = Frame::default();
        for part in PARTS.iter().filter(|p| self.has(p)) {
            (part.build)(&mut frame);
        }
        frame
    }

    /// What is in the way of this one.
    fn instead_of(&self, part: &Part) -> Option<&'static Part> {
        PARTS.iter().find(|p| p.slot == part.slot && self.has(p))
    }

    /// Strike off what the depot no longer keeps, giving back what it was
    /// signed out for.
    pub(crate) fn retire(&mut self) -> u32 {
        let gone: Vec<String> = self.0.keys().filter(|k| part(k).is_none()).cloned().collect();
        gone.iter().filter_map(|k| self.0.remove(k)).fold(0, u32::saturating_add)
    }
}

/// How far a rover drops onto its wheels when it is let down off the jack, m.
const DROP: f32 = 0.09;

impl Game {
    /// Standing in a workshop, where the rover can be worked on. It may still
    /// be bouncing from the last part.
    pub fn in_bay(&self) -> bool {
        let r = &self.rover;
        !r.flooded && r.vel.xz().length() < 0.3 && r.up().y > 0.85 && self.world.hall_at(r.pos.xz()).is_some()
    }

    /// How much credit is missing for this part, counting what comes back for
    /// the one it replaces.
    pub fn short_of(&self, part: &Part) -> u32 {
        let back = self.parts.instead_of(part).and_then(|p| self.parts.0.get(p.key)).copied().unwrap_or(0);
        part.price.saturating_sub(self.stores.credit.saturating_add(back))
    }

    /// The best part that could not be had until this much was paid in.
    pub fn brought_within_reach(&self, pay: u32) -> Option<&'static Part> {
        PARTS.iter().filter(|p| !self.parts.has(p) && (self.stores.credit.saturating_sub(pay) + 1..=self.stores.credit).contains(&p.price)).max_by_key(|p| p.price)
    }

    /// Put a part on, in place of whatever was there. False if it cannot be.
    pub fn fit(&mut self, part: &'static Part) -> bool {
        if !self.in_bay() || self.parts.has(part) || self.short_of(part) > 0 {
            return false;
        }
        if let Some(old) = self.parts.instead_of(part) {
            self.hand_back(old);
        }
        self.stores.credit -= part.price;
        self.parts.0.insert(part.key.into(), part.price);
        self.let_down();
        true
    }

    /// Take a part off and give it back for what it was signed out for.
    pub fn take_off(&mut self, part: &'static Part) -> bool {
        if !self.in_bay() || !self.parts.has(part) {
            return false;
        }
        self.hand_back(part);
        self.let_down();
        true
    }

    fn hand_back(&mut self, part: &Part) {
        let paid = self.parts.0.remove(part.key).unwrap_or(0);
        self.stores.credit = self.stores.credit.saturating_add(paid);
    }

    /// Put exactly these on for nothing, wherever the rover is (tools and
    /// tests, not play).
    pub fn rig(&mut self, parts: &[&Part]) {
        self.parts = Kit(parts.iter().map(|p| (p.key.to_string(), 0)).collect());
        self.let_down();
    }

    /// Make the rover what its parts say it is.
    pub(crate) fn assemble(&mut self) {
        let matting = self.rover.spec.matting;
        self.rover.spec = RoverSpec { matting, ..RoverSpec::on(&self.parts.frame()) };
    }

    /// The rover comes back off the jack as something else. It is dropped the
    /// last few centimetres, with whatever is on its deck.
    fn let_down(&mut self) {
        self.arm.open();
        self.hitch.let_go();
        let aboard: Vec<usize> = (0..self.items.len()).filter(|&i| self.aboard(i)).collect();
        let (was, long) = (self.rover.spec.ride_height(), self.rover.spec.body_half.z);
        // Quick hands must not walk it up to the roof.
        let drop = if self.rover.grounded_wheels() >= 3 { DROP } else { 0.0 };
        self.assemble();
        let up = Vec3::Y * (self.rover.spec.ride_height() - was + drop);
        // Old marks stay at the end they were on.
        for mark in &mut self.wear.scuffs {
            mark.at[2] *= self.rover.spec.body_half.z / long;
        }
        self.rover.pos += up;
        (self.rover.vel, self.rover.ang) = (Vec3::ZERO, Vec3::ZERO);
        for i in aboard {
            self.items[i].pos += up;
        }
        self.arm = Arm::stock(&self.rover);
    }
}
