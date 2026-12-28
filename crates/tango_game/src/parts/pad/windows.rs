// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Reads a controller through XInput, which is part of Windows.

use super::raw::{Btn, Raw};
use bevy::math::Vec2;

#[repr(C)]
#[derive(Default)]
struct State {
    packet: u32,
    buttons: u16,
    lt: u8,
    rt: u8,
    lx: i16,
    ly: i16,
    rx: i16,
    ry: i16,
}

#[cfg_attr(target_os = "windows", link(name = "xinput1_4", kind = "raw-dylib"))]
unsafe extern "system" {
    fn XInputGetState(user: u32, state: *mut State) -> u32;
}

/// How often to look for a controller that has just been plugged in, s.
/// Asking after one that is not there is slow, so not every frame.
const LOOK_AGAIN: f32 = 2.0;

#[derive(Default)]
pub struct Reader {
    user: Option<u32>,
    wait: f32,
}

fn state(user: u32) -> Option<State> {
    let mut state = State::default();
    let failed = unsafe { XInputGetState(user, &mut state) };
    (failed == 0).then_some(state)
}

impl Reader {
    pub fn read(&mut self, dt: f32) -> Option<Raw> {
        if self.user.is_none() {
            self.wait -= dt;
            if self.wait > 0.0 {
                return None;
            }
            self.wait = LOOK_AGAIN;
            self.user = (0..4).find(|&user| state(user).is_some());
        }
        let Some(s) = state(self.user?) else {
            self.user = None;
            return None;
        };
        let axis = |v: i16| (v as f32 / 32767.0).max(-1.0);
        let mut raw = Raw {
            // Up is positive here and negative everywhere else.
            left: Vec2::new(axis(s.lx), -axis(s.ly)),
            right: Vec2::new(axis(s.rx), -axis(s.ry)),
            lt: s.lt as f32 / 255.0,
            rt: s.rt as f32 / 255.0,
            ..Raw::default()
        };
        for (bit, button) in [
            (0x0001, Btn::Up),
            (0x0002, Btn::Down),
            (0x0004, Btn::Left),
            (0x0008, Btn::Right),
            (0x0010, Btn::Menu),
            (0x0020, Btn::View),
            (0x0040, Btn::L3),
            (0x0080, Btn::R3),
            (0x0100, Btn::Lb),
            (0x0200, Btn::Rb),
            (0x1000, Btn::A),
            (0x2000, Btn::B),
            (0x4000, Btn::X),
            (0x8000, Btn::Y),
        ] {
            raw.set(button, s.buttons & bit != 0);
        }
        Some(raw)
    }
}
