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

impl Slot {
    /// Removing the support also removes this mount.
    pub(crate) fn support(self) -> Option<Slot> {
        match self {
            Slot::Twin(i) => Some(Slot::Wheel(i)),
            _ if self.on_extension() => Some(Slot::Frame),
            _ => None,
        }
    }

    fn conflicts_with(self) -> Option<Slot> {
        match self {
            Slot::Left => Some(Slot::Twin(2)),
            Slot::Right => Some(Slot::Twin(3)),
            Slot::Twin(2) => Some(Slot::Left),
            Slot::Twin(3) => Some(Slot::Right),
            _ => None,
        }
    }
}

impl Build {
    pub fn of(rover: &Rover, items: &[Item]) -> Build {
        Build {
            parts: parts::fitted(items).filter(|(_, _, k)| k.comes_off()).map(|(_, s, k)| (s, k)).collect(),
            socket: rover.socket,
            ride: rover.spec.ride,
        }
    }

    /// Raw fittings can come from an older island. Ignore unsupported pieces
    /// when weighing them, without changing the saved items or their order.
    pub(super) fn from_fittings(parts: impl IntoIterator<Item = (Slot, ItemKind)>) -> Self {
        let mut build = Build::default();
        for (slot, kind) in parts {
            if kind.comes_off() && kind.slots().contains(&slot) && build.at(slot).is_none() {
                build.parts.push((slot, kind));
            }
        }
        for i in (0..build.parts.len()).rev() {
            let (slot, kind) = build.parts[i];
            if !build.supported(slot, kind) || !build.clear(slot) {
                build.parts.remove(i);
            }
        }
        build
    }

    pub fn at(&self, slot: Slot) -> Option<ItemKind> {
        self.parts.iter().find(|(s, _)| *s == slot).map(|(_, kind)| *kind)
    }

    pub(super) fn supported(&self, slot: Slot, kind: ItemKind) -> bool {
        slot.support().is_none_or(|parent| {
            self.at(parent).is_some_and(|on| !matches!(slot, Slot::Twin(_)) || on == kind)
        })
    }

    fn clear(&self, slot: Slot) -> bool {
        slot.conflicts_with().is_none_or(|other| self.at(other).is_none())
    }

    /// A claw can only take one tyre at a time. Frame fittings can fall free.
    pub(crate) fn accessible(&self, slot: Slot) -> bool {
        !self.parts.iter().any(|&(s, _)| matches!(s, Slot::Twin(_)) && s.support() == Some(slot))
    }

    pub(crate) fn single_fit(&self, from: Option<Slot>, slot: Slot, kind: ItemKind) -> bool {
        if from.is_some_and(|s| !self.accessible(s) || slot.support() == Some(s)) { return false; }
        kind.slots().contains(&slot) && self.supported(slot, kind) && self.clear(slot) && self.accessible(slot)
    }

    /// Check the finished layout, independent of the order its parts were saved in.
    pub fn validate(&self) -> Result<(), &'static str> {
        for (n, &(slot, kind)) in self.parts.iter().enumerate() {
            if !kind.comes_off() || !kind.slots().contains(&slot)
                || self.parts[..n].iter().any(|&(s, _)| s == slot) {
                return Err("These parts no longer fit here.");
            }
            if !self.clear(slot) || !self.supported(slot, kind) {
                return Err(if slot.on_extension() { "Fit the frame first." }
                    else { "Outer tyres need matching wheels and clear sides." });
            }
        }
        Ok(())
    }

    /// The workshop can put displaced parts back on the shelf.
    pub fn mounts(&self, kind: ItemKind) -> impl Iterator<Item = Slot> + '_ {
        kind.slots().iter().copied().filter(move |&slot|
            kind.comes_off() && self.at(slot) != Some(kind) && self.supported(slot, kind))
    }

    pub fn take(&mut self, slot: Slot) -> Option<ItemKind> {
        let was = self.at(slot);
        self.parts.retain(|&(s, _)| s != slot && s.support() != Some(slot));
        was
    }

    pub fn put(&mut self, slot: Slot, kind: ItemKind) -> bool {
        if !self.mounts(kind).any(|s| s == slot) { return false; }
        self.take(slot);
        if let Some(other) = slot.conflicts_with() { self.take(other); }
        self.parts.push((slot, kind));
        true
    }

    /// Move a part to another mount. What it finds there takes its old place if it can.
    pub fn shift(&mut self, from: Slot, to: Slot) -> bool {
        let Some(kind) = self.at(from) else { return false };
        if to.support() == Some(from) || !self.mounts(kind).any(|s| s == to) { return false; }
        self.take(from);
        let old = self.at(to);
        self.put(to, kind);
        if let Some(old) = old { self.put(from, old); }
        true
    }

    /// Move or shelve a matching pair together when the workshop mirror is on.
    pub fn relocate(&mut self, from: Slot, to: Option<Slot>, mirror: bool) {
        let mate = from.across().filter(|&s| mirror && self.at(s) == self.at(from));
        if let Some(to) = to {
            if !self.shift(from, to) { return; }
            if let Some((a, b)) = mate.zip(to.across()) && a != to {
                self.shift(a, b);
            }
        } else {
            self.take(from);
            if let Some(s) = mate { self.take(s); }
        }
    }

    /// Preview a shelf or rack part, including a matching spare or wheels for a new frame.
    pub fn install(&mut self, slot: Slot, kind: ItemKind, mirror: bool, spares: impl Fn(ItemKind) -> usize) {
        if !self.put(slot, kind) { return; }
        if let Some(mate) = slot.across() && mirror && spares(kind) > 1 {
            self.put(mate, kind);
        }
        if kind == ItemKind::LadderFrame {
            use ItemKind::*;
            if let Some(wheel) = [RoadWheel, SwivelWheel, BushWheel, PaddleWheel]
                .into_iter().find(|&k| spares(k) > 1) {
                self.put(Slot::Wheel(4), wheel);
                self.put(Slot::Wheel(5), wheel);
            }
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
        match (jets, legs, floats) {
            (1.., _, 2..) => "Speedboat",
            (.., 2..) if count(PaddleWheel) >= 2 => "Paddle boat",
            (.., 2..) => "Raft",
            (1.., 2.., _) => "Firecracker",
            (_, 3.., _) => "Flip machine",
            (_, 2, _) => "Springer",
            (2.., ..) => "Twin rocket",
            (1, ..) => "Hot rod",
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
