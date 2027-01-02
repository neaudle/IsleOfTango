// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What each key and button does, in one table: `standard` is how it comes,
//! and the player can change any of it from the menu. The game asks `Held`
//! about an `Act` and never about a key. The menu, the map's margin and
//! `--help` all print from here.
//!
//! Fixed on purpose, so nobody can lock themselves out: Escape and Menu, the
//! menu's own keys, the sticks, what the mouse, B and Y do on the map, and the
//! mouse, B and the D-pad at a workshop.

use crate::pad::{Btn, Family, Pad};
use bevy::prelude::*;

/// Where the hands are. The same key can do a different thing in each.
pub const WHEEL: u8 = 1;
pub const FREE: u8 = 2;
pub const CINEMA: u8 = 4;
pub const MAP: u8 = 8;
pub const BENCH: u8 = 16;
pub const INSPECT: u8 = 32;
const OUT: u8 = WHEEL | FREE | CINEMA | INSPECT;

macro_rules! acts {
    ($($act:ident $what:literal,)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Act { $($act,)* }

        impl Act {
            /// In the order they are listed.
            pub const ALL: &[Act] = &[$(Act::$act,)*];

            pub fn what(self) -> &'static str {
                match self { $(Act::$act => $what,)* }
            }
        }
    };
}

acts! {
    Ahead "DRIVE",
    Back "BRAKE AND REVERSE",
    Left "STEER LEFT",
    Right "STEER RIGHT",
    Handbrake "HANDBRAKE",
    Jets "JETS, CRAB",
    Legs "SPRING LEGS",
    Chompy "CHOMPY FETCHES OR HAULS",
    Closer "LOOK CLOSER",
    Lamps "HEADLAMPS",
    Hitch "WORKSHOP OR OFFER RIDE",
    Help "INSPECT: NEED A HAND?",
    Couple "INSPECT: TRAILER",
    Tow "HOLD TO TOW HOME",
    Time "TIME. HOLD TO SKIP",
    Watch "WATCH OR DRIVE",
    Seat "DRIVER'S VIEW",
    Fly "FREE VIEW",
    Chart "MAP",
    Corner "SMALL MAP",
    Next "WATCHING: NEXT",
    Last "WATCHING: LAST",
    Any "WATCHING: ANYBODY",
    Study "WATCHING: CLOSER",
    Rise "FREE VIEW: UP",
    Sink "FREE VIEW: DOWN",
    Hurry "FREE VIEW: FASTER",
    Mark "MAP: MARK A STOP",
    Rub "MAP: RUB ONE OUT",
    Nearer "MAP: ZOOM IN",
    Further "MAP: ZOOM OUT",
    North "MAP: NORTH UP",
    Fit "WORKSHOP: SELECT OR FIT",
    SwitchSide "WORKSHOP: SWITCH SIDES",
    Stow "WORKSHOP: PUT AWAY",
    Undo "WORKSHOP: UNDO",
    TurnLeft "WORKSHOP: TURN LEFT",
    TurnRight "WORKSHOP: TURN RIGHT",
    Mirror "WORKSHOP: BOTH SIDES",
    Ride "WORKSHOP: RIDE HEIGHT",
    Pack "WORKSHOP: PACK",
    DebugMenu "DEBUG MENU",
}

const KEYS: usize = 0;
const PAD: usize = 1;
/// What each is called in the kept file.
const DEVICES: [&str; 2] = ["keys", "pad"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    Key(KeyCode),
    Mouse(MouseButton),
    Pad(Btn),
}

use KeyCode::*;

