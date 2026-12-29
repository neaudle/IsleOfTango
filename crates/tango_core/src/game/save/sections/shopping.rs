// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::people::shopping::PurchaseSave;
use crate::world::World;
use std::collections::BTreeMap;

pub use crate::people::shopping::Shopping as State;

/// By the cabbage's tag: how far it has got.
pub(super) type Saved = BTreeMap<String, PurchaseSave>;

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    State::new()
}

pub(super) fn save(shopping: &State) -> Saved {
    shopping.save()
}

pub(super) fn load(_: &World, _: f64, saved: Saved, _: &Remap) -> State {
    let mut shopping = State::new();
    shopping.restore(&saved);
    shopping
}
