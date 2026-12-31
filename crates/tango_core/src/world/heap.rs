// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Earth that was tipped and left. It slopes up from one end and stops short
//! at the other. Nobody has said what that would be good for.

use crate::noise::{noise, smoothstep};
use glam::Vec2;

/// How far the sides, and the short end, take to come down, m.
const SIDES: f32 = 1.5;
const SHORT: f32 = 0.6;
/// How far in and out its edges wander, and how lumpy the top is, m.
const RAGGED: f32 = 0.45;
const LUMPS: f32 = 0.045;

#[derive(Clone, Copy, Debug)]
pub struct Heap {
    /// The middle of the top edge.
    pub top: Vec2,
    /// Unit vector up the slope and out over that edge.
    pub way: Vec2,
    /// From the foot of the slope to the top edge, m.
    pub long: f32,
    /// Half the width of the top, m.
    pub half: f32,
    pub high: f32,
}

impl Heap {
    /// How much higher than the ground round it this spot is.
    pub fn rise(&self, p: Vec2) -> f32 {
        let d = p - self.top;
        let (on, aside) = (d.dot(self.way), d.dot(self.way.perp()));
        if on > SHORT + RAGGED || on < -self.long - RAGGED || aside.abs() > self.half + SIDES + RAGGED {
            return 0.0;
        }
        let wander = |along: f32, salt: u32| RAGGED * noise(along / 1.4, self.top.x, salt);
        // The edge itself is worn straight, near enough, where the barrows went.
        let edge = on + 0.4 * wander(aside, 71);
        let out = aside.abs() + wander(on + 9.0 * aside.signum(), 72);
        let along = (1.0 + edge.min(0.0) / self.long).max(0.0);
        let lumps = LUMPS * noise(p.x / 0.55, p.y / 0.55, 73) * along;
        (self.high * along.powf(1.6) + lumps).max(0.0) * (1.0 - smoothstep(self.half - 0.2, self.half + SIDES, out)) * (1.0 - smoothstep(-0.05, SHORT, edge))
    }

    /// Whether a spot is on it, or within `room` of it.
    pub fn holds(&self, p: Vec2, room: f32) -> bool {
        let d = p - self.top;
        let (on, aside) = (d.dot(self.way), d.dot(self.way.perp()).abs());
        on < SHORT + room && on > -self.long - room && aside < self.half + 0.6 * SIDES + room
    }
}
