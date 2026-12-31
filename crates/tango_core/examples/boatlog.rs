// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What happens round the boat ashore, a line whenever something changes:
//! `boatlog -- <seconds> <hour>`, and `go` after that for one that is ready to go out.

use tango_core::game::Game;
use tango_core::glam::Vec2;
use tango_core::rover::Controls;

fn main() {
    let arg = |n: usize, or: f64| std::env::args().nth(n).and_then(|a| a.parse().ok()).unwrap_or(or);
    let mut g = Game::new(42);
    g.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    g.force_sky(Some(tango_core::weather::Sky::FAIR));
    g.clock = (3.0 * 24.0 + arg(2, 8.0)) * 3600.0;
    g.gather();
    let who = g.skipper(0).expect("somebody lives there");
    if std::env::args().any(|a| a == "go") {
        g.mend_the_boat(0, 3, 1.0);
        g.take_boat(0, who);
    }
    let mut last = String::new();
    for s in 0..arg(1, 120.0) as usize {
        for _ in 0..20 {
            g.tick(&Controls::default(), 0.05);
        }
        let (p, b) = (&g.people[who], &g.boats.all[0]);
        let now = format!("{:?} after {:?} shift {:?} {:?} {:?}", p.doing, p.after(), b.shift.map(|s| s.who), b.crew.map(|c| c.leg), b.boards);
        if now != last || s % 20 == 0 {
            println!("{s:4} {} {now} paint {:.2} trips {} catch {}", p.at(), b.paint, b.trips, b.catch.is_some());
        }
        last = now;
    }
}
