// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Reads a controller through the kernel's joystick devices (`/dev/input/js*`).

use super::raw::{Btn, Family, Raw};
use std::ffi::{c_int, c_ulong, c_void};
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;

unsafe extern "C" {
    fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
}

const O_NONBLOCK: i32 = 0o4000;
/// Each request carries the size of the buffer it fills.
const NAME: c_ulong = 0x8080_6a13;
const AXIS_MAP: c_ulong = 0x8040_6a32;
const BUTTON_MAP: c_ulong = 0x8400_6a34;
const SOUTH: u16 = 0x130;

/// How often to look for a controller that has just been plugged in, s.
const LOOK_AGAIN: f32 = 2.0;

#[derive(Default)]
pub struct Reader {
    open: Option<Device>,
    wait: f32,
}

struct Device {
    file: File,
    layout: Layout,
    axes: [f32; 64],
    buttons: [bool; 256],
}

/// What each numbered axis and button of this controller is.
struct Layout {
    axis: [u8; 64],
    button: [u16; 512],
    family: Family,
}

impl Reader {
    pub fn read(&mut self, dt: f32) -> Option<Raw> {
        if self.open.is_none() {
            self.wait -= dt;
            if self.wait > 0.0 {
                return None;
            }
            self.wait = LOOK_AGAIN;
            self.open = (0..8).find_map(Device::open);
        }
        let device = self.open.as_mut()?;
        if device.drain() {
            Some(device.layout.read(&device.axes, &device.buttons))
        } else {
            self.open = None;
            None
        }
    }
}

impl Device {
    fn open(n: u32) -> Option<Device> {
        let path = format!("/dev/input/js{n}");
        let file = OpenOptions::new().read(true).custom_flags(O_NONBLOCK).open(path).ok()?;
        let fd = file.as_raw_fd();
        let mut name = [0u8; 128];
        let mut axis = [0u8; 64];
        let mut button = [0u16; 512];
        let known = unsafe {
            ioctl(fd, NAME, name.as_mut_ptr().cast::<c_void>());
            ioctl(fd, AXIS_MAP, axis.as_mut_ptr().cast::<c_void>()) >= 0
                && ioctl(fd, BUTTON_MAP, button.as_mut_ptr().cast::<c_void>()) >= 0
        };
        // Wheels, flight sticks and tablets come up here too.
        if !known || !button.contains(&SOUTH) {
            return None;
        }
        let name = String::from_utf8_lossy(&name).to_lowercase();
        let sony = !name.contains("xbox")
            && ["sony", "playstation", "dualsense", "dualshock", "wireless controller"].iter().any(|w| name.contains(w));
        let layout = Layout { axis, button, family: if sony { Family::Sony } else { Family::Letters } };
        let mut axes = [0.0; 64];
        for (value, code) in axes.iter_mut().zip(layout.axis) {
            // A trigger rests at the bottom of its travel, not the middle.
            if layout.trigger(code) {
                *value = -1.0;
            }
        }
        Some(Device { file, layout, axes, buttons: [false; 256] })
    }

