// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `makings [HOUR] [PIECES] [HOURS]`: how whoever is making something gets on with it from that
//! hour, with so many pieces on to begin with, and who comes to sit at it. A line whenever
//! anything changes. A 1 after a name is somebody with something to say.

use tango_core::game::Game;
use tango_core::rover::Controls;

fn main() {
    let args: Vec<f64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let get = |k: usize, or: f64| args.get(k).copied().unwrap_or(or);
    let mut game = Game::new(42);
    game.clock = (3.0 * 24.0 + get(0, 9.0)) * 3600.0;
    game.gather();
    game.look_up();
    for n in 0..game.makings.all.len() {
        game.get_made(n, get(1, 0.0) as usize);
    }
    let mut was = String::new();
    // Island hours with so many sitting there, by day.
    let mut hours: std::collections::BTreeMap<u32, [f32; 6]> = Default::default();
    for _ in 0..(get(2, 4.0) * 3600.0 / 30.0 * 4.0) as usize {
        for _ in 0..5 {
            game.tick(&Controls::default(), 0.05);
        }
        for m in &game.makings.all {
            let sat = m.sitters.iter().filter(|s| s.since.is_some()).count();
            hours.entry((game.clock / 86400.0) as u32).or_default()[sat.min(4)] += 7.5 / 3600.0;
            if game.sky_at(m.plan().at).rain > 0.1 && (540.0..1350.0).contains(&game.minute_of_day()) {
                hours.entry((game.clock / 86400.0) as u32).or_default()[5] += 7.5 / 3600.0;
            }
        }
        let mut now = String::new();
        for m in &game.makings.all {
            let up = m.pieces.iter().flatten().count();
            let sat = m.sitters.iter().map(|s| {
                let p = &game.people[s.who];
                format!("{} {} {}", p.name, if s.since.is_some() { "sits" } else { "comes" }, p.talk.is_some_and(|t| !t.passing()) as u8)
            });
            let ours = game.chores.iter().filter(|c| game.items[c.item].kind == m.plan().wants);
            let at_it = ours.map(|c| {
                let doing = format!("{:?}", game.people[c.who].doing);
                format!("{} {}", game.people[c.who].name, doing.split('(').next().unwrap_or(""))
            });
            let all: Vec<String> = at_it.chain(sat).collect();
            now += &format!("{}: {up} on, {} know. {}", m.plan().name, m.knows.len(), all.join(", "));
        }
        if now != was {
            let minute = game.minute_of_day() as u32;
            println!("{:02}:{:02} {now}", minute / 60, minute % 60);
            was = now;
        }
    }
    for (day, h) in hours {
        println!("day {day}: hours with 0..4 sitting, and of rain by day {h:.1?}");
    }
}
