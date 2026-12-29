// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Holding a speed without holding the pedal down.

/// A forward speed governor. Only moves the pedal, leaving traction,
/// motor limits and the actual braking effort to the wheels.
pub struct Cruise {
    pub(super) target: f32,
    pedal: f32,
    crawl: bool,
    downshifting: bool,
    top_speed: f32,
    repeat: f32,
    direction: f32,
}

impl Cruise {
    pub fn available(rover: &tango_core::rover::Rover) -> bool {
        let threshold = if rover.drive.mode == tango_core::rover::DriveMode::Crawl { 0.32 } else { 0.45 };
        rover.speed() >= threshold && !rover.tipped() && !rover.flooded
    }

    pub(super) fn at_speed(rover: &tango_core::rover::Rover, target: f32) -> Self {
        let crawl = rover.drive.mode == tango_core::rover::DriveMode::Crawl;
        let top_speed = rover.spec.free_speed * rover.spec.wheel_radius / if crawl { 13.0 } else { 1.0 };
        let pedal = (target / top_speed).min(1.0);
        Self { target, pedal, crawl, downshifting: false, top_speed, repeat: 0.0, direction: 0.0 }
    }

    pub(super) fn follow_gear(&mut self, rover: &tango_core::rover::Rover) {
        // Follow the rover down into Crawl. Passing through it on the way
        // to Boost costs only the speed actually lost during the shift.
        // Once slowed, never accelerate back to a forgotten road setting.
        if self.downshifting {
            self.target = self.target.min(rover.speed().max(self.top_speed));
            self.downshifting = self.target > self.top_speed;
        }
        let crawl = rover.drive.mode == tango_core::rover::DriveMode::Crawl;
        if self.crawl != crawl {
            *self = Self::at_speed(rover, self.target);
            self.downshifting = crawl && self.target > self.top_speed;
        }
    }

    pub fn kmh(&self) -> f32 {
        self.target * 3.6
    }

    pub fn display(&self) -> String {
        let digits = usize::from(self.crawl);
        format!("{:.*}", digits, self.target * 3.6)
    }

    // Only repeat a deliberate adjustment. The accelerator may still
    // be down from before Shift, or a key may have been used in a menu.
    pub(super) fn stop_repeating(&mut self) {
        self.direction = 0.0;
    }

    pub(super) fn adjust(&mut self, pressed: f32, held: f32, dt: f32) {
        if pressed != 0.0 {
            self.direction = pressed;
            self.repeat = 0.4;
            self.turn(pressed);
        } else if held == 0.0 || held != self.direction {
            self.stop_repeating();
        } else {
            self.repeat -= dt;
            if self.repeat > 0.0 { return; }
            let count = 1.0 + (-self.repeat / 0.15).floor();
            self.repeat += count * 0.15;
            self.turn(held * count);
        }
    }

    pub(super) fn turn(&mut self, clicks: f32) {
        if clicks == 0.0 { return; }
        // Count clicks from the indicated speed, with finer control in low gear.
        let unit = if self.crawl { 0.1 } else { 1.0 };
        let current = self.target * 3.6 / unit;
        let limit = (self.top_speed * 3.6 / unit).round();
        let minimum = (if self.crawl { 1.2 } else { 2.0 }) / unit;
        // On a descent or downshift the setting may be outside this
        // gear's range. One click still moves just one division.
        let next = (current.round() + clicks).clamp(minimum.min(current), limit.max(current));
        if (next - current) * clicks > 0.0 {
            // Move the pedal with the setpoint, keeping the trim for slope and load.
            let target = next * unit / 3.6;
            self.pedal = (self.pedal + (target - self.target) / self.top_speed).clamp(-1.0, 1.0);
            self.target = target;
        }
    }

    pub(super) fn step(&mut self, speed: f32, dt: f32) -> f32 {
        // Negative pedal brakes a moving rover. Ease it out before the
        // low-speed cutout so the governor can't command a powered reverse.
        let brake = ((speed - 0.2) / 0.35).clamp(0.0, 1.0);
        let error = self.target - speed;
        let demand = self.pedal + 1.65 * error;
        // Stop accumulating trim against either limit. On a slippery
        // descent we want to ease off as soon as the tyres bite again.
        if (error > 0.0 && demand < 1.0) || (error < 0.0 && demand > -brake) {
            self.pedal = (self.pedal + error * dt * 2.6).clamp(-1.0, 1.0);
        }
        demand.clamp(-brake, 1.0)
    }
}
