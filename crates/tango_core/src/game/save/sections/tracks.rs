// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::marks::{ChunkSave, Maker};
use crate::world::World;

pub use crate::game::tracks::Tracks as State;

pub(super) type Saved = Vec<ChunkSave>;

pub(in crate::game) fn new(world: &World, _: f64) -> State {
    world.marks.clear();
    State::new(world)
}

pub(super) fn save(tracks: &State) -> Saved {
    tracks.marks.save()
}

pub(super) fn load(world: &World, clock: f64, mut saved: Saved, now: &Remap) -> State {
    for chunk in &mut saved {
        chunk.passes.retain_mut(|pass| match &mut pass.who {
            Maker::Person(i) => match now.people.get(*i) {
                Some(today) => {
                    *i = today;
                    true
                }
                None => false,
            },
            _ => true,
        });
    }
    world.marks.load(clock, &saved);
    State::new(world)
}
