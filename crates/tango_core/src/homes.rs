// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What sort of house each one is: its roof, its walls and its paint. The
//! view builds it from this, and the cameras keep out of the same roof.
//!
//! Saltgrass has steep painted board houses and the round tin huts the
//! garrison left behind. On the other island they are stone, with turf on top.

use crate::noise::mix;
use crate::world::{Look, Obstacle, World};
use glam::{Vec2, Vec3, Vec3Swizzles};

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
    /// A thick mound of living turf, the ends of it hipped, roped down.
    Turf,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Walls {
    /// Boards laid along the wall.
    Boards,
    /// Boards stood on end.
    Upright,
    /// Field stone, laid dry.
    Stone,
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
const STONE: u32 = 0x8d8a80;

/// How far the eaves come out past the walls, across the front and front to back.
pub const EAVES: Vec2 = Vec2::new(0.38, 0.42);

impl Home {
    pub fn of(world: &World, ob: &Obstacle) -> Home {
        let r = |salt: u32| world.scatter(ob.centre.x as i32, ob.centre.z as i32, 500 + salt);
        let pick = |salt: u32, from: &[u32]| from[(r(salt) * from.len() as f32) as usize % from.len()];
        let roof = match r(110) {
            n if n < 0.5 => Roof::Gable,
            n if n < 0.68 => Roof::Long,
            n if n < 0.86 => Roof::Saltbox,
            _ => Roof::Round,
        };
        let (hx, hz) = (ob.half.x, ob.half.z);
        let stone = ob.centre.z > crate::island::sound::SHORE;
        let roof = if stone { Roof::Turf } else { roof };
        let rise = match roof {
            Roof::Turf => hz * mix(0.62, 0.72, r(6)),
            Roof::Gable => hx * mix(0.78, 1.05, r(6)),
            Roof::Long => hz * mix(0.7, 0.95, r(6)),
            Roof::Saltbox => hz * mix(0.8, 1.0, r(6)),
            Roof::Round => hx * mix(0.62, 0.74, r(6)),
        };
        let walls = if stone { Walls::Stone } else if r(111) < 0.4 { Walls::Upright } else { Walls::Boards };
        let paint = HARBOUR[(ob.tint as usize * 4 + (r(1) * 2.0) as usize) % HARBOUR.len()];
        let skirt = if stone || r(113) < 0.3 { Skirt::Stone } else { Skirt::Boarded };
        let skirting = [PALE, 0x4a4f50, 0x8f897c, 0x4d7f94][(r(114) * 4.0) as usize % 4];
        let tin = match roof {
            Roof::Turf => 0x7d9150,
            Roof::Round => [0x8f989b, 0x7f8a80, 0x6f7f86][(r(3) * 3.0) as usize % 3],
            _ => pick(3, &HARBOUR_TIN),
        };
        // Next to no paint gets over the sound. What does goes round the windows.
        let trim = if stone { paint } else { PALE };
        Home { roof, rise, walls, paint: if stone { STONE } else { paint }, skirt, skirting, tin, trim }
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
            Roof::Turf => {
                let q = (p / half).abs();
                self.rise * (1.0 - q.x.powi(5)).min(1.0 - q.y.powf(1.7))
            }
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
            (Roof::Turf, _) => "A stone house with a field for a roof",
            (Roof::Round, _) => "A garrison hut, made over into a house",
            (Roof::Saltbox, _) => "A board house with its back to the weather",
            (_, Walls::Upright) => "A house of upright boards under a tin roof",
            _ => "A board house under a tin roof",
        }
    }
}

/// From the floor to the eaves, m.
pub const TALL: f32 = 3.0;
/// When a house with somebody in it has its lamps lit, if it is dark, minutes of the day.
pub const LAMPS: std::ops::Range<f32> = 330.0..1410.0;
/// How far along the front wall its windows are, as a share of half of it.
const PANE: f32 = 0.6;

/// A window: which wall, how far along it from the middle, how high its
/// middle is off the floor, and how big the glass is.
#[derive(Clone, Copy, Debug)]
pub struct Pane {
    /// Out of the house through it, in the house's own frame.
    pub out: Vec3,
    pub along: f32,
    pub y: f32,
    pub size: Vec2,
}

/// The windows of a house.
pub fn panes(ob: &Obstacle) -> [Pane; 7] {
    let h = ob.half;
    let pane = |out, along, size: Vec2| Pane { out, along, y: 2.16 - size.y * 0.5, size };
    let (front, side) = (Vec2::new(1.3, 1.36), Vec2::new(0.9, 1.1));
    [
        pane(Vec3::Z, -PANE * h.x, front),
        pane(Vec3::Z, PANE * h.x, front),
        pane(Vec3::X, -0.45 * h.z, side),
        pane(Vec3::X, 0.45 * h.z, side),
        pane(Vec3::NEG_X, -0.45 * h.z, side),
        pane(Vec3::NEG_X, 0.45 * h.z, side),
        // Over the kitchen counter, so it is wide and high.
        pane(Vec3::NEG_Z, -0.5 * h.x, Vec2::new(1.1, 0.7)),
    ]
}

impl Pane {
    /// The middle of the glass, off the middle of the house's floor.
    pub fn centre(&self, half: Vec3) -> Vec3 {
        if self.out.x == 0.0 { Vec3::new(self.along, self.y, self.out.z * half.z) } else { Vec3::new(self.out.x * half.x, self.y, self.along) }
    }
}

/// The height of a house's floor.
pub fn floor(ob: &Obstacle) -> f32 {
    ob.centre.y + ob.half.y - TALL
}

/// A spot in the house's own frame, `y` above its floor, out in the world.
pub fn out(ob: &Obstacle, at: Vec2, y: f32) -> Vec3 {
    let d = ob.dir_to_world(Vec3::new(at.x, 0.0, at.y));
    Vec3::new(ob.centre.x + d.x, floor(ob) + y, ob.centre.z + d.z)
}

/// Where the flue goes up through a house, in its own frame.
pub fn stove(ob: &Obstacle) -> Vec2 {
    Vec2::new(0.42 * ob.half.x, -0.4 * ob.half.z)
}

/// The front step of a house, just outside the door.
pub fn doorstep(ob: &Obstacle) -> Vec2 {
    ob.centre.xz() + ob.dir_to_world(Vec3::Z).xz() * (ob.half.z + 0.9)
}

/// Which house has its front step here, if it is a house and not a bunker
/// or a boat.
pub fn house_at(world: &World, door: Vec2) -> Option<usize> {
    world.obstacles.iter().position(|o| o.look == Look::House && doorstep(o).distance(door) < 0.6)
}
