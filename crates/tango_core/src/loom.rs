// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The loom: what each electrical part of the rover is fed from. Every part
//! has one wire, and its other end goes on one of three terminals.
//!
//! - The battery gives whatever is asked, as it comes: high when it is full
//!   and nothing is working, low when the motors pull, and never clean.
//! - The converter gives a steady supply, but little of it. Ask too much
//!   and its breaker drops out, and everything on it goes dead for a while.
//! - The second pack, joined to the battery, is more of the same. Left
//!   apart it is a supply of its own, which only what hangs on it can empty.
//!
//! The rover comes wired so that all of it works. Nothing here stops anybody
//! wiring it badly: `rover.rs` works out what comes of it, and
//! `game/loom.rs` can say what is wrong. To add something that draws power,
//! give it a `Wire` and add its watts to `draws` in `Rover::step_on`.
//!
//! The thinner leads, which carry what the sensors read, are here too.
//! `sense.rs` says what is at either end of them.

use crate::sense::{Input, Lead};

/// The computer's throttle output. Auto follows the installed hardware.
/// A pinned route survives a swap, even if that leaves the input open.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MotorLead {
    Direct,
    #[default]
    Auto,
    Esc,
    Off,
}

impl MotorLead {
    pub const ALL: [Self; 4] = [Self::Direct, Self::Auto, Self::Esc, Self::Off];

    pub fn controller(self, fitted: crate::gearing::Controller) -> Option<crate::gearing::Controller> {
        use crate::gearing::Controller;
        match self {
            Self::Off => None,
            Self::Direct => Some(Controller::Own),
            Self::Esc if fitted == Controller::Own => None,
            _ => Some(fitted),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Auto => "auto",
            Self::Esc => "esc",
            Self::Off => "off",
        }
    }
}

/// A terminal a wire can end on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Feed {
    Battery,
    Converter,
    Pack,
}

impl Feed {
    pub const ALL: [Feed; 3] = [Feed::Battery, Feed::Converter, Feed::Pack];

    /// What it goes by in a save and in typed commands. Never changes.
    pub fn key(self) -> &'static str {
        match self {
            Feed::Battery => "battery",
            Feed::Converter => "converter",
            Feed::Pack => "pack",
        }
    }

    pub fn of(key: &str) -> Option<Feed> {
        Feed::ALL.into_iter().find(|f| f.key() == key)
    }

    pub fn does(self) -> &'static str {
        match self {
            Feed::Battery => "Gives all that is asked of it, as it comes: strong when full, sagging and noisy when the motors pull.",
            Feed::Converter => "Steady and clean, but small. Ask too much and its breaker drops out, with everything on it.",
            Feed::Pack => "Tied to the battery, it shares the work. With its own wire off, it feeds only what is wired to it.",
        }
    }
}

/// The wire of something on the rover, by the end that never moves.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Wire {
    #[default]
    Camera,
    Lamps,
    Blower,
    Pump,
    Winch,
    /// The pressure washer's pump (`game/washer.rs`).
    Washer,
    /// The generator's own lead (`engine.rs`). It gives and does not take.
    Generator,
    /// What the converter itself is fed from.
    Converter,
    /// The lead that ties the second pack in with the battery.
    Pack,
}

impl Wire {
    pub const ALL: [Wire; 9] = [Wire::Camera, Wire::Lamps, Wire::Blower, Wire::Pump, Wire::Winch, Wire::Washer, Wire::Generator, Wire::Converter, Wire::Pack];

