// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A controller, read with what each system already has: `linux`, `windows`
//! and `macos`. What its buttons do is `input`'s business. This only says
//! where they are now and which of them have just gone down.

mod raw;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod device;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod device;
#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod device;
// The readers for other systems are never run here, but the tests build
// them, so a mistake in one shows on whatever machine it was made.
#[cfg(all(test, not(target_os = "windows")))]
#[path = "windows.rs"]
#[allow(dead_code)]
mod windows_reader;
#[cfg(all(test, not(target_os = "macos")))]
#[path = "macos.rs"]
#[allow(dead_code)]
mod macos_reader;

pub use raw::{Btn, Family, Raw};

use crate::harness;
use bevy::prelude::*;
use raw::{pulled, shaped};

#[derive(Resource, Default)]
pub struct Pad {
    now: Raw,
    was: Raw,
}

impl Pad {
    /// Steering, -1 left to 1 right.
    pub fn steer(&self) -> f32 {
        shaped(Vec2::new(self.now.left.x, 0.0), 1.4).x
    }
    /// How far down a button is, which for a trigger can be part of the way.
    pub fn pull(&self, button: Btn) -> f32 {
        match button {
            Btn::Lt => pulled(self.now.lt),
            Btn::Rt => pulled(self.now.rt),
            _ => f32::from(self.now.down(button)),
        }
    }
    pub fn family(&self) -> Family {
        self.now.family
    }
    /// The left stick as a way to go, right and down.
    pub fn walk(&self) -> Vec2 {
        shaped(self.now.left, 1.3)
    }
    /// The right stick as a way to look.
    pub fn look(&self) -> Vec2 {
        shaped(self.now.right, 1.7)
    }
    pub fn down(&self, button: Btn) -> bool {
        self.now.down(button)
    }
    pub fn tapped(&self, button: Btn) -> bool {
        self.now.down(button) && !self.was.down(button)
    }
    /// The next frame of it. Unplugged, or with the window behind another
    /// one, everything is let go.
    pub fn turn(&mut self, now: Option<Raw>) {
        let mut now = now.unwrap_or_default();
        // No reader says so itself: half way down, a trigger is a button.
        now.set(Btn::Lt, now.lt > 0.5);
        now.set(Btn::Rt, now.rt > 0.5);
        self.was = std::mem::replace(&mut self.now, now);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Pad>().add_systems(Update, poll.in_set(crate::Stage::Input).before(crate::input::hands));
}

/// Ask the system what the controller is doing. macOS only answers on the
/// main thread.
fn poll(_: bevy::ecs::system::NonSendMarker, target: Res<harness::Target>, time: Res<Time>, window: Query<&Window>, mut reader: Local<device::Reader>, mut pad: ResMut<Pad>) {
    if !target.windowless {
        let now = reader.read(time.delta_secs());
        pad.turn(now.filter(|_| window.iter().any(|w| w.focused)));
    }
}
