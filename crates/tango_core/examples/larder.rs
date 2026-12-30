// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the island's cabbages and umbrellas are, every three hours, with nobody driving:
//! `cargo run --release -p tango_core --example larder -- [DAYS]`. Run it after
//! changing who eats, who gardens, what grows or how the wind blows.

use std::collections::{BTreeMap, BTreeSet};
use tango_core::game::Game;
use tango_core::people::{brolly::Keeping, shopping::Whereabouts};
use tango_core::rover::Controls;

fn main() {
    let days: u32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(2);
    let mut game = Game::new(42);
    let homes = game.shopping.all.len();
    let (mut dinners, mut hands): (BTreeMap<usize, u32>, BTreeMap<&str, u32>) = Default::default();
    let mut had: Vec<Option<usize>> = vec![None; game.people.len()];
    println!("{homes} households, {} umbrellas\n            on the stall   on tables   lost   umbrellas out / astray", game.umbrellas.all.len());
    for _ in 0..days * 8 {
        for _ in 0..3 * 120 * 30 {
            game.tick(&Controls::default(), 1.0 / 30.0);
            for (p, had) in game.people.iter().zip(&mut had) {
                // A job done for the patch, not something for themselves.
                if p.carrying != *had && p.carrying.is_some_and(|i| p.after() == Some(i) && matches!(game.items[i].kind.name(), "CABBAGE" | "KELP")) {
                    *hands.entry(p.name).or_default() += 1;
                }
                *had = p.carrying;
            }
        }
        let count = |at: Whereabouts| game.shopping.all.iter().filter(|c| c.at == at).count();
        let kept = |at: Keeping| game.umbrellas.all.iter().filter(|u| u.at == at).count();
        let site = game.garden.site.as_ref().unwrap();
        println!(
            "day {} {:02}:00       {}             {:2}         {}       {:2} / {}",
            game.day(),
            (game.minute_of_day() / 60.0).round(),
            game.items.iter().filter(|it| site.on_stall(it).is_some()).count(),
            count(Whereabouts::Home),
            count(Whereabouts::Loose),
            kept(Keeping::Hand),
            kept(Keeping::Loose),
        );
        for c in game.shopping.all.iter().filter(|c| c.day > 0) {
            dinners.insert(c.house, c.day);
        }
    }
    println!("{} of {homes} households have had one. The patch was seen to by {hands:?}", dinners.len());
    let doors: BTreeSet<usize> = game.umbrellas.all.iter().map(|u| u.house).collect();
    println!("the umbrellas live at {} houses now", doors.len());
}
