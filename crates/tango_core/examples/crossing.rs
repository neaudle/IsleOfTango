// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Who goes over the sound and what comes of it, a line whenever something changes:
//! `crossing -- <days> <hour>`, from the morning the engine is on. `weather` after that for real weather.

use tango_core::game::Game;
use tango_core::glam::Vec2;
use tango_core::rover::Controls;

fn main() {
    let arg = |n: usize, or: f64| std::env::args().nth(n).and_then(|a| a.parse().ok()).unwrap_or(or);
    let mut g = Game::new(42);
    g.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    if !std::env::args().any(|a| a == "weather") {
        g.force_sky(Some(tango_core::weather::Sky::FAIR));
    }
    g.clock = (3.0 * 24.0 + arg(2, 7.0)) * 3600.0;
    g.gather();
    g.engine_the_boat(0, true);
    let (mut last, mut guests) = (String::new(), Vec::new());
    let ends = g.clock + arg(1, 1.0) * 86_400.0;
    while g.clock < ends {
        g.tick(&Controls::default(), 0.05);
        let b = &g.boats.all[0];
        let name = |i: usize| g.people[i].name;
        let leg = b.crew.map(|c| format!("{:?}", c.leg).split('(').next().unwrap_or("").to_owned());
        let now = format!("{:?} with {:?} abroad {} trips {}", leg, b.mate.map(|m| name(m.who)), b.abroad, b.trips);
        let staying: Vec<_> = g.people.iter().filter(|p| p.guest.is_some()).map(|p| (p.name, p.house.map_or("", |h| g.house_name(h)))).collect();
        if now != last || staying != guests {
            let s = g.minute_of_day();
            println!("day {} {:02}:{:02} at {:.0} pace {:.1}: {now}; staying {staying:?}", g.day(), s as u32 / 60, s as u32 % 60, b.pos, b.pace);
            (last, guests) = (now, staying);
        }
    }
    let across = |p: &tango_core::people::Resident| p.news.iter().filter(|n| (n.at.z > 3420.0) != (p.door.y > 3420.0)).count();
    for p in g.people.iter().filter(|p| across(p) > 0) {
        println!("{} knows {} things from over the water", p.name, across(p));
    }
}
