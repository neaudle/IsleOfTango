// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use bevy::prelude::*;
use tango_core::{game::Game, rover::DriveMode};

#[derive(Clone, Copy, PartialEq)]
pub enum Control {
    Drive,
    Tyres,
    Lamps,
}

impl Control {
    // The same detents for a key tap, D-pad step or hand on the switch.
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
            Self::Tyres => game.rover.tyres.toggle(),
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

/// Coordinates in the moving switch box's own printed scale. The mouse
/// stays captured so letting go returns immediately to steering the view.
pub struct Hand {
    pub at: Vec2,
    grip: Option<(Control, Vec2, bool)>,
}

impl Default for Hand {
    fn default() -> Self {
        Self { at: Vec2::new(58.0, 56.0), grip: None }
    }
}

impl Hand {
    pub fn over(&self) -> Option<Control> {
        if let Some((control, ..)) = self.grip { return Some(control); }
        match self.at.x {
            8.0..=104.0 => Some(Control::Drive),
            174.0..=217.0 => Some(Control::Tyres),
            280.0..=324.0 => Some(Control::Lamps),
            _ => None,
        }
    }

    pub fn work(&mut self, game: &mut Game, delta: Vec2, mouse: &ButtonInput<MouseButton>) {
        self.at = (self.at + delta).clamp(Vec2::new(8.0, 12.0), Vec2::new(324.0, 110.0));
        // Some desktops report a control-click as a secondary click.
        let buttons = [MouseButton::Left, MouseButton::Right];
        if mouse.any_just_pressed(buttons) {
            self.grip = self.over().map(|c| (c, self.at, false));
        }
        if let Some((control, start, dragged)) = &mut self.grip {
            let drive = *control == Control::Drive;
            if drive {
                self.at.y = start.y;
            } else {
                self.at.x = start.x;
            }
            let travel = if drive { self.at.x - start.x } else { start.y - self.at.y };
            *dragged |= travel.abs() > 5.0;
            if *dragged || mouse.any_just_released(buttons) {
                if drive && (*dragged || start.y < 30.0 || (start.x - 58.0).abs() > 30.0) {
                    control.set(game, if self.at.x < 41.0 { -1 } else if self.at.x > 75.0 { 1 } else { 0 });
                } else if !drive && (*dragged || (start.y - 54.0).abs() > 27.0 && start.y < 100.0) {
                    control.set(game, if self.at.y < 54.0 { 1 } else { -1 });
                } else {
                    control.click(game);
                }
            }
        }
        if !mouse.any_pressed(buttons) { self.grip = None; }
    }
}
