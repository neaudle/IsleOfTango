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
//! The kit is a list of the tags of the things that are on, so a later
//! fitting is one more kind of thing and one more line here.

use crate::cargo::{ItemKind, RAIL_T};
use crate::rover::RoverSpec;
use glam::Vec3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fitting {
    Rack,
    Screen,
    Lamps,
    Pennant,
    Blower,
    Winch,
}

/// What the cooler left the depot with. A found fitting is not one of these.
pub const FITTINGS: [Fitting; 4] = [Fitting::Rack, Fitting::Screen, Fitting::Lamps, Fitting::Pennant];

/// How the cooler left the depot before anybody could take it apart.
pub const STOCK: [&str; 4] = ["kit-rack", "kit-screen", "kit-lamps", "pennant-orange"];

/// A thing has to lie still on the lid this long before it seats, s.
pub const SEAT: f32 = 0.6;

impl Fitting {
    pub fn of(kind: ItemKind) -> Option<Fitting> {
        match kind {
            ItemKind::LidRack => Some(Fitting::Rack),
            ItemKind::NoseScreen => Some(Fitting::Screen),
            ItemKind::LampBar => Some(Fitting::Lamps),
            ItemKind::Pennant => Some(Fitting::Pennant),
            ItemKind::Blower => Some(Fitting::Blower),
            ItemKind::Winch => Some(Fitting::Winch),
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
        }
    }

    /// Where on the rover the claw can lift it off again: the middle of the
    /// fitting, in the rover's own frame. `None` for what is bolted down.
    pub fn mount(self, spec: &RoverSpec) -> Option<Vec3> {
        match self {
            Fitting::Blower => {
                let (h, o) = (spec.body_half, spec.body_offset);
                let half = ItemKind::Blower.build().0;
                Some(Vec3::new(o.x, o.y + h.y + half.y, h.z - RAIL_T - half.z - 0.004))
            }
            // Beside the crane pedestal, ahead of the rack's front rail.
            Fitting::Winch => {
                let (h, o) = (spec.body_half, spec.body_offset);
                let half = ItemKind::Winch.build().0;
                Some(Vec3::new(o.x - 0.14, o.y + h.y + half.y, -h.z + 0.06))
            }
            _ => None,
        }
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
        t if t.starts_with("pennant-") => Some(Fitting::Pennant),
        _ => None,
    }
}

#[derive(Clone, Debug)]
pub struct Kit {
    /// Tags of the things that are on the rover.
    pub fitted: Vec<String>,
    /// The thing settling on the lid, and for how long.
    pub(crate) seating: Option<(usize, f32)>,
}

impl Kit {
    /// Everything on, as the cooler left the depot.
    pub fn stock() -> Kit {
        Kit { fitted: STOCK.iter().map(|t| t.to_string()).collect(), seating: None }
    }

    pub fn wears(&self, tag: &str) -> bool {
        !tag.is_empty() && self.fitted.iter().any(|t| t == tag)
    }

    /// The tag of the thing filling this place on the rover.
    pub fn tag(&self, fitting: Fitting) -> Option<&str> {
        self.fitted.iter().map(String::as_str).find(|t| tag_fitting(t) == Some(fitting))
    }

    pub fn has(&self, fitting: Fitting) -> bool {
        self.tag(fitting).is_some()
    }

    /// Which pennant flies, by colour.
    pub fn pennant(&self) -> Option<&'static str> {
        self.tag(Fitting::Pennant).map(pennant_colour)
    }

    pub fn complete(&self) -> bool {
        FITTINGS.iter().all(|f| self.has(*f))
    }
}
