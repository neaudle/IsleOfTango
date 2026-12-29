// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::world::World;
use serde::{Deserialize, Serialize};

/// Driver experience on this island. Only reminders that expire on their
/// own need exposure times. Keep them independent of display order.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub driven: f32,
    pub grabs: u8,
    pub drops: u8,
    pub fitted: bool,
    pub signed: bool,
    pub looked: bool,
    pub mapped: bool,
    /// Keyboard/mouse and controller have different speed controls, in that order.
    pub held_speed: [bool; 2],
    pub adjusted_speed: [bool; 2],
    pub drive_seconds: f32,
    pub sign_seconds: f32,
    pub look_seconds: f32,
    pub map_seconds: f32,
    /// Times the claw has been set into the island to haul on.
    pub bites: u8,
    pub bite_seconds: f32,
    /// Times a wagon has been hitched and let go, and time spent near one.
    pub hitched: u8,
    pub let_go: u8,
    pub hitch_seconds: f32,
    pub let_go_seconds: f32,
}

pub(super) type Saved = Option<State>;

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    State::default()
}

pub(super) fn save(state: &State) -> Saved {
    Some(*state)
}

pub(super) fn load(_: &World, _: f64, saved: Saved, _: &Remap) -> State {
    // Preserve the old returning-driver behaviour only for pre-hint saves.
    saved.unwrap_or(State { driven: 1000.0, looked: true, mapped: true, grabs: 1, drops: 1, ..Default::default() })
}
