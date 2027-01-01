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
//! them may be empty. Wings slide out from the sides. A float, a pulsejet or a spring leg is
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

use super::RoverSpec;
use crate::cargo::{Item, ItemKind, RACK_FRONT};
use glam::{Quat, Vec3};
use std::f32::consts::FRAC_PI_2;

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
    WingLeft,
    WingRight,
    /// A matching outer tyre on a fixed hub of the main frame.
    Twin(u8),
    HighLeft,
    HighRight,
}

/// Where things are bolted on, in the order they are filled unless the driver
/// looks at another.
pub const WINGS: [Slot; 2] = [Slot::WingLeft, Slot::WingRight];
pub const PYLONS: [Slot; 2] = [Slot::HighLeft, Slot::HighRight];
pub const BOLTS: [Slot; 3] = [Slot::Left, Slot::Right, Slot::Tail];

/// Every hub there can be, on however many frames.
const HUBS: [Slot; 8] = [Slot::Wheel(0), Slot::Wheel(1), Slot::Wheel(2), Slot::Wheel(3), Slot::Wheel(4), Slot::Wheel(5), Slot::Twin(2), Slot::Twin(3)];

/// How far out along the flanks things are, m.
const OUT: f32 = 0.425;
/// How far down behind a pipe along a flank points, and how far up behind one
/// on the tail does, radians. Either way its push goes by the balance point,
/// so that off the ground the nose stays where it was pointed.
const TILT: f32 = 0.12;
const COCKED: f32 = 0.413;
/// How high the middle of a leg is, m.
const LEGGY: f32 = 0.1;
/// How much longer a second frame makes it, m: as far as its wheels need to
/// stand clear of the pair in front, on any tyres.
pub const LINK: f32 = 0.46;

impl Slot {
    pub fn on_extension(self) -> bool {
        matches!(self, Self::Wheel(4..) | Self::HighLeft | Self::HighRight)
    }

    /// The mount on the other side that makes a pair with it.
    pub fn across(self) -> Option<Slot> {
        Some(match self {
            Self::Wheel(i) => Self::Wheel(i ^ 1),
            Self::Twin(i) => Self::Twin(i ^ 1),
            Self::Left => Self::Right,
            Self::Right => Self::Left,
            Self::WingLeft => Self::WingRight,
            Self::WingRight => Self::WingLeft,
            Self::HighLeft => Self::HighRight,
            Self::HighRight => Self::HighLeft,
            Self::Motor | Self::Bed | Self::Tail | Self::Frame | Self::Hat => return None,
        })
    }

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
            Slot::Motor => "motor",
            Slot::WingLeft => "left wing",
            Slot::WingRight => "right wing",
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
            ItemKind::RoadWheel | ItemKind::BushWheel => &HUBS,
            // The split drive runs on fixed rear hubs.
            ItemKind::PaddleWheel => &[Slot::Wheel(2), Slot::Wheel(3), Slot::Wheel(4), Slot::Wheel(5)],
            // The nose already has a steering rack. Prefer the longest lever.
            ItemKind::SwivelWheel => &[Slot::Wheel(4), Slot::Wheel(5), Slot::Wheel(2), Slot::Wheel(3)],
            ItemKind::Flatbed => &[Slot::Bed],
            ItemKind::StockMotor | ItemKind::RallyMotor | ItemKind::Clockwork => &[Slot::Motor],
            ItemKind::Float | ItemKind::SpringLeg => &BOLTS,
            ItemKind::PulseJet => &[Slot::Left, Slot::Right, Slot::Tail, Slot::HighLeft, Slot::HighRight],
            ItemKind::GullWing => &WINGS,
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
    let mut on = super::STOCK.to_vec();
    let mut full = Vec::new();
    for kind in kinds {
        if kind == ItemKind::LadderFrame {
            on.extend([(Slot::Frame, kind), (Slot::Wheel(4), ItemKind::RoadWheel), (Slot::Wheel(5), ItemKind::RoadWheel)]);
        } else if kind.is_wheel() {
            on.iter_mut().filter(|(slot, _)| kind.slots().contains(slot)).for_each(|(_, was)| *was = kind);
        } else if let Some(&slot) = kind.slots().iter().find(|slot| !full.contains(*slot) && (!slot.on_extension() || on.iter().any(|(s, _)| *s == Slot::Frame))) {
            full.push(slot);
            on.retain(|(was, _)| *was != slot);
            on.push((slot, kind));
        }
    }
    on
}

