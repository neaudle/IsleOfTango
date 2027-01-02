// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Geometry and constraints of the mounts. Slot numbers are persistent save
//! identities. A layout exposes only the axles supplied by the fitted frames.

use super::{RoverSpec, parts::{LINK, Slot}};
use crate::cargo::{ItemKind, RACK_FRONT};
use glam::{Quat, Vec3};
use std::f32::consts::FRAC_PI_2;

const FRONT: [Slot; 2] = [Slot::Wheel(0), Slot::Wheel(1)];
const REAR: [Slot; 2] = [Slot::Wheel(2), Slot::Wheel(3)];
const EXTENSION: [Slot; 2] = [Slot::Wheel(4), Slot::Wheel(5)];
const OUTER: [Slot; 2] = [Slot::Twin(2), Slot::Twin(3)];
const AXLES: [[Slot; 2]; 3] = [FRONT, REAR, EXTENSION];

/// All compatible mounts in fitting order, including optional assemblies.
/// This list is also used to read saves before the frame is known.
pub(super) const WHEELS: &[Slot] = [FRONT, REAR, EXTENSION, OUTER].as_flattened();
pub(super) const FIXED: &[Slot] = [REAR, EXTENSION].as_flattened();
pub(super) const LONGEST_FIRST: &[Slot] = [EXTENSION, REAR].as_flattened();

const TRACK: f32 = 0.215;
const HUBS: f32 = 0.24;
/// How far out along the flanks things are, m.
const OUT: f32 = 0.425;
/// How far down behind a pipe along a flank points, and how far up behind one
/// on the tail does, radians. Either way its push goes by the balance point,
/// so that off the ground the nose stays where it was pointed.
const TILT: f32 = 0.12;
const COCKED: f32 = 0.413;
/// How high the middle of a leg is, m.
const LEGGY: f32 = 0.1;

#[derive(Clone, Copy, Debug)]
pub struct MountLayout {
    pub(super) links: u8,
}

impl MountLayout {
    pub fn from_parts(at: impl Fn(Slot) -> Option<ItemKind>) -> Self {
        Self { links: u8::from(at(Slot::Frame) == Some(ItemKind::LadderFrame)) }
    }

    pub fn axles(self) -> &'static [[Slot; 2]] {
        &AXLES[..2 + self.links as usize]
    }

    /// Wheel indices are also their positions in RoverSpec::wheels.
    pub fn hubs(self) -> std::ops::Range<u8> {
        0..self.axles().as_flattened().len() as u8
    }

    pub(super) fn hubs_on(self, frame: Slot) -> impl Iterator<Item = Slot> {
        self.axles().as_flattened().iter().copied().filter(move |slot| slot.depends_on(frame))
    }

    pub fn is_middle(self, slot: Slot) -> bool {
        !FRONT.contains(&slot) && self.behind(slot).next().is_some()
    }

    /// Hubs aft of the selected wheel, for steering advice.
    pub fn behind(self, slot: Slot) -> impl Iterator<Item = Slot> {
        self.axles().iter().skip_while(move |pair| !pair.contains(&slot)).skip(1).flatten().copied()
    }

    /// Mounts that exist on this chassis. A twin additionally needs a
    /// matching tyre, checked against the actual fittings by Build.
    pub fn contains(self, slot: Slot) -> bool {
        match slot {
            Slot::Wheel(_) => self.axles().as_flattened().contains(&slot),
            Slot::Twin(_) => OUTER.contains(&slot),
            _ => !slot.on_extension() || self.links > 0,
        }
    }

    pub(super) fn hub(self, i: u8, wheel: Option<ItemKind>, half: f32) -> (Vec3, bool) {
        debug_assert!(self.contains(Slot::Wheel(i)));
        let axle = i / 2;
        let z = if axle == 0 { -HUBS } else { HUBS + LINK * (axle - 1) as f32 };
        // Shallow road rims tuck inside the bed edge.
        let inner = if wheel == Some(ItemKind::RoadWheel) { 0.18 } else { TRACK };
        let out = inner + half;
        (Vec3::new(if i % 2 == 0 { -out } else { out }, 0.0, z), axle == 0)
    }
}

impl RoverSpec {
    pub fn layout(&self) -> MountLayout {
        MountLayout { links: self.links }
    }

    /// The workshop offers an unmounted wheel just outside the rail so it
    /// clears the fitted wheel while dragging, even for a recessed road rim.
    pub fn preview_place(&self, slot: Slot, kind: ItemKind) -> (Vec3, Quat) {
        let (mut at, turn) = self.place(slot, kind);
        if matches!(slot, Slot::Wheel(_)) {
            at.x = at.x.signum() * (TRACK + kind.build().0.y);
        }
        (at, turn)
    }

