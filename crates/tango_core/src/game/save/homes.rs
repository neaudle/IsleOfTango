// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The game knows a house by its number among the obstacles, and that changes whenever scenery
//! is put in before it. A save keeps where each front door is as well.
use super::*;
use crate::world::Look;
use std::collections::BTreeMap;

#[derive(PartialEq, Serialize, Deserialize)]
pub(super) struct Addresses {
    doors: BTreeMap<usize, Vec2>,
}

impl Addresses {
    pub(super) fn of(world: &World) -> Self {
        let houses = world.obstacles.iter().enumerate().filter(|(_, o)| o.look == Look::House);
        Self { doors: houses.map(|(h, o)| (h, crate::homes::doorstep(o))).collect() }
    }

    /// What number each house has now, for those that are still there.
    pub(super) fn now(&self, world: &World) -> BTreeMap<usize, usize> {
        self.doors.iter().filter_map(|(&old, &door)| Some((old, crate::homes::house_at(world, door)?))).collect()
    }
}
