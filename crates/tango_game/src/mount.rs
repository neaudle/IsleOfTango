// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The camera housing stays bolted to the rover. Only the lens can swivel.
use bevy::prelude::*;
use tango_core::rover::STEP;

/// Optical centre of the wide-angle lens on the right cheek.
pub fn lens(spec: &tango_core::rover::RoverSpec) -> Vec3 {
    spec.lens()
}

#[derive(Default)]
pub struct Mount {
    damping: Damping,
    mean_up: Option<Vec3>,
    pan: Vec2,
    zoom: f32,
    held: bool,
}

#[derive(Default, Clone, Copy)]
enum Damping {
    Rigid,
    #[default]
    Soft,
    Steady,
}

impl Mount {
    pub fn cycle(&mut self) -> &'static str {
        use Damping::*;
        self.damping = match self.damping {
            Rigid => Soft,
            Soft => Steady,
            Steady => Rigid,
        };
        match self.damping {
            Rigid => "MOUNT  ·  rigid",
            Soft => "MOUNT  ·  soft",
            Steady => "MOUNT  ·  steady",
        }
    }

    pub fn label(&self) -> &'static str {
        match self.damping {
            Damping::Rigid => "RIGID",
            Damping::Soft => "SOFT",
            Damping::Steady => "STEADY",
        }
    }

    pub fn look(&mut self, motion: Vec2, scroll: f32) {
        self.held = true;
        self.pan = (self.pan + motion * 0.004 * (-self.zoom).exp())
            .clamp(Vec2::new(-1.38, -1.2), Vec2::new(1.52, 0.95));
        self.zoom = (self.zoom + scroll * 0.12).clamp(0.0, 1.1);
    }

    pub fn release(&mut self) {
        self.held = false;
    }

    // Sample gravity in chassis space at suspension rate. A flat turn
    // doesn't change this vector, so steering never has to wait for a filter.
    pub fn step(&mut self, body: Quat) {
        let up = body.inverse() * Vec3::Y;
        let rate = match self.damping {
            Damping::Rigid => {
                self.mean_up = None;
                return;
            }
            Damping::Soft => 11.0,
            Damping::Steady => 4.0,
        };
        let prev = self.mean_up.unwrap_or(up);
        self.mean_up = Some(if prev.dot(up) < 0.7 {
            up // recovery or a jump to a different slope
        } else {
            prev.lerp(up, 1.0 - (-rate * STEP).exp()).normalize()
        });
    }

    pub fn view(&mut self, body: Quat, dt: f32) -> (Quat, f32) {
        if !self.held {
            let decay = (-10.0 * dt).exp();
            self.pan *= decay;
            self.zoom *= decay;
        }
        let mut aim = body;
        if let Some(mean) = self.mean_up {
            // Limit travel so a roll still reads as a roll.
            let level = Quat::from_rotation_arc(mean, body.inverse() * Vec3::Y);
            aim *= Quat::IDENTITY.rotate_towards(level, 0.18);
        }
        aim *= Quat::from_rotation_y(-self.pan.x) * Quat::from_rotation_x(-0.12 - self.pan.y);
        (aim, 1.35 * (-self.zoom).exp())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bump_is_softer_but_hills_and_steering_come_through() {
        let mut m = Mount::default();
        m.step(Quat::IDENTITY);
        let turn = Quat::from_rotation_y(1.4);
        let level = turn * Quat::from_rotation_x(-0.12);
        let hill = turn * Quat::from_rotation_x(0.15);
        m.step(hill);
        assert!(m.view(hill, STEP).0.angle_between(level) < 0.03);
        for _ in 0..(1.0 / STEP) as usize { m.step(hill); }
        assert!(m.view(hill, STEP).0.angle_between(hill * Quat::from_rotation_x(-0.12)) < 0.001);
    }

    #[test]
    fn glance_holds_then_returns_to_the_road() {
        let mut m = Mount::default();
        m.look(Vec2::new(390.0, 0.0), 6.0);
        let (aim, fov) = m.view(Quat::IDENTITY, 1.0);
        assert!((aim * Vec3::NEG_Z).x > 0.98 && fov < 0.7);
        m.release();
        let (aim, fov) = m.view(Quat::IDENTITY, 1.0);
        assert!((aim * Vec3::NEG_Z).z < -0.99 && fov > 1.34);
    }
}
