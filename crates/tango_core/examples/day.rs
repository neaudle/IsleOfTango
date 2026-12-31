// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A day in the life of everybody, in a few seconds, without the rover:
//! who is out at each hour, who talked to whom and
//! anybody who had trouble getting where they were going.
//! `cargo run -p tango_core --example day [NAME]` follows one of them.

use std::collections::BTreeMap;
use tango_core::calls::Stage;
use tango_core::game::Game;
use tango_core::glam::Vec2;
use tango_core::people::Doing;

fn main() {
    let follow = std::env::args().nth(1);
    let mut game = Game::new(42);
    game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
    game.clock = 5.0 * 3600.0;
    game.gather();
    let n = game.people.len();
    let mut hour = 0;
    let mut talks: BTreeMap<(&str, &str), (u32, u32)> = BTreeMap::new();
    let mut last = vec![(None, Doing::Indoors); n];
    let mut still = vec![(Vec2::ZERO, 0.0f32); n];
    let mut calls = BTreeMap::new();
    let dt = 1.0 / 20.0;
    while game.clock < 28.0 * 3600.0 {
        game.tick(&Default::default(), dt);
        let at = format!("{:02}:{:02}", (game.clock / 3600.0) as u32, (game.clock / 60.0) as u32 % 60);
        for (i, p) in game.people.iter().enumerate() {
            let talk = p.talk.map(|t| t.with);
            if let Some(t) = p.talk.filter(|t| last[i].0 != Some(t.with) && i < t.with) {
                let e = talks.entry((p.name, game.people[t.with].name)).or_default();
                if t.passing() { e.0 += 1 } else { e.1 += 1 }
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
        for c in &game.calls.all {
            let name = |i: usize| game.people[i].name;
            let stage = (c.stage, c.host);
            if calls.insert((c.who, c.on), stage) != Some(stage) && matches!(c.stage, Stage::Going | Stage::Talking) {
                let what = if c.stage == Stage::Going { "sets out for" } else { "is let in to talk to" };
                println!("{at} {} {what} {} about {:?} of {}", name(c.who), name(c.host.unwrap_or(c.on)), c.tale.deed, name(c.tale.who));
            }
        }
        if (game.clock / 3600.0) as u32 != hour {
            hour = (game.clock / 3600.0) as u32;
            let out: Vec<_> = game.people.iter().filter(|p| p.outdoors()).collect();
            println!("{hour:02}:00  out: {:2}", out.len());
            // The last of them ought to be on the way home.
            for p in out.iter().filter(|_| hour >= 24) {
                println!("       {} {:?} at {}, bound for {:?}, home at {}", p.name, p.doing, p.at(), p.bound_for(), p.door);
            }
        }
    }
    for ((a, b), (passed, stopped)) in talks {
        println!("{a} and {b}: {passed} nods, {stopped} talks");
    }
}
