// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use bevy::prelude::KeyCode;
use tango_core::{game::Game, rover::DriveMode};

/// The keys for the holes of the driver's own panel, in order.
pub const PANEL_KEYS: [KeyCode; 4] = [KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7];

#[derive(Clone, Copy, PartialEq)]
pub enum Control {
    Drive,
    Tyres,
    Lamps,
}

impl Control {
    // The same detents for a key tap or a D-pad step.
    pub fn position(self, game: &Game) -> i8 {
        match self {
            Self::Drive => match game.rover.drive.mode {
                DriveMode::Crawl => -1,
                DriveMode::Normal => 0,
                DriveMode::Boost => 1,
            },
            Self::Tyres => if game.rover.tyres.soft { -1 } else { 1 },
            Self::Lamps => if game.lights_asked() { 1 } else { -1 },
        }
    }

    fn set(self, game: &mut Game, to: i8) {
        if self.position(game) == to { return; }
        match self {
            Self::Drive => game.rover.drive.mode = match to {
                -1 => DriveMode::Crawl,
                0 => DriveMode::Normal,
                _ => DriveMode::Boost,
            },
            Self::Tyres if game.rover.spec.pump => game.rover.tyres.toggle(),
            Self::Tyres => {}
            Self::Lamps => game.toggle_lights(),
        }
    }

    pub fn step(self, game: &mut Game, up: bool) {
        let direction = if up { 1 } else { -1 };
        let to = if self == Self::Drive { (self.position(game) + direction).clamp(-1, 1) } else { direction };
        self.set(game, to);
    }

    pub fn click(self, game: &mut Game) {
        match self {
            Self::Drive => game.rover.drive.cycle(),
            _ => self.set(game, -self.position(game)),
        }
    }
}
