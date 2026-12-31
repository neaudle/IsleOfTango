// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The spring in a wind-up motor, as in a toy car. Wheels turning backwards
//! wind it, whatever it is that turns them: the pedal, a hill or somebody
//! pushing. The pedal lets it go again, as gently or as hard as it is pressed.
//! In between a catch holds it, for as long as anybody likes.
//!
//! It is only ever a push on the same four tyres (`drive`). A clutch slips when
//! they do, and keeps in the spring what they cannot use yet. It was bolted
//! straight to them at first: all of it went into spinning them, and the rover
//! got away slower than without. What it gives is what was put in, tread for
//! tread, so what is left once they bite takes it well past what a motor would.

use super::{Controls, Rover};

/// How hard it is to wind when it is slack and when it is tight, N at the
/// tread. The motor manages the last of it at not much more than a walk.
const TAKES: (f32, f32) = (140.0, 195.0);
/// And how hard it pushes, geared higher.
const GIVES: (f32, f32) = (110.0, 260.0);
/// Wheels running this much faster than the ground have the clutch slip
/// altogether, m/s.
const SLIPS: f32 = 1.5;
/// Slower than this the catch may be holding instead, m/s.
const CATCH: f32 = 0.25;

impl Rover {
    /// How tight the spring is, 0..1.
    pub fn tightness(&self) -> f32 {
        if self.spec.winds > 0.0 { self.wound / self.spec.winds } else { 0.0 }
    }

    /// Wind it as tight as it goes.
    pub fn wind(&mut self) {
        self.wound = self.spec.winds;
        self.stir();
    }

    /// The spring is being wound, or is running down.
    pub fn whirrs(&self) -> bool {
        self.spec.winds > 0.0 && if self.speed() < -CATCH { self.tightness() < 1.0 } else { self.wound > 0.0 && self.throttle > 0.05 }
    }

    /// What the spring pushes the rover forward with this step, N, shared
    /// between the wheels as the motor's pull is.
    pub(super) fn sprung(&self, input: &Controls) -> f32 {
        if self.spec.winds == 0.0 || input.handbrake {
            return 0.0;
        }
        let between = |(slack, tight): (f32, f32)| slack + (tight - slack) * self.tightness();
        let speed = self.speed();
        if speed < 0.0 && self.throttle <= 0.0 || speed < -CATCH {
            // Tight, it slips, and backing up is no work at all.
            if self.tightness() < 1.0 { between(TAKES) * (-speed / CATCH).min(1.0) } else { 0.0 }
        } else if self.wound > 0.0 {
            let digs = self.wheels.iter().fold(0.0, |most: f32, w| most.max(w.over));
            between(GIVES) * self.throttle.max(0.0) * (1.0 - digs / SLIPS).max(0.0)
        } else {
            0.0
        }
    }

    /// It has pushed that hard while the tread of its wheels went by at `pace`.
    pub(super) fn run_down(&mut self, push: f32, pace: f32, dt: f32) {
        self.wound = (self.wound - push * pace * dt).clamp(0.0, self.spec.winds);
    }
}
