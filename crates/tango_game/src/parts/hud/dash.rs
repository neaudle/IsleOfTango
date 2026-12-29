// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::{AMBER, DIM, GLOW, console::Board};
use bevy::prelude::{Quat, Vec3};
use bevy_egui::egui::{Align2, Color32};

#[derive(Default, Debug, PartialEq, Clone, Copy)]
pub enum Dash {
    #[default]
    Drive,
    Trail,
    Quiet,
    Remote,
    Power,
}

impl Dash {
    pub fn cycle(&mut self) {
        *self = match self {
            Self::Drive => Self::Trail,
            Self::Trail => Self::Quiet,
            Self::Quiet => Self::Remote,
            Self::Remote => Self::Power,
            Self::Power => Self::Drive,
        };
    }
}

// Read gravity in chassis coordinates, independent of camera damping and yaw.
// Positive means nose up or right wheel down.
fn attitude(rot: Quat) -> (f32, f32) {
    let down = rot.inverse() * Vec3::NEG_Y;
    (down.z.atan2(down.x.hypot(down.y)).to_degrees(), down.x.atan2(-down.y).to_degrees())
}

fn compass(heading: f32) -> (i32, &'static str) {
    let deg = (heading.to_degrees().round() as i32).rem_euclid(360);
    let point = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][((deg + 22) / 45 % 8) as usize];
    (deg, point)
}

/// How the rover lies: the horizon beyond its own back axle, the slope on a
/// ladder of ten degrees, and the compass running along the top.
pub(super) fn trail(b: &Board, rot: Quat, heading: f32) {
    let (pitch, roll) = attitude(rot);
    let c = (300.0, 80.0);
    // Nose up shows more sky. Right wheel down lifts the ground on that side.
    let (sin, cos) = (-roll.to_radians()).sin_cos();
    let drop = pitch.clamp(-40.0, 40.0) * 0.75;
    let turn = |x: f32, y: f32| (c.0 + x * cos - (y + drop) * sin, c.1 + x * sin + (y + drop) * cos);
    b.fill(&[turn(-90.0, 0.0), turn(90.0, 0.0), turn(90.0, 130.0), turn(-90.0, 130.0)], Color32::from_rgb(30, 54, 24));
    b.line(turn(-90.0, 0.0), turn(90.0, 0.0), 1.8, GLOW);
    for step in [-30.0, -20.0, -10.0, 10.0, 20.0, 30.0_f32] {
        let half = if step.abs() == 20.0 { 11.0 } else { 7.0 };
        b.line(turn(-half, -step * 0.75), turn(half, -step * 0.75), 1.0, DIM);
    }
    // The rover from behind, which is how the driver sees it.
    let ink = if roll.abs() > 25.0 || pitch.abs() > 30.0 { AMBER } else { GLOW };
    b.path(&[(c.0 - 11.0, c.1), (c.0 - 11.0, c.1 - 8.0), (c.0 + 11.0, c.1 - 8.0), (c.0 + 11.0, c.1), (c.0 - 12.0, c.1)], 2.0, ink);
    for x in [-15.0, 15.0] {
        b.line((c.0 + x, c.1 - 5.0), (c.0 + x, c.1 + 6.0), 4.5, ink);
    }
    let (deg, point) = compass(heading);
    b.p.rect_filled(b.rect(262.0, 42.0, 338.0, 57.0), 0.0, Color32::from_rgb(9, 19, 11));
    for mark in (0..360).step_by(15) {
        let off = (mark - deg + 540).rem_euclid(360) - 180;
        let x = c.0 + off as f32 * 0.6;
        if (19..60).contains(&off.abs()) {
            match mark % 90 {
                0 => b.word((x, 49.5), Align2::CENTER_CENTER, ["N", "E", "S", "W"][mark as usize / 90], 9.5, GLOW),
                _ => b.line((x, 47.0), (x, 52.0), 1.0, DIM),
            }
        }
    }
    b.word((c.0, 49.5), Align2::CENTER_CENTER, point, 12.0, GLOW);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slope_and_lean_follow_the_chassis_through_a_turn() {
        let rot = Quat::from_rotation_y(2.4) * Quat::from_rotation_x(0.2) * Quat::from_rotation_z(-0.3);
        let (pitch, roll) = attitude(rot);
        assert!((pitch - 0.2_f32.to_degrees()).abs() < 0.001);
        assert!((roll - 0.3_f32.to_degrees()).abs() < 0.001);
        assert_eq!(compass(-0.001), (0, "N"));
        assert_eq!(compass(-std::f32::consts::FRAC_PI_2), (270, "W"));
    }
}
