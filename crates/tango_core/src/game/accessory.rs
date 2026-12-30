// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Each receiver listens to one fitted switch. A pulse may reach several
//! parts at once. Local automation and power feeds remain independent.

use super::Game;
use crate::loom::Wire;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Switch {
    Lamps,
    Tyres,
    Blower,
}

impl Switch {
    pub const ALL: [Self; 3] = [Self::Lamps, Self::Tyres, Self::Blower];

    pub fn name(self) -> &'static str {
        match self {
            Self::Lamps => "LAMPS",
            Self::Tyres => "TYRES",
            Self::Blower => "BLOWER",
        }
    }

    pub fn fitted(self, game: &Game) -> bool {
        game.wire_live(match self {
            Self::Lamps => Wire::Lamps,
            Self::Tyres => Wire::Pump,
            Self::Blower => Wire::Blower,
        })
    }

    pub fn input(self, game: &Game) -> Option<Self> {
        match self {
            Self::Lamps => game.panel.lamp_input,
            Self::Tyres => game.panel.tyre_input,
            Self::Blower => game.panel.blower_input,
        }
    }

    pub fn patch(self, game: &mut Game, forward: bool) {
        let choices: Vec<_> = Self::ALL.into_iter().filter(|s| s.fitted(game)).map(Some)
            .chain([None]).collect();
        let index = choices.iter().position(|s| *s == self.input(game));
        let next = match index {
            None => choices.len() - 1,
            Some(i) if forward => (i + 1) % choices.len(),
            Some(i) => (i + choices.len() - 1) % choices.len(),
        };
        match self {
            Self::Lamps => game.panel.lamp_input = choices[next],
            Self::Tyres => game.panel.tyre_input = choices[next],
            Self::Blower => game.panel.blower_input = choices[next],
        }
    }

    pub fn reaches(self, game: &Game, part: Self) -> bool {
        self.fitted(game) && part.fitted(game) && part.input(game) == Some(self)
    }

    /// None is a tap. A direction instead moves one detent toward off or on.
    pub fn send(self, game: &mut Game, direction: Option<bool>) {
        for part in Self::ALL {
            if !self.reaches(game, part) { continue; }
            match part {
                Self::Lamps => {
                    if direction != Some(game.lights_asked()) { game.toggle_lights(); }
                }
                Self::Tyres => {
                    if direction != Some(!game.rover.tyres.soft) { game.rover.tyres.toggle(); }
                }
                Self::Blower => {
                    game.panel.fan = detent(game.panel.fan, direction);
                }
            }
        }
    }
}

pub fn detent(current: Option<bool>, direction: Option<bool>) -> Option<bool> {
    match direction {
        Some(up) if current == Some(!up) => None,
        Some(up) => Some(up),
        None => match current {
            None => Some(true),
            Some(true) => Some(false),
            Some(false) => None,
        },
    }
}
