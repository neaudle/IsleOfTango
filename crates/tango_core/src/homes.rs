// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What sort of house each one is: its roof, its walls and its paint. The
//! view builds it from this, the cameras keep out of the same roof, and the
//! map and the inspection card say the same thing.
//!
//! The settlements build differently. Saltgrass has steep painted board
//! houses and the round tin huts the garrison left behind. Ramsfold keeps
//! its roofs low out of the wind, and its walls are limewash, tar and bare wood.
//! Stavewick has all the timber it wants and no wind: tall narrow gables to the
//! road, boarded upright and painted so as to be seen through spruce.

use crate::island::Town;
use crate::noise::mix;
use crate::people::taproom;
use crate::world::{Obstacle, World};
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Roof {
    /// The ridge runs front to back, with a gable over the door.
    Gable,
    /// The ridge runs along the street, with a dormer over the door.
    Long,
    /// As `Long`, but the back slope runs on down lower than the front.
    Saltbox,
    /// Four slopes, and no gable for the wind to push on.
    Hipped,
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
/// Limewash, tar, bare board and the one red everybody has some of.
const FOLD: [u32; 6] = [0xe4dfd0, 0x3a3733, 0x8f897c, 0xd9d0b8, 0x7a3a30, 0x9a8f7d];
const FOLD_TIN: [u32; 3] = [0x9c3b2e, 0x8f989b, 0x7d4a38];
/// Whatever shows up against dark trees.
const STAVE: [u32; 7] = [0xb8322a, 0xe0a92e, 0x2a78a8, 0xd4642a, 0x3f9a8c, 0xc9ccc0, 0x8a3f5c];
const STAVE_TIN: [u32; 2] = [0x26292c, 0x34383a];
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
        let town = Town::at(ob.centre.xz());
        let (fold, stave) = (town == Town::Ramsfold, town == Town::Stavewick);
        let roof = match (fold, r(110)) {
            _ if stave => Roof::Gable,
            (false, n) if n < 0.36 => Roof::Gable,
            (false, n) if n < 0.6 => Roof::Long,
            (false, n) if n < 0.8 => Roof::Saltbox,
            (false, _) => Roof::Round,
            (true, n) if n < 0.42 => Roof::Long,
            (true, n) if n < 0.8 => Roof::Hipped,
            (true, _) => Roof::Gable,
        };
        let (hx, hz) = (ob.half.x, ob.half.z);
        let rise = match roof {
            Roof::Gable => hx * mix(0.78, 1.05, r(6)) * if fold { 0.62 } else if stave { 1.3 } else { 1.0 },
            Roof::Long => hz * mix(0.7, 0.95, r(6)) * if fold { 0.72 } else { 1.0 },
            Roof::Saltbox => hz * mix(0.8, 1.0, r(6)),
            Roof::Hipped => hz * mix(0.55, 0.7, r(6)),
            Roof::Round => hx * mix(0.62, 0.74, r(6)),
        };
        let walls = if r(111) < if stave { 1.0 } else if fold { 0.7 } else { 0.4 } { Walls::Upright } else { Walls::Boards };
        let paint = if stave { STAVE[(ob.tint as usize * 5 + (r(1) * 2.0) as usize) % STAVE.len()] } else if fold { pick(112, &FOLD) } else { HARBOUR[(ob.tint as usize * 4 + (r(1) * 2.0) as usize) % HARBOUR.len()] };
        let skirt = if r(113) < if fold { 0.8 } else { 0.3 } { Skirt::Stone } else { Skirt::Boarded };
        let skirting = [PALE, 0x4a4f50, 0x8f897c, 0x4d7f94][(r(114) * 4.0) as usize % 4];
        let tin = match roof {
            Roof::Round => [0x8f989b, 0x7f8a80, 0x6f7f86][(r(3) * 3.0) as usize % 3],
            _ if stave => pick(3, &STAVE_TIN),
            _ if fold => pick(3, &FOLD_TIN),
            _ => pick(3, &HARBOUR_TIN),
        };
        // White boards want an edge you can see.
        let trim = if fold && matches!(paint, 0xe4dfd0 | 0xd9d0b8) { 0x44564f } else { PALE };
        Home { roof, rise, walls, paint, skirt, skirting, tin, trim }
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
            Roof::Hipped => self.rise * (1.0 - p.y.abs() / half.y).min((half.x - p.x.abs()) / half.y),
        }
    }

    /// What a passer-by would call it.
    pub fn called(&self) -> &'static str {
        match (self.roof, self.walls) {
            (Roof::Round, _) => "A garrison hut, made over into a house",
            (Roof::Saltbox, _) => "A board house with its back to the weather",
            (Roof::Hipped, _) => "A low house with nothing for the wind to get hold of",
            (_, Walls::Upright) => "A house of upright boards under a tin roof",
            _ => "A board house under a tin roof",
        }
    }
}
