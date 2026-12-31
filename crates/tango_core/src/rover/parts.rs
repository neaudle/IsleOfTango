// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What can be put on the rover and taken off it again. A part is a loose
//! thing like any other (`cargo`) until it is fitted: then it rides along
//! `carried`, and `fitted` says where. The `RoverSpec` is worked out again from the
//! assemblies in `assembly`. What comes off is a loose thing again, in
//! Chompy's mouth, so nothing is ever used up and anything can be put back.
//!
//! Tyres and motor are swapped for others. A float or a pulsejet is
//! bolted on, in any of the places in `BOLTS`, and does there what it would
//! anywhere: lifts its corner out of the water, or pushes from where it is. What a
//! rover with one on the left and nothing on the right does is nobody's rule.
//!
//! A ladder frame links on behind and brings an axle and a length of bed.
//! Everything that asks about the rover's shape goes by its
//! list of wheels and the size of its hull, so nothing else knows there are such things.
//!
//! Part data is in `cargo/kinds/`, where each lies in `island::FINDS`, where it
//! goes in `slots` and `RoverSpec::place`, and models in
//! `tango_game/src/parts/rover_view/fittings.rs`.

use super::RoverSpec;
use crate::cargo::{Item, ItemKind};
use glam::{Quat, Vec3};
use std::f32::consts::FRAC_PI_2;

/// Where on the rover a part goes. There is room for one in each.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Slot {
    Tyres,
    Motor,
    /// Along the flanks, outside the wheels.
    Left,
    Right,
    /// Over the tail lamps, where a trailer would come up against it.
    Tail,
    /// Behind its own frame, another one with wheels and a bed of its own.
    Frame,
    /// On Chompy's head.
    Hat,
}

/// Where things are bolted on, in the order they are filled unless the driver
/// looks at another.
pub const BOLTS: [Slot; 3] = [Slot::Left, Slot::Right, Slot::Tail];

/// How far out along the flanks things are, m.
const OUT: f32 = 0.425;
/// How far down behind a pipe along a flank points, and how far up behind one
/// on the tail does, radians. Either way its push goes by the balance point,
/// so that off the ground the nose stays where it was pointed.
const TILT: f32 = 0.12;
const COCKED: f32 = 0.413;
/// How much longer a second frame makes it, m: as far as its wheels need to
/// stand clear of the pair in front, on any tyres.
pub const LINK: f32 = 0.46;

impl Slot {
    /// For whoever reads it.
    pub fn name(self) -> &'static str {
        match self {
            Slot::Tyres => "tyres",
            Slot::Motor => "motor",
            Slot::Left => "left",
            Slot::Right => "right",
            Slot::Tail => "tail",
            Slot::Frame => "behind",
            Slot::Hat => "hat",
        }
    }
}

impl ItemKind {
    /// Where this may go on a rover: nowhere, if it is no part of one.
    pub fn slots(self) -> &'static [Slot] {
        match self {
            ItemKind::RoadTyres | ItemKind::BushTyres => &[Slot::Tyres],
            ItemKind::StockMotor | ItemKind::RallyMotor | ItemKind::Clockwork => &[Slot::Motor],
            ItemKind::Float | ItemKind::PulseJet => &BOLTS,
            ItemKind::LadderFrame => &[Slot::Frame],
            ItemKind::HardHat | ItemKind::Sombrero | ItemKind::SouWester | ItemKind::CaptainsCap | ItemKind::Duck => &[Slot::Hat],
            _ => &[],
        }
    }

    pub fn is_part(self) -> bool {
        !self.slots().is_empty()
    }

    pub fn is_hat(self) -> bool {
        self.slots() == [Slot::Hat]
    }

    /// It can go in more than one place, or come off and leave the rover whole.
    pub fn bolts_on(self) -> bool {
        self.slots().len() > 1 || self.slots() == [Slot::Frame]
    }
}

impl RoverSpec {
    /// The runabout with these on it, each in the first place there is room.
    pub fn with(parts: impl IntoIterator<Item = ItemKind>) -> RoverSpec {
        let mut full = Vec::new();
        RoverSpec::fitted(parts.into_iter().filter_map(|kind| {
            let slot = *kind.slots().iter().find(|slot| !full.contains(*slot))?;
            full.push(slot);
            Some((slot, kind))
        }))
    }

    /// What is bolted on, and where.
    pub fn bolts(&self) -> impl Iterator<Item = (Slot, ItemKind)> + use<> {
        BOLTS.into_iter().zip(self.bolted).filter_map(|(slot, kind)| Some((slot, kind?)))
    }

    /// How many floats are on it.
    pub(super) fn floats(&self) -> f32 {
        self.bolts().filter(|(_, kind)| *kind == ItemKind::Float).count() as f32
    }

    /// Where the middle of this is when it is bolted on there, in the rover's own
    /// frame, and how it is turned: everything goes by this, and the eye as well.
    pub fn place(&self, slot: Slot, kind: ItemKind) -> (Vec3, Quat) {
        let end = self.tail();
        let side = if slot == Slot::Left { -1.0 } else { 1.0 };
        match (slot, kind) {
            (Slot::Motor, ItemKind::RallyMotor) => (self.motor_centre(kind), Quat::from_rotation_y(FRAC_PI_2)),
            (Slot::Motor, _) => (self.motor_centre(kind), Quat::IDENTITY),
            // The one that is there, or else where it would go.
            (Slot::Frame, _) => (Vec3::new(0.0, -0.015, end + LINK * if self.links > 0 { -0.5 } else { 0.5 }), Quat::IDENTITY),
            // Over the motor, and the key of a wind-up one.
            (Slot::Tail, ItemKind::PulseJet) => (Vec3::new(0.0, 0.27, end + 0.38), Quat::from_rotation_x(-COCKED)),
            (Slot::Tail, _) => (Vec3::new(0.0, 0.17, end + 0.1), Quat::from_rotation_y(FRAC_PI_2)),
            (_, ItemKind::PulseJet) => (Vec3::new(side * OUT, -0.057, 0.07), Quat::from_rotation_x(TILT)),
            _ => (Vec3::new(side * OUT, -0.02, 0.0), Quat::IDENTITY),
        }
    }
}

/// What is on the rover: its place in the game's list, and where it is on.
pub fn fitted(items: &[Item]) -> impl Iterator<Item = (usize, Slot, ItemKind)> {
    items.iter().enumerate().filter_map(|(i, it)| Some((i, it.fitted?, it.kind)))
}

/// Which thing is in a slot.
pub fn in_slot(items: &[Item], slot: Slot) -> Option<usize> {
    fitted(items).find(|(_, on, _)| *on == slot).map(|(i, ..)| i)
}

/// The runabout with whatever of these is on it.
pub fn made_of(items: &[Item]) -> RoverSpec {
    RoverSpec::fitted(fitted(items).map(|(_, slot, kind)| (slot, kind)))
}
