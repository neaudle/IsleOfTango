// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::world::World;

pub use crate::kit::Kit as State;
/// The tags of what is on the rover. A save from before fittings came off
/// has none of this, and its rover has everything on.
pub(super) type Saved = Option<Vec<String>>;

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    State::stock()
}

pub(super) fn save(kit: &State) -> Saved {
    Some(kit.fitted.clone())
}

pub(super) fn load(world: &World, clock: f64, saved: Saved, _: &Remap) -> State {
    let mut kit = new(world, clock);
    if let Some(fitted) = saved {
        // A fitting this build no longer has drops out of the list.
        kit.fitted = fitted.into_iter().filter(|t| crate::kit::tag_fitting(t).is_some()).collect();
    }
    kit
}
