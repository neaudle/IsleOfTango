// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Parts for the rover. Each one is a thing: it lies somewhere on the island
//! with a weight and a shape, and Chompy can pick it up. Bring it under the
//! roof of a workshop and it can be fitted there, and then the thing is on
//! the rover and not on the floor. Taken off, it is on the floor again.
//!
//! A part changes the `Build` and nothing else, so how the rover drives, what
//! it weighs and how it looks all follow. No part has a rule of its own.
//!
//! For another, add a row to `PARTS` and say where it lies in
//! `island/stock/parts.rs`. If the build cannot say what it does yet, teach
//! `Build` and `RoverSpec::of` first.

use crate::arm::Arm;
use crate::cargo::ItemKind;
use crate::drift::AWAY;
use crate::game::events::PartsEvent;
use crate::game::{Event, Game};
use crate::island;
use crate::rover::motor::Motor;
use crate::rover::power::Pack;
use crate::rover::spec::Springs;
use crate::rover::tyre::Tyre;
use crate::rover::{Build, RoverSpec};
use crate::world::halls::Hall;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Where on the rover a part goes. There is room for one in each.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Tyres,
    Motor,
    FrontAxle,
    Springs,
    Rails,
    Battery,
}

impl Slot {
    pub const ALL: [Slot; 6] = [Slot::Tyres, Slot::Motor, Slot::FrontAxle, Slot::Springs, Slot::Rails, Slot::Battery];

    pub fn name(self) -> &'static str {
        match self {
            Slot::Tyres => "TYRES",
            Slot::Motor => "MOTOR",
            Slot::FrontAxle => "FRONT AXLE",
            Slot::Springs => "SPRINGS",
            Slot::Rails => "RAILS",
            Slot::Battery => "BATTERY",
        }
    }

    /// What is there on the rover as it comes.
    pub fn plain(self) -> &'static str {
        match self {
            Slot::Tyres => "ROUND SHOULDERS",
            Slot::Motor => "YARD MOTOR",
            Slot::FrontAxle => "ROLLS FREE",
            Slot::Springs => "SOFT COILS",
            Slot::Rails => "SHORT RAILS",
            Slot::Battery => "DAY PACK",
        }
    }
}

pub struct Part {
    /// What it is called in saves, and with `part-` before it what the thing
    /// itself is tagged. Never changed, never used again.
    pub key: &'static str,
    pub tag: &'static str,
    pub name: &'static str,
    pub slot: Slot,
    pub kind: ItemKind,
    /// What it is good for, and what it costs you.
    pub gives: &'static str,
    pub takes: &'static str,
    /// It was in the depot all along.
    pub at_home: bool,
    build: fn(&mut Build),
}

pub const PARTS: &[Part] = &[
    Part {
        key: "knobblies",
        tag: "part-knobblies",
        name: "KNOBBLIES",
        slot: Slot::Tyres,
        kind: ItemKind::Tyres,
        gives: "Bite into gravel, dirt and wet grass.",
        takes: "Skittish on asphalt.",
        at_home: true,
        build: |b| b.tyre = Tyre { radius: 0.135, half: 0.06, hard: 0.86, loose: 1.24, kg: 1.2 },
    },
    Part {
        key: "balloon-tyres",
        tag: "part-balloon-tyres",
        name: "BALLOONS",
        slot: Slot::Tyres,
        kind: ItemKind::Tyres,
        gives: "Float over sand, mud and snow.",
        takes: "Heavy, and stand tall in a bend.",
        at_home: false,
        build: |b| (b.tyre, b.track) = (Tyre { radius: 0.155, half: 0.085, hard: 0.95, loose: 1.08, kg: 1.8 }, b.track + 0.05),
    },
    Part {
        key: "hot-motor",
        tag: "part-hot-motor",
        name: "HOT MOTOR",
        slot: Slot::Motor,
        kind: ItemKind::Motor,
        gives: "Half as much pull again, and very fast.",
        takes: "Thirsty. Overheats on a long climb.",
        at_home: false,
        build: |b| b.motor = Motor { torque: 31.0, free: 104.0, waste: 300.0, kg: 4.4 },
    },
    Part {
        key: "winch-motor",
        tag: "part-winch-motor",
        name: "WINCH MOTOR",
        slot: Slot::Motor,
        kind: ItemKind::Motor,
        gives: "Hauls anything, all day, and stays cool.",
        takes: "In no hurry whatever.",
        at_home: false,
        build: |b| b.motor = Motor { torque: 42.0, free: 47.0, waste: 40.0, kg: 6.0 },
    },
    Part {
        key: "front-shafts",
        tag: "part-front-shafts",
        name: "FRONT SHAFTS",
        slot: Slot::FrontAxle,
        kind: ItemKind::Shafts,
        gives: "All four wheels pull.",
        takes: "Harder to bring the tail round.",
        at_home: false,
        build: |b| b.front_driven = true,
    },
    Part {
        key: "long-legs",
        tag: "part-long-legs",
        name: "LONG LEGS",
        slot: Slot::Springs,
        kind: ItemKind::Springs,
        gives: "Stand clear of rocks and soak up a landing.",
        takes: "Lean a long way in a bend.",
        at_home: false,
        build: |b| b.springs = Springs { strut: 0.14, travel: 0.135, rate: 1500.0, bump: 80.0, rebound: 125.0, bar: 150.0 },
    },
    Part {
        key: "long-rails",
        tag: "part-long-rails",
        name: "LONG RAILS",
        slot: Slot::Rails,
        kind: ItemKind::Rails,
        gives: "A longer bed and a steadier ride.",
        takes: "Turns wide. Can ground on a crest.",
        at_home: true,
        build: |b| (b.length, b.wheelbase) = (0.92, 0.64),
    },
    Part {
        key: "big-pack",
        tag: "part-big-pack",
        name: "LAMP PACK",
        slot: Slot::Battery,
        kind: ItemKind::Pack,
        gives: "Twice the charge, and never short of breath.",
        takes: "A lot of lead to carry about.",
        at_home: false,
        build: |b| b.pack = Pack { wh: 260.0, ohm: 0.045, kg: 8.0 },
    },
];

