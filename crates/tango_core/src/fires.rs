// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which houses have a fire in the stove, and the logs split for them.

use crate::game::{Game, TIME_RATE};
use crate::island;
use crate::people::{Act, Doing, Spot, heading_to, rooms};
use crate::world::{Look, Obstacle, World};
use glam::{Vec2, Vec3, Vec3Swizzles};

/// When fires are lit, minutes of the day.
const MORNING: std::ops::Range<f32> = 330.0..510.0;
const DUSK: std::ops::Range<f32> = 960.0..1410.0;
/// From the middle of the chopping block to whoever is at it, m.
const REACH: f32 = 0.95;
/// How long one log takes, s, and when in it the axe lands.
pub const STROKE: f32 = 3.2;
pub const LANDS: f32 = 1.5;

/// Where to stand to use the block beside a woodpile, if there is one.
pub(crate) fn chopping(world: &World, house: &Obstacle, pile: &Obstacle) -> Option<Spot> {
    let block = world.obstacles.iter().find(|o| o.look == Look::Block && o.centre.xz().distance(pile.centre.xz()) < 2.6)?;
    let across = pile.dir_to_world(Vec3::X).xz();
    let out = if (pile.centre - house.centre).xz().dot(across) < 0.0 { -across } else { across };
    let middle = block.centre.xz();
    let at = middle + out * REACH;
    let level = (world.height(at.x, at.y) - world.height(middle.x, middle.y)).abs() < 0.3;
    (level && world.dry(at.x, at.y) && island::clear_of_things(world, at, 0.42)).then(|| Spot { at, face: heading_to(-out), act: Act::Split })
}

/// The block somebody standing here with an axe is at.
pub fn block_at(world: &World, at: Vec2) -> Option<usize> {
    world.obstacles.iter().position(|o| o.look == Look::Block && o.centre.xz().distance(at) < REACH + 0.5)
}

/// How far into a stroke somebody with an axe is, s: the same for the arms,
/// the axe and what is on the block.
pub fn stroke(clock: f64, block: Vec2) -> f32 {
    (clock / TIME_RATE + block.x as f64 * 1.7).rem_euclid(STROKE as f64) as f32
}

/// How far down the axe is: 0 over their head, 1 in the block.
pub fn swing(t: f32) -> f32 {
    let ease = |k: f32| k * k * (3.0 - 2.0 * k);
    if t < 0.95 { 1.0 - ease(t / 0.95) } else { ((t - LANDS + 0.22) / 0.22).clamp(0.0, 1.0).powi(2) }
}

/// The top of a house's flue, where the smoke comes out.
pub fn flue(world: &World, house: usize) -> Vec3 {
    let ob = &world.obstacles[house];
    let at = rooms::Layout::of(ob).stove;
    let over = crate::homes::Home::of(world, ob).over(Vec2::new(ob.half.x, ob.half.z), at);
    ob.centre + ob.dir_to_world(Vec3::new(at.x, ob.half.y + over + 1.2, at.y))
}

impl Game {
    /// See which houses have a fire in: somebody home, at an hour or in
    /// weather that wants one.
    pub(crate) fn see_fires(&mut self) {
        let minute = self.minute_of_day();
        let hour = MORNING.contains(&minute) || DUSK.contains(&minute);
        let day = (MORNING.start..DUSK.end).contains(&minute);
        let wet = |house: usize| self.sky_at(self.world.obstacles[house].centre.xz()).rain > crate::weather::SHELTER;
        let homes = self.people.iter().filter(|p| p.doing == Doing::Indoors).filter_map(|p| p.under());
        self.lit = homes.filter(|&h| hour || day && wet(h)).collect();
    }
}