/// Every key there is a name for, which is every key that can be chosen.
#[rustfmt::skip]
const NAMES: &[(KeyCode, &str)] = &[
    (KeyA, "A"), (KeyB, "B"), (KeyC, "C"), (KeyD, "D"), (KeyE, "E"), (KeyF, "F"), (KeyG, "G"), (KeyH, "H"), (KeyI, "I"),
    (KeyJ, "J"), (KeyK, "K"), (KeyL, "L"), (KeyM, "M"), (KeyN, "N"), (KeyO, "O"), (KeyP, "P"), (KeyQ, "Q"), (KeyR, "R"),
    (KeyS, "S"), (KeyT, "T"), (KeyU, "U"), (KeyV, "V"), (KeyW, "W"), (KeyX, "X"), (KeyY, "Y"), (KeyZ, "Z"),
    (Digit0, "0"), (Digit1, "1"), (Digit2, "2"), (Digit3, "3"), (Digit4, "4"),
    (Digit5, "5"), (Digit6, "6"), (Digit7, "7"), (Digit8, "8"), (Digit9, "9"),
    (ArrowUp, "UP"), (ArrowDown, "DOWN"), (ArrowLeft, "LEFT"), (ArrowRight, "RIGHT"),
    (Space, "SPACE"), (Enter, "ENTER"), (Tab, "TAB"), (Backspace, "BACKSPACE"), (CapsLock, "CAPS"),
    (ShiftLeft, "SHIFT"), (ShiftRight, "RSHIFT"), (ControlLeft, "CTRL"), (ControlRight, "RCTRL"), (AltLeft, "ALT"), (AltRight, "RALT"),
    (Insert, "INSERT"), (Delete, "DELETE"), (Home, "HOME"), (End, "END"), (PageUp, "PGUP"), (PageDown, "PGDN"),
    (Minus, "MINUS"), (Equal, "EQUALS"), (BracketLeft, "LBRACKET"), (BracketRight, "RBRACKET"), (Backslash, "BACKSLASH"),
    (Semicolon, "SEMICOLON"), (Quote, "QUOTE"), (Backquote, "GRAVE"), (Comma, "COMMA"), (Period, "PERIOD"), (Slash, "SLASH"),
    (Numpad0, "NUM0"), (Numpad1, "NUM1"), (Numpad2, "NUM2"), (Numpad3, "NUM3"), (Numpad4, "NUM4"),
    (Numpad5, "NUM5"), (Numpad6, "NUM6"), (Numpad7, "NUM7"), (Numpad8, "NUM8"), (Numpad9, "NUM9"),
    (NumpadAdd, "NUMPLUS"), (NumpadSubtract, "NUMMINUS"), (NumpadMultiply, "NUMTIMES"), (NumpadDivide, "NUMSLASH"),
    (NumpadDecimal, "NUMDOT"), (NumpadEnter, "NUMENTER"),
    (F1, "F1"), (F2, "F2"), (F3, "F3"), (F4, "F4"), (F5, "F5"), (F6, "F6"),
    (F7, "F7"), (F8, "F8"), (F9, "F9"), (F10, "F10"), (F11, "F11"), (F12, "F12"),
];
const MICE: [(MouseButton, &str); 5] = [
    (MouseButton::Left, "CLICK"),
    (MouseButton::Right, "RIGHT CLICK"),
    (MouseButton::Middle, "MID CLICK"),
    (MouseButton::Back, "MOUSE BACK"),
    (MouseButton::Forward, "MOUSE FWD"),
];

/// The key a word stands for, in a playtest and in the kept file.
pub fn key(word: &str) -> Option<KeyCode> {
    NAMES.iter().find(|(_, name)| *name == word).map(|(key, _)| *key)
}

/// The name of a key or button among small letters. `LB` and its like keep their capitals.
pub fn in_words(name: &str) -> String {
    if name.len() < 3 && name != "UP" { name.into() } else { name[..1].to_owned() + &name[1..].to_lowercase() }
}

impl Press {
    fn device(self) -> usize {
        if matches!(self, Press::Pad(_)) { PAD } else { KEYS }
    }

    pub fn name(self, family: Family) -> &'static str {
        match self {
            Press::Key(key) => NAMES.iter().find(|(k, _)| *k == key).map_or("?", |(_, name)| name),
            Press::Mouse(button) => MICE.iter().find(|(b, _)| *b == button).map_or("?", |(_, name)| name),
            Press::Pad(button) => button.name(family),
        }
    }

    fn named(word: &str, device: usize) -> Option<Press> {
        if device == PAD {
            return Btn::named(word).map(Press::Pad);
        }
        let mouse = MICE.iter().find(|(_, name)| *name == word.replace('_', " "));
        mouse.map(|(button, _)| Press::Mouse(*button)).or_else(|| key(word).map(Press::Key))
    }

    /// What has just gone down, if it can be put to use.
    pub fn just(keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>, pad: &Pad) -> Option<Press> {
        let key = NAMES.iter().find(|(key, _)| keys.just_pressed(*key)).map(|(key, _)| Press::Key(*key));
        let click = || MICE.iter().find(|(b, _)| mouse.just_pressed(*b)).map(|(b, _)| Press::Mouse(*b));
        let button = || Btn::ALL.iter().find(|b| **b != Btn::Menu && pad.tapped(**b)).map(|b| Press::Pad(*b));
        key.or_else(click).or_else(button)
    }

    /// Spoken for wherever the hands are at `places`, whatever the table says.
    fn fixed(self, places: u8) -> bool {
        use MouseButton::{Left, Middle, Right};
        let pressed = matches!(self, Press::Mouse(Left | Middle | Right));
        matches!(self, Press::Key(Escape) | Press::Pad(Btn::Menu))
            || places & BENCH != 0 && (pressed || matches!(self, Press::Pad(Btn::B | Btn::Up | Btn::Down | Btn::Left | Btn::Right)))
            || places & MAP != 0 && matches!(self, Press::Mouse(Left | Middle | Right) | Press::Pad(Btn::B | Btn::Y))
    }
}

