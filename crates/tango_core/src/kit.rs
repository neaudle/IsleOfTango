// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What bolts onto the player's rover and comes off again: the lid rack,
//! the screen on the nose, the lamp bar and a pennant for the aerial.
//!
//! Each fitting is a real loose thing (`cargo/kinds/`). Off the rover it
//! lies wherever it was left and can be carried like anything else. Set
//! down on the lid, it seats on its lugs and becomes part of the machine:
//! from then on the rover has what that fitting does, and not before. A
//! rover with no rack has a bare lid a load slides off; with no screen it
//! has no face to show anybody; with no lamp bar the road ahead stays dark.
//!
//! Some fittings are not the depot's. The drive blower is found out on the
//! island (`island/stock/blower.rs`), rides on the back of the lid where the
//! claw can lift it off again, and costs what it weighs, what it draws and
//! the rack floor it sits on (`BLOWER`). The line winch is kept at the same
//! hut and rides on the front of the lid (`winch.rs`).
//!
//! At a charging post the spanners do all of it by hand (`game/bench.rs`),
//! the crane included: it can stand on the nose or the tail, or stay on the
//! ground. Either end can take the crane, the winch or both, and the rack
//! has whatever length of lid they leave (`Layout`, `RoverSpec::rack`).
//!
//! The trailing axle (`axle`) is the biggest of them: a third pair of
//! driven wheels behind the tail with a deck over it, so the lid is longer
//! and there is more to turn. Only the spanners can put it on.
//!
//! The kit is a list of the tags of the things that are on, so a later
//! fitting is one more kind of thing and one more line here.

use crate::cargo::{ItemKind, RACK_FRONT, RAIL_H, RAIL_T};
use crate::rover::RoverSpec;
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

/// One end of the rover.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum End {
    #[default]
    Nose,
    Tail,
}

impl End {
    /// Which way along the rover it lies: the nose is at negative z.
    pub fn sign(self) -> f32 {
        match self {
            End::Nose => -1.0,
            End::Tail => 1.0,
        }
    }

    /// Facing out from this end, in the rover's own frame.
    pub fn facing(self) -> Quat {
        match self {
            End::Nose => Quat::IDENTITY,
            End::Tail => Quat::from_rotation_y(std::f32::consts::PI),
        }
    }
}

/// Which end each movable fitting stands on. The winch and the blower keep
/// their place here while they are off; the crane is off when it has none.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub crane: Option<End>,
    pub winch: End,
    pub blower: End,
    pub rear_steer: bool,
}

impl Default for Layout {
    /// How the cooler left the depot, and where the claw seats the others.
    fn default() -> Self {
        Layout { crane: Some(End::Nose), winch: End::Nose, blower: End::Tail, rear_steer: false }
    }
}

impl Layout {
    /// The same with one fitting stood somewhere else.
    pub fn with(mut self, fitting: Fitting, spot: Spot) -> Layout {
        match (fitting, spot.end()) {
            (Fitting::Axle, _) => self.rear_steer = spot == Spot::Steer,
            (Fitting::Crane, end) => self.crane = end,
            (Fitting::Winch, Some(end)) => self.winch = end,
            (Fitting::Blower, Some(end)) => self.blower = end,
            _ => {}
        }
        self
    }
}

/// Where the spanners can put a fitting.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spot {
    /// Lying beside the rover.
    Ground,
    /// In the one place it goes.
    On,
    /// Trailing axle with the steering rack unlocked.
    Steer,
    Nose,
    Tail,
}

impl Spot {
    pub fn end(self) -> Option<End> {
        match self {
            Spot::Nose => Some(End::Nose),
            Spot::Tail => Some(End::Tail),
            Spot::Ground | Spot::On | Spot::Steer => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Spot::Ground => "GROUND",
            Spot::On => "ON",
            Spot::Steer => "STEER",
            Spot::Nose => "NOSE",
            Spot::Tail => "TAIL",
        }
    }
}