impl RoverSpec {
    /// The runabout made over with these.
    pub fn with(parts: impl IntoIterator<Item = ItemKind>) -> RoverSpec {
        RoverSpec::fitted(made_over(parts))
    }

    /// What is bolted on, and where.
    pub fn bolts(&self) -> impl Iterator<Item = (Slot, ItemKind)> + use<> {
        let high = PYLONS.into_iter().zip(self.pylons).filter_map(|(slot, on)| on.then_some((slot, ItemKind::PulseJet)));
        let wings = WINGS.into_iter().zip(self.wings).filter_map(|(slot, on)| on.then_some((slot, ItemKind::GullWing)));
        BOLTS.into_iter().zip(self.bolted).filter_map(|(slot, kind)| Some((slot, kind?))).chain(high).chain(wings)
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

    /// Where the middle of this is when it is bolted on there, in the rover's own
    /// frame, and how it is turned: everything goes by this, and the eye as well.
    pub fn place(&self, slot: Slot, kind: ItemKind) -> (Vec3, Quat) {
        let end = self.tail();
        let side = if matches!(slot, Slot::Left | Slot::HighLeft | Slot::WingLeft) { -1.0 } else { 1.0 };
        match (slot, kind) {
            // About where its hub is with the rover standing on it, face outwards.
            (Slot::Wheel(i) | Slot::Twin(i), _) => {
                let at = self.wheels.get(i as usize).map_or(Vec3::ZERO, |w| {
                    w.attach + Vec3::X * w.casing_offset(matches!(slot, Slot::Twin(_)))
                });
                (at - Vec3::Y * (self.ride.strut() - 0.04), Quat::from_rotation_z(-FRAC_PI_2 * at.x.signum()))
            }
            (Slot::Bed, _) => (Vec3::new(0.0, self.body_half.y + 0.015, RACK_FRONT * 0.5), Quat::IDENTITY),
            (Slot::Motor, ItemKind::RallyMotor) => (self.motor_centre(kind), Quat::from_rotation_y(FRAC_PI_2)),
            (Slot::Motor, _) => (self.motor_centre(kind), Quat::IDENTITY),
            // The one that is there, or else where it would go.
            (Slot::Frame, _) => (Vec3::new(0.0, 0.03, end + LINK * if self.links > 0 { -0.5 } else { 0.5 }), Quat::IDENTITY),
            // The raised pipes sit behind the wing slides, canted down
            // towards the centre of mass so thrust doesn't bury the bow.
            (Slot::HighLeft | Slot::HighRight, _) =>
                (Vec3::new(side * OUT, 0.205, end - 0.025), Quat::from_rotation_x(-0.32)),
            // Over the motor, and the key of a wind-up one.
            (Slot::Tail, ItemKind::PulseJet) => (Vec3::new(0.0, 0.27, end + 0.38), Quat::from_rotation_x(-COCKED)),
            // On end, with its foot down and clear of the road. Along a flank it is clamped on
            // where the rest of the rover balances, or even a pair would stand it on its tail.
            (Slot::Tail, ItemKind::SpringLeg) => (Vec3::new(0.0, LEGGY, end + 0.13), Quat::from_rotation_x(FRAC_PI_2)),
            (_, ItemKind::SpringLeg) => (Vec3::new(side * (OUT + 0.015), LEGGY, self.balance.z), Quat::from_rotation_x(FRAC_PI_2)),
            (_, ItemKind::GullWing) => {
                // Raise both rails together to clear even a fully wound leg.
                let high = self.bolted[..2].contains(&Some(ItemKind::SpringLeg));
                (Vec3::new(side * super::wings::ROOT, if high { 0.50 } else { 0.20 }, self.balance.z), Quat::IDENTITY)
            }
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