/// The one shown first, and another that does as well.
type Pair = [Option<Press>; 2];

impl Act {
    /// Where it can be done from this device. On a controller the left stick
    /// moves the free camera and the map, so the pedals are only pedals.
    /// At a workshop the D-pad and left stick both navigate.
    fn places(self, device: usize) -> u8 {
        use Act::*;
        match self {
            Ahead | Back | Left | Right if device == KEYS => WHEEL | FREE | MAP | BENCH | INSPECT,
            Ahead | Back | Left | Right => WHEEL | INSPECT,
            Help | Couple => INSPECT,
            Handbrake | Jets | Legs | Chompy | Lamps | Hitch | Tow => WHEEL,
            Closer => WHEEL | FREE | INSPECT,
            Time | Watch | Seat | Fly | DebugMenu => OUT,
            Chart | Corner => OUT | MAP,
            Next | Last | Any | Study => CINEMA,
            Rise | Sink | Hurry => FREE,
            Mark | Rub | Nearer | Further | North => MAP,
            Fit | SwitchSide | Stow | Undo | TurnLeft | TurnRight | Mirror | Ride | Pack => BENCH,
        }
    }

    /// The keys or mouse, and the controller's buttons, that it comes with.
    fn standard(self) -> [Pair; 2] {
        let keys = |a, b| [Some(Press::Key(a)), Some(Press::Key(b))];
        let key = |a| [Some(Press::Key(a)), None];
        let pad = |a| [Some(Press::Pad(a)), None];
        let none = [None; 2];
        let look = [Some(Press::Mouse(MouseButton::Right)), Some(Press::Key(KeyF))];
        match self {
            Act::Ahead => [keys(KeyW, ArrowUp), pad(Btn::Rt)],
            Act::Back => [keys(KeyS, ArrowDown), pad(Btn::Lt)],
            Act::Left => [keys(KeyA, ArrowLeft), none],
            Act::Right => [keys(KeyD, ArrowRight), none],
            Act::Handbrake => [key(Space), pad(Btn::B)],
            Act::Jets => [keys(ShiftLeft, ShiftRight), pad(Btn::L3)],
            Act::Chompy => [[Some(Press::Mouse(MouseButton::Left)), None], pad(Btn::Rb)],
            Act::Help => [[Some(Press::Mouse(MouseButton::Left)), None], pad(Btn::X)],
            Act::Couple => [key(Space), pad(Btn::B)],
            Act::Legs => [none, none],
            Act::Closer => [look, pad(Btn::Lb)],
            Act::Lamps => [key(KeyH), pad(Btn::Up)],
            Act::Hitch => [key(KeyG), pad(Btn::X)],
            Act::Tow => [key(KeyJ), pad(Btn::Down)],
            Act::Time => [key(KeyT), pad(Btn::View)],
            Act::Watch => [key(KeyN), pad(Btn::Y)],
            Act::Seat => [key(KeyC), pad(Btn::R3)],
            Act::Fly => [key(KeyV), pad(Btn::Left)],
            Act::Chart => [key(KeyM), pad(Btn::Right)],
            Act::Corner => [key(Tab), none],
            Act::Next => [keys(KeyD, ArrowRight), pad(Btn::Rb)],
            Act::Last => [keys(KeyA, ArrowLeft), pad(Btn::Lb)],
            Act::Any => [keys(KeyW, ArrowUp), pad(Btn::A)],
            Act::Study => [look, pad(Btn::B)],
            Act::Rise => [keys(KeyE, Space), pad(Btn::Rt)],
            Act::Sink => [keys(KeyQ, ControlLeft), pad(Btn::Lt)],
            Act::Hurry => [keys(ShiftLeft, ShiftRight), pad(Btn::Rb)],
            Act::Mark => [keys(Space, Enter), pad(Btn::A)],
            Act::Rub => [keys(KeyX, Backspace), pad(Btn::X)],
            Act::Nearer => [key(KeyE), pad(Btn::Rt)],
            Act::Further => [key(KeyQ), pad(Btn::Lt)],
            Act::North => [key(KeyN), pad(Btn::R3)],
            Act::Fit => [keys(Enter, Space), pad(Btn::A)],
            Act::Stow => [keys(KeyX, Delete), pad(Btn::X)],
            Act::Undo => [keys(KeyZ, Backspace), pad(Btn::L3)],
            Act::SwitchSide => [key(Tab), pad(Btn::Y)],
            Act::TurnLeft => [key(KeyQ), pad(Btn::Lb)],
            Act::TurnRight => [key(KeyE), pad(Btn::Rb)],
            Act::Mirror => [key(KeyM), pad(Btn::Rt)],
            Act::Ride => [key(KeyC), pad(Btn::Lt)],
            Act::Pack => [key(KeyP), pad(Btn::R3)],
            Act::DebugMenu => [key(F2), none],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Binds([[Pair; 2]; Act::ALL.len()]);

impl Default for Binds {
    fn default() -> Self {
        Self(std::array::from_fn(|k| Act::ALL[k].standard()))
    }
}

/// What came of giving an act a new key.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Given {
    Done,
    /// This one had it, and has the old one now.
    Swapped(Act),
    /// This one had it, and has nothing now.
    Without(Act),
    /// It is needed as it is.
    Fixed,
}

impl Binds {
    /// Those that would answer to the same press as `act` somewhere.
    fn rivals(&self, act: Act, press: Press) -> Vec<Act> {
        let device = press.device();
        let meets = |o: &Act| *o != act && o.places(device) & act.places(device) != 0;
        Act::ALL.iter().copied().filter(meets).filter(|o| self.0[*o as usize][device].contains(&Some(press))).collect()
    }

    /// Take it off an act. Its other one, if there is one, comes first now.
    fn take(&mut self, act: Act, press: Press) {
        let pair = &mut self.0[act as usize][press.device()];
        if pair[1] == Some(press) {
            pair[1] = None;
        } else if pair[0] == Some(press) {
            *pair = [pair[1], None];
        }
    }

    /// Give it this one in place of its first. Whoever had it takes the old
    /// one in exchange, if that is any use there.
    pub fn give(&mut self, act: Act, press: Press) -> Given {
        let device = press.device();
        if press.fixed(act.places(device)) {
            return Given::Fixed;
        }
        let [first, other] = self.0[act as usize][device];
        if first == Some(press) {
            return Given::Done;
        }
        if other == Some(press) {
            self.0[act as usize][device] = [other, first];
            return Given::Done;
        }
        let rivals = self.rivals(act, press);
        self.0[act as usize][device][0] = Some(press);
        let mut given = Given::Done;
        for rival in rivals {
            self.take(rival, press);
            let left = self.0[rival as usize][device][0].is_some();
            let swap = first.filter(|old| !old.fixed(rival.places(device))).filter(|old| {
                // Better that somebody goes by their other one than that this has none.
                let others = self.rivals(rival, *old);
                let spare = !left && others.iter().all(|o| self.0[*o as usize][device][1].is_some());
                if spare {
                    others.iter().for_each(|o| self.take(*o, *old));
                }
                spare || others.is_empty()
            });
            let theirs = &mut self.0[rival as usize][device];
            if swap.is_some() {
                *theirs = [swap, theirs[0]];
            }
            if theirs[0].is_none() {
                given = Given::Without(rival);
            } else if given == Given::Done {
                given = Given::Swapped(rival);
            }
        }
        given
    }

    /// As it is written on the menu and in the map's margin.
    pub fn first(&self, act: Act, by_pad: bool, family: Family) -> String {
        match (self.0[act as usize][usize::from(by_pad)][0], act) {
            (Some(press), _) => press.name(family).into(),
            (None, Act::Left | Act::Right) if by_pad => "STICK".into(),
            (None, Act::Corner) if by_pad => format!("HOLD {}", self.first(Act::Chart, true, family)),
            _ => "NOTHING".into(),
        }
    }

    /// The same among words in small letters.
    pub fn word(&self, act: Act, by_pad: bool, family: Family) -> String {
        in_words(&self.first(act, by_pad, family))
    }

    /// Whether anything at all does it.
    pub fn has(&self, act: Act, by_pad: bool) -> bool {
        self.0[act as usize][usize::from(by_pad)][0].is_some()
    }

    pub fn both(&self, act: Act, by_pad: bool, family: Family) -> String {
        let first = self.first(act, by_pad, family);
        match self.0[act as usize][usize::from(by_pad)][1] {
            Some(other) => format!("{first} OR {}", other.name(family)),
            None => first,
        }
    }

    /// What the player has changed, a line for each.
    pub fn written(&self) -> String {
        let mut out = String::new();
        for act in Act::ALL {
            for (device, called) in DEVICES.iter().enumerate() {
                let pair = self.0[*act as usize][device];
                if pair != act.standard()[device] {
                    let [a, b] = pair.map(|p| p.map_or("-".into(), |p| p.name(Family::Letters).replace(' ', "_")));
                    out += &format!("{act:?} {called} {a} {b}\n");
                }
            }
        }
        out
    }

    /// The standard ones with those changes made. A line that makes no sense
    /// is passed over.
    pub fn read(text: &str) -> Self {
        let mut binds = Self::default();
        for line in text.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            let [act, called, a, b] = words[..] else { continue };
            let Some(act) = Act::ALL.iter().copied().find(|known| format!("{known:?}") == act) else { continue };
            let Some(device) = DEVICES.iter().position(|d| *d == called) else { continue };
            let [a, b] = [a, b].map(|word| Press::named(word, device).filter(|p| !p.fixed(act.places(device))));
            let pair = if a.is_none() || a == b { [b, None] } else { [a, b] };
            for press in pair.into_iter().flatten() {
                for rival in binds.rivals(act, press) {
                    binds.take(rival, press);
                }
            }
            binds.0[act as usize][device] = pair;
        }
        binds
    }
}

/// Everything under the player's hands this frame, by what it does.
#[derive(Clone, Copy)]
pub struct Held<'a> {
    pub binds: &'a Binds,
    pub keys: &'a ButtonInput<KeyCode>,
    pub mouse: &'a ButtonInput<MouseButton>,
    pub pad: &'a Pad,
    /// Where the hands are: `WHEEL`, `FREE`, `CINEMA`, `MAP`, `BENCH` or `INSPECT`.
    pub place: u8,
}