impl From<End> for Spot {
    fn from(end: End) -> Spot {
        match end {
            End::Nose => Spot::Nose,
            End::Tail => Spot::Tail,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fitting {
    Rack,
    Screen,
    Lamps,
    Pennant,
    Blower,
    Winch,
    Crane,
    Axle,
}

/// What a new driver finds off the cooler. A found fitting is not one of these.
pub const FITTINGS: [Fitting; 4] = [Fitting::Rack, Fitting::Screen, Fitting::Lamps, Fitting::Pennant];

/// How the cooler left the depot before anybody could take it apart.
pub const STOCK: [&str; 4] = ["kit-rack", "kit-screen", "kit-lamps", "pennant-orange"];

/// A thing has to lie still on the lid this long before it seats, s.
pub const SEAT: f32 = 0.6;

/// How much lid the crane or the winch keeps clear at its end, m.
pub const STAND: f32 = RACK_FRONT;

/// How far the middle of the nose screen is above the middle of the body, m.
pub const SCREEN_Y: f32 = 0.022;

/// How far in from the end of the body the crane and the winch stand, m.
pub const INSET: f32 = 0.06;

impl Fitting {
    pub fn of(kind: ItemKind) -> Option<Fitting> {
        match kind {
            ItemKind::LidRack => Some(Fitting::Rack),
            ItemKind::NoseScreen => Some(Fitting::Screen),
            ItemKind::LampBar => Some(Fitting::Lamps),
            ItemKind::Pennant => Some(Fitting::Pennant),
            ItemKind::Blower => Some(Fitting::Blower),
            ItemKind::Winch => Some(Fitting::Winch),
            ItemKind::Crane => Some(Fitting::Crane),
            ItemKind::Axle => Some(Fitting::Axle),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Fitting::Rack => "lid rack",
            Fitting::Screen => "nose screen",
            Fitting::Lamps => "lamp bar",
            Fitting::Pennant => "pennant",
            Fitting::Blower => "drive blower",
            Fitting::Winch => "line winch",
            Fitting::Crane => "crane",
            Fitting::Axle => "trailing axle",
        }
    }

    /// What the rover can do with it on.
    pub fn does(self) -> &'static str {
        match self {
            Fitting::Rack => "Rails round the lid that keep a load from sliding off.",
            Fitting::Screen => "A face for the nose: eyes, and signs the islanders can read and answer.",
            Fitting::Lamps => "Driving lamps that come on at dusk and in fog.",
            Fitting::Pennant => "Flies from the aerial, so your cooler can be told from the depot's.",
            Fitting::Blower => "A fan that cuts in when the drive runs hot and sheds the heat about twice as fast.",
            Fitting::Winch => "Throws a grapnel on a cord and winds it in: a way up a bank the wheels cannot climb, or out of a bog.",
            Fitting::Crane => "An arm and a claw: lifts, loads and hauls the rover along.",
            Fitting::Axle => "Two more driven wheels and a longer lid. FIXED tracks straight. STEER turns tighter but swings the tail out.",
        }
    }

    /// What the rover is like without it.
    pub fn without(self) -> &'static str {
        match self {
            Fitting::Rack => "The lid is bare: nothing holds a load on it.",
            Fitting::Screen => "No screen on the nose: it has no face to show anybody.",
            Fitting::Lamps => "No lamp bar: it throws no light ahead.",
            Fitting::Pennant => "Nothing flies from the aerial.",
            Fitting::Blower => "Nothing but the wind cools the drive.",
            Fitting::Winch => "Nothing to haul on but its own wheels and the claw.",
            Fitting::Crane => "No crane: a longer lid and less to carry, but it cannot lift a thing.",
            Fitting::Axle => "Four wheels, and the lid stops at the tail.",
        }
    }

    /// Where on the rover the claw can lift it off again: the middle of the
    /// fitting, in the rover's own frame. `None` for what is bolted down.
    pub fn mount(self, spec: &RoverSpec) -> Option<Vec3> {
        let (h, o) = (spec.body_half, spec.body_offset);
        match self {
            // Just inside the rack's rail at its end.
            Fitting::Blower => {
                let half = ItemKind::Blower.build().0;
                let (front, back) = spec.rack();
                let inset = RAIL_T + half.z + 0.004;
                let z = if spec.layout.blower == End::Tail { back - inset } else { front + inset };
                Some(Vec3::new(o.x, o.y + h.y + half.y, z))
            }
            // Beside the crane's pedestal, outside the rack, and on the far
            // side of the tail from the aerial.
            Fitting::Winch => {
                let half = ItemKind::Winch.build().0;
                let end = spec.layout.winch;
                Some(Vec3::new(o.x + end.sign() * 0.14, o.y + h.y + half.y, spec.end(end) - end.sign() * INSET))
            }
            _ => None,
        }
    }

    /// The places the spanners can put it: the ground, then tail to nose.
    pub fn spots(self) -> &'static [Spot] {
        match self {
            Fitting::Axle => &[Spot::Ground, Spot::On, Spot::Steer],
            Fitting::Crane | Fitting::Winch | Fitting::Blower => &[Spot::Ground, Spot::Tail, Spot::Nose],
            _ => &[Spot::Ground, Spot::On],
        }
    }

