// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Staying with somebody. A guest's `door` and `house` are their host's, so everything that
//! goes by where people live goes for them too: they come in out of the rain there, hear
//! what the house has heard, and go to see what there is to see near by.

use super::*;

/// Where somebody lives who is staying somewhere else.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Guest {
    door: Vec2,
    house: Option<usize>,
    /// Since when they have been away, on the island clock.
    pub since: f64,
}

impl Guest {
    pub fn door(&self) -> Vec2 {
        self.door
    }
}

impl Resident {
    /// Their own house, wherever they are staying.
    pub fn lives_at(&self) -> Option<usize> {
        self.guest.map_or(self.house, |g| g.house)
    }

    /// Out of their own door, and round to somebody else's on foot.
    pub(crate) fn set_off_to(&mut self, world: &World, door: Vec2, house: usize, clock: f64) {
        self.come_out(world);
        self.stay_with(door, Some(house), clock);
    }

    /// Out of there again, and home.
    pub(crate) fn set_off_home(&mut self, world: &World) {
        self.come_out(world);
        self.go_back();
    }

    /// From now on this is where they go in.
    pub(crate) fn stay_with(&mut self, door: Vec2, house: Option<usize>, clock: f64) {
        self.guest = self.guest.or(Some(Guest { door: self.door, house: self.house, since: clock }));
        (self.door, self.house) = (door, house);
        self.target = None;
        self.path.clear();
    }

    /// Their own bed again.
    pub(crate) fn go_back(&mut self) {
        let Some(home) = self.guest.take() else { return };
        (self.door, self.house) = (home.door, home.house);
        self.target = None;
        self.path.clear();
    }
}
