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

    /// Where one of these could go that hasn't one already, as it stands.
    pub fn mounts(&self, kind: ItemKind) -> impl Iterator<Item = Slot> + '_ {
        let long = self.at(Slot::Frame).is_some();
        kind.slots().iter().copied().filter(move |&slot| self.at(slot) != Some(kind) && match slot {
            Slot::Twin(i) => self.at(Slot::Wheel(i)) == Some(kind),
            _ => long || !slot.on_extension(),
        })
    }

    /// Take off what is there, with anything that only holds on by it.
    pub fn take(&mut self, slot: Slot) -> Option<ItemKind> {
        let was = self.at(slot);
        self.parts.retain(|&(s, _)| s != slot && match slot {
            Slot::Frame => !s.on_extension(),
            Slot::Wheel(i) => s != Slot::Twin(i),
            _ => true,
        });
        was
    }

    /// Put this there. Whatever was there, or in its way, comes off.
    pub fn put(&mut self, slot: Slot, kind: ItemKind) {
        if self.at(slot) == Some(kind) { return; }
        self.take(slot);
        // An outer tyre takes up the room beside it.
        match slot {
            Slot::Left => _ = self.take(Slot::Twin(2)),
            Slot::Right => _ = self.take(Slot::Twin(3)),
            Slot::Twin(2) => _ = self.take(Slot::Left),
            Slot::Twin(_) => _ = self.take(Slot::Right),
            _ => {}
        }
        self.parts.push((slot, kind));
    }

    /// Move a part to another mount. What it finds there takes its old place if it can.
    pub fn shift(&mut self, from: Slot, to: Slot) {
        if from == to { return; }
        let Some(kind) = self.take(from) else { return };
        let old = self.at(to);
        self.put(to, kind);
        if let Some(old) = old && self.mounts(old).any(|s| s == from) {
            self.put(from, old);
        }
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
