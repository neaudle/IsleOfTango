// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which key on the player's desk does what. Every control goes by the key it
//! is on when the game is new, in the code (`KeyCode::KeyQ`) and in hints
//! (`<Q>`), wherever the player has put it since. Keys are swapped here,
//! before anything reads them, so nothing else needs to know.
//!
//! Shift, Ctrl, Alt and Escape stay where they are: they are the way back
//! out, or are held along with other keys.

use bevy::prelude::*;

/// Every key a control can be on, as it is printed on a desk and written in
/// the settings. Never two alike, and never a space.
const NAMES: &[(KeyCode, &str)] = {
    use KeyCode::*;
    &[
        (KeyA, "A"), (KeyB, "B"), (KeyC, "C"), (KeyD, "D"), (KeyE, "E"), (KeyF, "F"), (KeyG, "G"), (KeyH, "H"), (KeyI, "I"),
        (KeyJ, "J"), (KeyK, "K"), (KeyL, "L"), (KeyM, "M"), (KeyN, "N"), (KeyO, "O"), (KeyP, "P"), (KeyQ, "Q"), (KeyR, "R"),
        (KeyS, "S"), (KeyT, "T"), (KeyU, "U"), (KeyV, "V"), (KeyW, "W"), (KeyX, "X"), (KeyY, "Y"), (KeyZ, "Z"),
        (Digit0, "0"), (Digit1, "1"), (Digit2, "2"), (Digit3, "3"), (Digit4, "4"), (Digit5, "5"), (Digit6, "6"), (Digit7, "7"), (Digit8, "8"), (Digit9, "9"),
        (Space, "SPACE"), (Enter, "ENTER"), (Tab, "TAB"), (Backspace, "BACKSPACE"),
        (Minus, "-"), (Equal, "+"), (BracketLeft, "["), (BracketRight, "]"), (Semicolon, ";"), (Quote, "'"), (Backquote, "`"),
        (Backslash, "\\"), (IntlBackslash, "ISO\\"), (Comma, ","), (Period, "."), (Slash, "/"),
        (ArrowUp, "UP"), (ArrowDown, "DOWN"), (ArrowLeft, "LEFT"), (ArrowRight, "RIGHT"),
        (Insert, "INS"), (Delete, "DEL"), (Home, "HOME"), (End, "END"), (PageUp, "PGUP"), (PageDown, "PGDN"),
        (Numpad0, "NUM0"), (Numpad1, "NUM1"), (Numpad2, "NUM2"), (Numpad3, "NUM3"), (Numpad4, "NUM4"), (Numpad5, "NUM5"),
        (Numpad6, "NUM6"), (Numpad7, "NUM7"), (Numpad8, "NUM8"), (Numpad9, "NUM9"), (NumpadEnter, "NUMENTER"),
        (F1, "F1"), (F2, "F2"), (F3, "F3"), (F4, "F4"), (F5, "F5"), (F6, "F6"),
        (F7, "F7"), (F8, "F8"), (F9, "F9"), (F10, "F10"), (F11, "F11"), (F12, "F12"),
    ]
};

/// The controls that can be moved, by the keys they are on to begin with.
pub(crate) const CONTROLS: [KeyCode; 40] = {
    use KeyCode::*;
    [
        KeyW, KeyA, KeyS, KeyD, Space, Minus, Equal, KeyY, KeyB, KeyH, Digit1, KeyQ, KeyR, KeyF, KeyZ, KeyX, Digit2, Digit3, Digit4, Digit5,
        Backspace, Enter, KeyU, KeyV, KeyC, KeyJ, KeyK, KeyI, KeyN, KeyM, Tab, KeyP, F6, F9,
        ArrowUp, ArrowDown, ArrowLeft, ArrowRight, Backslash, Slash,
    ]
};

/// Those that came after some settings were written: the menu's, the washer's and the bin's.
const LATER: [KeyCode; 8] = [KeyCode::Digit4, KeyCode::Digit5,KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight, KeyCode::Backslash, KeyCode::Slash];

