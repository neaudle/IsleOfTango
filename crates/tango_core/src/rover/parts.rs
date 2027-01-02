// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What can be put on the rover and taken off it again. A part is a loose
//! thing like any other (`cargo`) until it is fitted: then it rides along
//! `carried`, and `fitted` says where. The `RoverSpec` is worked out again from
//! them in `assembly`. What comes off is a loose thing again, in
//! Chompy's mouth, so nothing is ever used up and anything can be put back.
//!
//! There is a place for each wheel, one for the motor and one for the bed, and any of
//! them may be empty. A float, a pulsejet or a spring leg is
//! bolted on, in any of the places in `BOLTS`, and does there what it would
//! anywhere: lifts its corner out of the water, or pushes from where it is. What a
//! rover with one on the left and nothing on the right does is nobody's rule, and nor is
//! what it does on wheels that do not match.
//!
//! A ladder frame links on behind and brings two more hubs and a length of bed.
//! Everything that asks about the rover's shape goes by its
//! list of wheels and the size of its hull, so nothing else knows there are such things.
//!
//! Part data is in `cargo/kinds/`, where each lies in `island::FINDS`, where it
//! goes in `slots` and `RoverSpec::place`, and models in
//! `tango_game/src/parts/rover_view/fittings.rs`.

use super::{RoverSpec, layout};
use crate::cargo::{Item, ItemKind};
use glam::{Quat, Vec3};

/// Where on the rover a part goes. There is room for one in each.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Slot {
    /// On a hub, by its number in `RoverSpec::wheels`: the front pair, left and right, and so on back.
    Wheel(u8),
    Motor,
    /// On top of the frame, behind Chompy.
    Bed,
    /// Along the flanks, outside the wheels.
    Left,
    Right,
    /// Over the tail lamps, where a trailer would come up against it.
    Tail,
    /// Behind its own frame, another one with wheels and a bed of its own.
    Frame,
    /// On Chompy's head.
    Hat,
    /// A matching outer tyre on a fixed hub of the main frame.
    Twin(u8),
    HighLeft,
    HighRight,
}

/// Where things are bolted on, in the order they are filled unless the driver
/// looks at another.
pub const PYLONS: [Slot; 2] = [Slot::HighLeft, Slot::HighRight];
pub const BOLTS: [Slot; 3] = [Slot::Left, Slot::Right, Slot::Tail];

/// How much longer a second frame makes it, m: as far as its wheels need to
/// stand clear of the pair in front, on any tyres.
pub const LINK: f32 = 0.46;

impl Slot {
    /// For whoever reads it.
    pub fn name(self) -> &'static str {
        match self {
            Slot::Wheel(0) => "front-left",
            Slot::Wheel(1) => "front-right",
            Slot::Wheel(2) => "rear-left",
            Slot::Wheel(3) => "rear-right",
            Slot::Wheel(4) => "last-left",
            Slot::Wheel(_) => "last-right",
            Slot::Twin(2) => "outer-left",
            Slot::Twin(_) => "outer-right",
            Slot::Bed => "bed",
            Slot::Motor => "powertrain",
            Slot::HighLeft => "high-left",
            Slot::HighRight => "high-right",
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
            ItemKind::RoadWheel | ItemKind::BushWheel => layout::WHEELS,
            // The split drive runs on fixed rear hubs.
            ItemKind::PaddleWheel => layout::FIXED,
            // The nose already has a steering rack. Prefer the longest lever.
            ItemKind::SwivelWheel => layout::LONGEST_FIRST,
            ItemKind::Flatbed => &[Slot::Bed],
            ItemKind::StockMotor | ItemKind::RallyMotor | ItemKind::Clockwork => &[Slot::Motor],
            ItemKind::Float | ItemKind::SpringLeg => &BOLTS,
            ItemKind::PulseJet => &[Slot::Left, Slot::Right, Slot::Tail, Slot::HighLeft, Slot::HighRight],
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

    pub fn is_wheel(self) -> bool {
        matches!(self.slots().first(), Some(Slot::Wheel(_)))
    }

    /// Chompy can take it off the rover again. A hat he only ever loses.
    pub fn comes_off(self) -> bool {
        self.is_part() && !self.is_hat()
    }

    /// There is more than one place it can go.
    pub fn has_a_choice(self) -> bool {
        self.slots().len() > 1
    }
}

/// What is on the runabout made over with these: a wheel goes on every hub, and anything else
/// in the first place with nothing of theirs in it.
pub(crate) fn made_over(kinds: impl IntoIterator<Item = ItemKind>) -> Vec<(Slot, ItemKind)> {
    let mut kinds: Vec<_> = kinds.into_iter().collect();
    // The hubs first, and then what goes on them.
    kinds.sort_by_key(|kind| *kind != ItemKind::LadderFrame);
    let mut build = super::build::Build { parts: super::STOCK.to_vec(), ..Default::default() };
    let mut full = Vec::new();
    for kind in kinds {
        if kind == ItemKind::LadderFrame {
            build.install(Slot::Frame, kind, false, |_| 2);
        } else if kind.is_wheel() {
            for (slot, was) in &mut build.parts {
                if kind.slots().contains(slot) { *was = kind; }
            }
        } else if let Some(&slot) = kind.slots().iter().find(|s| !full.contains(*s) && build.supported(**s, kind)) {
            full.push(slot);
            build.parts.retain(|(was, _)| *was != slot);
            build.parts.push((slot, kind));
        }
    }
    build.parts
}

impl RoverSpec {
    /// The runabout made over with these.
    pub fn with(parts: impl IntoIterator<Item = ItemKind>) -> RoverSpec {
        RoverSpec::fitted(made_over(parts))
    }

