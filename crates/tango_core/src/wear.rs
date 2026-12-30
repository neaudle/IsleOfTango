// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the rover's own body says about where it has been: road dirt that
//! builds up under way and comes off in rain or a ford, and scrapes where it
//! hit something hard. It is the same machine in every view and in the save.

use crate::rover::{Rover, RoverSpec};
use crate::world::Surface;
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// A scrape in the paint, where the body met something hard.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Scuff {
    /// Where on the body, in its own frame (metres from the centre of mass).
    pub at: [f32; 3],
    /// How hard the knock was.
    pub kmh: f32,
    /// Island time, seconds, and where on the island.
    pub t: f64,
    pub place: [f32; 2],
}

/// The most scrapes the paint keeps; after that the faintest goes.
const ROOM: usize = 36;
/// Knocks softer than this (m/s) leave no mark.
pub const MARKING: f32 = 2.5;

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Wear {
    /// Road dirt on the tub and wheels, 0 clean .. 1 caked.
    pub mud: f32,
    pub scuffs: Vec<Scuff>,
}


/// How much of itself a surface leaves on whatever drives over it.
fn dirt(surface: Surface, wet: f32) -> f32 {
    match surface {
        Surface::Mud => 1.0,
        Surface::Dirt => 0.22 + 0.6 * wet,
        Surface::Grass => 0.03 + 0.2 * wet,
        Surface::Sand => 0.1,
        Surface::Gravel => 0.05 + 0.08 * wet,
        Surface::Asphalt | Surface::Rock | Surface::Deck | Surface::Snow | Surface::Water => 0.0,
    }
}

impl Wear {
    /// The rover as it is handed over: scuffed but serviceable. These marks
    /// are from before the driver's time (`t` below zero says so).
    pub fn worn(spec: &RoverSpec) -> Self {
        let h = spec.body_half;
        let o = spec.body_offset;
        let old = |x: f32, y: f32, z: f32, kmh: f32| Scuff { at: (o + Vec3::new(x, y, z)).to_array(), kmh, t: -1.0, place: [0.0; 2] };
        Self {
            mud: 0.0,
            scuffs: vec![
                old(h.x, -h.y * 0.35, h.z * 0.55, 14.0),
                old(-h.x * 0.7, -h.y * 0.5, h.z, 11.0),
                old(-h.x, h.y * 0.1, -h.z * 0.3, 10.0),
            ],
        }
    }

    /// Dirt comes up off the wheels and goes again in the wet.
    pub fn step(&mut self, rover: &Rover, rain: f32, wet: f32, dt: f32) {
        let r = rover.spec.wheel_radius;
        let mut gain = 0.0;
        let mut rinse = rain * 0.004;
        for w in &rover.wheels {
            if !w.grounded {
                continue;
            }
            if w.surface == Surface::Water {
                // Rolling through standing water takes it off fast.
                rinse += 0.05 + 0.03 * (w.spin * r).abs().min(4.0);
                continue;
            }
            let d = dirt(w.surface, wet);
            // Thrown up by every metre rolled, and far more by a spinning tyre.
            gain += d * ((w.spin * r).abs() * 0.0028 + w.slip.clamp(0.0, 6.0) * 0.006);
        }
        self.mud = (self.mud + gain * (1.0 - self.mud) * dt - rinse * dt).clamp(0.0, 1.0);
    }

    /// The body met something at `at` (in its own frame) at `speed` m/s.
    /// True if it left a new mark or deepened an old one.
    pub fn knock(&mut self, spec: &RoverSpec, at: Vec3, speed: f32, t: f64, place: Vec2) -> bool {
        if speed < MARKING {
            return false;
        }
        // Onto the skin of the tub: the mark is where the paint is.
        let h = spec.body_half;
        let q = (at - spec.body_offset).clamp(-h, h);
        let room = h - q.abs();
        let q = if room.x <= room.y && room.x <= room.z {
            Vec3::new(h.x * q.x.signum(), q.y, q.z)
        } else if room.z <= room.y {
            Vec3::new(q.x, q.y, h.z * q.z.signum())
        } else {
            Vec3::new(q.x, h.y * q.y.signum(), q.z)
        };
        let at = q + spec.body_offset;
        let kmh = speed * 3.6;
        if let Some(old) = self.scuffs.iter_mut().find(|s| Vec3::from(s.at).distance(at) < 0.06) {
            if kmh <= old.kmh {
                return false;
            }
            old.kmh = kmh;
            old.t = t;
            old.place = place.to_array();
            return true;
        }
        if self.scuffs.len() >= ROOM {
            let faintest = (0..self.scuffs.len()).min_by(|&a, &b| self.scuffs[a].kmh.total_cmp(&self.scuffs[b].kmh)).unwrap();
            if self.scuffs[faintest].kmh >= kmh {
                return false;
            }
            self.scuffs.remove(faintest);
        }
        self.scuffs.push(Scuff { at: at.to_array(), kmh, t, place: place.to_array() });
        true
    }

    /// Which part of the body a mark is on, as somebody looking would say.
    pub fn side(spec: &RoverSpec, s: &Scuff) -> &'static str {
        let h = spec.body_half;
        let q = Vec3::from(s.at) - spec.body_offset;
        let corner = (h.x - q.x.abs() < 0.06) as u8 + (h.z - q.z.abs() < 0.06) as u8;
        if h.y - q.y < 0.03 {
            if corner > 0 { "a corner of the lid" } else { "the lid" }
        } else if corner == 2 {
            match (q.x > 0.0, q.z > 0.0) {
                (false, false) => "the front left corner",
                (true, false) => "the front right corner",
                (false, true) => "the back left corner",
                (true, true) => "the back right corner",
            }
        } else if h.z - q.z.abs() < 0.03 {
            if q.z < 0.0 { "the nose" } else { "the back" }
        } else if q.y + h.y < 0.03 {
            "the belly"
        } else if q.x < 0.0 {
            "the left side"
        } else {
            "the right side"
        }
    }

    /// How the dirt would be described, if there is enough to mention.
    pub fn grime(&self) -> Option<&'static str> {
        match self.mud {
            m if m > 0.75 => Some("Caked in mud to the lid."),
            m if m > 0.45 => Some("Mud up both sides."),
            m if m > 0.18 => Some("Road dirt round the wheels."),
            _ => None,
        }
    }
}
