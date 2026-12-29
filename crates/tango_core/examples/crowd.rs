// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What everybody costs to run, for as many people as the islands might
//! have one day: `cargo run -p tango_core --example crowd [HOUR]`.
//! The extra people are today's over again, a few metres to one side.

use std::time::Instant;
use tango_core::game::{Game, TIME_RATE};
use tango_core::glam::Vec2;
use tango_core::people::{self, Plan};
use tango_core::rover::STEP;

fn main() {
    let hour: f64 = std::env::args().nth(1).and_then(|h| h.parse().ok()).unwrap_or(18.0);
    println!("a minute from {hour}:00, in ms of one core");
    let today = Game::new(42).people.len();
    for n in [today, 100, 300] {
        let mut game = Game::new(42);
        game.bot = None;
        for i in today..n {
            let mut p = game.people[i % today].clone();
            let a = i as f32 * 2.4;
            let off = Vec2::new(a.cos(), a.sin()) * (1.0 + (i / today) as f32);
            p.door += off;
            for (_, plan) in &mut p.day {
                if let Plan::Round { spots, .. } = plan {
                    spots.iter_mut().for_each(|s| s.at += off);
                }
            }
            game.people.push(p);
        }
        game.clock = hour * 3600.0;
        game.sail();
        people::settle(&mut game.people, &game.errands, &game.world, game.clock);
        let out = game.people.iter().filter(|p| p.outdoors()).count();
        let mut events = Vec::new();
        let mut took = Vec::new();
        for _ in 0..(60.0 / STEP) as u32 {
            game.clock += STEP as f64 * TIME_RATE;
            let around = people::Around { world: &game.world, rover: &mut game.rover, arm: &mut game.arm, items: &mut game.items, clock: game.clock, over: 0.0, shown: None, gesture: None, bot: None, bot_over: 0.0, chores: &[], owed: &[], tasks: &[], sore: &[], bogged: 0.0, sights: &[] };
            let start = Instant::now();
            people::step(&mut game.people, &mut game.errands, around, STEP, &mut events);
            took.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        let all: f64 = took.iter().sum();
        took.sort_by(f64::total_cmp);
        let most = |k: usize| took[took.len() - k];
        println!("{n:4} people, {out:3} out: {all:7.1}, of which the slowest hundred steps {:7.1}, the slowest {:.2}, a usual one {:.4}", (1..=100).map(most).sum::<f64>(), most(1), most(took.len() / 2));
    }
}