    /// What is bolted on, and where.
    pub fn bolts(&self) -> impl Iterator<Item = (Slot, ItemKind)> + use<> {
        let high = PYLONS.into_iter().zip(self.pylons).filter_map(|(slot, on)| on.then_some((slot, ItemKind::PulseJet)));
        BOLTS.into_iter().zip(self.bolted).filter_map(|(slot, kind)| Some((slot, kind?))).chain(high)
    }

    /// Opposing throttle valves can work together even across frame sections.
    pub fn twin_jets(&self) -> bool {
        (0..2).all(|i| self.pylons[i] || self.bolted[i] == Some(ItemKind::PulseJet))
    }

    /// With a swivel on each rear hub the equipment lever can gang the
    /// racks together. Powered attachments take precedence on that lever.
    pub fn can_crab(&self) -> bool {
        let rear = &self.wheels[2..];
        rear.chunks_exact(2).any(|pair| pair.iter().all(|w| w.swivel))
            && rear.iter().all(|w| w.swivel || w.tyre.is_none())
            && self.bolts().all(|(_, kind)| matches!(kind, ItemKind::Float | ItemKind::SpringLeg))
    }

    /// Keep the original single lever shortcut when nothing else uses it.
    pub fn legs_on_lever(&self) -> bool {
        self.bolted.contains(&Some(ItemKind::SpringLeg)) && !self.can_crab()
            && self.bolts().all(|(_, k)| matches!(k, ItemKind::Float | ItemKind::SpringLeg))
    }

    /// How many floats are on it.
    pub(super) fn floats(&self) -> f32 {
        self.bolts().filter(|(_, kind)| *kind == ItemKind::Float).count() as f32
    }
}

/// What is on the rover: its place in the game's list, and where it is on.
pub fn fitted(items: &[Item]) -> impl Iterator<Item = (usize, Slot, ItemKind)> {
    items.iter().enumerate().filter_map(|(i, it)| Some((i, it.fitted?, it.kind)))
}

/// The parts a new rover has on it.
pub(crate) fn own(at: Vec3) -> impl Iterator<Item = Item> {
    let tags = ["road-wheel-a", "road-wheel-b", "road-wheel-c", "road-wheel-d", "stock-motor", "flatbed"];
    super::STOCK.into_iter().zip(tags).map(move |((slot, kind), tag)| {
        let mut it = Item::at(kind, at, Quat::IDENTITY).tagged(tag);
        (it.fitted, it.carried, it.asleep) = (Some(slot), true, true);
        it
    })
}

/// Which thing is in a slot.
pub fn in_slot(items: &[Item], slot: Slot) -> Option<usize> {
    fitted(items).find(|(_, on, _)| *on == slot).map(|(i, ..)| i)
}

/// The rover with whatever of these is on it.
pub fn made_of(items: &[Item], ride: super::Ride) -> RoverSpec {
    RoverSpec::fitted_at(fitted(items).map(|(_, slot, kind)| (slot, kind)), ride)
}
