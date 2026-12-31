// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `sitting [HOUR] [HOURS] [PIECES]`: who sits down where out of doors from that hour, how tired
//! they were and when they get up, with so many pieces of the table on already. At the end, how
//! long each kind of place had somebody there, and how long it had company.

use std::collections::BTreeMap;
use tango_core::game::Game;
use tango_core::rover::Controls;
use tango_core::sitting::Kind;

fn main() {
    let args: Vec<f64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let get = |k: usize, or: f64| args.get(k).copied().unwrap_or(or);
    let mut game = Game::new(42);
    game.clock = (3.0 * 24.0 + get(0, 9.0)) * 3600.0;
    game.gather();
    game.look_up();
    game.get_made(0, get(2, 0.0) as usize);
    let benches = game.sitting.places.iter().filter(|p| p.kind == Kind::Bench);
    println!("{} benches, {} of them for two", benches.clone().count(), benches.filter(|p| p.seats.len() == 3).count());

    let mut was: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    let mut hours: BTreeMap<String, [f64; 2]> = BTreeMap::new();
    for _ in 0..(get(1, 4.0) * 3600.0 / 30.0 * 4.0) as usize {
        for _ in 0..5 {
            game.tick(&Controls::default(), 0.05);
        }
        let mut now = BTreeMap::new();
        for (n, place) in game.sitting.places.iter().enumerate() {
            now.extend(place.sat().map(|who| ((n, who), was.get(&(n, who)).copied().unwrap_or(game.clock))));
            let all = hours.entry(format!("{:?}", place.kind)).or_default();
            all[0] += if place.in_use() { 7.5 / 3600.0 } else { 0.0 };
            all[1] += if place.sat().count() > 1 { 7.5 / 3600.0 } else { 0.0 };
        }
        let minute = game.minute_of_day() as u32;
        let say = |&(n, who): &(usize, usize), what: String| {
            let (place, name) = (&game.sitting.places[n], game.people[who].name);
            println!("{:02}:{:02} {name} {what} {:?} at {:.0},{:.0}, {:.2} tired", minute / 60, minute % 60, place.kind, place.at.x, place.at.y, game.sitting.weary[who]);
        };
        now.keys().filter(|k| !was.contains_key(k)).for_each(|k| say(k, "sits down:".into()));
        was.iter().filter(|(k, _)| !now.contains_key(k)).for_each(|(k, since)| say(k, format!("gets up after {:.0} min:", (game.clock - since) / 60.0)));
        was = now;
    }
    for (kind, [some, more]) in hours {
        println!("{kind}: {some:.1} hours with somebody there, {more:.1} with company");
    }
}