/// The part that saves call this.
pub fn part(key: &str) -> Option<&'static Part> {
    PARTS.iter().find(|p| p.key == key)
}

/// The part that this thing is.
pub fn tagged(tag: &str) -> Option<&'static Part> {
    PARTS.iter().find(|p| p.tag == tag)
}

impl Part {
    /// What a build comes to with this in its slot.
    pub fn on(&self, mut build: Build) -> Build {
        (self.build)(&mut build);
        build
    }
}

/// What is on the rover, and what has ever been brought home, by key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Written")]
pub struct Kit {
    on: BTreeSet<String>,
    home: BTreeSet<String>,
}

/// Older saves have a price beside each part that is on, and nothing else.
#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    Now { on: BTreeSet<String>, home: BTreeSet<String> },
    Then(BTreeMap<String, u32>),
}

impl From<Written> for Kit {
    fn from(written: Written) -> Kit {
        match written {
            Written::Now { on, home } => Kit { on, home },
            Written::Then(on) => Kit { home: on.keys().cloned().chain(Kit::default().home).collect(), on: on.into_keys().collect() },
        }
    }
}

impl Default for Kit {
    fn default() -> Kit {
        Kit { on: BTreeSet::new(), home: PARTS.iter().filter(|p| p.at_home).map(|p| p.key.into()).collect() }
    }
}

impl Kit {
    pub fn has(&self, part: &Part) -> bool {
        self.on.contains(part.key)
    }

    /// The player has had this under a roof at some time.
    pub fn known(&self, part: &Part) -> bool {
        self.home.contains(part.key)
    }

    /// The part in this slot, if it is not the plain one.
    pub fn at(&self, slot: Slot) -> Option<&'static Part> {
        PARTS.iter().find(|p| p.slot == slot && self.has(p))
    }

    /// What is on the rover that was not there to begin with.
    pub fn names(&self) -> Vec<&'static str> {
        PARTS.iter().filter(|p| self.has(p)).map(|p| p.name).collect()
    }

    /// All of it bolted together.
    pub fn build(&self) -> Build {
        self.with(None)
    }

    /// The same, with this one tried in its slot, or that slot left plain.
    pub fn with(&self, change: Option<(Slot, Option<&Part>)>) -> Build {
        let mut build = Build::default();
        // Wider tyres stand further apart on whatever is there already, so
        // go by the list and not by what was fitted last.
        for part in PARTS {
            let on = match change {
                Some((slot, tried)) if slot == part.slot => tried.is_some_and(|t| t.key == part.key),
                _ => self.has(part),
            };
            if on {
                build = part.on(build);
            }
        }
        build
    }
}

/// How far a rover drops onto its wheels when it is let down off the jack, m.
const DROP: f32 = 0.09;

/// Where a part stands in a hall when it is off the rover: in a row down the
/// wall across from the workbench, in the hall's own frame.
pub fn stand(hall: &Hall, part: &Part) -> (Vec2, f32) {
    let k = PARTS.iter().position(|p| p.key == part.key).unwrap_or(0) as f32;
    (hall.out(Vec2::new(hall.half.x - 0.85, 0.72 * k - 2.6)), hall.yaw)
}