    /// What it goes by in a save and in typed commands. Never changes.
    pub fn key(self) -> &'static str {
        match self {
            Wire::Camera => "camera",
            Wire::Lamps => "lamps",
            Wire::Blower => "blower",
            Wire::Pump => "pump",
            Wire::Winch => "winch",
            Wire::Washer => "washer",
            Wire::Generator => "generator",
            Wire::Converter => "converter",
            Wire::Pack => "pack",
        }
    }

    pub fn of(key: &str) -> Option<Wire> {
        Wire::ALL.into_iter().find(|w| w.key() == key)
    }

    pub fn name(self) -> &'static str {
        match self {
            Wire::Blower => "drive blower",
            Wire::Pump => "tyre pump",
            Wire::Pack => "second pack",
            _ => self.key(),
        }
    }

    pub fn does(self) -> &'static str {
        match self {
            Wire::Camera => "The picture you drive by, and its wiper. It wants little, and wants it clean.",
            Wire::Lamps => "Head lamps, tail lamps and brake lamps.",
            Wire::Blower => "Cools the drive. The more it gets, the harder it blows.",
            Wire::Pump => "Fills the tyres. The hungriest of the small parts while it runs.",
            Wire::Winch => "A big motor that takes its current in gulps.",
            Wire::Washer => "The washer's pump. The weaker its supply, the weaker the jet.",
            Wire::Generator => "Where the generator's current goes. It gives, and does not take. On nothing, it burns fuel and feeds nothing.",
            Wire::Converter => "What the converter makes its steady supply out of.",
            Wire::Pack => "Ties the second pack in with the battery. Off, the two are kept apart.",
        }
    }

    /// A supply itself, and not something that only uses one.
    pub fn supplies(self) -> bool {
        matches!(self, Wire::Converter | Wire::Pack)
    }
}

/// Which battery something draws on in the end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bus {
    /// The one that turns the wheels.
    Main,
    /// The second pack, left apart.
    Apart,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Loom {
    pub motor: MotorLead,
    ends: [Option<Feed>; Wire::ALL.len()],
    leads: [Lead; Input::ALL.len()],
}

impl Default for Loom {
    /// As the depot wires it, in the order of `Wire::ALL`.
    fn default() -> Self {
        let (battery, converter) = (Some(Feed::Battery), Some(Feed::Converter));
        Loom { motor: MotorLead::Auto, ends: [converter, converter, converter, converter, battery, battery, battery, battery, battery], leads: Default::default() }
    }
}

impl Loom {
    /// Every wire and lead pulled off.
    pub fn bare() -> Loom {
        Loom { motor: MotorLead::Off, ends: Default::default(), leads: [Lead::Off; Input::ALL.len()] }
    }

    pub fn lead(&self, input: Input) -> Lead {
        self.leads[input as usize]
    }

    pub fn connect(&mut self, input: Input, lead: Lead) {
        self.leads[input as usize] = lead;
    }

    pub fn feed(&self, wire: Wire) -> Option<Feed> {
        self.ends[wire as usize]
    }

    /// What stops this wire going on that terminal.
    pub fn clash(wire: Wire, feed: Feed) -> Option<&'static str> {
        match (wire, feed) {
            (Wire::Converter, Feed::Converter) => Some("THE CONVERTER CANNOT FEED ITSELF"),
            (Wire::Generator, Feed::Converter) => Some("THE GENERATOR GIVES POWER  put it on a battery"),
            (Wire::Pack, Feed::Pack) => Some("THAT IS ITS OWN TERMINAL"),
            (Wire::Pack, Feed::Converter) => Some("THE PACK GIVES POWER  run the converter's wire to it"),
            _ => None,
        }
    }

    pub fn wire(&mut self, wire: Wire, feed: Option<Feed>) -> Result<(), &'static str> {
        if let Some(why) = feed.and_then(|f| Loom::clash(wire, f)) {
            return Err(why);
        }
        self.ends[wire as usize] = feed;
        Ok(())
    }

    /// The second pack is tied in with the battery, and the two are one.
    pub fn joined(&self) -> bool {
        self.feed(Wire::Pack).is_some()
    }

    /// Which battery is behind this wire, by way of the converter or not.
    /// None if there is nothing at the other end.
    pub fn bus(&self, wire: Wire, pack_on: bool) -> Option<Bus> {
        match self.feed(wire)? {
            Feed::Battery => Some(Bus::Main),
            Feed::Pack if !pack_on => None,
            Feed::Pack => Some(if self.joined() { Bus::Main } else { Bus::Apart }),
            Feed::Converter => self.bus(Wire::Converter, pack_on),
        }
    }

    pub fn converted(&self, wire: Wire) -> bool {
        self.feed(wire) == Some(Feed::Converter)
    }
}
