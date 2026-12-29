// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Follow somebody to what they have to show, with no window, and print
//! where everybody is every few seconds.
//!
//! `cargo run -p tango_core --example lead -- [which sight, from 0]`

use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::rover::Controls;
use tango_core::weather::Sky;

fn main() {
    let which: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(0);
    let mut game = Game::new(42);
    game.force_sky(Some(Sky::FAIR));
    let sight = game.sights[which];
    let errand = &mut game.errands[sight.errand];
    errand.stage = tango_core::people::Stage::Done;
    errand.delivered = Some(game.clock);
    game.place_rover(game.people[sight.who].at() + Vec2::new(-3.0, 1.0), 0.0);
    for step in 0..60 * 240 {
        let her = game.people[sight.who].at();
        let gap = her - game.rover.pos.xz();
        // Stay on the beach once there; she goes home by herself.
        let input = if gap.length() < 4.5 || game.found[sight.place].is_some() {
            Controls::default()
        } else {
            let mut driver = Driver::creep(her - gap.normalize() * 3.5);
            driver.cruise = 2.4;
            driver.controls(&game.rover)
        };
        game.tick(&input, 1.0 / 60.0);
        game.events.clear();
        if step % 300 == 0 {
            let p = &game.people[sight.who];
            println!("{:>4} s  {:?}  at {:.0}, {:.0}  rover {:.1} m behind at {:.1} m/s, {:.0} m to go", step / 60, p.doing, her.x, her.y, gap.length(), game.rover.speed(), her.distance(sight.stand));
        }
    }
}
