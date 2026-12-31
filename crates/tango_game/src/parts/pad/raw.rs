// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A controller as it stands in the hands: where the sticks, triggers and
//! buttons are, whatever make it is.

use bevy::math::Vec2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Btn {
    /// The bottom of the four, whatever is printed on it.
    A,
    B,
    /// The left of the four.
    X,
    Y,
    Lb,
    Rb,
    Menu,
    /// The small one on the other side of the middle.
    View,
    L3,
    R3,
    Up,
    Down,
    Left,
    Right,
    /// The triggers again, for the places that want a button.
    Lt,
    Rt,
}

impl Btn {
    pub const ALL: [Btn; 16] = {
        use Btn::*;
        [A, B, X, Y, Lb, Rb, Menu, View, L3, R3, Up, Down, Left, Right, Lt, Rt]
    };

    /// What is printed on it.
    pub fn name(self, family: Family) -> &'static str {
        const LETTERS: [&str; 16] = ["A", "B", "X", "Y", "LB", "RB", "MENU", "VIEW", "L3", "R3", "UP", "DOWN", "LEFT", "RIGHT", "LT", "RT"];
        const SONY: [&str; 16] = ["CROSS", "CIRCLE", "SQUARE", "TRIANGLE", "L1", "R1", "OPTIONS", "CREATE", "L3", "R3", "UP", "DOWN", "LEFT", "RIGHT", "L2", "R2"];
        match family {
            Family::Letters => LETTERS[self as usize],
            Family::Sony => SONY[self as usize],
        }
    }

    pub fn named(word: &str) -> Option<Btn> {
        Self::ALL.into_iter().find(|b| b.name(Family::Letters) == word)
    }

    fn bit(self) -> u16 {
        1 << self as u16
    }
}

/// What is printed on the four face buttons.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Family {
    #[default]
    Letters,
    Sony,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Raw {
    /// Right and down are positive.
    pub left: Vec2,
    pub right: Vec2,
    pub lt: f32,
    pub rt: f32,
    pub family: Family,
    /// A bit for each [`Btn`]: use `set` and `down`.
    pub buttons: u16,
}

impl Raw {
    pub fn set(&mut self, button: Btn, down: bool) {
        self.buttons = if down { self.buttons | button.bit() } else { self.buttons & !button.bit() };
    }

    pub fn down(&self, button: Btn) -> bool {
        self.buttons & button.bit() != 0
    }
}

/// A stick with the slack at its centre taken out, and small movements
/// made finer than large ones.
pub fn shaped(stick: Vec2, power: f32) -> Vec2 {
    const SLACK: f32 = 0.14;
    let push = stick.length();
    if push <= SLACK {
        return Vec2::ZERO;
    }
    stick / push * ((push.min(1.0) - SLACK) / (1.0 - SLACK)).powf(power)
}

/// The same for a trigger.
pub fn pulled(trigger: f32) -> f32 {
    const SLACK: f32 = 0.06;
    ((trigger - SLACK) / (0.97 - SLACK)).clamp(0.0, 1.0)
}
