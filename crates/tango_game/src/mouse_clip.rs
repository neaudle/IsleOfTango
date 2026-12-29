// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Winit 0.30 on Windows locks the pointer to one pixel. Its cursor
//! refresh skips ClipCursor once the window is inactive, so clearing
//! the grab in Bevy can leave that pixel constraint on the desktop.

type Rect = [i32; 4];

#[derive(Default)]
pub(super) struct Lock(Option<Rect>);

impl Lock {
    // Sample the actual lock once after winit has applied it. The clip
    // belongs to the whole desktop. Never clear a changed rectangle or
    // keep trying to release while another app has focus.
    fn should_release(&mut self, focused: bool, locked: bool, read: impl FnOnce() -> Option<Rect>) -> bool {
        if !locked {
            self.0 = None;
        } else if !focused {
            return self.0.take().is_some_and(|old| Some(old) == read());
        } else if self.0.is_none() {
            self.0 = read().filter(|&[left, top, right, bottom]| {
                right.checked_sub(left) == Some(1) && bottom.checked_sub(top) == Some(1)
            });
        }
        false
    }

    #[cfg(windows)]
    pub(super) fn check(&mut self, focused: bool, locked: bool) {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetClipCursor(rect: *mut Rect) -> i32;
            fn ClipCursor(rect: *const Rect) -> i32;
        }

        if self.should_release(focused, locked, || {
            let mut rect = [0; 4];
            // RECT is four consecutive signed 32-bit coordinates.
            (unsafe { GetClipCursor(&mut rect) } != 0).then_some(rect)
        }) {
            // NULL removes the constraint.
            unsafe { ClipCursor(std::ptr::null()) };
        }
    }
}

#[test]
fn release_only_the_same_pixel_once_on_focus_loss() {
    let mut lock = Lock::default();
    let ours = || Some([-100, 28, -99, 29]);
    let other = || Some([10, 20, 11, 21]);
    let desktop = || Some([-1920, 0, 1920, 1080]);
    assert!(!lock.should_release(true, true, desktop));
    assert!(!lock.should_release(false, true, desktop));
    assert!(!lock.should_release(true, true, ours));
    assert!(!lock.should_release(false, true, other));
    assert!(!lock.should_release(false, true, ours));
    assert!(!lock.should_release(true, true, ours));
    assert!(lock.should_release(false, true, ours));
    assert!(!lock.should_release(false, true, ours));
}
