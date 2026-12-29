// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::gossip::{Gossip, News};
use crate::world::World;

pub type State = Gossip;
pub(super) type Saved = Vec<serde_json::Value>;

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    State::default()
}

pub(super) fn save(gossip: &State) -> Saved {
    gossip.news.iter().filter_map(|n| serde_json::to_value(n).ok()).collect()
}

// A story this build cannot follow, or about somebody who has gone, is
// one that people have stopped telling.
pub(super) fn load(_: &World, _: f64, saved: Saved, now: &Remap) -> State {
    let news = saved.into_iter().filter_map(|v| serde_json::from_value::<News>(v).ok()?.moved(now)).collect();
    State { news, ..State::default() }
}
