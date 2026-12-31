// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Resolve the mounts before building the chassis. A tail fitting rides at
//! the end of the finished bed, even if found before the extra frame.

use super::{RoverSpec, WheelSpec};
use super::parts::{BOLTS, LINK, Slot};
use crate::cargo::{ItemKind, RACK_FRONT, RAIL_H};
use glam::Vec3;

struct Drive {
    pull: f32,
    power: f32,
    top: f32,
    reverse: f32,
    front: f32,
    brakes: f32,
    winds: f32,
    /// Centre relative to the end of the bed.
    mount: Vec3,
}

impl Drive {
    fn motor(kind: ItemKind) -> Self {
        match kind {
            ItemKind::StockMotor => Self {
                pull: 215.0, power: 760.0, top: 12.5, reverse: 5.0, front: 0.45,
                brakes: 260.0, winds: 0.0, mount: Vec3::new(0.0, -0.06, -0.10),
            },
            ItemKind::RallyMotor => Self {
                pull: 344.0, power: 1900.0, top: 18.5, reverse: 7.0, front: 0.38,
                brakes: 312.0, winds: 0.0, mount: Vec3::new(0.0, -0.079, 0.044),
            },
            ItemKind::Clockwork => Self {
                pull: 215.0, power: 722.0, top: 12.0, reverse: 5.0, front: 0.32,
                brakes: 260.0, winds: 2000.0, mount: Vec3::new(0.0, 0.002, 0.032),
            },
            _ => unreachable!("not a motor"),
        }
    }
}

struct Tyres {
    radius: f32,
    half: f32,
    grip: f32,
    loose: f32,
}

impl Tyres {
    fn set(kind: ItemKind) -> Self {
        match kind {
            ItemKind::RoadTyres => Self { radius: 0.14, half: 0.065, grip: 1.0, loose: 1.0 },
            ItemKind::BushTyres => Self { radius: 0.165, half: 0.079, grip: 0.9, loose: 1.45 },
            _ => unreachable!("not a tyre set"),
        }
    }
}

impl RoverSpec {
    /// Position in the rover's local frame, shared by the model and the scales.
    pub fn motor_centre(&self, kind: ItemKind) -> Vec3 {
        Vec3::Z * self.tail() + Drive::motor(kind).mount
    }

    pub fn runabout() -> Self {
        Self::fitted([])
    }

    pub fn fitted(parts: impl IntoIterator<Item = (Slot, ItemKind)>) -> Self {
        let mut motor = ItemKind::StockMotor;
        let mut tyres = ItemKind::RoadTyres;
        let mut frame = None;
        let mut bolted = [None; 3];
        for (slot, kind) in parts {
            if !kind.slots().contains(&slot) {
                continue;
            }
            match slot {
                Slot::Motor => motor = kind,
                Slot::Tyres => tyres = kind,
                Slot::Frame => frame = Some(kind),
                Slot::Hat => {}
                _ => bolted[BOLTS.iter().position(|&s| s == slot).unwrap()] = Some(kind),
            }
        }

        let drive = Drive::motor(motor);
        let tread = Tyres::set(tyres);
        let links = u8::from(frame.is_some());
        let offset = LINK * links as f32 * 0.5;
        let mut wheels = Vec::with_capacity(4 + 2 * links as usize);
        for axle in 0..2 + links {
            let z = if axle == 0 { -0.24 } else { 0.24 + LINK * (axle - 1) as f32 };
            let track = 0.215 + tread.half;
            for x in [-track, track] {
                wheels.push(WheelSpec { attach: Vec3::new(x, 0.0, z), steers: axle == 0 });
            }
        }

        // Front rails, bed, suspension and Chompy. The tyre set straddles
        // the origin. A linked section brings its own pair in its quoted weight.
        let mut spec = Self {
            mass: 20.6 + tyres.facts().kg,
            balance: Vec3::ZERO,
            body_half: Vec3::new(0.20, 0.11, 0.36 + offset),
            body_offset: Vec3::Z * offset,
            wheels,
            links,
            wheel_radius: tread.radius,
            tyre_half: tread.half,
            strut: 0.1,
            travel: 0.1,
            spring: 1750.0,
            bump: 78.0,
            rebound: 125.0,
            sway_bar: 550.0,
            pull: drive.pull,
            power: drive.power,
            top: drive.top,
            top_reverse: drive.reverse,
            front_share: drive.front,
            vectors: 8.0,
            winds: drive.winds,
            brakes: drive.brakes,
            grip: tread.grip,
            loose: tread.loose,
            lock: 0.62,
            bolted,
            bed_front: RACK_FRONT,
            rails: RAIL_H,
        };
        // First moment of the front section in kg m, then the fitted parts.
        let mut moment = Vec3::new(0.0, -0.976, -0.364) - Vec3::Y * 0.06 * tyres.facts().kg;
        let mounts = [(Slot::Motor, Some(motor)), (Slot::Frame, frame)];
        let fixed = mounts.into_iter().filter_map(|(slot, kind)| Some((slot, kind?)));
        for (slot, kind) in fixed.chain(spec.bolts()) {
            let kg = kind.facts().kg;
            spec.mass += kg;
            moment += spec.place(slot, kind).0 * kg;
        }
        spec.balance = moment / spec.mass;
        spec
    }
}
