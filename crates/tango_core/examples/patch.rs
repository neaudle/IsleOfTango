// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The cabbage patch over some hours: what grows, who carries what and who
//! gets a dinner out of it. `patch HOUR HOURS [HANKS]`, with that many hanks of
//! kelp dropped on the beds first.

use std::mem::discriminant;
use tango_core::cargo::ItemKind;
use tango_core::game::Game;
use tango_core::garden::GARDENER;
use tango_core::glam::{Quat, Vec3, Vec3Swizzles};
use tango_core::people::Doing;

fn main() {
    let arg = |n: usize, or: f64| std::env::args().nth(n).and_then(|a| a.parse().ok()).unwrap_or(or);
    let (from, hours, hanks) = (arg(1, 8.0), arg(2, 10.0), arg(3, 0.0) as usize);
    let mut game = Game::new(42);
    game.clock = (3.0 * 24.0 + from) * 3600.0;
    game.gather();
    let site = game.garden.site.clone().expect("a patch");
    println!("beds at {:?}, stall {}", site.beds.iter().map(|b| b.centre).collect::<Vec<_>>(), site.shelf[0]);
    for p in &site.strand {
        println!("kelp at {:.1}, slope {:.2}", p.0, game.world.slope_at(p.0.x, p.0.z));
    }
    let kelp: Vec<usize> = (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Kelp).rev().take(hanks).collect();
    for (n, i) in kelp.into_iter().enumerate() {
        game.items[i].stand(site.feeds[n % site.feeds.len()].at + Vec3::Y * 0.05, Quat::IDENTITY);
    }
    let mut was: Vec<Doing> = game.people.iter().map(|p| p.doing).collect();
    let mut hour = 0;
    let end = game.clock + hours * 3600.0;
    while game.clock < end {
        game.tick(&Default::default(), 0.05);
        let at = format!("{:02}:{:02}", (game.clock / 3600.0) as u32 % 24, (game.clock / 60.0) as u32 % 60);
        for (i, p) in game.people.iter().enumerate() {
            let counts = p.name == GARDENER || p.basket.is_some_and(|b| game.items[b.item].kind == ItemKind::Cabbage);
            if discriminant(&was[i]) != discriminant(&p.doing) && counts {
                let what = p.after().or(p.carrying).map(|k| format!("{} {:.0} mm", game.items[k].tag, game.items[k].half.y * 1000.0));
                println!("{at} {} {:?} at {:.0} {}", p.name, p.doing, p.at(), what.unwrap_or_default());
            }
            was[i] = p.doing;
        }
        if (game.clock / 7200.0) as u32 != hour {
            hour = (game.clock / 7200.0) as u32;
            let plants: Vec<String> = game.garden.plants.iter().map(|p| format!("{:.0}{}", p.size * 1000.0, if p.item.is_none() { "gone" } else if p.feed > 0.0 { "+" } else { "" })).collect();
            let shelf = game.items.iter().filter(|it| site.on_stall(it).is_some()).count();
            let near = game.items.iter().filter(|it| it.kind == ItemKind::Kelp && it.pos.xz().distance(site.middle) < 200.0 && it.pos.y > -5.0).count();
            println!("{at} == in the ground {}, on the stall {shelf}, kelp in a walk {near}, home {:?}", plants.join(" "), game.shopping.all.iter().map(|c| format!("{} {:?}", c.name, c.at)).collect::<Vec<_>>());
        }
    }
}
