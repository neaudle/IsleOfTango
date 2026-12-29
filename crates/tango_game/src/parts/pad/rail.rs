// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The D-pad is a hand on the rover's switches: left and right move along
//! them, up and down throw the one it rests on. The row holds what this
//! rover has on it right now, so a winch brings its lever along and a
//! button never has to be learned for it.
//!
//! To put something new on the row: name it here, say when it is there
//! (`fitted`), what its two ways are called (`ways`) and what each does
//! (`throw`).

use super::Act;
use crate::{CamMode, Play};
use bevy::prelude::*;
use tango_core::panel::Lead;
use tango_core::rover::DriveMode;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Switch {
    /// Lever the rover back onto its wheels.
    Right,
    #[default]
    Drive,
    /// Holding a speed, while the shoulders are busy with a gear lever.
    Speed,
    Tyres,
    Lamps,
    Sign,
    Winch,
    Hitch,
    Spanners,
    Time,
    Wiper,
    Zoom,
    Log,
    Chart,
    Cinema,
    Fly,
    Tow,
    /// The switch the driver has wired to this hole of the panel.
    Panel(u8),
}

/// In the order they stand along the row. It goes round at the ends.
const ROW: [Switch; 21] = [
    Switch::Right, Switch::Drive, Switch::Speed, Switch::Tyres, Switch::Lamps,
    Switch::Panel(0), Switch::Panel(1), Switch::Panel(2), Switch::Panel(3), Switch::Sign, Switch::Winch,
    Switch::Hitch, Switch::Spanners, Switch::Time, Switch::Wiper, Switch::Zoom,
    Switch::Log, Switch::Chart, Switch::Cinema, Switch::Fly, Switch::Tow,
];

impl Switch {
    /// What it is lettered with: a panel switch goes by what is wired to it.
    pub fn label(self, play: &Play) -> String {
        match self {
            Switch::Panel(hole) => crate::hud::switch_label(&play.game, hole as usize),
            _ => self.name().to_owned(),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Switch::Panel(_) => "PANEL",
            Switch::Right => "GET UP",
            Switch::Drive => "DRIVE",
            Switch::Speed => "SPEED",
            Switch::Tyres => "TYRES",
            Switch::Lamps => "LAMPS",
            Switch::Sign => "SIGN",
            Switch::Winch => "WINCH",
            Switch::Hitch => "HITCH",
            Switch::Spanners => "SPANNERS",
            Switch::Time => "WAIT",
            Switch::Wiper => "LENS",
            Switch::Zoom => "ZOOM",
            Switch::Log => "LOGBOOK",
            Switch::Chart => "MINI MAP",
            Switch::Cinema => "CINEMA TANGO",
            Switch::Fly => "FREE CAM",
            Switch::Tow => "TOW",
        }
    }

    /// What up and down do. Empty where that way does nothing.
    pub fn ways(self, play: &Play) -> (&'static str, &'static str) {
        match self {
            Switch::Right => ("hold", ""),
            Switch::Drive => match play.game.rover.drive.mode {
                DriveMode::Crawl => ("normal", ""),
                DriveMode::Normal => ("boost", "crawl"),
                DriveMode::Boost => ("", "normal"),
            },
            Switch::Speed if play.cruise.is_some() => ("faster", "slower"),
            Switch::Speed => ("hold", ""),
            Switch::Tyres => ("road", "soft"),
            Switch::Lamps | Switch::Panel(_) => ("on", "off"),
            Switch::Sign => ("next", "back"),
            Switch::Winch if play.game.winch.stowed() => ("throw", ""),
            Switch::Winch => ("in", "out"),
            Switch::Hitch if play.game.towing().is_some() => ("", "let go"),
            Switch::Hitch => ("hitch", ""),
            Switch::Spanners => ("take down", ""),
            Switch::Time => ("pass time", "stop"),
            Switch::Wiper => ("wipe", "damping"),
            Switch::Zoom => ("in", "out"),
            Switch::Log | Switch::Cinema | Switch::Fly => ("open", ""),
            Switch::Chart => ("show", "hide"),
            Switch::Tow => ("hold to call", ""),
        }
    }

