// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the driver has the rover set up: things a spanner can change at
//! a charging post, five holes each. Nothing here says what a setting is
//! good for. It only moves numbers in the [`RoverSpec`] the physics already
//! runs on, so a tall rover fords deeper and leans further because it is
//! taller, and a short-geared one climbs and tops out early because of its
//! gears.

use crate::frame::Frame;
use crate::rover::RoverSpec;
use serde::{Deserialize, Serialize};

/// The holes either side of stock on every dial.
pub const REACH: i8 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Dial {
    /// Strut length: belly clearance against a higher centre of mass.
    Ride,
    /// Spring rate, with the damper to match.
    Springs,
    /// How far apart the axles are.
    Wheelbase,
    /// Hub reduction: pull against speed.
    Gearing,
    Width,
    Diameter,
    Range,
}

impl Dial {
    pub const ALL: [Dial; 7] = [Dial::Ride, Dial::Springs, Dial::Wheelbase, Dial::Width, Dial::Diameter, Dial::Gearing, Dial::Range];

    pub fn name(self) -> &'static str {
        match self {
            Dial::Ride => "RIDE HEIGHT",
            Dial::Springs => "SPRINGS",
            Dial::Wheelbase => "WHEELBASE",
            Dial::Gearing => "FINAL DRIVE",
            Dial::Range => "GEAR RANGE",
            Dial::Width => "TYRE WIDTH",
            Dial::Diameter => "DIAMETER",
        }
    }

    /// What the two ends of the dial are called.
    pub fn ends(self) -> (&'static str, &'static str) {
        match self {
            Dial::Ride => ("LOW", "TALL"),
            Dial::Springs => ("SOFT", "FIRM"),
            Dial::Wheelbase => ("SHORT", "LONG"),
            Dial::Gearing => ("PULL", "SPEED"),
            Dial::Range => ("CLOSE", "WIDE"),
            Dial::Width => ("NARROW", "WIDE"),
            Dial::Diameter => ("SMALL", "LARGE"),
        }
    }
}

/// Which hole each dial is in: 0 is how the cooler left the depot.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Setup {
    pub ride: i8,
    pub springs: i8,
    pub wheelbase: i8,
    pub gearing: i8,
    #[serde(default)]
    pub range: i8,
    #[serde(default)]
    pub width: i8,
    #[serde(default)]
    pub diameter: i8,
    /// How the frame is cut. No spanner changes that (`game/weld.rs`).
    #[serde(default)]
    pub frame: Frame,
}

impl Setup {
    pub fn get(self, dial: Dial) -> i8 {
        match dial {
            Dial::Ride => self.ride,
            Dial::Springs => self.springs,
            Dial::Wheelbase => self.wheelbase,
            Dial::Gearing => self.gearing,
            Dial::Range => self.range,
            Dial::Width => self.width,
            Dial::Diameter => self.diameter,
        }
    }

    /// Move a dial by some holes. Says whether it moved: each stops at its ends.
    pub fn turn(&mut self, dial: Dial, by: i8) -> bool {
        let slot = match dial {
            Dial::Ride => &mut self.ride,
            Dial::Springs => &mut self.springs,
            Dial::Wheelbase => &mut self.wheelbase,
            Dial::Gearing => &mut self.gearing,
            Dial::Range => &mut self.range,
            Dial::Width => &mut self.width,
            Dial::Diameter => &mut self.diameter,
        };
        let to = slot.saturating_add(by).clamp(-REACH, REACH);
        let moved = to != *slot;
        *slot = to;
        moved
    }

    /// Kept inside the holes there are, for a save somebody has edited.
    pub fn fitted(self) -> Setup {
        let c = |v: i8| v.clamp(-REACH, REACH);
        Setup { ride: c(self.ride), springs: c(self.springs), wheelbase: c(self.wheelbase), gearing: c(self.gearing), range: c(self.range), width: c(self.width), diameter: c(self.diameter), frame: self.frame.sound() }
    }

