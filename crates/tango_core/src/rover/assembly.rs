// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover worked out from what is on it. All it has of its own is a ladder frame with a
//! hub at each corner, a nose and Chompy. Its wheels, its motor and its bed are parts like any
//! other, and with one of them off it is what is left: down on a hub, with nothing to
//! push it, or with nowhere to put anything.

use super::parts::{BOLTS, LINK, Slot};
use super::{HUB, RoverSpec, Tyre, WheelSpec};
use crate::cargo::{ItemKind, RACK_FRONT, RAIL_H};
use glam::Vec3;

/// What a new one has on it.
pub const STOCK: [(Slot, ItemKind); 6] = [
    (Slot::Wheel(0), ItemKind::RoadWheel),
    (Slot::Wheel(1), ItemKind::RoadWheel),
    (Slot::Wheel(2), ItemKind::RoadWheel),
    (Slot::Wheel(3), ItemKind::RoadWheel),
    (Slot::Motor, ItemKind::StockMotor),
    (Slot::Bed, ItemKind::Flatbed),
];

/// The frame with its hubs, its nose and Chompy, kg, and the first moment of that, kg m.
const FRAME_KG: f32 = 17.0;
// The hitch and rear crossmember are included in FRAME_KG. Account for
// their longitudinal moment separately as they move with the last section.
const TAIL_KG: f32 = 3.0;
const FRAME_MOMENT: Vec3 = Vec3::new(0.0, -1.546, -0.598);
/// Half the length of the first frame, how far from its middle either pair of its hubs is, and
/// how far out a tyre of no width would be, m.
const FRAME: f32 = 0.36;
const HUBS: f32 = 0.24;
const TRACK: f32 = 0.215;
// The shallow road rims tuck 20 mm inside the bed edge.
const INSET: f32 = 0.18;

struct Drive {
    pull: f32,
    power: f32,
    top: f32,
    reverse: f32,
    front: f32,
    brakes: f32,
    winds: f32,
}

const MILD: Drive = Drive {
    pull: 112.0, power: 155.0, top: 5.9, reverse: 2.3, front: 0.45,
    brakes: 260.0, winds: 0.0,
};

impl Drive {
    fn motor(kind: ItemKind) -> Self {
        match kind {
            ItemKind::StockMotor => MILD,
            ItemKind::RallyMotor => Self {
                pull: 344.0, power: 1900.0, top: 18.5, reverse: 7.0, front: 0.38,
                brakes: 312.0, winds: 0.0,
            },
            ItemKind::Clockwork => Self {
                pull: 215.0, power: 722.0, top: 12.0, reverse: 5.0, front: 0.32,
                brakes: 260.0, winds: 2000.0,
            },
            _ => unreachable!("not a motor"),
        }
    }
}

impl Tyre {
    fn on(wheel: ItemKind) -> Self {
        match wheel {
            ItemKind::RoadWheel => {
                let size = wheel.facts().half;
                Self { radius: size.x, half: size.y, grip: 1.0, loose: 0.9 }
            }
            ItemKind::SwivelWheel => Self::SWIVEL,
            ItemKind::PaddleWheel => Self { radius: 0.16, half: 0.075, grip: 0.74, loose: 0.85 },
            ItemKind::BushWheel => Self { radius: 0.165, half: 0.079, grip: 0.9, loose: 1.45 },
            _ => unreachable!("not a wheel"),
        }
    }
}

impl RoverSpec {
    pub fn runabout() -> Self {
        Self::fitted(STOCK)
    }

    /// The bare frame with exactly these on it.
    pub fn fitted(parts: impl IntoIterator<Item = (Slot, ItemKind)>) -> Self {
        Self::fitted_at(parts, super::Ride::Stock)
    }

