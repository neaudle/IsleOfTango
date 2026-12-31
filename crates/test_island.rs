// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One terrain build per test binary. Use shared_island() for reading,
//! new_world() for changing water or tracks without a game.
use std::sync::{Arc, OnceLock};
use tango_core::{game::Game, glam::Vec2, island, world::World};

pub fn shared_island() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

pub fn new_world() -> World {
    shared_island().apart()
}

/// Game::in_world takes its own copy of the mutable parts of the island.
pub fn game_at(at: Vec2, heading: f32) -> Game {
    Game::in_world(shared_island(), at, heading)
}

pub fn new_game() -> Game {
    game_at(island::START, island::START_HEADING)
}
