// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A rover written down so that it can be put together again: what goes
//! where, and how it is set up. Anything else worth coming back to is another
//! field here with `#[serde(default)]`, and older islands keep their builds.

use super::parts::{self, Slot};
use super::{Ride, Rover, RoverSpec};
use crate::arm::Socket;
use crate::cargo::{Item, ItemKind};

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Build {
    /// Everything but the hat, which is Chompy's own business.
    pub parts: Vec<(Slot, ItemKind)>,
    #[serde(default)]
    pub socket: Socket,
    #[serde(default)]
    pub ride: Ride,
}

impl Build {
    pub fn of(rover: &Rover, items: &[Item]) -> Build {
        Build {
            parts: parts::fitted(items).filter(|(_, _, k)| k.comes_off()).map(|(_, s, k)| (s, k)).collect(),
            socket: rover.socket,
            ride: rover.spec.ride,
        }
    }

    pub fn at(&self, slot: Slot) -> Option<ItemKind> {
        self.parts.iter().find(|(s, _)| *s == slot).map(|(_, kind)| *kind)
    }

    pub fn spec(&self) -> RoverSpec {
        RoverSpec::fitted_at(self.parts.iter().copied(), self.ride)
    }

    /// What anybody who saw it go by would call it: whatever is oddest
    /// about it first, and a plain runabout if nothing is.
    pub fn nickname(&self) -> &'static str {
        use ItemKind::*;
        let count = |kind| self.parts.iter().filter(|(_, k)| *k == kind).count();
        let (jets, legs, floats) = (count(PulseJet), count(SpringLeg), count(Float));
        let spec = self.spec();
        let long = spec.links > 0;
        let tyres = spec.wheels.iter().filter(|w| w.tyre.is_some()).count();
        if tyres == 0 {
            return "Sledge";
        } else if tyres < spec.wheels.len() {
            return "Wobbler";
        }
        match (count(GullWing), jets, legs, floats) {
            (2, 1.., _, 2..) => "Floatplane",
            (2, _, 2.., _) => "Grasshopper",
            (2, 2.., _, _) => "Rocket plane",
            (2, 1, _, _) => "Jet glider",
            (2, ..) => "Glider",
            (_, 1.., _, 2..) => "Speedboat",
            (.., 2..) if count(PaddleWheel) >= 2 => "Paddle boat",
            (.., 2..) => "Raft",
            (_, 1.., 2.., _) => "Firecracker",
            (_, _, 3.., _) => "Flip machine",
            (_, _, 2, _) => "Springer",
            (_, 2.., ..) => "Twin rocket",
            (_, 1, ..) => "Hot rod",
            _ if spec.can_crab() => "Crab",
            _ if count(BushWheel) >= spec.wheels.len() => if long { "Bog hauler" } else { "Mudlark" },
            _ if long => "Long hauler",
            _ => match self.at(Slot::Motor) {
                None => "Pushcart",
                Some(RallyMotor) => "Racer",
                Some(Clockwork) => "Wind-up toy",
                _ if self.at(Slot::Bed).is_none() => "Bare bones",
                _ => "Runabout",
            },
        }
    }
}
