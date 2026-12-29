// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::people::kickabout::MatchSave;
use crate::world::World;
use std::collections::BTreeMap;

pub use crate::people::kickabout::Kickabouts as State;

/// By the ball's tag: today's score, and how long the ball has been gone.
pub(super) type Saved = BTreeMap<String, MatchSave>;

pub(in crate::game) fn new(world: &World, _: f64) -> State {
    State::new(world)
}

pub(super) fn save(kickabouts: &State) -> Saved {
    kickabouts.save()
}

pub(super) fn load(world: &World, _: f64, saved: Saved, _: &Remap) -> State {
    let mut kickabouts = State::new(world);
    kickabouts.restore(&saved);
    kickabouts
}
