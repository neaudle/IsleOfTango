// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::flock::Flock;
use crate::game::DAY;
use crate::world::World;

pub type State = Option<Flock>;
pub(super) type Saved = Option<crate::flock::FlockSave>;

pub(in crate::game) fn new(world: &World, clock: f64) -> State {
    (!world.places.is_empty()).then(|| Flock::new(world, (clock.rem_euclid(DAY) / 60.0) as f32))
}

pub(super) fn save(flock: &State) -> Saved {
    flock.as_ref().map(Flock::save)
}

pub(super) fn load(world: &World, clock: f64, saved: Saved, _: &Remap) -> State {
    new(world, clock).map(|mut flock| {
        if let Some(was) = saved {
            flock.restore(world, &was);
        }
        flock
    })
}
