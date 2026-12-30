// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The evening fire through a stretch of a day, with the rover parked out of
//! the way: how much wood there is, who has gone for more and who is round it.
//! Put lengths by the fire first to see what a load off the rover changes.
//!
//! cargo run --release --offline -p tango_core --example fireside -- HOUR HOURS [LENGTHS]

use tango_core::cargo::ItemKind;
use tango_core::game::Game;
use tango_core::glam::{Quat, Vec3};
use tango_core::people::{self, Doing};
use tango_core::rover::Controls;

fn main() {
    let n: Vec<f64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let (from, hours) = (n.first().copied().unwrap_or(16.0), n.get(1).copied().unwrap_or(8.0));
    let load = n.get(2).copied().unwrap_or(0.0) as usize;
    let mut game = Game::new(42);
    game.clock = (3.0 * 24.0 + from) * 3600.0;
    people::settle(&mut game.people, &game.world, game.clock);
    let site = game.hearth.site.clone().expect("a fire");
    let wood: Vec<usize> = (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Driftwood).collect();
    for (k, &i) in wood.iter().rev().take(load).enumerate() {
        game.items[i].stand(site.stack[0].at + Vec3::new(1.6, 0.4, 0.6 * k as f32 - 1.0), Quat::IDENTITY);
    }
    let end = game.clock + hours * 3600.0;
    let mut next = game.clock;
    while game.clock < end {
        game.tick(&Controls::default(), 0.05);
        if game.clock < next {
            continue;
        }
        next += 1200.0;
        let fire = site.rim;
        let round: Vec<String> = game.people.iter().filter(|p| site.round(p.at()) && p.outdoors()).map(|p| format!("{}{}", p.name, if p.drawn.is_some() { "*" } else { "" })).collect();
        let busy: Vec<String> = game.people.iter().filter(|p| p.after().is_some()).map(|p| format!("{} {:?} {:.0} m off", p.name, p.doing, p.pos.distance(fire))).collect();
        let m = game.minute_of_day();
        let out = game.people.iter().filter(|p| p.doing != Doing::Indoors).count();
        println!("{:02}:{:02} wood {:.2}{} store {} out {out:2} round it {round:?} busy {busy:?}", m as u32 / 60, m as u32 % 60, game.hearth.wood, if game.hearth.lit { " lit" } else { "" }, game.hearth.store(&game.items));
    }
}