    fn fitted(self, play: &Play) -> bool {
        let game = &play.game;
        match self {
            Switch::Right => game.rover.tipped(),
            Switch::Sign => game.kit.has(tango_core::kit::Fitting::Screen),
            Switch::Winch => game.kit.has(tango_core::kit::Fitting::Winch),
            Switch::Hitch => game.towing().is_some() || tango_core::wagon::Hitch::in_reach(&game.rover, &game.items).is_some(),
            Switch::Speed => play.shifts(),
            Switch::Tyres => game.rover.spec.pump,
            Switch::Spanners => game.at_post(),
            Switch::Time => game.parked(),
            Switch::Wiper => play.cam == CamMode::Mount && play.assist.is_none(),
            Switch::Zoom => play.assist.is_none(),
            // One that only repeats a switch already on the row is left out.
            Switch::Panel(hole) => {
                let wired = game.panel.holes.get(hole as usize).map_or(&[][..], Vec::as_slice);
                game.switch_on(hole as usize).is_some() && (wired.len() > 1 || matches!(wired, [Lead::Blower | Lead::Lock]))
            }
            _ => true,
        }
    }

    /// Throw it. The drive, the valve and the lamps have a place for each
    /// way, so throwing one where it already stands does nothing.
    pub(super) fn throw(self, play: &mut Play, up: bool) -> Act {
        let key = |on: bool, code: KeyCode| if on { Act::Key(code) } else { Act::None };
        match self {
            Switch::Right => key(up, KeyCode::KeyT),
            Switch::Speed if play.cruise.is_some() => Act::Key(if up { KeyCode::Equal } else { KeyCode::Minus }),
            Switch::Speed => key(up, KeyCode::ShiftLeft),
            Switch::Drive | Switch::Tyres | Switch::Lamps => {
                use crate::switchbox::Control;
                let control = match self {
                    Switch::Drive => Control::Drive,
                    Switch::Tyres => Control::Tyres,
                    _ => Control::Lamps,
                };
                control.step(&mut play.game, up);
                Act::None
            }
            Switch::Sign => Act::Key(if up { KeyCode::KeyE } else { KeyCode::KeyG }),
            Switch::Winch => Act::Key(if up { KeyCode::Digit2 } else { KeyCode::Digit3 }),
            Switch::Hitch => key(up != play.game.towing().is_some(), KeyCode::Enter),
            Switch::Spanners => key(up, KeyCode::KeyU),
            Switch::Time => {
                play.pad.passing = up;
                Act::None
            }
            Switch::Wiper => Act::Key(if up { KeyCode::KeyK } else { KeyCode::KeyJ }),
            Switch::Zoom => Act::Zoom(if up { 1.0 } else { -1.0 }),
            Switch::Log => key(up, KeyCode::KeyL),
            Switch::Chart => {
                if play.minimap != up {
                    play.toggle_minimap();
                }
                Act::None
            }
            Switch::Cinema => key(up, KeyCode::KeyN),
            Switch::Fly => key(up, KeyCode::KeyC),
            Switch::Tow => key(up, KeyCode::Backspace),
            Switch::Panel(hole) => {
                play.game.throw_switch(hole as usize, up);
                Act::None
            }
        }
    }
}

/// The switches there are to reach right now, in order.
pub fn row(play: &Play) -> Vec<Switch> {
    ROW.into_iter().filter(|s| s.fitted(play)).collect()
}

/// Move the hand along by one, round the end if need be.
pub(super) fn slide(play: &mut Play, by: i32) {
    let row = row(play);
    let at = row.iter().position(|s| *s == play.pad.switch).unwrap_or(0) as i32;
    play.pad.switch = row[(at + by).rem_euclid(row.len() as i32) as usize];
}
