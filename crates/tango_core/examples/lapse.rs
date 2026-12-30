// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How quickly the island can be hurried along with the rover parked:
//! `cargo run -p tango_core --example lapse -- [HOURS]`.

use std::time::Instant;
use tango_core::game::Game;
use tango_core::rover::Controls;

fn main() {
    let hours: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(24);
    let mut game = Game::new(42);
    let all = Instant::now();
    for _ in 0..hours {
        let (start, mut worst) = (Instant::now(), 0.0f64);
        for _ in 0..7200 {
            let tick = Instant::now();
            game.tick(&Controls::default(), 1.0 / 60.0);
            worst = worst.max(tick.elapsed().as_secs_f64() * 1000.0);
        }
        let out = game.people.iter().filter(|p| p.outdoors()).count();
        println!("{:02}:00  {:.2} s for the hour, worst frame {worst:.1} ms, {out} outdoors", (game.minute_of_day() / 60.0).round() as u32 % 24, start.elapsed().as_secs_f64());
    }
    // The same island hurried the same way comes out the same. Two builds that
    // disagree about this changed something besides the speed.
    let sum = game.people.iter().map(|p| p.pos).chain(game.items.iter().map(|it| it.pos)).fold(0u64, |sum, p| p.to_array().iter().fold(sum, |sum, v| sum.rotate_left(5) ^ v.to_bits() as u64));
    println!("where it all ended up: {sum:016x}");
    println!("{hours} hours in {:.1} s", all.elapsed().as_secs_f64());
}
