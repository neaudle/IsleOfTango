// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What comes off the houses and who puts it back, with the rover parked:
//! `cargo run --release -p tango_core --example boards -- [DAYS]`. Run it after
//! changing what the wind does to a wall or when anybody goes out to one.

use tango_core::game::Game;
use tango_core::rover::Controls;

fn main() {
    let days: f32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(2.0);
    let mut game = Game::new(42);
    let houses: std::collections::BTreeSet<usize> = game.siding.bays.iter().map(|b| b.house).collect();
    println!("{} boards could come off {} houses", game.siding.bays.len(), houses.len());
    let mut was: Vec<(usize, Option<usize>)> = Vec::new();
    let (mut broke, mut mended) = (0, 0);
    for k in 0..(days * 48.0 * 60.0 * 60.0) as usize {
        if k % 30 == 0 {
            let now: Vec<_> = game.siding.gaps.iter().map(|g| (g.bay, g.board)).collect();
            for &(bay, board) in now.iter().filter(|g| !was.contains(g)) {
                let b = &game.siding.bays[bay];
                let minute = game.minute_of_day() as u32;
                let who = game.people.iter().filter(|p| p.house == Some(b.house)).map(|p| p.name).collect::<Vec<_>>().join(", ");
                if board.is_some() { mended += 1 } else { broke += 1 }
                println!(
                    "day {} {:02}:{:02} wind {:4.1}  {}  {:.0},{:.0} facing {:.1},{:.1}  {} ({who})",
                    game.day(), minute / 60, minute % 60, game.weather.wind(game.clock).length(),
                    if board.is_some() { "up " } else { "OFF" }, b.put.at.x, b.put.at.z, b.out.x, b.out.z, game.house_name(b.house),
                );
            }
            was = now;
        }
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    println!("{broke} off, {mended} put up, {} off now", game.siding.open().count());
}
