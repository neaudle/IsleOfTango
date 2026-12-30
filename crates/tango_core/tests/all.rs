// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Every check on the game core, as one program. They run side by side and
//! share one generated island, so the whole lot takes about as long as the
//! slowest of them. Run one file's worth with `cargo test tides::`.

use std::sync::{Arc, OnceLock};
use tango_core::game::Game;
use tango_core::world::World;

mod anchor;
mod axle;
mod balance;
mod belts;
mod bench;
mod blower;
mod bot;
mod bump;
mod burns;
mod cargo;
mod chompy;
mod drift;
mod drivetrain;
mod drone;
mod driving;
mod drowned;
mod enough;
mod ferry;
mod flock;
mod football;
mod frame;
mod gearing;
mod generator;
mod gesture;
mod gossip;
mod halls;
mod hearths;
mod inspect;
mod island;
mod kit;
mod land;
mod loom;
mod mounts;
mod neighbours;
mod notice;
mod pacing;
mod panel;
mod passage;
mod paving;
mod people;
mod plots;
mod power;
mod push;
mod roster;
mod runs;
mod saves;
mod sense;
mod scree;
mod setup;
mod shelves;
mod shopping;
mod sights;
mod skiff;
mod slack_tide;
mod spring;
mod stores;
mod telly;
mod tides;
mod towns;
mod tracks;
mod truck;
mod turns;
mod umbrellas;
mod wagon;
mod walls;
mod washer;
mod wear;
mod weather;
mod wild;
mod winch;
mod works;
mod young;

/// The island everybody plays on, made once. A `Game` on it has tides,
/// tracks and a ferry of its own (`World::apart`).
fn shared_island() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

/// A new game, as the player gets it.
fn new_game() -> Game {
    Game::in_world(shared_island(), tango_core::island::START, tango_core::island::START_HEADING)
}

/// The Tango TV dish has had its part, so Renn keeps an ordinary day
/// instead of waiting beside it.
fn mend_the_dish(game: &mut Game) {
    let e = &mut game.errands[tango_core::island::RELAY_ERRAND];
    (e.stage, e.known, e.progress) = (tango_core::people::Stage::Done, true, 1.0);
    (e.delivered, e.finished) = (Some(game.clock), Some(game.clock));
}

/// Wag the front wheels at whoever is by, as a driver would, and watch for
/// `seconds` from the first swing.
fn wiggle(game: &mut Game, seconds: f32) -> Vec<tango_core::game::Event> {
    let mut seen = Vec::new();
    for tick in 0..(seconds * 60.0) as usize {
        let input = tango_core::gesture::Gesture::Wiggle.hands(tick as f32 / 60.0).unwrap_or_default();
        game.tick(&input, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    seen
}

/// The same rover with its back wheels driven as well, for checks of what
/// four pulling wheels can do and not of the drive itself (`drivetrain.rs`).
fn all_wheels(mut game: Game) -> Game {
    game.kit.fitted.push("kit-rear".into());
    game
}

/// The short way of asking what is underfoot is the same ground: on a road,
/// a porch, the sands and the ferry as on the open hill.
#[test]
fn a_wheel_feels_the_ground_that_is_there() {
    let world = shared_island();
    let around = |at: tango_core::glam::Vec2| (0..400).map(move |k| at + tango_core::glam::Vec2::new((k % 20) as f32, (k / 20) as f32) * 1.7 - 16.0);
    let places = world.places.iter().map(|p| p.pos).chain(world.deck.iter().map(|d| d.centre())).chain(world.plots.all.iter().take(20).map(|p| p.centre));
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