pub(crate) fn name(key: KeyCode) -> Option<&'static str> {
    NAMES.iter().find(|n| n.0 == key).map(|n| n.1)
}

pub fn named(name: &str) -> Option<KeyCode> {
    NAMES.iter().find(|n| n.1 == name).map(|n| n.0)
}

/// Where the player has each of [`CONTROLS`].
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Keymap([KeyCode; CONTROLS.len()]);

impl Default for Keymap {
    fn default() -> Self {
        Keymap(CONTROLS)
    }
}

impl Keymap {
    /// Put a control on another key. Whatever was on that key goes where this
    /// one was, so nothing is ever left without a key. False if it cannot go there.
    pub fn put(&mut self, control: KeyCode, key: KeyCode) -> bool {
        let Some(k) = CONTROLS.iter().position(|c| *c == control).filter(|_| name(key).is_some()) else { return false };
        if let Some(other) = self.0.iter().position(|at| *at == key) {
            self.0[other] = self.0[k];
        }
        self.0[k] = key;
        true
    }

    /// What the key under the player's finger does, going by the control's name.
    pub(crate) fn does(&self, key: KeyCode) -> Option<KeyCode> {
        match self.0.iter().position(|at| *at == key) {
            Some(k) => Some(CONTROLS[k]),
            // Its control has been moved off it, and nothing put there instead.
            None if CONTROLS.contains(&key) => None,
            None => Some(key),
        }
    }

    /// The player's desk with every control back on the key it goes by.
    pub fn read(&self, desk: &ButtonInput<KeyCode>) -> ButtonInput<KeyCode> {
        if self.0 == CONTROLS {
            return desk.clone();
        }
        let mut keys = ButtonInput::default();
        for (key, control) in desk.get_pressed().filter_map(|&key| Some((key, self.does(key)?))) {
            keys.press(control);
            if !desk.just_pressed(key) {
                keys.clear_just_pressed(control);
            }
        }
        for (key, control) in desk.get_just_released().filter_map(|&key| Some((key, self.does(key)?))) {
            if desk.pressed(key) {
                continue;
            }
            keys.press(control);
            if !desk.just_pressed(key) {
                keys.clear_just_pressed(control);
            }
            keys.release(control);
        }
        keys
    }

    /// The name on the key a control is on now.
    pub fn cap(&self, control: KeyCode) -> &'static str {
        let at = CONTROLS.iter().position(|c| *c == control).map_or(control, |k| self.0[k]);
        name(at).unwrap_or("?")
    }

    /// A hint with every `<Q>` in it turned into the key that control is on.
    pub fn print(&self, text: &str) -> String {
        split(text).into_iter().map(|bit| match bit {
            Bit::Words(words) => words,
            Bit::Control(control) => self.cap(control),
        }).collect()
    }

    /// As lines for the settings: only the controls that have been moved.
    pub fn write(&self) -> String {
        let moved = CONTROLS.iter().zip(&self.0).filter(|(control, at)| control != at);
        moved.filter_map(|(control, at)| Some(format!("key {} {}\n", name(*control)?, name(*at)?))).collect()
    }

    /// Take the settings' word for where controls are, as `("Q", "F1")`. If
    /// two of them would end up on one key, all of it is forgotten. Only
    /// [`LATER`] ones give way.
    pub fn gather<'a>(moved: impl Iterator<Item = (&'a str, &'a str)>) -> Keymap {
        let mut map = Keymap::default();
        let mut said = [false; CONTROLS.len()];
        for (control, at) in moved {
            if let (Some(control), Some(at)) = (named(control), named(at))
                && let Some(k) = CONTROLS.iter().position(|c| *c == control)
            {
                (map.0[k], said[k]) = (at, true);
            }
        }
        for (k, home) in CONTROLS.into_iter().enumerate() {
            let taken = map.0.iter().enumerate().any(|(other, at)| other != k && *at == home);
            if taken && !said[k] && LATER.contains(&home)
                && let Some(free) = CONTROLS.into_iter().find(|key| !map.0.contains(key))
            {
                map.0[k] = free;
            }
        }
        let twice = map.0.iter().enumerate().any(|(k, at)| map.0[..k].contains(at));
        if twice { Keymap::default() } else { map }
    }
}

