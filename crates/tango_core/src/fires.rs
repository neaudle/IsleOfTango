// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which houses have a fire in the stove: what is by the wall for it is in
//! `woodpiles.rs`. A house with no woodpile burns something else.

use crate::game::Game;
use crate::people::{Doing, rooms};
use crate::world::World;
use glam::{Vec2, Vec3, Vec3Swizzles};

/// When fires are lit, minutes of the day.
const MORNING: std::ops::Range<f32> = 330.0..510.0;
const DUSK: std::ops::Range<f32> = 960.0..1410.0;
/// The top of a house's flue, where the smoke comes out.
pub fn flue(world: &World, house: usize) -> Vec3 {
    let ob = &world.obstacles[house];
    let at = rooms::Layout::of(ob).stove;
    let over = crate::homes::Home::of(world, ob).over(Vec2::new(ob.half.x, ob.half.z), at);
    ob.centre + ob.dir_to_world(Vec3::new(at.x, ob.half.y + over + 1.2, at.y))
}

impl Game {
    /// See which houses have a fire in: somebody home, at an hour or in
    /// weather that wants one, and something to burn.
    pub(crate) fn see_fires(&mut self) {
        let minute = self.minute_of_day();
        let hour = MORNING.contains(&minute) || DUSK.contains(&minute);
        let day = (MORNING.start..DUSK.end).contains(&minute);
        let wet = |house: usize| self.sky_at(self.world.obstacles[house].centre.xz()).rain > crate::weather::SHELTER;
        let homes = self.people.iter().filter(|p| p.doing == Doing::Indoors && p.guest.is_none()).filter_map(|p| p.house);
        self.lit = homes.filter(|&h| (hour || day && wet(h)) && !self.woodpiles.cold(h)).collect();
    }
}
