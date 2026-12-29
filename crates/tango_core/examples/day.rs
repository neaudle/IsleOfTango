// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A day in the life of everybody, in a few seconds, without the rover:
//! who is out at each hour, who talked to whom, how the fires are kept and
//! anybody who had trouble getting where they were going.
//! `cargo run -p tango_core --example day [NAME]` follows one of them.

use std::collections::BTreeMap;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::inspect::at_fire;
use tango_core::people::{self, Doing};
use tango_core::world::Look;

fn main() {
    let follow = std::env::args().nth(1);
    let mut game = Game::new(42);
    game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
    game.bot = None;
    game.clock = 5.0 * 3600.0;
    game.sail();
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    let fires: Vec<Vec2> = game.world.obstacles.iter().filter(|o| o.look == Look::Brazier).map(|o| o.centre.xz()).collect();
    for f in &fires {
        println!("fire at {f}");
        for o in game.world.obstacles.iter().filter(|o| o.look != Look::Brazier && o.centre.xz().distance(*f) < 14.0) {
            println!("   {:?} at {} half {}", o.look, o.centre.xz(), o.half.xz());
        }
    }
    let n = game.people.len();
    let (mut events, mut hour) = (Vec::new(), 0);
    let mut talks: BTreeMap<(&str, &str), (u32, u32)> = BTreeMap::new();
    let mut last = vec![(None, Doing::Indoors); n];
    let mut still = vec![(Vec2::ZERO, 0.0f32); n];
    let dt = 1.0 / 20.0;
    while game.clock < 28.0 * 3600.0 {
        game.clock += dt as f64 * 30.0;
        game.sail();
        game.step_truck(&Default::default(), dt);
        let around = people::Around { words: &[], world: &game.world, rover: &mut game.rover, arm: &mut game.arm, items: &mut game.items, clock: game.clock, over: 0.0, shown: None, gesture: None, bot: None, bot_over: 0.0, chores: &[], owed: &[], tasks: &[], sore: &[], bogged: 0.0, sights: &[], towing: None, found: &[] };
        people::step(&mut game.people, &mut game.errands, around, dt, &mut events);
        let at = format!("{:02}:{:02}", (game.clock / 3600.0) as u32, (game.clock / 60.0) as u32 % 60);
        for (i, p) in game.people.iter().enumerate() {
            let talk = p.talk.map(|t| t.with);
            if let Some(t) = p.talk.filter(|t| last[i].0 != Some(t.with) && i < t.with) {
                let e = talks.entry((p.name, game.people[t.with].name)).or_default();
                if t.passing { e.0 += 1 } else { e.1 += 1 }
            }
            if follow.as_deref() == Some(p.name) && (last[i].0 != talk || std::mem::discriminant(&last[i].1) != std::mem::discriminant(&p.doing)) {
                println!("{at} {:?} at {} {}", p.doing, p.at(), talk.map_or(String::new(), |w| format!("with {}", game.people[w].name)));
            }
            last[i] = (talk, p.doing);
            // Ten seconds of walking that gets nowhere.
            if p.doing != Doing::Walking || talk.is_some() || p.at().distance(still[i].0) > 1.5 {
                still[i] = (p.at(), 0.0);
            } else {
                still[i].1 += dt;
                if (still[i].1 - 10.0).abs() < dt * 0.5 {
                    println!("{at} {} is getting nowhere at {}, bound for {:?}, next {:?}", p.name, p.at(), p.bound_for(), p.way().first());
                }
            }
        }
        if (game.clock / 3600.0) as u32 != hour {
            hour = (game.clock / 3600.0) as u32;
            let round = |f: &Vec2| game.people.iter().filter(|p| at_fire(p, *f)).count();
            println!("{hour:02}:00  out: {:2}  round the fires: {:?}", game.people.iter().filter(|p| p.outdoors()).count(), fires.iter().map(round).collect::<Vec<_>>());
        }
    }
    for ((a, b), (passed, stopped)) in talks {
        println!("{a} and {b}: {passed} nods, {stopped} talks");
    }
}
