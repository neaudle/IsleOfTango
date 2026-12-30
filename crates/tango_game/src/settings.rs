// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the player likes things, whichever game is up. Kept beside the saves
//! as lines of `name value`. Anything unreadable is left at its default.

use crate::input::keys::Keymap;
use crate::osd::Binds;
use crate::storage::{Slot, replace};
use bevy::math::Vec2;
use std::io::{self, Write};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    /// Save without asking when the player leaves a game.
    pub autosave: bool,
    pub fullscreen: bool,
    /// How far the view turns for a movement of the hand, 1 normally.
    pub look_speed: f32,
    /// Push away to look up.
    pub inverted: bool,
    /// The menu has a Playtest page.
    pub playtest: bool,
    /// Chompy fetches what the driver looks at. Off, the claw only closes
    /// where it is, as it did before.
    pub chompy: bool,
    /// Which key each control is on.
    pub keys: Keymap,
    /// What the player has put on buttons and keys from the operating menu.
    pub binds: Binds,
}

impl Default for Settings {
    fn default() -> Self {
        Self { autosave: false, fullscreen: false, look_speed: 1.0, inverted: false, playtest: false, chompy: true, keys: Keymap::default(), binds: Binds::default() }
    }
}

impl Settings {
    /// What the view's speed can be set to.
    pub const SPEEDS: [f32; 9] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 2.5, 3.0];

    pub fn read(slot: &Slot) -> Self {
        std::fs::read_to_string(slot.root().join("settings")).map(|text| Self::parse(&text)).unwrap_or_default()
    }

    pub fn write(&self, slot: &Slot) -> io::Result<()> {
        replace(&slot.root().join("settings"), |file| file.write_all(self.print().as_bytes()))
    }

    fn parse(text: &str) -> Self {
        let mut s = Self::default();
        s.keys = Keymap::gather(text.lines().filter_map(|line| line.trim().strip_prefix("key ")?.split_once(' ')));
        for (name, value) in text.lines().filter_map(|line| line.trim().split_once(' ')) {
            let on = value == "on";
            match name {
                "autosave" => s.autosave = on,
                "fullscreen" => s.fullscreen = on,
                "inverted" => s.inverted = on,
                "playtest" => s.playtest = on,
                "chompy" => s.chompy = value != "off",
                "button" | "shortcut" => s.binds.read(name, value),
                "look_speed" => {
                    if let Some(v) = value.parse::<f32>().ok().filter(|v| v.is_finite()) {
                        s.look_speed = v.clamp(Self::SPEEDS[0], Self::SPEEDS[8]);
                    }
                }
                _ => {}
            }
        }
        s
    }

    fn print(&self) -> String {
        let word = |on| if on { "on" } else { "off" };
        format!(
            "autosave {}\nfullscreen {}\nlook_speed {}\ninverted {}\nplaytest {}\nchompy {}\n{}{}",
            word(self.autosave), word(self.fullscreen), self.look_speed, word(self.inverted), word(self.playtest), word(self.chompy), self.keys.write(), self.binds.write(),
        )
    }

    /// One notch slower or faster, stopping at the ends.
    pub fn turn_speed(&mut self, faster: bool) {
        let now = self.look_speed;
        let next = if faster {
            Self::SPEEDS.into_iter().find(|v| *v > now + 0.01)
        } else {
            Self::SPEEDS.into_iter().rev().find(|v| *v < now - 0.01)
        };
        self.look_speed = next.unwrap_or(now);
    }

    /// A movement of the mouse or stick as the view should take it.
    pub fn look(&self, motion: Vec2) -> Vec2 {
        motion * self.look_speed * Vec2::new(1.0, if self.inverted { -1.0 } else { 1.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::keyboard::KeyCode;

    #[test]
    fn settings_come_back_and_survive_nonsense() {
        let dir = std::env::temp_dir().join(format!("tango-settings-{}", std::process::id()));
        let slot = Slot::new(dir.clone());
        assert_eq!(Settings::read(&slot), Settings::default());
        let mut mine = Settings { autosave: true, fullscreen: true, look_speed: 1.0, inverted: true, playtest: true, chompy: false, ..Default::default() };
        assert!(mine.keys.put(KeyCode::F6, KeyCode::Backquote) && mine.keys.put(KeyCode::KeyR, KeyCode::KeyE));
        mine.binds.put(crate::osd::Tool::Lamps, crate::osd::Slot::Pad(crate::pad::Btn::Rb));
        mine.binds.put(crate::osd::Tool::Blower, crate::osd::Slot::Key(KeyCode::KeyL));
        mine.turn_speed(true);
        mine.write(&slot).unwrap();
        assert_eq!(Settings::read(&slot), mine);
        assert_eq!(mine.look(Vec2::ONE), Vec2::new(1.25, -1.25));
        for _ in 0..20 { mine.turn_speed(false); }
        assert_eq!(mine.look_speed, 0.25);
        assert_eq!(Settings::parse("look_speed NaN\nautosave\n\nwings on\nbutton A lamps\nbutton Rb wings\nshortcut L panel3\nshortcut\nlook_speed"), Settings::default());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
