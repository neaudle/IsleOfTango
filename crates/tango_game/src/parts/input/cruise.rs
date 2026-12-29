// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Holding a speed without holding the pedal down.

/// A forward speed governor. Only moves the pedal, leaving traction,
/// motor limits and the actual braking effort to the wheels.
pub struct Cruise {
    /// None holds the forward pedal at its original position.
    pub(super) target: Option<f32>,
    pedal: f32,
    pub(super) crawl: bool,
    repeat: f32,
    direction: f32,
}

impl Cruise {
    pub fn available(rover: &tango_core::rover::Rover) -> bool {
        let threshold = if rover.drive.mode == tango_core::rover::DriveMode::Crawl { 0.32 } else { 0.45 };
        rover.speed() >= threshold && !rover.tipped() && !rover.flooded
    }

    pub(super) fn at_throttle(pedal: f32) -> Self {
        Self { target: None, pedal: pedal.clamp(0.0, 1.0), crawl: false, repeat: 0.0, direction: 0.0 }
    }

    pub fn kmh(&self) -> Option<f32> {
        self.target.map(|speed| speed * 3.6)
    }

    pub fn display(&self) -> String {
        let digits = usize::from(self.crawl);
        match self.kmh() {
            Some(speed) => format!("{speed:.digits$}"),
            None => format!("{:.0}%", self.pedal * 100.0),
        }
    }

    // Start with neutral trim. The pedal the driver held to accelerate
    // can be far more than it takes to maintain this speed.
    pub(super) fn capture(&mut self, speed: f32, resume: Option<f32>) {
        self.target = Some(resume.unwrap_or(speed).max(speed));
        self.pedal = 0.0;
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
        let Some(speed) = self.kmh() else { return };
        let current = speed / unit;
        let minimum = (if self.crawl { 1.2 } else { 2.0 }) / unit;
        let next = (current.round() + clicks).max(minimum.min(current));
        self.target = Some(next * unit / 3.6);
    }

    pub(super) fn step(&mut self, speed: f32, dt: f32) -> f32 {
        // Negative pedal brakes a moving rover. Ease it out at low
        // speed so the governor can't command a powered reverse.
        let brake = ((speed - 0.2) / 0.35).clamp(0.0, 1.0);
        let Some(target) = self.target else { return self.pedal };
        let error = target - speed;
        let demand = self.pedal + 1.65 * error;
        // Stop accumulating trim against either limit. On a slippery
        // descent we want to ease off as soon as the tyres bite again.
        if (error > 0.0 && demand < 1.0) || (error < 0.0 && demand > -brake) {
            self.pedal = (self.pedal + error * dt * 2.6).clamp(-1.0, 1.0);
        }
        demand.clamp(-brake, 1.0)
    }
}
