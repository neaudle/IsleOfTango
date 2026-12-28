// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Play a short stretch of the game with no window and print the save: a
//! drive from the depot down to the jetty, then the island left to itself.
//! The saves pinned under `tests/saves` were written this way by the game
//! as it stood at the time.
//!
//! `cargo run -p tango_core --example story -- [island hours afterwards]`

use tango_core::game::{Driver, Game};
use tango_core::rover::Controls;

fn main() {
    let hours: f64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(2.0);
    let mut game = Game::new(42);
    let jetty = game.world.places.iter().find(|p| p.name == tango_core::island::JETTY).unwrap().pos;
    let mut driver = Driver::to(&game.world, &game.rover, jetty, 3.0);
    for _ in 0..60 * 600 {
        if driver.arrived() {
            break;
        }
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
    }
    let until = game.clock + hours * 3600.0;
    while game.clock < until {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    println!("{}", game.save());
}