/// A piece of a hint: words, or the control whose key goes there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bit<'a> {
    Words(&'a str),
    Control(KeyCode),
}

/// Take a hint apart at its `<Q>`s.
pub fn split(text: &str) -> Vec<Bit<'_>> {
    let mut out = Vec::new();
    let (mut words, mut look) = (0, 0);
    while let Some(open) = text[look..].find('<').map(|k| look + k) {
        let control = text[open..].find('>').and_then(|k| Some((named(&text[open + 1..open + k])?, open + k + 1)));
        let Some((control, end)) = control.filter(|(c, _)| CONTROLS.contains(c)) else {
            // Only a "less than".
            look = open + 1;
            continue;
        };
        if open > words {
            out.push(Bit::Words(&text[words..open]));
        }
        out.push(Bit::Control(control));
        (words, look) = (end, end);
    }
    if words < text.len() {
        out.push(Bit::Words(&text[words..]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyCode::*;

    #[test]
    fn a_moved_control_changes_places_and_can_be_moved_back() {
        let mut map = Keymap::default();
        assert!(map.put(KeyQ, KeyF));
        assert_eq!((map.does(KeyF), map.does(KeyQ)), (Some(KeyQ), Some(KeyF)), "the two change places");
        assert!(map.put(F6, Backquote));
        assert_eq!((map.does(Backquote), map.does(F6)), (Some(F6), None), "the key it left does nothing");
        assert_eq!(map.print("<Q> <F>  [<F6>] <9 m <ESC>"), "F Q  [`] <9 m <ESC>");
        for fixed in [Escape, ShiftLeft, ControlLeft] {
            assert!(!map.put(KeyQ, fixed) && !map.put(fixed, KeyQ) && map.does(fixed) == Some(fixed));
        }
        assert!(map.put(KeyQ, KeyQ) && map.put(F6, F6));
        assert_eq!(map, Keymap::default());
    }

    #[test]
    fn a_moved_key_goes_down_stays_down_and_comes_up() {
        let mut map = Keymap::default();
        map.put(Space, KeyF);
        let mut desk = ButtonInput::default();
        desk.press(KeyF);
        assert!(map.read(&desk).just_pressed(Space) && !map.read(&desk).pressed(KeyF));
        desk.clear();
        assert!(map.read(&desk).pressed(Space) && !map.read(&desk).just_pressed(Space));
        desk.release(KeyF);
        let up = map.read(&desk);
        assert!(!up.pressed(Space) && up.just_released(Space) && !up.just_pressed(Space));
    }

    #[test]
    fn the_settings_never_leave_two_controls_on_one_key() {
        let mut map = Keymap::default();
        map.put(KeyQ, KeyF);
        map.put(Backspace, F2);
        let text = map.write();
        let lines = |text: &'static str| text.lines().filter_map(|l| l.strip_prefix("key ")?.split_once(' '));
        assert_eq!(Keymap::gather(lines(Box::leak(text.into_boxed_str()))), map);
        assert_eq!(Keymap::gather(lines("key Q F\nkey nonsense F1\nkey ESC Q")), Keymap::default());
        // Written when there were panel switches on 4 to 7, or nothing there
        // at all: Q keeps its key, and the washer's wand has the one it left.
        for text in ["key Q 4\nkey 4 Q", "key Q 4"] {
            let old = Keymap::gather(lines(text));
            assert_eq!((old.does(Digit4), old.does(KeyQ)), (Some(KeyQ), Some(Digit4)), "{text}");
        }
        // Written before the menu had keys: its own gives way.
        let old = Keymap::gather(lines("key Q \\"));
        assert_eq!((old.does(Backslash), old.does(KeyQ)), (Some(KeyQ), Some(Backslash)));
        for (k, (key, name)) in NAMES.iter().enumerate() {
            assert!(!name.contains(' ') && NAMES[..k].iter().all(|(other, n)| other != key && n != name), "{name}");
        }
        assert!(CONTROLS.iter().all(|c| name(*c).is_some()));
    }
}
