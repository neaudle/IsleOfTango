// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Follow the depot's cooler through its day with nobody at the wheel of
//! the player's rover, and print what happened when.
//!
//! `cargo run -p tango_core --example round -- [island hours]`

use tango_core::game::events::BotEvent::{Hoisted, Loaded, SetUp};
use tango_core::game::{Event, Game};
use tango_core::rover::Controls;

fn main() {
    let hours: f64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(8.0);
    let mut game = Game::new(42);
    let until = game.clock + hours * 3600.0;
    let stamp = |game: &Game| format!("day {} {:02}:{:02}", game.day(), game.minute_of_day() as u32 / 60, game.minute_of_day() as u32 % 60);
    let mut leg = game.bot.as_ref().unwrap().leg;
    let mut full = game.tins.iter().map(|t| t.full).collect::<Vec<_>>();
    let mut next = game.clock;
    while game.clock < until {
        game.tick(&Controls::default(), 1.0 / 60.0);
        let events: Vec<Event> = game.events.drain(..).collect();
        let bot = game.bot.as_ref().unwrap();
        for event in events {
            match event {
                Event::Bot(Hoisted(_)) => println!("{}  its drone set a tin on the rack", stamp(&game)),
                Event::Bot(Loaded(who, _)) => println!("{}  {} set a tin on the rack", stamp(&game), game.people[who].name),
                Event::Bot(SetUp(who)) => println!("{}  {} set it back on its wheels", stamp(&game), game.people[who].name),
                _ => {}
            }
        }
        if bot.leg != leg {
            leg = bot.leg;
            println!("{}  {:?}  at {:.0},{:.0}  battery {:.0}%  {:.0} m driven", stamp(&game), leg, bot.rover.pos.x, bot.rover.pos.z, bot.rover.charge() * 100.0, bot.rover.odometer);
        }
        let now = game.tins.iter().map(|t| t.full).collect::<Vec<_>>();
        if now != full {
            full = now;
            println!("{}  tins full: {full:?}", stamp(&game));
        }
        if game.clock >= next {
            next += 1200.0;
            let tins: Vec<String> = (0..game.tins.len())
                .map(|t| {
                    let it = &game.items[game.tins[t].item];
                    let place = match game.tin_shelved(t) {
                        Some(false) => "depot shelf".to_string(),
                        Some(true) => "relay shelf".to_string(),
                        None if bot.carries(it) => "on the rack".to_string(),
                        None if it.carried => "in somebody's hands".to_string(),
                        None => format!("loose at {:.0},{:.0}", it.pos.x, it.pos.z),
                    };
                    format!("{} {place}", if game.tins[t].full { "full" } else { "empty" })
                })
                .collect();
            println!("{}  {:?} {:.1} m/s at {:.0},{:.0} h {:.0}  up {:.2}  | {}", stamp(&game), bot.leg, bot.rover.speed(), bot.rover.pos.x, bot.rover.pos.z, bot.rover.pos.y, bot.rover.up().y, tins.join(", "));
        }
    }
}