    /// Weigh the wheels at their chosen height along with the rest of the frame.
    pub fn fitted_at(parts: impl IntoIterator<Item = (Slot, ItemKind)>, ride: super::Ride) -> Self {
        let on: Vec<_> = parts.into_iter().filter(|(slot, kind)| kind.slots().contains(slot)).collect();
        let at = |slot: Slot| on.iter().find(|(s, _)| *s == slot).map(|(_, kind)| *kind);
        // With no motor there are still the brakes.
        let drive = at(Slot::Motor).map_or(Drive { pull: 0.0, power: 0.0, ..MILD }, Drive::motor);
        let bed = at(Slot::Bed).is_some();
        let links = u8::from(at(Slot::Frame).is_some());
        let offset = LINK * links as f32 * 0.5;
        let hub = |i: u8| {
            let axle = i / 2;
            let z = if axle == 0 { -HUBS } else { HUBS + LINK * (axle - 1) as f32 };
            let wheel = at(Slot::Wheel(i));
            let swivel = wheel == Some(ItemKind::SwivelWheel);
            // Two tyres share one spring and drive. Use their combined
            // contact patch for sink, obstacle contact, track width and roll.
            let twin = wheel.is_some() && at(Slot::Twin(i)) == wheel;
            let tyre = wheel.map(|kind| {
                let mut tyre = Tyre::on(kind);
                if twin {
                    tyre.half *= 2.0;
                }
                tyre
            });
            let inner = if wheel == Some(ItemKind::RoadWheel) { INSET } else { TRACK };
            let out = inner + tyre.map_or(HUB, |t| t.half);
            WheelSpec { attach: Vec3::new(if i % 2 == 0 { -out } else { out }, 0.0, z), steers: axle == 0, swivel, paddle: wheel == Some(ItemKind::PaddleWheel), twin, tyre }
        };

        let mut spec = Self {
            mass: FRAME_KG,
            balance: Vec3::ZERO,
            body_half: Vec3::new(0.20, 0.11, FRAME + offset),
            body_offset: Vec3::Z * offset,
            wheels: (0..4 + 2 * links).map(hub).collect(),
            links,
            ride,
            spring: 1750.0,
            bump: 78.0,
            rebound: 125.0,
            sway_bar: 550.0,
            pull: drive.pull,
            power: drive.power,
            top: drive.top,
            top_reverse: drive.reverse,
            paddle_top: if at(Slot::Motor) == Some(ItemKind::StockMotor) { 9.0 } else { drive.top * 0.72 },
            // With the rally module amidships and two trailing axles, split
            // the drive evenly so the nose can pull out of a slide.
            front_share: match (links, at(Slot::Motor)) {
                (1, Some(ItemKind::RallyMotor)) => 0.5,
                _ => drive.front,
            },
            vectors: 8.0,
            winds: drive.winds,
            brakes: drive.brakes,
            lock: if (0..2).all(|i| at(Slot::Wheel(i)) == Some(ItemKind::RoadWheel)) { 0.82 } else { 0.62 },
            bolted: BOLTS.map(at),
            pylons: super::parts::PYLONS.map(|s| links > 0 && at(s) == Some(ItemKind::PulseJet)),
            wings: super::parts::WINGS.map(|s| at(s).is_some()),
            // Without its own there is still the bed on a frame behind it.
            bed_front: if bed { RACK_FRONT } else { FRAME * 2.0 },
            rails: if bed || links > 0 { RAIL_H } else { 0.0 },
        };
        let mut moment = FRAME_MOMENT;
        // Legs and wings along the flanks last: where they are clamped on goes by how the rest of it balances.
        let flanks = |slot, kind| matches!(kind, ItemKind::SpringLeg | ItemKind::GullWing) && slot != Slot::Tail;
        for legs in [false, true] {
            for &(slot, kind) in on.iter().filter(|&&(slot, kind)| !matches!(slot, Slot::Hat | Slot::Bed) && flanks(slot, kind) == legs) {
                let kg = kind.facts().kg;
                spec.mass += kg;
                moment += spec.place(slot, kind).0 * kg;
            }
            if !legs {
                // Weigh the rear assembly after the running gear and before the
                // deck, keeping the stock wheel loads stable across refits.
                moment.z += (spec.tail() - 0.152) * TAIL_KG;
                if let Some(deck) = at(Slot::Bed) {
                    let kg = deck.facts().kg;
                    spec.mass += kg;
                    moment += spec.place(Slot::Bed, deck).0 * kg;
                }
            }
            spec.balance = moment / spec.mass;
        }
        spec
    }
}