    /// The cooler with its frame cut this way and these settings on it.
    pub fn spec(self) -> RoverSpec {
        let mut s = RoverSpec::framed(self.frame);
        // Three centimetres of strut a hole, and the travel that goes with it.
        s.strut += 0.03 * self.ride as f32;
        s.travel += 0.01 * self.ride as f32;
        // Each hole is a spring about a third stiffer, damped to match.
        let rate = 1.32f32.powi(self.springs as i32);
        s.spring *= rate;
        s.damper *= rate.sqrt();
        // The axles slide two and a half centimetres each along the frame rails.
        for w in &mut s.wheels {
            w.attach.z += w.attach.z.signum() * 0.025 * self.wheelbase as f32;
        }
        // Road casings share the same rim diameter as the flotation sets.
        let scale = match self.width {
            -2 => 0.72,
            -1 => 0.85,
            1 => 1.45,
            2 => 1.95,
            _ => 1.0,
        };
        // Each set adds 25 mm across the tread circle.
        s.wheel_radius += 0.0125 * self.diameter as f32;
        // On a short frame the axles stop before their tyres meet.
        for w in &mut s.wheels {
            w.attach.z = w.attach.z.signum() * w.attach.z.abs().max(s.wheel_radius + 0.01);
        }
        s.fit_tyres(scale);
        // A hub reduction trades one for the other and makes nothing.
        let ratio = 1.18f32.powi(-self.gearing as i32);
        s.stall_torque *= ratio;
        s.free_speed /= ratio;
        s.ratios = crate::gearing::ratios(self.range);
        s
    }

    /// One dial in words: "stock", "tall", "very tall".
    pub fn word(self, dial: Dial) -> String {
        let v = self.get(dial);
        let (low, high) = dial.ends();
        let end = if v < 0 { low } else { high }.to_lowercase();
        let end = match (dial, v < 0) {
            (Dial::Gearing, true) => "geared for pull".to_string(),
            (Dial::Gearing, false) => "geared for speed".to_string(),
            _ => end,
        };
        match v.abs() {
            0 => "stock".into(),
            1 => end,
            _ if dial == Dial::Gearing => format!("{end}, all the way"),
            _ => format!("very {end}"),
        }
    }

    /// Everything that is not stock, as a neighbour would put it.
    pub fn line(self) -> String {
        let dials = Dial::ALL
            .into_iter()
            .filter(|&d| self.get(d) != 0)
            .map(|d| match d {
                Dial::Ride => format!("riding {}", self.word(d)),
                Dial::Springs => format!("{} springs", self.word(d)),
                Dial::Wheelbase => format!("{} wheelbase", self.word(d)),
                Dial::Gearing => self.word(d),
                Dial::Range => format!("{} ratios", self.word(d)),
                Dial::Width => format!("{} tyres", self.word(d)),
                Dial::Diameter => format!("{} wheels", self.word(d)),
            });
        let parts: Vec<String> = self.frame.line().into_iter().chain(dials).collect();
        if parts.is_empty() { "as it left the depot".into() } else { parts.join(", ") }
    }
}

/// Work a spec towards another as a spanner would: struts and axles creep,
/// a spring or a gear is swapped in one go. Says whether anything is still
/// on the move.
pub fn ease(spec: &mut RoverSpec, to: &RoverSpec, dt: f32) -> bool {
    let creep = |v: &mut f32, to: f32, rate: f32| {
        let d = to - *v;
        *v += d.clamp(-rate * dt, rate * dt);
        (to - *v).abs() > 1e-6
    };
    let mut moving = creep(&mut spec.strut, to.strut, 0.02);
    moving |= creep(&mut spec.travel, to.travel, 0.01);
    for (w, t) in spec.wheels.iter_mut().take(2).zip(&to.wheels) {
        moving |= creep(&mut w.attach.z, t.attach.z, 0.02);
    }
    moving |= creep(&mut spec.wheel_radius, to.wheel_radius, 0.04);
    spec.fit_tyres(to.tyre_scale);
    spec.spring = to.spring;
    spec.damper = to.damper;
    spec.stall_torque = to.stall_torque;
    spec.free_speed = to.free_speed;
    spec.ratios = to.ratios;
    moving
}
