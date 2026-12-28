// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::{AMBER, DIM, GLOW, Play, RichText, V2, clock_text, egui, mono, traction, visibility_text};
use bevy::prelude::{Quat, Vec3};
use tango_core::rover::Drive;

#[derive(Default, Debug, PartialEq, Clone, Copy)]
pub enum Dash {
    #[default]
    Drive,
    Trail,
    Quiet,
}

impl Dash {
    pub fn cycle(&mut self) {
        *self = match self {
            Self::Drive => Self::Trail,
            Self::Trail => Self::Quiet,
            Self::Quiet => Self::Drive,
        };
    }

    pub(super) fn draw(self, ui: &mut egui::Ui, play: &Play) {
        let rover = &play.game.rover;
        let sky = play.game.sky;
        let soaked = sky.wet > 0.35 && rover.wheels.iter().any(|w| w.grounded && w.surface.wet().0 != 0.0);
        ui.horizontal(|ui| {
            let page = match self {
                Self::Drive => "DRIVE",
                Self::Trail => "TRAIL",
                Self::Quiet => "QUIET",
            };
            let page = play.pad.say(&format!("[O] {page}"), page);
            ui.label(RichText::new(page).font(mono(13.0)).color(DIM));
            if soaked {
                ui.label(RichText::new("WET").font(mono(13.0)).color(AMBER));
            }
            ui.label(RichText::new(traction::footing(rover)).font(mono(13.0)).color(GLOW));
        });
        if self == Self::Trail {
            trail(ui, rover.rot, rover.heading());
        }
        if let Some(word) = sky.word() {
            ui.label(RichText::new(format!("{word}  VIS {}", visibility_text(sky.visibility()))).font(mono(13.0)).color(DIM));
        }

        // The switch box carries the drive and the tyres. Only what needs
        // acting on is spelled out here, where the driver reads speed.
        let temp = rover.drive.temperature();
        if temp >= 65.0 {
            let status = if rover.drive.limited() {
                format!("BOOST OFF {temp:.0}°C  reset <{}°C", Drive::RESET)
            } else {
                format!("DRIVE HOT {temp:.0}°C  ease off")
            };
            ui.label(RichText::new(status).font(mono(13.0)).color(AMBER));
        }
        let tyres = rover.tyres;
        if !tyres.soft && tyres.pressure() < tyres.target() && (rover.flooded || rover.battery_wh <= 0.0) {
            ui.label(RichText::new(format!("PUMP OFF  {:.0} kPa", tyres.pressure())).font(mono(13.0)).color(AMBER));
        }
        if self == Self::Drive {
            ui.label(RichText::new(format!("{}    {:>4.0} W", clock_text(play), rover.power_w.max(0.0))).font(mono(13.0)).color(DIM));
        }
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

fn trail(ui: &mut egui::Ui, rot: Quat, heading: f32) {
    let (pitch, roll) = attitude(rot);
    let (deg, point) = compass(heading);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(format!("{deg:03}°")).font(mono(16.0)).color(GLOW));
            ui.label(RichText::new(point).font(mono(13.0)).color(GLOW));
        });
        ui.vertical(|ui| {
            for (axis, angle, negative, positive) in [("NOSE", pitch, "DN", "UP"), ("LEAN", roll, "L", "R")] {
                let degrees = angle.round() as i32;
                let side = match degrees.signum() {
                    -1 => negative,
                    1 => positive,
                    _ => "--",
                };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(axis).font(mono(13.0)).color(DIM));
                    let (r, _) = ui.allocate_exact_size(V2::new(66.0, 12.0), egui::Sense::hover());
                    let p = ui.painter();
                    let c = r.center();
                    p.hline(r.x_range(), c.y, (1.0, DIM));
                    for x in [-30., -15., 0., 15., 30.] {
                        let h = if x == 0. { 5. } else { 3. };
                        p.vline(c.x + x, c.y - h..=c.y + h, (1.0, DIM));
                    }
                    p.circle_filled(c + V2::new(angle.clamp(-30., 30.), 0.), 3.0, GLOW);
                    ui.label(RichText::new(format!("{:>2}° {side}", degrees.abs())).font(mono(13.0)).color(GLOW));
                });
            }
        });
    });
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