    /// The box it fills once it is on, in the rover's own frame: middle and
    /// half size. For pointing at and outlining, not for contact.
    pub fn room(self, spec: &RoverSpec) -> (Vec3, Vec3) {
        let (h, o) = (spec.body_half, spec.body_offset);
        match self {
            Fitting::Rack => {
                let (front, back) = spec.rack();
                (Vec3::new(o.x, o.y + h.y + RAIL_H * 0.5, (front + back) * 0.5), Vec3::new(h.x, RAIL_H * 0.5, (back - front) * 0.5))
            }
            Fitting::Screen => (o + Vec3::new(0.0, SCREEN_Y, -h.z - 0.01), Vec3::new(0.08, 0.08, 0.02)),
            Fitting::Lamps => (o + Vec3::new(0.0, 0.02 - h.y, -h.z - 0.055), Vec3::new(0.185, 0.026, 0.02)),
            Fitting::Pennant => (o + Vec3::new(0.03 - h.x, h.y + 0.46, h.z + 0.015), Vec3::new(0.012, 0.03, 0.055)),
            Fitting::Crane => {
                let foot = spec.crane_foot(spec.layout.crane.unwrap_or_default());
                (foot + Vec3::Y * 0.08, Vec3::new(0.055, 0.08, 0.055))
            }
            Fitting::Blower => (self.mount(spec).unwrap_or(o), ItemKind::Blower.build().0),
            Fitting::Winch => (self.mount(spec).unwrap_or(o), ItemKind::Winch.build().0),
            Fitting::Axle => (o + Vec3::new(0.0, -0.02, axle::Z), Vec3::new(0.30, 0.13, 0.13)),
        }
    }
}

/// The trailing axle: where it goes behind the tail.
pub mod axle {
    use crate::rover::WheelSpec;
    use glam::Vec3;

    /// How far behind the middle of the body its wheels are, m. They keep
    /// clear of the pair in front with the wheelbase let right out.
    pub const Z: f32 = 0.51;
    /// How far back past the tail its deck carries the lid, m.
    pub const DECK: f32 = 0.30;

    /// Its two wheels, driven like the others. The rack can be pinned straight.
    pub fn wheels(steers: bool) -> [WheelSpec; 2] {
        [-0.25, 0.25].map(|x| WheelSpec { attach: Vec3::new(x, -0.02, Z), steers, driven: true })
    }
}

/// The drive blower's thermostat and what running it costs (`rover.rs`).
pub mod blower {
    /// It cuts in above this, and runs on until the drive is back below `OFF`, deg C.
    pub const ON: f32 = 45.0;
    pub const OFF: f32 = 32.0;
    /// Flat out, W.
    pub const DRAW_W: f32 = 16.0;
    /// Added to the drive's own shedding of heat, flat out, 1/s.
    pub const COOLING: f32 = 0.036;
    /// How much of that reaches the drive, in the tail, from the nose.
    pub const FROM_NOSE: f32 = 0.55;
}

/// The colour a pennant is known by, from its tag.
pub fn pennant_colour(tag: &str) -> &'static str {
    match tag {
        "pennant-blue" => "blue",
        "pennant-yellow" => "yellow",
        _ => "orange",
    }
}

/// Which place on the rover the thing with this tag fills.
pub fn tag_fitting(tag: &str) -> Option<Fitting> {
    match tag {
        "kit-rack" => Some(Fitting::Rack),
        "kit-screen" => Some(Fitting::Screen),
        "kit-lamps" => Some(Fitting::Lamps),
        "kit-blower" => Some(Fitting::Blower),
        "kit-winch" => Some(Fitting::Winch),
        "kit-crane" => Some(Fitting::Crane),
        "kit-axle" => Some(Fitting::Axle),
        t if t.starts_with("pennant-") => Some(Fitting::Pennant),
        _ => None,
    }
}

#[derive(Clone, Debug)]
pub struct Kit {
    /// Tags of the things that are on the rover, all but the crane.
    pub fitted: Vec<String>,
    /// Which end each movable fitting stands on, and whether the crane is on.
    pub layout: Layout,
    /// The thing settling on the lid, and for how long.
    pub(crate) seating: Option<(usize, f32)>,
}

impl Kit {
    /// Everything on, as the cooler left the depot.
    pub fn stock() -> Kit {
        Kit { fitted: STOCK.iter().map(|t| t.to_string()).collect(), layout: Layout::default(), seating: None }
    }

    pub fn wears(&self, tag: &str) -> bool {
        match tag_fitting(tag) {
            Some(Fitting::Crane) => self.layout.crane.is_some(),
            Some(_) => self.fitted.iter().any(|t| t == tag),
            None => false,
        }
    }

    /// The tag of the thing filling this place on the rover.
    pub fn tag(&self, fitting: Fitting) -> Option<&str> {
        self.fitted.iter().map(String::as_str).find(|t| tag_fitting(t) == Some(fitting))
    }

    pub fn has(&self, fitting: Fitting) -> bool {
        if fitting == Fitting::Crane { self.layout.crane.is_some() } else { self.tag(fitting).is_some() }
    }

    /// Which pennant flies, by colour.
    pub fn pennant(&self) -> Option<&'static str> {
        self.tag(Fitting::Pennant).map(pennant_colour)
    }

    pub fn complete(&self) -> bool {
        FITTINGS.iter().all(|f| self.has(*f))
    }
}