    /// Where the middle of this is when it is bolted on there, in the rover's own
    /// frame, and how it is turned: everything goes by this, and the eye as well.
    pub fn place(&self, slot: Slot, kind: ItemKind) -> (Vec3, Quat) {
        let end = self.tail();
        let side = if matches!(slot, Slot::Left | Slot::HighLeft) { -1.0 } else { 1.0 };
        match (slot, kind) {
            // About where its hub is with the rover standing on it, face outwards.
            (Slot::Wheel(i) | Slot::Twin(i), _) => {
                let at = self.wheels.get(i as usize).map_or(Vec3::ZERO, |w| {
                    w.attach + Vec3::X * w.casing_offset(matches!(slot, Slot::Twin(_)))
                });
                (at - Vec3::Y * (self.ride.strut() - 0.04), Quat::from_rotation_z(-FRAC_PI_2 * at.x.signum()))
            }
            (Slot::Bed, _) => (Vec3::new(0.0, self.body_half.y + 0.015, RACK_FRONT * 0.5), Quat::IDENTITY),
            (Slot::RearBed, _) => {
                let y = if kind == ItemKind::OpenPlatform { super::OPEN_TOP - kind.facts().half.y } else { self.body_half.y + 0.015 };
                (Vec3::new(0.0, y, end - LINK * 0.5), Quat::IDENTITY)
            }
            // Between the original axles, even with the ladder extension fitted.
            (Slot::Motor, _) => (Vec3::new(0.0, -0.01, 0.0), Quat::IDENTITY),
            // The one that is there, or else where it would go.
            (Slot::Frame, _) => (Vec3::new(0.0, -0.019, end + LINK * if self.links > 0 { -0.5 } else { 0.5 }), Quat::IDENTITY),
            // The raised pipes are canted down
            // towards the centre of mass so thrust doesn't bury the bow.
            (Slot::HighLeft | Slot::HighRight, _) =>
                (Vec3::new(side * OUT, 0.205, end - 0.025), Quat::from_rotation_x(-0.32)),
            (Slot::Tail, ItemKind::PulseJet) => (Vec3::new(0.0, 0.27, end + 0.38), Quat::from_rotation_x(-COCKED)),
            // On end, with its foot down and clear of the road. Along a flank it is clamped on
            // where the rest of the rover balances, or even a pair would stand it on its tail.
            (Slot::Tail, ItemKind::SpringLeg) => (Vec3::new(0.0, LEGGY, end + 0.13), Quat::from_rotation_x(FRAC_PI_2)),
            (_, ItemKind::SpringLeg) => (Vec3::new(side * (OUT + 0.015), LEGGY, self.balance.z), Quat::from_rotation_x(FRAC_PI_2)),
            (Slot::Tail, _) => (Vec3::new(0.0, 0.17, end + 0.1), Quat::from_rotation_y(FRAC_PI_2)),
            (_, ItemKind::PulseJet) => (Vec3::new(side * OUT, -0.057, 0.07), Quat::from_rotation_x(TILT)),
            _ => (Vec3::new(side * OUT, -0.02, 0.0), Quat::IDENTITY),
        }
    }
}

impl Slot {
    pub fn on_extension(self) -> bool {
        self == Self::RearBed || EXTENSION.contains(&self) || super::parts::PYLONS.contains(&self)
    }

    /// The mount on the other side that makes a pair with it.
    pub fn across(self) -> Option<Slot> {
        Some(match self {
            Self::Wheel(i) => Self::Wheel(i ^ 1),
            Self::Twin(i) => Self::Twin(i ^ 1),
            Self::Left => Self::Right,
            Self::Right => Self::Left,
            Self::HighLeft => Self::HighRight,
            Self::HighRight => Self::HighLeft,
            Self::RearBed | Self::Motor | Self::Bed | Self::Tail | Self::Frame | Self::Hat => return None,
        })
    }

    /// Removing the support also removes this mount.
    pub(super) fn support(self) -> Option<Slot> {
        match self {
            Slot::Twin(i) => Some(Slot::Wheel(i)),
            _ if self.on_extension() => Some(Slot::Frame),
            _ => None,
        }
    }

    /// Prefer a vacant primary mount to doubling an existing wheel.
    pub fn primary(self) -> bool {
        !matches!(self, Slot::Twin(_))
    }

    pub(crate) fn depends_on(self, removed: Slot) -> bool {
        self.support() == Some(removed)
    }

    pub(super) fn conflicts_with(self) -> Option<Slot> {
        [Slot::Left, Slot::Right].into_iter().zip(OUTER).find_map(|(side, twin)| {
            if self == side { Some(twin) } else if self == twin { Some(side) } else { None }
        })
    }
}
