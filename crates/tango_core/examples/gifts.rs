// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Who sends whom what, with nobody driving:
//! `cargo run --release -p tango_core --example gifts -- [DAYS]`. Run it after changing how
//! much people keep or how soon they are short (`gifts.rs`, `supper.rs`, `woodpiles.rs`).

use std::collections::BTreeMap;
use tango_core::game::Game;
use tango_core::gifts::{Gift, Leg};
use tango_core::rover::Controls;

fn main() {
    let days = std::env::args().nth(1).and_then(|a| a.parse::<f64>().ok()).unwrap_or(2.0);
    let mut game = Game::new(42);
    let end = game.clock + days * 86_400.0;
    let mut out: BTreeMap<usize, Gift> = BTreeMap::new();
    let (mut sent, mut there) = (0, 0);
    let mut hour = 0;
    while game.clock < end {
        game.tick(&Controls::default(), 0.1);
        let now: BTreeMap<usize, Gift> = game.gifts.all.iter().map(|g| (g.item, *g)).collect();
        let time = format!("day {} {:02}:{:02}", game.day(), (game.minute_of_day() / 60.0) as u32, game.minute_of_day() as u32 % 60);
        let door = |h: usize| tango_core::homes::doorstep(&game.world.obstacles[h]);
        for (i, g) in now.iter().filter(|(i, _)| !out.contains_key(i)) {
            sent += 1;
            let how = if g.leg == Leg::Sent { "on foot" } else { "by the gate" };
            println!("{time}  {} of {} sends {:.1} kg of {} to {}, {:.0} m, {how}", game.people[g.who].name, game.house_name(g.from), game.items[*i].mass, game.items[*i].kind.name(), game.house_name(g.to), door(g.from).distance(door(g.to)));
        }
        for g in out.iter().filter(|(i, _)| !now.contains_key(i)).map(|(_, g)| g) {
            let got = game.items[g.item].pos.y < -20.0;
            there += got as u32;
            println!("{time}    {} for {}", if got { "in at the door" } else { "left lying, and anybody's now:" }, game.house_name(g.to));
        }
        out = now;
        if (game.clock / 3600.0) as i64 / 6 != hour {
            hour = (game.clock / 3600.0) as i64 / 6;
            let bare = game.supper.larders.iter().filter(|l| **l <= 0.0).count();
            let cold = game.woodpiles.piles.iter().filter(|p| p.wood <= 0.0).count();
            println!("{time}  -- {bare} bare larders, {cold} houses with no wood, {} things on the way, {} owed", out.len(), game.gifts.owed.len());
        }
    }
    println!("{sent} sent, {there} got there");
}
