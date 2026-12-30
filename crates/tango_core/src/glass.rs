// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Spray on the nose camera. Positions are fractions of the picture from
//! the bottom centre pivot, positive to the right and up.
use crate::{noise::rand01, rover::Wheel, world::Surface};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub snow: bool,
    /// A bead of rain: clear, and gone by itself once the shower is over.
    #[serde(default)]
    pub rain: bool,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Glass {
    pub spots: Vec<Spot>,
    buildup: f32,
    #[serde(default)]
    wetting: f32,
    serial: u32,
    stroke: Option<f32>,
}

impl Glass {
    pub fn wipe(&mut self) {
        self.stroke.get_or_insert(0.0);
    }

    /// Radians from the parked blade on the right. Ease into both stops.
    pub fn angle(&self) -> Option<f32> {
        self.stroke.map(|t| PI * 0.5 * (1.0 - (t * 2.0 * PI).cos()))
    }

    pub(crate) fn step(&mut self, wheels: &[Wheel], powered: bool, dt: f32, rain: f32, speed: f32) -> f32 {
        // Rain beads on the glass, faster the harder the rover drives into
        // it, and dries off again once the shower has passed.
        if rain > 0.02 {
            self.wetting += dt * rain * (1.1 + 0.3 * speed);
            if self.wetting >= 1.0 {
                self.wetting -= 1.0;
                if self.spots.len() < 34 {
                    let random = |i| rand01(i, 1, self.serial);
                    let x = random(1) * 1.5 - 0.75;
                    let y = 0.05 + random(2) * 0.9;
                    self.spots.push(Spot { x, y, radius: 0.008 + random(3) * 0.016, snow: false, rain: true });
                    self.serial = self.serial.wrapping_add(1);
                }
            }
        } else {
            self.spots.retain_mut(|s| {
                if s.rain {
                    s.radius -= dt * 0.0016;
                }
                s.radius > 0.004
            });
        }
        // The near front tyre throws more onto the right cheek: some of what
        // it rolls through at speed, and all it slides in.
        for (w, exposure) in wheels[..2].iter().zip([0.25, 0.75]) {
            if w.load <= 0.0 || !matches!(w.surface, Surface::Mud | Surface::Snow) {
                continue;
            }
            let spray = (w.slip.max(speed * 0.35) - 0.35).clamp(0.0, 6.0) * (w.load / 60.0).min(1.0);
            self.buildup += dt * exposure * spray * 0.85;
            if self.buildup >= 1.0 {
                self.buildup -= 1.0;
                if self.spots.iter().filter(|s| !s.rain).count() < 16 {
                    let random = |i| rand01(i, 0, self.serial);
                    let side = if exposure > 0.5 { 1.0 } else { -1.0 };
                    let x = side * (random(1) * 0.75 - 0.28);
                    let y = 0.07 + random(2) * 0.84;
                    let mut radius = 0.013 + random(3) * 0.042;
                    if x.abs() < 0.16 && (y - 0.5).abs() < 0.22 {
                        radius *= 0.45;
                    }
                    self.spots.push(Spot { x, y, radius, snow: w.surface == Surface::Snow, rain: false });
                    self.serial = self.serial.wrapping_add(1);
                }
            }
        }
        let Some(before) = self.angle().filter(|_| powered) else { return 0.0 };
        let t = self.stroke.as_mut().unwrap();
        *t += dt / 0.86;
        if *t >= 1.0 {
            self.stroke = None;
        }
        let after = self.angle().unwrap_or(0.0);
        self.spots.retain(|s| {
            let a = s.y.atan2(s.x);
            a < before.min(after) || a > before.max(after)
        });
        3.0
    }
}
