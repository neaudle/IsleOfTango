// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Whose gardens have a fence, and how many of its boards are off as the
//! days go by with the rover parked: `fences DAYS`.

use tango_core::game::Game;
use tango_core::rover::Controls;

fn main() {
    let days: f64 = std::env::args().nth(1).and_then(|d| d.parse().ok()).unwrap_or(0.0);
    let mut game = Game::new(42);
    let mut houses: Vec<usize> = game.fences.bays.iter().map(|b| b.house).collect();
    houses.dedup();
    for house in houses {
        let names: Vec<_> = game.people.iter().filter(|p| p.house == Some(house)).map(|p| p.name).collect();
        let boards = game.fences.bays.iter().filter(|b| b.house == house).count();
        let at = game.world.obstacles[house].centre;
        println!("{boards:3} boards at {:.0},{:.0}  {}", at.x, at.z, names.join(", "));
    }
    let end = game.clock + days * 86_400.0;
    let watch = |game: &Game| (game.clock / 10_800.0) as i64;
    while game.clock < end {
        let now = watch(&game);
        let (mut most, mut wind) = (0, 0.0f32);
        while watch(&game) == now {
            game.tick(&Controls::default(), 0.1);
            most = most.max(game.fences.gaps());
            wind = wind.max(game.weather.wind(game.clock).length());
        }
        println!("day {} {:02}:00  {} off, {most} at most, wind up to {wind:.1} m/s", game.day(), game.minute_of_day() as i32 / 60, game.fences.gaps());
    }
}