    /// Take in everything that has happened. False once it is unplugged.
    fn drain(&mut self) -> bool {
        let mut bytes = [0u8; 8 * 32];
        loop {
            match self.file.read(&mut bytes) {
                Ok(0) => return false,
                Ok(n) => {
                    for e in bytes[..n].chunks_exact(8) {
                        let value = i16::from_ne_bytes([e[4], e[5]]);
                        let k = e[7] as usize;
                        // The top bit marks the state the device opened in.
                        match e[6] & 0x7f {
                            1 => self.buttons[k] = value != 0,
                            2 if k < 64 => self.axes[k] = (value as f32 / 32767.0).max(-1.0),
                            _ => {}
                        }
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return true,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return false,
            }
        }
    }
}

impl Layout {
    /// Bluetooth pads often report their triggers as pedals, and the right
    /// stick where the triggers would be.
    fn pedals(&self) -> bool {
        self.axis.contains(&9)
    }

    fn trigger(&self, code: u8) -> bool {
        if self.pedals() { matches!(code, 9 | 10) } else { matches!(code, 2 | 5) }
    }

    fn read(&self, axes: &[f32; 64], buttons: &[bool; 256]) -> Raw {
        let mut raw = Raw { family: self.family, ..Raw::default() };
        let mut seen = [false; 64];
        for (&code, &v) in self.axis.iter().zip(axes) {
            // Numbers past the last real axis read as X all over again.
            if code >= 64 || std::mem::replace(&mut seen[code as usize], true) {
                continue;
            }
            let pull = (v + 1.0) * 0.5;
            match (code, self.pedals()) {
                (0, _) => raw.left.x = v,
                (1, _) => raw.left.y = v,
                (2, true) | (3, false) => raw.right.x = v,
                (5, true) | (4, false) => raw.right.y = v,
                (10, true) | (2, false) => raw.lt = pull,
                (9, true) | (5, false) => raw.rt = pull,
                (16, _) => {
                    raw.set(Btn::Left, v < -0.5);
                    raw.set(Btn::Right, v > 0.5);
                }
                (17, _) => {
                    raw.set(Btn::Up, v < -0.5);
                    raw.set(Btn::Down, v > 0.5);
                }
                _ => {}
            }
        }
        for (&code, _) in self.button.iter().zip(buttons).filter(|(_, down)| **down) {
            // The kernel's own Xbox driver calls the left button NORTH.
            let sony = self.family == Family::Sony;
            let button = match code {
                SOUTH => Btn::A,
                0x131 => Btn::B,
                0x133 if sony => Btn::Y,
                0x134 if sony => Btn::X,
                0x133 => Btn::X,
                0x134 => Btn::Y,
                0x136 => Btn::Lb,
                0x137 => Btn::Rb,
                0x13a => Btn::View,
                0x13b => Btn::Menu,
                0x13d => Btn::L3,
                0x13e => Btn::R3,
                0x220 => Btn::Up,
                0x221 => Btn::Down,
                0x222 => Btn::Left,
                0x223 => Btn::Right,
                _ => continue,
            };
            raw.set(button, true);
        }
        raw
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::Vec2;

    fn layout(axis: &[u8], button: &[u16], family: Family) -> Layout {
        let mut all = Layout { axis: [0; 64], button: [0; 512], family };
        all.axis[..axis.len()].copy_from_slice(axis);
        all.button[..button.len()].copy_from_slice(button);
        all
    }

    fn stand(values: &[f32], down: &[usize]) -> ([f32; 64], [bool; 256]) {
        let mut axes = [0.0; 64];
        axes[..values.len()].copy_from_slice(values);
        let mut buttons = [false; 256];
        for &k in down {
            buttons[k] = true;
        }
        (axes, buttons)
    }

    #[test]
    fn a_cabled_and_a_bluetooth_pad_read_the_same() {
        let codes = [0x130, 0x131, 0x133, 0x134];
        let (axes, buttons) = stand(&[0.5, -1.0, -1.0, 0.25, 0.0, 1.0, -1.0, 0.0], &[0, 2]);
        let cabled = layout(&[0, 1, 2, 3, 4, 5, 16, 17], &codes, Family::Letters).read(&axes, &buttons);
        let (axes, buttons) = stand(&[0.5, -1.0, 0.25, 0.0, 1.0, -1.0, -1.0, 0.0], &[0, 2]);
        let blue = layout(&[0, 1, 2, 5, 9, 10, 16, 17], &codes, Family::Letters).read(&axes, &buttons);
        assert_eq!(cabled, blue);
        assert_eq!((blue.left, blue.right, blue.lt, blue.rt), (Vec2::new(0.5, -1.0), Vec2::new(0.25, 0.0), 0.0, 1.0));
        assert!(blue.down(Btn::A) && blue.down(Btn::X) && blue.down(Btn::Left) && !blue.down(Btn::Y));
    }

    #[test]
    fn the_left_face_button_is_the_left_one_on_either_make() {
        let (axes, buttons) = stand(&[], &[0]);
        for (family, code) in [(Family::Letters, 0x133), (Family::Sony, 0x134)] {
            assert!(layout(&[], &[code], family).read(&axes, &buttons).down(Btn::X));
        }
    }
}
