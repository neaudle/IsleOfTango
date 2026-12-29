// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::truck::Truck;
use crate::world::World;

pub type State = Option<Truck>;
pub(super) type Saved = Option<crate::truck::Saved>;

pub(in crate::game) fn new(world: &World, clock: f64) -> State {
    Truck::new(world, clock)
}

pub(super) fn save(truck: &State) -> Saved {
    truck.as_ref().map(Truck::save)
}

// Before there was a truck, it was wherever the hour would have had it.
pub(super) fn load(world: &World, clock: f64, saved: Saved, _: &Remap) -> State {
    let mut truck = new(world, clock);
    if let (Some(truck), Some(saved)) = (&mut truck, saved) {
        truck.restore(world, clock, saved);
    }
    truck
}
