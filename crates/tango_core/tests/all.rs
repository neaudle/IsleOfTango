// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Every check on the game core, as one program. They run side by side and
//! share one generated island, so the whole lot takes about as long as the
//! slowest of them. Run one file's worth with `cargo test tides::`.

use std::sync::{Arc, OnceLock};
use tango_core::game::Game;
use tango_core::world::World;

mod asking;
mod atlas;
mod balance;
mod berries;
mod boats;
mod bump;
mod calls;
mod canopy;
mod cargo;
mod chompy;
mod driving;
mod football;
mod gesture;
mod halls;
mod hold;
mod island;
mod lakes;
mod lamps;
mod lifts;
mod land;
mod latch;
mod leaps;
mod lee;
mod sound;
mod moor;
mod nab;
mod neighbours;
mod news;
mod notice;
mod pacing;
mod parts;
mod pasts;
mod paving;
mod people;
mod plots;
mod push;
mod river;
mod room;
mod save;
mod siding;
mod simmer;

mod supper;
mod teacups;
mod tides;
mod tracks;
mod trailer;
mod tumble;
mod turns;
mod umbrellas;
mod waiting;
mod weather;
mod wild;
mod works;
mod yawns;

/// The island everybody plays on, made once. A `Game` on it has tides
/// and tracks of its own (`World::apart`).
fn shared_island() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

/// A new game, as the player gets it.
fn new_game() -> Game {
    Game::in_world(shared_island(), tango_core::island::START, tango_core::island::START_HEADING)
}

/// The short way of asking what is underfoot is the same ground: on a road,
/// a porch and the sands as on the open hill.
#[test]
fn a_wheel_feels_the_ground_that_is_there() {
    let world = shared_island();
    let around = |at: tango_core::glam::Vec2| (0..400).map(move |k| at + tango_core::glam::Vec2::new((k % 20) as f32, (k / 20) as f32) * 1.7 - 16.0);
    let places = world.places.iter().map(|p| p.pos).chain(world.plots.all.iter().take(20).map(|p| p.centre));
    for p in places.flat_map(around) {
        let g = world.ground(p.x, p.y);
        assert_eq!(world.footing(p.x, p.y), (g.hard, g.surface, g.worn), "at {p}");
    }
}

#[test]
fn every_file_in_this_folder_is_listed_above() {
    let list = include_str!("all.rs");
    for file in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests")).unwrap() {
        let file = file.unwrap().file_name().into_string().unwrap();
        if let Some(name) = file.strip_suffix(".rs").filter(|n| *n != "all") {
            assert!(list.contains(&format!("\nmod {name};")), "add `mod {name};` to tests/all.rs, or nothing in it runs");
        }
    }
}
