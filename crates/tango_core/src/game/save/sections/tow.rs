// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::world::World;

pub use crate::tow::Tow as State;

// Keep reading and writing the original tag or null. Only a hook that
// still needs to clear the ring after release needs an extra state.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub(super) enum Hook {
    Hitched(String),
    Released { spent: bool },
}

pub(super) type Saved = Option<Hook>;

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    State::default()
}

pub(super) fn save(tow: &State) -> Saved {
    if tow.spent {
        Some(Hook::Released { spent: true })
    } else {
        tow.tag.clone().map(Hook::Hitched)
    }
}

pub(super) fn load(_: &World, _: f64, saved: Saved, _: &Remap) -> State {
    let mut tow = State::default();
    match saved {
        Some(Hook::Hitched(tag)) => tow.tag = Some(tag),
        Some(Hook::Released { spent }) => tow.spent = spent,
        None => {}
    }
    tow
}
