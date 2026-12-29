// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the firewood goes over some days with nobody interfering:
//! `cargo run -p tango_core --example hearths 0.3`. Every pile each quarter
//! of a day, and everything that happened to one. A day takes some minutes.

use tango_core::game::events::HearthEvent;
use tango_core::game::{DAY, Event, Game};
use tango_core::people::{Act, Doing};
use tango_core::rover::Controls;

fn main() {
    let days: f64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(0.3);
    let mut game = Game::new(42);
    let idle = Controls { handbrake: true, ..Default::default() };
    let until = game.clock + days * DAY;
    let mut quarter = -1;
    let mut split = std::collections::BTreeSet::new();
    let mut ticks = 0u64;
    while game.clock < until {
        game.tick(&idle, 1.0 / 60.0);
        ticks += 1;
        for event in std::mem::take(&mut game.events) {
            let name = |p: usize| game.people[p].name;
            match event {
                Event::Hearth(HearthEvent::RanOut(p, _)) => println!("{} {}: {} ran out", game.day(), clock(&game), name(p)),
                Event::Hearth(HearthEvent::Lent(a, b, _)) => println!("{} {}: {} lent {} some", game.day(), clock(&game), name(a), name(b)),
                Event::Hearth(e) => println!("{} {}: {e:?}", game.day(), clock(&game)),
                _ => {}
            }
        }
        split.extend(game.people.iter().filter(|p| p.doing == Doing::At(Act::Split)).map(|p| p.name));
        let now = (game.clock / (DAY / 4.0)) as i64;
        if ticks.is_multiple_of(60) && now != quarter {
            quarter = now;
            println!("day {} {}: {} fires in, {} have split wood", game.day(), clock(&game), game.hearths.lit.len(), split.len());
            for (k, p) in game.hearths.piles.iter().enumerate() {
                if let Some(who) = game.keeps_fire(k) {
                    print!("  {} {:.1}+{:.1}{}", game.people[who].name, p.wood, p.rounds, if p.block.is_some() { "" } else { " (no block)" });
                }
            }
            println!();
        }
    }
    println!("split wood: {split:?}");
}

fn clock(game: &Game) -> String {
    let minute = game.minute_of_day() as u32;
    format!("{:02}:{:02}", minute / 60, minute % 60)
}
