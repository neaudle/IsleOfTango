// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the salmonberries are and who picks them, with nobody driving:
//! `cargo run --release -p tango_core --example berries -- [HOURS] [FROM]`, both in
//! island hours. `berries -- drive` takes a heaped basket along roads at
//! several speeds and says how much is left of it.

use tango_core::berries::{EMPTY, HEAPED, inside};
use tango_core::cargo::{ItemKind, on_rack};
use tango_core::game::{Driver, Game};
use tango_core::glam::Vec2;
use tango_core::rover::Controls;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "drive") {
        return drive();
    }
    let mut args = args.iter().filter_map(|a| a.parse::<f64>().ok());
    let hours = args.next().unwrap_or(8.0) as usize;
    let mut game = Game::new(42);
    if let Some(from) = args.next() {
        game.clock = (3.0 * 24.0 + from) * 3600.0;
        game.look_up();
        game.gather();
    }
    for (k, t) in game.berries.thickets.iter().enumerate() {
        let door = game.supper.kitchens.iter().map(|q| q.door.distance(t.at)).fold(f32::MAX, f32::min);
        println!("thicket {k} at {:.0}, {:.0}: {} bushes, {} places to stand, {:.0} m up, {door:.0} m from a door", t.at.x, t.at.y, t.bushes.len(), t.spots.len(), game.world.height(t.at.x, t.at.y));
    }
    let mut was = Vec::new();
    for _ in 0..hours {
        for k in 0..7200 {
            game.tick(&Controls::default(), 1.0 / 60.0);
            if k % 6 > 0 {
                continue;
            }
            let now: Vec<_> = game.berries.trips.iter().map(|t| (t.who, t.leg, t.with, t.basket, t.thicket)).collect();
            let time = format!("{:02}:{:02}", (game.minute_of_day() / 60.0) as u32, game.minute_of_day() as u32 % 60);
            for t in now.iter().filter(|t| !was.contains(*t)) {
                let with = t.2.map_or(String::new(), |w| format!(" and {}", game.people[w].name));
                let wet = if game.people[t.0].sheltering { ", out of the rain" } else { "" };
                println!("  {time} {}{with}: {:?}, thicket {}, {:.1} kg{wet}", game.people[t.0].name, t.1, t.4, inside(&game.items[t.3]));
            }
            for t in was.iter().filter(|t| !now.iter().any(|n| n.0 == t.0)) {
                println!("  {time} {} is done", game.people[t.0].name);
            }
            was = now;
        }
        let bare = game.supper.larders.iter().filter(|l| **l <= 0.0).count();
        println!("{:02}:00 ripe {:.0} kg, {bare} larders bare, {:.0} kg in all", (game.minute_of_day() / 60.0).round(), game.berries.ripe.iter().sum::<f32>(), game.supper.larders.iter().sum::<f32>());
    }
}

/// What is left of a heaped basket on the rack at different speeds.
fn drive() {
    std::thread::scope(|s| {
        let roads = ["Bay Road", "Shoulder Road", "Saddle Road", "Far Road"].map(|road| s.spawn(move || [3.0, 6.0, 9.0, 12.0].map(|v| along(road, v)).join("\n")));
        for r in roads {
            println!("{}", r.join().unwrap());
        }
    });
}

fn along(road: &str, cruise: f32) -> String {
    let mut game = Game::new(42);
    let line: Vec<Vec2> = game.world.roads.iter().find(|r| r.name == road).unwrap().pts.iter().map(|p| Vec2::new(p.x, p.z)).collect();
    game.place_rover(line[2], tango_core::people::heading_to(line[6] - line[2]));
    let i = game.item_of(ItemKind::Basket).unwrap();
    for _ in 0..60 {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    let it = &mut game.items[i];
    it.stand(on_rack(&game.rover, it.half), game.rover.rot);
    (it.carried, it.mass) = (false, EMPTY + HEAPED);
    for _ in 0..90 {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    let set = inside(&game.items[i]);
    // A third of a kilometre is enough to tell.
    let mut driver = Driver::along(line[6..].to_vec(), cruise);
    let (mut t, mut left) = (0.0, vec![format!("{set:.2} at a stand,")]);
    while !driver.arrived() && t < 240.0 && left.len() < 14 {
        // Every metre of pulling away, then now and then.
        let next = [0.0, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 60.0, 110.0, 160.0, 220.0, 270.0, 330.0][left.len() - 1];
        if game.rover.odometer as f32 >= next {
            left.push(format!("{:.2}", inside(&game.items[i])));
        }
        let c = driver.controls(&game.rover);
        game.tick(&c, 1.0 / 60.0);
        t += 1.0 / 60.0;
    }
    let off = if game.aboard(i) { "" } else { ", and the basket came off" };
    format!("{road} at {cruise:4.1} m/s: {:.1} of {HEAPED} kg left after {t:3.0} s and {:.0} m{off}; every 55 m: {}", inside(&game.items[i]), game.rover.odometer, left.join(" "))
}
