// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the island's firewood is, every three hours, with nobody driving:
//! `cargo run --release -p tango_core --example wood -- [DAYS]`. Run it after
//! changing how much is burnt, how much comes in or how far anybody goes for it.

use tango_core::cargo::ItemKind;
use tango_core::game::Game;
use tango_core::people::news::Deed;
use tango_core::people::{Act, Doing};
use tango_core::rover::Controls;

fn main() {
    let days: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(2);
    let mut game = Game::new(42);
    println!("            piles: cold, low, total   on shore / carried / at sea   out for wood   visiting");
    let mut words = Vec::new();
    let mut was = Vec::new();
    let mut trips = [0; 3];
    for _ in 0..days * 8 {
        let (mut out, mut guests) = (0, 0);
        for k in 0..3 * 7200 {
            game.tick(&Controls::default(), 1.0 / 60.0);
            if k % 10 == 0 {
                for (i, p) in game.people.iter().enumerate() {
                    let told = p.talk.filter(|t| !t.mine).and_then(|t| Some((t.tale?, t.with))).filter(|t| t.0.deed == Deed::Spotted);
                    if let Some((tale, with)) = told.filter(|t| !words.contains(&(i, t.0))) {
                        words.push((i, tale));
                        println!("   {:02}:{:02} {} tells {} of some at {:.0}", (game.minute_of_day() / 60.0) as u32, game.minute_of_day() as u32 % 60, game.people[with].name, p.name, tale.at);
                    }
                }
                let now: Vec<_> = game.gleaning.out.iter().map(|s| (s.who, s.beach.is_none())).collect();
                for &(who, known) in was.iter().filter(|w: &&(usize, bool)| !now.iter().any(|n| n.0 == w.0)) {
                    let found = game.people[who].after().is_some();
                    if !found {
                        let p = &game.people[who];
                        println!("   {:.2} {} came away without at {:.0}, {:?}, drawn {:?}, wet {}", game.minute_of_day() / 60.0, p.name, p.at(), p.doing, p.drawn, p.sheltering);
                    }
                    trips[if !found { 2 } else if known { 0 } else { 1 }] += 1;
                }
                was = now;
            }
            if k % 600 == 0 {
                out = out.max(game.people.iter().filter(|p| p.after().is_some_and(|i| game.items[i].kind == ItemKind::Driftwood)).count());
                guests = guests.max(game.people.iter().filter(|p| p.guest.is_some() || p.drawn.is_some_and(|s| s.act == Act::Visit)).count());
            }
        }
        let piles = &game.woodpiles.piles;
        let wood = || game.items.iter().filter(|it| it.kind == ItemKind::Driftwood);
        println!(
            "day {} {:02}:00     {:2} {:2} {:5.1}               {:2} / {} / {:2}              {out:2}            {guests:2}   fire {:.1}, {} out",
            game.day(),
            (game.minute_of_day() / 60.0).round(),
            piles.iter().filter(|p| p.wood <= 0.0).count(),
            piles.iter().filter(|p| p.wood > 0.0 && p.wood < 1.6).count(),
            piles.iter().map(|p| p.wood).sum::<f32>(),
            wood().filter(|it| !it.carried).count(),
            wood().filter(|it| it.carried && it.pos.y > -20.0).count(),
            wood().filter(|it| it.pos.y < -20.0).count(),
            game.hearth.wood,
            game.people.iter().filter(|p| p.doing != Doing::Indoors).count(),
        );
    }
    println!("found where they knew of some {}, found by looking {}, came home without {}", trips[0], trips[1], trips[2]);
    for (yard, _) in game.woodpiles.yards.iter().zip(&game.woodpiles.piles).filter(|(_, p)| p.wood <= 0.0) {
        println!("cold: {:?} at {}", game.people.iter().filter(|p| p.house == Some(yard.house)).map(|p| p.name).collect::<Vec<_>>(), yard.onto.at);
    }
}
