// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Who comes round if a fish is taken in at a house, for every house there is, each on an island of
//! its own: when the last of them is in, and when they are all home again.
//! `cargo run --release -p tango_core --example supper -- [KG]`

use tango_core::game::Game;
use tango_core::glam::Vec2;
use tango_core::people::Doing;
use tango_core::rover::Controls;
use tango_core::supper::Pot;
use tango_core::weather::Sky;

fn evening(mut game: Game, house: usize, kg: f32) -> String {
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    game.force_sky(Some(Sky::FAIR));
    game.clock = (3.0 * 24.0 + 16.95) * 3600.0;
    game.gather();
    game.look_up();
    game.supper.pots.insert(house, Pot::of(kg));
    let hour = |g: &Game| format!("{:02}:{:02}", g.minute_of_day() as u32 / 60, g.minute_of_day() as u32 % 60);
    let (mut came, mut seated, mut home): (Vec<usize>, _, _) = (Vec::new(), String::from("never"), String::from("never"));
    let end = (3.0 * 24.0 + 23.5) * 3600.0;
    while game.clock < end && home == "never" {
        for _ in 0..40 {
            game.tick(&Controls::default(), 0.05);
        }
        let now: Vec<usize> = game.guests(house).collect();
        let more = now.iter().filter(|i| !came.contains(i)).copied().collect::<Vec<_>>();
        if !more.is_empty() {
            came.extend(more);
            seated = "never".into();
        }
        if seated == "never" && !now.is_empty() && now.iter().all(|&i| game.people[i].doing == Doing::Indoors) {
            seated = hour(&game);
        }
        if !came.is_empty() && came.iter().all(|&i| game.people[i].guest.is_none() && game.people[i].doing == Doing::Indoors) {
            home = hour(&game);
        }
    }
    if home == "never" {
        let out = came.iter().map(|&i| &game.people[i]).filter(|p| p.guest.is_some() || p.outdoors());
        home = format!("never: {}", out.map(|p| format!("{} {:?} guest {} {:.0} m off", p.name, p.doing, p.guest.is_some(), p.at().distance(p.door))).collect::<Vec<_>>().join(", "));
    }
    let names: Vec<_> = came.iter().map(|&i| game.people[i].name).collect();
    match names.is_empty() {
        true => format!("{:18} nobody", game.house_name(house)),
        false => format!("{:18} {} by {seated}, home by {home}", game.house_name(house), names.join(", ")),
    }
}

fn main() {
    let kg = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(5.0);
    println!("{kg} kg is enough for {} more.", Pot::of(kg).seats());
    let new = Game::new(42);
    let world = new.world.clone();
    let houses: Vec<usize> = new.supper.kitchens.iter().map(|k| k.house).collect();
    let island = || Game::in_world(world.clone(), tango_core::island::START, tango_core::island::START_HEADING);
    std::thread::scope(|s| {
        let begin = |&house: &usize| {
            let game = island();
            s.spawn(move || evening(game, house, kg))
        };
        let all: Vec<_> = houses.iter().map(begin).collect();
        for one in all {
            println!("{}", one.join().unwrap());
        }
    });
}
