// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What sort of house each one is: its roof, its walls and its paint. The
//! view builds it from this, and the cameras keep out of the same roof.
//!
//! Saltgrass has steep painted board houses and the round tin huts the
//! garrison left behind.

use crate::noise::mix;
use crate::people::taproom;
use crate::world::{Obstacle, World};
use glam::Vec2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Roof {
    /// The ridge runs front to back, with a gable over the door.
    Gable,
    /// The ridge runs along the street, with a dormer over the door.
    Long,
    /// As `Long`, but the back slope runs on down lower than the front.
    Saltbox,
    /// A half-round of corrugated sheet.
    Round,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Walls {
    /// Boards laid along the wall.
    Boards,
    /// Boards stood on end.
    Upright,
}

/// What a house is walled in with between its floor and the ground.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Skirt {
    /// Upright boards, painted.
    Boarded,
    Stone,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Home {
    pub roof: Roof,
    /// The ridge over the top of the walls, m.
    pub rise: f32,
    pub walls: Walls,
    pub paint: u32,
    pub skirt: Skirt,
    pub skirting: u32,
    pub tin: u32,
    pub trim: u32,
}

/// The strong colours a small harbour buys by the drum.
const HARBOUR: [u32; 9] = [0xa63b30, 0x2f6fa8, 0x3b8a5a, 0xdba628, 0x1f807c, 0xd26a2c, 0x7b2d35, 0x6c8799, 0xd8cfb6];
const HARBOUR_TIN: [u32; 5] = [0x2c2e31, 0x8c3a2d, 0x3e5d4c, 0x8f989b, 0x33414f];
const PALE: u32 = 0xe9e4d6;

/// How far the eaves come out past the walls, across the front and front to back.
pub const EAVES: Vec2 = Vec2::new(0.38, 0.42);

impl Home {
    pub fn of(world: &World, ob: &Obstacle) -> Home {
        if taproom::is(ob) {
            // Dark green and pale, and wider than anything else on the road.
            return Home { roof: Roof::Long, rise: ob.half.z * 0.72, walls: Walls::Upright, paint: 0x2c5a48, skirt: Skirt::Stone, skirting: 0x4a4f50, tin: 0x33414f, trim: PALE };
        }
        let r = |salt: u32| world.scatter(ob.centre.x as i32, ob.centre.z as i32, 500 + salt);
        let pick = |salt: u32, from: &[u32]| from[(r(salt) * from.len() as f32) as usize % from.len()];
        let roof = match r(110) {
            n if n < 0.5 => Roof::Gable,
            n if n < 0.68 => Roof::Long,
            n if n < 0.86 => Roof::Saltbox,
            _ => Roof::Round,
        };
        let (hx, hz) = (ob.half.x, ob.half.z);
        let rise = match roof {
            Roof::Gable => hx * mix(0.78, 1.05, r(6)),
            Roof::Long => hz * mix(0.7, 0.95, r(6)),
            Roof::Saltbox => hz * mix(0.8, 1.0, r(6)),
            Roof::Round => hx * mix(0.62, 0.74, r(6)),
        };
        let walls = if r(111) < 0.4 { Walls::Upright } else { Walls::Boards };
        let paint = HARBOUR[(ob.tint as usize * 4 + (r(1) * 2.0) as usize) % HARBOUR.len()];
        let skirt = if r(113) < 0.3 { Skirt::Stone } else { Skirt::Boarded };
        let skirting = [PALE, 0x4a4f50, 0x8f897c, 0x4d7f94][(r(114) * 4.0) as usize % 4];
        let tin = match roof {
            Roof::Round => [0x8f989b, 0x7f8a80, 0x6f7f86][(r(3) * 3.0) as usize % 3],
            _ => pick(3, &HARBOUR_TIN),
        };
        Home { roof, rise, walls, paint, skirt, skirting, tin, trim: PALE }
    }

    /// Where the ridge of a saltbox is, front to back. The rest have theirs in the middle.
    pub fn ridge(&self, half: Vec2) -> f32 {
        if self.roof == Roof::Saltbox { half.y * 0.36 } else { 0.0 }
    }

    /// The top of the roof over a spot in the house's own frame, above the
    /// top of its walls. Less than nothing out under the eaves.
    pub fn over(&self, half: Vec2, p: Vec2) -> f32 {
        let across = 1.0 - p.x.abs() / half.x;
        match self.roof {
            Roof::Gable => self.rise * across,
            Roof::Round => self.rise * (1.0 - (p.x / half.x).powi(2)).max(0.0).sqrt(),
            Roof::Long | Roof::Saltbox => {
                let ridge = self.ridge(half);
                let run = if p.y > ridge { half.y - ridge } else { half.y + ridge };
                self.rise * (1.0 - (p.y - ridge).abs() / run)
            }
        }
    }

    /// What a passer-by would call it.
    pub fn called(&self) -> &'static str {
        match (self.roof, self.walls) {
            (Roof::Round, _) => "A garrison hut, made over into a house",
            (Roof::Saltbox, _) => "A board house with its back to the weather",
            (_, Walls::Upright) => "A house of upright boards under a tin roof",
            _ => "A board house under a tin roof",
        }
    }
}
