// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What it costs to let time go by with the rover parked: `cargo run
//! --release -p tango_core --example wait [HOURS [PEOPLE]]`, on land and
//! aboard the ferry, in ms of one core for each island hour.

use std::sync::Arc;
use std::time::Instant;
use tango_core::game::{DAY, Game, waiting::TURN};
use tango_core::rover::Controls;
use tango_core::world::World;
use tango_core::{island, people};

fn main() {
    let asked: Vec<f64> = std::env::args().skip(1).filter_map(|n| n.parse().ok()).collect();
    let hours = asked.first().copied().unwrap_or(1.0);
    let world = Arc::new(World::new(42));
    // One core each, side by side.
    std::thread::scope(|s| {
        for (name, hour, aboard) in [("depot, noon", 12.0, false), ("depot, night", 1.0, false), ("ferry, 06:30", 6.5, true)] {
            let (world, asked) = (world.clone(), &asked);
            s.spawn(move || {
                let mut game = Game::in_world(world, island::START, island::START_HEADING);
                if let Some(&n) = asked.get(1) {
                    people::crowd::fill(&mut game, n as usize);
                }
                game.clock = 4.0 * DAY + hour * 3600.0;
                game.sail();
                if aboard {
                    let at = game.world.deck.as_ref().unwrap().centre();
                    game.place_rover(at, std::f32::consts::FRAC_PI_2);
                }
                for _ in 0..180 {
                    game.tick(&Controls::default(), 1.0 / 60.0);
                }
                let start = Instant::now();
                for _ in 0..(hours * 3600.0 / TURN) as u32 {
                    game.wait_turn();
                }
                let each = start.elapsed().as_secs_f64() * 1000.0 / hours;
                println!("{name}: {each:.0} ms an island hour, {} people, parked {}, aboard {}", game.people.len(), game.parked(), game.on_ferry());
            });
        }
    });
}
