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

/// How quickly the lens takes up a new slope, per second. A bump is over before it has.
const DAMPING: f32 = 11.0;

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Mount {
    mean_up: Option<Vec3>,
    /// Where the lens points, and how far it lags the housing: 0 on the
    /// wheels, 1 while the rover is going over.
    aim: Option<Quat>,
    lag: f32,
    pan: Vec2,
    zoom: f32,
    held: bool,
}

impl Mount {
    pub fn look(&mut self, motion: Vec2, scroll: f32) {
        self.held = true;
        self.pan = (self.pan + motion * 0.004 * (-self.zoom).exp())
            .clamp(Vec2::new(-1.38, -1.2), Vec2::new(1.52, 0.95));
        self.zoom = (self.zoom + scroll * 0.12).clamp(0.0, 1.1);
    }

    pub fn tilt_down(&self) -> f32 {
        self.pan.y
    }

    pub fn release(&mut self) {
        self.held = false;
    }

    // Sample gravity in chassis space at suspension rate. A flat turn
    // doesn't change this vector, so steering never has to wait for a filter.
    pub fn step(&mut self, body: Quat) {
        let up = body.inverse() * Vec3::Y;
        let prev = self.mean_up.unwrap_or(up);
        self.mean_up = Some(prev.lerp(up, 1.0 - (-DAMPING * STEP).exp()).normalize_or(up));
        let over = ((0.6 - (body * Vec3::Y).y) / 0.3).clamp(0.0, 1.0);
        let rate = if over > self.lag { 10.0 } else { 1.0 };
        self.lag += (over - self.lag) * (1.0 - (-rate * STEP).exp());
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
        // Knocks on the way down are smoothed over: the roll is still a roll.
        // Upright, nothing here comes between the wheel and the view.
        let rate = 4.0 / self.lag.max(1e-3);
        if let Some(was) = self.aim.filter(|_| self.lag > 0.02) {
            aim = was.slerp(aim, 1.0 - (-rate * dt).exp());
        }
        self.aim = Some(aim);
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
    fn a_tumble_turns_the_view_without_jerks() {
        let mut m = Mount::default();
        let (mut last, mut spin) = (None::<Quat>, Vec::new());
        for n in 0..600 {
            // Checked by a knock every quarter of a second.
            let t = n as f32 * STEP;
            let body = Quat::from_rotation_z(5.0 * t + 0.35 * (t * 25.0).sin());
            m.step(body);
            if n % 4 == 0 {
                let aim = m.view(body, 4.0 * STEP).0;
                spin.extend(last.map(|l| l.angle_between(aim) / (4.0 * STEP)));
                last = Some(aim);
            }
        }
        let late = &spin[60..];
        let (most, least) = late.iter().fold((0.0f32, f32::MAX), |(a, b), v| (a.max(*v), b.min(*v)));
        // The housing itself goes from -3.7 to 13.7 rad/s.
        assert!(most < 9.0 && most - least < 6.0, "{least} to {most} rad/s");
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
