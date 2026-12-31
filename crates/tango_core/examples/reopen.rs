// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What comes of an island from before the game changed: `reopen FILE...`, with or without
//! the line about the view that the game puts in front.
use std::time::Instant;
use tango_core::game::save::reopen;
use tango_core::rover::{Controls, parts};

fn main() {
    for path in std::env::args().skip(1) {
        let text = std::fs::read_to_string(&path).expect("a file to read");
        let island = text.find("Tango island").map_or(text.as_str(), |at| &text[at..]);
        let begun = Instant::now();
        let (mut game, exactly) = match reopen(island) {
            Ok(opened) => opened,
            Err(why) => {
                println!("{path}: {why}");
                continue;
            }
        };
        let took = begun.elapsed().as_millis();
        println!("{path}: {} in {took} ms", if exactly { "from the very step it was at" } else { "what lasts of it" });
        println!("  day {}, minute {:.0}, {} places on the map", game.day(), game.minute_of_day(), game.atlas.learned());
        let on: Vec<_> = parts::fitted(&game.items).map(|(_, kind)| kind.name()).collect();
        let before = game.rover.pos;
        println!("  rover at {before:.1} with {}", on.join(", "));
        println!("  trailer hitched: {:?}", game.trailer.as_ref().map(|t| t.hitched));
        let (off, up) = game.siding.gaps.iter().fold((0, 0), |(off, up), g| if g.board.is_some() { (off, up + 1) } else { (off + 1, up) });
        println!("  {off} boards off the houses, {up} put up, {} stakes", game.leaps.stakes.len());
        for w in &game.works {
            println!("  {:?}: {} of {} boards", w.what, w.up(&game.items), w.places.len());
        }
        let news: usize = game.people.iter().map(|p| p.news.iter().count()).sum();
        let pasts: usize = (0..game.people.len()).map(|i| game.pasts.of_person(i).len()).sum();
        println!("  {} people with {news} things to tell and {pasts} in their pasts", game.people.len());
        for _ in 0..600 {
            game.tick(&Controls { handbrake: true, ..Default::default() }, 1.0 / 60.0);
        }
        println!("  ten seconds on the rover has gone {:.2} m, {}", game.rover.pos.distance(before), if game.rover.tipped() { "over" } else { "on its wheels" });
    }
}
