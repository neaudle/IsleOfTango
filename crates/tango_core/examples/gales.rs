// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a gale does with the rover parked: who is caught out in it, what comes off the
//! houses, what comes in with the sea and who has it. The first one, or the `N`th, from two
//! hours before it until `HOURS` after it is over.
//! `cargo run --release -p tango_core --example gales -- [N] [HOURS] [SEED]`

use tango_core::cargo::{ADRIFT, ItemKind};
use tango_core::game::Game;
use tango_core::rover::Controls;

fn main() {
    let arg = |n: usize| std::env::args().nth(n).and_then(|a| a.parse::<f32>().ok());
    let mut game = Game::new(arg(3).unwrap_or(42.0) as u32);
    let mut gale = game.weather.gale_next(game.clock).expect("there is always another");
    for _ in 1..arg(1).unwrap_or(1.0) as usize {
        gale = game.weather.gale_next(gale.to).expect("there is always another");
    }
    game.clock = gale.from - 2.0 * 3600.0;
    game.look_up();
    game.gather();
    let until = gale.to + arg(2).unwrap_or(12.0) as f64 * 3600.0;
    let parked = game.rover.pos;
    let (mut blowing, mut was, mut out) = (false, (0, 0), Vec::new());
    while game.clock < until {
        for _ in 0..60 {
            game.tick(&Controls::default(), 1.0 / 60.0);
        }
        let minute = game.minute_of_day() as u32;
        let now = format!("day {} {:02}:{:02}", game.day(), minute / 60, minute % 60);
        let blows = game.weather.gale(game.clock);
        if blows > 0.95 {
            let caught = game.people.iter().filter(|p| p.outdoors()).map(|p| format!("{}, {}", p.name, format!("{:?}", p.doing).split('(').next().unwrap_or_default()));
            caught.for_each(|c| if !out.contains(&c) { out.push(c) });
        }
        if (blows > 0.0) != blowing {
            blowing = blows > 0.0;
            println!("{now}  it {}: {} boards off, rover {:.2} m from where it was left", if blowing { "gets up" } else { "goes down" }, game.siding.open().count(), game.rover.pos.distance(parked));
            out.drain(..).for_each(|c: String| println!("    out in it: {c}"));
        }
        let ashore = game.items.iter().filter(|it| it.kind == ItemKind::GlassFloat && it.pos != ADRIFT).count();
        let hung: Vec<_> = game.wrack.hung().iter().map(|h| game.house_name(h.0)).collect();
        if (ashore, hung.len()) != was {
            was = (ashore, hung.len());
            println!("{now}  {ashore} floats ashore, hung up: {hung:?}");
        }
    }
}