impl Held<'_> {
    fn on(&self, act: Act, device: usize) -> impl Iterator<Item = Press> {
        let here = act.places(device) & self.place != 0;
        self.binds.0[act as usize][device].into_iter().flatten().filter(move |_| here)
    }

    /// Consume a contextual press until release, even if Inspect is released first.
    pub fn inspection(&self, active: bool, captured: &mut Vec<Press>) -> Binds {
        captured.retain(|p| match *p {
            Press::Key(k) => self.keys.pressed(k),
            Press::Mouse(m) => self.mouse.pressed(m),
            Press::Pad(b) => self.pad.down(b),
        });
        if active {
            for act in [Act::Help, Act::Couple] {
                for press in self.on(act, KEYS).chain(self.on(act, PAD)) {
                    let tapped = match press {
                        Press::Key(k) => self.keys.just_pressed(k),
                        Press::Mouse(m) => self.mouse.just_pressed(m),
                        Press::Pad(b) => self.pad.tapped(b),
                    };
                    if tapped && !captured.contains(&press) {
                        captured.push(press);
                    }
                }
            }
        }
        let mut result = *self.binds;
        for &press in captured.iter() {
            for act in Act::ALL {
                if act.places(press.device()) & WHEEL != 0 {
                    result.take(*act, press);
                }
            }
        }
        result
    }

    /// How far it is pressed, 0 to 1. Only a trigger is ever in between.
    pub fn pull(&self, act: Act) -> f32 {
        let far = |press| match press {
            Press::Key(key) => f32::from(self.keys.pressed(key)),
            Press::Mouse(button) => f32::from(self.mouse.pressed(button)),
            Press::Pad(button) => self.pad.pull(button),
        };
        self.on(act, KEYS).chain(self.on(act, PAD)).map(far).fold(0.0, f32::max)
    }

    /// One way less the other, -1 to 1.
    pub fn axis(&self, plus: Act, minus: Act) -> f32 {
        self.pull(plus) - self.pull(minus)
    }

    pub fn down(&self, act: Act) -> bool {
        let keyed = self.on(act, KEYS).any(|press| match press {
            Press::Key(key) => self.keys.pressed(key),
            Press::Mouse(button) => self.mouse.pressed(button),
            Press::Pad(_) => false,
        });
        keyed || self.pad_down(act)
    }

    pub fn pad_down(&self, act: Act) -> bool {
        self.on(act, PAD).any(|press| matches!(press, Press::Pad(button) if self.pad.down(button)))
    }

    pub fn tapped(&self, act: Act) -> bool {
        self.key_tapped(act) || self.pad_tapped(act)
    }

    pub fn key_tapped(&self, act: Act) -> bool {
        self.on(act, KEYS).any(|press| match press {
            Press::Key(key) => self.keys.just_pressed(key),
            Press::Mouse(button) => self.mouse.just_pressed(button),
            Press::Pad(_) => false,
        })
    }

    pub fn pad_tapped(&self, act: Act) -> bool {
        self.on(act, PAD).any(|press| matches!(press, Press::Pad(button) if self.pad.tapped(button)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No press does two things in one place, and nothing fixed is given out.
    fn sound(binds: &Binds) {
        for act in Act::ALL {
            for (device, pair) in binds.0[*act as usize].iter().enumerate() {
                for press in pair.iter().flatten() {
                    assert_eq!(binds.rivals(*act, *press), [], "{act:?} {press:?}");
                    assert!(press.device() == device && !press.fixed(act.places(device)), "{act:?} {press:?}");
                    assert_ne!(press.name(Family::Letters), "?");
                }
                assert!(pair[0].is_some() || pair[1].is_none());
            }
        }
    }

    #[test]
    fn nothing_does_two_things_whatever_is_chosen() {
        let mut binds = Binds::default();
        sound(&binds);
        assert_eq!(binds.written(), "");
        let keys = NAMES.iter().map(|(k, _)| Press::Key(*k));
        let mice = MICE.iter().map(|(b, _)| Press::Mouse(*b));
        let presses: Vec<Press> = keys.chain(mice).chain(Btn::ALL.map(Press::Pad)).collect();
        let mut k = 7usize;
        for _ in 0..3000 {
            k = (k * 1_103_515_245 + 12_345) % (1 << 31);
            binds.give(Act::ALL[(k >> 8) % Act::ALL.len()], presses[(k >> 14) % presses.len()]);
            sound(&binds);
            assert_eq!(Binds::read(&binds.written()), binds);
        }
    }

    #[test]
    fn inspection_bindings_are_independent_of_existing_custom_controls() {
        let mut b = Binds::read("Hitch keys K -\nLamps keys L -\nLegs keys E -");
        assert_eq!(b.give(Act::Help, Press::Key(KeyK)), Given::Done);
        assert_eq!(b.give(Act::Couple, Press::Pad(Btn::Rb)), Given::Done);
        let kept = Binds::read(&b.written());
        assert_eq!(kept, b);
        for (act, key) in [(Act::Hitch, "K"), (Act::Help, "K"), (Act::Lamps, "L"), (Act::Legs, "E")] {
            assert_eq!(kept.first(act, false, Family::Letters), key);
        }
        assert_eq!(kept.first(Act::Chompy, true, Family::Letters), "RB");
    }

    #[test]
    fn a_key_in_use_is_swapped() {
        let mut binds = Binds::default();
        let name = |binds: &Binds, act| binds.both(act, false, Family::Letters);
        assert_eq!(binds.give(Act::Handbrake, Press::Key(KeyH)), Given::Swapped(Act::Lamps));
        assert_eq!([Act::Handbrake, Act::Lamps].map(|act| name(&binds, act)), ["H", "SPACE"]);
        // The arrows still drive after moving off W, and other places keep theirs.
        assert_eq!(binds.give(Act::Ahead, Press::Key(KeyO)), Given::Done);
        assert_eq!([Act::Ahead, Act::Any].map(|act| name(&binds, act)), ["O OR UP", "W OR UP"]);
        // The map needs the mouse for itself, and Escape is always the way out.
        assert_eq!(binds.give(Act::Chart, Press::Mouse(MouseButton::Left)), Given::Fixed);
        assert_eq!(binds.give(Act::Tow, Press::Key(Escape)), Given::Fixed);
        // B closes the map, so the map cannot have it in exchange.
        assert_eq!(binds.give(Act::Handbrake, Press::Pad(Btn::Right)), Given::Without(Act::Chart));
        sound(&binds);
        let read = Binds::read("Handbrake keys\nJump keys F -\nTow keys ESC FROG\nLamps keys G -");
        assert_eq!([Act::Handbrake, Act::Lamps].map(|act| name(&read, act)), ["SPACE", "G"]);
    }
}
