// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Rewiring the loom (`loom.rs`) in the workshop, and reading what is wrong
//! with it off the machine.

use super::Game;
use crate::kit::Fitting;
use crate::loom::{Bus, Feed, Wire};
use crate::power;

impl Game {
    /// Whether what the wire belongs to is on the rover.
    pub fn wire_live(&self, wire: Wire) -> bool {
        match wire {
            Wire::Camera | Wire::Converter => true,
            Wire::Lamps => self.kit.has(Fitting::Lamps),
            Wire::Blower => self.kit.has(Fitting::Blower),
            Wire::Pump => self.kit.has(Fitting::Pump),
            Wire::Winch => self.kit.has(Fitting::Winch),
            Wire::Pack => self.kit.has(Fitting::Pack),
            Wire::Generator => self.kit.has(Fitting::Generator),
        }
    }

    pub fn route_motor(&mut self, lead: crate::loom::MotorLead) -> Result<(), &'static str> {
        if !self.at_post() {
            return Err(super::bench::NO_SPANNERS);
        }
        self.kit.loom.motor = lead;
        self.keep_kit();
        Ok(())
    }

    /// Put the end of a wire on a terminal, or leave it off them all. It
    /// takes the tools off a charging post.
    pub fn feed(&mut self, wire: Wire, feed: Option<Feed>) -> Result<(), &'static str> {
        if !self.at_post() {
            return Err(super::bench::NO_SPANNERS);
        }
        self.kit.loom.wire(wire, feed)?;
        self.keep_kit();
        Ok(())
    }

    /// What anybody who had a look at the wiring would notice about this
    /// wire, if there is anything.
    pub fn wire_trouble(&self, wire: Wire) -> Option<String> {
        if !self.wire_live(wire) {
            return None;
        }
        let (r, name) = (&self.rover, wire.name());
        if wire == Wire::Pack {
            let used = Wire::ALL.into_iter().any(|w| w != wire && self.wire_live(w) && r.bus(w) == Some(Bus::Apart));
            return (r.spec.pack_apart() && !used).then(|| "The second pack is not wired to anything.".into());
        }
        if r.bus(wire).is_none() {
            return Some(match self.kit.loom.feed(wire) {
                Some(Feed::Pack) => format!("The {name} is wired to a second pack that is not there."),
                Some(Feed::Converter) => format!("The {name} is on the converter, and nothing feeds that."),
                _ => format!("The {name} is not wired to anything."),
            });
        }
        if wire == Wire::Generator {
            // It needs nothing from the battery it feeds.
            return r.engine.fault().filter(|_| r.engine.on).map(|f| f.why().into());
        }
        if !r.powered(wire) {
            return Some(format!("The battery behind the {name} is flat."));
        }
        match wire {
            Wire::Converter if r.tripped() => Some(format!("The converter's breaker is out: more was asked of it than its {:.0} W. It goes back in by itself.", power::CONVERTER_W)),
            Wire::Camera if r.hum > 0.1 => Some("The camera's picture is full of noise from the motors on the same battery.".into()),
            _ => None,
        }
    }
}
