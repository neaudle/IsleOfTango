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

// Printed coordinates shared with the console painter.
pub const BOX_OFFSET: Vec2 = Vec2::new(436.0, 50.0);
pub const SPEED_CENTER: Vec2 = Vec2::new(82.0, 92.0);
pub const SPEED_RADIUS: f32 = 64.0;

#[derive(Default)]
pub struct SpeedInput {
    pub toggle: bool,
    pub clicks: f32,
}

enum Grip {
    Speed { travel: f32, dragged: bool },
    Switch(Control, Vec2, bool),
}

/// Coordinates relative to the raised switch box. The mouse
/// stays captured so letting go returns immediately to steering the view.
pub struct Hand {
    pub at: Vec2,
    grip: Option<Grip>,
}

impl Default for Hand {
    fn default() -> Self {
        Self { at: Vec2::new(58.0, 56.0), grip: None }
    }
}

impl Hand {
    pub fn over(&self) -> Option<Control> {
        if let Some(Grip::Switch(control, ..)) = self.grip { return Some(control); }
        if self.at.y < 0.0 { return None; }
        match self.at.x {
            8.0..=104.0 => Some(Control::Drive),
            174.0..=217.0 => Some(Control::Tyres),
            280.0..=324.0 => Some(Control::Lamps),
            _ => None,
        }
    }

    pub fn on_speedometer(&self) -> bool {
        (self.at + BOX_OFFSET).distance(SPEED_CENTER) <= SPEED_RADIUS + 6.0
    }

    pub fn work(&mut self, game: &mut Game, delta: Vec2, mouse: &ButtonInput<MouseButton>) -> SpeedInput {
        let mut speed = SpeedInput::default();
        // Some desktops report a control-click as a secondary click.
        let buttons = [MouseButton::Left, MouseButton::Right];
        match &mut self.grip {
            None => {
                let top_left = SPEED_CENTER - BOX_OFFSET - Vec2::splat(SPEED_RADIUS + 4.0);
                self.at = (self.at + delta).clamp(top_left, Vec2::new(324.0, 110.0));
                if mouse.any_just_pressed(buttons) {
                    self.grip = if self.on_speedometer() {
                        Some(Grip::Speed { travel: 0.0, dragged: false })
                    } else {
                        self.over().map(|c| Grip::Switch(c, self.at, false))
                    };
                }
            }
            Some(Grip::Speed { travel, dragged }) => {
                // Keep the pointer on the dial even on a long stroke.
                *travel -= delta.y;
                speed.clicks = (*travel / 8.0).trunc();
                *travel -= speed.clicks * 8.0;
                *dragged |= speed.clicks != 0.0;
            }
            Some(Grip::Switch(..)) => self.at += delta,
        }
        if let Some(Grip::Speed { dragged, .. }) = self.grip {
            speed.toggle = !dragged && !mouse.any_pressed(buttons) && mouse.any_just_released(buttons);
        }
        if let Some(Grip::Switch(control, start, dragged)) = &mut self.grip {
            let drive = *control == Control::Drive;
            if drive {
                self.at.x = self.at.x.clamp(8.0, 324.0);
                self.at.y = start.y;
            } else {
                self.at.y = self.at.y.clamp(0.0, 110.0);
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
        speed
    }
}
