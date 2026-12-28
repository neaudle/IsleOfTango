// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Reads a controller through Apple's GameController framework, which
//! knows Xbox, PlayStation and most Bluetooth pads by the same names.
//!
//! The framework is Objective-C. A message to nothing answers nothing, so a
//! pad without some button simply never presses it. Everything here has to
//! run on the main thread (`super::poll` sees to that).

use super::raw::{Btn, Family, Raw};
use bevy::math::Vec2;
use std::ffi::{CStr, c_char, c_void};

type Id = *mut c_void;

#[cfg_attr(target_os = "macos", link(name = "GameController", kind = "framework"))]
unsafe extern "C" {}

#[cfg_attr(target_os = "macos", link(name = "objc"))]
unsafe extern "C" {
    fn objc_getClass(name: *const c_char) -> Id;
    fn sel_registerName(name: *const c_char) -> Id;
    fn objc_msgSend();
}

/// `[to name]`, answering an object, a count or a C string.
fn get(to: Id, name: &CStr) -> Id {
    if to.is_null() {
        return to;
    }
    unsafe {
        let send: extern "C" fn(Id, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
        send(to, sel_registerName(name.as_ptr()))
    }
}

/// How far a stick, a trigger or a button is pushed.
fn value(input: Id) -> f32 {
    if input.is_null() {
        return 0.0;
    }
    unsafe {
        let send: extern "C" fn(Id, Id) -> f32 = std::mem::transmute(objc_msgSend as *const ());
        send(input, sel_registerName(c"value".as_ptr()))
    }
}

/// The first controller with two sticks.
fn first() -> Option<(Id, Id)> {
    let list = get(unsafe { objc_getClass(c"GCController".as_ptr()) }, c"controllers");
    (0..get(list, c"count") as usize).find_map(|k| {
        let controller = unsafe {
            let send: extern "C" fn(Id, Id, usize) -> Id = std::mem::transmute(objc_msgSend as *const ());
            send(list, sel_registerName(c"objectAtIndex:".as_ptr()), k)
        };
        let pad = get(controller, c"extendedGamepad");
        (!pad.is_null()).then_some((controller, pad))
    })
}

#[derive(Default)]
pub struct Reader;

impl Reader {
    pub fn read(&mut self, _dt: f32) -> Option<Raw> {
        let (controller, pad) = first()?;
        let stick = |name: &CStr| {
            let s = get(pad, name);
            // Up is positive here and negative everywhere else.
            Vec2::new(value(get(s, c"xAxis")), -value(get(s, c"yAxis")))
        };
        let word = get(get(controller, c"productCategory"), c"UTF8String") as *const c_char;
        let sony = !word.is_null() && unsafe { CStr::from_ptr(word) }.to_string_lossy().starts_with("Dual");
        let mut raw = Raw {
            left: stick(c"leftThumbstick"),
            right: stick(c"rightThumbstick"),
            lt: value(get(pad, c"leftTrigger")),
            rt: value(get(pad, c"rightTrigger")),
            family: if sony { Family::Sony } else { Family::Letters },
            ..Raw::default()
        };
        let cross = get(pad, c"dpad");
        for (from, name, button) in [
            (pad, c"buttonA", Btn::A),
            (pad, c"buttonB", Btn::B),
            (pad, c"buttonX", Btn::X),
            (pad, c"buttonY", Btn::Y),
            (pad, c"leftShoulder", Btn::Lb),
            (pad, c"rightShoulder", Btn::Rb),
            (pad, c"buttonOptions", Btn::View),
            (pad, c"buttonMenu", Btn::Menu),
            (pad, c"leftThumbstickButton", Btn::L3),
            (pad, c"rightThumbstickButton", Btn::R3),
            (cross, c"up", Btn::Up),
            (cross, c"down", Btn::Down),
            (cross, c"left", Btn::Left),
            (cross, c"right", Btn::Right),
        ] {
            raw.set(button, value(get(from, name)) > 0.4);
        }
        Some(raw)
    }
}