impl Game {
    /// Standing in a workshop, where the rover can be worked on. It may still
    /// be bouncing from the last part.
    pub fn in_bay(&self) -> bool {
        let r = &self.rover;
        !r.flooded && r.vel.xz().length() < 0.3 && r.up().y > 0.85 && self.world.hall_at(r.pos.xz()).is_some()
    }

    /// The part as a thing, wherever it is.
    pub fn part_item(&self, part: &Part) -> Option<usize> {
        island::tagged(&self.items, part.tag)
    }

    /// This part is under a roof, or on the rover: there to be fitted.
    pub fn on_hand(&self, part: &Part) -> bool {
        self.parts.has(part) || self.part_item(part).is_some_and(|i| self.world.hall_at(self.items[i].pos.xz()).is_some())
    }

    /// Put a part on, in place of whatever was there. False if it cannot be.
    pub fn fit(&mut self, part: &'static Part) -> bool {
        if !self.in_bay() || self.parts.has(part) || !self.on_hand(part) {
            return false;
        }
        if let Some(old) = self.parts.at(part.slot) {
            self.set_down(old);
        }
        self.parts.on.insert(part.key.into());
        self.let_down();
        true
    }

    /// Take a part off and stand it by the wall.
    pub fn take_off(&mut self, part: &'static Part) -> bool {
        if !self.in_bay() || !self.parts.has(part) {
            return false;
        }
        self.set_down(part);
        self.let_down();
        true
    }

    /// Put exactly these on, wherever the rover is (tools and tests, not
    /// play).
    pub fn rig(&mut self, parts: &[&'static Part]) {
        for part in PARTS.iter().filter(|p| self.parts.has(p)).collect::<Vec<_>>() {
            self.set_down(part);
        }
        for part in parts {
            if let Some(old) = self.parts.at(part.slot) {
                self.set_down(old);
            }
            self.parts.on.insert(part.key.into());
            self.parts.home.insert(part.key.into());
        }
        self.let_down();
    }

    /// Off the rover and onto the floor of this hall, or the first.
    fn set_down(&mut self, part: &'static Part) {
        self.parts.on.remove(part.key);
        let halls = &self.world.plots.halls;
        let Some(hall) = self.world.hall_at(self.rover.pos.xz()).or(halls.first()) else { return };
        let ((at, yaw), floor) = (stand(hall, part), hall.floor);
        if let Some(i) = self.part_item(part) {
            let it = &mut self.items[i];
            it.carried = false;
            it.stand(Vec3::new(at.x, floor + it.half.y + 0.002, at.y), Quat::from_rotation_y(yaw));
        }
    }

    /// Whatever is on the rover is not lying about as well.
    pub(crate) fn put_away_fitted(&mut self) {
        for part in PARTS.iter().filter(|p| self.parts.has(p)).collect::<Vec<_>>() {
            let Some(i) = self.part_item(part) else { continue };
            if self.arm.held.is_some_and(|h| h.item == i) {
                self.arm.open();
            }
            let it = &mut self.items[i];
            it.stand(AWAY, Quat::IDENTITY);
            it.carried = true;
        }
    }

    /// Once a real second: has anything new come in under a roof?
    pub(crate) fn step_parts(&mut self) {
        for part in PARTS {
            if !self.parts.known(part)
                && self.on_hand(part)
                && let Some(i) = self.part_item(part)
            {
                self.parts.home.insert(part.key.into());
                self.events.push(Event::Parts(PartsEvent::Home(i)));
            }
        }
    }

    /// Make the rover what its parts say it is.
    pub(crate) fn assemble(&mut self) {
        self.rover.spec = RoverSpec::of(&self.parts.build());
    }

    /// The rover comes back off the jack as something else. It is dropped the
    /// last few centimetres, with whatever is on its bed.
    fn let_down(&mut self) {
        self.arm.open();
        self.hitch.let_go();
        self.put_away_fitted();
        let aboard: Vec<usize> = (0..self.items.len()).filter(|&i| self.aboard(i)).collect();
        let (was, long, charge) = (self.rover.spec.ride_height(), self.rover.spec.body_half.z, self.rover.charge());
        // Quick hands must not walk it up to the roof.
        let drop = if self.rover.grounded_wheels() >= 3 { DROP } else { 0.0 };
        self.assemble();
        self.rover.battery_wh = charge * self.rover.spec.battery_wh;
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
        // Chompy is at it or not, whatever it stands on.
        let on = self.arm.chompy.on;
        self.arm = Arm::stock(&self.rover);
        self.arm.chompy.on = on;
    }
}
